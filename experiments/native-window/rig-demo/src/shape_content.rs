//! Bounded local surface for mesh-backed shapes in the experimental preview.
//! Unsupported/contextual CSS colors fail closed.
use crate::{project_images::Image,static_masks};
use serde_json::Value;
use tiny_skia::{FillRule,Paint,PathBuilder,Pixmap,Stroke,Transform};
const MAX_BYTES:usize=64*1024*1024;
/// Parse the browser-facing common CSS color forms. Unrecognized and contextual
/// colors fail closed; this does not claim display-profile color parity.
fn color(value:&str)->Result<[u8;4],String>{
    let value=value.trim();if value.is_empty()||value.len()>256||!value.is_ascii(){return Err("unsupported shape color".into());}
    let lower=value.to_ascii_lowercase();
    let hex=lower.starts_with('#');let named=lower.bytes().all(|b|b.is_ascii_alphabetic()) && !(matches!(lower.len(),3|4|6|8)&&lower.bytes().all(|b|b.is_ascii_hexdigit()));
    let functional=["rgb(","rgba(","hsl(","hsla(","hwb(","lab(","lch(","oklab(","oklch(","color("].iter().any(|prefix|lower.starts_with(prefix));
    if !hex&&!named&&!functional{return Err("unsupported shape color".into());}
    csscolorparser::parse(&lower).map(|c|c.to_rgba8()).map_err(|_|"invalid shape color".into())
}
// WebView's normalizeShape replaces non-string styles with defaults; empty
// fill is handled separately, while an empty stroke means no stroke.
fn text<'a>(spec:&'a Value,key:&str,default:&'static str)->Result<&'a str,String>{Ok(spec.get(key).and_then(Value::as_str).unwrap_or(default))}
fn stroke_width(spec:&Value)->Result<f64,String>{
    let width=match spec.get("strokeWidth"){None=>0.,Some(v)=>static_masks::smoothing_number(v)?.unwrap_or(0.)}.max(0.);
    if width>10_000. {return Err("invalid shape stroke width".into());}Ok(width)
}
pub(crate) fn default_spec(object:&Value)->Value {serde_json::json!({"draw":true,"fill":"#6bc0aa","stroke":"#e8eef4","strokeWidth":0,"items":[{"kind":"rect","x":0,"y":0,"width":object.get("width"),"height":object.get("height")} ]})}
fn paint(c:[u8;4])->Paint<'static>{let mut p=Paint::default();p.set_color_rgba8(c[0],c[1],c[2],c[3]);p.anti_alias=true;p}
pub fn rasterize(object:&Value)->Result<Image,String>{rasterize_with_budget(object,MAX_BYTES)}
pub(crate) fn rasterize_with_budget(object:&Value,budget:usize)->Result<Image,String>{rasterize_at(object,None,budget)}
/// Rasterize a vector shape with enough local-space padding to include contours
/// and joins outside the object's box. Pixel resolution is one canvas unit;
/// unlike Canvas vector drawing, zoom-dependent pixel parity is not guaranteed.
pub fn rasterize_expanded(object:&Value)->Result<(Image,[f64;4]),String>{rasterize_expanded_with_budget(object,MAX_BYTES)}
pub(crate) fn rasterize_expanded_with_budget(object:&Value,budget:usize)->Result<(Image,[f64;4]),String>{
    let default=default_spec(object);let spec=object.get("shape").filter(|v|!v.is_null()).unwrap_or(&default);
    let items=spec.get("items").and_then(Value::as_array).or_else(||default.get("items").and_then(Value::as_array)).ok_or("shape items missing")?;if items.len()>4096{return Err("shape raster work budget exceeded".into());}
    let mut count=0usize;let mut bounds:Option<[f64;4]>=None;
    for item in items {if !item.is_object(){continue;}count=count.checked_add(match item.get("points"){Some(Value::Array(a))=>a.len(),Some(Value::String(s))=>s.len(),_=>0}).filter(|n|*n<=4*1024*1024).ok_or("shape point budget exceeded")?;let mut b=PathBuilder::new();static_masks::add_path(&mut b,item)?;if let Some(path)=b.finish(){let r=path.bounds();let next=[r.left() as f64,r.top() as f64,r.right() as f64,r.bottom() as f64];bounds=Some(match bounds {None=>next,Some(a)=>[a[0].min(next[0]),a[1].min(next[1]),a[2].max(next[2]),a[3].max(next[3])]});}}
    let Some([left,top,right,bottom])=bounds else {let im=rasterize_with_budget(object,budget)?;let rect=[0.,0.,im.width as f64,im.height as f64];return Ok((im,rect));};
    let sw=stroke_width(spec)?;
    // Miter limit 10 permits a join up to five stroke widths from its path.
    let pad=if text(spec,"stroke","#e8eef4")?.is_empty(){2.}else{5.*sw+2.};
    let (x,y,r,b)=((left-pad).floor(),(top-pad).floor(),(right+pad).ceil(),(bottom+pad).ceil());let(width,height)=(r-x,b-y);
    if ![x,y,r,b,width,height].iter().all(|n|n.is_finite()&&n.abs()<=1_000_000.)||width<=0.||height<=0.||width>8192.||height>8192.{return Err("shape surface exceeds preview memory budget".into());}
    let rect=[x,y,r,b];Ok((rasterize_at(object,Some(rect),budget)?,rect))
}
fn rasterize_at(object:&Value,rect:Option<[f64;4]>,budget:usize)->Result<Image,String>{
    let dimension=|key:&str|->Result<u32,String>{let n=object.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()&&*v>0.&&*v<=8192.).ok_or("invalid shape dimension")?;Ok(n.ceil() as u32)};
    let (original_w,original_h)=(dimension("width")?,dimension("height")?);let rect=rect.unwrap_or([0.,0.,original_w as f64,original_h as f64]);let (w,h)=((rect[2]-rect[0]) as u32,(rect[3]-rect[1]) as u32);if w==0||h==0||(w as usize).checked_mul(h as usize).and_then(|n|n.checked_mul(4)).is_none_or(|n|n>MAX_BYTES||n>budget){return Err("shape surface exceeds preview memory budget".into());}
    let default=default_spec(object);let spec=object.get("shape").filter(|v|!v.is_null()).unwrap_or(&default);
    // WebView normalizes anything other than the literal false to true.
    let draw=spec.get("draw")!=Some(&Value::Bool(false));
    if draw {
        let items=spec.get("items").and_then(Value::as_array).or_else(||default.get("items").and_then(Value::as_array)).ok_or("shape items missing")?;
        if items.len()>4096||(w as usize).checked_mul(h as usize).and_then(|n|n.checked_mul(items.len())).is_none_or(|n|n>100_000_000){return Err("shape raster work budget exceeded".into());}
        let mut point_count=0usize;for item in items {point_count=point_count.checked_add(match item.get("points"){Some(Value::Array(a))=>a.len(),Some(Value::String(s))=>s.len(),_=>0}).filter(|n|*n<=4*1024*1024).ok_or("shape point budget exceeded")?;}
    }
    let mut pixmap=Pixmap::new(w,h).ok_or("shape surface allocation failed")?;
    if draw {
        let fill=text(spec,"fill","#6bc0aa")?;let fill=if fill.is_empty(){"#6bc0aa"}else{fill};let stroke=text(spec,"stroke","#e8eef4")?;
        let fill=Some(paint(color(fill)?));
        let sw=stroke_width(spec)?;
        let stroke_paint=if sw>0.&&!stroke.is_empty(){Some(paint(color(stroke)?))}else{None};let stroke_style=Stroke{width:sw as f32,miter_limit:10.,..Default::default()};
        let items=spec.get("items").and_then(Value::as_array).or_else(||default.get("items").and_then(Value::as_array)).ok_or("shape items missing")?;
        let transform=Transform::from_translate(-rect[0] as f32,-rect[1] as f32);
        for item in items {if !item.is_object(){continue;}let mut builder=PathBuilder::new();static_masks::add_path(&mut builder,item)?;if let Some(path)=builder.finish(){if let Some(fill)=&fill{pixmap.fill_path(&path,fill,FillRule::Winding,transform,None);}if let Some(stroke)=&stroke_paint{pixmap.stroke_path(&path,stroke,&stroke_style,transform,None);}}}
    }
    // tiny-skia owns premultiplied RGBA; the rest of the native image pipeline
    // expects straight RGBA and performs blending at upload/render time.
    let mut rgba=pixmap.take();for p in rgba.chunks_exact_mut(4){let a=p[3] as u32;if a==0{p[0]=0;p[1]=0;p[2]=0;}else{for c in &mut p[..3]{*c=((*c as u32*255+a/2)/a).min(255) as u8;}}}
    Ok(Image{width:w,height:h,rgba})
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn shape_style_uses_webview_scalar_normalization(){
    let base=serde_json::json!({"width":10,"height":10,"shape":{"fill":"#6bc0aa","stroke":"#e8eef4","strokeWidth":2,"items":[{"kind":"rect","x":2,"y":2,"width":6,"height":6}]}});let reference=rasterize(&base).unwrap();let expanded=rasterize_expanded(&base).unwrap();
    let mut values=base.clone();values["shape"]["fill"]=true.into();values["shape"]["stroke"]=123.into();values["shape"]["strokeWidth"]="2".into();assert_eq!(rasterize(&values).unwrap().rgba,reference.rgba);let actual=rasterize_expanded(&values).unwrap();assert_eq!(actual.1,expanded.1);assert_eq!(actual.0.rgba,expanded.0.rgba);
    for (v,expected) in [(serde_json::json!(null),0.),(serde_json::json!(true),1.),(serde_json::json!(false),0.),(serde_json::json!("0x10"),16.),(serde_json::json!("bad"),0.),(serde_json::json!(-7),0.)]{values["shape"]["strokeWidth"]=v;assert_eq!(stroke_width(&values["shape"]).unwrap(),expected);}
    values["shape"]["strokeWidth"]="10001".into();assert!(rasterize(&values).is_err());values["shape"]["strokeWidth"]=serde_json::json!({});assert!(rasterize(&values).is_err());
 }
 #[test] fn shape_work_is_bounded_before_surface_allocation(){
    let item=serde_json::json!({"kind":"rect","x":0,"y":0,"width":1,"height":1});let mut object=serde_json::json!({"width":1000,"height":1000,"shape":{"draw":true,"items":vec![item;101]}});
    assert!(rasterize(&object).unwrap_err().contains("work budget"));object["shape"]["draw"]=false.into();assert_eq!(rasterize(&object).unwrap().rgba.len(),4_000_000);
    object["width"]=1.into();object["height"]=1.into();object["shape"]["draw"]=true.into();object["shape"]["items"]=serde_json::json!([{ "kind":"path", "points":"x".repeat(4*1024*1024+1)}]);assert!(rasterize(&object).unwrap_err().contains("point budget"));
 }
 #[test] fn shape_surface_checks_remaining_budget_for_both_layouts(){
    let object=serde_json::json!({"width":10,"height":10,"shape":{"items":[{"kind":"rect","x":0,"y":0,"width":10,"height":10}],"stroke":""}});
    assert!(rasterize_with_budget(&object,399).is_err());assert_eq!(rasterize_with_budget(&object,400).unwrap().rgba.len(),400);
    assert!(rasterize_expanded_with_budget(&object,783).is_err());let (image,rect)=rasterize_expanded_with_budget(&object,784).unwrap();assert_eq!(rect,[-2.,-2.,12.,12.]);assert_eq!(image.rgba.len(),784);
    let mut empty=object.clone();empty["shape"]["items"]=serde_json::json!([]);assert!(rasterize_expanded_with_budget(&empty,399).is_err());assert_eq!(rasterize_expanded_with_budget(&empty,400).unwrap().0.rgba.len(),400);
 }
 #[test] fn expanded_surface_retains_outside_contours_without_clipping(){
    let object=serde_json::json!({"width":10,"height":10,"shape":{"draw":true,"fill":"#00ff00","stroke":"","strokeWidth":0,"items":[{"kind":"rect","x":-5,"y":-5,"width":4,"height":4}]}});let (image,rect)=rasterize_expanded(&object).unwrap();assert_eq!(rect,[-7.,-7.,1.,1.]);assert_eq!((image.width,image.height),(8,8));let offset=(3*8+3)*4;assert_eq!(&image.rgba[offset..offset+4],&[0,255,0,255]);
    let mut bad=object.clone();bad["shape"]["items"][0]["x"]=2_000_000.into();assert!(rasterize_expanded(&bad).is_err());
 }
 #[test] fn missing_shape_uses_default_rectangle(){let o=serde_json::json!({"width":4,"height":4});let image=rasterize(&o).unwrap();assert_eq!(&image.rgba[0..4],&[107,192,170,255]);let (expanded,rect)=rasterize_expanded(&o).unwrap();assert_eq!(rect,[-2.,-2.,6.,6.]);assert_eq!(&expanded.rgba[(3*8+3)*4..(3*8+4)*4],&[107,192,170,255]);}
 #[test] fn empty_shape_spec_defaults_to_rect_but_empty_items_stay_empty(){let mut o=serde_json::json!({"width":4,"height":4,"shape":{}});assert_eq!(&rasterize(&o).unwrap().rgba[0..4],&[107,192,170,255]);o["shape"]["items"]=serde_json::json!([]);assert!(rasterize(&o).unwrap().rgba.iter().all(|n|*n==0));}
 #[test] fn rgba_color_formats_and_bad_values(){assert_eq!(color("#f08").unwrap(),[255,0,136,255]);assert_eq!(color("#1234").unwrap(),[17,34,51,68]);assert_eq!(color("#10203080").unwrap(),[16,32,48,128]);assert_eq!(color("red").unwrap(),[255,0,0,255]);assert_eq!(color("rgba(255, 0, 0, 0.5)").unwrap(),[255,0,0,128]);assert_eq!(color("transparent").unwrap(),[0,0,0,0]);assert!(color("#xyz").is_err());assert!(color("abc").is_err());assert!(color("hsv(0, 100%, 100%)").is_err());}
 #[test] fn stroke_uses_canvas_miter_and_rejects_bad_style(){
    let o=serde_json::json!({"width":10,"height":10,"shape":{"draw":true,"fill":"#ff0000","stroke":"#0000ff","strokeWidth":2,"items":[{"kind":"rect","x":2,"y":2,"width":6,"height":6}]}});let image=rasterize(&o).unwrap();let pixel=|x:usize,y:usize|&image.rgba[(y*10+x)*4..(y*10+x+1)*4];assert_eq!(pixel(4,4),&[255,0,0,255]);assert_eq!(pixel(2,4),&[0,0,255,255]);let mut bad=o.clone();bad["shape"]["stroke"]="not-a-color".into();assert!(rasterize(&bad).is_err());bad["shape"]["stroke"]="#0000ff".into();bad["shape"]["strokeWidth"]=(-1).into();bad["shape"]["draw"]="false".into();let clamped=rasterize(&bad).unwrap();assert_eq!(&clamped.rgba[(4*10+2)*4..(4*10+3)*4],&[255,0,0,255]);
 }
 #[test] fn separate_contours_fill_and_alpha_are_straight(){
    let o=serde_json::json!({"width":10,"height":10,"shape":{"draw":true,"fill":"#ff000080","stroke":"","strokeWidth":0,"items":[{"kind":"rect","x":1,"y":1,"width":5,"height":5},{"kind":"rect","x":3,"y":3,"width":5,"height":5}]}});let image=rasterize(&o).unwrap();let pixel=|x:usize,y:usize|&image.rgba[(y*10+x)*4..(y*10+x+1)*4];assert_eq!(pixel(0,0),&[0,0,0,0]);assert_eq!(pixel(2,2),&[255,0,0,128]);assert!(pixel(4,4)[3]>128);assert_eq!(pixel(4,4)[0],255);
    let mut hidden=o.clone();hidden["shape"]["draw"]=false.into();assert!(rasterize(&hidden).unwrap().rgba.iter().all(|x|*x==0));hidden["width"]=9000.into();assert!(rasterize(&hidden).is_err());
 }
}
