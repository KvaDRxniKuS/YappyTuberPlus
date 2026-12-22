//! Read-only experimental rig evaluation. Not connected to the renderer.
//! Modules, input adapters and module-derived physics must be compiled by the
//! caller; this is deliberately not a claim of project playback parity.
use rig_core::{instances::{InstanceId,Instances},Frame,InputValues,RigPreset};
use crate::project_inspect::Inspection;

pub struct ProjectMotion { instances:Instances, id:InstanceId }
impl ProjectMotion {
    pub fn from_inspection(inspection:&Inspection)->Result<Self,String> {
        let mut preset:RigPreset=serde_json::from_value(inspection.raw().clone()).map_err(|e|format!("rig preset: {e}"))?;
        // The frontend canonicalizes layer/key order before generating weight
        // names. Reuse the same compiled point states used by mesh playback.
        let watched=crate::animated_meshes::AnimatedMeshes::compile(inspection)?.watch_names();
        for object in &mut preset.objects {
            let mut seen:std::collections::HashSet<String>=object.watch.iter().cloned().collect();
            if let Some(names)=watched.get(&object.id) {
                for name in names {if seen.insert(name.clone()){object.watch.push(name.clone());}}
            }
        }
        let mut instances=Instances::new();
        let id=instances.create(preset).map_err(|e|format!("rig initialization: {e:?}"))?;
        instances.play(id).map_err(|e|format!("rig start: {e:?}"))?;
        Ok(Self{instances,id})
    }
    pub fn tick(&mut self,now:f64,inputs:InputValues)->Result<Frame,String> {
        self.instances.tick(self.id,now,inputs).map_err(|e|format!("rig tick: {e:?}"))?.ok_or_else(||"rig not playing".into())
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn real_fixture_scripts_and_state_weights_evaluate_once_per_tick() {
        let data=crate::project_inspect::inspect_reader(&include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")[..]).unwrap();
        let mut motion=ProjectMotion::from_inspection(&data).unwrap();
        let first=motion.tick(0.,InputValues::default()).unwrap();
        let next=motion.tick(std::f64::consts::PI/6.,InputValues::default()).unwrap();
        assert!(first.diagnostics.is_empty(),"{:?}",first.diagnostics);
        assert!(next.diagnostics.is_empty(),"{:?}",next.diagnostics);
        assert!((first.vars["detail_0"]["states_art_w0_1"]-0.5).abs()<1e-6);
        assert!((next.vars["detail_0"]["states_art_w0_1"]-1.).abs()<1e-6);
        assert!(motion.tick(0.,InputValues::default()).is_err());
    }
    #[test] fn bad_state_metadata_is_an_error_not_a_silent_fallback() {
        let raw=br#"{"version":9,"objects":[{"id":"o","script":"// @states {bad}","artMesh":{"vertices":[],"triangles":[]}}]}"#;
        let data=crate::project_inspect::inspect_reader(&raw[..]).unwrap();
        assert!(ProjectMotion::from_inspection(&data).is_err());
    }
}
