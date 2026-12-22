//! Preview-only hit testing of the evaluated triangles, texture alpha and shape
//! masks. This approximates the current project shader on the CPU; sampling,
//! edge coverage and display pixels can still differ from GPU rasterization.
use crate::{fixture_preview::Point,project_images::Image,static_project::Draw};
use std::rc::Rc;

const HIT_ALPHA:f64=1.0/255.0;
/// Linear filtering with clamped edges, corresponding to the preview sampler.
fn alpha(image:&Image,u:f64,v:f64)->Result<f64,String> {
    let (w,h)=(image.width as usize,image.height as usize);
    if w==0 || h==0 || w.checked_mul(h).and_then(|n|n.checked_mul(4))!=Some(image.rgba.len()) || !u.is_finite() || !v.is_finite(){return Err("invalid pick image".into());}
    let px=u.clamp(0.,1.)*w as f64-0.5;let py=v.clamp(0.,1.)*h as f64-0.5;
    let (x0,y0)=(px.floor(),py.floor());let (fx,fy)=(px-x0,py-y0);
    let value=|x:f64,y:f64|image.rgba[((y.clamp(0.,(h-1) as f64) as usize)*w+x.clamp(0.,(w-1) as f64) as usize)*4+3] as f64/255.;
    let top=value(x0,y0)*(1.-fx)+value(x0+1.,y0)*fx;
    let bottom=value(x0,y0+1.)*(1.-fx)+value(x0+1.,y0+1.)*fx;
    Ok(top*(1.-fy)+bottom*fy)
}

