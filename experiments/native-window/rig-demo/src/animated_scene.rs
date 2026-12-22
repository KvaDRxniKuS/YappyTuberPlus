//! Experimental canvas-space frame assembly; not connected to window drawing.
//! Draw ordering, dynamic masks and parent mesh deformation need their own
//! stages before this can replace the existing static preview.
use crate::{animated_meshes::AnimatedMeshes,fixture_preview::Point,frame_transform::Transform,project_inspect::Inspection,static_project::StaticProject};
use rig_core::{Frame,Vec2};
use std::collections::HashMap;

pub fn evaluate(scene:&StaticProject,inspection:&Inspection,meshes:&AnimatedMeshes,frame:&Frame)->Result<Vec<Point>,String> {
    if scene.draw_ids.len()!=scene.draws.len(){return Err("draw metadata mismatch".into());}
    let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
    let lookup:HashMap<&str,&serde_json::Value>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o))).collect();
    let shapes=meshes.evaluate(frame)?;
    let evaluated:HashMap<&str,_>=shapes.iter().map(|m|(m.id.as_str(),m)).collect();
    let mut result=scene.geometry.triangles.clone();
    for (draw,id) in scene.draws.iter().zip(&scene.draw_ids) {
        let object=lookup.get(id.as_str()).ok_or("draw object missing")?;
        let values=frame.objects.get(id).ok_or_else(||format!("object {id}: missing frame"))?;
        let t=Transform::from_frame(object,values)?;
        let strength=values.get("mask").copied().unwrap_or(1.);
        if !strength.is_finite(){return Err("nonfinite mask strength".into());}
        let strength=strength.clamp(0.,1.) as f32;
        let first=draw.first as usize;let end=first.checked_add(draw.count as usize).ok_or("invalid draw range")?;
        let points=result.get_mut(first..end).ok_or("invalid draw range")?;
        if let Some(mesh)=evaluated.get(id.as_str()).filter(|mesh|!mesh.triangles.is_empty()) {
            if mesh.triangles.len()!=points.len(){return Err("mesh draw topology mismatch".into());}
            for (point,&index) in points.iter_mut().zip(&mesh.triangles) {
                let pos=t.point(*mesh.targets.get(index).ok_or("invalid mesh index")?)?;
                point.x=pos.x as f32;point.y=pos.y as f32;point.color[3]=if t.visible{t.opacity}else{0.};
            }
        } else {
            if points.len()!=6{return Err("unsupported non-mesh draw".into());}
            let w=object["width"].as_f64().ok_or("invalid width")?;let h=object["height"].as_f64().ok_or("invalid height")?;
            for (point,(x,y)) in points.iter_mut().zip([(0.,0.),(w,0.),(w,h),(0.,0.),(w,h),(0.,h)]) {
                let p=t.point(Vec2{x,y})?;point.x=p.x as f32;point.y=p.y as f32;point.color[3]=if t.visible{t.opacity}else{0.};
            }
        }
        if points.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){return Err("frame exceeds rendering range".into());}
        // Project shader samples a canvas-space mask, independently of the
        // window's later projection. Preserve mode and alpha in B/A.
        for p in points {
            p.color[0]=p.x/scene.geometry.canvas[0].ceil();p.color[1]=p.y/scene.geometry.canvas[1].ceil();
            if p.color[2]>=0. {p.color[2]=if p.color[2]>0.5{4.+strength}else{2.+strength};}
        }
    }
    Ok(result)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn evaluated_state_and_object_transform_share_frame() {
        let bytes=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        let mut raw:serde_json::Value=serde_json::from_slice(bytes).unwrap();raw["objects"]=serde_json::json!([raw["objects"][0].clone()]);
        let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
        let scene=crate::static_project::from_inspection(&data).unwrap();let meshes=AnimatedMeshes::compile(&data).unwrap();
        let mut motion=crate::project_motion::ProjectMotion::from_inspection(&data).unwrap();
        let first=motion.tick(0.,Default::default()).unwrap();let later=motion.tick(std::f64::consts::PI/6.,Default::default()).unwrap();
        let a=evaluate(&scene,&data,&meshes,&first).unwrap();let b=evaluate(&scene,&data,&meshes,&later).unwrap();
        assert_eq!(a.len(),486);assert!((a[0].x-10.).abs()<1e-5);assert!((a[0].y-13.5).abs()<1e-5);assert!((b[0].y-17.).abs()<1e-5);
        assert_eq!(a[0].uv,b[0].uv);
    }
}
