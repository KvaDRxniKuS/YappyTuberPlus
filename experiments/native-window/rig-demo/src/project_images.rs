//! Read-only decoding of bounded, static embedded and sidecar sprite images.
//! Animated media and color-managed image parity are not implemented.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{collections::{HashMap,HashSet},io::{Cursor,Read},path::{Path,PathBuf},rc::Rc};
use crate::project_inspect::Inspection;

const MAX_ENCODED:usize=32*1024*1024;
const MAX_BASE64:usize=MAX_ENCODED.div_ceil(3)*4;
const MAX_DIMENSION:u32=8192;
const MAX_IMAGE_BYTES:usize=64*1024*1024;
const MAX_TOTAL_BYTES:usize=256*1024*1024;
#[derive(Debug)]
pub struct Image {pub width:u32,pub height:u32,pub rgba:Vec<u8>}
#[derive(Debug)]
pub struct ProjectImages {pub images:Vec<Option<Rc<Image>>>,pub masks:Vec<Option<Rc<Image>>>,pub unique:usize,pub decoded_bytes:usize,
    /// Opt-in decoded animations keyed by their exact project reference. These
    /// are CPU resources only; their first images must not be presented as an
    /// animated result before playback and GPU publication are coordinated.
    pub animations:HashMap<String,Rc<crate::gif_media::GifMedia>>}