/// `current_mask` resolves staged or committed animated masks, falling back to
/// the original scene image when no animated update exists. Selection never
/// mutates the project or a mask and uses actual frame draw order.
pub fn hit<'a>(draws:&[Draw],images:&'a [Rc<Image>],order:&[u32],points:&[Point],x:f64,y:f64,current_mask:impl Fn(u32)->Option<&'a Image>)->Result<Option<usize>,String>{
    if !x.is_finite() || !y.is_finite(){return Err("invalid pick position".into());}
    if order.len()!=draws.len(){return Err("invalid pick order".into());}
    for &i in order {
        let d=draws.get(i as usize).ok_or("invalid pick draw")?;
        let end=(d.first as usize).checked_add(d.count as usize).ok_or("invalid pick range")?;
        if d.count%3!=0 || end>points.len() || images.get(d.image as usize).is_none() || images.get(d.mask as usize).is_none(){return Err("invalid pick range or image".into());}
    }
    for &i in order.iter().rev() {
        let d=&draws[i as usize];let begin=d.first as usize;let end=begin+d.count as usize;
        for tri in points[begin..end].chunks_exact(3) {
            if tri.iter().all(|p|!p.color[3].is_finite() || p.color[3]<=0.) || tri.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){continue;}
            let cross=|a:&Point,b:&Point|((b.x as f64-a.x as f64)*(y-a.y as f64))-((b.y as f64-a.y as f64)*(x-a.x as f64));
            let (a,b,c)=(cross(&tri[0],&tri[1]),cross(&tri[1],&tri[2]),cross(&tri[2],&tri[0]));
            let area=(tri[1].x as f64-tri[0].x as f64)*(tri[2].y as f64-tri[0].y as f64)-(tri[1].y as f64-tri[0].y as f64)*(tri[2].x as f64-tri[0].x as f64);
            if area==0. || !((a>=0.&&b>=0.&&c>=0.)||(a<=0.&&b<=0.&&c<=0.)){continue;}
            let weights=[b/area,c/area,a/area];
            let interp=|f:fn(&Point)->f32|->f64{tri.iter().zip(weights).map(|(p,w)|f(p) as f64*w).sum()};
            let (u,v)=(interp(|p|p.uv[0]),interp(|p|p.uv[1]));let opacity=interp(|p|p.color[3]);
            let image=&images[d.image as usize];let mut result=alpha(image,u,v)?*opacity;
            let coverage=|uv:f64,n:u32| (uv*n as f64+0.5).clamp(0.,1.)*((1.-uv)*n as f64+0.5).clamp(0.,1.);
            result*=coverage(u,image.width)*coverage(v,image.height);
            let mode=tri[0].color[2] as f64;
            if !mode.is_finite() || !result.is_finite(){return Err("invalid pick attributes".into());}
            if mode>=0. {
                let (mu,mv)=(interp(|p|p.color[0]),interp(|p|p.color[1]));
                if !mu.is_finite()||!mv.is_finite(){return Err("invalid pick mask coordinates".into());}
                let mask=current_mask(d.mask).unwrap_or(images[d.mask as usize].as_ref());
                let mut m=if (0.0..1.0).contains(&mu) && (0.0..1.0).contains(&mv){alpha(mask,mu,mv)?}else{0.};
                if mode>=2. {let strength=if mode>=4. {m=1.-m;mode-4.}else{mode-2.};m=1.-strength.clamp(0.,1.)*(1.-m);}
                else if mode>0.5 {m=1.-m;}
                result*=m;
            }
            if result>HIT_ALPHA{return Ok(Some(i as usize));}
        }
    }
    Ok(None)
}
#[cfg(test)] mod tests {
 use super::*;
 fn point(x:f32,y:f32,a:f32)->Point {Point{x,y,color:[0.25,0.5,-1.,a],uv:[0.25,0.5]}}
 fn image(a:&[u8])->Rc<Image>{let mut rgba=Vec::new();for &a in a{rgba.extend([255,255,255,a]);}Rc::new(Image{width:a.len() as u32,height:1,rgba})}
 #[test] fn picks_topmost_visible_deformed_triangle_with_dynamic_order(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:0,mask:0}];let images=[image(&[255])];
    let mut pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    let pick=|order:&[u32],pts:&[Point],x|hit(&draws,&images,order,pts,x,1.,|_|None).unwrap();
    assert_eq!(pick(&[0,1],&pts,1.),Some(1));assert_eq!(pick(&[1,0],&pts,1.),Some(0));
    for p in &mut pts[3..]{p.color[3]=0.;}assert_eq!(pick(&[0,1],&pts,1.),Some(0));
    for p in &mut pts[0..3]{p.x+=20.;}assert_eq!(pick(&[0,1],&pts,1.),None);assert_eq!(pick(&[0,1],&pts,21.),Some(0));
 }
 #[test] fn transparent_pixels_masks_inversion_and_live_mask_are_considered(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:1,mask:2}];let images=[image(&[255]),image(&[0,255]),image(&[0])];
    let mut pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    let pick=|pts:&[Point],live:Option<&Image>|hit(&draws,&images,&[0,1],pts,1.,1.,|i|if i==2 {live}else{None}).unwrap();
    assert_eq!(pick(&pts,None),Some(0)); // top UV samples transparent texel
    for p in &mut pts[3..]{p.uv[0]=0.75;p.color[2]=3.;} // normal mask at full strength
    assert_eq!(pick(&pts,None),Some(0));
    let live=image(&[255]);assert_eq!(pick(&pts,Some(&live)),Some(1));
    for p in &mut pts[3..]{p.color[2]=5.;} // inverted mask
    assert_eq!(pick(&pts,Some(&live)),Some(0));assert_eq!(pick(&pts,None),Some(1));
    for p in &mut pts[3..]{p.color[2]=2.;} // zero mask strength
    assert_eq!(pick(&pts,None),Some(1));
    for p in &mut pts[3..]{p.uv[0]=-2.;}assert_eq!(pick(&pts,None),Some(0));
 }
 #[test] fn rejects_invalid_and_ignores_degenerate_triangles(){
    let mut draws=[Draw{first:0,count:3,image:0,mask:0}];let pts=vec![point(0.,0.,1.),point(1.,0.,1.),point(2.,0.,1.)];let imgs=[image(&[255])];
    assert_eq!(hit(&draws,&imgs,&[0],&pts,1.,0.,|_|None).unwrap(),None);assert!(hit(&draws,&imgs,&[1],&pts,0.,0.,|_|None).is_err());
    draws[0].first=u32::MAX;assert!(hit(&draws,&imgs,&[0],&pts,0.,0.,|_|None).is_err());assert!(hit(&draws,&imgs,&[0],&pts,f64::NAN,0.,|_|None).is_err());
 }
}
