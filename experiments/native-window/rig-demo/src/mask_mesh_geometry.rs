//! CPU geometry preparation for a mesh-backed shape used as a mask.
//! This is an isolated building block: it does not rasterize, cache, publish,
//! or make mesh-backed masks available in the preview.
use crate::{animated_meshes::AnimatedMeshes,frame_transform::Transform,project_inspect::Inspection};
use rig_core::{Frame,Vec2};

pub struct MaskMeshGeometry {pub targets:Vec<Vec2>,pub uv:Vec<Vec2>,pub triangles:Vec<usize>}

// Conservative admission units for the otherwise repeated project-wide mesh
// compilation/evaluation and inherited point/face matching. This bounds input
// counts and script bytes before cloning meshes or parsing state scripts; it
// is not a complete byte bound or a timing prediction. Each candidate pays independently, including across windows.
pub(crate) fn estimated_work(inspection:&Inspection,object_index:usize)->Result<usize,String>{
    const LIMIT:usize=12_000_000;
    let objects=inspection.raw()["objects"].as_array().ok_or("mesh mask: missing objects")?;
    let target=objects.get(object_index).ok_or("mesh mask: missing shape")?;
    let mut work=objects.len();if work>LIMIT{return Err("mesh mask: geometry work budget exceeded".into());}
    let mut add=|n:usize|->Result<(),String>{work=work.checked_add(n).filter(|n|*n<=LIMIT).ok_or("mesh mask: geometry work budget exceeded")?;Ok(())};
    for object in objects {
        let Some(mesh)=object.get("artMesh").filter(|m|!m.is_null()) else{continue};
        let vertices=mesh.get("vertices").and_then(|v|v.as_array()).map_or(0,Vec::len);
        let triangles=mesh.get("triangles").and_then(|v|v.as_array()).map_or(0,Vec::len);
        let script=object.get("script").and_then(|v|v.as_str()).map_or(0,str::len);
        let pose=object.get("artPose").and_then(|v|v.as_object()).map_or(0,|v|v.len());
        add(vertices)?;add(triangles)?;add(script)?;add(pose)?;
    }
    if target.get("deformParent").and_then(|v|v.as_bool())==Some(true){
        // The explicit-source hierarchy sort can visit every object for each
        // requested source. Check this upper bound before resolving the chain.
        if let Some(sources)=target.get("deformSources").and_then(|v|v.as_array()) {add(sources.len().checked_mul(objects.len()).ok_or("mesh mask: geometry work budget exceeded")?)?;}
        let vertices=target["artMesh"]["vertices"].as_array().map_or(4,Vec::len).max(4);
        for index in crate::inherited_deform::source_indices(objects,object_index)? {
            let faces=objects[index]["artMesh"]["triangles"].as_array().map_or(0,Vec::len);
            add(vertices.checked_mul(faces).ok_or("mesh mask: geometry work budget exceeded")?)?;
        }
    }
    Ok(work)
}

