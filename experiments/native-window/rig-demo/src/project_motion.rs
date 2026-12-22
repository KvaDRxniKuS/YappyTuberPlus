//! Read-only experimental rig evaluation. Not connected to the renderer.
//! Modules, input adapters and module-derived physics must be compiled by the
//! caller; this is deliberately not a claim of project playback parity.
use rig_core::{instances::{InstanceId,Instances},Frame,InputValues,RigPreset};
use crate::project_inspect::Inspection;

pub struct ProjectMotion { instances:Instances, id:InstanceId }
impl ProjectMotion {
    pub fn from_inspection(inspection:&Inspection)->Result<Self,String> {Self::build(inspection,false)}
    /// Opt-in only: expects canonical physics module data; other module and
    /// input normalization is still the responsibility of the caller.
    pub fn with_physics(inspection:&Inspection)->Result<Self,String> {Self::build(inspection,true)}
    fn build(inspection:&Inspection,physics:bool)->Result<Self,String> {
        let mut preset:RigPreset=serde_json::from_value(inspection.raw().clone()).map_err(|e|format!("rig preset: {e}"))?;
        if physics {
            preset.physics=crate::module_physics::extract(inspection.raw())?;preset.pulses=crate::module_pulse::extract(inspection.raw())?;
            preset.constants=crate::manual_input::ManualInputs::compile(inspection.raw())?.constants().clone();
        }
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
    pub fn pause(&mut self)->Result<(),String>{self.instances.pause(self.id).map_err(|e|format!("rig pause: {e:?}"))}
    pub fn play(&mut self)->Result<(),String>{self.instances.play(self.id).map_err(|e|format!("rig play: {e:?}"))}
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
    #[test] fn opt_in_module_physics_uses_rig_core_solver() {
        let p=serde_json::json!({"version":9,"objects":[{"id":"o","script":"x = physics.tail.tip"}],"modules":[{"type":"physics","name":"physics","enabled":true,"config":{"chains":[{"name":"tail","x":[],"y":[],"rotation":[],"gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","parent":null,"length":60,"rest":40,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"sin","outputSpace":"parent"}]}]}}]});
        let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let mut motion=ProjectMotion::with_physics(&data).unwrap();let f=motion.tick(0.,Default::default()).unwrap();
        assert!((f.physics["physics.tail"][1].value-40_f64.to_radians().sin()).abs()<1e-9);
        assert!((f.objects["o"]["x"]-40_f64.to_radians().sin()).abs()<1e-9,"{:?}",f.diagnostics);
    }
    #[test] fn oscillator_modules_advance_on_same_rig_clock() {
        let p=serde_json::json!({"version":9,"objects":[{"id":"o","script":"x = osc.value"}],"modules":[{"type":"oscillator","name":"osc","enabled":true,"config":{"frequency":1}}]});
        let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let mut motion=ProjectMotion::with_physics(&data).unwrap();motion.tick(0.,Default::default()).unwrap();let f=motion.tick(0.25,Default::default()).unwrap();
        assert!((f.objects["o"]["x"]-1.).abs()<1e-9,"{:?}",f.diagnostics);
    }
    #[test] fn bad_state_metadata_is_an_error_not_a_silent_fallback() {
        let raw=br#"{"version":9,"objects":[{"id":"o","script":"// @states {bad}","artMesh":{"vertices":[],"triangles":[]}}]}"#;
        let data=crate::project_inspect::inspect_reader(&raw[..]).unwrap();
        assert!(ProjectMotion::from_inspection(&data).is_err());
    }
}
