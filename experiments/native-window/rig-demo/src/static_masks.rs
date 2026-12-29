//! Static, zero-feather shape masks for the experimental project preview.
//! Rasterization is delegated to tiny-skia; scripts and animated masks are not evaluated.
use crate::project_images::Image;
use serde_json::Value;
use tiny_skia::{FillRule,Paint,PathBuilder,Pixmap,Rect,Transform};
const MAX_MASK_BYTES:usize=64*1024*1024;
fn number(v:&Value,k:&str)->Result<f64,String>{v.get(k).and_then(Value::as_f64).filter(|x|x.is_finite()).ok_or_else(||format!("mask: invalid {k}"))}
fn as_f32(v:f64)->Result<f32,String>{let v=v as f32;if v.is_finite(){Ok(v)}else{Err("mask: coordinate out of range".into())}}
pub(crate) fn smoothing_number(value:&Value)->Result<Option<f64>,String>{
    let n=match value {Value::Null=>Some(0.),Value::Bool(b)=>Some(if *b{1.}else{0.}),Value::Number(n)=>n.as_f64(),Value::String(s)=>{let s=s.trim();if s.is_empty(){Some(0.)}else if let Some((digits,radix))=s.strip_prefix("0x").or_else(||s.strip_prefix("0X")).map(|x|(x,16)).or_else(||s.strip_prefix("0b").or_else(||s.strip_prefix("0B")).map(|x|(x,2))).or_else(||s.strip_prefix("0o").or_else(||s.strip_prefix("0O")).map(|x|(x,8))){if digits.is_empty(){None}else{digits.chars().try_fold(0.,|n,c|c.to_digit(radix).map(|d|n*radix as f64+d as f64))}}else{s.parse::<f64>().ok()}},Value::Array(_)|Value::Object(_)=>return Err("mask: unsupported smoothing value".into())};
    Ok(n.filter(|n|n.is_finite()))
}
/// The WebView loader accepts point arrays and legacy coordinate strings. It
/// drops malformed pairs before deciding whether a mask has enough points.
pub(crate) fn normalized_points(raw:Option<&Value>)->Result<Vec<(f64,f64)>,String>{
    let mut result=Vec::new();match raw {
        Some(Value::Array(items))=>{if items.len()>131_072{return Err("mask: point budget exceeded".into());}for p in items {if !p.is_object(){continue;}let x=match p.get("x"){Some(v)=>smoothing_number(v)?,None=>None};let y=match p.get("y"){Some(v)=>smoothing_number(v)?,None=>None};if let (Some(x),Some(y))=(x,y){result.push((x,y));}}},
        Some(Value::String(s))=>{if s.len()>4*1024*1024{return Err("mask: point string budget exceeded".into());}for chunk in s.split([';','\n']) {let mut parts=chunk.trim().split(|c:char|c==','||c.is_whitespace()).filter(|p|!p.is_empty());let (Some(x),Some(y))=(parts.next(),parts.next()) else{continue};let x=smoothing_number(&Value::String(x.to_owned()))?;let y=smoothing_number(&Value::String(y.to_owned()))?;if let (Some(x),Some(y))=(x,y){if result.len()>=131_072{return Err("mask: point budget exceeded".into());}result.push((x,y));}}},
        _=>{}
    }Ok(result)
}
fn item_number(item:&Value,key:&str)->Result<f64,String>{match item.get(key){None=>Ok(0.),Some(v)=>Ok(smoothing_number(v)?.unwrap_or(0.))}}
pub(crate) fn add_path(builder:&mut PathBuilder,item:&Value)->Result<(),String>{
    let kind=match item.get("kind").and_then(Value::as_str){Some("ellipse")=>"ellipse",Some("path")=>"path",_=>"rect"};
    if kind=="rect"||kind=="ellipse" {
        let (x,y,w,h)=(item_number(item,"x")?,item_number(item,"y")?,item_number(item,"width")?,item_number(item,"height")?);
        // Canvas rect() can be degenerate; it may still contribute a stroked
        // line, while its fill contributes no area.
        if kind=="rect" && (w==0.||h==0.) {let(x,y,xx,yy)=(as_f32(x)?,as_f32(y)?,as_f32(x+w)?,as_f32(y+h)?);builder.move_to(x,y);builder.line_to(xx,y);builder.line_to(xx,yy);builder.line_to(x,yy);builder.close();return Ok(());}
        // A zero-radius Canvas ellipse traces a degenerate line (or point),
        // not an error and not a filled area.
        if kind=="ellipse" && (w==0.||h==0.) {let(cx,cy)=((x+w/2.),(y+h/2.));builder.move_to(as_f32(cx+w.abs()/2.)?,as_f32(cy)?);if w==0. {builder.line_to(as_f32(cx)?,as_f32(cy+h.abs()/2.)?);builder.line_to(as_f32(cx)?,as_f32(cy-h.abs()/2.)?);}else{builder.line_to(as_f32(cx-w.abs()/2.)?,as_f32(cy)?);}builder.close();return Ok(());}
        // Canvas accepts negative rectangle dimensions; normalize for tiny-skia.
        let rect=Rect::from_xywh(as_f32(x.min(x+w))?,as_f32(y.min(y+h))?,as_f32(w.abs())?,as_f32(h.abs())?).ok_or("mask: invalid rectangle")?;
        if kind=="rect"{builder.push_rect(rect)}else{builder.push_oval(rect)}return Ok(());
    }
    if kind!="path"{return Err("mask: unsupported shape item".into());}
    let points=normalized_points(item.get("points"))?;
    if points.is_empty(){return Ok(());}let count=points.len();
    let closed=item.get("closed").and_then(Value::as_bool).unwrap_or(true);
    let legacy=item.get("smooth").and_then(Value::as_bool).unwrap_or(false);
    let strength=|i:usize|->Result<f64,String>{let value=match item.get("smoothPoints").and_then(Value::as_array).and_then(|a|a.get(i)){Some(v)=>smoothing_number(v)?,None=>None};Ok(value.unwrap_or(if legacy {100.} else {0.}).clamp(0.,100.)/100.)};
    builder.move_to(as_f32(points[0].0)?,as_f32(points[0].1)?);
    let segments=if count==1{0}else if closed{count}else{count-1};
    for i in 0..segments {
        let p1=points[i];let p2=points[(i+1)%count];let start=strength(i)?;let end=strength((i+1)%count)?;
        if start<=0.0001 && end<=0.0001 {builder.line_to(as_f32(p2.0)?,as_f32(p2.1)?);continue;}
        let p0=if closed||i>0{points[(i+count-1)%count]}else{p1};let p3=if closed||i+2<count{points[(i+2)%count]}else{p2};
        let c1=(p1.0+(p2.0-p0.0)*start/6.,p1.1+(p2.1-p0.1)*start/6.);
        let c2=(p2.0-(p3.0-p1.0)*end/6.,p2.1-(p3.1-p1.1)*end/6.);
        builder.cubic_to(as_f32(c1.0)?,as_f32(c1.1)?,as_f32(c2.0)?,as_f32(c2.1)?,as_f32(p2.0)?,as_f32(p2.1)?);
    }
    if closed {builder.close();}Ok(())
}
/// Mask is stored in canvas space at one pixel per canvas unit. Large projects
/// fail explicitly; this is an experimental memory budget, not a model limit.
pub fn rasterize_shape(shape:&Value,canvas:[f32;2])->Result<Image,String>{
    reject_meshed_shape(shape)?;
    let b=&shape["base"];let (x,y)=(number(b,"x")?,number(b,"y")?);let rad=number(b,"rotation")?.to_radians();
    let (sx,sy)=(number(b,"sizeX")?,number(b,"sizeY")?);let (kx,ky)=(number(b,"skewX")?.to_radians().tan(),number(b,"skewY")?.to_radians().tan());let(co,si)=(rad.cos(),rad.sin());
    let(a,bb,c,d)=(co*sx-si*sy*ky,si*sx+co*sy*ky,co*sx*kx-si*sy,si*sx*kx+co*sy);
    let (left,top)=(-number(&shape["pivot"],"x")?*number(shape,"width")?,-number(&shape["pivot"],"y")?*number(shape,"height")?);
    rasterize_with_matrix(shape,canvas,[a,bb,c,d,x+a*left+c*top,y+bb*left+d*top])
}
/// A per-window raster crop. The origin is in scene units; dimensions and
/// scales are in physical screen pixels. Regions may extend outside the scene,
/// which is essential when blur reaches the viewport from outside its edge.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct MaskRegion {origin:[f64;2],scale:[f64;2],size:[f32;2]}
impl MaskRegion {
    pub fn new(origin:[f64;2],scale:[f64;2],size:[u32;2])->Result<Self,String>{
        if origin.iter().any(|n|!n.is_finite()) || scale.iter().any(|n|!n.is_finite()||*n<=0.){return Err("mask region: invalid projection".into());}
        let size=[size[0] as f32,size[1] as f32];canvas_size(size)?;Ok(Self{origin,scale,size})
    }
    pub fn pixel_bytes(&self)->usize {(self.size[0] as usize)*(self.size[1] as usize)*4}
    /// Transform a world-space point to physical crop pixels without rounding.
    pub fn scene_pixel(&self,point:[f64;2])->Result<[f64;2],String>{
        let output=[(point[0]-self.origin[0])*self.scale[0],(point[1]-self.origin[1])*self.scale[1]];
        if output.iter().any(|n|!n.is_finite()){return Err("mask region: invalid position".into());}Ok(output)
    }
    /// Expand in physical pixels before rasterization: clipping first would
    /// discard off-screen mask coverage that must contribute to the blur.
    pub fn padded(&self,pixels:u32)->Result<Self,String>{
        let pad=pixels.checked_mul(2).ok_or("mask region: padding overflow")?;
        let w=(self.size[0] as u32).checked_add(pad).ok_or("mask region: padding overflow")?;
        let h=(self.size[1] as u32).checked_add(pad).ok_or("mask region: padding overflow")?;
        Self::new([self.origin[0]-pixels as f64/self.scale[0],self.origin[1]-pixels as f64/self.scale[1]],self.scale,[w,h])
    }
    pub fn dimensions(&self)->[u32;2]{[self.size[0] as u32,self.size[1] as u32]}
    /// The texture is addressed by normalized crop coordinates, not by the
    /// shared scene canvas. Values outside 0..1 are intentionally retained so
    /// a shader can treat them as transparent instead of clamping to an edge.
    pub fn scene_uv(&self,point:[f32;2])->Result<[f32;2],String>{
        let u=(point[0] as f64-self.origin[0])*self.scale[0]/self.size[0] as f64;let v=(point[1] as f64-self.origin[1])*self.scale[1]/self.size[1] as f64;Ok([as_f32(u)?,as_f32(v)?])
    }
    fn matrix(&self,m:[f64;6])->Result<[f64;6],String>{let x=self.scale[0];let y=self.scale[1];let result=[m[0]*x,m[1]*y,m[2]*x,m[3]*y,(m[4]-self.origin[0])*x,(m[5]-self.origin[1])*y];if result.iter().any(|n|!n.is_finite()){return Err("mask region: invalid matrix".into());}Ok(result)}
}
/// Rasterize a shape directly into a screen-space crop, including off-scene
/// content. This CPU primitive is not connected to the native preview yet.
pub fn rasterize_shape_region(shape:&Value,region:MaskRegion,values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    reject_meshed_shape(shape)?;
    let matrix=crate::frame_transform::Transform::from_frame(shape,values)?.matrix();rasterize_with_matrix(shape,region.size,region.matrix(matrix)?)
}
/// Rasterize a shape at its evaluated frame pose. It remains a CPU building
/// block; callers must stage GPU resources transactionally before display.
pub fn rasterize_frame(shape:&Value,canvas:[f32;2],values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    reject_meshed_shape(shape)?;
    let matrix=crate::frame_transform::Transform::from_frame(shape,values)?.matrix();
    rasterize_with_matrix(shape,canvas,matrix)
}
pub(crate) fn reject_meshed_shape(shape:&Value)->Result<(),String>{
    // A meshless vector shape cannot inherit deformation in WebView.
    if shape.get("artMesh").is_some_and(|v|!v.is_null()){return Err("mask: deformed shape not supported".into());}Ok(())
}
/// Build the bounded local alpha surface that a mesh-backed mask would sample.
/// This does not deform or publish it; the preview continues to reject meshes
/// until rasterization, animation, cache identity and GPU commit are integrated.
pub fn rasterize_mesh_mask_surface(shape:&Value)->Result<Image,String>{
    if shape.get("artMesh").is_none_or(|v|v.is_null()){return Err("mask: expected mesh-backed shape".into());}
    let w=number(shape,"width")?;let h=number(shape,"height")?;
    if w<=0.||h<=0.||w>8192.||h>8192.{return Err("mask: invalid mesh surface dimensions".into());}
    rasterize_with_matrix(shape,[w as f32,h as f32],[1.,0.,0.,1.,0.,0.])
}
fn rasterize_with_matrix(shape:&Value,canvas:[f32;2],matrix:[f64;6])->Result<Image,String>{
    let default=crate::shape_content::default_spec(shape);let spec=shape.get("shape").filter(|s|!s.is_null()).unwrap_or(&default);
    let items=spec.get("items").and_then(Value::as_array).or_else(||default.get("items").and_then(Value::as_array)).ok_or("mask: missing shape items")?;
    if items.len()>4096{return Err("mask: shape item budget exceeded".into());}let mut work=0usize;for item in items {let n=match item.get("points"){Some(Value::Array(a))=>a.len(),Some(Value::String(s))=>s.len(),_=>0};work=work.checked_add(n).filter(|n|*n<=4*1024*1024).ok_or("mask: shape point budget exceeded")?;}
    let mut pb=PathBuilder::new();for item in items {if item.is_object(){add_path(&mut pb,item)?;}}
    rasterize_path(canvas,matrix,pb,FillRule::EvenOdd)
}
/// Polygon masks live in the sprite's local coordinate system, even when the
/// sprite has a mesh. The original renderer uses the nonzero fill rule here.
pub fn rasterize_points(object:&Value,canvas:[f32;2],values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    let matrix=crate::frame_transform::Transform::from_frame(object,values)?.matrix();
    rasterize_points_with_matrix(object,canvas,matrix)
}
/// Rasterize polygon masks into a per-window crop before screen-pixel blur.
pub fn rasterize_points_region(object:&Value,region:MaskRegion,values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    let matrix=crate::frame_transform::Transform::from_frame(object,values)?.matrix();rasterize_points_with_matrix(object,region.size,region.matrix(matrix)?)
}
fn rasterize_points_with_matrix(object:&Value,canvas:[f32;2],matrix:[f64;6])->Result<Image,String>{
    let points=normalized_points(object.get("mask").and_then(|m|m.get("points")))?;
    if points.len()<3 {return Err("mask: invalid polygon length".into());}
    let mut pb=PathBuilder::new();for (i,(x,y)) in points.into_iter().enumerate(){if i==0{pb.move_to(as_f32(x)?,as_f32(y)?);}else{pb.line_to(as_f32(x)?,as_f32(y)?);}}pb.close();
    rasterize_path(canvas,matrix,pb,FillRule::Winding)
}
/// Rasterize an alpha-only image mask in object-local coordinates. RGB is not
/// used by the legacy image mask; alpha is premultiplied for tiny-skia.
pub fn rasterize_file(object:&Value,source:&Image,canvas:[f32;2],values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    let matrix=crate::frame_transform::Transform::from_frame(object,values)?.matrix();rasterize_file_with_matrix(object,source,canvas,matrix)
}
/// Rasterize image masks into a per-window crop before screen-pixel blur.
pub fn rasterize_file_region(object:&Value,source:&Image,region:MaskRegion,values:&std::collections::BTreeMap<String,f64>)->Result<Image,String>{
    let matrix=crate::frame_transform::Transform::from_frame(object,values)?.matrix();rasterize_file_with_matrix(object,source,region.size,region.matrix(matrix)?)
}
fn rasterize_file_with_matrix(object:&Value,source:&Image,canvas:[f32;2],matrix:[f64;6])->Result<Image,String>{
    let(cw,ch)=canvas_size(canvas)?;let (w,h)=(source.width,source.height);
    let len=(w as usize).checked_mul(h as usize).and_then(|n|n.checked_mul(4)).filter(|n|*n<=MAX_MASK_BYTES).ok_or("mask image exceeds memory budget")?;
    if w==0||h==0||source.rgba.len()!=len{return Err("invalid mask image".into());}
    let mut data=Vec::new();data.try_reserve_exact(len).map_err(|_|"mask image allocation failed")?;
    for px in source.rgba.chunks_exact(4){let a=px[3];data.extend_from_slice(&[a,a,a,a]);}
    let size=tiny_skia::IntSize::from_wh(w,h).ok_or("invalid mask image dimensions")?;let source=Pixmap::from_vec(data,size).ok_or("invalid mask image")?;
    let sx=number(object,"width")?/w as f64;let sy=number(object,"height")?/h as f64;
    let transform=Transform::from_row(as_f32(matrix[0]*sx)?,as_f32(matrix[1]*sx)?,as_f32(matrix[2]*sy)?,as_f32(matrix[3]*sy)?,as_f32(matrix[4])?,as_f32(matrix[5])?);
    let mut result=Pixmap::new(cw,ch).ok_or("mask allocation failed")?;let paint=tiny_skia::PixmapPaint{quality:tiny_skia::FilterQuality::Bilinear,..Default::default()};result.draw_pixmap(0,0,source.as_ref(),&paint,transform,None);
    Ok(Image{width:cw,height:ch,rgba:result.take()})
}
pub(crate) fn canvas_size(canvas:[f32;2])->Result<(u32,u32),String>{
    let (cw,ch)=(canvas[0].ceil(),canvas[1].ceil());
    if !cw.is_finite()||!ch.is_finite()||cw<=0.||ch<=0.||cw>8192.||ch>8192.||(cw as usize).checked_mul(ch as usize).and_then(|n|n.checked_mul(4)).is_none_or(|n|n>MAX_MASK_BYTES){return Err("mask exceeds preview memory budget".into());}Ok((cw as u32,ch as u32))
}
fn rasterize_path(canvas:[f32;2],matrix:[f64;6],pb:PathBuilder,rule:FillRule)->Result<Image,String>{
    let (cw,ch)=canvas_size(canvas)?;
    let transform=Transform::from_row(as_f32(matrix[0])?,as_f32(matrix[1])?,as_f32(matrix[2])?,as_f32(matrix[3])?,as_f32(matrix[4])?,as_f32(matrix[5])?);
    let mut pixmap=Pixmap::new(cw,ch).ok_or("mask allocation failed")?;
    if let Some(path)=pb.finish(){let mut paint=Paint::default();paint.set_color_rgba8(255,255,255,255);paint.anti_alias=true;pixmap.fill_path(&path,&paint,rule,transform,None);}
    Ok(Image{width:cw,height:ch,rgba:pixmap.take()})
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn mesh_mask_surface_uses_local_evenodd_geometry_and_ignores_visibility(){
    let mut shape=serde_json::json!({"width":10.2,"height":10,"artMesh":{},"deformParent":true,"shape":{"draw":false,"fill":"transparent","stroke":"red","strokeWidth":9,"items":[{"kind":"rect","x":0,"y":0,"width":10,"height":10},{"kind":"rect","x":3,"y":3,"width":4,"height":4}]}});
    let surface=rasterize_mesh_mask_surface(&shape).unwrap();assert_eq!((surface.width,surface.height),(11,10));let alpha=|x:usize,y:usize|surface.rgba[(y*11+x)*4+3];assert_eq!(alpha(1,1),255);assert_eq!(alpha(4,4),0);assert_eq!(alpha(10,4),0);shape["artMesh"]=Value::Null;assert!(rasterize_mesh_mask_surface(&shape).is_err());shape["artMesh"]=serde_json::json!({});shape["width"]=9000.into();assert!(rasterize_mesh_mask_surface(&shape).is_err());shape["width"]=0.into();assert!(rasterize_mesh_mask_surface(&shape).is_err());
 }
 #[test] fn mesh_mask_surface_samples_match_browser_reference(){
    // Pixel centers correspond to check-mask-browser-reference.mjs after its
    // sprite/shape translation by (10,4); rasterization remains CPU-only.
    let shape=serde_json::json!({"width":40,"height":32,"artMesh":{},"shape":{"draw":false,"fill":"transparent","stroke":"red","strokeWidth":9,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":32},{"kind":"rect","x":10,"y":8,"width":10,"height":10}]}});let image=rasterize_mesh_mask_surface(&shape).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*40+x)*4+3];assert_eq!([alpha(5,4),alpha(14,12),alpha(35,4)],[255,0,255]);
 }
 #[test] fn vector_shape_ignores_deform_parent_without_its_own_mesh(){
    let mut shape=serde_json::json!({"id":"shape","width":20,"height":20,"pivot":{"x":0,"y":0},"base":{"x":2,"y":3,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"shape":{"items":[{"kind":"rect","x":0,"y":0,"width":10,"height":15}]}});
    let base=rasterize_shape(&shape,[32.,32.]).unwrap();let region=MaskRegion::new([0.,0.],[2.,2.],[64,64]).unwrap();let normal=rasterize_shape_region(&shape,region,&Default::default()).unwrap();shape["deformParent"]=true.into();shape["deformSources"]=serde_json::json!(["parent"]);assert_eq!(rasterize_shape(&shape,[32.,32.]).unwrap().rgba,base.rgba);assert_eq!(rasterize_shape_region(&shape,region,&Default::default()).unwrap().rgba,normal.rgba);shape["artMesh"]=serde_json::json!({});assert!(rasterize_shape(&shape,[32.,32.]).is_err());assert!(rasterize_shape_region(&shape,region,&Default::default()).is_err());
 }
 #[test] fn window_crop_uv_mapping_keeps_outside_coordinates(){
    let region=MaskRegion::new([-10.,-5.],[2.,4.],[80,40]).unwrap();assert_eq!(region.scene_uv([-10.,-5.]).unwrap(),[0.,0.]);assert_eq!(region.scene_uv([30.,5.]).unwrap(),[1.,1.]);assert_eq!(region.scene_uv([-30.,10.]).unwrap(),[-0.5,1.5]);assert!(region.scene_uv([f32::NAN,0.]).is_err());
 }
 #[test] fn region_rasterization_preserves_offscene_content_and_screen_scale(){
    let object=serde_json::json!({"width":20,"height":32,"pivot":{"x":0,"y":0},"base":{"x":-5,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"mask":{"points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":32},{"x":0,"y":32}]}});
    let region=MaskRegion::new([-10.,0.],[2.,2.],[100,96]).unwrap();let image=rasterize_points_region(&object,region,&Default::default()).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*100+x)*4+3];assert_eq!(alpha(5,40),0);assert_eq!(alpha(15,40),255);assert_eq!(alpha(55,40),0);
    let source=Image{width:1,height:1,rgba:vec![255;4]};let file=rasterize_file_region(&object,&source,region,&Default::default()).unwrap();assert_eq!(file.rgba[(40*100+15)*4+3],255);assert_eq!(file.rgba[(40*100+55)*4+3],0);
    let mut shape=object.clone();shape["shape"]=serde_json::json!({"items":[{"kind":"rect","x":0,"y":0,"width":20,"height":32}]});let mask=rasterize_shape_region(&shape,region,&Default::default()).unwrap();assert_eq!(mask.rgba[(40*100+15)*4+3],255);assert_eq!(mask.rgba[(40*100+55)*4+3],0);
    assert!(MaskRegion::new([f64::NAN,0.],[1.,1.],[100,100]).is_err());assert!(MaskRegion::new([0.,0.],[0.,1.],[100,100]).is_err());assert!(MaskRegion::new([0.,0.],[1.,1.],[9000,100]).is_err());
 }
 #[test] fn screen_space_blur_agrees_with_chromium_edge_at_two_zooms(){
    let object=serde_json::json!({"width":40,"height":32,"pivot":{"x":0,"y":0},"base":{"x":10,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"mask":{"points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":32},{"x":0,"y":32}]}});let expected=[254i16,220,143,112,35,1];
    for zoom in [1u32,2] {let region=MaskRegion::new([0.,0.],[zoom as f64,zoom as f64],[80*zoom,48*zoom]).unwrap();let image=rasterize_points_region(&object,region,&Default::default()).unwrap();let blur=crate::mask_blur::gaussian_alpha(&image,3.).unwrap();for(dx,want)in [-8i32,-4,-1,0,3,7].into_iter().zip(expected){let x=(30*zoom) as i32+dx;let y=20*zoom;let a=blur.rgba[((y*80*zoom+x as u32)*4+3) as usize] as i16;assert!((a-want).abs()<=7,"zoom={zoom} x={x}: {a} vs {want}");}}
 }
 #[test] fn image_mask_uses_only_alpha_and_follows_sprite_transform(){
    let object=serde_json::json!({"width":8,"height":8,"pivot":{"x":0,"y":0},"base":{"x":2,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1}});
    let source=Image{width:2,height:1,rgba:vec![0,0,0,255,255,255,255,0]};let values=std::collections::BTreeMap::from([("x".into(),2.)]);let image=rasterize_file(&object,&source,[20.,20.],&values).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*20+x)*4+3];assert_eq!(alpha(1,4),0);assert!(alpha(5,4)>200);assert!(alpha(11,4)<55);
    assert!(rasterize_file(&object,&Image{width:2,height:2,rgba:vec![]},[20.,20.],&values).is_err());assert!(rasterize_file(&object,&source,[0.,20.],&values).is_err());
 }
 #[test] fn polygon_tracks_sprite_transform_and_rejects_bad_points(){
    let mut o=serde_json::json!({"width":10,"height":10,"pivot":{"x":0,"y":0},"base":{"x":2,"y":3,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"mask":{"points":[{"x":0,"y":0},{"x":5,"y":0},{"x":5,"y":5},{"x":0,"y":5}]},"artMesh":{"schema":1}});
    let values=std::collections::BTreeMap::from([("x".into(),3.),("visible".into(),0.)]);let image=rasterize_points(&o,[16.,16.],&values).unwrap();let a=|x:usize,y:usize|image.rgba[(y*16+x)*4+3];assert_eq!(a(3,4),0);assert_eq!(a(6,4),255);assert_eq!(a(12,4),0);
    o["mask"]["points"][1]["x"]="bad".into();assert!(rasterize_points(&o,[16.,16.],&values).is_ok());o["mask"]["points"][2]["x"]="bad".into();assert!(rasterize_points(&o,[16.,16.],&values).is_err());assert!(rasterize_points(&o,[0.,16.],&values).is_err());
 }
 #[test] fn frame_mask_moves_with_shape_even_if_visible_zero(){
    let shape=serde_json::json!({"width":10,"height":10,"pivot":{"x":0,"y":0},"base":{"x":3,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"shape":{"items":[{"kind":"rect","x":0,"y":0,"width":4,"height":4}]}});
    let values=std::collections::BTreeMap::from([("x".into(),5.),("visible".into(),0.)]);
    let image=rasterize_frame(&shape,[16.,16.],&values).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*16+x)*4+3];
    assert_eq!(alpha(4,3),0);assert_eq!(alpha(9,3),255);assert_eq!(alpha(15,15),0);
 }
 #[test] fn degenerate_rect_is_accepted_without_inventing_area(){
    let mut b=PathBuilder::new();add_path(&mut b,&serde_json::json!({"kind":"rect","x":2,"y":3,"width":0,"height":4})).unwrap();let path=b.finish().unwrap();let bounds=path.bounds();assert_eq!((bounds.left(),bounds.right(),bounds.top(),bounds.bottom()),(2.,2.,3.,7.));
 }
 #[test] fn zero_radius_ellipses_are_valid_degenerate_paths(){
    for item in [serde_json::json!({"kind":"ellipse","x":2,"y":3,"width":0,"height":4}),serde_json::json!({"kind":"ellipse","x":2,"y":3,"width":4,"height":0})] {let mut b=PathBuilder::new();add_path(&mut b,&item).unwrap();let image=rasterize_path([12.,12.],[1.,0.,0.,1.,0.,0.],b,FillRule::EvenOdd).unwrap();assert!(image.rgba.chunks_exact(4).all(|px|px[3]==0));}
 }
 #[test] fn unknown_item_kind_and_numeric_strings_use_legacy_defaults(){
    let item=serde_json::json!({"kind":"unknown","x":"2","y":null,"width":"4","height":3});let mut b=PathBuilder::new();add_path(&mut b,&item).unwrap();let path=b.finish().unwrap();let bounds=path.bounds();assert_eq!((bounds.left(),bounds.top(),bounds.right(),bounds.bottom()),(2.,0.,6.,3.));
 }
 #[test] fn point_strings_and_malformed_pairs_follow_legacy_normalization(){
    assert_eq!(normalized_points(Some(&serde_json::json!("1,2; 0x10,3\n-4 5; bad,9; 7"))).unwrap(),vec![(1.,2.),(16.,3.),(-4.,5.)]);let points=serde_json::json!([{"x":"2","y":null},{"x":"bad","y":1},{"x":true,"y":"3.5"},null]);assert_eq!(normalized_points(Some(&points)).unwrap(),vec![(2.,0.),(1.,3.5)]);
 }
 #[test] fn smoothing_null_and_small_strength_match_legacy_path_tracing(){
    let mut item=serde_json::json!({"kind":"path","points":[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":10}],"closed":false,"smooth":true,"smoothPoints":[null,"",false]});let path=|v:&Value|{let mut b=PathBuilder::new();add_path(&mut b,v).unwrap();b.finish().unwrap()};let straight=path(&item);assert!(!straight.segments().any(|s|matches!(s,tiny_skia::PathSegment::CubicTo(..))));
    item["smoothPoints"]=serde_json::json!([0.005,0.005,0.005]);let tiny=path(&item);assert!(!tiny.segments().any(|s|matches!(s,tiny_skia::PathSegment::CubicTo(..))));item["smoothPoints"]=serde_json::json!(["50",0,0]);assert!(path(&item).segments().any(|s|matches!(s,tiny_skia::PathSegment::CubicTo(..))));item["smoothPoints"]=serde_json::json!([[50]]);let mut b=PathBuilder::new();assert!(add_path(&mut b,&item).is_err());
 }
 #[test] fn shape_mask_defaults_to_object_rectangle(){
    let shape=serde_json::json!({"width":4,"height":4,"pivot":{"x":0,"y":0},"base":{"x":2,"y":3,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1}});let image=rasterize_shape(&shape,[12.,12.]).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*12+x)*4+3];assert_eq!(alpha(3,4),255);assert_eq!(alpha(8,4),0);
 }
 #[test] fn shape_evenodd_masks_and_transform(){
    let shape=serde_json::json!({"width":10,"height":10,"pivot":{"x":0,"y":0},"base":{"x":3,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0},"shape":{"items":[{"kind":"rect","x":0,"y":0,"width":8,"height":8},{"kind":"rect","x":2,"y":2,"width":4,"height":4}]}});
    let image=rasterize_shape(&shape,[16.,16.]).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*16+x)*4+3];
    assert_eq!(alpha(0,0),0);assert_eq!(alpha(4,3),255);assert_eq!(alpha(6,5),0);assert_eq!(alpha(14,14),0);
 }
}
