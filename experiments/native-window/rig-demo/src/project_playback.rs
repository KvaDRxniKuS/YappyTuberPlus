//! Transactional CPU preparation for the narrow animated-project experiment.
//! This does not own a GPU, window, file, scheduler, or external input adapters.
use crate::{twitch_events::TwitchEvents,mouse_input::{MouseInputs,MouseSample,Screen},vtube_input::{Endpoint,VtubeInput},viseme_input::VisemeInputs,loudness_input::LoudnessInputs,manual_input::ManualInputs,blink_input::BlinkInputs,animated_masks::{AnimatedMasks,MaskUpdate},animated_meshes::AnimatedMeshes,animated_order::AnimatedOrder,animated_scene,fixture_preview::Point,project_inspect::Inspection,project_motion::ProjectMotion,static_project::StaticProject};
use rig_core::InputValues;
use std::rc::Rc;

pub struct PreparedFrame {pub pick_modes:Vec<crate::preview_hit::PickMode>,pub points:Vec<Point>,pub order:Vec<u32>,pub masks:Vec<MaskUpdate>,pub selection:Option<(String,[[f32;2];4])>,pub cost:crate::playback_diagnostics::FrameCost,pending_mask_count:usize,evaluated:rig_core::Frame,scene:Rc<StaticProject>,token:Rc<()>}
impl PreparedFrame {
    /// The exact rig evaluation used for geometry and ordering. The frame is
    /// immutable and does not rerun scripts, inputs or advance clocks.
    pub fn evaluated(&self)->&rig_core::Frame{&self.evaluated}
    /// Only playback frame identity/scene are covered. Window geometry, camera,
    /// external events and project ownership need independent host guards.
    pub fn is_current(&self,playback:&ProjectPlayback)->bool{Rc::ptr_eq(&self.scene,&playback.scene)&&playback.current_frame.as_ref().is_some_and(|token|Rc::ptr_eq(token,&self.token))}
}
/// A token covers only changes routed through this playback. The host must
/// additionally guard external queues, project replacement, time and GPU/window
/// membership. Holding the Rc prevents identity reuse while a token is alive.
struct PlaybackGuard<'a> {token:Rc<()>,revision:u64,stage:&'a crate::draft_scene_stage::StagedScene}
impl PlaybackGuard<'_> {
    fn matches(&self,playback:&ProjectPlayback,revision:u64)->bool {
        playback.speculation.as_ref().is_some_and(|v|Rc::ptr_eq(v,&self.token)) &&
            revision==self.revision && self.stage.matches_source(revision,&playback.inspection)
    }
}
/// A separate rig prepared from the live state; never publishes or mutates it.
pub struct SpeculativeEdit<'a> {guard:PlaybackGuard<'a>,motion:ProjectMotion,selection_override:Option<Option<String>>}
/// A speculative result remains bound to its live source and exact scene.
pub struct SpeculativeFrame<'a> {guard:PlaybackGuard<'a>,frame:crate::draft_scene_stage::StagedFrame,evaluated:rig_core::Frame,next_motion:ProjectMotion,next_adapters:AdvancedAdapters,now:f64,selection_override:Option<Option<String>>}
/// Owner for arrays borrowed by GPU staging and later by the active surfaces.
pub struct GuardedGpuPayload<'a> {guard:PlaybackGuard<'a>,payload:crate::draft_gpu_payload::GpuPayload,evaluated:rig_core::Frame,next_motion:ProjectMotion,next_adapters:AdvancedAdapters,now:f64,selection_override:Option<Option<String>>}
/// All fallible CPU preparation is complete, but no publication is performed.
/// The GPU, external input queues, wall time and window set need separate guards.
pub struct PreparedCpuCandidate<'a> {guard:PlaybackGuard<'a>,gpu:crate::draft_gpu_payload::GpuPayload,cpu:PreparedCpu}
struct PreparedCpu {
    scene:Rc<StaticProject>,inspection:Inspection,visibility:crate::preview_visibility::PreviewVisibility,meshes:AnimatedMeshes,masks:AnimatedMasks,order:AnimatedOrder,
    motion:ProjectMotion,adapters:AdvancedAdapters,frame:PreparedFrame,now:f64,
}
impl PreparedCpu {
    /// Move only prevalidated CPU state; deliberately private and not wired to
    /// the application. Callers must validate *all* playback, host and GPU
    /// guards and coordinate GPU ownership immediately before any future use.
    /// This step performs no parsing, rasterization, GPU calls or allocations.
    #[allow(dead_code)]
    fn install_prevalidated(self,live:&mut ProjectPlayback)->PreparedFrame{
        let Self{scene,inspection,visibility,meshes,masks,order,motion,adapters,frame,now}=self;
        live.invalidate_speculation();live.current_frame=Some(frame.token.clone());live.scene=scene;live.inspection=inspection;live.visibility=visibility;live.meshes=meshes;live.masks=masks;live.order=order;
        live.motion=motion;live.blink=adapters.blink;live.vtube=adapters.vtube;live.twitch=adapters.twitch;live.last_time=Some(now);
        frame
    }
}
impl PreparedCpuCandidate<'_> {
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64)->bool{self.guard.matches(playback,revision)}
    pub fn gpu(&self)->&crate::draft_gpu_payload::GpuPayload{&self.gpu}
    pub fn frame(&self)->&PreparedFrame{&self.cpu.frame}
    /// Caller has already checked the exact playback guard and completed an
    /// all-or-nothing GPU commit without re-entry. No fallible work here.
    pub(crate) fn install_prevalidated(self,live:&mut ProjectPlayback)->(crate::draft_gpu_payload::GpuPayload,PreparedFrame){
        let Self{gpu,cpu,..}=self;(gpu,cpu.install_prevalidated(live))
    }
}

impl<'a> GuardedGpuPayload<'a> {
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64)->bool{self.guard.matches(playback,revision)}
    pub fn payload(&self)->&crate::draft_gpu_payload::GpuPayload{&self.payload}
    /// Assemble and validate independent CPU resources before any GPU commit.
    /// This consumes the speculative candidate; it does not change playback.
    pub fn prepare_cpu(self,playback:&ProjectPlayback,revision:u64)->Result<PreparedCpuCandidate<'a>,String>{
        if !self.guard.matches(playback,revision){return Err("stale playback candidate".into());}
        let scene=self.payload.scene_owner();let inspection=self.guard.stage.inspection.clone();
        let mut visibility=playback.visibility.remap(&playback.scene,&scene,&inspection)?;
        if let Some(id)=self.selection_override.as_ref(){visibility.restore_selection(&scene,id.as_deref())?;}
        let meshes=AnimatedMeshes::compile(&inspection)?;let order=AnimatedOrder::compile(&scene,&inspection)?;
        // The staged updates belong to this candidate's exact mask cache.
        // Fork only its pristine state; compiling a fresh cache would discard
        // identity and allow equal-index updates from a different project.
        let mut masks=self.guard.stage.masks.fork_initial()?;
        masks.commit(self.payload.mask_updates().to_vec())?;
        let frame=PreparedFrame{pick_modes:self.payload.pick_modes().to_vec(),points:self.payload.points().to_vec(),order:self.payload.order().to_vec(),masks:Vec::new(),selection:self.payload.selection().cloned(),cost:Default::default(),pending_mask_count:0,evaluated:self.evaluated,scene:scene.clone(),token:Rc::new(())};
        let cpu=PreparedCpu{scene,inspection,visibility,meshes,masks,order,motion:self.next_motion,adapters:self.next_adapters,frame,now:self.now};
        if !self.guard.matches(playback,revision){return Err("stale playback candidate".into());}
        Ok(PreparedCpuCandidate{guard:self.guard,gpu:self.payload,cpu})
    }
}

impl<'a> SpeculativeEdit<'a> {
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64)->bool{self.guard.matches(playback,revision)}
    /// Restore a single history selection only inside the prepared candidate.
    /// The host must guard selection/history and publish it with this frame.
    pub fn with_selection(mut self,selected:Option<&str>)->Self{self.selection_override=Some(selected.map(str::to_owned));self}
    /// Resolve the same next-tick adapter inputs on independent snapshots.
    /// The caller still supplies the same external inputs and time that would be
    /// given to prepare; unconsumed host queues and wall time need their own
    /// guard. The advanced rig/adapters remain private and are not published.
    pub fn render(mut self,playback:&ProjectPlayback,revision:u64,now:f64,inputs:InputValues)->Result<SpeculativeFrame<'a>,String>{
        if !self.guard.matches(playback,revision){return Err("stale playback candidate".into());}
        let (inputs,next_adapters)=playback.speculative_inputs(now,inputs)?;
        let evaluated=self.motion.tick(now,inputs)?;
        let frame=self.guard.stage.render_frame_with_selection(&playback.scene,&playback.visibility,&evaluated,self.selection_override.as_ref().map(|v|v.as_deref()))?;
        Ok(SpeculativeFrame{guard:self.guard,frame,evaluated,next_motion:self.motion,next_adapters,now,selection_override:self.selection_override})
    }
}
impl<'a> SpeculativeFrame<'a> {
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64)->bool{self.guard.matches(playback,revision)}
    pub fn frame(&self)->&crate::draft_scene_stage::StagedFrame{&self.frame}
    /// Prepares CPU buffers only. The guard must be rechecked immediately
    /// before any GPU commit; the host must also guard time/queues/windows.
    pub fn into_gpu_payload(self)->Result<GuardedGpuPayload<'a>,String>{
        let payload=crate::draft_gpu_payload::GpuPayload::build(self.guard.stage,self.frame)?;
        Ok(GuardedGpuPayload{guard:self.guard,payload,evaluated:self.evaluated,next_motion:self.next_motion,next_adapters:self.next_adapters,now:self.now,selection_override:self.selection_override})
    }
}

// Kept alongside the speculative rig so a future transaction can publish the
// exact advanced state, not rerun inputs/edges/randomness after GPU commit.
struct AdvancedAdapters {blink:BlinkInputs,vtube:Vec<VtubeInput>,twitch:Vec<TwitchEvents>}

