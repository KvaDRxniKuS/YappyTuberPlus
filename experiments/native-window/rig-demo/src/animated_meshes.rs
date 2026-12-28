//! Once-per-project mesh compilation and per-frame authored + state poses.
//! This stage does not transform, render, or apply parent deformation.
use crate::{art_states::ArtStates,project_inspect::Inspection};
use rig_core::{Frame,Vec2,mesh::{CompiledMesh,MeshInput,MeshOffsets}};
use std::collections::{HashMap,HashSet};

struct Mesh {id:String,compiled:CompiledMesh,authored:MeshOffsets,states:ArtStates}
pub struct AnimatedMeshes {meshes:Vec<Mesh>}
pub struct MeshFrame {pub id:String,pub targets:Vec<Vec2>,pub uv:Vec<Vec2>,pub triangles:Vec<usize>}
impl AnimatedMeshes {
    pub fn compile(inspection:&Inspection)->Result<Self,String> {
        let mut meshes=Vec::new();let mut names=HashSet::new();
        for object in inspection.raw()["objects"].as_array().ok_or("missing objects")? {
            let Some(raw)=object.get("artMesh").filter(|x|!x.is_null()) else{continue};
            let id=object.get("id").and_then(|v|v.as_str()).filter(|s|!s.is_empty()).ok_or("missing mesh object id")?;
            if !names.insert(id.to_owned()){return Err("duplicate mesh object id".into());}
            let input:MeshInput=serde_json::from_value(raw.clone()).map_err(|_|format!("object {id}: invalid mesh"))?;
            let compiled=CompiledMesh::compile(&input).map_err(|e|format!("object {id}: {e}"))?;
            let ids:HashSet<String>=input.vertices.iter().map(|v|v.id.clone()).collect();
            let mut authored=MeshOffsets::new();
            if let Some(pose)=object.get("artPose").filter(|p|!p.is_null()) {
                for (id,p) in pose.as_object().ok_or("invalid authored pose")? {
                    if !ids.contains(id){return Err("authored pose references missing vertex".into());}
                    let x=p.get("x").and_then(|v|v.as_f64()).filter(|v|v.is_finite()).ok_or("invalid pose x")?;
                    let y=p.get("y").and_then(|v|v.as_f64()).filter(|v|v.is_finite()).ok_or("invalid pose y")?;
                    authored.insert(id.clone(),Vec2{x,y});
                }
            }
            let states=ArtStates::parse(object.get("script").and_then(|v|v.as_str()).unwrap_or(""),&ids)?;
            meshes.push(Mesh{id:id.to_owned(),compiled,authored,states});
        }
        Ok(Self{meshes})
    }
    pub fn evaluate(&self,frame:&Frame)->Result<Vec<MeshFrame>,String> {
        let mut result=Vec::with_capacity(self.meshes.len());
        for mesh in &self.meshes {
            let offsets=mesh.states.offsets(&mesh.id,frame)?;
            let values=mesh.compiled.evaluate(&mesh.authored,&offsets);
            if values.targets.iter().any(|v|!v.x.is_finite()||!v.y.is_finite()){return Err("nonfinite mesh frame".into());}
            result.push(MeshFrame{id:mesh.id.clone(),targets:values.targets,uv:values.uv.to_vec(),triangles:values.triangles.to_vec()});
        }
        Ok(result)
    }
    /// Prepare inherited positions for one child without changing the frame or
    /// scene. Caller must publish all geometry together or discard the result.
    /// This bounded CPU stage is used by static and animated scene preparation.
    pub fn inherited_world(&self,inspection:&Inspection,frame:&Frame,child:usize,points:&[Vec2])->Result<Vec<Vec2>,String>{
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        let chain=crate::inherited_deform::source_indices(objects,child)?;
        if points.len()>65_535{return Err("inherited deformation point budget exceeded".into());}
        let mut result=points.to_vec();let empty=MeshOffsets::new();let neutral=std::collections::BTreeMap::new();let mut work=0usize;
        for index in chain {
            let source=&objects[index];let id=source.get("id").and_then(serde_json::Value::as_str).ok_or("invalid source id")?;
            let mesh=self.meshes.iter().find(|m|m.id==id).ok_or("missing compiled source mesh")?;
            let offsets=mesh.states.offsets(id,frame)?;let evaluated=mesh.compiled.evaluate(&mesh.authored,&offsets);
            let rest=mesh.compiled.evaluate(&empty,&empty);
            if evaluated.targets.iter().zip(&rest.targets).all(|(a,b)|a.x==b.x&&a.y==b.y) {continue;}
            let count=points.len().checked_mul(evaluated.triangles.len()/3).ok_or("inherited deformation work budget exceeded")?;work=work.checked_add(count).filter(|n|*n<=8_000_000).ok_or("inherited deformation work budget exceeded")?;
            let matrix=crate::frame_transform::Transform::from_frame(source,frame.objects.get(id).unwrap_or(&neutral))?.matrix();
            result=crate::inherited_deform::apply_source(&result,&mesh.compiled,&evaluated,matrix)?;
        }
        Ok(result)
    }
    pub fn watch_names(&self)->HashMap<String,Vec<String>> {
        self.meshes.iter().map(|m|(m.id.clone(),m.states.weight_names())).collect()
    }
}
#[cfg(test)] mod tests {
    use super::*;
    use crate::project_motion::ProjectMotion;
    #[test] fn inherited_source_uses_current_frame_pose_and_child_chain(){
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut parent=raw["objects"][0].clone();parent["id"]="source".into();parent["base"]["x"]=0.into();parent["base"]["y"]=0.into();parent["pivot"]=serde_json::json!({"x":0,"y":0});
        let mesh=parent["artMesh"].clone();let mut pose=serde_json::Map::new();for vertex in mesh["vertices"].as_array().unwrap(){pose.insert(vertex["id"].as_str().unwrap().to_owned(),serde_json::json!({"x":1,"y":0}));}parent["artPose"]=pose.into();
        let mut child=parent.clone();child["id"]="child".into();child["parentId"]="source".into();child["deformParent"]=true.into();raw["objects"]=serde_json::json!([parent,child]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let meshes=AnimatedMeshes::compile(&data).unwrap();let frame=Frame::default();
        let face=mesh["triangles"][0].as_array().unwrap();let vertices=mesh["vertices"].as_array().unwrap();let mut point=rig_core::Vec2{x:0.,y:0.};for id in face {let v=vertices.iter().find(|v|v["id"]==*id).unwrap();point.x+=v["rest"]["x"].as_f64().unwrap()/3.;point.y+=v["rest"]["y"].as_f64().unwrap()/3.;}let out=meshes.inherited_world(&data,&frame,1,&[point]).unwrap();assert!((out[0].x-point.x-1.).abs()<1e-8);assert!((out[0].y-point.y).abs()<1e-8);assert_eq!(meshes.inherited_world(&data,&frame,0,&[point]).unwrap().len(),1);
        let mut moved=Frame::default();moved.objects.insert("source".into(),std::collections::BTreeMap::from([("x".into(),10000.)]));let out=meshes.inherited_world(&data,&moved,1,&[point]).unwrap();assert!((out[0].x-point.x).abs()<1e-8);moved.objects.get_mut("source").unwrap().insert("x".into(),f64::NAN);assert!(meshes.inherited_world(&data,&moved,1,&[point]).is_err());
    }
    #[test] fn explicit_deformation_sources_use_webview_depth_order(){
        let mesh=serde_json::json!({"schema":1,"nextId":3,"vertices":[{"id":"v0","rest":{"x":0,"y":0},"uv":{"x":0,"y":0}},{"id":"v1","rest":{"x":10,"y":0},"uv":{"x":1,"y":0}},{"id":"v2","rest":{"x":0,"y":10},"uv":{"x":0,"y":1}}],"triangles":[["v0","v1","v2"]]});
        let object=serde_json::json!({"id":"root","script":"","width":10,"height":10,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"artMesh":mesh,"artPose":{"v0":{"x":1,"y":0},"v1":{"x":1,"y":0},"v2":{"x":1,"y":0}}});
        let mut mid=object.clone();mid["id"]="mid".into();mid["parentId"]="root".into();mid["artPose"]=serde_json::json!({"v1":{"x":10,"y":0}});let mut child=object.clone();child["id"]="child".into();child["parentId"]="mid".into();child["deformParent"]=true.into();child["deformSources"]=serde_json::json!(["root","mid","root","missing","child"]);
        let bytes=serde_json::to_vec(&serde_json::json!({"objects":[object,mid,child]})).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let meshes=AnimatedMeshes::compile(&data).unwrap();let output=meshes.inherited_world(&data,&Frame::default(),2,&[Vec2{x:1.,y:1.}]).unwrap();assert!((output[0].x-3.).abs()<1e-8);assert!((output[0].y-1.).abs()<1e-8);
    }
    #[test] fn fixture_real_rig_frame_drives_mesh_and_preserves_uv() {
        let data=crate::project_inspect::inspect_reader(&include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")[..]).unwrap();
        let meshes=AnimatedMeshes::compile(&data).unwrap();let mut motion=ProjectMotion::from_inspection(&data).unwrap();
        let frame=motion.tick(0.,Default::default()).unwrap();let first=meshes.evaluate(&frame).unwrap();
        let next=motion.tick(std::f64::consts::PI/6.,Default::default()).unwrap();let later=meshes.evaluate(&next).unwrap();
        assert_eq!(first.len(),100);assert_eq!(first[0].id,"detail_0");
        assert!((first[0].targets[0].y-3.5).abs()<1e-6);assert!((later[0].targets[0].y-7.).abs()<1e-6);
        assert_eq!(first[0].triangles,later[0].triangles);assert_eq!(first[0].uv[0].x,later[0].uv[0].x);
    }
}
