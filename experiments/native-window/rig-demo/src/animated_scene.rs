//! Experimental canvas-space frame assembly; not connected to window drawing.
//! Draw ordering and masks use separate stages. Inherited mesh positions are
//! prepared on the CPU with bounded work; unsupported cases fail closed.
use crate::{animated_meshes::AnimatedMeshes,fixture_preview::Point,frame_transform::Transform,project_inspect::Inspection,static_project::StaticProject};
use rig_core::{Frame,Vec2};
use std::collections::HashMap;

pub fn evaluate(scene:&StaticProject,inspection:&Inspection,meshes:&AnimatedMeshes,frame:&Frame)->Result<Vec<Point>,String> {
    if scene.draw_ids.len()!=scene.draws.len()||scene.local_rects.len()!=scene.draws.len(){return Err("draw metadata mismatch".into());}
    let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
    let lookup:HashMap<&str,&serde_json::Value>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o))).collect();
    let shapes=meshes.evaluate(frame)?;
    let evaluated:HashMap<&str,_>=shapes.iter().map(|m|(m.id.as_str(),m)).collect();
    let mut result=scene.geometry.triangles.clone();
    for ((draw,id),rect) in scene.draws.iter().zip(&scene.draw_ids).zip(&scene.local_rects) {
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
            let mut world=Vec::with_capacity(mesh.targets.len());for &target in &mesh.targets {world.push(t.point(target)?);}
            if object.get("deformParent").and_then(serde_json::Value::as_bool)==Some(true) {
                let index=objects.iter().position(|o|o["id"].as_str()==Some(id.as_str())).ok_or("draw object missing")?;
                world=meshes.inherited_world(inspection,frame,index,&world)?;
            }
            for (point,&index) in points.iter_mut().zip(&mesh.triangles) {
                let pos=*world.get(index).ok_or("invalid mesh index")?;
                point.x=pos.x as f32;point.y=pos.y as f32;point.color[3]=if t.visible{t.opacity}else{0.};
            }
        } else {
            if points.len()!=6{return Err("unsupported non-mesh draw".into());}
            let w=object["width"].as_f64().ok_or("invalid width")?;let h=object["height"].as_f64().ok_or("invalid height")?;
            let [x0,y0,x1,y1]=rect.unwrap_or([0.,0.,w,h]);let mut quad=Vec::with_capacity(4);for (x,y) in [(x0,y0),(x1,y0),(x1,y1),(x0,y1)] {quad.push(t.point(Vec2{x,y})?);}
            if object.get("artMesh").is_some_and(|m|!m.is_null()) && object.get("deformParent").and_then(serde_json::Value::as_bool)==Some(true) {
                let index=objects.iter().position(|o|o["id"].as_str()==Some(id.as_str())).ok_or("draw object missing")?;
                quad=meshes.inherited_world(inspection,frame,index,&quad)?;
            }
            for (point,index) in points.iter_mut().zip([0,1,2,0,2,3]) {let p=quad[index];point.x=p.x as f32;point.y=p.y as f32;point.color[3]=if t.visible{t.opacity}else{0.};}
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
    #[test] fn cpu_frame_prepares_inherited_child_without_mutating_scene(){
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut parent=raw["objects"][0].clone();parent["id"]="source".into();parent["base"]["x"]=0.into();parent["base"]["y"]=0.into();parent["pivot"]=serde_json::json!({"x":0,"y":0});let mut child=parent.clone();child["id"]="child".into();child["parentId"]="source".into();let mut pose=serde_json::Map::new();for v in parent["artMesh"]["vertices"].as_array().unwrap(){pose.insert(v["id"].as_str().unwrap().to_owned(),serde_json::json!({"x":1,"y":0}));}parent["artPose"]=pose.into();raw["objects"]=serde_json::json!([parent,child]);let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let base=inspect(&raw);let scene=crate::static_project::from_inspection(&base).unwrap();let mut f=Frame::default();f.objects.insert("source".into(),Default::default());f.objects.insert("child".into(),Default::default());let meshes=AnimatedMeshes::compile(&base).unwrap();let before=evaluate(&scene,&base,&meshes,&f).unwrap();
        raw["objects"][1]["deformParent"]=true.into();let with_inheritance=inspect(&raw);let meshes=AnimatedMeshes::compile(&with_inheritance).unwrap();let after=evaluate(&scene,&with_inheritance,&meshes,&f).unwrap();let index=scene.draw_ids.iter().position(|id|id=="child").unwrap();let start=scene.draws[index].first as usize;assert!((after[start].x-before[start].x-1.).abs()<1e-5);assert_eq!(after[start].uv,before[start].uv);assert_ne!(scene.geometry.triangles[start].x,after[start].x);
        let inherited_scene=crate::static_project::from_inspection(&with_inheritance).unwrap();let inherited_index=inherited_scene.draw_ids.iter().position(|id|id=="child").unwrap();let inherited_start=inherited_scene.draws[inherited_index].first as usize;assert!((inherited_scene.geometry.triangles[inherited_start].x-after[start].x).abs()<1e-5);let actual=evaluate(&inherited_scene,&with_inheritance,&meshes,&f).unwrap();assert!((actual[inherited_start].x-after[start].x).abs()<1e-5);
        f.objects.get_mut("source").unwrap().insert("x".into(),10000.);let moved=evaluate(&inherited_scene,&with_inheritance,&meshes,&f).unwrap();assert!((moved[inherited_start].x-before[start].x).abs()<1e-5);f.objects.get_mut("source").unwrap().insert("x".into(),f64::NAN);assert!(evaluate(&inherited_scene,&with_inheritance,&meshes,&f).is_err());
    }
    #[test] fn meshed_shape_surface_reaches_animated_geometry(){
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut shape=raw["objects"][0].clone();shape["id"]="shape".into();shape["kind"]="shape".into();shape["image"]=serde_json::Value::Null;shape["width"]=10.into();shape["height"]=10.into();shape["pivot"]=serde_json::json!({"x":0,"y":0});shape["base"]["x"]=0.into();shape["base"]["y"]=0.into();shape["script"]="x = time * 5".into();shape["artPose"]=serde_json::json!({});shape["artMesh"]=serde_json::json!({"schema":1,"nextId":3,"vertices":[{"id":"v0","rest":{"x":0,"y":0},"uv":{"x":0,"y":0}},{"id":"v1","rest":{"x":10,"y":0},"uv":{"x":1,"y":0}},{"id":"v2","rest":{"x":0,"y":10},"uv":{"x":0,"y":1}}],"triangles":[["v0","v1","v2"]]});shape["shape"]=serde_json::json!({"draw":true,"fill":"#ff0000","stroke":"","strokeWidth":0,"items":[{"kind":"rect","x":0,"y":0,"width":10,"height":10}]});shape["mask"]=serde_json::json!({"kind":"file","file":"data:image/png;base64,!!","feather":10});raw["objects"]=serde_json::json!([shape]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();assert_eq!(scene.draws[0].mask,0);let image=&scene.images[scene.draws[0].image as usize];assert_eq!((image.width,image.height),(10,10));assert_eq!(&image.rgba[0..4],&[255,0,0,255]);let mesh=AnimatedMeshes::compile(&data).unwrap();let mut frame=Frame::default();frame.objects.insert("shape".into(),std::collections::BTreeMap::from([("x".into(),5.)]));let points=evaluate(&scene,&data,&mesh,&frame).unwrap();assert!((points[0].x-scene.geometry.triangles[0].x-5.).abs()<1e-5);
        let mut visibility=crate::preview_visibility::PreviewVisibility::new(&scene,&data).unwrap();assert!(visibility.row_item(0).unwrap().3);assert!(visibility.toggle_row(0));let mut hidden=points.clone();visibility.apply(&scene,&mut hidden).unwrap();assert!(hidden.iter().all(|p|p.color[3]==0.));
        let mut playback=crate::project_playback::ProjectPlayback::new(std::rc::Rc::new(scene),data).unwrap();let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(1.,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-5.).abs()<1e-5);
        let mut vector=raw.clone();vector["objects"][0]["artMesh"]=serde_json::Value::Null;let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&vector).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();assert_eq!(scene.local_rects[0],Some([-2.,-2.,12.,12.]));let mesh=AnimatedMeshes::compile(&data).unwrap();let mut frame=Frame::default();frame.objects.insert("shape".into(),std::collections::BTreeMap::from([("x".into(),5.)]));let points=evaluate(&scene,&data,&mesh,&frame).unwrap();assert!((points[0].x-scene.geometry.triangles[0].x-5.).abs()<1e-5);assert_eq!(crate::preview_hit::hit(&scene.draws,&scene.images,&[0],&points,10.,5.,|_|None).unwrap(),Some(0));assert_eq!(crate::preview_hit::hit(&scene.draws,&scene.images,&[0],&points,4.,-1.,|_|None).unwrap(),None);
    }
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
