//! Experimental single-consumer backpressure for disposable mesh snapshots.
//! Not wired to application IPC, editing commands, events or a renderer.
//!
//! An external transport owns any delivery returned from this queue. The queue
//! holds at most one replacement payload; it never retains the in-flight frame.
//! The caller must validate/encode the entire snapshot before offering it and
//! must provide monotonically increasing sequence numbers for each revision.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshFrameKey {
    pub session: [u8; 16],
    pub revision: u64,
    pub sequence: u64,
}

pub struct MeshDelivery<T> {
    pub key: MeshFrameKey,
    pub payload: T,
}

pub struct LatestMeshStream<T> {
    session: [u8; 16],
    revision: u64,
    latest_sequence: u64,
    in_flight: Option<MeshFrameKey>,
    pending: Option<MeshDelivery<T>>,
}

impl<T> LatestMeshStream<T> {
    pub fn new(session: [u8; 16], revision: u64) -> Self {
        Self { session, revision, latest_sequence: 0, in_flight: None, pending: None }
    }

    /// Change revision only after the new scene and manifest are ready. Old
    /// deliveries may still exist in the transport; receivers must reject them.
    pub fn replace_revision(&mut self, revision: u64) -> Result<(), &'static str> {
        if revision <= self.revision { return Err("stale scene revision"); }
        self.revision = revision;
        self.latest_sequence = 0;
        self.in_flight = None;
        self.pending = None;
        Ok(())
    }

    /// Only a newer full frame of this exact session/revision can replace the
    /// pending frame. Rejected input cannot disturb a previously accepted frame.
    pub fn offer(&mut self, key: MeshFrameKey, payload: T) -> Result<Option<MeshDelivery<T>>, &'static str> {
        if key.session != self.session || key.revision != self.revision { return Err("wrong scene identity"); }
        if key.sequence == 0 || key.sequence <= self.latest_sequence { return Err("stale frame sequence"); }
        self.latest_sequence = key.sequence;
        let delivery = MeshDelivery { key, payload };
        if self.in_flight.is_some() {
            self.pending = Some(delivery);
            Ok(None)
        } else {
            self.in_flight = Some(key);
            Ok(Some(delivery))
        }
    }

    /// Exact identity and sequence are required; late acknowledgements cannot
    /// release the next delivery or a frame of a newer scene revision.
    pub fn acknowledge(&mut self, key: MeshFrameKey) -> Option<MeshDelivery<T>> {
        if self.in_flight != Some(key) { return None; }
        self.in_flight = None;
        self.deliver_pending()
    }

    /// The owner may call this after a timeout, but only when its transport has
    /// bounded/cancelled old work. No timer or automatic retries are supplied.
    pub fn expire(&mut self, key: MeshFrameKey) -> Option<MeshDelivery<T>> {
        if self.in_flight != Some(key) || self.pending.is_none() { return None; }
        self.in_flight = None;
        self.deliver_pending()
    }

    fn deliver_pending(&mut self) -> Option<MeshDelivery<T>> {
        let next = self.pending.take()?;
        self.in_flight = Some(next.key);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    fn key(session: u8, revision: u64, sequence: u64) -> MeshFrameKey {
        MeshFrameKey { session: [session;16], revision, sequence }
    }

    #[test]
    fn native_mesh_stream_keeps_only_latest_and_ignores_stale_acks() {
        let mut stream = LatestMeshStream::new([1;16], 3);
        let first = stream.offer(key(1,3,1), 1).unwrap().unwrap();
        for n in 2..=10_000 { assert!(stream.offer(key(1,3,n), n).unwrap().is_none()); }
        assert!(stream.acknowledge(key(1,3,2)).is_none());
        let last = stream.acknowledge(first.key).unwrap();
        assert_eq!(last.payload, 10_000);
        assert!(stream.offer(key(1,3,10_001), 10_001).unwrap().is_none());
        assert!(stream.acknowledge(first.key).is_none());
        assert_eq!(stream.acknowledge(last.key).unwrap().payload, 10_001);
    }

    #[test]
    fn native_mesh_stream_revision_and_session_reject_old_frames_atomically() {
        let mut stream = LatestMeshStream::new([1;16], 3);
        let old = stream.offer(key(1,3,7), 7).unwrap().unwrap();
        stream.offer(key(1,3,8), 8).unwrap();
        assert!(stream.offer(key(2,3,9), 9).is_err());
        assert!(stream.offer(key(1,4,9), 9).is_err());
        assert!(stream.offer(key(1,3,8), 9).is_err());
        assert!(stream.replace_revision(3).is_err());
        assert_eq!(stream.acknowledge(old.key).unwrap().payload, 8);
        stream.replace_revision(4).unwrap();
        let current = stream.offer(key(1,4,1), 1).unwrap().unwrap();
        stream.offer(key(1,4,2), 2).unwrap();
        assert!(stream.acknowledge(old.key).is_none());
        assert!(stream.offer(key(1,3,10), 10).is_err());
        assert_eq!(stream.acknowledge(current.key).unwrap().payload, 2);
    }

    #[test]
    fn native_mesh_stream_timeout_replaces_only_when_pending() {
        let mut stream = LatestMeshStream::new([5;16], 0);
        assert!(stream.offer(key(5,0,0), ()).is_err());
        let first = stream.offer(key(5,0,1), ()).unwrap().unwrap();
        assert!(stream.expire(first.key).is_none());
        stream.offer(key(5,0,2), ()).unwrap();
        assert!(stream.expire(key(5,0,99)).is_none());
        let second = stream.expire(first.key).unwrap();
        stream.offer(key(5,0,3), ()).unwrap();
        assert!(stream.acknowledge(first.key).is_none());
        assert_eq!(stream.acknowledge(second.key).unwrap().key.sequence, 3);
    }

    #[test]
    fn native_mesh_stream_carries_real_scene_wire_frames_across_revision() {
        use crate::{mesh::{MeshInput,MeshOffsets},mesh_scene::NativeMeshScene};
        use std::collections::HashMap;
        let fixture:serde_json::Value=serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-parity.json")).unwrap();
        let mesh:MeshInput=serde_json::from_value(fixture["mesh"].clone()).unwrap();
        let mut scene=NativeMeshScene::new([9;16],1,&[("object".into(),mesh.clone())]).unwrap();
        let mut stream=LatestMeshStream::new([9;16],1);
        let offsets=HashMap::<String,MeshOffsets>::new();
        let make=|scene:&NativeMeshScene,seq:u64|scene.frame(seq,&offsets,&offsets).unwrap();
        let first=stream.offer(key(9,1,1),make(&scene,1)).unwrap().unwrap();
        stream.offer(key(9,1,2),make(&scene,2)).unwrap();
        stream.offer(key(9,1,3),make(&scene,3)).unwrap();
        let last=stream.acknowledge(first.key).unwrap();
        assert_eq!(&last.payload[..4],b"YMF1");assert_eq!(&last.payload[4..20],&last.key.session);
        assert_eq!(u64::from_le_bytes(last.payload[20..28].try_into().unwrap()),last.key.revision);
        assert_eq!(u64::from_le_bytes(last.payload[28..36].try_into().unwrap()),last.key.sequence);
        assert_eq!(last.key.sequence,3);
        scene.replace(2,&[("object".into(),mesh)]).unwrap();stream.replace_revision(2).unwrap();
        let next=stream.offer(key(9,2,1),make(&scene,1)).unwrap().unwrap();
        assert!(stream.acknowledge(last.key).is_none());
        assert_eq!(u64::from_le_bytes(next.payload[20..28].try_into().unwrap()),2);
        assert_eq!(u64::from_le_bytes(next.payload[28..36].try_into().unwrap()),1);
    }

    #[test]
    fn native_mesh_stream_replacement_and_reset_release_pending_payload() {
        struct Dropped(Rc<Cell<u32>>);
        impl Drop for Dropped { fn drop(&mut self) { self.0.set(self.0.get()+1); } }
        let count = Rc::new(Cell::new(0));
        let mut stream = LatestMeshStream::new([1;16], 1);
        let in_flight = stream.offer(key(1,1,1), Dropped(count.clone())).ok().unwrap().unwrap();
        for n in 2..=100 { assert!(stream.offer(key(1,1,n), Dropped(count.clone())).ok().unwrap().is_none()); }
        assert_eq!(count.get(), 98);
        stream.replace_revision(2).unwrap();
        assert_eq!(count.get(), 99);
        drop(in_flight);
        assert_eq!(count.get(), 100);
    }
}