/// Prepare the same world-space mesh topology as the sprite geometry path.
/// Empty meshes use WebView's full-surface quad. All points, frame data and
/// parent sources are read from the same immutable inspection and frame.
pub fn prepare(inspection:&Inspection,frame:&Frame,object_index:usize)->Result<MaskMeshGeometry,String>{
    let objects=inspection.raw()["objects"].as_array().ok_or("mesh mask: missing objects")?;
    let object=objects.get(object_index).ok_or("mesh mask: missing shape")?;
    if object["kind"].as_str()!=Some("shape")||object.get("artMesh").is_none_or(|v|v.is_null()){return Err("mesh mask: expected a mesh-backed shape".into());}
    let id=object["id"].as_str().filter(|s|!s.is_empty()).ok_or("mesh mask: missing shape id")?;
    if objects.iter().filter(|o|o["id"].as_str()==Some(id)).count()!=1{return Err("mesh mask: duplicate shape id".into());}
    // Compile against this inspection, not a caller-provided cache that could
    // belong to another project with coincidentally identical object IDs.
    let meshes=AnimatedMeshes::compile(inspection)?;let evaluated=meshes.evaluate(frame)?;let mesh=evaluated.iter().find(|m|m.id==id).ok_or("mesh mask: missing compiled mesh")?;
    let (local,uv,triangles)=if mesh.triangles.is_empty(){
        let number=|k:&str|object[k].as_f64().filter(|n|n.is_finite()&&*n>0.).ok_or("mesh mask: invalid dimensions");
        let (w,h)=(number("width")?,number("height")?);
        (vec![Vec2{x:0.,y:0.},Vec2{x:w,y:0.},Vec2{x:w,y:h},Vec2{x:0.,y:h}],vec![Vec2{x:0.,y:0.},Vec2{x:1.,y:0.},Vec2{x:1.,y:1.},Vec2{x:0.,y:1.}],vec![0,1,2,0,2,3])
    }else{
        if mesh.targets.len()>65_535||mesh.triangles.len()>393_216||mesh.targets.len()!=mesh.uv.len()||mesh.triangles.len()%3!=0||mesh.triangles.iter().any(|i|*i>=mesh.targets.len()){return Err("mesh mask: invalid geometry or budget exceeded".into());}
        (mesh.targets.clone(),mesh.uv.clone(),mesh.triangles.clone())
    };
    if uv.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){return Err("mesh mask: invalid UV".into());}
    let neutral=Default::default();let transform=Transform::from_frame(object,frame.objects.get(id).unwrap_or(&neutral))?;
    let mut targets=Vec::new();targets.try_reserve_exact(local.len()).map_err(|_|"mesh mask: allocation failed")?;for point in local{targets.push(transform.point(point)?);}
    if object.get("deformParent").and_then(|v|v.as_bool())==Some(true){targets=meshes.inherited_world(inspection,frame,object_index,&targets)?;}
    Ok(MaskMeshGeometry{targets,uv,triangles})
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn geometry_estimate_counts_all_meshes_and_inherited_matching(){
    let mesh=serde_json::json!({"vertices":[{}, {}, {}],"triangles":[[0,1,2],[0,1,2]]});
    let parent=serde_json::json!({"id":"parent","artMesh":mesh,"script":"abc","artPose":{"v0":{}}});
    let child=serde_json::json!({"id":"shape","kind":"shape","parentId":"parent","artMesh":{"vertices":[{},{},{},{}],"triangles":[]},"deformParent":true});
    let raw=serde_json::json!({"objects":[parent,child]});let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
    // Objects + both topologies + script and pose + four points times two faces.
    assert_eq!(estimated_work(&data,1).unwrap(),2+3+2+3+1+4+8);assert!(estimated_work(&data,2).is_err());
    let mut heavy=raw.clone();heavy["objects"][0]["script"]="x".repeat(12_000_001).into();let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&heavy).unwrap().as_slice()).unwrap();assert!(estimated_work(&data,1).is_err());
    let mut explicit=raw;explicit["objects"][1]["deformSources"]=serde_json::json!(["parent","parent"]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&explicit).unwrap().as_slice()).unwrap();assert_eq!(estimated_work(&data,1).unwrap(),2+3+2+3+1+4+4+8);
 }
 #[test] fn geometry_matches_webview_for_pose_states_inheritance_and_empty_faces(){
    let cases:serde_json::Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-geometry.json")).unwrap();assert_eq!(cases.as_array().unwrap().len(),24);
    for case in cases.as_array().unwrap(){
        let raw=serde_json::json!({"objects":case["objects"].clone()});let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let mut frame=Frame::default();frame.vars.insert("shape".into(),[("states_art_w0_0".into(),case["weight"].as_f64().unwrap())].into());
        let result=prepare(&inspection,&frame,1).unwrap();let points=case["targets"].as_array().unwrap();let uv=case["uv"].as_array().unwrap();assert_eq!(result.targets.len(),points.len());assert_eq!(result.uv.len(),uv.len());
        for (actual,expected) in result.targets.iter().zip(points){assert!((actual.x-expected[0].as_f64().unwrap()).abs()<1e-7,"{case}");assert!((actual.y-expected[1].as_f64().unwrap()).abs()<1e-7,"{case}");}
        for (actual,expected) in result.uv.iter().zip(uv){assert!((actual.x-expected[0].as_f64().unwrap()).abs()<1e-7);assert!((actual.y-expected[1].as_f64().unwrap()).abs()<1e-7);}
        assert_eq!(result.triangles,case["triangles"].as_array().unwrap().iter().map(|v|v.as_u64().unwrap() as usize).collect::<Vec<_>>());
        assert!(prepare(&inspection,&frame,0).is_err());assert!(prepare(&inspection,&frame,2).is_err());
    }
 }
}
