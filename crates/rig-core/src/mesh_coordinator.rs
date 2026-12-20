//! Experimental in-process scene + latest-frame coordinator. Not application IPC.
//! The caller must deliver a matching ordered manifest before frames and must
//! bound/cancel any already-sent transport work when changing revisions.
use crate::{
    mesh::{MeshInput, MeshOffsets},
    mesh_scene::{MeshManifestEntry, NativeMeshScene},
    mesh_stream::{LatestMeshStream, MeshDelivery, MeshFrameKey},
};
use std::collections::HashMap;

pub struct NativeMeshCoordinator {
    session: [u8; 16],
    scene: NativeMeshScene,
    stream: LatestMeshStream<Vec<u8>>,
}
impl NativeMeshCoordinator {
    pub fn new(session: [u8;16], revision: u64, meshes: &[(String, MeshInput)]) -> Result<Self, String> {
        Ok(Self {session, scene: NativeMeshScene::new(session, revision, meshes)?, stream: LatestMeshStream::new(session, revision)})
    }
    pub fn revision(&self) -> u64 { self.scene.revision() }
    pub fn manifest(&self) -> Vec<MeshManifestEntry<'_>> { self.scene.manifest() }
    /// On failure the old scene, pending frame and in-flight identity remain
    /// intact. After success old deliveries in external transports are stale.
    pub fn replace(&mut self, revision:u64, meshes:&[(String,MeshInput)]) -> Result<(),String> {
        // Compile in isolation first: stream/scene identities change together.
        if revision <= self.scene.revision() {return Err("stale scene revision".into());}
        let next=NativeMeshScene::new(self.session,revision,meshes)?;
        self.stream.replace_revision(revision).map_err(str::to_string)?;
        self.scene=next;Ok(())
    }
    /// Validate and encode a complete snapshot before touching backpressure.
    pub fn frame(&mut self, sequence:u64, base:&HashMap<String,MeshOffsets>, live:&HashMap<String,MeshOffsets>) -> Result<Option<MeshDelivery<Vec<u8>>>,String> {
        let payload=self.scene.frame(sequence,base,live)?;
        self.stream.offer(MeshFrameKey{session:self.session,revision:self.revision(),sequence},payload).map_err(str::to_string)
    }
    pub fn acknowledge(&mut self,key:MeshFrameKey)->Option<MeshDelivery<Vec<u8>>> {self.stream.acknowledge(key)}
    /// Caller must bound/cancel stale transport work before expiring a delivery.
    pub fn expire(&mut self,key:MeshFrameKey)->Option<MeshDelivery<Vec<u8>>> {self.stream.expire(key)}
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use crate::Vec2;
    #[derive(Deserialize)]
    struct Fixture {mesh:MeshInput,base:MeshOffsets,live:MeshOffsets}
    fn fixture()->Fixture {serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-parity.json")).unwrap()}
    #[test]
    fn complete_scene_frames_obey_backpressure_and_failed_updates_are_atomic() {
        let f=fixture();let meshes=vec![("one".into(),f.mesh.clone())];
        let mut c=NativeMeshCoordinator::new([7;16],3,&meshes).unwrap();
        let base=HashMap::from([("one".into(),f.base)]);let live=HashMap::from([("one".into(),f.live)]);
        let first=c.frame(1,&base,&live).unwrap().unwrap();assert_eq!(&first.payload[..4],b"YMF1");
        assert!(c.frame(2,&base,&live).unwrap().is_none());assert!(c.frame(3,&base,&live).unwrap().is_none());
        let invalid=vec![("duplicate".into(),f.mesh.clone()),("duplicate".into(),f.mesh.clone())];
        assert!(c.replace(4,&invalid).is_err());assert_eq!(c.revision(),3);assert_eq!(c.manifest()[0].id,"one");
        let mut bad=MeshOffsets::new();bad.insert("v0".into(),Vec2{x:f64::NAN,y:0.});
        assert!(c.frame(4,&base,&HashMap::from([("one".into(),bad)])).is_err());
        let pending=c.acknowledge(first.key).unwrap();assert_eq!(pending.key.sequence,3);
        assert!(c.frame(4,&base,&live).unwrap().is_none());
        c.replace(4,&meshes).unwrap();assert!(c.acknowledge(pending.key).is_none());
        let newer=c.frame(1,&base,&live).unwrap().unwrap();assert_eq!((newer.key.revision,newer.key.sequence),(4,1));
        assert_eq!(u64::from_le_bytes(newer.payload[20..28].try_into().unwrap()),4);
        assert!(c.replace(4,&meshes).is_err());assert_eq!(c.revision(),4);
        assert!(c.frame(1,&base,&live).is_err());
        assert!(c.frame(2,&base,&live).unwrap().is_none());
        assert!(c.expire(pending.key).is_none());
        let after_timeout=c.expire(newer.key).unwrap();assert_eq!(after_timeout.key.sequence,2);
        assert!(c.acknowledge(newer.key).is_none());
    }
}
