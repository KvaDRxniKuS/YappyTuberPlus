//! Guarded staging and experimental synchronous CPU/GPU/history publication.
//! Publication is unsafe and not wired to the application: callers must guard
//! host lifecycle and retain the owner while any GPU surface borrows it.
use crate::{draft_gpu_payload::GpuPayload,project_playback::{GuardedGpuPayload,PreparedCpuCandidate,ProjectPlayback}};

/// Staging must return an owned handle on success and leave no candidate alive
/// on failure. Implementations must copy image descriptors/bytes synchronously;
/// the payload remains alive through abort, and its draw/order buffers may be
/// borrowed by the backend during that period. Only the host's event thread may
/// touch its windows. Async GPU errors/device loss require separate handling.
pub trait GpuStager {
    type Token;
    fn stage(&mut self,payload:&GpuPayload,revision:u64,frame_revision:u64)->Result<Self::Token,String>;
    /// True only while this exact candidate is still held by the backend.
    /// This does not report GPU device loss or asynchronous errors.
    fn is_pending(&self,token:&Self::Token)->bool;
    fn abort(&mut self,token:Self::Token);
}
/// Keeps the CPU payload alive until the backend aborts. It is deliberately
/// impossible to commit through this type until coordinated publication exists.
pub struct PendingGpu<'scene,'backend,B:GpuStager> {
    payload:GuardedGpuPayload<'scene>,backend:&'backend mut B,token:Option<B::Token>,revision:u64,
}
impl<'scene,'backend,B:GpuStager> PendingGpu<'scene,'backend,B> {
    pub fn prepare(payload:GuardedGpuPayload<'scene>,playback:&ProjectPlayback,source_revision:u64,
                   gpu_revision:u64,frame_revision:u64,backend:&'backend mut B)->Result<Self,String>{
        if !payload.is_current(playback,source_revision){return Err("stale playback candidate".into());}
        if gpu_revision==0 || frame_revision==0{return Err("invalid GPU revision".into());}
        let token=backend.stage(payload.payload(),gpu_revision,frame_revision)?;
        // The stager itself must not mutate playback; still recheck the guard
        // before returning, so future backends can conservatively invalidate.
        if !payload.is_current(playback,source_revision) || !backend.is_pending(&token){backend.abort(token);return Err("stale transaction candidate".into());}
        Ok(Self{payload,backend,token:Some(token),revision:source_revision})
    }
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64)->bool{
        self.token.as_ref().is_some_and(|t|self.backend.is_pending(t)) && revision==self.revision && self.payload.is_current(playback,revision)
    }
    pub fn payload(&self)->&GpuPayload{self.payload.payload()}
    pub fn cancel(self){} // Drop aborts before releasing the CPU buffers.
}
impl<B:GpuStager> Drop for PendingGpu<'_,'_,B>{
    fn drop(&mut self){if let Some(token)=self.token.take(){self.backend.abort(token);}}
}
/// Explicit host-side invalidation for changes outside ProjectPlayback: pending
/// input queues, clock/scheduling decisions, windows and GPU/device lifecycle.
/// Every such event must invalidate this on the host event thread, *before*
/// the event can affect a pending transaction. This is an opt-in guard, not a
/// detector of events and not a substitute for async GPU error handling.
/// Identity tokens avoid counter wraparound and distinguish different hosts.
pub struct HostEpoch {token:std::rc::Rc<()>}
pub struct HostSnapshot {token:std::rc::Rc<()>}
impl HostEpoch {
    pub fn new()->Self{Self{token:std::rc::Rc::new(())}}
    pub fn snapshot(&self)->HostSnapshot{HostSnapshot{token:self.token.clone()}}
    pub fn invalidate(&mut self){
        // No observer can hold this identity when the epoch is its sole owner;
        // avoid allocating on every ordinary host event/frame in that case.
        if std::rc::Rc::strong_count(&self.token)>1{self.token=std::rc::Rc::new(());}
    }
}
impl Default for HostEpoch {fn default()->Self{Self::new()}}
impl HostSnapshot {
    pub fn is_current(&self,host:&HostEpoch)->bool{std::rc::Rc::ptr_eq(&self.token,&host.token)}
}
/// Captures host identity before the speculative rig is created. Begin this
/// before sampling external inputs/time; those values still require the host to
/// invalidate on all changes. No raw snapshot can be attached later.
pub struct HostBoundEdit<'scene> {edit:crate::project_playback::SpeculativeEdit<'scene>,host:HostSnapshot,revision:u64}
pub struct HostBoundCandidate<'scene> {candidate:PreparedCpuCandidate<'scene>,host:HostSnapshot,revision:u64}
impl<'scene> HostBoundEdit<'scene> {
    pub fn begin(host:&HostEpoch,playback:&mut ProjectPlayback,revision:u64,stage:&'scene crate::draft_scene_stage::StagedScene)->Result<Self,String>{
        let snapshot=host.snapshot();let edit=playback.begin_speculative_edit(revision,stage)?;
        Ok(Self{edit,host:snapshot,revision})
    }
    pub fn with_selection(mut self,selected:Option<&str>)->Self{self.edit=self.edit.with_selection(selected);self}
    pub fn prepare(self,host:&HostEpoch,playback:&ProjectPlayback,now:f64,inputs:rig_core::InputValues)->Result<HostBoundCandidate<'scene>,String>{
        if !self.host.is_current(host){return Err("stale host candidate".into());}
        let frame=self.edit.render(playback,self.revision,now,inputs)?;
        let candidate=frame.into_gpu_payload()?.prepare_cpu(playback,self.revision)?;
        if !self.host.is_current(host) || !candidate.is_current(playback,self.revision){return Err("stale transaction candidate".into());}
        Ok(HostBoundCandidate{candidate,host:self.host,revision:self.revision})
    }
}
/// A CPU-preflighted candidate held alive for the complete GPU staging
/// lifetime. Like PendingGpu, this is cancellation-only: it does not establish
/// atomic publication or guard external events, time, windows or device loss.
pub struct PendingPreparedGpu<'scene,'backend,B:GpuStager> {
    candidate:Option<PreparedCpuCandidate<'scene>>,backend:&'backend mut B,token:Option<B::Token>,revision:u64,host:HostSnapshot,
}
impl<'scene,'backend,B:GpuStager> PendingPreparedGpu<'scene,'backend,B> {
    pub fn prepare(bound:HostBoundCandidate<'scene>,playback:&ProjectPlayback,
                   host:&HostEpoch,gpu_revision:u64,frame_revision:u64,backend:&'backend mut B)->Result<Self,String>{
        let HostBoundCandidate{candidate,host:snapshot,revision:source_revision}=bound;
        if !snapshot.is_current(host){return Err("stale host candidate".into());}
        if !candidate.is_current(playback,source_revision){return Err("stale playback candidate".into());}
        if gpu_revision==0 || frame_revision==0{return Err("invalid GPU revision".into());}
        let token=backend.stage(candidate.gpu(),gpu_revision,frame_revision)?;
        if !candidate.is_current(playback,source_revision) || !snapshot.is_current(host) || !backend.is_pending(&token){backend.abort(token);return Err("stale transaction candidate".into());}
        Ok(Self{candidate:Some(candidate),backend,token:Some(token),revision:source_revision,host:snapshot})
    }
    pub fn is_current(&self,playback:&ProjectPlayback,revision:u64,host:&HostEpoch)->bool{
        self.token.as_ref().is_some_and(|t|self.backend.is_pending(t)) && self.host.is_current(host) && revision==self.revision && self.candidate.as_ref().is_some_and(|c|c.is_current(playback,revision))
    }
    pub fn candidate(&self)->&PreparedCpuCandidate<'scene>{self.candidate.as_ref().expect("pending candidate") }
    pub fn cancel(self){} // abort happens before candidate buffers are dropped
}
impl<B:GpuStager> Drop for PendingPreparedGpu<'_,'_,B>{
    fn drop(&mut self){if let Some(token)=self.token.take(){self.backend.abort(token);}}
}
/// History-aware preparation. A staged draft is borrowed
/// throughout, so neither its scene nor the proposed history can be changed
/// while GPU buffers may be borrowed. HostEpoch still requires explicit host
/// invalidation and does not detect asynchronous GPU errors or device loss.
pub struct HistoryBoundEdit<'scene>{stage:&'scene crate::draft_scene_stage::StagedDraft,edit:HostBoundEdit<'scene>,revision:u64}
pub struct HistoryBoundCandidate<'scene>{stage:&'scene crate::draft_scene_stage::StagedDraft,bound:HostBoundCandidate<'scene>,revision:u64}
pub struct HistoryBoundPending<'scene,'backend,B:GpuStager>{stage:&'scene crate::draft_scene_stage::StagedDraft,pending:PendingPreparedGpu<'scene,'backend,B>,revision:u64}
impl<'scene> HistoryBoundEdit<'scene>{
    pub fn begin(stage:&'scene crate::draft_scene_stage::StagedDraft,draft:&crate::project_properties::Draft,revision:u64,host:&HostEpoch,playback:&mut ProjectPlayback)->Result<Self,String>{
        if !stage.is_current(draft,revision){return Err("stale draft candidate".into());}
        let edit=HostBoundEdit::begin(host,playback,revision,stage.scene())?;Ok(Self{stage,edit,revision})
    }
    /// Override only the candidate's selection; callers must guard the source
    /// and target history and install them together after GPU publication.
    pub fn with_selection(mut self,selected:Option<&str>)->Self{self.edit=self.edit.with_selection(selected);self}
    pub fn prepare(self,draft:&crate::project_properties::Draft,host:&HostEpoch,playback:&ProjectPlayback,now:f64,inputs:rig_core::InputValues)->Result<HistoryBoundCandidate<'scene>,String>{
        if !self.stage.is_current(draft,self.revision){return Err("stale draft candidate".into());}
        let bound=self.edit.prepare(host,playback,now,inputs)?;
        if !self.stage.is_current(draft,self.revision){return Err("stale draft candidate".into());}
        Ok(HistoryBoundCandidate{stage:self.stage,bound,revision:self.revision})
    }
}
impl<'scene> HistoryBoundCandidate<'scene>{
    pub fn stage_gpu<'backend,B:GpuStager>(self,draft:&crate::project_properties::Draft,playback:&ProjectPlayback,host:&HostEpoch,gpu_revision:u64,frame_revision:u64,backend:&'backend mut B)->Result<HistoryBoundPending<'scene,'backend,B>,String>{
        if !self.stage.is_current(draft,self.revision){return Err("stale draft candidate".into());}
        let pending=PendingPreparedGpu::prepare(self.bound,playback,host,gpu_revision,frame_revision,backend)?;
        if !self.stage.is_current(draft,self.revision){return Err("stale draft candidate".into());}
        Ok(HistoryBoundPending{stage:self.stage,pending,revision:self.revision})
    }
}
impl<B:GpuStager> HistoryBoundPending<'_,'_,B>{
    /// Checks only the explicitly modelled guards; never proves a GPU commit,
    /// publication, host event integration, or absence of asynchronous errors.
    pub fn is_current(&self,draft:&crate::project_properties::Draft,playback:&ProjectPlayback,revision:u64,host:&HostEpoch)->bool{
        revision==self.revision && self.stage.is_current(draft,revision) && self.pending.is_current(playback,revision,host)
    }
    pub fn candidate(&self)->&PreparedCpuCandidate<'_>{self.pending.candidate()}
    pub fn cancel(self){} // PendingPreparedGpu aborts while the stage is borrowed.
}
/// A committing backend must consume the pending GPU candidate on success,
/// and leave all previously active surfaces unchanged on failure. It may not
/// re-enter the event loop, mutate playback/history, or call back into the host.
/// Failure must make a later abort harmless even if it already consumed token.
/// Asynchronous device errors and device loss are not covered by this contract.
///
/// # Safety
/// Implementors must uphold these all-or-nothing and no-reentry requirements.
pub unsafe trait GpuCommitter:GpuStager {
    fn commit(&mut self,token:&Self::Token)->Result<(),String>;
}
/// Buffers borrowed by all committed surfaces. The caller must keep this owner
/// alive until *all* those surfaces have released the pointers, even on errors,
/// window teardown or project replacement. Does not handle device loss.
#[must_use]
pub struct PublishedGpu {pub payload:GpuPayload,pub frame:crate::project_playback::PreparedFrame}
impl<B:GpuCommitter> HistoryBoundPending<'_,'_,B>{
    /// Commit one staged transition. Before the GPU operation all fallible
    /// CPU/history preparation and all explicitly modelled checks are complete.
    ///
    /// # Safety
    /// The caller must be on the host event thread, guarantee no re-entry or
    /// concurrent external/window/device changes, invalidate HostEpoch for all
    /// relevant events, and retain the returned payload while *any* surface
    /// borrows it. Async GPU faults/device loss require separate host handling.
    /// This does not write project files or prove real backend atomicity.
    pub unsafe fn publish(mut self,draft:&mut crate::project_properties::Draft,playback:&mut ProjectPlayback,revision:u64,host:&HostEpoch)->Result<PublishedGpu,String>{
        if !self.is_current(draft,playback,revision,host){return Err("stale publication candidate".into());}
        // Cloning occurs before committing so allocation is never interleaved
        // with an already-published GPU. The checkpoint was checked above.
        let next_draft=self.stage.draft().clone();
        let token=self.pending.token.as_ref().ok_or("missing GPU token")?;
        self.pending.backend.commit(token)?;
        // No callbacks, allocations or fallible calls after successful commit.
        self.pending.token.take();
        let candidate=self.pending.candidate.take().expect("pending candidate");
        let (payload,frame)=candidate.install_prevalidated(playback);
        *draft=next_draft;
        Ok(PublishedGpu{payload,frame})
    }
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::{draft_scene_stage,project_properties::{Draft,Field},project_playback::ProjectPlayback};
 use std::{cell::RefCell,rc::Rc};
 #[derive(Default)] struct Log {staged:usize,aborted:usize,draw_first:u32,order_first:u32}
 struct Fake {log:Rc<RefCell<Log>>,fail:bool}
 struct Token {draws:*const crate::static_project::Draw,order:*const u32}
 impl GpuStager for Fake {
    type Token=Token;
    fn stage(&mut self,payload:&GpuPayload,_revision:u64,_frame_revision:u64)->Result<Token,String>{
        self.log.borrow_mut().staged+=1;if self.fail{return Err("injected failure".into());}
        Ok(Token{draws:payload.draws().as_ptr(),order:payload.order().as_ptr()})
    }
    fn is_pending(&self,_token:&Token)->bool{true}
    fn abort(&mut self,token:Token){
        // Mirrors the host: arrays must still be alive when the GPU candidate
        // is aborted, even if all other owners of its scene have been dropped.
        let mut log=self.log.borrow_mut();log.aborted+=1;
        unsafe {log.draw_first=(*token.draws).first;log.order_first=*token.order;}
    }
 }
 struct CommitFake {pending:bool,fail:bool,aborted:usize,commits:usize,active:Option<(*const crate::static_project::Draw,*const u32)>}
 impl GpuStager for CommitFake {
    type Token=Token;
    fn stage(&mut self,payload:&GpuPayload,_:u64,_:u64)->Result<Token,String>{self.pending=true;Ok(Token{draws:payload.draws().as_ptr(),order:payload.order().as_ptr()})}
    fn is_pending(&self,_:&Token)->bool{self.pending}
    fn abort(&mut self,_:Token){self.pending=false;self.aborted+=1;}
 }
 // The fake performs a synchronous pointer handoff, with no re-entry. The
 // test keeps the PublishedGpu alive while fake active pointers are examined.
 unsafe impl GpuCommitter for CommitFake {
    fn commit(&mut self,t:&Token)->Result<(),String>{self.commits+=1;if self.fail{return Err("injected commit failure".into());}self.pending=false;self.active=Some((t.draws,t.order));Ok(())}
 }
 #[test] fn guarded_publication_keeps_history_cpu_and_fake_gpu_together(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();let baseline=live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let stage=draft_scene_stage::prepare_action(9,&original,&draft,draft_scene_stage::DraftAction::Set{id,field:Field::X,value:x+5.},None).unwrap().unwrap();
    let mut host=HostEpoch::new();let mut gpu=CommitFake{pending:false,fail:false,aborted:0,commits:0,active:None};
    let edit=HistoryBoundEdit::begin(&stage,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,2,2,&mut gpu).unwrap();host.invalidate();
    assert!(unsafe{pending.publish(&mut draft,&mut live,9,&host)}.is_err());assert_eq!((gpu.commits,gpu.aborted),(0,1));assert_eq!(draft.raw(),&raw);
    gpu.fail=true;let edit=HistoryBoundEdit::begin(&stage,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,3,3,&mut gpu).unwrap();assert!(unsafe{pending.publish(&mut draft,&mut live,9,&host)}.is_err());
    assert_eq!((gpu.commits,gpu.aborted),(1,2));assert!(gpu.active.is_none());assert_eq!(draft.raw(),&raw);
    gpu.fail=false;let edit=HistoryBoundEdit::begin(&stage,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,4,4,&mut gpu).unwrap();let published=unsafe{pending.publish(&mut draft,&mut live,9,&host)}.unwrap();
    assert_eq!((gpu.commits,gpu.aborted),(2,2));assert!((published.frame.points[0].x-baseline.points[0].x-5.).abs()<1e-5);
    assert_eq!(draft.raw()["objects"][0]["base"]["x"],x+5.);let (draw,order)=gpu.active.unwrap();assert_eq!(draw,published.payload.draws().as_ptr());assert_eq!(order,published.payload.order().as_ptr());
    let next=live.prepare(2.,Default::default()).unwrap();assert!((next.points[0].x-baseline.points[0].x-5.).abs()<1e-5);assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&raw);
    gpu.active=None;drop(published);assert_eq!(original.raw(),&raw);
 }
 #[test] fn staged_selection_and_frame_publish_together_or_not_at_all(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["base"]["x"]=0.into();a["script"]="y = time".into();let mut b=a.clone();b["id"]="other_object".into();raw["objects"]=serde_json::json!([a,b]);
    let bytes=serde_json::to_vec(&raw).unwrap();let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());
    let a=raw["objects"][0]["id"].as_str().unwrap();let b="other_object";let bi=scene.draw_ids.iter().position(|id|id==b).unwrap();let mut live=ProjectPlayback::new(scene,original.clone()).unwrap();assert!(live.preview_visibility().select_index(bi));live.prepare(0.,Default::default()).unwrap();
    let mut draft=Draft::new(&raw).unwrap();let stage=draft_scene_stage::prepare_action(7,&original,&draft,draft_scene_stage::DraftAction::Set{id:a,field:Field::X,value:5.},None).unwrap().unwrap();let host=HostEpoch::new();let mut gpu=CommitFake{pending:false,fail:true,aborted:0,commits:0,active:None};
    let edit=HistoryBoundEdit::begin(&stage,&draft,7,&host,&mut live).unwrap().with_selection(Some("missing"));assert!(edit.prepare(&draft,&host,&live,1.,Default::default()).is_err());assert_eq!(gpu.commits,0);assert_eq!(live.selected_id(),Some(b));
    let edit=HistoryBoundEdit::begin(&stage,&draft,7,&host,&mut live).unwrap().with_selection(Some(a));let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();assert_eq!(candidate.bound.candidate.frame().selection.as_ref().map(|s|s.0.as_str()),Some(a));assert_eq!(live.selected_id(),Some(b));
    let pending=candidate.stage_gpu(&draft,&live,&host,8,2,&mut gpu).unwrap();assert!(unsafe{pending.publish(&mut draft,&mut live,7,&host)}.is_err());assert_eq!(live.selected_id(),Some(b));assert_eq!(draft.raw(),&raw);
    gpu.fail=false;let edit=HistoryBoundEdit::begin(&stage,&draft,7,&host,&mut live).unwrap().with_selection(Some(a));let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();let pending=candidate.stage_gpu(&draft,&live,&host,9,3,&mut gpu).unwrap();let published=unsafe{pending.publish(&mut draft,&mut live,7,&host)}.unwrap();
    assert_eq!(live.selected_id(),Some(a));assert_eq!(published.frame.selection.as_ref().map(|s|s.0.as_str()),Some(a));assert_eq!(live.prepare(1.1,Default::default()).unwrap().selection.as_ref().map(|s|s.0.as_str()),Some(a));
    let undo=draft_scene_stage::prepare_action(9,live.inspection(),&draft,draft_scene_stage::DraftAction::Undo,None).unwrap().unwrap();let edit=HistoryBoundEdit::begin(&undo,&draft,9,&host,&mut live).unwrap().with_selection(None);let candidate=edit.prepare(&draft,&host,&live,2.,Default::default()).unwrap();assert!(candidate.bound.candidate.frame().selection.is_none());assert_eq!(live.selected_id(),Some(a));
    let pending=candidate.stage_gpu(&draft,&live,&host,10,4,&mut gpu).unwrap();let undone=unsafe{pending.publish(&mut draft,&mut live,9,&host)}.unwrap();assert!(live.selected_id().is_none());assert!(undone.frame.selection.is_none());assert_eq!(draft.raw(),&raw);gpu.active=None;drop(published);drop(undone);
 }
 #[test] fn history_bound_staging_rejects_aba_at_each_step_and_aborts_pending(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();live.prepare(0.,Default::default()).unwrap();
    let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let draft=Draft::new(&raw).unwrap();
    let staged=draft_scene_stage::prepare_action(9,&original,&draft,draft_scene_stage::DraftAction::Set{id,field:Field::X,value:x+5.},None).unwrap().unwrap();
    let mut aba=draft.clone();aba.set(id,Field::X,x+1.).unwrap();aba.undo().unwrap();assert_eq!(aba.raw(),draft.raw());assert!(!staged.is_current(&aba,9));
    let mut host=HostEpoch::new();let log=Rc::new(RefCell::new(Log::default()));let mut gpu=Fake{log:log.clone(),fail:false};
    assert!(HistoryBoundEdit::begin(&staged,&aba,9,&host,&mut live).is_err());assert!(HistoryBoundEdit::begin(&staged,&draft,10,&host,&mut live).is_err());
    let edit=HistoryBoundEdit::begin(&staged,&draft,9,&host,&mut live).unwrap();assert!(edit.prepare(&aba,&host,&live,1.,Default::default()).is_err());assert_eq!(log.borrow().staged,0);
    let edit=HistoryBoundEdit::begin(&staged,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    assert!(candidate.stage_gpu(&aba,&live,&host,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,0);
    let edit=HistoryBoundEdit::begin(&staged,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,2,2,&mut gpu).unwrap();assert!(pending.is_current(&draft,&live,9,&host));assert!(!pending.is_current(&aba,&live,9,&host));assert!(!pending.is_current(&draft,&live,10,&host));
    host.invalidate();assert!(!pending.is_current(&draft,&live,9,&host));pending.cancel();assert_eq!(log.borrow().aborted,1);assert_eq!(log.borrow().draw_first,0);assert_eq!(log.borrow().order_first,0);
    let edit=HistoryBoundEdit::begin(&staged,&draft,9,&host,&mut live).unwrap();let candidate=edit.prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,3,3,&mut gpu).unwrap();live.preview_visibility().toggle_index(0);assert!(!pending.is_current(&draft,&live,9,&host));drop(pending);
    assert_eq!(log.borrow().aborted,2);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn preflighted_cpu_candidate_survives_gpu_abort_and_rejects_stale_or_failure(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(9,&original,&draft,None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback,host:&HostEpoch|HostBoundEdit::begin(host,live,9,&stage).unwrap().prepare(host,live,1.,Default::default()).unwrap();
    let mut host=HostEpoch::new();let other=HostEpoch::new();let old=host.snapshot();assert!(!old.is_current(&other));host.invalidate();assert!(!old.is_current(&host));
    let edit=HostBoundEdit::begin(&host,&mut live,9,&stage).unwrap();host.invalidate();assert!(edit.prepare(&host,&live,1.,Default::default()).is_err());
    let edit=HostBoundEdit::begin(&host,&mut live,9,&stage).unwrap();assert!(edit.prepare(&other,&live,1.,Default::default()).is_err());
    let log=Rc::new(RefCell::new(Log::default()));let mut gpu=Fake{log:log.clone(),fail:true};
    let candidate=make(&mut live,&host);assert!(PendingPreparedGpu::prepare(candidate,&live,&host,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);assert_eq!(log.borrow().aborted,0);
    gpu.fail=false;let wrong_host=make(&mut live,&other);assert!(PendingPreparedGpu::prepare(wrong_host,&live,&host,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let stale_host=make(&mut live,&host);host.invalidate();assert!(PendingPreparedGpu::prepare(stale_host,&live,&host,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let stale=make(&mut live,&host);live.invalidate_speculation();assert!(PendingPreparedGpu::prepare(stale,&live,&host,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let candidate=make(&mut live,&host);assert!(PendingPreparedGpu::prepare(candidate,&live,&host,0,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let candidate=make(&mut live,&host);let pending=PendingPreparedGpu::prepare(candidate,&live,&host,2,2,&mut gpu).unwrap();
    assert!(pending.is_current(&live,9,&host));assert!(!pending.is_current(&live,10,&host));assert_eq!(pending.candidate().frame().order,[0]);
    assert!((pending.candidate().frame().points[0].x-first.points[0].x-5.).abs()<1e-5);
    host.invalidate();assert!(!pending.is_current(&live,9,&host));live.preview_visibility().toggle_index(0);assert!(!pending.is_current(&live,9,&host));pending.cancel();assert_eq!(log.borrow().aborted,1);assert_eq!(log.borrow().draw_first,0);assert_eq!(log.borrow().order_first,0);
    let candidate=make(&mut live,&host);{let _pending=PendingPreparedGpu::prepare(candidate,&live,&host,2,2,&mut gpu).unwrap();}
    assert_eq!(log.borrow().aborted,2);let next=live.prepare(1.,Default::default()).unwrap();assert_eq!(next.points[0].color[3],0.);assert_eq!(next.points[0].x,first.points[0].x);assert_eq!(original.raw(),&raw);
 }
 #[test] fn staging_error_staleness_and_drop_never_publish_or_dangle(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(9,&original,&draft,None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback|live.begin_speculative_edit(9,&stage).unwrap().render(live,9,1.,Default::default()).unwrap().into_gpu_payload().unwrap();
    let log=Rc::new(RefCell::new(Log::default()));let mut gpu=Fake{log:log.clone(),fail:true};
    let payload=make(&mut live);assert!(PendingGpu::prepare(payload,&live,9,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);assert_eq!(log.borrow().aborted,0);
    gpu.fail=false;let stale=make(&mut live);live.invalidate_speculation();
    assert!(PendingGpu::prepare(stale,&live,9,2,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let payload=make(&mut live);assert!(PendingGpu::prepare(payload,&live,9,0,2,&mut gpu).is_err());assert_eq!(log.borrow().staged,1);
    let payload=make(&mut live);let pending=PendingGpu::prepare(payload,&live,9,2,2,&mut gpu).unwrap();
    assert!(pending.is_current(&live,9));assert!(!pending.is_current(&live,10));assert_eq!(pending.payload().order(),[0]);
    live.preview_visibility().toggle_index(0);assert!(!pending.is_current(&live,9));pending.cancel();
    assert_eq!(log.borrow().aborted,1);assert_eq!(log.borrow().draw_first,0);assert_eq!(log.borrow().order_first,0);
    let payload=make(&mut live);{let _pending=PendingGpu::prepare(payload,&live,9,2,2,&mut gpu).unwrap();}
    assert_eq!(log.borrow().aborted,2);let last=live.prepare(1.,Default::default()).unwrap();
    assert_eq!(last.points[0].color[3],0.);assert_eq!(first.points[0].x,last.points[0].x);assert_eq!(original.raw(),&raw);
 }
}
