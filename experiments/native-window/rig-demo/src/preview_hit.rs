//! Preview-only triangle hit testing on evaluated canvas-space geometry.
//! Honors draw order and per-vertex opacity; does not sample image alpha or
//! masks, so it must not be presented as exact pixel picking.
use crate::{fixture_preview::Point,static_project::Draw};

pub fn hit(draws:&[Draw],order:&[u32],points:&[Point],x:f64,y:f64)->Result<Option<usize>,String>{
    if !x.is_finite() || !y.is_finite(){return Err("invalid pick position".into());}
    if order.len()!=draws.len(){return Err("invalid pick order".into());}
    for &i in order {
        let d=draws.get(i as usize).ok_or("invalid pick draw")?;
        let end=(d.first as usize).checked_add(d.count as usize).ok_or("invalid pick range")?;
        if d.count%3!=0 || end>points.len(){return Err("invalid pick range".into());}
    }
    for &i in order.iter().rev() {
        let d=&draws[i as usize];let begin=d.first as usize;let end=begin+d.count as usize;
        for tri in points[begin..end].chunks_exact(3) {
            if tri.iter().all(|p|!p.color[3].is_finite() || p.color[3]<=0.) || tri.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){continue;}
            let cross=|a:&Point,b:&Point|((b.x as f64-a.x as f64)*(y-a.y as f64))-((b.y as f64-a.y as f64)*(x-a.x as f64));
            let (a,b,c)=(cross(&tri[0],&tri[1]),cross(&tri[1],&tri[2]),cross(&tri[2],&tri[0]));
            let area=(tri[1].x as f64-tri[0].x as f64)*(tri[2].y as f64-tri[0].y as f64)-(tri[1].y as f64-tri[0].y as f64)*(tri[2].x as f64-tri[0].x as f64);
            if area!=0. && ((a>=0.&&b>=0.&&c>=0.)||(a<=0.&&b<=0.&&c<=0.)){return Ok(Some(i as usize));}
        }
    }
    Ok(None)
}
#[cfg(test)] mod tests {
 use super::*;
 fn point(x:f32,y:f32,a:f32)->Point {Point{x,y,color:[0.,0.,0.,a],uv:[0.,0.]}}
 #[test] fn picks_topmost_visible_deformed_triangle_with_dynamic_order(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:0,mask:0}];
    let mut pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    assert_eq!(hit(&draws,&[0,1],&pts,1.,1.).unwrap(),Some(1));assert_eq!(hit(&draws,&[1,0],&pts,1.,1.).unwrap(),Some(0));
    for p in &mut pts[3..]{p.color[3]=0.;}assert_eq!(hit(&draws,&[0,1],&pts,1.,1.).unwrap(),Some(0));
    for p in &mut pts[0..3]{p.x+=20.;}assert_eq!(hit(&draws,&[0,1],&pts,1.,1.).unwrap(),None);assert_eq!(hit(&draws,&[0,1],&pts,21.,1.).unwrap(),Some(0));
 }
 #[test] fn rejects_invalid_and_ignores_degenerate_triangles(){
    let mut draws=[Draw{first:0,count:3,image:0,mask:0}];let pts=vec![point(0.,0.,1.),point(1.,0.,1.),point(2.,0.,1.)];
    assert_eq!(hit(&draws,&[0],&pts,1.,0.).unwrap(),None);assert!(hit(&draws,&[1],&pts,0.,0.).is_err());
    draws[0].first=u32::MAX;assert!(hit(&draws,&[0],&pts,0.,0.).is_err());assert!(hit(&draws,&[0],&pts,f64::NAN,0.).is_err());
 }
}
