//! Manual Windows diagnostic: Rust draft payload -> SDL host -> real GPU.
//! Two to four short-lived windows; never opens or changes a user project.
#[path="gpu_host_stager.rs"] mod gpu_host_stager;
use native_window_rig_demo::{draft_gpu_transaction::{PendingGpu,PendingPreparedGpu,HostBoundEdit,HistoryBoundEdit,HostEpoch,GpuStager},draft_scene_stage,project_properties::{Draft,Field,BindingField},project_playback::{ProjectPlayback,GuardedGpuPayload},static_project::{Draw,StaticProject}};
use std::{ffi::{c_char,c_int,CStr},rc::Rc};
#[repr(C)] struct ImageInput {rgba:*const u8,width:u32,height:u32}
unsafe extern "C" {
    fn host_open()->u32;fn host_open_child()->u32;fn host_close();fn host_select(id:u32)->c_int;
    fn host_gpu_backend()->*const c_char;
    fn host_commit_project_gpu(token:u64)->c_int;fn host_project_gpu_pending(token:u64)->c_int;fn host_forget_project_gpu();
    fn host_gpu_scene_clip(first:u32,overlay_count:u32,x:c_int,y:c_int,w:c_int,h:c_int);
    fn host_gpu_draw(vertices:*const f32,count:u32)->c_int;
    fn host_gpu_project(images:*const ImageInput,count:u32,revision:u64,draws:*const Draw,draw_count:u32)->c_int;
}
struct Host;
impl Drop for Host {fn drop(&mut self){unsafe{host_close()}}}
// Rust drops fields in declaration order: close every surface before releasing
// draw/order arrays that a committed GPU scene borrows. This guard owns both
// on every success/error path and is for the standalone diagnostic only.
struct ActiveGpu<'a> {_host:Host,payload:GuardedGpuPayload<'a>}
// The host closes first on every return path, then both generations of GPU
// buffer owners are released. This is a diagnostic, not application lifecycle.
struct ActivePublication<'a>{_prior:ActiveGpu<'a>,published:native_window_rig_demo::draft_gpu_transaction::PublishedGpu,more:Vec<native_window_rig_demo::draft_gpu_transaction::PublishedGpu>}

