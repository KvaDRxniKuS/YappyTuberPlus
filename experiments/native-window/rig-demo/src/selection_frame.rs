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
    sprite_quad(object,draw,frame,points)
}
fn sprite_quad(object:&serde_json::Value,draw:&crate::static_project::Draw,frame:&Frame,points:&[Point])->Option<[[f32;2];4]> {
    let values=frame.objects.get(object["id"].as_str()?)?;let transform=Transform::from_frame(object,values).ok()?;
    let start=draw.first as usize;let end=start.checked_add(draw.count as usize)?;let points=points.get(start..end)?;
    corners(transform.matrix(),object["width"].as_f64()?,object["height"].as_f64()?,points,object.get("artMesh").is_some_and(|m|!m.is_null()))
}

/// Shape content bounds reuse the same path builder as mask rasterization.
/// Tiny-skia bounds may include Bezier control points, so this is conservative.
fn shape_quad(object:&serde_json::Value,frame:&Frame)->Option<[[f32;2];4]> {
    if object.get("artMesh").is_some_and(|v|!v.is_null()) || object.get("deformParent").and_then(|v|v.as_bool())==Some(true){return None;}
    let spec=object.get("shape")?;let items=spec.get("items")?.as_array()?;let mut builder=tiny_skia::PathBuilder::new();
    for item in items {crate::static_masks::add_path(&mut builder,item).ok()?;}
    let path=builder.finish()?;let bounds=path.bounds();let pad=spec.get("strokeWidth").and_then(|v|v.as_f64()).unwrap_or(0.).max(0.)/2.;
    if !pad.is_finite(){return None;}
    let left=bounds.left() as f64-pad;let top=bounds.top() as f64-pad;let w=bounds.width() as f64+2.*pad;let h=bounds.height() as f64+2.*pad;
    let values=frame.objects.get(object.get("id")?.as_str()?)?;let matrix=Transform::from_frame(object,values).ok()?.matrix();
    let [a,b,c,d,x,y]=matrix;let mut out=[[0.;2];4];
    for (p,(u,v)) in out.iter_mut().zip([(left,top),(left+w,top),(left+w,top+h),(left,top+h)]) {
        *p=[(a*u+c*v+x) as f32,(b*u+d*v+y) as f32];if p.iter().any(|v|!v.is_finite()){return None;}
    }Some(out)
}
/// Read-only approximation: shape contour bounds or world AABB of available
/// descendant geometry. No selection frame is produced if any required
/// descendant geometry is unavailable; never fail the animation over an aid.
pub fn for_selection(scene:&StaticProject,inspection:&Inspection,frame:&Frame,points:&[Point],visibility:&crate::preview_visibility::PreviewVisibility)->Option<(String,[[f32;2];4])> {
    let id=visibility.selected_id(scene)?;
    if let Some(i)=visibility.selected_index(){return selected(scene,inspection,frame,points,i).map(|q|(id.to_owned(),q));}
    let (tree,index)=visibility.selected_tree()?;let node=tree.nodes().get(index)?;
    let objects=inspection.raw()["objects"].as_array()?;let by_id:std::collections::HashMap<&str,&serde_json::Value>=objects.iter().filter_map(|o|Some((o["id"].as_str()?,o))).collect();
    if node.kind=="shape" {return shape_quad(by_id.get(id)?,frame).map(|q|(id.to_owned(),q));}
    if node.kind!="group"{return None;}
    let mut bounds:Option<[f32;4]>=None;let descendants=tree.descendants(index)?;
    for index in descendants {let n=&tree.nodes()[index];if n.kind=="group" {continue;}
        let quad=if let Some(i)=n.draw_index {sprite_quad(by_id.get(n.id.as_str())?,scene.draws.get(i)?,frame,points)}else if n.kind=="shape" {shape_quad(by_id.get(n.id.as_str())?,frame)}else {None}?;
        for [x,y] in quad {if let Some(b)=&mut bounds {b[0]=b[0].min(x);b[1]=b[1].min(y);b[2]=b[2].max(x);b[3]=b[3].max(y);}else{bounds=Some([x,y,x,y]);}}
    }
    let [l,t,r,b]=bounds?;Some((id.to_owned(),[[l,t],[r,t],[r,b],[l,b]]))
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn shape_bounds_follow_rotation_offset_and_stroke(){
    let shape=serde_json::json!({"id":"s","width":100,"height":100,"pivot":{"x":0,"y":0},"base":{"x":20,"y":30,"rotation":90,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"shape":{"strokeWidth":2,"items":[{"kind":"rect","x":3,"y":4,"width":8,"height":10}]}});
    let mut frame=Frame::default();frame.objects.insert("s".into(),std::collections::BTreeMap::new());let q=shape_quad(&shape,&frame).unwrap();
    for (actual,expected) in q.iter().zip([[17.,32.],[17.,42.],[5.,42.],[5.,32.]]) {assert!((actual[0]-expected[0]).abs()<0.001 && (actual[1]-expected[1]).abs()<0.001);}
    let mut empty=shape.clone();empty["shape"]["items"]=serde_json::json!([]);assert!(shape_quad(&empty,&frame).is_none());
    let mut unsupported=shape;unsupported["deformParent"]=true.into();assert!(shape_quad(&unsupported,&frame).is_none());
 }
 #[test] fn group_bounds_and_selection_identity_follow_evaluated_children(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=p["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["parentId"]="group".into();
    let mut group=child.clone();group["id"]="group".into();group["kind"]="group".into();group["parentId"]=serde_json::Value::Null;group["image"]=serde_json::Value::Null;
    p["objects"]=serde_json::json!([group,child]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();
    let mut visibility=crate::preview_visibility::PreviewVisibility::new(&scene,&data).unwrap();assert!(visibility.select_row(0));
    let mut frame=Frame::default();frame.objects.insert(scene.draw_ids[0].clone(),std::collections::BTreeMap::new());
    let (id,quad)=for_selection(&scene,&data,&frame,&scene.geometry.triangles,&visibility).unwrap();assert_eq!(id,"group");assert!(quad[1][0]>quad[0][0]);
    frame.objects.get_mut(&scene.draw_ids[0]).unwrap().insert("x".into(),10.);let moved=for_selection(&scene,&data,&frame,&scene.geometry.triangles,&visibility).unwrap();assert!((moved.1[0][0]-quad[0][0]-10.).abs()<0.001);
    frame.objects.clear();assert!(for_selection(&scene,&data,&frame,&scene.geometry.triangles,&visibility).is_none());
 }
 #[test] fn rotation_skew_and_mesh_extent_stay_in_local_frame(){
    let m=[0.,1.,-1.,0.,20.,30.];let quad=corners(m,10.,5.,&[],true).unwrap();assert_eq!(quad,[[20.,30.],[20.,40.],[15.,40.],[15.,30.]]);
    let p=Point{x:20.,y:45.,color:[0.;4],uv:[0.;2]};let expanded=corners(m,10.,5.,&[p],true).unwrap();assert_eq!(expanded[1],[20.,45.]);
    let skew=corners([1.,0.,0.5,1.,0.,0.],10.,5.,&[],false).unwrap();assert_eq!(skew[2],[12.5,5.]);
    assert!(corners([f64::NAN,0.,0.,1.,0.,0.],1.,1.,&[],false).is_none());
 }
}
