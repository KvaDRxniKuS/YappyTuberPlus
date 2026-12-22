//! Read-only decoding of embedded PNG resources for the native project preview.
//! This is not yet a renderer or support for scripts, sidecars, or other formats.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{collections::HashMap,io::Cursor,rc::Rc};
use crate::project_inspect::Inspection;

const MAX_ENCODED:usize=32*1024*1024;
const MAX_DIMENSION:u32=8192;
const MAX_IMAGE_BYTES:usize=64*1024*1024;
const MAX_TOTAL_BYTES:usize=256*1024*1024;
#[derive(Debug)]
pub struct Image {pub width:u32,pub height:u32,pub rgba:Vec<u8>}
#[derive(Debug)]
pub struct ProjectImages {pub images:Vec<Option<Rc<Image>>>,pub unique:usize,pub decoded_bytes:usize}
#[derive(Debug,PartialEq,Eq)]
pub struct ImageError {pub object:usize,pub reason:&'static str}
fn decode(source:&str)->Result<Image,&'static str> {
    let encoded=source.strip_prefix("data:image/png;base64,").ok_or("only embedded PNG images are supported")?;
    if encoded.len()>MAX_ENCODED{return Err("encoded image exceeds preview memory budget");}
    let bytes=STANDARD.decode(encoded).map_err(|_|"invalid base64 image")?;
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
/// No partial result on failure. The caller retains ownership of the source file.
pub fn embedded_pngs(inspection:&Inspection)->Result<ProjectImages,ImageError>{
    let objects=inspection.raw()["objects"].as_array().expect("inspection validates objects");
    let mut images=Vec::with_capacity(objects.len());let mut cache:HashMap<&str,Rc<Image>>=HashMap::new();let mut total=0usize;
    for (i,object) in objects.iter().enumerate() {
        let source=match object.get("image") {None|Some(serde_json::Value::Null)=>{images.push(None);continue},Some(v)=>v.as_str().filter(|s|!s.is_empty()).ok_or(ImageError{object:i,reason:"invalid image reference"})?};
        let image=if let Some(image)=cache.get(source) {image.clone()} else {
            let image=Rc::new(decode(source).map_err(|reason|ImageError{object:i,reason})?);
            total=total.checked_add(image.rgba.len()).filter(|n|*n<=MAX_TOTAL_BYTES).ok_or(ImageError{object:i,reason:"project images exceed preview memory budget"})?;
            cache.insert(source,image.clone());image
        };
        images.push(Some(image));
    }
    Ok(ProjectImages{images,unique:cache.len(),decoded_bytes:total})
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn fixture_pngs_decode_to_original_straight_rgba() {
        let input=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        let inspection=crate::project_inspect::inspect_reader(&input[..]).unwrap();let result=embedded_pngs(&inspection).unwrap();
        assert_eq!(result.images.len(),100);let expected=include_bytes!("../../../../benchmarks/mesh-stress-100x100.rgba");
        for (i,image) in result.images.iter().enumerate(){let image=image.as_ref().unwrap();assert_eq!((image.width,image.height),(64,64));assert_eq!(&image.rgba[..],&expected[i*16384..(i+1)*16384]);}
    }
    #[test] fn rejects_invalid_and_unsupported_instead_of_partial_output() {
        for (source,reason) in [("asset:a","only embedded PNG images are supported"),("data:image/png;base64,!!","invalid base64 image"),("data:image/png;base64,AAAA","invalid PNG image")] {
            let value=serde_json::json!({"objects":[{"image":null},{"image":source}]});let bytes=serde_json::to_vec(&value).unwrap();let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();
            assert_eq!(embedded_pngs(&i).unwrap_err(),ImageError{object:1,reason});
        }
    }
    #[test] fn identical_images_share_one_decoded_allocation() {
        let value:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let img=value["objects"][0]["image"].clone();
        let bytes=serde_json::to_vec(&serde_json::json!({"objects":[{"image":img},{"image":img}]})).unwrap();let i=crate::project_inspect::inspect_reader(&bytes[..]).unwrap();let decoded=embedded_pngs(&i).unwrap();
        assert_eq!(decoded.unique,1);assert!(Rc::ptr_eq(decoded.images[0].as_ref().unwrap(),decoded.images[1].as_ref().unwrap()));
    }
}
