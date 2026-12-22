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
    pub fn watch_names(&self)->HashMap<String,Vec<String>> {
        self.meshes.iter().map(|m|(m.id.clone(),m.states.weight_names())).collect()
    }
}
#[cfg(test)] mod tests {
    use super::*;
    use crate::project_motion::ProjectMotion;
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