#[derive(Debug,PartialEq,Eq)]
pub struct ImageError {pub object:usize,pub reason:&'static str}
fn embedded_bytes(source:&str)->Result<(&'static str,Vec<u8>),&'static str> {
    let (header,encoded)=source.split_once(',').ok_or("invalid image data URL")?;
    let mime=match header {"data:image/png;base64"=>"image/png","data:image/jpeg;base64"=>"image/jpeg","data:image/webp;base64"=>"image/webp","data:image/bmp;base64"=>"image/bmp","data:image/gif;base64"=>"image/gif",_=>return Err("unsupported embedded image type")};
    if encoded.len()>MAX_BASE64{return Err("encoded image exceeds preview memory budget");}
    let bytes=STANDARD.decode(encoded).map_err(|_|"invalid base64 image")?;
    if bytes.len()>MAX_ENCODED{return Err("encoded image exceeds preview memory budget");}
    Ok((mime,bytes))
}
fn decode(source:&str)->Result<Image,&'static str> {let(mime,bytes)=embedded_bytes(source)?;decode_by_mime(mime,bytes)}
fn decode_by_mime(mime:&str,bytes:Vec<u8>)->Result<Image,&'static str>{
    use image::{ImageDecoder,DynamicImage};
    fn pixels<D:ImageDecoder>(mut decoder:D)->Result<Image,&'static str>{
        let (width,height)=decoder.dimensions();
        if width==0||height==0||width>MAX_DIMENSION||height>MAX_DIMENSION{return Err("image dimensions exceed preview memory budget");}
        let len=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)).filter(|&n|n<=MAX_IMAGE_BYTES).ok_or("image exceeds preview memory budget")?;
        let mut limits=image::Limits::default();limits.max_image_width=Some(MAX_DIMENSION);limits.max_image_height=Some(MAX_DIMENSION);limits.max_alloc=Some(MAX_IMAGE_BYTES as u64);
        decoder.set_limits(limits).map_err(|_|"image exceeds preview memory budget")?;
        let orientation=decoder.orientation().map_err(|_|"invalid image metadata")?;
        let mut image=DynamicImage::from_decoder(decoder).map_err(|_|"invalid image pixels")?;
        image.apply_orientation(orientation);
        let rgba=image.into_rgba8();let (width,height)=rgba.dimensions();let rgba=rgba.into_raw();
        if rgba.len()!=len{return Err("invalid image pixel data");}Ok(Image{width,height,rgba})
    }
    match mime {
        "image/png"=>decode_png(bytes),
        "image/gif"=>crate::gif_media::decode_still(&bytes),
        "image/jpeg"=>pixels(image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes)).map_err(|_|"invalid JPEG image")?),
        "image/bmp"=>pixels(image::codecs::bmp::BmpDecoder::new(Cursor::new(bytes)).map_err(|_|"invalid BMP image")?),
        "image/webp"=>{let decoder=image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_|"invalid WebP image")?;if decoder.has_animation(){return Err("animated WebP is not supported");}pixels(decoder)},
        _=>Err("unsupported image type")
    }
}
fn decode_png(bytes:Vec<u8>)->Result<Image,&'static str>{
    let mut decoder=png::Decoder::new_with_limits(Cursor::new(bytes),png::Limits{bytes:MAX_IMAGE_BYTES});
    decoder.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
    let mut reader=decoder.read_info().map_err(|_|"invalid PNG image")?;
    let info=reader.info();let(width,height)=(info.width,info.height);
    if info.animation_control.is_some(){return Err("animated PNG is not supported");}
    if width==0||height==0||width>MAX_DIMENSION||height>MAX_DIMENSION{return Err("image dimensions exceed preview memory budget");}
    let rgba_len=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)).filter(|&n|n<=MAX_IMAGE_BYTES).ok_or("image exceeds preview memory budget")?;
    if reader.output_buffer_size()>MAX_IMAGE_BYTES{return Err("image exceeds preview memory budget");}
    let mut buffer=vec![0;reader.output_buffer_size()];let frame=reader.next_frame(&mut buffer).map_err(|_|"invalid PNG image")?;
    let data=&buffer[..frame.buffer_size()];let mut rgba=Vec::with_capacity(rgba_len);
    match frame.color_type {
        png::ColorType::Rgba=>rgba.extend_from_slice(data),
        png::ColorType::Rgb=>for p in data.chunks_exact(3){rgba.extend_from_slice(&[p[0],p[1],p[2],255]);},
        png::ColorType::Grayscale=>for &p in data{rgba.extend_from_slice(&[p,p,p,255]);},
        png::ColorType::GrayscaleAlpha=>for p in data.chunks_exact(2){rgba.extend_from_slice(&[p[0],p[0],p[0],p[1]]);},
        png::ColorType::Indexed=>return Err("unsupported PNG color format"),
    }
    if rgba.len()!=rgba_len{return Err("invalid PNG pixel data");}Ok(Image{width,height,rgba})
}
struct AssetEntry {file:String,mime:String,size:u64}
struct Sidecar {dir:PathBuf,entries:HashMap<String,AssetEntry>}
fn ordinary(path:&Path,want_dir:bool)->Result<std::fs::Metadata,&'static str>{
    let metadata=std::fs::symlink_metadata(path).map_err(|_|"папка ресурсов, индекс или файл отсутствует либо недоступен")?;
    if crate::project_inspect::is_link(&metadata) {return Err("ссылки и reparse points в папке ресурсов не поддерживаются");}
    if (want_dir && !metadata.is_dir()) || (!want_dir && !metadata.is_file()) {return Err("неверный тип файла ресурсов");}Ok(metadata)
}
fn read_file(path:&Path,limit:usize)->Result<Vec<u8>,&'static str>{
    let metadata=ordinary(path,false)?;if metadata.len()>limit as u64{return Err("файл ресурсов превышает бюджет памяти");}
    let mut options=std::fs::OpenOptions::new();options.read(true);
    // Do not follow a last-component reparse point on Windows. Parent directory
    // metadata is checked separately; this does not promise a race-free sandbox.
    #[cfg(windows)] {use std::os::windows::fs::OpenOptionsExt;options.custom_flags(0x0020_0000);}
    let file=options.open(path).map_err(|_|"файл ресурсов недоступен")?;
    let opened=file.metadata().map_err(|_|"файл ресурсов недоступен")?;
    if crate::project_inspect::is_link(&opened)||!opened.is_file(){return Err("ссылки в папке ресурсов не поддерживаются");}
    let mut bytes=Vec::new();file.take(limit as u64+1).read_to_end(&mut bytes).map_err(|_|"ошибка чтения ресурса")?;
    if bytes.len()>limit{return Err("файл ресурсов превышает бюджет памяти");}Ok(bytes)
}
impl Sidecar {
    fn open(project:&Path)->Result<Self,&'static str>{
        let dir=crate::project_inspect::sidecar_dir(project).map_err(|_|"неверное имя проекта")?;
        if !dir.exists(){return Err("не найдена папка <имя>.assets рядом с файлом проекта");}ordinary(&dir,true)?;
        let index=read_file(&dir.join("index.json"),8*1024*1024)?;
        let v:serde_json::Value=serde_json::from_slice(&index).map_err(|_|"неверный index.json ресурсов")?;
        if v.get("version").and_then(|v|v.as_u64())!=Some(1){return Err("неподдерживаемая версия index.json ресурсов");}
        let entries=v.get("assets").and_then(|v|v.as_array()).ok_or("неверный index.json ресурсов")?;
        let(mut parsed,mut names)=(HashMap::new(),HashSet::new());
        for e in entries {
            let id=e.get("id").and_then(|x|x.as_str()).filter(|x|!x.is_empty()).ok_or("неверный id ресурса")?;
            let file=e.get("file").and_then(|x|x.as_str()).filter(|x|crate::project_inspect::safe_asset_filename(x)).ok_or("небезопасное имя файла ресурса")?;
            let mime=e.get("mime").and_then(|x|x.as_str()).ok_or("неверный тип ресурса")?;
            let size=e.get("size").and_then(|x|x.as_u64()).ok_or("неверный размер ресурса")?;
            if !names.insert(file.to_ascii_lowercase()) || parsed.insert(id.to_string(),AssetEntry{file:file.to_string(),mime:mime.to_string(),size}).is_some(){return Err("повтор id или имени файла в index.json");}
        }
        Ok(Self{dir,entries:parsed})
    }
    fn image_bytes(&self,id:&str)->Result<(&str,Vec<u8>),&'static str>{
        let e=self.entries.get(id).ok_or("ресурс отсутствует в index.json")?;
        if !matches!(e.mime.as_str(),"image/png"|"image/jpeg"|"image/webp"|"image/bmp"|"image/gif") {return Err("неподдерживаемый тип изображения");}
        if e.size>MAX_ENCODED as u64{return Err("файл изображения превышает бюджет памяти");}
        ordinary(&self.dir,true)?;let bytes=read_file(&self.dir.join(&e.file),MAX_ENCODED)?;
        if bytes.len() as u64!=e.size{return Err("размер файла ресурса не совпадает с index.json");}Ok((&e.mime,bytes))
    }
}
/// No partial result on failure. The caller retains ownership of the source file.
pub fn embedded_pngs(inspection:&Inspection)->Result<ProjectImages,ImageError>{project_pngs(inspection,None)}
pub fn project_pngs(inspection:&Inspection,project:Option<&Path>)->Result<ProjectImages,ImageError>{load_images(inspection,project,false,None,false)}
/// Resolve file-mask resources too, using the same bounded cache and checks as
/// sprite images. This stays separate from read-only image-inspection callers.
pub fn images_with_masks(inspection:&Inspection,project:Option<&Path>)->Result<ProjectImages,ImageError>{load_images(inspection,project,true,None,false)}
/// Decode only drawable sprites and static image media selected by the
/// validated static hierarchy.
/// Slots remain aligned with the original objects, including skipped objects.
pub fn drawable_images(inspection:&Inspection,project:Option<&Path>,drawable:&[bool])->Result<ProjectImages,ImageError>{load_images(inspection,project,true,Some(drawable),false)}
/// Experimental CPU-only decoder. Normal project loading intentionally keeps
/// rejecting animated GIF until playback and all GPU consumers can update them.
pub fn experimental_drawable_images_with_gifs(inspection:&Inspection,project:Option<&Path>,drawable:&[bool])->Result<ProjectImages,ImageError>{load_images(inspection,project,true,Some(drawable),true)}
fn load_images(inspection:&Inspection,project:Option<&Path>,include_masks:bool,drawable:Option<&[bool]>,allow_gif:bool)->Result<ProjectImages,ImageError>{
    let objects=inspection.raw()["objects"].as_array().expect("inspection validates objects");
    if drawable.is_some_and(|v|v.len()!=objects.len()){return Err(ImageError{object:0,reason:"invalid drawable image selection"});}
    let mut images=Vec::with_capacity(objects.len());let mut masks=Vec::with_capacity(objects.len());let mut cache:HashMap<String,Rc<Image>>=HashMap::new();let mut total=0usize;let mut sidecar=None;let mut animations=HashMap::new();
    let mut load=|source:&str,i:usize|->Result<Rc<Image>,ImageError>{
        if let Some(image)=cache.get(source) {return Ok(image.clone());}
        let (mime,bytes)=if let Some(id)=source.strip_prefix("asset:") {
            let path=project.ok_or(ImageError{object:i,reason:"для asset: нужна папка <имя>.assets рядом с проектом"})?;
            if sidecar.is_none(){sidecar=Some(Sidecar::open(path).map_err(|reason|ImageError{object:i,reason})?);}
            sidecar.as_ref().expect("initialized").image_bytes(id).map(|(m,b)|(m.to_owned(),b)).map_err(|reason|ImageError{object:i,reason})?
        }else{let(m,b)=embedded_bytes(source).map_err(|reason|ImageError{object:i,reason})?;(m.to_owned(),b)};
        let (image,animation_bytes,animation)=if allow_gif && mime=="image/gif" {
            let gif=Rc::new(crate::gif_media::GifMedia::decode_with_frame_budget(&bytes,MAX_TOTAL_BYTES-total).map_err(|error|ImageError{object:i,reason:if error=="GIF: image budget exceeded" {"project images exceed preview memory budget"} else {"invalid GIF image"}})?);
            let image=gif.frames.first().ok_or(ImageError{object:i,reason:"invalid GIF image"})?.clone();
            let bytes=gif.frames.iter().try_fold(0usize,|n,f|n.checked_add(f.rgba.len())).ok_or(ImageError{object:i,reason:"project images exceed preview memory budget"})?;
            let animated=gif.frames.len()>1;(image,bytes,animated.then_some(gif))
        }else{let image=Rc::new(decode_by_mime(&mime,bytes).map_err(|reason|ImageError{object:i,reason})?);let bytes=image.rgba.len();(image,bytes,None)};
        total=total.checked_add(animation_bytes).filter(|n|*n<=MAX_TOTAL_BYTES).ok_or(ImageError{object:i,reason:"project images exceed preview memory budget"})?;
        if let Some(gif)=animation{animations.insert(source.to_owned(),gif);}cache.insert(source.to_owned(),image.clone());Ok(image)
    };
    for (i,object) in objects.iter().enumerate() {
        if drawable.is_some_and(|v|!v[i]) {images.push(None);masks.push(None);continue;}
        let raw_source=if drawable.is_some() && object.get("kind").and_then(serde_json::Value::as_str)==Some("media") {object.get("media").and_then(|m|m.get("src"))}else{object.get("image")};
        let source=match raw_source {None|Some(serde_json::Value::Null)=>None,Some(v)=>Some(v.as_str().filter(|s|!s.is_empty()).ok_or(ImageError{object:i,reason:"invalid image reference"})?)};
        images.push(source.map(|s|load(s,i)).transpose()?);
        let mask=object.get("mask").filter(|m|include_masks && !matches!(object.get("kind").and_then(serde_json::Value::as_str),Some("shape"|"group")) && m.get("kind").and_then(serde_json::Value::as_str)==Some("file")).and_then(|m|m.get("file"));
        // normalizeMask retains a file reference only when it is a nonempty
        // string; other legacy values mean that the mask is not ready.
        let mask=mask.and_then(serde_json::Value::as_str).filter(|s|!s.is_empty());
        masks.push(mask.map(|s|load(s,i)).transpose()?);
    }
    drop(load);Ok(ProjectImages{images,masks,unique:cache.len(),decoded_bytes:total,animations})
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn experimental_gif_resources_are_deduplicated_and_account_for_every_frame(){
        let gif=include_bytes!("../tests/fixtures/media-loop.gif");let source=format!("data:image/gif;base64,{}",STANDARD.encode(gif));
        let raw=serde_json::json!({"objects":[{"kind":"sprite","image":source,"mask":{"kind":"file","file":source}},{"kind":"media","media":{"type":"image","src":source}},{"kind":"sprite","image":"data:image/gif;base64,!!"}]});
        let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        assert_eq!(drawable_images(&inspection,None,&[true,true,false]).unwrap_err().reason,"animated GIF is not supported");
        let result=experimental_drawable_images_with_gifs(&inspection,None,&[true,true,false]).unwrap();assert_eq!(result.unique,1);assert_eq!(result.animations.len(),1);
        let movie=result.animations.get(&source).unwrap();assert_eq!(movie.frames.len(),2);let first=result.images[0].as_ref().unwrap();
        assert!(Rc::ptr_eq(first,&movie.frames[0]));assert!(Rc::ptr_eq(first,result.masks[0].as_ref().unwrap()));assert!(Rc::ptr_eq(first,result.images[1].as_ref().unwrap()));assert!(result.images[2].is_none());
        assert_eq!(result.decoded_bytes,movie.frames.iter().map(|f|f.rgba.len()).sum::<usize>());assert_eq!(&movie.frames[1].rgba[..4],&[0,0,255,255]);assert_eq!(inspection.raw(),&raw);
        // Simulated scene table: the same decoded reference is a shared sprite
        // texture and a distinct rasterized file-mask source. This does not
        // publish either consumer to the renderer.
        let white=Rc::new(Image{width:1,height:1,rgba:vec![255;4]});let textures=vec![white.clone(),first.clone(),white];let mask_sources=HashMap::from([(2,result.masks[0].as_ref().unwrap().clone())]);
        let mut bindings=crate::gif_bindings::GifBindings::compile(&result.animations,&textures,&mask_sources,0.).unwrap();let initial=bindings.prepare(0.).unwrap();assert_eq!(initial.updates().len(),2);bindings.commit(initial).unwrap();let next=bindings.prepare(150.).unwrap();assert_eq!(next.updates().len(),2);for update in next.updates(){assert!(Rc::ptr_eq(update.image(),&movie.frames[1]));}
        assert!(experimental_drawable_images_with_gifs(&inspection,None,&[true,true,true]).is_err());assert!(experimental_drawable_images_with_gifs(&inspection,None,&[true]).is_err());
    }
    #[test] fn experimental_gif_sidecar_shares_the_same_resource_without_writes(){
        use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);let root=std::env::temp_dir().join(format!("yappy-gif-animated-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&root).unwrap();let path=root.join("scene.yappy.json");let dir=root.join("scene.assets");std::fs::create_dir(&dir).unwrap();
        let gif=include_bytes!("../tests/fixtures/media-loop.gif");let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"loop","file":"loop.gif","mime":"image/gif","size":gif.len()}]})).unwrap();std::fs::write(dir.join("index.json"),&index).unwrap();std::fs::write(dir.join("loop.gif"),gif).unwrap();
        let raw=serde_json::json!({"objects":[{"kind":"sprite","image":"asset:loop","mask":{"kind":"file","file":"asset:loop"}},{"kind":"media","media":{"type":"image","src":"asset:loop"}}]});let bytes=serde_json::to_vec(&raw).unwrap();std::fs::write(&path,&bytes).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let result=experimental_drawable_images_with_gifs(&inspection,Some(&path),&[true,true]).unwrap();let movie=result.animations.get("asset:loop").unwrap();assert!(Rc::ptr_eq(&movie.frames[0],result.images[0].as_ref().unwrap()));assert!(Rc::ptr_eq(&movie.frames[0],result.masks[0].as_ref().unwrap()));assert!(Rc::ptr_eq(&movie.frames[0],result.images[1].as_ref().unwrap()));assert_eq!(std::fs::read(&path).unwrap(),bytes);assert_eq!(std::fs::read(dir.join("index.json")).unwrap(),index);assert_eq!(std::fs::read(dir.join("loop.gif")).unwrap(),gif);
        assert_eq!(drawable_images(&inspection,Some(&path),&[true,true]).unwrap_err().reason,"animated GIF is not supported");std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn experimental_gif_still_and_malformed_match_normal_loading(){
        let still=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-static.gif")));let raw=serde_json::json!({"objects":[{"kind":"sprite","image":still}]});let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let ordinary=drawable_images(&inspection,None,&[true]).unwrap();let experimental=experimental_drawable_images_with_gifs(&inspection,None,&[true]).unwrap();assert!(experimental.animations.is_empty());assert_eq!(ordinary.images[0].as_ref().unwrap().rgba,experimental.images[0].as_ref().unwrap().rgba);assert_eq!(ordinary.decoded_bytes,experimental.decoded_bytes);
        let raw=serde_json::json!({"objects":[{"kind":"sprite","image":"data:image/gif;base64,AAAA"}]});let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();assert_eq!(experimental_drawable_images_with_gifs(&inspection,None,&[true]).unwrap_err().reason,"invalid GIF image");
    }
    #[test] fn static_jpeg_and_webp_embedded_decode_orientation_alpha_and_cache(){
        let jpeg=include_bytes!("../tests/fixtures/scene-basic.jpg");let oriented=include_bytes!("../tests/fixtures/scene-oriented.jpg");let webp=include_bytes!("../tests/fixtures/scene-static.webp");
        let url=|mime:&str,bytes:&[u8]|format!("data:{mime};base64,{}",STANDARD.encode(bytes));
        let jp=url("image/jpeg",jpeg);let rotated=url("image/jpeg",oriented);let wp=url("image/webp",webp);
        let raw=serde_json::json!({"objects":[{"image":jp},{"image":rotated},{"image":wp},{"image":wp}]});let source=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(source.as_slice()).unwrap();let images=embedded_pngs(&inspection).unwrap();
        assert_eq!(images.unique,3);assert_eq!((images.images[0].as_ref().unwrap().width,images.images[0].as_ref().unwrap().height),(3,2));assert_eq!((images.images[1].as_ref().unwrap().width,images.images[1].as_ref().unwrap().height),(2,3));
        let source=images.images[0].as_ref().unwrap();let dest=images.images[1].as_ref().unwrap();for y in 0..2usize {for x in 0..3usize {let before=(y*3+x)*4;let after=(x*2+(1-y))*4;assert_eq!(&source.rgba[before..before+4],&dest.rgba[after..after+4]);}}
        let im=images.images[2].as_ref().unwrap();assert_eq!((im.width,im.height),(2,2));assert_eq!(&im.rgba[0..8],&[255,0,0,255,0,255,0,128]);assert_eq!(im.rgba[11],0);assert!(Rc::ptr_eq(im,images.images[3].as_ref().unwrap()));assert_eq!(inspection.raw(),&raw);
    }
    #[test] fn static_bmp_is_a_bounded_sprite_in_embedded_and_sidecar_decoders(){
        let bmp=include_bytes!("../tests/fixtures/scene-basic.bmp");let image=decode_by_mime("image/bmp",bmp.to_vec()).unwrap();assert_eq!((image.width,image.height),(2,2));assert_eq!(&image.rgba[0..8],&[255,0,0,255,0,255,0,255]);
        let encoded=format!("data:image/bmp;base64,{}",STANDARD.encode(bmp));let image=decode(&encoded).unwrap();assert_eq!(&image.rgba[8..16],&[0,0,255,255,255,255,255,255]);assert_eq!(decode_by_mime("image/bmp",vec![0,1]).unwrap_err(),"invalid BMP image");
    }
    #[test] fn still_gif_embedded_sprite_media_and_mask_share_decoded_pixels(){
        let gif=include_bytes!("../tests/fixtures/scene-static.gif");let src=format!("data:image/gif;base64,{}",STANDARD.encode(gif));let raw=serde_json::json!({"objects":[{"kind":"sprite","image":src,"mask":{"kind":"file","file":src}},{"kind":"media","media":{"type":"image","src":src}}]});let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let result=drawable_images(&inspection,None,&[true,true]).unwrap();assert_eq!(result.unique,1);let im=result.images[0].as_ref().unwrap();assert_eq!((im.width,im.height),(2,2));assert_eq!(&im.rgba[..],&[255,0,0,255,0,255,0,255,0,0,0,0,0,0,255,255]);assert!(Rc::ptr_eq(im,result.masks[0].as_ref().unwrap()));assert!(Rc::ptr_eq(im,result.images[1].as_ref().unwrap()));assert_eq!(inspection.raw(),&raw);
        let animated=include_bytes!("../tests/fixtures/media-loop.gif");assert_eq!(decode_by_mime("image/gif",animated.to_vec()).unwrap_err(),"animated GIF is not supported");assert_eq!(decode_by_mime("image/gif",gif[..gif.len()-1].to_vec()).unwrap_err(),"invalid GIF image");
    }
    #[test] fn still_gif_preserves_logical_screen_transparency_and_frame_offset(){
        let bytes=include_bytes!("../tests/fixtures/scene-offset.gif");let image=decode_by_mime("image/gif",bytes.to_vec()).unwrap();assert_eq!((image.width,image.height),(4,4));let mut expected=vec![0u8;4*4*4];for (x,y,pixel) in [(1usize,1usize,[255,0,0,255]),(2,1,[0,255,0,255]),(2,2,[0,0,255,255])]{let at=(y*4+x)*4;expected[at..at+4].copy_from_slice(&pixel);}assert_eq!(image.rgba,expected);
    }
    #[test] fn still_gif_sidecar_is_read_only_and_rejects_animation(){
        use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);let root=std::env::temp_dir().join(format!("yappy-gif-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&root).unwrap();let path=root.join("model.yappy.json");let dir=root.join("model.assets");std::fs::create_dir(&dir).unwrap();let gif=include_bytes!("../tests/fixtures/scene-static.gif");let index=serde_json::json!({"version":1,"assets":[{"id":"gif","file":"still.gif","mime":"image/gif","size":gif.len()}]});let index_bytes=serde_json::to_vec(&index).unwrap();std::fs::write(dir.join("index.json"),&index_bytes).unwrap();std::fs::write(dir.join("still.gif"),gif).unwrap();let raw=serde_json::json!({"objects":[{"image":"asset:gif"},{"image":"asset:gif"}]});let bytes=serde_json::to_vec(&raw).unwrap();std::fs::write(&path,&bytes).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let images=project_pngs(&inspection,Some(&path)).unwrap();assert_eq!(images.unique,1);assert_eq!(&images.images[0].as_ref().unwrap().rgba[..4],&[255,0,0,255]);assert_eq!(std::fs::read(&path).unwrap(),bytes);assert_eq!(std::fs::read(dir.join("index.json")).unwrap(),index_bytes);assert_eq!(std::fs::read(dir.join("still.gif")).unwrap(),gif);
        let animated=include_bytes!("../tests/fixtures/media-loop.gif");std::fs::write(dir.join("still.gif"),animated).unwrap();let mut index=index;index["assets"][0]["size"]=animated.len().into();std::fs::write(dir.join("index.json"),serde_json::to_vec(&index).unwrap()).unwrap();assert_eq!(project_pngs(&inspection,Some(&path)).unwrap_err().reason,"animated GIF is not supported");std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn malformed_wrong_type_and_animated_webp_fail_closed(){
        let animated=include_bytes!("../tests/fixtures/scene-animated.webp");let webp=include_bytes!("../tests/fixtures/scene-static.webp");
        assert_eq!(decode_by_mime("image/webp",animated.to_vec()).unwrap_err(),"animated WebP is not supported");assert_eq!(decode_by_mime("image/jpeg",webp.to_vec()).unwrap_err(),"invalid JPEG image");assert_eq!(decode_by_mime("image/webp",vec![0,1,2]).unwrap_err(),"invalid WebP image");assert_eq!(decode_by_mime("image/gif",vec![]).unwrap_err(),"invalid GIF image");
        assert_eq!(decode("data:image/gif;base64,AAAA").unwrap_err(),"invalid GIF image");assert_eq!(decode("data:image/webp;base64,!!").unwrap_err(),"invalid base64 image");
    }
    #[test] fn static_jpeg_and_webp_sidecar_decode_without_modifying_source(){
        use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);
        let root=std::env::temp_dir().join(format!("yappy-static-images-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&root).unwrap();let path=root.join("model.yappy.json");let dir=root.join("model.assets");std::fs::create_dir(&dir).unwrap();
        let jpeg=include_bytes!("../tests/fixtures/scene-basic.jpg");let webp=include_bytes!("../tests/fixtures/scene-static.webp");std::fs::write(dir.join("photo.jpg"),jpeg).unwrap();std::fs::write(dir.join("sprite.webp"),webp).unwrap();
        let index=serde_json::json!({"version":1,"assets":[{"id":"jpg","file":"photo.jpg","mime":"image/jpeg","size":jpeg.len()},{"id":"webp","file":"sprite.webp","mime":"image/webp","size":webp.len()}]});let index_bytes=serde_json::to_vec(&index).unwrap();std::fs::write(dir.join("index.json"),&index_bytes).unwrap();
        let raw=serde_json::json!({"objects":[{"image":"asset:jpg"},{"image":"asset:webp"},{"image":"asset:webp"}]});let bytes=serde_json::to_vec(&raw).unwrap();std::fs::write(&path,&bytes).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let result=project_pngs(&inspection,Some(&path)).unwrap();assert_eq!(result.unique,2);assert_eq!(result.images[0].as_ref().unwrap().width,3);assert_eq!(result.images[1].as_ref().unwrap().rgba[7],128);assert_eq!(std::fs::read(&path).unwrap(),bytes);assert_eq!(std::fs::read(dir.join("index.json")).unwrap(),index_bytes);assert_eq!(std::fs::read(dir.join("photo.jpg")).unwrap(),jpeg);
        let mut bad=index.clone();bad["assets"][1]["mime"]="image/jpeg".into();std::fs::write(dir.join("index.json"),serde_json::to_vec(&bad).unwrap()).unwrap();assert_eq!(project_pngs(&inspection,Some(&path)).unwrap_err().reason,"invalid JPEG image");std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn fixture_pngs_decode_to_original_straight_rgba() {
        let input=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        let inspection=crate::project_inspect::inspect_reader(&input[..]).unwrap();let result=embedded_pngs(&inspection).unwrap();
        assert_eq!(result.images.len(),100);let expected=include_bytes!("../../../../benchmarks/mesh-stress-100x100.rgba");
        for (i,image) in result.images.iter().enumerate(){let image=image.as_ref().unwrap();assert_eq!((image.width,image.height),(64,64));assert_eq!(&image.rgba[..],&expected[i*16384..(i+1)*16384]);}
    }
    #[test] fn rejects_invalid_and_unsupported_instead_of_partial_output() {
        for (source,reason) in [("asset:a","для asset: нужна папка <имя>.assets рядом с проектом"),("data:image/png;base64,!!","invalid base64 image"),("data:image/png;base64,AAAA","invalid PNG image")] {
            let value=serde_json::json!({"objects":[{"image":null},{"image":source}]});let bytes=serde_json::to_vec(&value).unwrap();let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();
            assert_eq!(embedded_pngs(&i).unwrap_err(),ImageError{object:1,reason});
        }
    }
    #[test] fn sidecar_png_loads_read_only_and_rejects_bad_indexes() {
        use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);
        let root=std::env::temp_dir().join(format!("yappy-png-sidecar-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
        std::fs::create_dir(&root).unwrap();let project=root.join("модель.yappy.json");let dir=root.join("модель.assets");
        let p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let source=p["objects"][0]["image"].as_str().unwrap().strip_prefix("data:image/png;base64,").unwrap();let png=STANDARD.decode(source).unwrap();
        let raw=serde_json::to_vec(&serde_json::json!({"objects":[{"image":"asset:one"},{"image":"asset:one"}]})).unwrap();std::fs::write(&project,&raw).unwrap();
        let inspection=crate::project_inspect::inspect_reader(&raw[..]).unwrap();
        assert!(project_pngs(&inspection,Some(&project)).unwrap_err().reason.contains("не найдена папка"));
        std::fs::create_dir(&dir).unwrap();std::fs::write(dir.join("one.png"),&png).unwrap();
        let entry=serde_json::json!({"id":"one","file":"one.png","size":png.len(),"name":"one.png","mime":"image/png"});
        let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[entry]})).unwrap();std::fs::write(dir.join("index.json"),&index).unwrap();
        let images=project_pngs(&inspection,Some(&project)).unwrap();assert_eq!(images.unique,1);assert_eq!(images.images[0].as_ref().unwrap().rgba.len(),64*64*4);
        assert_eq!(std::fs::read(&project).unwrap(),raw);assert_eq!(std::fs::read(dir.join("one.png")).unwrap(),png);assert_eq!(std::fs::read(dir.join("index.json")).unwrap(),index);
        let mut invalid:serde_json::Value=serde_json::from_slice(&index).unwrap();invalid["assets"][0]["file"]="../outside.png".into();std::fs::write(dir.join("index.json"),serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(project_pngs(&inspection,Some(&project)).unwrap_err().reason.contains("небезопасное"));
        invalid["assets"][0]["file"]="one.png".into();invalid["assets"][0]["size"]=0.into();std::fs::write(dir.join("index.json"),serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(project_pngs(&inspection,Some(&project)).unwrap_err().reason.contains("размер"));
        #[cfg(unix)] {use std::os::unix::fs::symlink;std::fs::remove_file(dir.join("one.png")).unwrap();symlink(&project,dir.join("one.png")).unwrap();invalid["assets"][0]["size"]=png.len().into();std::fs::write(dir.join("index.json"),serde_json::to_vec(&invalid).unwrap()).unwrap();assert!(project_pngs(&inspection,Some(&project)).unwrap_err().reason.contains("ссылки"));}
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn still_image_media_uses_src_and_shares_its_file_mask(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let image=fixture["objects"][0]["image"].clone();
        let raw=serde_json::json!({"objects":[{"kind":"media","image":"asset:unused","media":{"type":"image","src":image},"mask":{"kind":"file","file":image}}]});let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let data=drawable_images(&inspection,None,&[true]).unwrap();assert_eq!(data.unique,1);assert!(Rc::ptr_eq(data.images[0].as_ref().unwrap(),data.masks[0].as_ref().unwrap()));assert_eq!(inspection.raw(),&raw);
    }
    #[test] fn drawable_selection_skips_unused_assets_without_losing_slot_alignment(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let image=fixture["objects"][0]["image"].clone();
        let raw=serde_json::json!({"objects":[{"image":"asset:absent","mask":{"kind":"file","file":"asset:also-absent"}},{"image":image,"mask":{"kind":"file","file":image}},{"image":"data:image/png;base64,!!"}]});
        let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let result=drawable_images(&inspection,None,&[false,true,false]).unwrap();
        assert_eq!(result.images.len(),3);assert!(result.images[0].is_none()&&result.images[2].is_none());assert!(result.masks[0].is_none()&&result.masks[2].is_none());assert_eq!(result.unique,1);assert!(Rc::ptr_eq(result.images[1].as_ref().unwrap(),result.masks[1].as_ref().unwrap()));
        assert!(drawable_images(&inspection,None,&[true,true,false]).is_err());assert!(drawable_images(&inspection,None,&[false]).is_err());assert_eq!(inspection.raw(),&raw);
    }
    #[test] fn mask_images_share_budget_and_cache_with_sprite_images() {
        let value:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let img=value["objects"][0]["image"].clone();
        let bytes=serde_json::to_vec(&serde_json::json!({"objects":[{"image":img,"mask":{"kind":"file","file":img}},{"image":null,"mask":{"kind":"file","file":"data:image/png;base64,!!"}}]})).unwrap();
        let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();let legacy=project_pngs(&i,None).unwrap();assert_eq!(legacy.unique,1);assert!(legacy.masks.iter().all(Option::is_none));
        assert_eq!(images_with_masks(&i,None).unwrap_err().object,1);
        let bytes=serde_json::to_vec(&serde_json::json!({"objects":[{"image":img,"mask":{"kind":"file","file":img}}]})).unwrap();let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();let result=images_with_masks(&i,None).unwrap();assert_eq!(result.unique,1);assert!(Rc::ptr_eq(result.images[0].as_ref().unwrap(),result.masks[0].as_ref().unwrap()));assert_eq!(result.decoded_bytes,result.images[0].as_ref().unwrap().rgba.len());
    }
    #[test] fn identical_images_share_one_decoded_allocation() {
        let value:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let img=value["objects"][0]["image"].clone();
        let bytes=serde_json::to_vec(&serde_json::json!({"objects":[{"image":img},{"image":img}]})).unwrap();let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();let decoded=embedded_pngs(&i).unwrap();
        assert_eq!(decoded.unique,1);assert!(Rc::ptr_eq(decoded.images[0].as_ref().unwrap(),decoded.images[1].as_ref().unwrap()));
    }
    #[test] fn oversized_png_dimensions_are_refused_before_pixel_decode(){
        // Minimal valid PNG headers (8193x1 and 1x8193). They are refused by
        // the dimension limit before any pixel buffer is allocated.
        for source in ["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAIAEAAAABCAYAAACZiUteAAAANklEQVR42u3BAQ0AAADCoPdP7WYOoAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAACAG4AFAAGsBvEcAAAAAElFTkSuQmCC","data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAACABCAYAAADQqP0VAAAAPklEQVR42u3BAQ0AAADCoPdPbQ8HFAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAJwYoAUAARTAprQAAAAASUVORK5CYII="] {
            let bytes=embedded_bytes(source).unwrap().1;
            assert_eq!(decode_by_mime("image/png",bytes).err(),Some("image dimensions exceed preview memory budget"));
        }
    }
}