pub struct ProjectPlayback {speculation:Option<Rc<()>>,current_frame:Option<Rc<()>>,scene:Rc<StaticProject>,inspection:Inspection,visibility:crate::preview_visibility::PreviewVisibility,meshes:AnimatedMeshes,motion:ProjectMotion,masks:AnimatedMasks,order:AnimatedOrder,blink:BlinkInputs,manual:ManualInputs,loudness:LoudnessInputs,viseme:VisemeInputs,vtube:Vec<VtubeInput>,twitch:Vec<TwitchEvents>,mouse:MouseInputs,mouse_values:InputValues,last_time:Option<f64>}
fn unambiguous_mouse_provider(raw:&serde_json::Value,name:&str)->bool{
    if raw.get("objects").and_then(|v|v.as_array()).into_iter().flatten().any(|o|o.get("id").and_then(|v|v.as_str())==Some(name)){return false;}
    raw.get("modules").and_then(|v|v.as_array()).into_iter().flatten().filter(|m|m.get("name").and_then(|v|v.as_str())==Some(name) && m.get("enabled").and_then(|v|v.as_bool())==Some(true)).count()==1
}
impl ProjectPlayback {
    pub fn new(scene:Rc<StaticProject>,inspection:Inspection)->Result<Self,String> {
        Self::build(scene,inspection,false)
    }
    /// Prepares Twitch mappings independently of a live connection. Until a
    /// notification arrives, enabled inputs use their normal idle values; the
    /// host must report connection state and clear live values on disconnect.
    pub fn new_with_twitch(scene:Rc<StaticProject>,inspection:Inspection)->Result<Self,String> {
        Self::build(scene,inspection,true)
    }
    fn build(scene:Rc<StaticProject>,inspection:Inspection,synthetic_twitch:bool)->Result<Self,String> {
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        for object in objects {
            if object.get("dataBindings").is_some_and(|v|!v.is_null()&&!v.as_object().is_some_and(|o|o.is_empty())) {return Err("animation: dataBindings not supported".into());}
        }
        if let Some(modules)=inspection.raw().get("modules").and_then(|v|v.as_array()) {
            for m in modules {
                let enabled=m.get("enabled").and_then(|v|v.as_bool()).ok_or("animation: module enabled flag missing")?;
                if !enabled {continue;}
                if !matches!(m.get("type").and_then(|v|v.as_str()),Some("physics"|"oscillator"|"autoblink"|"manual"|"loudness"|"viseme"|"vtuberstudio"|"mouse")) && !(synthetic_twitch && m.get("type").and_then(|v|v.as_str())==Some("twitch")) {
                    return Err(format!("animation: input module {} not connected",m.get("type").and_then(|v|v.as_str()).unwrap_or("unknown")));
                }
                // General config bindings are resolved outside rig-core in the
                // original, and must not be silently ignored here.
                if m.get("configBindings").is_some_and(|v|!v.is_null() && !v.as_object().is_some_and(|o|o.is_empty())) {
                    return Err("animation: module config bindings not connected".into());
                }
            }
        }
        let meshes=AnimatedMeshes::compile(&inspection)?;let motion=ProjectMotion::with_physics(&inspection)?;
        let masks=AnimatedMasks::compile(&scene,&inspection)?;let order=AnimatedOrder::compile(&scene,&inspection)?;
        let entropy=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d|d.as_nanos() as u32).unwrap_or(1) ^ std::process::id();
        let blink=BlinkInputs::compile(inspection.raw(),0.,entropy)?;
        let manual=ManualInputs::compile(inspection.raw())?;let loudness=LoudnessInputs::compile(inspection.raw())?;let viseme=VisemeInputs::compile(inspection.raw())?;
        let mut vtube=Vec::new();if let Some(modules)=inspection.raw().get("modules").and_then(|v|v.as_array()) {for module in modules {
            if module.get("type").and_then(|v|v.as_str())==Some("vtuberstudio") && module.get("enabled").and_then(|v|v.as_bool())==Some(true){vtube.push(VtubeInput::compile(module)?);}
        }}
        let mut twitch=Vec::new();if synthetic_twitch {if let Some(modules)=inspection.raw().get("modules").and_then(|v|v.as_array()) {for module in modules {
            if module.get("type").and_then(|v|v.as_str())==Some("twitch") && module.get("enabled").and_then(|v|v.as_bool())==Some(true){twitch.push(TwitchEvents::compile(module)?);}
        }}}
        let visibility=crate::preview_visibility::PreviewVisibility::new(&scene,&inspection)?;
        let mouse=MouseInputs::compile(inspection.raw())?;let mut mouse_values=InputValues::default();mouse.apply(None,None,&mut mouse_values);
        Ok(Self{speculation:None,current_frame:None,scene,inspection,visibility,meshes,motion,masks,order,blink,manual,loudness,viseme,vtube,twitch,mouse,mouse_values,last_time:None})
    }
    /// Invalidate before any operation which may change live state, including
    /// operations that later fail after partially consuming an input packet.
    /// Lazy allocation keeps ordinary playback free of per-frame allocations.
    pub fn invalidate_speculation(&mut self){self.speculation=None;}
    /// Prepare only against this playback and a matching project revision.
    /// The revision must be globally unique for every project replacement.
    pub fn begin_speculative_edit<'a>(&mut self,revision:u64,stage:&'a crate::draft_scene_stage::StagedScene)->Result<SpeculativeEdit<'a>,String>{
        stage.check_source(revision,&self.inspection).map_err(|e|format!("stale project candidate: {e}"))?;
        // Static scene preparation may reread sidecar files. Refuse changed
        // sprite pixels rather than silently publishing unrelated asset edits.
        crate::static_project::ensure_same_sprite_images(&self.scene,&stage.scene)?;
        let mut motion=self.motion.fork()?;
        // Removal restores the original expression before its base changes;
        // addition reverses the order so its captured origin is the new base.
        if let Some(binding)=stage.input_binding.as_ref().and_then(|b|b.replaces.as_deref()){motion.compare_and_update_input_binding(binding)?;}
        if let Some(binding)=stage.input_binding.as_ref().filter(|b|b.remove){motion.compare_and_update_input_binding(binding)?;}
        motion.compare_and_update_bases(&stage.changes)?;
        if let Some(layer)=&stage.layer_change {motion.compare_and_update_literal_layer(layer)?;}
        if let Some(binding)=stage.input_binding.as_ref().filter(|b|!b.remove){motion.compare_and_update_input_binding(binding)?;}
        let token=self.speculation.get_or_insert_with(||Rc::new(())).clone();
        Ok(SpeculativeEdit{guard:PlaybackGuard{token,revision,stage},motion,selection_override:None})
    }
    /// Mirrors prepare's input order, without advancing live adapter state.
    /// Pending external packets are not part of this snapshot.
    fn speculative_inputs(&self,now:f64,mut inputs:InputValues)->Result<(InputValues,AdvancedAdapters),String>{
        if !now.is_finite() || now<0. || self.last_time.is_some_and(|t|now<t) {return Err("animation: invalid or backward time".into());}
        inputs.values.extend(self.mouse_values.values.clone());
        self.manual.apply(&mut inputs);self.loudness.apply(&mut inputs);self.viseme.apply(&mut inputs);
        let mut next=AdvancedAdapters{blink:self.blink.clone(),vtube:self.vtube.clone(),twitch:self.twitch.clone()};
        for tracker in &mut next.vtube {tracker.apply(now,&mut inputs)?;}
        for twitch in &mut next.twitch {twitch.apply(now,&mut inputs)?;}
        next.blink.apply(now*1000.,&mut inputs)?;
        Ok((inputs,next))
    }
    pub fn property_lines(&self)->Vec<String>{crate::project_properties::lines(self.inspection.raw(),self.visibility.selected_id(&self.scene))}
    /// Read-only inspector inputs from this exact live playback. These getters
    /// neither alter selection nor invalidate speculative rendering.
    pub fn inspection(&self)->&Inspection{&self.inspection}
    pub fn scene_owner(&self)->&Rc<StaticProject>{&self.scene}
    pub fn selected_id(&self)->Option<&str>{self.visibility.selected_id(&self.scene)}
    pub fn mask_image(&self,index:u32)->Option<&crate::project_images::Image>{self.masks.image(index)}
    pub fn preview_visibility(&mut self)->&mut crate::preview_visibility::PreviewVisibility {self.invalidate_speculation();&mut self.visibility}
    pub fn manual_controls(&self)->Vec<crate::manual_input::ManualControl>{self.manual.controls()}
    pub fn manual_diagnostics(&self)->Vec<String>{self.manual.diagnostic_lines()}
    pub fn set_manual(&mut self,name:&str,value:f64)->Result<(),String>{self.invalidate_speculation();self.manual.set(name,value)}
    pub fn vtube_endpoints(&self)->Vec<Endpoint>{self.vtube.iter().map(VtubeInput::endpoint).collect()}
    pub fn ingest_vtube(&mut self,index:usize,packet:&[u8],now:f64)->Result<(),String>{self.invalidate_speculation();self.vtube.get_mut(index).ok_or("VTube Studio: unknown input")?.ingest(packet,now)}
    pub fn ingest_twitch_bytes(&mut self,index:usize,packet:&[u8],now:f64)->Result<(),String>{
        self.invalidate_speculation();
        if packet.len()>1024*1024{return Err("Twitch: сообщение слишком велико".into());}
        let payload=serde_json::from_slice(packet).map_err(|_|"Twitch: неверное событие")?;
        self.twitch.get_mut(index).ok_or("Twitch: unknown input")?.ingest(&payload,now)
    }
    /// Clear current Twitch values/holds on loss of the optional connection;
    /// preserve recent marks and chat history as in the existing source host.
    pub fn disconnect_twitch(&mut self){self.invalidate_speculation();for twitch in &mut self.twitch {twitch.disconnect();}}
    pub fn needs_mouse(&self)->bool{self.mouse.needs_input()}
    /// Guard the narrow live binding path against missing, disabled or
    /// ambiguous providers and object namespace collisions. The host must
    /// separately check that its OS mouse hook is active.
    pub fn provides_mouse_axis(&self,source:&str)->bool{
        let Some((name,_))=source.split_once('.') else{return false;};
        if !self.mouse.provides_axis(source){return false;}
        unambiguous_mouse_provider(self.inspection.raw(),name)
    }
    pub fn provides_mouse_input(&self,source:&str)->bool{
        let Some((name,_))=source.split_once('.') else{return false;};self.mouse.provides_numeric_input(source)&&unambiguous_mouse_provider(self.inspection.raw(),name)
    }
    pub fn sample_mouse(&mut self,sample:&MouseSample,screen:&Screen<'_>){self.invalidate_speculation();let mut values=InputValues::default();self.mouse.apply(Some(sample),Some(screen),&mut values);self.mouse_values=values;}
    pub fn needs_microphone(&self)->bool{self.loudness.needs_capture()||self.viseme.needs_capture()}
    pub fn sample_microphone(&mut self,samples:&[f32],now:f64,sample_rate:f64)->Result<(),String>{
        self.invalidate_speculation();
        if self.loudness.needs_capture(){self.loudness.sample(samples,now)?;}
        if self.viseme.needs_capture(){self.viseme.sample_audio(samples,now,sample_rate)?;}Ok(())
    }
    pub fn pause(&mut self)->Result<(),String>{self.invalidate_speculation();self.motion.pause()}
    pub fn play(&mut self)->Result<(),String>{self.invalidate_speculation();self.motion.play()}
    /// Prepare on isolated rig/adapter snapshots. A failed CPU frame must not
    /// consume input edges, advance clocks or change the live animation. GPU
    /// upload is still a separate host operation and is not transactional here.
    pub fn prepare(&mut self,now:f64,inputs:InputValues)->Result<PreparedFrame,String> {
        self.invalidate_speculation();
        let started=std::time::Instant::now();
        let (inputs,next_adapters)=self.speculative_inputs(now,inputs)?;
        let mut next_motion=self.motion.fork()?;
        let input_done=std::time::Instant::now();let frame=next_motion.tick(now,inputs)?;
        if !frame.diagnostics.is_empty(){return Err(format!("animation diagnostics: {}",frame.diagnostics.join("; ")));}
        let rig_done=std::time::Instant::now();let mut points=animated_scene::evaluate(&self.scene,&self.inspection,&self.meshes,&frame)?;self.visibility.apply(&self.scene,&mut points)?;
        let pick_modes=crate::preview_hit::editor_modes(&self.scene,&self.inspection,&frame,&self.visibility)?;
        let selection=crate::selection_frame::for_selection(&self.scene,&self.inspection,&frame,&points,&self.visibility);
        let order=self.order.order(&frame)?;let geometry_done=std::time::Instant::now();
        // These scenes cannot ever use the legacy full-canvas mask upload.
        // Their masks are prepared from this same evaluated frame separately
        // for each window, together with any animated media. Rasterizing the
        // legacy copies here wastes memory and can reject otherwise valid
        // cropped scenes before the guarded transaction has a chance to run.
        let masks=if self.scene.requires_window_masks||self.scene.requires_media {Vec::new()}else{self.masks.prepare(&frame)?};let masks_done=std::time::Instant::now();
        let ms=|a:std::time::Instant,b:std::time::Instant|b.duration_since(a).as_secs_f64()*1000.;
        let cost=crate::playback_diagnostics::FrameCost{inputs_ms:ms(started,input_done),rig_ms:ms(input_done,rig_done),geometry_ms:ms(rig_done,geometry_done),masks_ms:ms(geometry_done,masks_done),mask_updates:masks.len() as u64,mask_bytes:masks.iter().map(|m|m.image.rgba.len() as u64).sum()};
        self.motion=next_motion;self.blink=next_adapters.blink;self.vtube=next_adapters.vtube;self.twitch=next_adapters.twitch;self.last_time=Some(now);
        let pending_mask_count=masks.len();let token=Rc::new(());self.current_frame=Some(token.clone());Ok(PreparedFrame{points,order,masks,selection,pick_modes,cost,pending_mask_count,evaluated:frame,scene:self.scene.clone(),token})
    }
    /// Check CPU mask state before any GPU writes; not a GPU transaction.
    pub fn validate_masks(&self,masks:&[MaskUpdate])->Result<(),String>{if self.scene.requires_window_masks||self.scene.requires_media{return Err("scene requires per-window mask publication".into());}self.masks.validate(masks)}
    /// Include the expected count so dropping the entire batch cannot be
    /// mistaken for a legitimately unchanged frame.
    pub fn validate_frame_masks(&self,frame:&PreparedFrame)->Result<(),String>{
        if self.scene.requires_window_masks||self.scene.requires_media{return Err("scene requires per-window mask publication".into());}
        if frame.masks.len()!=frame.pending_mask_count{return Err("incomplete frame mask batch".into());}self.masks.validate(&frame.masks)
    }
    /// Call after successful GPU uploads. Other windows can then reuse the
    /// committed texture while this frame has no pending mask writes.
    pub fn commit_frame_masks(&mut self,frame:&mut PreparedFrame)->Result<(),String>{
        self.validate_frame_masks(frame)?;self.invalidate_speculation();let updates=std::mem::take(&mut frame.masks);self.masks.commit(updates)?;frame.pending_mask_count=0;Ok(())
    }
    pub fn commit_masks(&mut self,masks:Vec<MaskUpdate>)->Result<(),String>{self.invalidate_speculation();self.validate_masks(&masks)?;self.masks.commit(masks)}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn editor_picking_uses_visible_alpha_for_live_frames(){
    use crate::preview_hit::{self,PickMode};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["opacity"]=0.into();sprite["script"]="".into();raw["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspection).unwrap();
    // Opacity 0 is invisible: editor picking must not select it, even though its geometry is there.
    let first=live.prepare(0.,Default::default()).unwrap();assert_eq!(first.pick_modes,vec![PickMode::Alpha]);
    let tri=&first.points[..3];let x=tri.iter().map(|p|p.x as f64).sum::<f64>()/3.;let y=tri.iter().map(|p|p.y as f64).sum::<f64>()/3.;
    assert_eq!(preview_hit::hit(&scene.draws,&scene.images,&first.order,&first.points,x,y,|_|None).unwrap(),None);
    assert_eq!(preview_hit::hit_editor(&scene.draws,&scene.images,&first.order,&first.points,&first.pick_modes,x,y,|_|None).unwrap(),None);
    live.preview_visibility().toggle_index(0);let hidden=live.prepare(1.,Default::default()).unwrap();assert_eq!(hidden.pick_modes,vec![PickMode::Hidden]);
    assert_eq!(preview_hit::hit_editor(&scene.draws,&scene.images,&hidden.order,&hidden.points,&hidden.pick_modes,x,y,|_|None).unwrap(),None);
    assert_eq!(first.pick_modes,vec![PickMode::Alpha]); // old frame remains an independent snapshot
 }
 #[test] fn editor_picking_selects_again_after_the_object_reappears(){
    use crate::preview_hit::{self,PickMode};
    // Opaque, visible sprite with a stable pose: the centre of the bundled texture is opaque.
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="".into();raw["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
    let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspection).unwrap();
    // Count grid samples across the first triangle's bounds that select the sprite.
    let count=|scene:&crate::static_project::StaticProject,frame:&PreparedFrame|->usize{
        let tri=&frame.points[..3];
        let xs=tri.iter().map(|p|p.x as f64);let ys=tri.iter().map(|p|p.y as f64);
        let (x0,x1)=(xs.clone().fold(f64::INFINITY,f64::min),xs.fold(f64::NEG_INFINITY,f64::max));
        let (y0,y1)=(ys.clone().fold(f64::INFINITY,f64::min),ys.fold(f64::NEG_INFINITY,f64::max));
        let mut hits=0;
        for i in 0..12{for j in 0..12{
            let x=x0+(x1-x0)*(i as f64+0.5)/12.;let y=y0+(y1-y0)*(j as f64+0.5)/12.;
            if preview_hit::hit_editor(&scene.draws,&scene.images,&frame.order,&frame.points,&frame.pick_modes,x,y,|_|None).unwrap().is_some(){hits+=1;}
        }}
        hits
    };
    let visible=live.prepare(0.,Default::default()).unwrap();assert_eq!(visible.pick_modes,vec![PickMode::Alpha]);
    let visible_hits=count(&*scene,&visible);assert!(visible_hits>0,"visible sprite must be selectable");
    live.preview_visibility().toggle_index(0);let hidden=live.prepare(1.,Default::default()).unwrap();assert_eq!(hidden.pick_modes,vec![PickMode::Hidden]);
    assert_eq!(count(&*scene,&hidden),0);
    live.preview_visibility().toggle_index(0);let again=live.prepare(2.,Default::default()).unwrap();assert_eq!(again.pick_modes,vec![PickMode::Alpha]);
    assert_eq!(count(&*scene,&again),visible_hits,"reappearing sprite must be selectable exactly as before");
 }
 #[test] fn scripted_visibility_fixture_drives_editor_picking(){
    use crate::preview_hit::{self,PickMode};
    // Synthetic cases only: the sprite texture and geometry come from the bundled benchmark.
    let cases:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/scripted_visibility_reference.json")).unwrap();
    let template:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let sprite=template["objects"][0].clone();
    for case in cases.as_array().unwrap(){
        let mut objects=Vec::new();
        for spec in case["objects"].as_array().unwrap(){
            let mut o=sprite.clone();o.as_object_mut().unwrap().remove("artMesh");
            o["id"]=spec["id"].clone();o["script"]=spec["script"].clone();o["base"]["layer"]=spec["layer"].clone();if let Some(png)=spec.get("transparent_png").and_then(|v|v.as_str()){o["image"]=format!("data:image/png;base64,{png}").into();}objects.push(o);
        }
        let mut raw=template.clone();raw["objects"]=serde_json::Value::Array(objects);
        let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
        let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
        let mut live=ProjectPlayback::new(scene.clone(),inspection).unwrap();
        let index=|id:&str|->usize{scene.draw_ids.iter().position(|d|d==id).unwrap()};
        for sample in case["samples"].as_array().unwrap(){
            let frame=live.prepare(sample["time"].as_f64().unwrap(),Default::default()).unwrap();
            for (id,mode) in sample["pick_mode"].as_object().unwrap(){
                let expected=match mode.as_str().unwrap(){"hidden"=>PickMode::Hidden,"alpha"=>PickMode::Alpha,other=>panic!("unknown mode {other}")};
                assert_eq!(frame.pick_modes[index(id.as_str())],expected,"{} pick mode at t={}",id,sample["time"]);
            }
            // Sample a grid over the first triangle and count which object each point selects.
            let first=scene.draws[index(case["objects"][0]["id"].as_str().unwrap())];
            let tri=&frame.points[first.first as usize..first.first as usize+3];
            let xs=tri.iter().map(|p|p.x as f64);let ys=tri.iter().map(|p|p.y as f64);
            let (x0,x1)=(xs.clone().fold(f64::INFINITY,f64::min),xs.fold(f64::NEG_INFINITY,f64::max));
            let (y0,y1)=(ys.clone().fold(f64::INFINITY,f64::min),ys.fold(f64::NEG_INFINITY,f64::max));
            let mut counts=std::collections::HashMap::<String,usize>::new();
            for i in 0..12{for j in 0..12{
                let x=x0+(x1-x0)*(i as f64+0.5)/12.;let y=y0+(y1-y0)*(j as f64+0.5)/12.;
                if let Some(hit)=preview_hit::hit_editor(&scene.draws,&scene.images,&frame.order,&frame.points,&frame.pick_modes,x,y,|_|None).unwrap(){
                    *counts.entry(scene.draw_ids[hit].clone()).or_default()+=1;
                }
            }}
            for (id,selectable) in sample["selectable"].as_object().unwrap(){
                let hits=counts.get(id).copied().unwrap_or(0);
                assert_eq!(hits>0,selectable.as_bool().unwrap(),"{} selectable at t={} (hits {})",id,sample["time"],hits);
            }
        }
    }
 }
 #[test] fn editor_picking_follows_the_deformed_mesh_at_each_time(){
    use crate::preview_hit::{self,PickMode};
    // The bundled benchmark sprite keeps its artMesh; its vertices move with the state weights.
    // A corner triangle lies in transparent texels, so sample the whole deformed mesh instead.
    let raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut only=raw.clone();only["objects"]=serde_json::json!([raw["objects"][0].clone()]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&only).unwrap().as_slice()).unwrap();
    let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let mut live=ProjectPlayback::new(scene.clone(),inspection).unwrap();
    let id=scene.draw_ids[0].clone();
    let mut previous:Option<Vec<Point>>=None;
    for time in [0.,std::f64::consts::PI/6.]{
        let frame=live.prepare(time,Default::default()).unwrap();
        assert_eq!(frame.pick_modes,vec![PickMode::Alpha]);
        let d=scene.draws[0];let mesh=&frame.points[d.first as usize..(d.first+d.count) as usize];
        let xs=mesh.iter().map(|p|p.x as f64);let ys=mesh.iter().map(|p|p.y as f64);
        let (x0,x1)=(xs.clone().fold(f64::INFINITY,f64::min),xs.fold(f64::NEG_INFINITY,f64::max));
        let (y0,y1)=(ys.clone().fold(f64::INFINITY,f64::min),ys.fold(f64::NEG_INFINITY,f64::max));
        let mut hits=0;
        for i in 0..24{for j in 0..24{
            let x=x0+(x1-x0)*(i as f64+0.5)/24.;let y=y0+(y1-y0)*(j as f64+0.5)/24.;
            if let Some(hit)=preview_hit::hit_editor(&scene.draws,&scene.images,&frame.order,&frame.points,&frame.pick_modes,x,y,|_|None).unwrap(){assert_eq!(scene.draw_ids[hit],id);hits+=1;}
        }}
        assert!(hits>0,"deformed mesh must be selectable at t={time}");
        let current=mesh.to_vec();
        if let Some(old)=&previous {assert!(old.iter().zip(&current).any(|(a,b)|a.x!=b.x||a.y!=b.y),"mesh must actually deform between the two times");}
        previous=Some(current);
    }
 }
 #[test] fn populated_data_bindings_are_refused_by_playback(){
    // Inventory: dataBindings are read only by the animation build; a non-empty map must fail.
    let raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut only=raw.clone();let mut o=raw["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");only["objects"]=serde_json::json!([o.clone()]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&only).unwrap().as_slice()).unwrap();
    let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    assert!(ProjectPlayback::new(scene.clone(),inspection).is_ok());
    let mut bound=only.clone();bound["objects"][0]["dataBindings"]=serde_json::json!({"x":"mouse.x"});
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&bound).unwrap().as_slice()).unwrap();
    let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let error=ProjectPlayback::new(scene,inspection).err().unwrap();
    assert!(error.contains("dataBindings not supported"),"{error}");
 }
 #[test] fn failed_frame_does_not_advance_clock_or_consume_rig_state(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="x = mouse.x\ny = time".into();raw["objects"]=serde_json::json!([item]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let mut live=ProjectPlayback::new(scene.clone(),inspection.clone()).unwrap();let mut control=ProjectPlayback::new(scene,inspection).unwrap();
    let normal=||{let mut v=InputValues::default();v.values.insert("mouse.x".into(),0.);v};
    live.prepare(0.,normal()).unwrap();control.prepare(0.,normal()).unwrap();
    let mut too_large=normal();too_large.values.insert("mouse.x".into(),1e100);assert!(live.prepare(1.,too_large).is_err());assert_eq!(live.last_time,Some(0.));
    let recovered=live.prepare(0.5,normal()).unwrap();let expected=control.prepare(0.5,normal()).unwrap();assert_eq!(live.last_time,Some(0.5));assert_eq!(recovered.points.len(),expected.points.len());
    for (a,b) in recovered.points.iter().zip(expected.points.iter()){assert_eq!((a.x,a.y,a.color,a.uv),(b.x,b.y,b.color,b.uv));}
 }
 #[test] fn frame_diagnostic_does_not_commit_clock(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="visible = mouse.x\ny = time".into();raw["objects"]=serde_json::json!([item]);
    let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut live=ProjectPlayback::new(scene,data).unwrap();
    let value=|x|{let mut i=InputValues::default();i.values.insert("mouse.x".into(),x);i};live.prepare(0.,value(1.)).unwrap();assert!(live.prepare(2.,value(0.5)).is_err());assert_eq!(live.last_time,Some(0.));assert!(live.prepare(1.,value(1.)).is_ok());assert_eq!(live.last_time,Some(1.));
 }
 #[test] fn speculative_guard_tracks_playback_and_preserves_live_state(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field},mouse_input::{MouseSample,Rect,Screen}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="y = time".into();raw["objects"]=serde_json::json!([item]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),inspect()).unwrap();
    let mut other=ProjectPlayback::new(scene,inspect()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();
    let stage=draft_scene_stage::prepare(42,&original,&draft,None).unwrap().unwrap();
    assert!(playback.begin_speculative_edit(41,&stage).is_err());
    let before=playback.prepare(0.,Default::default()).unwrap();
    let candidate=playback.begin_speculative_edit(42,&stage).unwrap();
    assert!(candidate.is_current(&playback,42));assert!(!candidate.is_current(&playback,41));
    assert_eq!(playback.inspection().raw(),&raw);assert!(playback.selected_id().is_none());assert!(candidate.is_current(&playback,42));
    let other_candidate=other.begin_speculative_edit(42,&stage).unwrap();assert!(!candidate.is_current(&other,42));assert!(!other_candidate.is_current(&playback,42));
    let frame=candidate.render(&playback,42,1.,Default::default()).unwrap();
    assert!(frame.is_current(&playback,42));assert!((frame.frame().points[0].x-before.points[0].x-5.).abs()<1e-5);
    let gpu=playback.begin_speculative_edit(42,&stage).unwrap().render(&playback,42,1.,Default::default()).unwrap().into_gpu_payload().unwrap();
    assert!(gpu.is_current(&playback,42));assert_eq!(gpu.payload().order(),[0]);
    let next=playback.prepare(1.,Default::default()).unwrap();assert!(!frame.is_current(&playback,42));assert!(!gpu.is_current(&playback,42));
    assert!((next.points[0].x-before.points[0].x).abs()<1e-5);
    let stale=playback.begin_speculative_edit(42,&stage).unwrap();playback.preview_visibility().toggle_index(0);
    assert!(!stale.is_current(&playback,42));assert!(stale.render(&playback,42,2.,Default::default()).is_err());
    macro_rules! invalidated {($operation:expr)=>{{let c=playback.begin_speculative_edit(42,&stage).unwrap();$operation;assert!(!c.is_current(&playback,42));}}}
    invalidated!({let _=playback.set_manual("missing",1.);});
    invalidated!({let _=playback.ingest_vtube(0,b"{}",1.);});
    invalidated!({let _=playback.ingest_twitch_bytes(0,b"invalid",1.);});
    invalidated!(playback.disconnect_twitch());
    invalidated!({let _=playback.sample_microphone(&[],1.,48000.);});
    let r=Rect{x:0.,y:0.,width:10.,height:10.};let screen=Screen{window:r,scene:None,monitors:&[]};
    invalidated!(playback.sample_mouse(&MouseSample::default(),&screen));
    invalidated!({let _=playback.pause();});invalidated!({let _=playback.play();});
    invalidated!({let _=playback.commit_masks(vec![]);});
    invalidated!(playback.invalidate_speculation());
    let old=playback.begin_speculative_edit(42,&stage).unwrap();playback.invalidate_speculation();
    let fresh=playback.begin_speculative_edit(42,&stage).unwrap();assert!(!old.is_current(&playback,42));assert!(fresh.is_current(&playback,42));
    assert_eq!(original.raw(),&raw);
 }
 #[test] fn speculative_frame_samples_live_adapters_without_advancing_them(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field},mouse_input::{MouseSample,Rect,Screen}};
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");
    sprite["script"]="y = mode.value + cursor.x + mic.talking + auto.blink + vts.head_x + twitch.redeem_test".into();p["objects"]=serde_json::json!([sprite]);
    p["modules"]=serde_json::json!([
      {"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"}]}},
      {"type":"mouse","name":"cursor","enabled":true,"config":{"space":"monitor","monitor":"0","offsetX":0,"offsetY":0,"buttons":[]}},
      {"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"default"}},
      {"type":"autoblink","name":"auto","enabled":true,"config":{"outputs":[{"name":"blink","period":1000,"hold":100,"jitter":0,"min":0,"max":1,"seed":42}]}},
      {"type":"vtuberstudio","name":"vts","enabled":true,"config":{"source":{"transport":"vtuberstudio","trackerStaleMs":3000,"mapping":[{"input":"head_x","path":"$.head.rx","min":-90,"max":90}]}}},
      {"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}
    ]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new_with_twitch(scene.clone(),inspect()).unwrap();
    let mut transferred=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();transferred.blink=playback.blink.clone();
    let base=playback.prepare(0.,Default::default()).unwrap();transferred.prepare(0.,Default::default()).unwrap();
    let id=p["objects"][0]["id"].as_str().unwrap();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&p).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(7,&original,&draft,None).unwrap().unwrap();
    playback.set_manual("mode",1.).unwrap();
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let screen=Screen{window:rect,scene:None,monitors:&[(0,true,rect)]};
    playback.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);
    playback.sample_microphone(&[0.1;1024],0.1,48000.).unwrap();
    playback.ingest_vtube(0,br#"{"Rotation":{"x":20}}"#,0.1).unwrap();
    playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.1).unwrap();
    transferred.set_manual("mode",1.).unwrap();transferred.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);
    transferred.sample_microphone(&[0.1;1024],0.1,48000.).unwrap();transferred.ingest_vtube(0,br#"{"Rotation":{"x":20}}"#,0.1).unwrap();
    transferred.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.1).unwrap();
    let candidate=transferred.begin_speculative_edit(7,&stage).unwrap().render(&transferred,7,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&transferred,7).unwrap();
    let (_gpu,published)=apply_cpu_for_test(candidate,&mut transferred,7).unwrap();
    let a=playback.begin_speculative_edit(7,&stage).unwrap().render(&playback,7,1.,Default::default()).unwrap();
    let b=playback.begin_speculative_edit(7,&stage).unwrap().render(&playback,7,1.,Default::default()).unwrap();
    assert!((a.frame().points[0].y-b.frame().points[0].y).abs()<1e-5);
    let live=playback.prepare(1.,Default::default()).unwrap();
    assert!(!a.is_current(&playback,7));assert!((a.frame().points[0].x-live.points[0].x-5.).abs()<1e-5);
    assert!((a.frame().points[0].y-live.points[0].y).abs()<1e-5);
    assert!((published.points[0].x-live.points[0].x-5.).abs()<1e-5);assert!((published.points[0].y-live.points[0].y).abs()<1e-5);
    assert!((live.points[0].y-base.points[0].y-25.).abs()<1e-5,"{}",live.points[0].y-base.points[0].y);
    // Speculation retains the exact post-tick adapter/RNG and rig state, not
    // just its pixels. Compare a later sample and sequence with live state.
    let project=|blink:&BlinkInputs,vtube:&[VtubeInput],twitch:&[TwitchEvents]|{
        let mut v=InputValues::default();for mut x in vtube.iter().cloned(){x.apply(1.05,&mut v).unwrap();}
        for mut x in twitch.iter().cloned(){x.apply(1.05,&mut v).unwrap();}blink.clone().apply(1050.,&mut v).unwrap();serde_json::to_value(v).unwrap()
    };
    assert_eq!(project(&a.next_adapters.blink,&a.next_adapters.vtube,&a.next_adapters.twitch),project(&playback.blink,&playback.vtube,&playback.twitch));
    let (inputs,_)=playback.speculative_inputs(1.05,Default::default()).unwrap();
    let mut candidate_motion=a.next_motion.fork().unwrap();let mut live_motion=playback.motion.fork().unwrap();
    let cf=candidate_motion.tick(1.05,inputs.clone()).unwrap();let lf=live_motion.tick(1.05,inputs).unwrap();
    assert_eq!(cf.seq,lf.seq);assert_eq!(cf.time,lf.time);assert_eq!(cf.objects[id]["y"],lf.objects[id]["y"]);
    let next_live=playback.prepare(1.05,Default::default()).unwrap();let next_transferred=transferred.prepare(1.05,Default::default()).unwrap();
    assert!((next_transferred.points[0].x-next_live.points[0].x-5.).abs()<1e-5);assert!((next_transferred.points[0].y-next_live.points[0].y).abs()<1e-5);
    assert_eq!(project(&transferred.blink,&transferred.vtube,&transferred.twitch),project(&playback.blink,&playback.vtube,&playback.twitch));
    assert_eq!(original.raw(),&p);
 }
 #[test] fn speculative_edit_rejects_changed_sprite_pixels_before_mutating_playback(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();
    let mut candidate=draft_scene_stage::prepare(8,&original,&draft,None).unwrap().unwrap();assert!(live.begin_speculative_edit(8,&candidate).is_ok());
    let target=Rc::get_mut(&mut candidate.scene).unwrap();let index=target.draws[0].image as usize;let image=&target.images[index];let mut rgba=image.rgba.clone();rgba[0]^=1;
    target.images[index]=Rc::new(crate::project_images::Image{width:image.width,height:image.height,rgba});
    assert!(live.begin_speculative_edit(8,&candidate).is_err());let after=live.prepare(0.,Default::default()).unwrap();assert_eq!(first.points[0].x,after.points[0].x);assert_eq!(original.raw(),&raw);
 }
 #[test] fn sidecar_replacement_is_rejected_before_publication(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);
    struct Temp(std::path::PathBuf);impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn png(pixel:[u8;4])->Vec<u8>{let mut out=Vec::new();{let mut enc=png::Encoder::new(&mut out,1,1);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);let mut writer=enc.write_header().unwrap();writer.write_image_data(&pixel).unwrap();}out}
    fn install(dir:&std::path::Path,data:&[u8]){std::fs::write(dir.join("one.png"),data).unwrap();let index=serde_json::json!({"version":1,"assets":[{"id":"one","file":"one.png","size":data.len(),"name":"one.png","mime":"image/png"}]});std::fs::write(dir.join("index.json"),serde_json::to_vec(&index).unwrap()).unwrap();}
    let root=std::env::temp_dir().join(format!("yappy-edit-assets-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
    std::fs::create_dir(&root).unwrap();let _cleanup=Temp(root.clone());let project=root.join("model.yappy.json");let dir=root.join("model.assets");std::fs::create_dir(&dir).unwrap();
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["image"]="asset:one".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();std::fs::write(&project,&bytes).unwrap();install(&dir,&png([10,20,30,255]));
    let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection_at(&original,Some(&project)).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();
    let unchanged=draft_scene_stage::prepare(9,&original,&draft,Some(&project)).unwrap().unwrap();assert!(live.begin_speculative_edit(9,&unchanged).is_ok());
    install(&dir,&png([11,20,30,255]));let changed=draft_scene_stage::prepare(9,&original,&draft,Some(&project)).unwrap().unwrap();
    assert!(live.begin_speculative_edit(9,&changed).is_err());assert_eq!(live.prepare(0.,Default::default()).unwrap().points[0].x,first.points[0].x);
    assert_eq!(std::fs::read(&project).unwrap(),bytes);assert_eq!(original.raw(),&raw);
 }
 // A CPU-only experiment: deliberately compiled only in tests. It is NOT a
 // GPU publication path; the caller must not use this with live surfaces.
 fn apply_cpu_for_test(candidate:PreparedCpuCandidate<'_>,live:&mut ProjectPlayback,revision:u64)->Result<(crate::draft_gpu_payload::GpuPayload,PreparedFrame),String>{
    if !candidate.is_current(live,revision){return Err("stale playback candidate".into());}
    let PreparedCpuCandidate{gpu,cpu,..}=candidate;
    Ok((gpu,cpu.install_prevalidated(live)))
 }
 /// This model deliberately assumes a synchronous, all-or-nothing fake GPU
 /// commit. It is not evidence that the SDL/wgpu implementation has that
 /// property, or that an async GPU error/device loss is recoverable.
 #[test] fn model_gpu_failure_and_cpu_handoff_keep_window_buffers_owned(){
    use crate::{draft_scene_stage,draft_gpu_transaction::HostEpoch,project_properties::{Draft,Field},static_project::Draw};
    #[derive(Clone,Copy)] struct View {draws:*const Draw,order:*const u32,revision:u64}
    struct FakeWindows {views:[View;2],commits:usize}
    impl FakeWindows {
        fn commit(&mut self,payload:&crate::draft_gpu_payload::GpuPayload,fail:bool)->bool{
            self.commits+=1;if fail{return false;}
            let next=View{draws:payload.draws().as_ptr(),order:payload.order().as_ptr(),revision:2};self.views=[next;2];true
        }
        fn check(&self,revision:u64){for view in self.views {assert_eq!(view.revision,revision);unsafe{assert_eq!((*view.draws).first,0);assert_eq!(*view.order,0);}}}
    }
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let old=View{draws:scene.draws.as_ptr(),order:first.order.as_ptr(),revision:1};let mut windows=FakeWindows{views:[old;2],commits:0};windows.check(1);
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();
    let stage=draft_scene_stage::prepare(31,&original,&draft,None).unwrap().unwrap();let make=|live:&mut ProjectPlayback|{let p=live.begin_speculative_edit(31,&stage).unwrap().render(live,31,1.,Default::default()).unwrap().into_gpu_payload().unwrap();p.prepare_cpu(live,31).unwrap()};
    let mut epoch=HostEpoch::new();let snapshot=epoch.snapshot();let stale=make(&mut live);epoch.invalidate();
    if snapshot.is_current(&epoch) && stale.is_current(&live,31){windows.commit(stale.gpu(),false);}drop(stale);assert_eq!(windows.commits,0);windows.check(1);assert_eq!(live.inspection.raw(),&raw);
    let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(snapshot.is_current(&epoch)&&candidate.is_current(&live,31));
    assert!(!windows.commit(candidate.gpu(),true));drop(candidate);windows.check(1);assert_eq!(live.inspection.raw(),&raw);assert_eq!(live.last_time,Some(0.));
    let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(snapshot.is_current(&epoch)&&candidate.is_current(&live,31));
    assert!(windows.commit(candidate.gpu(),false));
    // No callbacks, host events or fallible work may occur in this model
    // between the final guard check, fake commit and test-only CPU handoff.
    let (gpu,frame)=apply_cpu_for_test(candidate,&mut live,31).unwrap();windows.check(2);
    assert!((frame.points[0].x-first.points[0].x-5.).abs()<1e-5);assert_eq!(live.last_time,Some(1.));
    let next=live.prepare(2.,Default::default()).unwrap();assert!((next.points[0].x-frame.points[0].x).abs()<1e-5);assert!((next.points[0].y-frame.points[0].y-1.).abs()<1e-5);
    // End all simulated surface use before dropping the owner of borrowed data.
    drop(windows);drop(gpu);assert_eq!(original.raw(),&raw);
 }
 /// A test-only model with synchronous all-or-nothing fake GPU commit.
 /// Real wgpu commit, asynchronous errors, external event routing, ownership
 /// of active windows, and application publication are deliberately not covered.
 #[test] fn model_history_cpu_gpu_handoff_rejects_stale_and_failed_commits(){
    use crate::{draft_gpu_transaction::HostEpoch,draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let data=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let staged=draft_scene_stage::prepare_action(8,&original,&draft,DraftAction::Set{id,field:Field::X,value:x+5.},None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback|{let p=live.begin_speculative_edit(8,staged.scene()).unwrap().render(live,8,1.,Default::default()).unwrap().into_gpu_payload().unwrap();p.prepare_cpu(live,8).unwrap()};
    let mut epoch=HostEpoch::new();let mut commits=0;let mut active=0;
    let mut aba=draft.clone();aba.set(id,Field::X,x+1.).unwrap();aba.undo().unwrap();assert_eq!(aba.raw(),draft.raw());
    let candidate=make(&mut live);let snapshot=epoch.snapshot();if staged.is_current(&aba,8)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,8){commits+=1;}drop(candidate);assert_eq!(commits,0);
    let candidate=make(&mut live);let snapshot=epoch.snapshot();epoch.invalidate();if staged.is_current(&draft,8)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,8){commits+=1;}drop(candidate);assert_eq!(commits,0);
    let candidate=make(&mut live);let snapshot=epoch.snapshot();live.invalidate_speculation();if staged.is_current(&draft,8)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,8){commits+=1;}drop(candidate);assert_eq!(commits,0);
    // Inject a synchronous fake-GPU failure after all checks. No history,
    // playback, clock or active GPU state is changed.
    let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(staged.is_current(&draft,8)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,8));
    commits+=1;let fake_success=false;if fake_success{active=1;}drop(candidate);assert_eq!(active,0);assert_eq!(live.inspection.raw(),&raw);assert_eq!(draft.raw(),&raw);assert_eq!(live.last_time,Some(0.));
    let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(staged.is_current(&draft,8)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,8));
    commits+=1;active=1;let (gpu,frame)=apply_cpu_for_test(candidate,&mut live,8).unwrap();draft=staged.into_draft(&draft,8).unwrap();
    assert_eq!((commits,active),(2,1));assert_eq!(draft.raw(),live.inspection.raw());assert_eq!(live.last_time,Some(1.));assert!((frame.points[0].x-first.points[0].x-5.).abs()<1e-5);
    assert_eq!(gpu.order(),frame.order);assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&raw);assert_eq!(live.inspection.raw()["objects"][0]["base"]["x"].as_f64(),Some(x+5.));
    let next=live.prepare(2.,Default::default()).unwrap();assert!((next.points[0].y-frame.points[0].y-1.).abs()<1e-5);assert_eq!(original.raw(),&raw);
 }
 /// Model only: synchronous fake GPU, no host publication or async errors.
 #[test] fn model_mouse_y_history_handoff_rejects_stale_and_failure_each_step(){
    use crate::{draft_gpu_transaction::HostEpoch,draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    assert!(live.preview_visibility().select_index(0));assert!(live.preview_visibility().toggle_index(0));let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let y=raw["objects"][0]["base"]["y"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();let mut epoch=HostEpoch::new();let mut active=0;let mut commits=0;let mut owner:Option<crate::draft_gpu_payload::GpuPayload>=None;
    for step in 1..=3 {
        let action=match step {1=>DraftAction::SetBinding{id,field:BindingField::Y,source:"mouse.y"},2=>DraftAction::Undo,_=>DraftAction::Redo};
        let source=live.inspection.clone();let revision=50+step;let stage=draft_scene_stage::prepare_action(revision,&source,&draft,action,None).unwrap().unwrap();
        let mut input=InputValues::default();input.values.insert("mouse.y".into(),y+7.+step as f64);
        let make=|live:&mut ProjectPlayback|live.begin_speculative_edit(revision,stage.scene()).unwrap().render(live,revision,step as f64,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(live,revision).unwrap();
        let mut aba=draft.clone();aba.set(id,Field::X,x+0.25).unwrap();aba.undo().unwrap();assert_eq!(aba.raw(),draft.raw());
        let candidate=make(&mut live);let snapshot=epoch.snapshot();if stage.is_current(&aba,revision)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,revision){commits+=1;}drop(candidate);assert_eq!(commits,step-1);
        let candidate=make(&mut live);let snapshot=epoch.snapshot();epoch.invalidate();if stage.is_current(&draft,revision)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,revision){commits+=1;}drop(candidate);assert_eq!(commits,step-1);
        let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(stage.is_current(&draft,revision)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,revision));
        // Simulated synchronous failure leaves GPU, CPU, history and time alone.
        let failed=true;if !failed{active=step;}drop(candidate);assert_eq!(active,step-1);assert_eq!(live.inspection.raw(),draft.raw());assert_eq!(live.last_time,Some((step-1) as f64));
        let candidate=make(&mut live);let snapshot=epoch.snapshot();assert!(stage.is_current(&draft,revision)&&snapshot.is_current(&epoch)&&candidate.is_current(&live,revision));
        commits+=1;active=step;let (next_owner,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();owner=Some(next_owner);
        assert_eq!(draft.raw(),live.inspection.raw());assert!((frame.points[0].x-first.points[0].x-step as f32).abs()<1e-5);
        let expected_y=if step==2 {0.}else{7.+step as f32};assert!((frame.points[0].y-first.points[0].y-expected_y).abs()<1e-5);
        assert_eq!(frame.points[0].color[3],0.);assert_eq!(frame.selection.as_ref().map(|s|s.0.as_str()),Some(id));assert_eq!(owner.as_ref().unwrap().order(),frame.order);
    }
    assert_eq!((active,commits),(3,3));assert_eq!(draft.raw()["objects"][0]["baseBindings"]["y"],"mouse.y");assert_eq!(original.raw(),&raw);
 }
 #[test] fn simulated_layer_handoff_keeps_selection_and_hidden_sprite_on_reordered_scene(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
    a["script"]="y = time\nlayer = 0".into();a["base"]["layer"]=0.into();b["script"]="layer = 1".into();b["base"]["layer"]=1.into();p["objects"]=serde_json::json!([a,b]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let source=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(source.clone(),inspect()).unwrap();
    let a=p["objects"][0]["id"].as_str().unwrap();let b=p["objects"][1]["id"].as_str().unwrap();let ai=source.draw_ids.iter().position(|v|v==a).unwrap();let bi=source.draw_ids.iter().position(|v|v==b).unwrap();
    assert!(live.preview_visibility().select_index(ai));assert!(live.preview_visibility().toggle_index(bi));live.prepare(0.,Default::default()).unwrap();
    let mut draft=Draft::new(&p).unwrap();draft.set(a,Field::Layer,2.).unwrap();let stage=draft_scene_stage::prepare(22,&original,&draft,None).unwrap().unwrap();assert_ne!(source.draw_ids,stage.scene.draw_ids);
    let candidate=live.begin_speculative_edit(22,&stage).unwrap().render(&live,22,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,22).unwrap();
    let (_gpu,frame)=apply_cpu_for_test(candidate,&mut live,22).unwrap();let ai=live.scene.draw_ids.iter().position(|v|v==a).unwrap();let bi=live.scene.draw_ids.iter().position(|v|v==b).unwrap();
    assert_eq!(live.visibility.selected_index(),Some(ai));assert_eq!(live.visibility.selected_id(&live.scene),Some(a));assert!(live.visibility.item(bi).unwrap().1);assert!(!live.visibility.item(ai).unwrap().1);
    assert_eq!(frame.selection.as_ref().unwrap().0,a);assert_eq!(frame.points[live.scene.draws[bi].first as usize].color[3],0.);
    let next=live.prepare(2.,Default::default()).unwrap();assert_eq!(next.selection.as_ref().unwrap().0,a);assert_eq!(next.points[live.scene.draws[bi].first as usize].color[3],0.);assert_eq!(original.raw(),&p);
 }
 // This exercises only the test-only CPU handoff, not application or GPU publication.
 #[test] fn simulated_layer_edit_undo_redo_preserves_clock_and_preview_state(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
    a["script"]="y = time\nlayer = 0".into();a["base"]["layer"]=0.into();b["script"]="layer = 1".into();b["base"]["layer"]=1.into();raw["objects"]=serde_json::json!([a,b]);
    let data=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspect()).unwrap();
    let a=raw["objects"][0]["id"].as_str().unwrap();let b=raw["objects"][1]["id"].as_str().unwrap();let ai=scene.draw_ids.iter().position(|v|v==a).unwrap();let bi=scene.draw_ids.iter().position(|v|v==b).unwrap();
    live.preview_visibility().select_index(ai);live.preview_visibility().toggle_index(bi);let first=live.prepare(0.,Default::default()).unwrap();let initial_y=first.points[scene.draws[ai].first as usize].y;
    let mut draft=Draft::new(&raw).unwrap();
    for (step,expected) in [(1,vec![b,a]),(2,vec![a,b]),(3,vec![b,a])] {
        let action=match step {1=>draft_scene_stage::DraftAction::Set{id:a,field:Field::Layer,value:2.},2=>draft_scene_stage::DraftAction::Undo,_=>draft_scene_stage::DraftAction::Redo};
        let source=live.inspection.clone();let revision=100+step;let staged=draft_scene_stage::prepare_action(revision,&source,&draft,action,None).unwrap().unwrap();
        assert_eq!(draft.raw(),source.raw());
        let candidate=live.begin_speculative_edit(revision,staged.scene()).unwrap().render(&live,revision,step as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!(staged.is_current(&draft,revision));
        let (_gpu,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=staged.into_draft(&draft,revision).unwrap();
        let ids:Vec<_>=frame.order.iter().map(|i|live.scene.draw_ids[*i as usize].as_str()).collect();assert_eq!(ids,expected);
        let ai=live.scene.draw_ids.iter().position(|v|v==a).unwrap();let bi=live.scene.draw_ids.iter().position(|v|v==b).unwrap();
        assert_eq!(live.visibility.selected_id(&live.scene),Some(a));assert!(live.visibility.item(bi).unwrap().1);assert_eq!(frame.points[live.scene.draws[bi].first as usize].color[3],0.);
        assert_eq!(frame.selection.as_ref().unwrap().0,a);assert!((frame.points[live.scene.draws[ai].first as usize].y-initial_y-step as f32).abs()<1e-5);
        assert_eq!(live.inspection.raw(),draft.raw());assert_eq!(live.last_time,Some(step as f64));
    }
    assert_eq!(original.raw(),&raw);assert_eq!(raw["objects"][0]["script"],"y = time\nlayer = 0");
 }
 /// The only currently supported binding handoff is a test-only CPU model.
 /// It does not publish to SDL/GPU or make the source project writable.
 #[test] fn simulated_mouse_binding_fork_preserves_animation_and_visibility(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let data=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    live.preview_visibility().select_index(0);live.preview_visibility().toggle_index(0);let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let staged=draft_scene_stage::prepare_action(18,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"mouse.x"},None).unwrap().unwrap();
    assert!(staged.scene().input_binding.is_some());let mut input=InputValues::default();input.values.insert("mouse.x".into(),x+12.);
    let frame=live.begin_speculative_edit(18,staged.scene()).unwrap().render(&live,18,1.,input.clone()).unwrap();
    assert!((frame.frame().points[0].x-first.points[0].x-12.).abs()<1e-5);assert!((frame.frame().points[0].y-first.points[0].y-1.).abs()<1e-5);assert_eq!(frame.frame().points[0].color[3],0.);assert_eq!(frame.frame().selection.as_ref().unwrap().0,id);
    let candidate=frame.into_gpu_payload().unwrap().prepare_cpu(&live,18).unwrap();assert!(candidate.is_current(&live,18));assert!(staged.is_current(&draft,18));
    let (_gpu,frame)=apply_cpu_for_test(candidate,&mut live,18).unwrap();draft=staged.into_draft(&draft,18).unwrap();assert_eq!(draft.raw(),live.inspection.raw());assert_eq!(draft.raw()["objects"][0]["script"],"y = time");assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"mouse.x");
    assert_eq!(live.last_time,Some(1.));input.values.insert("mouse.x".into(),x+15.);let next=live.prepare(2.,input).unwrap();assert!((next.points[0].x-frame.points[0].x-3.).abs()<1e-5);assert_eq!(next.points[0].color[3],0.);assert_eq!(next.selection.as_ref().unwrap().0,id);
    let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(19,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();assert!(undo.scene().input_binding.as_ref().unwrap().remove);
    let mut input=InputValues::default();input.values.insert("mouse.x".into(),x+15.);let candidate=live.begin_speculative_edit(19,undo.scene()).unwrap().render(&live,19,3.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,19).unwrap();
    let (_gpu,undone)=apply_cpu_for_test(candidate,&mut live,19).unwrap();draft=undo.into_draft(&draft,19).unwrap();assert_eq!(draft.raw(),&raw);assert_eq!(draft.raw(),live.inspection.raw());assert!((undone.points[0].x-first.points[0].x).abs()<1e-5);assert_eq!(undone.points[0].color[3],0.);
    let source=live.inspection.clone();let redo=draft_scene_stage::prepare_action(20,&source,&draft,DraftAction::Redo,None).unwrap().unwrap();assert!(!redo.scene().input_binding.as_ref().unwrap().remove);
    let mut input=InputValues::default();input.values.insert("mouse.x".into(),x+17.);let candidate=live.begin_speculative_edit(20,redo.scene()).unwrap().render(&live,20,4.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,20).unwrap();
    let (_gpu,redone)=apply_cpu_for_test(candidate,&mut live,20).unwrap();draft=redo.into_draft(&draft,20).unwrap();assert_eq!(draft.raw(),live.inspection.raw());assert!((redone.points[0].x-first.points[0].x-17.).abs()<1e-5);assert_eq!(redone.selection.as_ref().unwrap().0,id);assert!((redone.points[0].y-first.points[0].y-4.).abs()<1e-5);assert_eq!(live.last_time,Some(4.));assert_eq!(original.raw(),&raw);
 }
 #[test] fn stateful_target_keeps_smooth_state_through_binding_and_undo(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = smooth(mouse.x, 100)\ny = time".into();sprite["base"]["x"]=0.into();raw["objects"]=serde_json::json!([sprite]);raw["globals"]="global_a = 0\nglobal_b = 0".into();
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut live=ProjectPlayback::new(scene.clone(),inspect(&raw)).unwrap();let mut control=ProjectPlayback::new(scene,inspect(&raw)).unwrap();
    let input=|value|{let mut v=InputValues::default();v.values.insert("mouse.x".into(),value);v};
    live.prepare(0.,input(0.)).unwrap();control.prepare(0.,input(0.)).unwrap();live.prepare(0.05,input(100.)).unwrap();control.prepare(0.05,input(100.)).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (rev,action,now) in [(191,DraftAction::SetTextAt{id,field:BindingField::X,text:"global_a",now_ms:1},0.10),(192,DraftAction::SetTextAt{id,field:BindingField::X,text:"global_b",now_ms:2},0.15),(193,DraftAction::Undo,0.20)] {
        let stage=draft_scene_stage::prepare_action(rev,&inspect(draft.raw()),&draft,action,None).unwrap().unwrap();let expected=control.prepare(now,input(100.)).unwrap();
        let ready=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,now,input(100.)).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();
        for (a,b) in ready.frame().points.iter().zip(expected.points.iter()){assert!((a.x-b.x).abs()<1e-5&&(a.y-b.y).abs()<1e-5);}
        let (_gpu,_)=apply_cpu_for_test(ready,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();
    }assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"global_a");assert_eq!(original.raw(),&raw);
 }
 #[test] fn nonliteral_stateless_target_can_bind_replace_and_undo(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time * 2 + 3\ny = time".into();sprite["base"]["x"]=0.into();raw["objects"]=serde_json::json!([sprite]);raw["globals"]="global_a = 10\nglobal_b = 20".into();
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut live=ProjectPlayback::new(scene,inspect(&raw)).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (rev,action,expected) in [(181,DraftAction::SetTextAt{id,field:BindingField::X,text:"global_a",now_ms:1},12.),(182,DraftAction::SetTextAt{id,field:BindingField::X,text:"global_b",now_ms:2},24.),(183,DraftAction::Undo,16.)] {
        let stage=draft_scene_stage::prepare_action(rev,&inspect(draft.raw()),&draft,action,None).unwrap().unwrap();let ready=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,(rev-180) as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();
        assert!((ready.frame().points[0].x-initial.points[0].x-expected).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();
    }assert_eq!(draft.raw()["objects"][0]["script"],raw["objects"][0]["script"]);assert_eq!(original.raw(),&raw);
 }
 #[test] fn replace_global_binding_is_transactional_and_history_reversible(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["base"]["x"]=0.into();raw["objects"]=serde_json::json!([sprite]);raw["globals"]="global_a = 10 + time\nglobal_b = 20 + time".into();
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();
    let original=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect(&raw)).unwrap();let baseline=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (revision,source,expected) in [(151,"global_a",11.),(152,"global_b",22.)] {
        let inspection=inspect(draft.raw());let stage=draft_scene_stage::prepare_action(revision,&inspection,&draft,DraftAction::SetTextAt{id,field:BindingField::X,text:source,now_ms:revision},None).unwrap().unwrap();
        if revision==152 {assert!(stage.scene().input_binding.as_ref().unwrap().replaces.is_some());}
        let ready=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,(revision-150) as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!((ready.frame().points[0].x-baseline.points[0].x-expected).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();
    }
    let committed=draft.raw().clone();let inspection=inspect(&committed);assert!(draft_scene_stage::prepare_action(153,&inspection,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"missing"},None).is_err());assert_eq!(draft.raw(),&committed);
    for (revision,action,expected,source) in [(153,DraftAction::Undo,13.,"global_a"),(154,DraftAction::Redo,24.,"global_b")] {
        let stage=draft_scene_stage::prepare_action(revision,&inspect(draft.raw()),&draft,action,None).unwrap().unwrap();
        let ready=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,(revision-150) as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!((ready.frame().points[0].x-baseline.points[0].x-expected).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],source);
    }assert_eq!(draft.raw(),&committed);assert_eq!(original.raw(),&raw);
 }
 #[test] fn global_binding_is_guarded_live_reversible_and_reopenable(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["base"]["x"]=0.into();raw["objects"]=serde_json::json!([sprite]);raw["globals"]="global_move = 10 + time".into();
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();
    let original=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect(&raw)).unwrap();
    let initial=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let edit=draft_scene_stage::prepare_action(101,&original,&draft,DraftAction::SetTextAt{id,field:BindingField::X,text:"global_move",now_ms:1},None).unwrap().unwrap();
    let ready=live.begin_speculative_edit(101,edit.scene()).unwrap().render(&live,101,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,101).unwrap();
    assert!((ready.frame().points[0].x-initial.points[0].x-11.).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,101).unwrap();draft=edit.into_draft(&draft,101).unwrap();
    let edited=draft.raw().clone();let current=inspect(&edited);let reopened_scene=Rc::new(crate::static_project::from_inspection(&current).unwrap());
    let mut reopened=ProjectPlayback::new(reopened_scene,inspect(&edited)).unwrap();let reopened_frame=reopened.prepare(0.,Default::default()).unwrap();assert!((reopened_frame.points[0].x-initial.points[0].x-10.).abs()<1e-5);
    let undo=draft_scene_stage::prepare_action(102,&current,&draft,DraftAction::Undo,None).unwrap().unwrap();
    let ready=live.begin_speculative_edit(102,undo.scene()).unwrap().render(&live,102,2.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,102).unwrap();
    assert!((ready.frame().points[0].x-initial.points[0].x).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,102).unwrap();draft=undo.into_draft(&draft,102).unwrap();assert_eq!(draft.raw(),&raw);
    let redo=draft_scene_stage::prepare_action(103,&inspect(&raw),&draft,DraftAction::Redo,None).unwrap().unwrap();
    let ready=live.begin_speculative_edit(103,redo.scene()).unwrap().render(&live,103,3.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,103).unwrap();
    assert!((ready.frame().points[0].x-initial.points[0].x-13.).abs()<1e-5);let (_gpu,_)=apply_cpu_for_test(ready,&mut live,103).unwrap();draft=redo.into_draft(&draft,103).unwrap();assert_eq!(draft.raw(),&edited);assert_eq!(original.raw(),&raw);
    let mut shadow=raw.clone();shadow["objects"][0]["script"]="global_move = 30".into();let inspection=inspect(&shadow);let draft=Draft::new(&shadow).unwrap();
    assert!(draft_scene_stage::prepare_action(104,&inspection,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"global_move"},None).is_err());assert_eq!(draft.raw(),&shadow);
 }
 #[test] fn speculative_x_binding_uses_mouse_y_not_mouse_x(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let data=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut live=ProjectPlayback::new(scene,inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(31,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"mouse.y"},None).unwrap().unwrap();
    let mut input=InputValues::default();input.values.insert("mouse.x".into(),x+100.);input.values.insert("mouse.y".into(),x+9.);
    let candidate=live.begin_speculative_edit(31,stage.scene()).unwrap().render(&live,31,1.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,31).unwrap();
    assert!((candidate.frame().points[0].x-first.points[0].x-9.).abs()<1e-5);assert!((candidate.frame().points[0].y-first.points[0].y-1.).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert!(stage.is_current(&draft,31));
 }
 #[test] fn speculative_y_binding_roundtrips_with_original_x_animation(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time".into();raw["objects"]=serde_json::json!([sprite]);
    for binding_source in ["mouse.x","mouse.y"] {
    let bytes=serde_json::to_vec(&raw).unwrap();let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let y=raw["objects"][0]["base"]["y"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let staged=draft_scene_stage::prepare_action(41,&original,&draft,DraftAction::SetBinding{id,field:BindingField::Y,source:binding_source},None).unwrap().unwrap();let mut input=InputValues::default();input.values.insert(binding_source.into(),y+7.);
    let ready=live.begin_speculative_edit(41,staged.scene()).unwrap().render(&live,41,1.,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,41).unwrap();assert!((ready.frame().points[0].y-first.points[0].y-7.).abs()<1e-5);assert!((ready.frame().points[0].x-first.points[0].x-1.).abs()<1e-5);
    assert!(ready.is_current(&live,41)&&staged.is_current(&draft,41));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,41).unwrap();draft=staged.into_draft(&draft,41).unwrap();let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(42,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();
    let ready=live.begin_speculative_edit(42,undo.scene()).unwrap().render(&live,42,2.,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,42).unwrap();assert!((ready.frame().points[0].y-first.points[0].y).abs()<1e-5);assert!((ready.frame().points[0].x-first.points[0].x-2.).abs()<1e-5);assert!(ready.is_current(&live,42)&&undo.is_current(&draft,42));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,42).unwrap();draft=undo.into_draft(&draft,42).unwrap();assert_eq!(draft.raw(),&raw);
    let source=live.inspection.clone();let redo=draft_scene_stage::prepare_action(43,&source,&draft,DraftAction::Redo,None).unwrap().unwrap();
    input.values.insert(binding_source.into(),y+11.);let ready=live.begin_speculative_edit(43,redo.scene()).unwrap().render(&live,43,3.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,43).unwrap();
    assert!((ready.frame().points[0].y-first.points[0].y-11.).abs()<1e-5);assert!((ready.frame().points[0].x-first.points[0].x-3.).abs()<1e-5);assert!(ready.is_current(&live,43)&&redo.is_current(&draft,43));
    let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,43).unwrap();draft=redo.into_draft(&draft,43).unwrap();assert_eq!(draft.raw(),live.inspection.raw());assert_eq!(draft.raw()["objects"][0]["baseBindings"]["y"],binding_source);assert_eq!(original.raw(),&raw);
    }
 }
 #[test] fn rotation_mouse_binding_changes_geometry_and_undo_restores_it(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time".into();sprite["base"]["rotation"]=0.into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut live=ProjectPlayback::new(scene.clone(),inspect()).unwrap();let mut control=ProjectPlayback::new(scene,inspect()).unwrap();live.prepare(0.,Default::default()).unwrap();control.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();let staged=draft_scene_stage::prepare_action(51,&original,&draft,DraftAction::SetBinding{id,field:BindingField::Rotation,source:"mouse.y"},None).unwrap().unwrap();
    let mut input=InputValues::default();input.values.insert("mouse.y".into(),90.);let baseline=control.prepare(1.,input.clone()).unwrap();
    let ready=live.begin_speculative_edit(51,staged.scene()).unwrap().render(&live,51,1.,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,51).unwrap();
    assert!(ready.frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01));assert!(ready.is_current(&live,51)&&staged.is_current(&draft,51));
    let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,51).unwrap();draft=staged.into_draft(&draft,51).unwrap();
    let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(52,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();let baseline=control.prepare(2.,input.clone()).unwrap();
    let ready=live.begin_speculative_edit(52,undo.scene()).unwrap().render(&live,52,2.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,52).unwrap();
    assert!(ready.frame().points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<1e-5&&(a.y-b.y).abs()<1e-5));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,52).unwrap();draft=undo.into_draft(&draft,52).unwrap();assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn scale_binding_stages_geometry_and_undo_for_both_axes(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    for (field,name) in [(BindingField::SizeX,"sizeX"),(BindingField::SizeY,"sizeY")] {
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["base"]["sizeX"]=1.into();sprite["base"]["sizeY"]=1.into();raw["objects"]=serde_json::json!([sprite]);
        let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
        let mut live=ProjectPlayback::new(scene.clone(),inspect()).unwrap();let mut control=ProjectPlayback::new(scene,inspect()).unwrap();live.prepare(0.,Default::default()).unwrap();control.prepare(0.,Default::default()).unwrap();
        let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();let stage=draft_scene_stage::prepare_action(61,&original,&draft,DraftAction::SetBinding{id,field,source:"mouse.y"},None).unwrap().unwrap();
        let mut input=InputValues::default();input.values.insert("mouse.y".into(),2.);let baseline=control.prepare(1.,input.clone()).unwrap();let ready=live.begin_speculative_edit(61,stage.scene()).unwrap().render(&live,61,1.,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,61).unwrap();
        assert!(ready.frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01),"{name}");assert!(ready.is_current(&live,61)&&stage.is_current(&draft,61));
        let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,61).unwrap();draft=stage.into_draft(&draft,61).unwrap();let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(62,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();
        let baseline=control.prepare(2.,input.clone()).unwrap();let ready=live.begin_speculative_edit(62,undo.scene()).unwrap().render(&live,62,2.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,62).unwrap();
        assert!(ready.frame().points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<1e-5&&(a.y-b.y).abs()<1e-5));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,62).unwrap();draft=undo.into_draft(&draft,62).unwrap();assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
    }
 }
 /// CPU-only mask/geometry handoff; no GPU or editor publication.
 #[test] fn mask_shape_mouse_binding_handoff_preserves_cache_and_undo(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time".into();sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"y = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite,shape]);let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let index=scene.draws[0].mask;let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();live.commit_masks(first.masks).unwrap();let alpha=|image:&crate::project_images::Image,x:usize|image.rgba[(10*100+x)*4+3];assert_eq!(alpha(live.mask_image(index).unwrap(),5),255);
    let mut draft=Draft::new(&raw).unwrap();let stage=draft_scene_stage::prepare_action(71,&original,&draft,DraftAction::SetBinding{id:"cut",field:BindingField::X,source:"mouse.x"},None).unwrap().unwrap();let mut input=InputValues::default();input.values.insert("mouse.x".into(),30.);
    let ready=live.begin_speculative_edit(71,stage.scene()).unwrap().render(&live,71,1.,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,71).unwrap();
    assert_eq!(alpha(&ready.gpu().images()[index as usize],5),0);assert_eq!(alpha(live.mask_image(index).unwrap(),5),255);assert!(std::ptr::eq(ready.cpu.masks.image(index).unwrap(),ready.gpu().images()[index as usize].as_ref()));
    assert!(ready.is_current(&live,71)&&stage.is_current(&draft,71));let (gpu,_frame)=apply_cpu_for_test(ready,&mut live,71).unwrap();draft=stage.into_draft(&draft,71).unwrap();assert!(std::ptr::eq(live.mask_image(index).unwrap(),gpu.images()[index as usize].as_ref()));
    assert_eq!(alpha(live.mask_image(index).unwrap(),5),0);assert_eq!(draft.raw(),live.inspection.raw());
    let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(72,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();let ready=live.begin_speculative_edit(72,undo.scene()).unwrap().render(&live,72,2.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,72).unwrap();
    assert_eq!(alpha(&ready.gpu().images()[index as usize],5),255);assert_eq!(alpha(live.mask_image(index).unwrap(),5),0);assert!(ready.is_current(&live,72)&&undo.is_current(&draft,72));
    let (gpu,_frame)=apply_cpu_for_test(ready,&mut live,72).unwrap();draft=undo.into_draft(&draft,72).unwrap();assert!(std::ptr::eq(live.mask_image(index).unwrap(),gpu.images()[index as usize].as_ref()));assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn simulated_cpu_handoff_continues_clock_visibility_and_mask_cache(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite,shape]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    assert!(live.preview_visibility().select_index(0));assert!(live.preview_visibility().toggle_index(0));
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(23,&original,&draft,None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback|{let packet=live.begin_speculative_edit(23,&stage).unwrap().render(live,23,10.,Default::default()).unwrap().into_gpu_payload().unwrap();packet.prepare_cpu(live,23).unwrap()};
    let stale=make(&mut live);live.invalidate_speculation();assert!(apply_cpu_for_test(stale,&mut live,23).is_err());assert_eq!(live.inspection.raw(),&raw);assert_eq!(live.last_time,Some(0.));
    let candidate=make(&mut live);let sibling=make(&mut live);assert!(sibling.is_current(&live,23));
    let (gpu,frame)=apply_cpu_for_test(candidate,&mut live,23).unwrap();assert!(!sibling.is_current(&live,23));
    assert!((frame.points[0].x-first.points[0].x-5.).abs()<1e-5);assert_eq!(frame.points[0].color[3],0.);assert_eq!(frame.selection.as_ref().unwrap().0,id);
    assert_eq!(live.last_time,Some(10.));let mask=gpu.scene().draws[0].mask;assert!(std::ptr::eq(live.mask_image(mask).unwrap(),gpu.images()[mask as usize].as_ref()));
    assert!(live.prepare(9.,Default::default()).is_err());let same=live.prepare(10.,Default::default()).unwrap();assert!(same.masks.is_empty());assert_eq!(same.points[0].color[3],0.);assert_eq!(same.selection.as_ref().unwrap().0,id);
    let next=live.prepare(11.,Default::default()).unwrap();assert_eq!(next.masks.len(),1);assert!((next.points[0].x-frame.points[0].x).abs()<1e-5);assert!((next.points[0].y-frame.points[0].y-1.).abs()<1e-5);
    live.commit_masks(next.masks).unwrap();let again=live.prepare(11.,Default::default()).unwrap();assert!(again.masks.is_empty());assert_eq!(original.raw(),&raw);
 }
 #[test] fn cpu_preflight_prepares_mask_cache_and_frame_without_publishing(){
    use crate::{draft_scene_stage,project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite,shape]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(23,&original,&draft,None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback|live.begin_speculative_edit(23,&stage).unwrap().render(live,23,10.,Default::default()).unwrap().into_gpu_payload().unwrap();
    let packet=make(&mut live);let ready=packet.prepare_cpu(&live,23).unwrap();assert!(ready.is_current(&live,23));
    let mask=ready.cpu.scene.draws[0].mask;assert!(std::ptr::eq(ready.cpu.masks.image(mask).unwrap(),ready.gpu().images()[mask as usize].as_ref()));
    assert_eq!(ready.cpu.inspection.raw()["objects"][0]["base"]["x"].as_f64(),Some(x+5.));
    assert!((ready.frame().points[0].x-first.points[0].x-5.).abs()<1e-5);assert_eq!(ready.frame().order,ready.gpu().order());assert!(ready.frame().masks.is_empty());assert_eq!(ready.cpu.now,10.);
    let mut cloned=ready.cpu.motion.fork().unwrap();let rig_frame=cloned.tick(10.,Default::default()).unwrap();
    assert!(ready.cpu.masks.prepare(&rig_frame).unwrap().is_empty());assert!(ready.cpu.meshes.evaluate(&rig_frame).is_ok());assert_eq!(ready.cpu.order.order(&rig_frame).unwrap(),[0]);
    let mut inputs=InputValues::default();ready.cpu.adapters.blink.clone().apply(10_000.,&mut inputs).unwrap();
    let stale=make(&mut live);live.preview_visibility().toggle_index(0);assert!(!ready.is_current(&live,23));assert!(stale.prepare_cpu(&live,23).is_err());
    let next=live.prepare(1.,Default::default()).unwrap();assert!((next.points[0].x-first.points[0].x).abs()<1e-5);assert_eq!(next.points[0].color[3],0.);assert_eq!(original.raw(),&raw);
 }
 #[test] fn preview_visibility_survives_ticks_without_changing_rig_or_inspection(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = time".into();raw["objects"]=serde_json::json!([a]);
    let bytes=serde_json::to_vec(&raw).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),data).unwrap();let before=playback.prepare(0.,Default::default()).unwrap();assert!(before.points[0].color[3]>0.);
    playback.preview_visibility().select(false);playback.preview_visibility().toggle();let hidden=playback.prepare(1.,Default::default()).unwrap();
    assert_eq!(hidden.points[0].color[3],0.);assert_eq!(hidden.selection.as_ref().map(|x|x.0.as_str()),Some(scene.draw_ids[0].as_str()));assert!((hidden.points[0].x-before.points[0].x-1.).abs()<1e-5);
    playback.preview_visibility().reset();let shown=playback.prepare(2.,Default::default()).unwrap();assert!(shown.points[0].color[3]>0.);assert!(shown.selection.is_none());assert!((shown.points[0].x-before.points[0].x-2.).abs()<1e-5);
    assert_eq!(serde_json::to_vec(playback.inspection.raw()).unwrap(),bytes);
 }
 /// Offline EventSub fixtures only: verifies coexistence and state transfer,
 /// not authentication, websocket delivery, live host integration or GPU commit.
 #[test] fn mouse_binding_handoff_keeps_synthetic_twitch_hold_and_invalidation(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = twitch.redeem_test * 20".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let mut live=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(81,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"mouse.x"},None).unwrap().unwrap();let event=br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#;
    live.ingest_twitch_bytes(0,event,0.1).unwrap();let mut input=InputValues::default();input.values.insert("mouse.x".into(),x+5.);
    let stale=live.begin_speculative_edit(81,stage.scene()).unwrap().render(&live,81,0.2,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,81).unwrap();
    assert!((stale.frame().points[0].y-first.points[0].y-20.).abs()<1e-5);live.disconnect_twitch();assert!(!stale.is_current(&live,81));drop(stale);
    live.ingest_twitch_bytes(0,event,0.3).unwrap();let ready=live.begin_speculative_edit(81,stage.scene()).unwrap().render(&live,81,0.4,input.clone()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,81).unwrap();
    assert!(ready.is_current(&live,81)&&stage.is_current(&draft,81));assert!((ready.frame().points[0].x-first.points[0].x-5.).abs()<1e-5);assert!((ready.frame().points[0].y-first.points[0].y-20.).abs()<1e-5);
    let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,81).unwrap();draft=stage.into_draft(&draft,81).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
    let held=live.prepare(1.,input.clone()).unwrap();assert!((held.points[0].y-first.points[0].y-20.).abs()<1e-5);let expired=live.prepare(4.,input).unwrap();assert!((expired.points[0].y-first.points[0].y).abs()<1e-5);assert!((expired.points[0].x-first.points[0].x-5.).abs()<1e-5);assert_eq!(original.raw(),&raw);
 }
 /// Offline-only, no real Twitch connection or GPU publication.
 #[test] fn synthetic_twitch_input_binding_is_guarded_and_reversible(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();let stage=draft_scene_stage::prepare_action(91,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"twitch.redeem_test"},None).unwrap().unwrap();
    let stale=live.begin_speculative_edit(91,stage.scene()).unwrap().render(&live,91,0.05,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,91).unwrap();
    let event=br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#;live.ingest_twitch_bytes(0,event,0.1).unwrap();assert!(!stale.is_current(&live,91));drop(stale);
    // A disconnect must invalidate the prepared input-bearing candidate and
    // clear its hold without affecting unrelated animation or the draft.
    let stale=live.begin_speculative_edit(91,stage.scene()).unwrap().render(&live,91,0.15,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,91).unwrap();
    assert!((stale.frame().points[0].x-first.points[0].x-1.).abs()<1e-5);live.disconnect_twitch();assert!(!stale.is_current(&live,91));drop(stale);
    let offline=live.begin_speculative_edit(91,stage.scene()).unwrap().render(&live,91,0.15,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,91).unwrap();
    assert!((offline.frame().points[0].x-first.points[0].x).abs()<1e-5);assert!((offline.frame().points[0].y-first.points[0].y-0.15).abs()<1e-5);drop(offline);assert_eq!(draft.raw(),&raw);
    live.ingest_twitch_bytes(0,event,0.16).unwrap();
    let ready=live.begin_speculative_edit(91,stage.scene()).unwrap().render(&live,91,0.2,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,91).unwrap();assert!((ready.frame().points[0].x-first.points[0].x-1.).abs()<1e-5);assert!((ready.frame().points[0].y-first.points[0].y-0.2).abs()<1e-5);
    assert!(ready.is_current(&live,91)&&stage.is_current(&draft,91));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,91).unwrap();draft=stage.into_draft(&draft,91).unwrap();
    let source=live.inspection.clone();let undo=draft_scene_stage::prepare_action(92,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();let ready=live.begin_speculative_edit(92,undo.scene()).unwrap().render(&live,92,0.5,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,92).unwrap();assert!((ready.frame().points[0].x-first.points[0].x).abs()<1e-5);
    assert!(ready.is_current(&live,92)&&undo.is_current(&draft,92));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,92).unwrap();draft=undo.into_draft(&draft,92).unwrap();assert_eq!(draft.raw(),&raw);
    let source=live.inspection.clone();let redo=draft_scene_stage::prepare_action(93,&source,&draft,DraftAction::Redo,None).unwrap().unwrap();let ready=live.begin_speculative_edit(93,redo.scene()).unwrap().render(&live,93,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,93).unwrap();assert!((ready.frame().points[0].x-first.points[0].x-1.).abs()<1e-5);
    assert!(ready.is_current(&live,93)&&redo.is_current(&draft,93));let (_gpu,_frame)=apply_cpu_for_test(ready,&mut live,93).unwrap();draft=redo.into_draft(&draft,93).unwrap();assert_eq!(draft.raw(),live.inspection.raw());let expired=live.prepare(4.,Default::default()).unwrap();assert!((expired.points[0].x-first.points[0].x).abs()<1e-5);assert!((expired.points[0].y-first.points[0].y-4.).abs()<1e-5);assert_eq!(original.raw(),&raw);
 }
 #[test] fn synthetic_twitch_reward_reaches_rig_frame_but_production_refuses(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = twitch.redeem_test * 20".into();p["objects"]=serde_json::json!([sprite]);
    p["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());
    assert!(ProjectPlayback::new(scene.clone(),crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()).err().unwrap().contains("twitch"));
    let mut playback=ProjectPlayback::build(scene,data,true).unwrap();let before=playback.prepare(0.,Default::default()).unwrap();
    playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,1.).unwrap();let active=playback.prepare(1.,Default::default()).unwrap();assert!((active.points[0].x-before.points[0].x-20.).abs()<1e-5);
    let expired=playback.prepare(4.,Default::default()).unwrap();assert!((expired.points[0].x-before.points[0].x).abs()<1e-5);
 }
 #[test] fn optional_twitch_idle_and_disconnect_do_not_stop_other_animation(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="x = time + twitch.redeem_test * 20".into();p["objects"]=serde_json::json!([sprite]);
    p["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new_with_twitch(scene,data).unwrap();
    let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(1.,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-1.).abs()<1e-5);
    playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,2.).unwrap();let live=playback.prepare(2.,Default::default()).unwrap();assert!((live.points[0].x-a.points[0].x-22.).abs()<1e-5);
    playback.disconnect_twitch();let offline=playback.prepare(3.,Default::default()).unwrap();assert!((offline.points[0].x-a.points[0].x-3.).abs()<1e-5);
 }
 #[test] fn one_frame_drives_sprite_moving_shape_and_mask_strength(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = time\nmask = 0.5".into();a["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,shape]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();
    let mut a=playback.prepare(0.,Default::default()).unwrap();let first=a.masks[0].image.clone();playback.commit_masks(std::mem::take(&mut a.masks)).unwrap();
    let b=playback.prepare(10.,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-10.).abs()<1e-5);assert_eq!(b.points[0].color[2],2.5);assert_eq!(b.masks.len(),1);
    assert_eq!(first.rgba[(10*100+5)*4+3],255);assert_eq!(b.masks[0].image.rgba[(10*100+5)*4+3],0);
 }
 #[test] fn visual_test_projects_open_animate_and_keep_their_source_files(){
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scene-visual");
    for filename in ["01_embedded.yappy.json","02_sidecar.yappy.json","03_visibility.yappy.json"] {
        let path=root.join(filename);let before=std::fs::read(&path).unwrap();let inspection=crate::project_inspect::inspect_reader(before.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection_at(&inspection,Some(&path)).unwrap());
        assert_eq!(scene.draws.len(),if filename.starts_with("03_"){2}else{5});let mut live=ProjectPlayback::new(scene,inspection).unwrap();let frame=live.prepare(0.,Default::default()).unwrap();
        if filename.starts_with("03_"){let index=live.scene.draw_ids.iter().position(|id|id=="hidden").unwrap();let point=live.scene.draws[index].first as usize;assert_eq!(frame.points[point].color[3],0.);live.set_manual("manual",1.).unwrap();assert!(live.prepare(1.,Default::default()).unwrap().points[point].color[3]>0.);}
        assert_eq!(std::fs::read(&path).unwrap(),before);
    }
 }
 #[test] fn jpeg_and_webp_sprites_reach_real_scene_and_live_frames_without_rewriting_project(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="jpeg_sprite".into();a["image"]=format!("data:image/jpeg;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-oriented.jpg"))).into();a["script"]="x = time".into();
    let mut b=a.clone();b["id"]="webp_sprite".into();b["image"]=format!("data:image/webp;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-static.webp"))).into();b["script"]="".into();p["objects"]=serde_json::json!([a,b]);p["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let index=scene.draw_ids.iter().position(|id|id=="jpeg_sprite").unwrap();let draw=scene.draws[index];let image=&scene.images[draw.image as usize];assert_eq!((image.width,image.height),(2,3));let webp=scene.draws[scene.draw_ids.iter().position(|id|id=="webp_sprite").unwrap()];assert_eq!(scene.images[webp.image as usize].rgba[7],128);
    let mut live=ProjectPlayback::new(scene,inspection).unwrap();let first=live.prepare(0.,Default::default()).unwrap();let second=live.prepare(1.,Default::default()).unwrap();let i=draw.first as usize;assert!((second.points[i].x-first.points[i].x-1.).abs()<1e-5);assert_eq!(live.inspection().raw(),&p);
 }
 #[test] fn polygon_mask_moves_with_live_sprite_and_restores_after_failed_update(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="sprite".into();a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":20},{"x":0,"y":20}],"invert":false,"feather":0});a["script"]="x = time * 10".into();p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let first=live.prepare(0.,Default::default()).unwrap();assert_eq!(first.masks.len(),1);let index=first.masks[0].index;live.commit_masks(first.masks).unwrap();let changed=live.prepare(1.,Default::default()).unwrap();assert_eq!(changed.masks.len(),1);let alpha=|im:&crate::project_images::Image,x:usize|im.rgba[(15*100+x)*4+3];assert_eq!(alpha(live.mask_image(index).unwrap(),15),255);assert_eq!(alpha(&changed.masks[0].image,15),0);assert_eq!(alpha(&changed.masks[0].image,25),255);live.commit_masks(changed.masks).unwrap();assert_eq!(alpha(live.mask_image(index).unwrap(),15),0);assert_eq!(live.inspection().raw(),&p);
 }
 #[test] fn file_mask_reaches_live_frame_and_moves_without_mutating_project(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="sprite".into();a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"file","file":a["image"].clone(),"invert":true,"feather":0});a["script"]="x = time * 10".into();p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let draw=scene.draws[0];assert_ne!(draw.mask,0);assert!(Rc::ptr_eq(&scene.images[draw.image as usize],scene.mask_sources.get(&draw.mask).unwrap()));let mut live=ProjectPlayback::new(scene,inspection).unwrap();let first=live.prepare(0.,Default::default()).unwrap();assert_eq!(first.masks.len(),1);let initial=first.masks[0].image.clone();live.commit_masks(first.masks).unwrap();let next=live.prepare(1.,Default::default()).unwrap();assert_eq!(next.masks.len(),1);assert_ne!(initial.rgba,next.masks[0].image.rgba);assert!((next.points[0].x-10.-live.scene.geometry.triangles[0].x).abs()<1e-5);assert!(std::ptr::eq(live.mask_image(draw.mask).unwrap(),initial.as_ref()));live.commit_masks(next.masks).unwrap();assert_eq!(live.inspection().raw(),&p);
 }
 #[test] fn inherited_mesh_positions_update_with_source_frame_without_rewriting_data(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut source=p["objects"][0].clone();source["id"]="source".into();source["base"]["x"]=0.into();source["base"]["y"]=0.into();source["pivot"]=serde_json::json!({"x":0,"y":0});source["script"]="x = time * 10000".into();let mut child=source.clone();child["id"]="child".into();child["parentId"]="source".into();child["deformParent"]=true.into();child["script"]="x = 0\ny = 0".into();let mut pose=serde_json::Map::new();for v in source["artMesh"]["vertices"].as_array().unwrap(){pose.insert(v["id"].as_str().unwrap().to_owned(),serde_json::json!({"x":1,"y":0}));}source["artPose"]=pose.into();p["objects"]=serde_json::json!([source,child]);p["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let index=scene.draw_ids.iter().position(|id|id=="child").unwrap();let first_vertex=scene.draws[index].first as usize;let mut live=ProjectPlayback::new(scene,inspection).unwrap();let first=live.prepare(0.,Default::default()).unwrap();let later=live.prepare(1.,Default::default()).unwrap();assert!((first.points[first_vertex].x-later.points[first_vertex].x-1.).abs()<1e-5,"first={}, later={}",first.points[first_vertex].x,later.points[first_vertex].x);assert_eq!(first.points[first_vertex].uv,later.points[first_vertex].uv);assert_eq!(live.inspection().raw(),&p);
    // With no child x/y assignments, ordinary rig inheritance follows the
    // parent as well as inheriting its mesh deformation.
    let mut following=p.clone();following["objects"][1]["script"]="".into();let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&following).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let index=scene.draw_ids.iter().position(|id|id=="child").unwrap();let vertex=scene.draws[index].first as usize;let mut playback=ProjectPlayback::new(scene,data).unwrap();let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(1.,Default::default()).unwrap();assert!((b.points[vertex].x-a.points[vertex].x-10000.).abs()<1e-4);
 }
 #[test] fn initially_hidden_sprite_can_be_revealed_by_live_script_but_static_preview_stays_hidden(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="hidden".into();a["base"]["visible"]=0.into();a["script"]="visible = manual.value".into();
    let mut b=a.clone();b["id"]="disabled".into();b["enabled"]=false.into();p["objects"]=serde_json::json!([a,b]);p["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"flag"}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());assert_eq!(scene.draw_ids,["hidden"]);assert!(scene.geometry.triangles.iter().all(|v|v.color[3]==0.));
    let mut live=ProjectPlayback::new(scene,data).unwrap();let hidden=live.prepare(0.,Default::default()).unwrap();assert!(hidden.points.iter().all(|p|p.color[3]==0.));live.set_manual("manual",1.).unwrap();let shown=live.prepare(1.,Default::default()).unwrap();assert!(shown.points.iter().all(|p|p.color[3]>0.));live.set_manual("manual",0.).unwrap();let again=live.prepare(2.,Default::default()).unwrap();assert!(again.points.iter().all(|p|p.color[3]==0.));assert_eq!(live.inspection().raw(),&p);
 }
 #[test] fn manual_enum_constants_and_inputs_drive_one_rig_frame(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = mode.value == walk ? 8 : 0".into();p["objects"]=serde_json::json!([a]);
    p["modules"]=serde_json::json!([{"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"}]}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();
    let a=playback.prepare(0.,Default::default()).unwrap();playback.set_manual("mode",1.).unwrap();let b=playback.prepare(1.,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-8.).abs()<1e-5);
 }
 #[test] fn physics_local_source_is_watched_and_general_config_binding_rejected(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="turn = 30\nx = physics.tail.tip".into();let id=a["id"].as_str().unwrap().to_owned();p["objects"]=serde_json::json!([a]);
    p["modules"]=serde_json::json!([{"type":"physics","name":"physics","enabled":true,"config":{"chains":[{"name":"tail","x":[],"y":[],"rotation":[{"param":format!("{id}.turn"),"min":-1,"max":1,"weight":1,"invert":false,"mode":"sum"}],"gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","parent":null,"length":60,"rest":0,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"angle","outputSpace":"parent"}]}]}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();
    let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(0.1,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x).abs()>0.01);
    p["modules"][0]["configBindings"]=serde_json::json!({"gainX":"manual.value"});let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());assert!(ProjectPlayback::new(scene,data).is_err());
 }
 #[test] fn microphone_snapshot_drives_real_project_frame(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = mic.talking * 10".into();p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([{"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"default"}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();assert!(playback.needs_microphone());
    let a=playback.prepare(0.,Default::default()).unwrap();playback.sample_microphone(&[0.1;1024],0.04,48000.).unwrap();let b=playback.prepare(0.04,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-10.).abs()<1e-5);
 }
 #[test] fn live_viseme_fft_drives_one_project_frame(){
    let mut samples=[0f32;1024];for (i,x) in samples.iter_mut().enumerate(){*x=0.1*(std::f32::consts::TAU*32.*i as f32/1024.).sin();}
    let bands=crate::viseme_analysis::SpectrumAnalyzer::default().sample(&samples,48000.).unwrap();
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = mouth.a * 10".into();p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([{"type":"viseme","name":"mouth","enabled":true,"source":"live","config":{"deviceId":"default","gate":-50,"contrast":3,"normalize":false,"visemes":[{"name":"a","templates":[bands]}]}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();assert!(playback.needs_microphone());
    let a=playback.prepare(0.,Default::default()).unwrap();playback.sample_microphone(&samples,0.04,48000.).unwrap();let b=playback.prepare(0.04,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-10.).abs()<1e-4);
 }
 #[test] fn tracker_packet_drives_project_and_expires(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = vts.head_x".into();p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([{"type":"vtuberstudio","name":"vts","enabled":true,"config":{"source":{"transport":"vtuberstudio","trackerStaleMs":3000,"mapping":[{"input":"head_x","path":"$.head.rx","min":-90,"max":90}]}}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();assert_eq!(playback.vtube_endpoints().len(),1);
    let a=playback.prepare(0.,Default::default()).unwrap();playback.ingest_vtube(0,br#"{"Rotation":{"x":20}}"#,0.1).unwrap();let b=playback.prepare(0.1,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-20.).abs()<1e-5);let c=playback.prepare(3.2,Default::default()).unwrap();assert!((c.points[0].x-a.points[0].x).abs()<1e-5);
 }
 #[test] fn mouse_binding_namespace_guard_rejects_collisions(){
    let mut p=serde_json::json!({"objects":[{"id":"a"}],"modules":[{"type":"mouse","name":"mouse","enabled":true,"config":{}}]});
    assert!(unambiguous_mouse_provider(&p,"mouse"));assert!(!unambiguous_mouse_provider(&p,"missing"));
    p["modules"].as_array_mut().unwrap().push(serde_json::json!({"type":"manual","name":"mouse","enabled":true}));assert!(!unambiguous_mouse_provider(&p,"mouse"));
    p["modules"][1]["enabled"]=false.into();assert!(unambiguous_mouse_provider(&p,"mouse"));
    p["objects"][0]["id"]="mouse".into();assert!(!unambiguous_mouse_provider(&p,"mouse"));
 }
 #[test] fn shared_mouse_snapshot_drives_project_frame(){
    use crate::mouse_input::{Rect,Screen,MouseSample};
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = cursor.x * 10 + cursor.wheel".into();p["objects"]=serde_json::json!([a]);p["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{"space":"monitor","monitor":"0","offsetX":0,"offsetY":0,"buttons":[]}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();assert!(playback.needs_mouse());assert!(playback.provides_mouse_axis("cursor.x"));assert!(!playback.provides_mouse_axis("mouse.x"));
    let a=playback.prepare(0.,Default::default()).unwrap();let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};let sample=MouseSample{x:100.,y:50.,wheel:1.,..Default::default()};playback.sample_mouse(&sample,&screen);let b=playback.prepare(0.1,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-11.).abs()<1e-5);
 }
 #[test] fn speculative_edit_uses_sampled_mouse_and_rejects_later_sample(){
    use crate::{mouse_input::{Rect,Screen,MouseSample},draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["base"]["y"]=0.into();object["script"]="x = cursor.x * 10 + cursor.wheel".into();raw["objects"]=serde_json::json!([object]);
    raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{"space":"monitor","monitor":"0","offsetX":0,"offsetY":0,"buttons":[]}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};
    let initial=live.prepare(0.,Default::default()).unwrap();let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();
    let stage=draft_scene_stage::prepare_action(41,&original,&draft,DraftAction::SetText{id,field:BindingField::Y,text:"5"},None).unwrap().unwrap();
    live.sample_mouse(&MouseSample{x:100.,y:50.,wheel:1.,..Default::default()},&screen);
    let candidate=live.begin_speculative_edit(41,stage.scene()).unwrap().render(&live,41,0.1,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,41).unwrap();
    assert!((candidate.frame().points[0].x-initial.points[0].x-11.).abs()<1e-5);assert!((candidate.frame().points[0].y-initial.points[0].y-5.).abs()<1e-5);
    assert!(candidate.is_current(&live,41));live.sample_mouse(&MouseSample{x:50.,y:50.,wheel:0.,..Default::default()},&screen);assert!(!candidate.is_current(&live,41));
    drop(candidate);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn renamed_mouse_binding_samples_and_restores_history(){
    use crate::{mouse_input::{Rect,Screen,MouseSample},draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["base"]["x"]=0.into();object["script"]="x = -0.5\ny = time".into();raw["objects"]=serde_json::json!([object]);
    raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();assert!(live.preview_visibility().select_index(0));
    let baseline=live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();
    let stage=draft_scene_stage::prepare_action(1,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"cursor.x"},None).unwrap().unwrap();assert_eq!(stage.scene().added_mouse_axis(),Some("cursor.x"));
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};live.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);
    let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,0.1,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();
    assert!((candidate.frame().points[0].x-baseline.points[0].x-1.).abs()<1e-5);
    let (_,frame)=apply_cpu_for_test(candidate,&mut live,1).unwrap();draft=stage.into_draft(&draft,1).unwrap();assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"cursor.x");assert_eq!(frame.selection.as_ref().unwrap().0,id);
    for (revision,action,present) in [(2,DraftAction::Undo,false),(3,DraftAction::Redo,true)] {
        let source=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&source,&draft,action,None).unwrap().unwrap();
        assert_eq!(stage.scene().added_mouse_axis(),if present{Some("cursor.x")}else{None});
        let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw()["objects"][0].get("baseBindings").is_some(),present);assert_eq!(frame.selection.as_ref().unwrap().0,id);assert!((frame.points[0].x-baseline.points[0].x-if present{1.}else{0.}).abs()<1e-5);assert_eq!(draft.raw()["objects"][0]["script"],"x = -0.5\ny = time");
    }
    assert_eq!(original.raw(),&raw);
 }
 #[test] fn child_mouse_binding_stages_geometry_and_undo_redo_without_restarting_parent(){
    use crate::{mouse_input::{Rect,Screen,MouseSample},draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=0.into();child["script"]="".into();
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["script"]="y = time".into();
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();assert!(live.preview_visibility().select_index(0));assert_eq!(live.selected_id(),Some("child"));
    let baseline=live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(1,&original,&draft,DraftAction::SetBinding{id:"child",field:BindingField::X,source:"cursor.x"},None).unwrap().unwrap();
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};live.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);
    let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,0.1,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();
    assert!((candidate.frame().points[0].x-baseline.points[0].x-1.).abs()<1e-5);assert!((candidate.frame().points[0].y-baseline.points[0].y-0.1).abs()<1e-5);
    let (_,frame)=apply_cpu_for_test(candidate,&mut live,1).unwrap();draft=stage.into_draft(&draft,1).unwrap();assert_eq!(frame.selection.as_ref().unwrap().0,"child");
    for (revision,action,present) in [(2,DraftAction::Undo,false),(3,DraftAction::Redo,true)] {
        let source=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&source,&draft,action,None).unwrap().unwrap();
        let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw()["objects"][1].get("baseBindings").is_some(),present);assert_eq!(frame.selection.as_ref().unwrap().0,"child");
        assert!((frame.points[0].y-baseline.points[0].y-revision as f32).abs()<1e-5);
    }
    assert_eq!(original.raw(),&raw);
 }
 #[test] fn skew_and_opacity_sources_stage_undo_redo_and_reload(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    for field in [BindingField::SkewX,BindingField::SkewY,BindingField::Opacity] {
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["script"]="skewX = 0\nskewY = 0\nopacity = 1\ny = time".into();raw["objects"]=serde_json::json!([child]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
        let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
        for (revision,action,present) in [(1,DraftAction::SetBinding{id:"child",field,source:"manual.value"},true),(2,DraftAction::Undo,false),(3,DraftAction::Redo,true)] {
            let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
            let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw(),live.inspection.raw());assert_eq!(draft.raw()["objects"][0].get("baseBindings").is_some(),present);assert_eq!(frame.points.is_empty(),false);
        }
        let data=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();assert!(crate::project_motion::ProjectMotion::with_physics(&inspection).is_ok());assert_eq!(original.raw(),&raw);
    }
 }
 #[test] fn appended_layer_assignment_is_undoable_and_redoable(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for sprite in [&mut a,&mut b] {sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();}a["id"]="a".into();a["base"]["layer"]=0.into();a["script"]="y = time".into();b["id"]="b".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();raw["objects"]=serde_json::json!([a,b]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (i,(action,expected)) in [(DraftAction::Set{id:"a",field:Field::Layer,value:2.},vec!["b","a"]),(DraftAction::Undo,vec!["a","b"]),(DraftAction::Redo,vec!["b","a"])].into_iter().enumerate(){let revision=i as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();let order:Vec<_>=frame.order.iter().map(|index|live.scene.draw_ids[*index as usize].as_str()).collect();assert_eq!(order,expected);assert_eq!(draft.raw(),live.inspection.raw());if i==1{assert_eq!(draft.raw(),&raw);}}
 }
 #[test] fn numeric_layer_change_keeps_other_binding_origins_and_history(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for sprite in [&mut a,&mut b] {sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();}a["id"]="a".into();a["base"]["layer"]=0.into();a["script"]="x = smooth(manual.value, 100)\ny = 0\nlayer = 0".into();b["id"]="b".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();raw["objects"]=serde_json::json!([a,b]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let actions=[(DraftAction::SetBinding{id:"a",field:BindingField::X,source:"manual.value"},vec!["a","b"]),(DraftAction::SetBinding{id:"a",field:BindingField::Y,source:"manual.value"},vec!["a","b"]),(DraftAction::Set{id:"a",field:Field::Layer,value:2.},vec!["b","a"]),(DraftAction::Undo,vec!["a","b"]),(DraftAction::Redo,vec!["b","a"]),(DraftAction::Set{id:"a",field:Field::X,value:3.},vec!["b","a"]),(DraftAction::Undo,vec!["b","a"])];
    for (i,(action,expected)) in actions.into_iter().enumerate(){let revision=i as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();let order:Vec<_>=frame.order.iter().map(|index|live.scene.draw_ids[*index as usize].as_str()).collect();assert_eq!(order,expected);assert_eq!(draft.raw(),live.inspection.raw());}
    assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"manual.value");assert_eq!(draft.raw()["objects"][0]["baseBindings"]["y"],"manual.value");assert_eq!(draft.raw()["objects"][0]["base"]["layer"],2.);assert_eq!(raw["objects"][0]["script"],"x = smooth(manual.value, 100)\ny = 0\nlayer = 0");
 }
 #[test] fn appended_layer_keeps_binding_origins_across_undo_and_removal(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for sprite in [&mut a,&mut b] {sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();}a["id"]="a".into();a["base"]["layer"]=0.into();a["script"]="x = smooth(manual.value, 100)\ny = 0".into();b["id"]="b".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();raw["objects"]=serde_json::json!([a,b]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let actions=[(DraftAction::SetBinding{id:"a",field:BindingField::X,source:"manual.value"},vec!["a","b"]),(DraftAction::SetBinding{id:"a",field:BindingField::Y,source:"manual.value"},vec!["a","b"]),(DraftAction::Set{id:"a",field:Field::Layer,value:2.},vec!["b","a"]),(DraftAction::Undo,vec!["a","b"]),(DraftAction::Redo,vec!["b","a"]),(DraftAction::Set{id:"a",field:Field::X,value:3.},vec!["b","a"]),(DraftAction::Undo,vec!["b","a"])];
    for (i,(action,expected)) in actions.into_iter().enumerate(){let revision=i as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();let order:Vec<_>=frame.order.iter().map(|index|live.scene.draw_ids[*index as usize].as_str()).collect();assert_eq!(order,expected);assert_eq!(draft.raw(),live.inspection.raw());}
    assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"manual.value");assert_eq!(draft.raw()["objects"][0]["baseBindings"]["y"],"manual.value");assert_eq!(draft.raw()["objects"][0]["base"]["layer"],2.);assert_eq!(raw["objects"][0]["script"],"x = smooth(manual.value, 100)\ny = 0");
 }
 #[test] fn numeric_layer_replaces_binding_and_restores_it_with_undo(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField,Field}};
    for script in ["x = smooth(manual.value, 100)\nlayer = 0","x = smooth(manual.value, 100)"] {
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for sprite in [&mut a,&mut b] {sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();}a["id"]="a".into();a["base"]["layer"]=0.into();a["script"]=script.into();b["id"]="b".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();raw["objects"]=serde_json::json!([a,b]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
        let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
        let actions=[(DraftAction::SetBinding{id:"a",field:BindingField::X,source:"manual.value"},vec!["a","b"]),(DraftAction::SetBinding{id:"a",field:BindingField::Layer,source:"manual.value"},vec!["a","b"]),(DraftAction::Set{id:"a",field:Field::Layer,value:2.},vec!["b","a"]),(DraftAction::Undo,vec!["a","b"]),(DraftAction::Redo,vec!["b","a"]),(DraftAction::Undo,vec!["a","b"])];
        for (i,(action,expected)) in actions.into_iter().enumerate(){let revision=i as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();let order:Vec<_>=frame.order.iter().map(|index|live.scene.draw_ids[*index as usize].as_str()).collect();assert_eq!(order,expected);assert_eq!(draft.raw(),live.inspection.raw());}
        assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"manual.value");assert_eq!(draft.raw()["objects"][0]["baseBindings"]["layer"],"manual.value");assert_eq!(draft.raw()["objects"][0]["script"],script);
    }
 }
 #[test] fn layer_binding_changes_draw_order_with_other_binding_and_undo(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for sprite in [&mut a,&mut b] {sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();}a["id"]="a".into();a["base"]["layer"]=0.into();a["script"]="layer = 0\nx = 0".into();b["id"]="b".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();raw["objects"]=serde_json::json!([a,b]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":3}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",2.).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (i,(action,expected)) in [(DraftAction::SetBinding{id:"a",field:BindingField::X,source:"manual.value"},vec!["a","b"]),(DraftAction::SetBinding{id:"a",field:BindingField::Layer,source:"manual.value"},vec!["b","a"]),(DraftAction::Undo,vec!["a","b"]),(DraftAction::Redo,vec!["b","a"])].into_iter().enumerate(){let revision=i as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();let order:Vec<_>=frame.order.iter().map(|index|live.scene.draw_ids[*index as usize].as_str()).collect();assert_eq!(order,expected);assert_eq!(draft.raw(),live.inspection.raw());}
    let data=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();assert!(crate::project_motion::ProjectMotion::with_physics(&inspection).is_ok());assert_eq!(raw["objects"][0]["script"],"layer = 0\nx = 0");
 }
 #[test] fn oscillator_and_physics_node_expressions_follow_live_solvers(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="child".into();sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();sprite["script"]="x = 0\ny = 0".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"oscillator","name":"osc","enabled":true,"config":{"frequency":1}},{"type":"physics","name":"physics","enabled":true,"config":{"chains":[{"name":"tail","x":[],"y":[],"rotation":[],"gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","parent":null,"length":60,"rest":40,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"sin","outputSpace":"parent"}]}]}}]);
    let data=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (revision,field,text,now) in [(1,BindingField::Y,"physics.tail.tip*10",0.1),(2,BindingField::X,"osc.value*100",0.25)] {
      let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,DraftAction::SetText{id:"child",field,text},None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,now,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
      assert!((candidate.frame().points[0].y-initial.points[0].y-(40_f32.to_radians().sin()*10.)).abs()<1e-3);if revision==2{assert!((candidate.frame().points[0].x-initial.points[0].x-100.).abs()<1e-3);}let _=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();
    }
    let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(3,&current,&draft,DraftAction::Undo,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(3,stage.scene()).unwrap().render(&live,3,0.5,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,3).unwrap();assert!((candidate.frame().points[0].x-initial.points[0].x).abs()<1e-3);assert!((candidate.frame().points[0].y-initial.points[0].y-40_f32.to_radians().sin()*10.).abs()<1e-3);let _=apply_cpu_for_test(candidate,&mut live,3).unwrap();draft=stage.into_draft(&draft,3).unwrap();assert_eq!(draft.raw()["objects"][0]["baseBindings"]["y"],"physics.tail.tip*10");assert_eq!(raw["objects"][0]["script"],"x = 0\ny = 0");
 }
 #[test] fn mouse_expression_tracks_both_axes_and_undoes_on_fork(){
    use crate::{mouse_input::{MouseSample,Rect,Screen},draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="child".into();sprite["base"]["x"]=0.into();sprite["script"]="x = 0".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let data=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let area=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,area)];let screen=Screen{window:area,scene:None,monitors:&monitors};live.sample_mouse(&MouseSample{x:100.,y:0.,..Default::default()},&screen);
    let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(1,&current,&draft,DraftAction::SetText{id:"child",field:BindingField::X,text:"mouse.x*200 + mouse.y"},None).unwrap().unwrap();assert_eq!(stage.scene().added_mouse_inputs().unwrap(),["mouse.x","mouse.y"]);
    let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();assert!((candidate.frame().points[0].x-initial.points[0].x-199.).abs()<1e-4);let _=apply_cpu_for_test(candidate,&mut live,1).unwrap();draft=stage.into_draft(&draft,1).unwrap();
    let current=live.inspection.clone();let undo=draft_scene_stage::prepare_action(2,&current,&draft,DraftAction::Undo,None).unwrap().unwrap();assert!(undo.scene().added_mouse_inputs().unwrap().is_empty());let candidate=live.begin_speculative_edit(2,undo.scene()).unwrap().render(&live,2,2.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,2).unwrap();assert!((candidate.frame().points[0].x-initial.points[0].x).abs()<1e-4);let _=apply_cpu_for_test(candidate,&mut live,2).unwrap();draft=undo.into_draft(&draft,2).unwrap();assert_eq!(draft.raw(),&raw);
 }
 #[test] fn qualified_project_local_drives_live_expression_and_history(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut follower=raw["objects"][0].clone();let mut leader=raw["objects"][1].clone();for obj in [&mut follower,&mut leader]{obj.as_object_mut().unwrap().remove("artMesh");obj["base"]["x"]=0.into();obj["base"]["y"]=0.into();obj["parentId"]=serde_json::Value::Null;}
    follower["id"]="follower".into();follower["script"]="x = 0".into();leader["id"]="0000s_0002".into();leader["script"]="sway = manual.value * 10".into();raw["objects"]=serde_json::json!([follower,leader]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();let draw=live.scene.draw_ids.iter().position(|id|id=="follower").unwrap();let point=live.scene.draws[draw].first as usize;live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (rev,action,offset) in [(1,DraftAction::SetText{id:"follower",field:BindingField::X,text:"0000s_0002.sway*2+3"},13.),(2,DraftAction::Undo,0.),(3,DraftAction::Redo,13.)] {
        let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(rev,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,rev as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();assert!((candidate.frame().points[point].x-initial.points[point].x-offset).abs()<1e-4,"step {rev}: got {}, expected {offset}",candidate.frame().points[point].x-initial.points[point].x);let _=apply_cpu_for_test(candidate,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
    }
    live.set_manual("manual",0.8).unwrap();let changed=live.prepare(4.,Default::default()).unwrap();assert!((changed.points[point].x-initial.points[point].x-19.).abs()<1e-4);
    let bytes=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut reloaded=ProjectPlayback::new(scene,inspection).unwrap();reloaded.set_manual("manual",0.8).unwrap();let frame=reloaded.prepare(0.,Default::default()).unwrap();assert!((frame.points[point].x-changed.points[point].x).abs()<1e-4);
    assert!(raw["objects"][0].get("baseBindings").is_none());
 }
 #[test] fn qualified_object_parameter_drives_live_expression_and_history(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut follower=raw["objects"][0].clone();let mut leader=raw["objects"][1].clone();for obj in [&mut follower,&mut leader]{obj.as_object_mut().unwrap().remove("artMesh");obj["base"]["x"]=0.into();obj["base"]["y"]=0.into();obj["parentId"]=serde_json::Value::Null;}
    follower["id"]="follower".into();follower["script"]="x = 0".into();leader["id"]="0000s_0002".into();leader["script"]="x = manual.value * 10".into();raw["objects"]=serde_json::json!([follower,leader]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();let draw=live.scene.draw_ids.iter().position(|id|id=="follower").unwrap();let point=live.scene.draws[draw].first as usize;live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (rev,action,offset) in [(1,DraftAction::SetText{id:"follower",field:BindingField::X,text:"0000s_0002.x*2+3"},13.),(2,DraftAction::Undo,0.),(3,DraftAction::Redo,13.)] {
        let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(rev,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,rev as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();assert!((candidate.frame().points[point].x-initial.points[point].x-offset).abs()<1e-4,"step {rev}: got {}, expected {offset}",candidate.frame().points[point].x-initial.points[point].x);let _=apply_cpu_for_test(candidate,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
    }
    live.set_manual("manual",0.8).unwrap();let changed=live.prepare(4.,Default::default()).unwrap();assert!((changed.points[point].x-initial.points[point].x-19.).abs()<1e-4);
    let bytes=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut reloaded=ProjectPlayback::new(scene,inspection).unwrap();reloaded.set_manual("manual",0.8).unwrap();let frame=reloaded.prepare(0.,Default::default()).unwrap();assert!((frame.points[point].x-changed.points[point].x).abs()<1e-4);
    assert!(raw["objects"][0].get("baseBindings").is_none());
 }
 #[test] fn previous_frame_expression_uses_live_history_and_roundtrips(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="target".into();sprite["parentId"]=serde_json::Value::Null;sprite["base"]["x"]=0.into();sprite["script"]="x = 0".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",1.).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(1,&live.inspection,&draft,DraftAction::SetText{id:"target",field:BindingField::X,text:"(state.x+manual.value)/2"},None).unwrap().unwrap();let ready=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();assert!((ready.frame().points[0].x-initial.points[0].x-0.5).abs()<1e-5);let _=apply_cpu_for_test(ready,&mut live,1).unwrap();draft=stage.into_draft(&draft,1).unwrap();
    let next=live.prepare(2.,Default::default()).unwrap();assert!((next.points[0].x-initial.points[0].x-0.75).abs()<1e-5);
    for (rev,action,expected) in [(2,DraftAction::Undo,0.),(3,DraftAction::Redo,0.5)] {let stage=draft_scene_stage::prepare_action(rev,&live.inspection,&draft,action,None).unwrap().unwrap();let ready=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,rev as f64+1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();assert!((ready.frame().points[0].x-initial.points[0].x-expected).abs()<1e-5);let _=apply_cpu_for_test(ready,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();}
    assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"(state.x+manual.value)/2");assert!(raw["objects"][0].get("baseBindings").is_none());
 }
 #[test] fn qualified_local_cycle_fails_before_publication(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();let mut b=raw["objects"][1].clone();for obj in [&mut a,&mut b]{obj.as_object_mut().unwrap().remove("artMesh");obj["parentId"]=serde_json::Value::Null;obj["base"]["x"]=0.into();}
    a["id"]="target".into();a["script"]="x = 0".into();b["id"]="source".into();b["script"]="value = target.x".into();raw["objects"]=serde_json::json!([a,b]);raw["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();let draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(1,&live.inspection,&draft,DraftAction::SetText{id:"target",field:BindingField::X,text:"source.value"},None).unwrap().unwrap();
    let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap();assert!(candidate.render(&live,1,1.,Default::default()).is_err());assert_eq!(live.inspection.raw(),&raw);assert_eq!(draft.raw(),&raw);assert!(live.prepare(1.,Default::default()).is_ok());
 }
 #[test] fn scalar_expression_changes_live_geometry_and_undo_redo_without_writing(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="child".into();sprite["base"]["x"]=0.into();sprite["script"]="x = 0\ny = time".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let data=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (revision,action,offset) in [(1,DraftAction::SetText{id:"child",field:BindingField::X,text:"manual.value*200 + 3"},103.),(2,DraftAction::Undo,0.),(3,DraftAction::Redo,103.)] {
      let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();assert!((candidate.frame().points[0].x-initial.points[0].x-offset).abs()<1e-4);let _=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
    }
    let control=live.manual_controls().into_iter().find(|c|c.name=="manual").unwrap();let value=control.adjusted(true,true);assert!((value-0.6).abs()<1e-9);let before=draft.raw().clone();live.set_manual(&control.name,value).unwrap();let updated=live.prepare(4.,Default::default()).unwrap();assert!((updated.points[0].x-initial.points[0].x-123.).abs()<1e-4);assert_eq!(draft.raw(),&before);
    assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"manual.value*200 + 3");let bytes=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();assert!(crate::project_motion::ProjectMotion::with_physics(&inspection).is_ok());assert!(raw["objects"][0].get("baseBindings").is_none());
    let current=live.inspection.clone();for text in ["missing.value*200","manual.value; x = 5","manual.value > 0 in 100"] {assert!(draft_scene_stage::prepare_action(8,&current,&draft,DraftAction::SetText{id:"child",field:BindingField::X,text},None).is_err(),"{text}");}assert_eq!(draft.raw(),current.raw());
 }
 #[test] fn multiple_bindings_replace_numeric_undo_redo_and_reload(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="child".into();sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();sprite["script"]="x = smooth(mouse.x, 100)\ny = smooth(mouse.y, 100)\nrotation = 0".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":10}},{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",0.5).unwrap();let mut draft=Draft::new(&raw).unwrap();
    let actions=[DraftAction::SetBinding{id:"child",field:BindingField::X,source:"manual.value"},DraftAction::SetBinding{id:"child",field:BindingField::Y,source:"manual.value"},DraftAction::SetBinding{id:"child",field:BindingField::Rotation,source:"manual.value"},DraftAction::SetBinding{id:"child",field:BindingField::X,source:"mouse.x"},DraftAction::Set{id:"child",field:Field::Y,value:2.},DraftAction::Undo,DraftAction::Undo,DraftAction::Redo,DraftAction::Redo];
    for (step,action) in actions.into_iter().enumerate(){let revision=step as u64+1;let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();let candidate=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();let _=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
        let data=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();assert!(crate::project_motion::ProjectMotion::with_physics(&inspection).is_ok(),"step {step}");}
    assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"mouse.x");assert_eq!(draft.raw()["objects"][0]["baseBindings"]["rotation"],"manual.value");assert!(draft.raw()["objects"][0]["baseBindings"].get("y").is_none());assert_eq!(raw["objects"][0]["script"],"x = smooth(mouse.x, 100)\ny = smooth(mouse.y, 100)\nrotation = 0");
 }
 #[test] fn manual_binding_on_inherited_follow_target_undoes_and_reloads(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=0.into();child["script"]="x = inherit + follow(offset, parent).x\ny = inherit + follow(offset, parent).y\nrotation = inherit\nsizeX = inherit\nsizeY = inherit".into();
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["script"]="y = time".into();
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":20}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();let initial=live.prepare(0.,Default::default()).unwrap();live.set_manual("manual",12.).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (revision,action,offset) in [(1,DraftAction::SetBinding{id:"child",field:BindingField::X,source:"manual.value"},12.),(2,DraftAction::Undo,0.),(3,DraftAction::Redo,12.)] {
        let current=live.inspection.clone();let stage=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();
        let frame=live.begin_speculative_edit(revision,stage.scene()).unwrap().render(&live,revision,revision as f64,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!((frame.frame().points[0].x-initial.points[0].x-offset).abs()<1e-4);let (_,_) = apply_cpu_for_test(frame,&mut live,revision).unwrap();draft=stage.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw(),live.inspection.raw());
    }
    let data=serde_json::to_vec(draft.raw()).unwrap();let inspection=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();assert!(crate::project_motion::ProjectMotion::with_physics(&inspection).is_ok());assert_eq!(original.raw(),&raw);
 }
 #[test] fn existing_mouse_binding_loads_and_updates_geometry_without_changing_project(){
    use crate::mouse_input::{MouseSample,Rect,Screen};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=0.into();child["script"]="x = -0.5".into();child["baseBindings"]=serde_json::json!({"x":"cursor.x"});
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["script"]="y = time".into();group.as_object_mut().unwrap().remove("baseBindings");
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let mut plain=raw.clone();plain["objects"][1].as_object_mut().unwrap().remove("baseBindings");
    let load=|raw:&serde_json::Value|{let bytes=serde_json::to_vec(raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());ProjectPlayback::new(scene,inspection).unwrap()};
    let mut baseline=load(&plain);let before=baseline.prepare(0.,Default::default()).unwrap();let mut live=load(&raw);
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};
    live.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);let frame=live.prepare(0.,Default::default()).unwrap();assert!((frame.points[0].x-before.points[0].x-1.).abs()<1e-5);
    live.sample_mouse(&MouseSample{x:0.,y:50.,..Default::default()},&screen);let frame=live.prepare(1.,Default::default()).unwrap();assert!((frame.points[0].x-before.points[0].x+1.).abs()<1e-5);assert!((frame.points[0].y-before.points[0].y-1.).abs()<1e-5);
    assert_eq!(live.inspection().raw(),&raw);assert_eq!(raw["objects"][1]["script"],"x = -0.5");
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field}};
    let mut draft=Draft::new(&raw).unwrap();
    for (revision,action,bound) in [(1,DraftAction::Set{id:"child",field:Field::X,value:0.},false),(2,DraftAction::Undo,true),(3,DraftAction::Redo,false)] {
        let current=live.inspection().clone();let staged=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();
        let candidate=live.begin_speculative_edit(revision,staged.scene()).unwrap().render(&live,revision,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!((candidate.frame().points[0].x-before.points[0].x-if bound{-1.}else{0.}).abs()<1e-5);
        let (_,frame)=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=staged.into_draft(&draft,revision).unwrap();
        assert!((frame.points[0].x-before.points[0].x-if bound{-1.}else{0.}).abs()<1e-5);assert_eq!(draft.raw(),live.inspection().raw());
        assert_eq!(draft.raw()["objects"][1].get("baseBindings").is_some(),bound);assert_eq!(draft.raw()["objects"][1]["script"],"x = -0.5");
    }
    assert_eq!(raw["objects"][1]["baseBindings"]["x"],"cursor.x");
 }
 #[test] fn loaded_binding_survives_unrelated_base_edit_and_history(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field},mouse_input::{MouseSample,Rect,Screen}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();sprite["script"]="x = -0.5".into();sprite["baseBindings"]=serde_json::json!({"x":"cursor.x"});raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene,inspection).unwrap();
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};live.sample_mouse(&MouseSample{x:100.,y:50.,..Default::default()},&screen);let first=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (revision,action,dy) in [(1,DraftAction::Set{id,field:Field::Y,value:2.},2.),(2,DraftAction::Undo,0.),(3,DraftAction::Redo,2.)] {
        let current=live.inspection().clone();let staged=draft_scene_stage::prepare_action(revision,&current,&draft,action,None).unwrap().unwrap();
        let candidate=live.begin_speculative_edit(revision,staged.scene()).unwrap().render(&live,revision,0.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,revision).unwrap();
        assert!((candidate.frame().points[0].x-first.points[0].x).abs()<1e-5);assert!((candidate.frame().points[0].y-first.points[0].y-dy).abs()<1e-5);
        let _=apply_cpu_for_test(candidate,&mut live,revision).unwrap();draft=staged.into_draft(&draft,revision).unwrap();assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"cursor.x");
    }
    let current=live.inspection().clone();let staged=draft_scene_stage::prepare_action(4,&current,&draft,DraftAction::Set{id,field:Field::X,value:0.},None).unwrap().unwrap();
    let candidate=live.begin_speculative_edit(4,staged.scene()).unwrap().render(&live,4,0.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,4).unwrap();
    let _=apply_cpu_for_test(candidate,&mut live,4).unwrap();draft=staged.into_draft(&draft,4).unwrap();assert!(draft.raw()["objects"][0].get("baseBindings").is_none());assert_eq!(raw["objects"][0]["baseBindings"]["x"],"cursor.x");
 }
 #[test] fn loaded_parent_binding_to_new_number_propagates_and_roundtrips(){
    use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field},mouse_input::{MouseSample,Rect,Screen}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=10.into();child["script"]="x = -0.5".into();
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["base"]["x"]=0.into();group["script"]="y = time".into();group["baseBindings"]=serde_json::json!({"x":"cursor.x"});
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let load=|raw:&serde_json::Value|{let bytes=serde_json::to_vec(raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());ProjectPlayback::new(scene,inspection).unwrap()};
    let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};let sample=MouseSample{x:100.,y:50.,..Default::default()};
    let mut live=load(&raw);live.sample_mouse(&sample,&screen);live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
    for (rev,action,bound,x) in [(1,DraftAction::Set{id:"group",field:Field::X,value:3.},false,13.),(2,DraftAction::Undo,true,10.),(3,DraftAction::Redo,false,13.)] {
        let current=live.inspection().clone();let stage=draft_scene_stage::prepare_action(rev,&current,&draft,action,None).unwrap().unwrap();
        let mut fresh=load(stage.draft().raw());fresh.sample_mouse(&sample,&screen);let expected=fresh.prepare(0.,Default::default()).unwrap();
        let candidate=live.begin_speculative_edit(rev,stage.scene()).unwrap().render(&live,rev,0.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,rev).unwrap();
        assert_eq!(candidate.frame().points.len(),expected.points.len());for (a,b) in candidate.frame().points.iter().zip(&expected.points){assert!((a.x-b.x).abs()<1e-5);assert!((a.y-b.y).abs()<1e-5);}
        let _=apply_cpu_for_test(candidate,&mut live,rev).unwrap();draft=stage.into_draft(&draft,rev).unwrap();assert_eq!(draft.raw()["objects"][0].get("baseBindings").is_some(),bound);assert_eq!(draft.raw()["objects"][1]["base"]["x"].as_f64(),Some(x));assert_eq!(draft.raw(),live.inspection().raw());
    }
    assert_eq!(raw["objects"][0]["baseBindings"]["x"],"cursor.x");assert_eq!(raw["objects"][1]["base"]["x"],10);
 }
 #[test] fn existing_twitch_binding_uses_only_ingested_synthetic_events(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();sprite["baseBindings"]=serde_json::json!({"x":"twitch.cheer"});raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer","input":"cheer","path":"$.payload.event.bits"}]}}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspect()).unwrap());
    assert!(ProjectPlayback::new(scene.clone(),inspect()).is_err());let mut live=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();let before=live.prepare(0.,Default::default()).unwrap();
    live.ingest_twitch_bytes(0,br#"{"payload":{"event":{"bits":5}}}"#,0.1).unwrap();let frame=live.prepare(0.1,Default::default()).unwrap();assert!((frame.points[0].x-before.points[0].x-5.).abs()<1e-5);
    live.disconnect_twitch();let after=live.prepare(0.2,Default::default()).unwrap();assert!((after.points[0].x-before.points[0].x).abs()<1e-5);assert_eq!(live.inspection().raw(),&raw);
 }
 #[test] fn auto_blink_is_a_live_rig_input(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="x = auto.blink".into();p["objects"]=serde_json::json!([a]);
    p["modules"]=serde_json::json!([{"type":"autoblink","name":"auto","enabled":true,"config":{"outputs":[{"name":"blink","period":1000,"hold":100,"jitter":0,"min":0,"max":1,"seed":42}]}}]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());let mut playback=ProjectPlayback::new(scene,data).unwrap();
    let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(1.,Default::default()).unwrap();assert!((b.points[0].x-a.points[0].x-1.).abs()<1e-5);
 }
 #[test] fn same_tick_yields_project_geometry_and_can_reject_unsupported_inputs(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();p["objects"]=serde_json::json!([p["objects"][0].clone()]);
    let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());
    let mut playback=ProjectPlayback::new(scene,data).unwrap();let a=playback.prepare(0.,Default::default()).unwrap();let b=playback.prepare(std::f64::consts::PI/6.,Default::default()).unwrap();
    assert!((a.points[0].y-13.5).abs()<1e-5);assert!((b.points[0].y-17.).abs()<1e-5);assert_eq!(a.order,[0]);
    p["modules"]=serde_json::json!([{"type":"mouse","enabled":true}]);let bytes=serde_json::to_vec(&p).unwrap();let data=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&data).unwrap());
    assert!(ProjectPlayback::new(scene,data).is_err());
 }
}
