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
        // Load only the same narrow input-binding subset supported by staged
        // edits. Compile into this private rig preset; inspection/project JSON
        // and the authored script remain unchanged. Unknown forms fail closed.
        let raw=inspection.raw();let objects=raw.get("objects").and_then(|v|v.as_array()).ok_or("missing objects")?;
        let ids:std::collections::HashSet<&str>=objects.iter().filter_map(|o|o.get("id").and_then(|v|v.as_str())).collect();
        let mut providers:std::collections::HashMap<&str,Vec<&serde_json::Value>>=std::collections::HashMap::new();
        for module in raw.get("modules").and_then(|v|v.as_array()).into_iter().flatten(){
            if module.get("enabled").and_then(|v|v.as_bool())==Some(true){if let Some(name)=module.get("name").and_then(|v|v.as_str()){providers.entry(name).or_default().push(module);}}
        }
        if objects.len()!=preset.objects.len(){return Err("animation: object count mismatch".into());}
        let mut mouse=None;let mut bindings_to_install=Vec::new();
        for (object,rig_object) in objects.iter().zip(preset.objects.iter()) {
            let bindings=crate::project_properties::canonical_bindings(object.get("baseBindings")).map_err(|e|format!("animation: {e}"))?;
            for (field,value) in &bindings {let source=value.as_str().ok_or("animation: invalid base binding")?;
            if !source.contains('.') {
                let globals=raw.get("globals").and_then(|v|v.as_str()).ok_or("animation: missing globals")?;
                let script=object.get("script").and_then(|v|v.as_str()).ok_or("animation: missing object script")?;
                if !crate::inspector_catalog::local_names(globals)?.iter().any(|n|n==source) || crate::inspector_catalog::local_names(script)?.iter().any(|n|n==source){return Err("animation: global source missing or shadowed".into());}
            } else {
            let (name,_)=source.split_once('.').ok_or("animation: invalid base binding source")?;
            if ids.contains(name){return Err("animation: binding source conflicts with object".into());}
            let candidates=providers.get(name).ok_or("animation: binding provider unavailable")?;
            if candidates.len()!=1{return Err("animation: ambiguous binding provider".into());}
            match candidates[0].get("type").and_then(|v|v.as_str()){
                Some("mouse")=>{
                    if mouse.is_none(){mouse=Some(crate::mouse_input::MouseInputs::compile(raw)?);}
                    if !mouse.as_ref().unwrap().provides_axis(source){return Err("animation: mouse axis unavailable".into());}
                },
                Some("twitch")=>if !crate::twitch_events::TwitchEvents::compile(candidates[0])?.provides_numeric_input(source){return Err("animation: Twitch input unavailable".into());},
                _=>if !crate::draft_binding_compile::adapter_provides(candidates[0],source)?{return Err("animation: input disabled or unavailable".into());},
            }
            }
            let mut single=object.clone();let mut binding=serde_json::Map::new();binding.insert(field.clone(),value.clone());single["baseBindings"]=serde_json::Value::Object(binding);
            crate::draft_binding_compile::compile_append_input(&single)?;
            let base=match field.as_str(){"x"=>rig_object.base.x,"y"=>rig_object.base.y,"rotation"=>rig_object.base.rotation,"sizeX"=>rig_object.base.size_x,"sizeY"=>rig_object.base.size_y,"skewX"=>rig_object.base.skew_x,"skewY"=>rig_object.base.skew_y,"opacity"=>rig_object.base.opacity,"layer"=>rig_object.base.layer,_=>return Err("animation: unsupported binding field".into())};
            if !base.is_finite() || base.abs()>1_000_000. || (matches!(field.as_str(),"sizeX"|"sizeY"|"opacity") && base==0.) {return Err("animation: invalid binding base".into());}
            bindings_to_install.push((rig_object.id.clone(),field.clone(),rig_object.base.clone(),rig_object.script.clone(),source.to_owned()));
            }
        }
        if physics {
            preset.physics=crate::module_physics::extract(inspection.raw())?;preset.pulses=crate::module_pulse::extract(inspection.raw())?;
            preset.constants=crate::manual_input::ManualInputs::compile(inspection.raw())?.constants().clone();
        }
        // Module sources consume watched locals from the previous frame.
        let mut module_watches:std::collections::HashMap<String,Vec<String>>=std::collections::HashMap::new();
        let ids:std::collections::HashSet<&str>=preset.objects.iter().map(|o|o.id.as_str()).collect();
        let mut record=|source:&str| {
            if let Some((id,local))=source.split_once('.') {
                let mut chars=local.bytes();
                if ids.contains(id) && chars.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_') && chars.all(|c|c.is_ascii_alphanumeric()||c==b'_') {
                    module_watches.entry(id.to_owned()).or_default().push(local.to_owned());
                }
            }
        };
        for chain in &preset.physics {
            for name in chain.bindings.values().chain(chain.nodes.iter().flat_map(|n|n.bindings.values())) {record(name);}
            for source in chain.x.iter().chain(&chain.y).chain(&chain.rotation) {
                record(&source.param);for name in source.bindings.values(){record(name);}
            }
        }
        for pulse in &preset.pulses {for name in pulse.bindings.values(){record(name);}}
        // Reuse canonical state weight names used by mesh playback.
        let watched=crate::animated_meshes::AnimatedMeshes::compile(inspection)?.watch_names();
        for object in &mut preset.objects {
            let mut seen:std::collections::HashSet<String>=object.watch.iter().cloned().collect();
            for names in [watched.get(&object.id),module_watches.get(&object.id)].into_iter().flatten() {
                for name in names {if seen.insert(name.clone()){object.watch.push(name.clone());}}
            }
        }
        let mut instances=Instances::new();
        let id=instances.create(preset).map_err(|e|format!("rig initialization: {e:?}"))?;
        // Install on the private instance before playback, retaining the same
        // verified origin token as a staged edit for later guarded removal.
        for (object,field,base,script,source) in bindings_to_install {
            instances.compare_and_add_input_binding(id,&object,&field,&base,&script,&source).map_err(|e|format!("rig binding initialization: {e:?}"))?;
        }
        instances.play(id).map_err(|e|format!("rig start: {e:?}"))?;
        Ok(Self{instances,id})
    }
    /// Snapshot for speculative preparation only. This does not publish a
    /// frame or prove that the original clock, inputs or project stayed current.
    pub fn fork(&self)->Result<Self,String>{
        Ok(Self{instances:self.instances.fork(self.id).map_err(|e|format!("rig fork: {e:?}"))?,id:self.id})
    }
    /// Rig-only base update; this does not update scene geometry or GPU state.
    pub fn update_bases(&mut self,updates:&[rig_core::BaseUpdate])->Result<(),String>{self.instances.update_bases(self.id,updates).map_err(|e|format!("rig base update: {e:?}"))}
    pub fn compare_and_update_bases(&mut self,changes:&[rig_core::instances::BaseChange])->Result<(),String>{self.instances.compare_and_update_bases(self.id,changes).map_err(|e|format!("rig base update: {e:?}"))}
    pub fn compare_and_update_literal_layer(&mut self,change:&rig_core::instances::LiteralLayerChange)->Result<(),String>{self.instances.compare_and_update_literal_layer(self.id,change).map_err(|e|format!("rig layer update: {e:?}"))}
    /// Fork-only narrow transform input binding; not a general script hot reload.
    pub fn compare_and_update_input_binding(&mut self,change:&crate::draft_rig_bridge::InputBindingChange)->Result<(),String>{
        let result=if change.remove {self.instances.compare_and_remove_input_binding(self.id,&change.id,&change.field,&change.before,&change.old_script,&change.source)}else{self.instances.compare_and_add_input_binding(self.id,&change.id,&change.field,&change.before,&change.old_script,&change.source)};
        result.map_err(|e|format!("rig binding update: {e:?}"))
    }
    pub fn pause(&mut self)->Result<(),String>{self.instances.pause(self.id).map_err(|e|format!("rig pause: {e:?}"))}
    pub fn play(&mut self)->Result<(),String>{self.instances.play(self.id).map_err(|e|format!("rig play: {e:?}"))}
    pub fn tick(&mut self,now:f64,inputs:InputValues)->Result<Frame,String> {
        self.instances.tick(self.id,now,inputs).map_err(|e|format!("rig tick: {e:?}"))?.ok_or_else(||"rig not playing".into())
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn loads_one_existing_binding_per_object_without_rewriting_inspection(){
        let base=serde_json::json!({"x":10,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0});
        let raw=serde_json::json!({"version":9,"objects":[{"id":"parent","script":"y = time","base":base},
          {"id":"child","parentId":"parent","script":"x = -0.5","base":base,"baseBindings":{"x":"cursor.x"}},
          {"id":"other","script":"","base":base,"baseBindings":{"y":"cursor.y"}}],"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{}}]});
        let bytes=serde_json::to_vec(&raw).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let mut motion=ProjectMotion::from_inspection(&data).unwrap();let mut input=InputValues::default();input.values.insert("cursor.x".into(),13.);input.values.insert("cursor.y".into(),4.);
        let frame=motion.tick(0.,input).unwrap();assert!(frame.diagnostics.is_empty(),"{:?}",frame.diagnostics);
        assert_eq!(frame.objects["child"]["x"],2.5);assert_eq!(frame.objects["other"]["y"],4.);assert_eq!(frame.vars["child"]["base_bound_x"],13.);assert_eq!(data.raw(),&raw);
    }
    #[test] fn loaded_bindings_reject_ambiguous_missing_or_unsupported_sources(){
        let raw=serde_json::json!({"version":9,"objects":[{"id":"o","script":"","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1},"baseBindings":{"x":"cursor.x"}}],"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{}}]});
        let accepts=|value:&serde_json::Value|{let bytes=serde_json::to_vec(value).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();ProjectMotion::from_inspection(&data).is_ok()};
        assert!(accepts(&raw));let mut bad=raw.clone();bad["modules"][0]["enabled"]=false.into();assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["modules"][0]["disabledInputs"]=serde_json::json!(["x"]);assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["modules"].as_array_mut().unwrap().push(raw["modules"][0].clone());assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["id"]="cursor".into();assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["baseBindings"]["y"]="cursor.y".into();assert!(accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["baseBindings"]=serde_json::json!(["cursor.x"]);assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["baseBindings"]["x"]="cursor.left".into();assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["script"]="x = mouse.x > 0 in 100".into();assert!(!accepts(&bad));
        let mut bad=raw.clone();bad["objects"][0]["baseBindings"]=serde_json::json!({"sizeX":"cursor.x"});bad["objects"][0]["base"]["sizeX"]=0.into();assert!(!accepts(&bad));
    }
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
    #[test] fn physics_reads_watched_object_local_from_previous_frame() {
        let p=serde_json::json!({"version":9,"objects":[{"id":"driver","script":"turn = 30"}],"modules":[{"type":"physics","name":"physics","enabled":true,"config":{"chains":[{"name":"tail","x":[],"y":[],"rotation":[{"param":"driver.turn","min":-1,"max":1,"weight":1,"invert":false,"mode":"sum"}],"gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","parent":null,"length":60,"rest":0,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"angle","outputSpace":"parent"}]}]}}]});
        let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let mut motion=ProjectMotion::with_physics(&data).unwrap();let first=motion.tick(0.,Default::default()).unwrap();assert_eq!(first.vars["driver"]["turn"],30.);
        assert_eq!(first.physics["physics.tail"][0].angle,0.);let next=motion.tick(0.1,Default::default()).unwrap();assert_eq!(next.physics["physics.tail"][0].angle,30.);
    }
    #[test] fn oscillator_binding_can_read_prior_local_snapshot() {
        let p=serde_json::json!({"version":9,"objects":[{"id":"driver","script":"drive_freq = 2"}],"modules":[{"type":"oscillator","name":"osc","enabled":true,"config":{"frequency":"driver.drive_freq"}}]});
        let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let mut motion=ProjectMotion::with_physics(&data).unwrap();let first=motion.tick(0.,Default::default()).unwrap();assert_eq!(first.vars["driver"]["drive_freq"],2.);assert!(!first.diagnostics.is_empty());
        let next=motion.tick(0.125,Default::default()).unwrap();assert!(next.diagnostics.is_empty(),"{:?}",next.diagnostics);
        assert!((next.pulses["osc.value"]-1.).abs()<1e-9);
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