fn initialize_view(id:u32,scene:&StaticProject)->Result<(),String>{
    let images:Vec<_>=scene.images.iter().map(|x|ImageInput{rgba:x.rgba.as_ptr(),width:x.width,height:x.height}).collect();
    let ic=u32::try_from(images.len()).map_err(|_|"too many images")?;let dc=u32::try_from(scene.draws.len()).map_err(|_|"too many draws")?;
    if unsafe{host_select(id)}==0 || unsafe{host_gpu_project(images.as_ptr(),ic,1,scene.draws.as_ptr(),dc)}==0{return Err("GPU initial scene setup failed".into());}Ok(())
}
fn run()->Result<(),String>{
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).map_err(|e|e.to_string())?;
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().ok_or("invalid fixture")?.remove("artMesh");sprite["script"]="y = time".into();
    sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite,shape]);
    let bytes=serde_json::to_vec(&raw).map_err(|e|e.to_string())?;
    let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));
    let original=inspect()?;let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original)?);
    // The original draw buffer must outlive all windows using it. `scene` is
    // declared before the host guard and is therefore released after it.
    if std::env::var_os("NATIVE_UI_FONT").is_none(){let win=std::env::var_os("WINDIR").ok_or("WINDIR is unavailable")?;std::env::set_var("NATIVE_UI_FONT",std::path::PathBuf::from(win).join("Fonts").join("arial.ttf"));}
    if std::env::var_os("NATIVE_WGPU_BACKEND").is_none(){std::env::set_var("NATIVE_WGPU_BACKEND","dx12");}
    let _host=Host;let a=unsafe{host_open()};if a==0{return Err("first window/GPU creation failed".into());}
    let b=unsafe{host_open_child()};if b==0{return Err("second window/GPU creation failed".into());}
    initialize_view(a,&scene)?;initialize_view(b,&scene)?;
    let backend=unsafe{host_gpu_backend()};if !backend.is_null(){eprintln!("GPU backend: {}",unsafe{CStr::from_ptr(backend)}.to_string_lossy());}
    let mut live=ProjectPlayback::new(scene.clone(),inspect()?)?;let host_baseline=live.prepare(0.,Default::default())?;
    let id=raw["objects"][0]["id"].as_str().ok_or("invalid fixture ID")?;let x=raw["objects"][0]["base"]["x"].as_f64().ok_or("invalid fixture X")?;
    let mut draft=Draft::new(&raw)?;draft.set(id,Field::X,x+5.)?;let stage=draft_scene_stage::prepare(3,&original,&draft,None)?.ok_or("no candidate")?;
    let make=|live:&mut ProjectPlayback|->Result<_,String>{live.begin_speculative_edit(3,&stage)?.render(live,3,1.,Default::default())?.into_gpu_payload()};
    let mut gpu=gpu_host_stager::SdlGpuStager;let pending=PendingGpu::prepare(make(&mut live)?,&live,3,2,2,&mut gpu)?;
    if !pending.is_current(&live,3){return Err("candidate unexpectedly stale".into());}
    pending.cancel();
    let pending=PendingGpu::prepare(make(&mut live)?,&live,3,2,2,&mut gpu)?;
    // Creating a window forces the host to cancel the old candidate first.
    let c=unsafe{host_open_child()};if c==0{return Err("third window creation failed".into());}initialize_view(c,&scene)?;
    if pending.is_current(&live,3){return Err("canceled SDL token reported current".into());}
    let mut second=gpu_host_stager::SdlGpuStager;let newer=PendingGpu::prepare(make(&mut live)?,&live,3,2,2,&mut second)?;
    drop(pending); // old token must not abort the newer candidate
    let mut third=gpu_host_stager::SdlGpuStager;
    if PendingGpu::prepare(make(&mut live)?,&live,3,2,2,&mut third).is_ok(){return Err("host accepted overlapping GPU candidates".into());}
    drop(newer);
    // The newer path also preflights CPU mask cache and binds the external
    // host epoch before inputs are sampled. Invalidation is explicit here;
    // the application's real events are not wired to this experimental path.
    let mut epoch=HostEpoch::new();
    let make_bound=|live:&mut ProjectPlayback,epoch:&HostEpoch|->Result<_,String>{HostBoundEdit::begin(epoch,live,3,&stage)?.prepare(epoch,live,1.,Default::default())};
    let stale=make_bound(&mut live,&epoch)?;epoch.invalidate();
    if PendingPreparedGpu::prepare(stale,&live,&epoch,3,3,&mut gpu).is_ok(){return Err("stale host-bound candidate accepted".into());}
    let candidate=make_bound(&mut live,&epoch)?;let pending=PendingPreparedGpu::prepare(candidate,&live,&epoch,3,3,&mut gpu)?;
    if !pending.is_current(&live,3,&epoch){return Err("prepared candidate unexpectedly stale".into());}
    epoch.invalidate();if pending.is_current(&live,3,&epoch){return Err("host invalidation not observed".into());}
    let d=unsafe{host_open_child()};if d==0{return Err("fourth window creation failed".into());}initialize_view(d,&scene)?;
    let candidate=make_bound(&mut live,&epoch)?;let newer=PendingPreparedGpu::prepare(candidate,&live,&epoch,3,3,&mut second)?;
    drop(pending); // stale token cannot abort the newly staged candidate
    let candidate=make_bound(&mut live,&epoch)?;
    if PendingPreparedGpu::prepare(candidate,&live,&epoch,3,3,&mut third).is_ok(){return Err("host accepted overlapping preflighted candidates".into());}
    drop(newer);
    // History-aware staging: the project bytes may be identical even when an
    // intervening edit/undo changed redo history. This remains cancel-only and
    // checks no coordinated publication or asynchronous GPU errors.
    let source=Draft::new(&raw)?;let text_value=format!("{}",x+5.);
    if draft_scene_stage::prepare_action(3,&original,&source,draft_scene_stage::DraftAction::SetText{id,field:BindingField::X,text:"1 + 2"},None).is_ok(){return Err("invalid inspector text accepted".into());}
    // Isolated field session; these are synthetic edits, not real keyboard or
    // IME input. The current display and selection are validated before stage.
    let mut field=native_window_rig_demo::inspector_edit::InspectorEdit::begin(3,&original,&source,id,BindingField::X,&format!("{}",x))?;
    while field.text().caret()>0 {field.text_mut().backspace();}field.text_mut().commit(&text_value);
    let history=field.confirm(&original,&source,3,Some(id),None)?.ok_or("no history candidate")?;
    let mut aba=source.clone();aba.set(id,Field::X,x+1.)?;aba.undo()?;
    if aba.raw()!=source.raw() || history.is_current(&aba,3){return Err("history ABA not detected".into());}
    if HistoryBoundEdit::begin(&history,&aba,3,&epoch,&mut live).is_ok(){return Err("stale history accepted".into());}
    let edit=HistoryBoundEdit::begin(&history,&source,3,&epoch,&mut live)?;let candidate=edit.prepare(&source,&epoch,&live,1.,Default::default())?;
    let pending=candidate.stage_gpu(&source,&live,&epoch,5,5,&mut gpu)?;
    if !pending.is_current(&source,&live,3,&epoch) || pending.is_current(&aba,&live,3,&epoch) || (pending.candidate().frame().points[0].x-host_baseline.points[0].x-5.).abs()>0.0001{return Err("history or numeric inspector text GPU stage mismatch".into());}
    pending.cancel();
    let pending=PendingGpu::prepare(make(&mut live)?,&live,3,6,6,&mut gpu)?;pending.cancel();
    eprintln!("History-bound CPU/GPU staging test: OK");
    // A separate synthetic scene exercises the constrained X <- mouse.x rig
    // fork through real staging and cancellation; it is not a GPU commit or
    // live-editor publication and never opens an authored project.
    let binding_raw=raw.clone();let binding_bytes=serde_json::to_vec(&binding_raw).map_err(|e|e.to_string())?;
    let binding_inspect=||native_window_rig_demo::project_inspect::inspect_reader(binding_bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));let binding_original=binding_inspect()?;
    let binding_scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&binding_original)?);let mut binding_live=ProjectPlayback::new(binding_scene,binding_inspect()?)?;let binding_baseline=binding_live.prepare(0.,Default::default())?;
    let binding_draft=Draft::new(&binding_raw)?;
    let mut field=native_window_rig_demo::inspector_edit::InspectorEdit::begin(21,&binding_original,&binding_draft,id,BindingField::X,&format!("{}",x))?;
    while field.text().caret()>0 {field.text_mut().backspace();}field.text_mut().commit(" mouse.x ");
    let binding_stage=field.confirm(&binding_original,&binding_draft,21,Some(id),None)?.ok_or("no binding candidate")?;
    let inputs=serde_json::from_value(serde_json::json!({"values":{"mouse.x":x+5.}})).map_err(|e|format!("binding input: {e}"))?;
    let edit=HistoryBoundEdit::begin(&binding_stage,&binding_draft,21,&epoch,&mut binding_live)?;let candidate=edit.prepare(&binding_draft,&epoch,&binding_live,1.,inputs)?;
    let pending=candidate.stage_gpu(&binding_draft,&binding_live,&epoch,7,7,&mut gpu)?;
    if !pending.is_current(&binding_draft,&binding_live,21,&epoch) || (pending.candidate().frame().points[0].x-binding_baseline.points[0].x-5.).abs()>0.0001 || (pending.candidate().frame().points[0].y-binding_baseline.points[0].y-1.).abs()>0.0001{return Err("mouse binding candidate mismatch".into());}
    pending.cancel();if binding_draft.raw()!=&binding_raw{return Err("draft changed during binding staging".into());}
    eprintln!("Mouse binding CPU/GPU staging test: OK");
    eprintln!("Inspector text numeric/binding GPU staging test: OK");
    eprintln!("Inspector edit session GPU staging test: OK");
    // Independently stage each source on Y with an authored X animation.
    // No CPU/GPU publication or pixel-readback is performed here.
    for source in ["mouse.x","mouse.y"] {
        let mut y_raw=raw.clone();y_raw["objects"][0]["script"]="x = time".into();
        let y=y_raw["objects"][0]["base"]["y"].as_f64().ok_or("missing base Y")?;
        let bytes=serde_json::to_vec(&y_raw).map_err(|e|e.to_string())?;
        let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));let original=inspect()?;
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original)?);let mut playback=ProjectPlayback::new(scene,inspect()?)?;let baseline=playback.prepare(0.,Default::default())?;
        let draft=Draft::new(&y_raw)?;let stage=draft_scene_stage::prepare_action(22,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::Y,source},None)?.ok_or("no Y binding candidate")?;
        let values=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":y+8.,"mouse.y":y+100.}})}else{serde_json::json!({"values":{"mouse.x":y+100.,"mouse.y":y+8.}})};
        let inputs=serde_json::from_value(values).map_err(|e|format!("binding input: {e}"))?;
        let edit=HistoryBoundEdit::begin(&stage,&draft,22,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,inputs)?;
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,8,8,&mut gpu)?;
        if !pending.is_current(&draft,&playback,22,&epoch) || (pending.candidate().frame().points[0].x-baseline.points[0].x-1.).abs()>0.0001 || (pending.candidate().frame().points[0].y-baseline.points[0].y-8.).abs()>0.0001 {return Err(format!("Y binding candidate mismatch for {source}"));}
        pending.cancel();if draft.raw()!=&y_raw || original.raw()!=&y_raw{return Err("draft changed during Y binding staging".into());}
        let active=playback.prepare(1.,Default::default())?;if (active.points[0].y-baseline.points[0].y).abs()>0.0001{return Err("live Y changed during staging".into());}
    }
    eprintln!("Y mouse binding CPU/GPU staging test: OK");
    for source in ["mouse.x","mouse.y"] {
        let mut rotation_raw=raw.clone();rotation_raw["objects"][0]["base"]["rotation"]=0.into();let bytes=serde_json::to_vec(&rotation_raw).map_err(|e|e.to_string())?;
        let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));let original=inspect()?;
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original)?);let mut playback=ProjectPlayback::new(scene.clone(),inspect()?)?;let mut control=ProjectPlayback::new(scene,inspect()?)?;
        playback.prepare(0.,Default::default())?;control.prepare(0.,Default::default())?;let baseline=control.prepare(1.,Default::default())?;
        let draft=Draft::new(&rotation_raw)?;let stage=draft_scene_stage::prepare_action(23,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::Rotation,source},None)?.ok_or("no rotation binding candidate")?;
        let values=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":90.,"mouse.y":0.}})}else{serde_json::json!({"values":{"mouse.x":0.,"mouse.y":90.}})};
        let inputs=serde_json::from_value(values).map_err(|e|format!("rotation binding input: {e}"))?;
        let edit=HistoryBoundEdit::begin(&stage,&draft,23,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,inputs)?;let pending=candidate.stage_gpu(&draft,&playback,&epoch,9,9,&mut gpu)?;
        if !pending.is_current(&draft,&playback,23,&epoch) || !pending.candidate().frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01){return Err(format!("rotation binding candidate mismatch for {source}"));}
        pending.cancel();if draft.raw()!=&rotation_raw || original.raw()!=&rotation_raw{return Err("draft changed during rotation staging".into());}
        let active=playback.prepare(1.,Default::default())?;if !active.points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<0.0001&&(a.y-b.y).abs()<0.0001){return Err("live geometry changed during rotation staging".into());}
    }
    eprintln!("Rotation mouse binding CPU/GPU staging test: OK");
    for field in [BindingField::SizeX,BindingField::SizeY] {for source in ["mouse.x","mouse.y"] {
        let mut scale_raw=raw.clone();scale_raw["objects"][0]["base"]["sizeX"]=1.into();scale_raw["objects"][0]["base"]["sizeY"]=1.into();let bytes=serde_json::to_vec(&scale_raw).map_err(|e|e.to_string())?;
        let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));let original=inspect()?;
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original)?);let mut playback=ProjectPlayback::new(scene.clone(),inspect()?)?;let mut control=ProjectPlayback::new(scene,inspect()?)?;
        playback.prepare(0.,Default::default())?;control.prepare(0.,Default::default())?;let baseline=control.prepare(1.,Default::default())?;
        let draft=Draft::new(&scale_raw)?;let stage=draft_scene_stage::prepare_action(24,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field,source},None)?.ok_or("no scale binding candidate")?;
        let values=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":2.,"mouse.y":1.}})}else{serde_json::json!({"values":{"mouse.x":1.,"mouse.y":2.}})};
        let inputs=serde_json::from_value(values).map_err(|e|format!("scale binding input: {e}"))?;
        let edit=HistoryBoundEdit::begin(&stage,&draft,24,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,inputs)?;let pending=candidate.stage_gpu(&draft,&playback,&epoch,10,10,&mut gpu)?;
        if !pending.is_current(&draft,&playback,24,&epoch) || !pending.candidate().frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01){return Err(format!("scale binding candidate mismatch for {field:?} {source}"));}
        pending.cancel();if draft.raw()!=&scale_raw || original.raw()!=&scale_raw{return Err("draft changed during scale staging".into());}
        let active=playback.prepare(1.,Default::default())?;if !active.points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<0.0001&&(a.y-b.y).abs()<0.0001){return Err("live geometry changed during scale staging".into());}
    }}
    eprintln!("Scale mouse binding CPU/GPU staging test: OK");
    // Synthetic animated shape mask: verify payload alpha and cancellation;
    // this stages GPU textures but does not read their pixels back.
    let mask_original=inspect()?;let mask_scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&mask_original)?);let mask=mask_scene.draws[0].mask;
    let mut mask_live=ProjectPlayback::new(mask_scene,inspect()?)?;let first=mask_live.prepare(0.,Default::default())?;mask_live.commit_masks(first.masks)?;
    let alpha=|rgba:&[u8]|rgba[(10*100+5)*4+3];if alpha(&mask_live.mask_image(mask).ok_or("missing live mask")?.rgba)!=255{return Err("unexpected live mask baseline".into());}
    let mask_draft=Draft::new(&raw)?;let mask_stage=draft_scene_stage::prepare_action(25,&mask_original,&mask_draft,draft_scene_stage::DraftAction::SetBinding{id:"cut",field:BindingField::Y,source:"mouse.y"},None)?.ok_or("no mask binding candidate")?;
    let mask_input=serde_json::from_value(serde_json::json!({"values":{"mouse.y":30.}})).map_err(|e|format!("mask binding input: {e}"))?;
    let edit=HistoryBoundEdit::begin(&mask_stage,&mask_draft,25,&epoch,&mut mask_live)?;let candidate=edit.prepare(&mask_draft,&epoch,&mask_live,1.,mask_input)?;let pending=candidate.stage_gpu(&mask_draft,&mask_live,&epoch,11,11,&mut gpu)?;
    if !pending.is_current(&mask_draft,&mask_live,25,&epoch) || alpha(&pending.candidate().gpu().images()[mask as usize].rgba)!=0 || alpha(&mask_live.mask_image(mask).ok_or("missing live mask")?.rgba)!=255{return Err("mask binding candidate mismatch".into());}
    pending.cancel();if alpha(&mask_live.mask_image(mask).ok_or("missing live mask")?.rgba)!=255 || mask_draft.raw()!=&raw{return Err("live mask changed during staging".into());}
    eprintln!("Mask mouse binding CPU/GPU staging test: OK");
    // Synthetic notification only: no Twitch authentication or websocket.
    {
    let mut twitch_raw=raw.clone();twitch_raw["objects"][0]["base"]["x"]=0.into();twitch_raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&twitch_raw).map_err(|e|e.to_string())?;let twitch_inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"));let twitch_original=twitch_inspect()?;
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&twitch_original)?);let mut playback=ProjectPlayback::new_with_twitch(scene,twitch_inspect()?)?;let twitch_baseline=playback.prepare(0.,Default::default())?;let draft=Draft::new(&twitch_raw)?;
    let stage=draft_scene_stage::prepare_action(26,&twitch_original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::X,source:"twitch.redeem_test"},None)?.ok_or("no Twitch binding candidate")?;
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback)?;let stale=edit.prepare(&draft,&epoch,&playback,0.05,Default::default())?;playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.1)?;
    if stale.stage_gpu(&draft,&playback,&epoch,12,12,&mut gpu).is_ok(){return Err("stale Twitch event candidate accepted".into());}
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default())?;let pending=candidate.stage_gpu(&draft,&playback,&epoch,12,12,&mut gpu)?;
    if !pending.is_current(&draft,&playback,26,&epoch) || (pending.candidate().frame().points[0].x-twitch_baseline.points[0].x-1.).abs()>0.0001 || (pending.candidate().frame().points[0].y-twitch_baseline.points[0].y-1.).abs()>0.0001{return Err("synthetic Twitch binding candidate mismatch".into());}
    // While the GPU candidate is pending, model a worker disconnect. The
    // pre-disconnect candidate must become stale and be aborted, while an
    // offline candidate must retain unrelated time-driven animation.
    playback.disconnect_twitch();if pending.is_current(&draft,&playback,26,&epoch){return Err("Twitch disconnect did not invalidate pending GPU candidate".into());}pending.cancel();
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default())?;let pending=candidate.stage_gpu(&draft,&playback,&epoch,13,13,&mut gpu)?;
    if !pending.is_current(&draft,&playback,26,&epoch) || (pending.candidate().frame().points[0].x-twitch_baseline.points[0].x).abs()>0.0001 || (pending.candidate().frame().points[0].y-twitch_baseline.points[0].y-1.).abs()>0.0001{return Err("offline Twitch candidate mismatch".into());}pending.cancel();
    playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.2)?;
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default())?;let pending=candidate.stage_gpu(&draft,&playback,&epoch,14,14,&mut gpu)?;
    if !pending.is_current(&draft,&playback,26,&epoch) || (pending.candidate().frame().points[0].x-twitch_baseline.points[0].x-1.).abs()>0.0001{return Err("renewed Twitch event candidate mismatch".into());}pending.cancel();
    if draft.raw()!=&twitch_raw || twitch_original.raw()!=&twitch_raw{return Err("draft changed during Twitch staging".into());}
    eprintln!("Synthetic Twitch binding CPU/GPU staging test: OK");
    eprintln!("Synthetic Twitch disconnect/re-event GPU staging test: OK");
    }

    let frame=live.prepare(1.,Default::default())?;
    if (frame.points[0].x-host_baseline.points[0].x).abs()>0.0001{return Err("host live geometry changed during staging".into());}
    if original.raw()!=&raw{return Err("host original project changed during staging".into());}
    eprintln!("Rust SDL GPU staging test: OK");eprintln!("Host-bound CPU/GPU staging test: OK");
    // Direct GPU-only commit in a standalone harness. No CPU state is
    // published; the active owner must outlive all windows on every path.
    let payload=make(&mut live)?;let active=ActiveGpu{_host,payload};
    let token=gpu.stage(active.payload.payload(),4,4)?;
    if unsafe{host_project_gpu_pending(token)}==0{return Err("commit token missing".into());}
    if unsafe{host_commit_project_gpu(token)}==0{return Err("GPU commit failed".into());}
    if unsafe{host_project_gpu_pending(token)}!=0 || unsafe{host_commit_project_gpu(token)}!=0{return Err("commit token was reused".into());}
    // Coordinated CPU/history/GPU publication against four real windows.
    // The source is synthetic; input queues/device loss/async errors remain
    // outside this diagnostic. All ownership is retained until host_close.
    let mut published_playback=ProjectPlayback::new(scene.clone(),inspect()?)?;
    let published_baseline=published_playback.prepare(0.,Default::default())?;
    let mut published_draft=Draft::new(&raw)?;
    let history=draft_scene_stage::prepare_action(40,&original,&published_draft,draft_scene_stage::DraftAction::Set{id,field:Field::X,value:x+5.},None)?.ok_or("no publication history")?;
    let edit=HistoryBoundEdit::begin(&history,&published_draft,40,&epoch,&mut published_playback)?;
    let candidate=edit.prepare(&published_draft,&epoch,&published_playback,1.,Default::default())?;
    let pending=candidate.stage_gpu(&published_draft,&published_playback,&epoch,5,5,&mut gpu)?;
    // SAFETY: this diagnostic runs on the SDL event thread without re-entry;
    // no event processing occurs during the commit, and ActivePublication
    // keeps the exact draw/order owner alive until all surfaces have closed.
    let published=unsafe{pending.publish(&mut published_draft,&mut published_playback,40,&epoch)}?;
    let mut committed=ActivePublication{_prior:active,published,more:Vec::with_capacity(4)};
    if (committed.published.frame.points[0].x-published_baseline.points[0].x-5.).abs()>0.0001 ||
       published_draft.raw()["objects"][0]["base"]["x"].as_f64()!=Some(x+5.) {return Err("CPU/history publication mismatch".into());}
    let next=published_playback.prepare(2.,Default::default())?;
    if (next.points[0].x-published_baseline.points[0].x-5.).abs()>0.0001{return Err("published playback did not retain edit".into());}
    // Three empty UI vertices keep the scene path active; readback and
    // asynchronous GPU errors remain outside this diagnostic's coverage.
    let ui=[0f32;24];for id in [a,b,c,d] {
        if unsafe{host_select(id)}==0{return Err("committed window unavailable".into());}
        unsafe{host_gpu_scene_clip(3,0,0,0,800,600)};
        let mut presented=false;for _ in 0..8 {match unsafe{host_gpu_draw(ui.as_ptr(),3)} {
            1=>{presented=true;break;},0=>std::thread::sleep(std::time::Duration::from_millis(20)),_=>return Err("committed window draw failed".into())
        }}
        if !presented{return Err("committed window timed out".into());}
    }
    // Single-selection undo/redo and coalescing with a synthetic two-sprite
    // scene, four real windows and real staged GPU resources. This does not
    // exercise the application editor, live Twitch/IME or GPU pixel readback.
    {
        use native_window_rig_demo::{draft_scene_stage::{DraftAction,HistoryOperation,StagedDraft},draft_selection_history::SelectionHistory};
        fn publish(stage:&StagedDraft,draft:&mut Draft,history:&mut SelectionHistory,live:&mut ProjectPlayback,epoch:&HostEpoch,gpu:&mut gpu_host_stager::SdlGpuStager,owners:&mut Vec<native_window_rig_demo::draft_gpu_transaction::PublishedGpu>,revision:u64)->Result<(),String>{
            let plan=history.prepare(draft,stage,revision,live.selected_id(),epoch)?;let(next,target)=plan.checked(history,draft,stage,revision,live.selected_id(),epoch)?;
            let edit=HistoryBoundEdit::begin(stage,draft,revision,epoch,live)?.with_selection(target.as_deref());let candidate=edit.prepare(draft,epoch,live,(revision-49) as f64,Default::default())?;
            let pending=candidate.stage_gpu(draft,live,epoch,revision+100,revision+100,gpu)?;
            // No event dispatch or callbacks occur during publication. All
            // owners remain inside ActivePublication until host_close, even if
            // any subsequent diagnostic step returns an error.
            let published=unsafe{pending.publish(draft,live,revision,epoch)}?;owners.push(published);*history=next;Ok(())
        }
        fn draw_windows(ids:[u32;4],ui:&[f32;24])->Result<(),String>{
            for id in ids {if unsafe{host_select(id)}==0{return Err("history diagnostic window unavailable".into());}
                unsafe{host_gpu_scene_clip(3,0,0,0,800,600)};let mut presented=false;
                for _ in 0..8 {match unsafe{host_gpu_draw(ui.as_ptr(),3)}{1=>{presented=true;break;},0=>std::thread::sleep(std::time::Duration::from_millis(20)),_=>return Err("history diagnostic window draw failed".into())}}
                if !presented{return Err("history diagnostic window timed out".into());}
            }Ok(())
        }
        let mut synthetic=raw.clone();let mut one=synthetic["objects"][0].clone();one["id"]="history_a".into();one["base"]["x"]=0.into();one["base"]["y"]=0.into();let mut two=one.clone();two["id"]="history_b".into();synthetic["objects"].as_array_mut().ok_or("missing fixture objects")?.insert(0,two);synthetic["objects"][1]=one;
        let bytes=serde_json::to_vec(&synthetic).map_err(|e|e.to_string())?;let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("history inspection: {e:?}"))?;
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection)?);let ai=scene.draw_ids.iter().position(|v|v=="history_a").ok_or("missing history A")?;let bi=scene.draw_ids.iter().position(|v|v=="history_b").ok_or("missing history B")?;
        let mut live=ProjectPlayback::new(scene,inspection.clone())?;if !live.preview_visibility().select_index(ai){return Err("cannot select history A".into());}live.prepare(0.,Default::default())?;
        let mut draft=Draft::new(&synthetic)?;let mut history=SelectionHistory::begin(&draft)?;let mut host=HostEpoch::new();
        let first=draft_scene_stage::prepare_action(50,live.inspection(),&draft,DraftAction::SetTextAt{id:"history_a",field:BindingField::X,text:"3",now_ms:100},None)?.ok_or("missing first history edit")?;
        if first.operation()!=HistoryOperation::Edit{return Err("first history edit incorrectly coalesced".into());}publish(&first,&mut draft,&mut history,&mut live,&host,&mut gpu,&mut committed.more,50)?;draw_windows([a,b,c,d],&ui)?;
        host.invalidate();if !live.preview_visibility().select_index(bi){return Err("cannot select history B".into());}
        let second=draft_scene_stage::prepare_action(51,live.inspection(),&draft,DraftAction::SetTextAt{id:"history_b",field:BindingField::Y,text:"4",now_ms:799},None)?.ok_or("missing second history edit")?;
        if second.operation()!=HistoryOperation::CoalescedEdit{return Err("history edits did not coalesce".into());}publish(&second,&mut draft,&mut history,&mut live,&host,&mut gpu,&mut committed.more,51)?;draw_windows([a,b,c,d],&ui)?;
        if history.depths()!=(1,0)||live.selected_id()!=Some("history_b"){return Err("unexpected coalesced history state".into());}
        let undo=draft_scene_stage::prepare_action(52,live.inspection(),&draft,DraftAction::Undo,None)?.ok_or("missing history undo")?;publish(&undo,&mut draft,&mut history,&mut live,&host,&mut gpu,&mut committed.more,52)?;draw_windows([a,b,c,d],&ui)?;
        if draft.raw()!=&synthetic||live.selected_id()!=Some("history_a")||committed.more.last().and_then(|p|p.frame.selection.as_ref()).map(|s|s.0.as_str())!=Some("history_a"){return Err("undo did not restore fixture and selection".into());}
        let redo=draft_scene_stage::prepare_action(53,live.inspection(),&draft,DraftAction::Redo,None)?.ok_or("missing history redo")?;publish(&redo,&mut draft,&mut history,&mut live,&host,&mut gpu,&mut committed.more,53)?;draw_windows([a,b,c,d],&ui)?;
        if live.selected_id()!=Some("history_b")||committed.more.last().and_then(|p|p.frame.selection.as_ref()).map(|s|s.0.as_str())!=Some("history_b")||history.depths()!=(1,0){return Err("redo did not restore selection history".into());}
        eprintln!("Four-window coalesced history and selection GPU handoff: OK");
    }
    if original.raw()!=&raw{return Err("project changed during GPU commit diagnostic".into());}
    // Keep the published owner alive while the host clears all four surfaces;
    // no user project is loaded or written in this standalone harness.
    unsafe{host_forget_project_gpu()};
    for id in [a,b,c,d] {
        if unsafe{host_select(id)}==0{return Err("forgotten window unavailable".into());}
        let mut presented=false;for _ in 0..8 {match unsafe{host_gpu_draw(ui.as_ptr(),3)} {
            1=>{presented=true;break;},0=>std::thread::sleep(std::time::Duration::from_millis(20)),_=>return Err("forgotten window draw failed".into())
        }}
        if !presented{return Err("forgotten window timed out".into());}
    }
    eprintln!("Guarded CPU/history and four-window GPU publication: OK");
    eprintln!("Four-window project GPU pointer release: OK");
    eprintln!("Rust SDL GPU commit and four-window draw test: OK");Ok(())
}
fn run_offscreen_guard_test()->Result<(),String>{
    // Same trusted package, no authored project. Run after SDL windows close;
    // the offscreen executable can choose a different backend/adapter.
    let exe=std::env::current_exe().map_err(|e|format!("diagnostic path: {e}"))?;
    let dir=exe.parent().ok_or("diagnostic directory missing")?;
    let status=std::process::Command::new(dir.join("test-static-project-gpu.exe"))
        .current_dir(dir).status().map_err(|e|format!("offscreen diagnostic could not start: {e}"))?;
    if !status.success(){return Err(format!("offscreen diagnostic failed: {status}"));}
    eprintln!("GPU resource snapshot guard test: OK");Ok(())
}
fn run_application_gpu_test()->Result<(),String>{
    let exe=std::env::current_exe().map_err(|e|format!("diagnostic path: {e}"))?;
    let dir=exe.parent().ok_or("diagnostic directory missing")?;
    let output=std::process::Command::new(dir.join("test-project-animation-gpu.exe"))
        .arg("--exact").arg("test_project_animation_gpu::actual_application_edit_undo_redo_on_four_real_gpu_windows")
        .arg("--nocapture").arg("--test-threads=1").current_dir(dir).output().map_err(|e|format!("application GPU diagnostic could not start: {e}"))?;
    let stdout=String::from_utf8_lossy(&output.stdout);let stderr=String::from_utf8_lossy(&output.stderr);
    print!("{stdout}");eprint!("{stderr}");
    if !output.status.success() || !stdout.contains("1 passed; 0 failed") || (!stderr.contains("Application edit and undo/redo on four GPU windows: OK") || !stderr.contains("Application child literal mouse binding and undo/redo on four GPU windows: OK")) {
        return Err(format!("application GPU diagnostic missing or failed: {}",output.status));
    }
    let output=std::process::Command::new(dir.join("test-project-animation-gpu.exe"))
        .arg("--exact").arg("test_project_animation_gpu::loaded_child_binding_removal_undo_redo_on_four_real_gpu_windows")
        .arg("--nocapture").arg("--test-threads=1").current_dir(dir).output().map_err(|e|format!("loaded binding GPU diagnostic could not start: {e}"))?;
    let stdout=String::from_utf8_lossy(&output.stdout);let stderr=String::from_utf8_lossy(&output.stderr);print!("{stdout}");eprint!("{stderr}");
    if !output.status.success() || !stdout.contains("1 passed; 0 failed") || !stderr.contains("Loaded child mouse binding removal and undo/redo on four GPU windows: OK") || !stderr.contains("Loaded child binding survives unrelated base edit and undo/redo on four GPU windows: OK") || !stderr.contains("Loaded child binding replaced by new numeric base and undo/redo on four GPU windows: OK") {
        return Err(format!("loaded binding GPU diagnostic missing or failed: {}",output.status));
    }Ok(())
}
fn main(){if let Err(e)=run().and_then(|()|run_offscreen_guard_test()).and_then(|()|run_application_gpu_test()){eprintln!("Native GPU diagnostic FAILED: {e}");std::process::exit(1);}}
