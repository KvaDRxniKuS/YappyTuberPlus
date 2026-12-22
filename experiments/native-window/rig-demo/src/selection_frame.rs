//! Approximate oriented sprite selection quad for the current evaluated frame.
//! Object transforms match playback; mesh extent expands the original sprite
//! rectangle, not an editable transform gizmo or a pixel silhouette.
use crate::{fixture_preview::Point,frame_transform::Transform,project_inspect::Inspection,static_project::StaticProject};
use rig_core::Frame;

fn corners(matrix:[f64;6],width:f64,height:f64,points:&[Point],mesh:bool)->Option<[[f32;2];4]> {
    if matrix.iter().any(|x|!x.is_finite()) || !width.is_finite() || !height.is_finite() || width<=0. || height<=0. {return None;}
    let [a,b,c,d,x,y]=matrix;let determinant=a*d-b*c;
    let (mut l,mut t,mut r,mut bottom)=(0f64,0f64,width,height);
    if mesh && determinant.abs()>1e-12 {
        for p in points {
            let (px,py)=(p.x as f64-x,p.y as f64-y);
            let (u,v)=((d*px-c*py)/determinant,(-b*px+a*py)/determinant);
            if !u.is_finite()||!v.is_finite(){return None;}
            l=l.min(u);t=t.min(v);r=r.max(u);bottom=bottom.max(v);
        }
    }
    let mut out=[[0f32;2];4];
    for (dst,(u,v)) in out.iter_mut().zip([(l,t),(r,t),(r,bottom),(l,bottom)]) {
        *dst=[(a*u+c*v+x) as f32,(b*u+d*v+y) as f32];if dst.iter().any(|n|!n.is_finite()){return None;}
    }
    Some(out)
}
pub fn selected(scene:&StaticProject,inspection:&Inspection,frame:&Frame,points:&[Point],index:usize)->Option<[[f32;2];4]> {
    let id=scene.draw_ids.get(index)?;let draw=scene.draws.get(index)?;
    let object=inspection.raw()["objects"].as_array()?.iter().find(|o|o["id"].as_str()==Some(id.as_str()))?;
    let values=frame.objects.get(id)?;let transform=Transform::from_frame(object,values).ok()?;
    let start=draw.first as usize;let end=start.checked_add(draw.count as usize)?;let points=points.get(start..end)?;
    corners(transform.matrix(),object["width"].as_f64()?,object["height"].as_f64()?,points,object.get("artMesh").is_some_and(|m|!m.is_null()))
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn rotation_skew_and_mesh_extent_stay_in_local_frame(){
    let m=[0.,1.,-1.,0.,20.,30.];let quad=corners(m,10.,5.,&[],true).unwrap();assert_eq!(quad,[[20.,30.],[20.,40.],[15.,40.],[15.,30.]]);
    let p=Point{x:20.,y:45.,color:[0.;4],uv:[0.;2]};let expanded=corners(m,10.,5.,&[p],true).unwrap();assert_eq!(expanded[1],[20.,45.]);
    let skew=corners([1.,0.,0.5,1.,0.,0.],10.,5.,&[],false).unwrap();assert_eq!(skew[2],[12.5,5.]);
    assert!(corners([f64::NAN,0.,0.,1.,0.,0.],1.,1.,&[],false).is_none());
 }
}
