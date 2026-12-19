//! Revision-scoped mesh scene, for future native renderer/transport integration.
//! Not connected to the application. Revisions are scoped to one scene instance;
//! a new project/session must create a new instance and reset its consumers.
use crate::{mesh::{CompiledMesh, MeshInput, MeshOffsets}, mesh_wire::encode_mesh_frame, Vec2};
use std::collections::{HashMap, HashSet};

pub struct NativeMeshScene {
    session: [u8;16],
    revision: u64,
    meshes: Vec<(String, CompiledMesh)>,
}
/// Borrowed static metadata is ordered exactly as frame data. Consumers must
/// discard this manifest and all related frames together on session changes.
pub struct MeshManifestEntry<'a> {
    pub id: &'a str,
    pub uv: &'a [Vec2],
    pub triangles: &'a [usize],
}
impl NativeMeshScene {
    pub fn new(session:[u8;16],revision:u64, meshes:&[(String,MeshInput)])->Result<Self,String> {
        Ok(Self{session,revision,meshes:Self::compile(meshes)?})
    }
    fn compile(meshes:&[(String,MeshInput)])->Result<Vec<(String,CompiledMesh)>,String> {
        let mut ids=HashSet::with_capacity(meshes.len());let mut compiled=Vec::with_capacity(meshes.len());
        for (id,mesh) in meshes {
            if id.is_empty()||!ids.insert(id.as_str()){return Err("invalid or duplicate object id".into());}
            compiled.push((id.clone(),CompiledMesh::compile(mesh)?));
        }
        Ok(compiled)
    }
    /// Compile everything before swapping: a failed or stale edit cannot
    /// partially replace the scene that a previous frame refers to.
    pub fn replace(&mut self,revision:u64,meshes:&[(String,MeshInput)])->Result<(),String> {
        if revision<=self.revision{return Err("stale scene revision".into());}
        let next=Self::compile(meshes)?;self.meshes=next;self.revision=revision;Ok(())
    }
    pub fn revision(&self)->u64 {self.revision}
    pub fn manifest(&self)->Vec<MeshManifestEntry<'_>> {
        self.meshes.iter().map(|(id,mesh)|{let (uv,triangles)=mesh.topology();MeshManifestEntry{id,uv,triangles}}).collect()
    }
    /// A complete snapshot in manifest order. Extra offset IDs are ignored,
    /// absent objects have zero offsets. No old scene or frames are retained.
    pub fn frame(&self,sequence:u64,base:&HashMap<String,MeshOffsets>,live:&HashMap<String,MeshOffsets>)->Result<Vec<u8>,String> {
        let empty=MeshOffsets::new();
        let evaluated:Vec<_>=self.meshes.iter().map(|(id,mesh)|mesh.evaluate(base.get(id).unwrap_or(&empty),live.get(id).unwrap_or(&empty))).collect();
        let slices:Vec<&[Vec2]>=evaluated.iter().map(|mesh|mesh.targets.as_slice()).collect();
        encode_mesh_frame(&self.session,self.revision,sequence,&slices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Fixture {mesh:MeshInput,base:MeshOffsets,live:MeshOffsets}
    fn fixture()->Fixture {serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-parity.json")).unwrap()}
    #[test]
    fn native_mesh_scene_atomic_revision_and_order() {
        let f=fixture();let initial=vec![("first".into(),f.mesh.clone()),("second".into(),f.mesh.clone())];
        let mut scene=NativeMeshScene::new([1;16],4,&initial).unwrap();
        assert_eq!(scene.manifest().iter().map(|m|m.id).collect::<Vec<_>>(),vec!["first","second"]);
        let base=HashMap::from([("first".to_string(),f.base)]);let live=HashMap::from([("first".to_string(),f.live)]);
        let old=scene.frame(1,&base,&live).unwrap();assert_eq!(u64::from_le_bytes(old[20..28].try_into().unwrap()),4);
        assert_eq!(f64::from_le_bytes(old[44..52].try_into().unwrap()),6.0);
        let invalid=vec![("duplicate".into(),f.mesh.clone()),("duplicate".into(),f.mesh.clone())];
        assert!(scene.replace(5,&invalid).is_err());assert_eq!(scene.revision(),4);assert_eq!(scene.frame(1,&base,&live).unwrap(),old);
        assert!(scene.replace(4,&initial).is_err());assert!(scene.replace(3,&initial).is_err());assert_eq!(scene.revision(),4);
        let mut edited=f.mesh.clone();edited.vertices[0].rest.x=100.0;
        let next=vec![("second".into(),f.mesh),("first".into(),edited)];scene.replace(5,&next).unwrap();
        assert_eq!(scene.manifest().iter().map(|m|m.id).collect::<Vec<_>>(),vec!["second","first"]);
        let frame=scene.frame(1,&base,&live).unwrap();assert_eq!(u64::from_le_bytes(frame[20..28].try_into().unwrap()),5);
        assert_eq!(f64::from_le_bytes(frame[44..52].try_into().unwrap()),0.0);
        assert_eq!(f64::from_le_bytes(frame[96..104].try_into().unwrap()),106.0);
    }
    #[test]
    fn native_mesh_scene_bad_frame_does_not_change_scene() {
        let f=fixture();let scene=NativeMeshScene::new([1;16],1,&[("x".into(),f.mesh)]).unwrap();
        let mut offsets=MeshOffsets::new();offsets.insert("v0".into(),Vec2{x:f64::NAN,y:0.0});
        assert!(scene.frame(1,&HashMap::new(),&HashMap::from([("x".into(),offsets)])).is_err());
        assert_eq!(scene.revision(),1);assert!(scene.frame(1,&HashMap::new(),&HashMap::new()).is_ok());
    }
}
