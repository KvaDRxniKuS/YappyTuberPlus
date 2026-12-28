//! Bounded local shape surface for future drawable-shape rendering.
//! Not wired into scene admission; color syntax outside hex fails closed.
use crate::{project_images::Image,static_masks};
use serde_json::Value;
use tiny_skia::{FillRule,Paint,PathBuilder,Pixmap,Stroke,Transform};
const MAX_BYTES:usize=64*1024*1024;
fn color(value:&str)->Result<[u8;4],String>{
    let digits=value.strip_prefix('#').ok_or("unsupported shape color")?;
    let nibble=|c:u8|->Result<u8,String>{(c as char).to_digit(16).map(|n|n as u8).ok_or_else(||"invalid shape color".into())};
    let mut result=[0,0,0,255];let bytes=digits.as_bytes();match bytes.len(){
        3|4=>for i in 0..bytes.len(){let n=nibble(bytes[i])?;result[i]=n*17;},
        6|8=>for i in 0..bytes.len()/2{result[i]=nibble(bytes[i*2])?*16+nibble(bytes[i*2+1])?;},
        _=>return Err("unsupported shape color".into()),
    }Ok(result)
}
fn text<'a>(spec:&'a Value,key:&str,default:&'static str)->Result<&'a str,String>{match spec.get(key){None|Some(Value::Null)=>Ok(default),Some(v)=>v.as_str().ok_or_else(||format!("invalid shape {key}"))}}
fn paint(c:[u8;4])->Paint<'static>{let mut p=Paint::default();p.set_color_rgba8(c[0],c[1],c[2],c[3]);p.anti_alias=true;p}
pub fn rasterize(object:&Value)->Result<Image,String>{
    let dimension=|key:&str|->Result<u32,String>{let n=object.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()&&*v>0.&&*v<=8192.).ok_or("invalid shape dimension")?;Ok(n.ceil() as u32)};
    let(w,h)=(dimension("width")?,dimension("height")?);if (w as usize).checked_mul(h as usize).and_then(|n|n.checked_mul(4)).is_none_or(|n|n>MAX_BYTES){return Err("shape surface exceeds preview memory budget".into());}
    let spec=object.get("shape").filter(|v|!v.is_null()).ok_or("shape specification missing")?;
    let draw=match spec.get("draw"){None|Some(Value::Null)=>true,Some(v)=>v.as_bool().ok_or("invalid shape draw flag")?};
    let mut pixmap=Pixmap::new(w,h).ok_or("shape surface allocation failed")?;
    if draw {
        let fill=text(spec,"fill","#6bc0aa")?;let fill=if fill.is_empty(){"#6bc0aa"}else{fill};let stroke=text(spec,"stroke","#e8eef4")?;
        let fill=Some(paint(color(fill)?));
        let sw=match spec.get("strokeWidth"){None|Some(Value::Null)=>0.,Some(v)=>v.as_f64().filter(|n|n.is_finite()&&*n>=0.&&*n<=10000.).ok_or("invalid shape stroke width")?};
        let stroke_paint=if sw>0.&&!stroke.is_empty(){Some(paint(color(stroke)?))}else{None};let stroke_style=Stroke{width:sw as f32,miter_limit:10.,..Default::default()};
        let items=spec.get("items").and_then(Value::as_array).ok_or("shape items missing")?;
        if items.len()>4096||(w as usize).checked_mul(h as usize).and_then(|n|n.checked_mul(items.len())).is_none_or(|n|n>100_000_000){return Err("shape raster work budget exceeded".into());}
        let mut point_count=0usize;for item in items {point_count=point_count.checked_add(item.get("points").and_then(Value::as_array).map_or(0,Vec::len)).filter(|n|*n<=131_072).ok_or("shape point budget exceeded")?;}
        for item in items {let mut builder=PathBuilder::new();static_masks::add_path(&mut builder,item)?;if let Some(path)=builder.finish(){if let Some(fill)=&fill{pixmap.fill_path(&path,fill,FillRule::Winding,Transform::identity(),None);}if let Some(stroke)=&stroke_paint{pixmap.stroke_path(&path,stroke,&stroke_style,Transform::identity(),None);}}}
    }
    // tiny-skia owns premultiplied RGBA; the rest of the native image pipeline
    // expects straight RGBA and performs blending at upload/render time.
    let mut rgba=pixmap.take();for p in rgba.chunks_exact_mut(4){let a=p[3] as u32;if a==0{p[0]=0;p[1]=0;p[2]=0;}else{for c in &mut p[..3]{*c=((*c as u32*255+a/2)/a).min(255) as u8;}}}
    Ok(Image{width:w,height:h,rgba})
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn rgba_color_formats_and_bad_values(){assert_eq!(color("#f08").unwrap(),[255,0,136,255]);assert_eq!(color("#1234").unwrap(),[17,34,51,68]);assert_eq!(color("#10203080").unwrap(),[16,32,48,128]);assert!(color("red").is_err());assert!(color("#xyz").is_err());}
 #[test] fn stroke_uses_canvas_miter_and_rejects_bad_style(){
    let o=serde_json::json!({"width":10,"height":10,"shape":{"draw":true,"fill":"#ff0000","stroke":"#0000ff","strokeWidth":2,"items":[{"kind":"rect","x":2,"y":2,"width":6,"height":6}]}});let image=rasterize(&o).unwrap();let pixel=|x:usize,y:usize|&image.rgba[(y*10+x)*4..(y*10+x+1)*4];assert_eq!(pixel(4,4),&[255,0,0,255]);assert_eq!(pixel(2,4),&[0,0,255,255]);let mut bad=o.clone();bad["shape"]["stroke"]="not-a-color".into();assert!(rasterize(&bad).is_err());bad["shape"]["strokeWidth"]=(-1).into();assert!(rasterize(&bad).is_err());
 }
 #[test] fn separate_contours_fill_and_alpha_are_straight(){
    let o=serde_json::json!({"width":10,"height":10,"shape":{"draw":true,"fill":"#ff000080","stroke":"","strokeWidth":0,"items":[{"kind":"rect","x":1,"y":1,"width":5,"height":5},{"kind":"rect","x":3,"y":3,"width":5,"height":5}]}});let image=rasterize(&o).unwrap();let pixel=|x:usize,y:usize|&image.rgba[(y*10+x)*4..(y*10+x+1)*4];assert_eq!(pixel(0,0),&[0,0,0,0]);assert_eq!(pixel(2,2),&[255,0,0,128]);assert!(pixel(4,4)[3]>128);assert_eq!(pixel(4,4)[0],255);
    let mut hidden=o.clone();hidden["shape"]["draw"]=false.into();assert!(rasterize(&hidden).unwrap().rgba.iter().all(|x|*x==0));hidden["width"]=9000.into();assert!(rasterize(&hidden).is_err());
 }
}
