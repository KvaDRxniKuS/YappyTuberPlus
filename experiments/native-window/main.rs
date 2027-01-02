//! SDL2 window experiment. Optional wgpu surface; never the application.
use native_ui_core::{dock::{self,Axis}, pointer::{Input,Kind,Router}, Layout, Node, PointerBehavior, Rect};
use std::ffi::c_int;
#[cfg(windows)]
#[path="updater/launcher.rs"] mod launcher;
use native_ui_core::tabs::{Workspace,GroupKey,Target};
use native_ui_core::motion::{Motion,Point};
use std::time::{Duration,Instant};
const TAB_MOTION:Duration=Duration::from_millis(180);
const BUILD_VERSION:&str=match option_env!("NATIVE_BUILD_VERSION") {Some(version)=>version,None=>"dev-local"};
fn group(id:u32)->GroupKey {GroupKey{window:id as u64,group:1}}

#[repr(C)]
#[derive(Default)]
struct Event { kind:c_int, x:c_int, y:c_int, width:c_int, height:c_int, window_id:u32,
    text:[u8;32],start:c_int,length:c_int,shift:c_int }
unsafe extern "C" {
    fn host_open()->u32; fn host_open_child()->u32; fn host_open_child_at(id:u32,x:c_int,y:c_int)->u32; fn host_destroy_window(id:u32); fn host_drop_outside(id:u32,x:c_int,y:c_int)->c_int; fn host_select(id:u32)->c_int; fn host_hide(); fn host_show(); fn host_close(); fn host_size(w:*mut c_int,h:*mut c_int);
    #[cfg(surface)] fn host_set_title(title:*const i8);
    #[cfg(surface)] fn host_gpu_backend()->*const i8;
    #[cfg(surface)] fn host_choose_project(out:*mut i8,cap:c_int)->c_int;
    #[cfg(surface)] fn host_choose_copy_directory(out:*mut i8,cap:c_int)->c_int;
    #[cfg(surface)] fn host_copy_notice(failed:c_int,message:*const i8);
    #[cfg(surface)] fn host_confirm_native_copy()->c_int;
    #[cfg(surface)] fn host_confirm_overwrite_project()->c_int;
    #[cfg(surface)] fn host_confirm_discard_draft()->c_int;
    #[cfg(surface)] fn host_discard_queued_action(window:u32,action:c_int);
    #[cfg(surface)] fn host_preview_notice(failed:c_int,message:*const i8);
    #[cfg(surface)] fn host_panel_text(text:*const i8,x:c_int,y:c_int,w:c_int,h:c_int,line_height:c_int)->c_int;
    #[cfg(surface)] fn host_panel_hide();
    #[cfg(surface)] fn host_popup_hide();
    #[cfg(surface)] fn host_confirm_twitch()->c_int;
    #[cfg(surface)] fn host_mouse_acquire()->c_int;
    #[cfg(surface)] fn host_mouse_release();
    #[cfg(surface)] fn host_mouse_error()->*const i8;
    #[cfg(surface)] fn host_mouse_sample(x:*mut c_int,y:*mut c_int,buttons:*mut u32,wheel:*mut c_int)->c_int;
    #[cfg(surface)] fn host_mouse_client(id:u32,x:*mut c_int,y:*mut c_int,w:*mut c_int,h:*mut c_int)->c_int;
    #[cfg(surface)] fn host_mouse_monitor_count()->c_int;
    #[cfg(surface)] fn host_mouse_monitor(index:c_int,x:*mut c_int,y:*mut c_int,w:*mut c_int,h:*mut c_int,primary:*mut c_int)->c_int;
    #[cfg(surface)] fn host_audio_acquire()->c_int;
    #[cfg(surface)] fn host_audio_release();
    #[cfg(surface)] fn host_audio_sample(out:*mut f32,count:c_int)->c_int;
    #[cfg(surface)] fn host_audio_error()->*const i8;
    #[cfg(surface)] fn host_audio_rate()->c_int;
    fn host_event(event:*mut Event,timeout:c_int)->c_int;
    #[cfg(surface)] fn host_event_live(event:*mut Event,timeout:c_int,callback:extern "C" fn(*mut std::ffi::c_void,u32),userdata:*mut std::ffi::c_void)->c_int;
    #[cfg(not(surface))] fn host_test_live_watch()->c_int;
    fn host_capture(enabled:c_int)->c_int; fn host_window_position(id:u32,x:*mut c_int,y:*mut c_int)->c_int; fn host_tab_target(id:*mut u32,x:*mut c_int,y:*mut c_int)->c_int; fn host_text_focus(enabled:c_int);
    fn host_clipboard_get(out:*mut i8,cap:c_int)->c_int;
    fn host_clipboard_set(text:*const i8)->c_int;
    fn host_text_measure(text:*const i8)->c_int; fn host_ime_rect(x:c_int,y:c_int,w:c_int,h:c_int);
    fn host_begin(w:c_int,h:c_int)->c_int; fn host_rect(x:f32,y:f32,w:f32,h:f32,r:u8,g:u8,b:u8)->c_int;
    fn host_text(text:*const i8,x:c_int,y:c_int,w:c_int,h:c_int)->c_int;
    fn host_wrapped_text(text:*const i8,x:c_int,y:c_int,w:c_int,h:c_int)->c_int;
    fn host_present(); fn host_pixel(x:c_int,y:c_int,rgba:*mut u8)->c_int;
    fn host_test_mouse(kind:c_int,x:c_int,y:c_int)->c_int;
    #[cfg(not(surface))] fn host_test_mouse_clicks(x:c_int,y:c_int,clicks:c_int)->c_int;
    fn host_test_focus_lost()->c_int; fn host_test_focus_clickthrough()->c_int; fn host_test_resize(width:c_int,height:c_int);
    fn host_test_key_n()->c_int; fn host_test_close()->c_int;
    fn host_test_text(text:*const i8,editing:c_int,start:c_int,length:c_int)->c_int; fn host_test_backspace()->c_int;
    fn host_test_text_pixels()->c_int; fn host_test_measure_count()->u64; fn host_test_raster_count()->u64; fn host_test_position(x:c_int,y:c_int); fn host_test_fail_window();
    #[cfg(surface)] fn host_gpu_draw(vertices:*const f32,count:u32)->c_int;
    #[cfg(surface)] fn host_gpu_scene_clip(first:u32,overlay_count:u32,x:c_int,y:c_int,w:c_int,h:c_int);
    #[cfg(surface)] fn host_gpu_ui_overlay(count:u32);
    #[cfg(surface)] fn host_gpu_fixture_frame(points:*const f32,count:u32,revision:u64,transform:*const f32)->c_int;
    #[cfg(surface)] fn host_gpu_project(images:*const ProjectImageInput,count:u32,revision:u64,draws:*const native_window_rig_demo::static_project::Draw,draw_count:u32)->c_int;
    #[cfg(surface)] fn host_forget_project_gpu();
    #[cfg(surface)] fn host_prepare_project_windows()->c_int;
    #[cfg(surface)] fn host_gpu_project_frame(points:*const f32,count:u32,revision:u64,transform:*const f32)->c_int;
    #[cfg(surface)] fn host_gpu_project_order(order:*const u32,count:u32,revision:u64)->c_int;
    #[cfg(surface)] fn host_gpu_project_masks(updates:*const ProjectMaskInput,count:u32,revision:u64)->c_int;
    #[cfg(surface)] fn host_gpu_fixture_textures(rgba:*const u8,len:usize,enabled:c_int)->c_int;
    #[cfg(surface)] fn host_gpu_reset_timings();
    #[cfg(surface)] fn host_gpu_timings(acquire:*mut f64,present:*mut f64);
}
struct Host;
impl Drop for Host { fn drop(&mut self) { unsafe { host_close() } } }
fn rect(x:f32,y:f32,width:f32,height:f32)->Rect { Rect{x,y,width,height} }
fn node(id:u64,parent:Option<usize>,bounds:Rect,pointer:PointerBehavior)->Node {Node{id,parent,bounds,pointer}}
struct Ghost { id:u64, motion:Motion, active:bool }
#[cfg(surface)]
static FIXTURE_GEOMETRY:std::sync::OnceLock<Result<native_window_rig_demo::fixture_preview::FixtureGeometry,String>>=std::sync::OnceLock::new();
#[cfg(surface)]
static FIXTURE_RGBA:&[u8]=include_bytes!("../../benchmarks/mesh-stress-100x100.rgba");
#[cfg(surface)]
static PROJECT_PREVIEW:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
#[cfg(surface)]
thread_local! {static PROJECT_SOURCE:std::cell::RefCell<native_window_rig_demo::preview_source::PreviewSource>=std::cell::RefCell::new(Default::default());}
#[cfg(surface)]
#[repr(C)] struct ProjectImageInput {rgba:*const u8,width:u32,height:u32}
#[cfg(surface)]
#[repr(C)] struct ProjectMaskInput {index:u32,rgba:*const u8,width:u32,height:u32}
#[cfg(surface)]
#[path="gpu_host_stager.rs"] mod gpu_host_stager;
#[cfg(surface)]
#[path="inspector_host_text.rs"] mod inspector_host_text;
#[cfg(surface)]
#[path="inspector_coordinator.rs"] mod inspector_coordinator;
#[cfg(surface)]
#[path="inspector_text_edit.rs"] mod inspector_text_edit;
#[cfg(surface)]
#[path="inspector_surface_plan.rs"] mod inspector_surface_plan;
#[cfg(surface)] #[path="manual_panel.rs"] mod manual_panel;
#[cfg(surface)]
struct Microphone;
#[cfg(surface)]
impl Microphone {
    fn open()->Result<Self,String> {
        if unsafe{host_audio_acquire()}==0 {
            let p=unsafe{host_audio_error()};let detail=if p.is_null(){"unknown audio error".into()}else{unsafe{std::ffi::CStr::from_ptr(p)}.to_string_lossy().into_owned()};
            return Err(format!("Не удалось открыть микрофон по умолчанию: {detail}"));
        }
        Ok(Self)
    }
    fn snapshot(&self)->Result<[f32;1024],String> {
        let mut samples=[0.;1024];if unsafe{host_audio_sample(samples.as_mut_ptr(),1024)}==0{return Err("Микрофон недоступен или перестал передавать данные".into());}Ok(samples)
    }
}
#[cfg(surface)]
impl Drop for Microphone {fn drop(&mut self){unsafe{host_audio_release()}}}
#[cfg(surface)]
struct GlobalMouse {state:native_window_rig_demo::mouse_input::MouseAccumulator}
#[cfg(surface)]
impl GlobalMouse {
    fn open()->Result<Self,String>{
        if unsafe{host_mouse_acquire()}==0 {let p=unsafe{host_mouse_error()};let e=if p.is_null(){"unknown mouse error".into()}else{unsafe{std::ffi::CStr::from_ptr(p)}.to_string_lossy().into_owned()};return Err(format!("Не удалось подключить системную мышь: {e}"));}
        Ok(Self{state:Default::default()})
    }
    fn update(&mut self,window:MouseWindow,playback:&mut native_window_rig_demo::project_playback::ProjectPlayback)->Result<(),String>{
        use native_window_rig_demo::mouse_input::{Rect,Screen};
        let(mut x,mut y,mut buttons,mut wheel)=(0,0,0,0);if unsafe{host_mouse_sample(&mut x,&mut y,&mut buttons,&mut wheel)}==0{return Err("Системная мышь недоступна".into());}
        self.state.move_to(x as f64,y as f64);for (name,bit) in [("left",1),("right",2),("middle",4),("back",8),("forward",16)] {self.state.button(name,buttons&bit!=0);}
        self.state.wheel(wheel as f64/120.);let sample=self.state.snapshot();
        let(mut wx,mut wy,mut ww,mut wh)=(0,0,0,0);if unsafe{host_mouse_client(window.id,&mut wx,&mut wy,&mut ww,&mut wh)}==0{return Err("Не удалось определить область окна мыши".into());}
        let bounds=Rect{x:wx as f64,y:wy as f64,width:ww as f64,height:wh as f64};
        let count=unsafe{host_mouse_monitor_count()};if count<0{return Err("Не удалось определить мониторы мыши".into());}
        let mut monitors=Vec::new();for i in 0..count {let(mut x,mut y,mut w,mut h,mut primary)=(0,0,0,0,0);if unsafe{host_mouse_monitor(i,&mut x,&mut y,&mut w,&mut h,&mut primary)}==0{return Err("Не удалось прочитать монитор мыши".into());}monitors.push((i,primary!=0,Rect{x:x as f64,y:y as f64,width:w as f64,height:h as f64}));}
        let scene=window.scene.map(|area|{let sx=ww as f64/(window.width.max(1) as f64);let sy=wh as f64/(window.height.max(1) as f64);Rect{x:wx as f64+area.x as f64*sx,y:wy as f64+area.y as f64*sy,width:area.width as f64*sx,height:area.height as f64*sy}});
        playback.sample_mouse(&sample,&Screen{window:bounds,scene,monitors:&monitors});Ok(())
    }
}
#[cfg(surface)]
impl Drop for GlobalMouse {fn drop(&mut self){unsafe{host_mouse_release()}}}
/// Native autosave preferences (F5 on/off, Shift+F5 interval). Off by default. Stored as
/// JSON under %APPDATA%\YappyTuberPlus; in memory only if APPDATA is missing.
/// Autosave writes the open project in WebView format, like Ctrl+S, without a dialog.
#[cfg(surface)]
thread_local!{static NATIVE_PREFS:std::cell::RefCell<Option<native_window_rig_demo::native_preferences::NativePrefs>>=const{std::cell::RefCell::new(None)};}
#[cfg(surface)]
fn native_prefs_path()->Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|dir|std::path::PathBuf::from(dir).join("YappyTuberPlus").join("native-preferences.json"))
}
#[cfg(surface)]
fn native_prefs()->native_window_rig_demo::native_preferences::NativePrefs {
    NATIVE_PREFS.with(|slot|{
        let mut slot=slot.borrow_mut();
        if slot.is_none() {
            let loaded=native_prefs_path().and_then(|p|std::fs::read(p).ok());
            let prefs=match loaded {
                Some(bytes)=>native_window_rig_demo::native_preferences::NativePrefs::parse(&bytes),
                None=>native_window_rig_demo::native_preferences::NativePrefs::default(),
            };
            *slot=Some(prefs);
        }
        slot.as_ref().copied().unwrap_or_default()
    })
}
/// Memory is updated first, so the setting applies even if the file cannot be written.
#[cfg(surface)]
fn store_native_prefs(prefs:native_window_rig_demo::native_preferences::NativePrefs)->Result<(),String> {
    NATIVE_PREFS.with(|slot|*slot.borrow_mut()=Some(prefs));
    let path=native_prefs_path().ok_or("переменная APPDATA не задана")?;
    let dir=path.parent().ok_or("неверный путь настроек")?;
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let stage=path.with_extension("json.partial");
    std::fs::write(&stage,prefs.to_json()).map_err(|e|e.to_string())?;
    std::fs::rename(&stage,&path).map_err(|e|e.to_string())
}
/// Window-title text for the open project's autosave state. Empty without a project.
#[cfg(surface)]
fn autosave_title_status()->String {
    let prefs=native_prefs();
    let open=PROJECT_ANIMATION.with(|p|p.borrow().as_ref().map(|a|a.autosave.is_some()));
    match (open,prefs.autosave) {
        (None,_)=>String::new(),
        (Some(_),false)=>"Автосохранение выкл (F5)".into(),
        (Some(true),true)=>format!("Автосохранение вкл: каждые {} мин (F5 выкл, Shift+F5 интервал)",prefs.autosave_minutes),
        (Some(false),true)=>"Автосохранение: записано, переоткройте проект".into(),
    }
}
#[cfg(surface)]
fn autosave_schedule_for_open(now_ms:u64)->Option<native_window_rig_demo::autosave_schedule::Schedule> {
    let prefs=native_prefs();
    if prefs.autosave {native_window_rig_demo::autosave_schedule::Schedule::new(prefs.autosave_minutes,now_ms)} else {None}
}
#[cfg(surface)]
struct ProjectAnimation {playback:native_window_rig_demo::project_playback::ProjectPlayback,frame:native_window_rig_demo::project_playback::PreparedFrame,revision:u64,started:Instant,running:bool,failed:bool,microphone:Option<Microphone>,trackers:Vec<native_window_rig_demo::vtube_udp::VtubeUdp>,mouse:Option<GlobalMouse>,twitch:Option<native_window_rig_demo::twitch_worker::TwitchWorker>,diagnostic_sample:Option<Vec<native_window_rig_demo::fixture_preview::Point>>,costs:native_window_rig_demo::playback_diagnostics::CostStats,
    // Path identifies the original source; copy creation never overwrites it.
    project_revision:u64,project_path:std::path::PathBuf,
    autosave:Option<native_window_rig_demo::autosave_schedule::Schedule>,
    host_epoch:native_window_rig_demo::draft_gpu_transaction::HostEpoch,
    catalog_epoch:native_window_rig_demo::parameter_picker::CatalogEpoch,
    editor_draft:Option<native_window_rig_demo::project_properties::Draft>,
    copy_origin:Option<native_window_rig_demo::draft_copy_session::CopyOrigin>,
    selection_history:Option<native_window_rig_demo::draft_selection_history::SelectionHistory>,
    // Surfaces borrow this payload's order/draw buffers after publication.
    // host_forget_project_gpu must run before dropping it on replacement/exit.
    published_gpu:Option<native_window_rig_demo::draft_gpu_payload::GpuPayload>,
    window_masks:Option<native_window_rig_demo::window_playback::WindowPlaybackMasks>,
    // Same borrowed-array lifetime rule as published_gpu. Kept across window
    // destruction until a replacement is committed or host_forget returns.
    window_gpu:Option<native_window_rig_demo::window_gpu_payload::WindowGpuPayload>,
    window_masks_failed:bool,
    // Only present for opt-in animated image scenes. GPU and CPU timeline are
    // published together; no legacy first-frame fallback is allowed.
    media:Option<native_window_rig_demo::gif_bindings::GifBindings>,
}
#[cfg(surface)]
fn snapshot_error_text(reason:native_window_rig_demo::draft_sidecar_snapshot::SnapshotError)->String {
    use native_window_rig_demo::{draft_sidecar_snapshot::SnapshotError as S,draft_asset_inventory::BundleError as B};
    match reason {
        S::Bundle(B::MissingReferences)=>"Не найдены некоторые ресурсы открытого проекта. Возможно, удалена или изменена его папка .assets. Восстановите исходную папку ресурсов из корзины или резервной копии и повторите. Не закрывайте редактор, пока изменения не сохранены.".into(),
        S::Io(std::io::ErrorKind::NotFound)=>"Не найден файл открытого проекта или его ресурсы. Если они удалены, восстановите их на прежнее место из корзины или резервной копии и повторите. Не закрывайте редактор, пока изменения не сохранены.".into(),
        S::SourceChanged|S::ChangedDuringRead=>"Открытый проект или его ресурсы изменились на диске во время проверки. Копия не опубликована; проверьте исходные файлы. Не закрывайте редактор, пока изменения не сохранены.".into(),
        S::TooLarge|S::Inventory(native_window_rig_demo::draft_asset_inventory::InventoryError::TooLarge)|S::Bundle(B::TooLarge)=>"Проект или ресурсы превышают ограничения экспериментального копирования. Файлы не обрезаются; готовая копия не опубликована.".into(),
        S::LinkRejected=>"Проект или ресурс является ссылкой либо точкой повторной обработки. Экспериментальное копирование не следует по таким ссылкам.".into(),
        S::UnexpectedEntry=>"В папке ресурсов есть неподдерживаемый объект или файл, отсутствующий в индексе. Он не будет молча отброшен; готовая копия не опубликована.".into(),
        S::Bundle(B::MissingFile)=>"В папке ресурсов отсутствует файл, указанный в индексе. Восстановите полную папку .assets и повторите.".into(),
        S::Bundle(B::WrongSize)=>"Размер файла ресурса не совпадает с индексом. Восстановите соответствующие файлы и индекс из одной версии проекта.".into(),
        other=>format!("Исходный проект или ресурсы недоступны, изменились либо не поддерживаются: {other:?}"),
    }
}
#[cfg(surface)]
/// Text for Ctrl+S (overwrite of the open file). Every message says what
/// happened to the file on disk.
fn overwrite_error_text(error:native_window_rig_demo::draft_overwrite_save::SaveError)->String{
    use native_window_rig_demo::draft_overwrite_save::SaveError;
    match error {
        SaveError::SourceChanged=>"Файл на диске не совпадает с открытым проектом: он изменён извне или уже сохранён этим окном. Переоткройте проект. Файл не изменён.".into(),
        SaveError::StageExists=>"Рядом с проектом уже есть временный файл .partial. Удалите его вручную и повторите. Файл проекта не изменён.".into(),
        SaveError::Read(kind)=>format!("Не удалось прочитать файл проекта ({kind:?}). Файл не изменён."),
        SaveError::Write(kind)=>format!("Не удалось записать временный файл ({kind:?}). Файл проекта не изменён."),
        SaveError::Verification=>"Временный файл не совпал с записанными данными при повторном чтении. Файл проекта не изменён.".into(),
        SaveError::Publish(kind)=>format!("Не удалось заменить файл проекта ({kind:?}). Файл проекта не изменён."),
        SaveError::Unverified=>"Файл проекта заменён, но повторное чтение не совпало с записанными данными. Прежняя версия не сохранена; проверьте файл вручную.".into(),
    }
}
#[cfg(surface)]
fn copy_error_text(error:native_window_rig_demo::draft_copy_session::CopyError)->String{
    use native_window_rig_demo::{draft_copy_session::CopyError,draft_copy_create::{Failure,Reason}};
    match error {
        CopyError::Preflight(detail)=>format!("Проверка формата копии не пройдена.\n\n{detail}"),
        CopyError::InvalidRevision|CopyError::StaleView=>"Черновик изменился. Повторите создание копии.".into(),
        CopyError::Path(kind)=>format!("Не удалось проверить папку ресурсов: {kind:?}"),
        CopyError::Snapshot(reason)=>snapshot_error_text(reason),
        CopyError::Overwrite(error)=>overwrite_error_text(error),
        CopyError::Write(Failure{reason:Reason::Destination(std::io::ErrorKind::AlreadyExists),created_directory:false})=>"Выбранная папка уже существует. Создание копии требует НОВУЮ папку, даже если файл предыдущей копии удалён: в папке могли остаться ресурсы. Выберите другое имя папки. Существующие файлы не перезаписаны.".into(),
        CopyError::Write(failure)=>{
            let detail=match failure.reason {
                Reason::Snapshot(reason)=>snapshot_error_text(reason),
                Reason::SourceChanged=>"Открытый проект или ресурсы изменились во время записи. Копия не опубликована.".into(),
                Reason::Verification=>"Записанные файлы не прошли повторную проверку. Копия не опубликована.".into(),
                Reason::Publish(kind)=>format!("Не удалось опубликовать файл копии ({kind:?}). Для публикации нужна поддержка жёстких ссылок и свободное имя файла."),
                Reason::Destination(kind)=>format!("Не удалось создать папку или временный файл ({kind:?})."),
                Reason::Write(kind)=>format!("Не удалось записать или сбросить данные на диск ({kind:?})."),
            };
            format!("{detail}\n\n{}",if failure.created_directory {"Новая папка может содержать незавершённые файлы; она не удалена автоматически."} else {"Новая папка не создана."})
        },
    }
}
/// Two triangles per screen-space quad (corners 0-1-2 and 0-2-3), in the
/// overlay's clip space. Mesh overlay colour is distinct from the yellow selection.
#[cfg(surface)]
fn mesh_quad_vertices(quads:&[[[f32;2];4]],viewport:[f32;2])->Vec<native_ui_core::paint::Vertex> {
    use native_ui_core::paint::Vertex;
    let point=|p:[f32;2]|Vertex{x:p[0]/viewport[0]*2.-1.,y:1.-p[1]/viewport[1]*2.,r:0.2,g:0.9,b:1.,a:1.,u:0.5,v:0.5};
    let mut out=Vec::with_capacity(quads.len()*6);
    for q in quads {let (p0,p1,p2,p3)=(point(q[0]),point(q[1]),point(q[2]),point(q[3]));out.extend([p0,p1,p2,p0,p2,p3]);}
    out
}
#[cfg(surface)]
fn copy_notice(failed:bool,message:&str){
    if let Ok(message)=std::ffi::CString::new(message){unsafe{host_copy_notice(i32::from(failed),message.as_ptr())};}
}

// A future input widget owns both parts of the *same* selected-field session.
// Neither component writes the project, publishes a GPU, or proves input live.
#[cfg(surface)]
#[allow(dead_code)]
struct ProjectInspectorSession {
    edit:native_window_rig_demo::inspector_edit::InspectorEdit,
    picker:native_window_rig_demo::parameter_picker::ProjectPicker,
}
#[cfg(surface)]
#[allow(dead_code)]
enum InspectorKeyResult {
    Ignored, Updated, Cancel,
    Confirmed(Option<native_window_rig_demo::parameter_picker::GuardedInspectorStage>),
}
#[cfg(surface)]
#[allow(dead_code)]
enum InspectorSearchResult {Ignored,Updated,ClosePopup,Confirmed(Option<native_window_rig_demo::parameter_picker::GuardedInspectorStage>)}
/// Event-thread owner for one experimental inspector field. Rendering and
/// window hit testing remain separate; a host must classify popup focus before
/// calling blur. An unclassified transition never silently commits.
#[cfg(surface)]
#[allow(dead_code)]
struct InspectorController {owner:u32,session:Option<ProjectInspectorSession>}
#[cfg(surface)]
#[allow(dead_code)]
#[derive(Debug,PartialEq,Eq)]
enum InspectorDispatch {Ignored,Editing,Closed{published:bool}}
#[cfg(surface)]
#[allow(dead_code)]
impl InspectorController {
    fn begin(owner:u32,animation:&mut ProjectAnimation,field:native_window_rig_demo::project_properties::BindingField)->Result<Self,String>{
        if owner==0{return Err("invalid inspector window".into());}
        Ok(Self{owner,session:Some(animation.begin_inspector(field)?)})
    }
    // Publication may invalidate the catalog even if GPU staging fails. Start
    // a fresh guarded picker only when the exact authored source is unchanged;
    // retain the text buffer and its selection/undo history, never the stage.
    fn restore_after_failed_publish(&mut self,animation:&mut ProjectAnimation,replacement:Option<&str>){
        let saved=self.session.as_ref().and_then(|s|animation.editor_draft.as_ref().filter(|draft|s.edit.source_current(animation.playback.inspection(),draft,animation.project_revision,animation.playback.selected_id())).map(|_|(s.edit.field(),s.edit.text().clone())));
        self.session=None;
        if let Some((field,mut text))=saved {if let Ok(mut session)=animation.begin_inspector(field){
            if let Some(value)=replacement {text.select_all();text.commit(value);}
            let valid=session.picker.input_changed(text.text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).is_ok();
            if valid {*session.edit.text_mut()=text;self.session=Some(session);}
        }}
    }
    fn key(&mut self,event:&Event,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<InspectorDispatch,String>{
        if event.window_id!=self.owner || owner.id!=self.owner{return Ok(InspectorDispatch::Ignored);}
        let Some(session)=self.session.as_mut() else{return Ok(InspectorDispatch::Ignored);};
        let result=animation.inspector_key(session,event);
        let result=match result {Ok(value)=>value,Err(error)=>{
            // IME pending is retryable only while the source snapshot is still
            // valid. A stale picker must never survive merely because the user
            // happened to be composing when the selection or catalog changed.
            let current=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).is_ok() && animation.editor_draft.as_ref().is_some_and(|draft|session.edit.can_retry(animation.playback.inspection(),draft,animation.project_revision,animation.playback.selected_id()));
            if !current {self.session=None;} else if event.kind==25 && session.edit.text().composition().is_none() {
                let _=session.picker.input_changed(session.edit.text().text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch);
            }return Err(error);
        }};
        match result {
            InspectorKeyResult::Ignored=>Ok(InspectorDispatch::Ignored),InspectorKeyResult::Updated=>Ok(InspectorDispatch::Editing),
            InspectorKeyResult::Cancel=>{self.session=None;Ok(InspectorDispatch::Closed{published:false})},
            InspectorKeyResult::Confirmed(stage)=>{if let Some(stage)=stage {if let Err(error)=animation.publish_staged(&stage,owner,slot){self.restore_after_failed_publish(animation,None);return Err(error);}self.session=None;Ok(InspectorDispatch::Closed{published:true})}else{self.session=None;Ok(InspectorDispatch::Closed{published:false})}},
        }
    }
    fn blur(&mut self,origin:native_window_rig_demo::parameter_picker::PickerBlur,destination:native_window_rig_demo::parameter_picker::PickerFocus,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<InspectorDispatch,String>{
        use native_window_rig_demo::parameter_picker::PickerFocus;
        if owner.id!=self.owner{return Ok(InspectorDispatch::Ignored);}
        let Some(session)=self.session.as_mut() else{return Ok(InspectorDispatch::Ignored);};
        if let Err(error)=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch) {self.session=None;return Err(error);}
        if destination==PickerFocus::Unknown{return Err("unknown inspector focus destination".into());}
        if destination==PickerFocus::Outside && session.edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        let stage=match animation.stage_inspector_blur(session,origin,destination){Ok(stage)=>stage,Err(error)=>{let current=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).is_ok() && animation.editor_draft.as_ref().is_some_and(|draft|session.edit.can_retry(animation.playback.inspection(),draft,animation.project_revision,animation.playback.selected_id()));if !current{self.session=None;}return Err(error);}};
        if destination!=PickerFocus::Outside{return Ok(InspectorDispatch::Editing);}
        if let Some(stage)=stage {if let Err(error)=animation.publish_staged(&stage,owner,slot){self.restore_after_failed_publish(animation,None);return Err(error);}self.session=None;Ok(InspectorDispatch::Closed{published:true})}else{self.session=None;Ok(InspectorDispatch::Closed{published:false})}
    }
    /// Dispatch a key to the popup search, never to the main scalar field.
    /// Search and field are closed only after a guarded choice is resolved.
    fn search_key(&mut self,event:&Event,search:&mut native_window_rig_demo::text::TextField,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<InspectorDispatch,String>{
        if event.window_id!=self.owner||owner.id!=self.owner{return Ok(InspectorDispatch::Ignored);}
        let Some(session)=self.session.as_mut() else{return Ok(InspectorDispatch::Ignored);};
        let selected=if event.kind==25 {session.picker.active(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).ok().and_then(|index|session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).ok().and_then(|items|items.get(index).map(|item|item.name.clone())))}else{None};
        let result=animation.inspector_search_key(session,search,event);
        let result=match result {Ok(value)=>value,Err(error)=>{
            let current=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).is_ok() && animation.editor_draft.as_ref().is_some_and(|draft|session.edit.can_retry(animation.playback.inspection(),draft,animation.project_revision,animation.playback.selected_id()));
            if !current {self.session=None;}else if event.kind==25 && search.composition().is_none() {
                let _=session.picker.show(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch);
                let _=session.picker.search_changed(search.text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch);
            }return Err(error);
        }};
        match result {
            InspectorSearchResult::Ignored=>Ok(InspectorDispatch::Ignored),InspectorSearchResult::Updated=>Ok(InspectorDispatch::Editing),
            InspectorSearchResult::ClosePopup=>{session.picker.close();search.blur();Ok(InspectorDispatch::Editing)},
            InspectorSearchResult::Confirmed(stage)=>{if let Some(stage)=stage {if let Err(error)=animation.publish_staged(&stage,owner,slot){self.restore_after_failed_publish(animation,selected.as_deref());search.blur();return Err(error);}self.session=None;search.blur();Ok(InspectorDispatch::Closed{published:true})}else{self.session=None;search.blur();Ok(InspectorDispatch::Closed{published:false})}},
        }
    }
    fn category(&mut self,index:usize,search:&native_window_rig_demo::text::TextField,animation:&mut ProjectAnimation,owner:&WindowView)->Result<InspectorDispatch,String>{
        use native_window_rig_demo::parameter_search::Category;
        if owner.id!=self.owner{return Ok(InspectorDispatch::Ignored);}
        let category=match index {0=>None,1=>Some(Category::Modules),2=>Some(Category::Locals),3=>Some(Category::Globals),_=>return Err("invalid inspector category".into())};
        let Some(session)=self.session.as_mut() else{return Ok(InspectorDispatch::Ignored);};
        if let Err(error)=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch){self.session=None;return Err(error);}
        if search.composition().is_some(){return Err("inspector composition pending".into());}
        let result=session.picker.set_category(category,animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch);
        if let Err(error)=result {self.session=None;return Err(error);}Ok(InspectorDispatch::Editing)
    }
    /// Resolve a confirmed pointer choice; caller must first verify capture,
    /// current geometry and the window-local choice index. Stale catalog and
    /// selection are checked again while staging and immediately at publish.
    fn choose(&mut self,index:usize,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<InspectorDispatch,String>{
        if owner.id!=self.owner{return Ok(InspectorDispatch::Ignored);}
        let Some(session)=self.session.as_mut() else{return Ok(InspectorDispatch::Ignored);};
        let selected=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).ok().and_then(|items|items.get(index).map(|item|item.name.clone()));
        let result=animation.stage_inspector_choice(session,index);
        let stage=match result {Ok(stage)=>stage,Err(error)=>{
            let current=session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).is_ok() && animation.editor_draft.as_ref().is_some_and(|draft|session.edit.can_retry(animation.playback.inspection(),draft,animation.project_revision,animation.playback.selected_id()));
            if !current {self.session=None;}else if session.edit.text().composition().is_none() {
                let _=session.picker.input_changed(session.edit.text().text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch);
            }return Err(error);
        }};
        if let Some(stage)=stage {if let Err(error)=animation.publish_staged(&stage,owner,slot){self.restore_after_failed_publish(animation,selected.as_deref());return Err(error);}self.session=None;Ok(InspectorDispatch::Closed{published:true})}else{self.session=None;Ok(InspectorDispatch::Closed{published:false})}
    }
    fn cancel(&mut self){self.session=None;}
}
/// Build a consistent paint/hit-test snapshot from the currently selected
/// project's exact values and the guarded picker. This does not draw or route
/// events; the caller must keep geometry and generation paired for a frame.
#[cfg(surface)]
#[allow(dead_code)]
struct InspectorViewFrame {layout:native_ui_core::inspector_interaction::InspectorLayout,paint:native_ui_core::inspector_paint::Frame,omitted_modules:Vec<String>}
#[cfg(surface)]
#[allow(dead_code)]
fn inspector_view_frame(animation:&ProjectAnimation,viewport:Rect,window:Rect,grid_scroll:f32,popup_scroll:usize,active:Option<(native_ui_core::inspector_grid::BaseField,&ProjectInspectorSession)>,popup:bool,category:usize,search:&str)->Result<InspectorViewFrame,String>{
    use native_ui_core::inspector_grid::BaseField as F;
    use native_window_rig_demo::project_properties::BindingField as B;
    let selected=animation.playback.selected_id().ok_or("no selected object")?;
    let mut values=native_window_rig_demo::project_properties::inspector_base_snapshot(animation.playback.inspection().raw(),selected)?;
    let mut choices=Vec::new();let mut selected_choice=None;let mut omitted_modules=Vec::new();
    if let Some((field,session))=active {
        let binding=match field {F::X=>B::X,F::Y=>B::Y,F::Rotation=>B::Rotation,F::SizeX=>B::SizeX,F::SizeY=>B::SizeY,F::Layer=>B::Layer,F::SkewX=>B::SkewX,F::SkewY=>B::SkewY,F::Opacity=>B::Opacity};
        if binding!=session.edit.field(){return Err("inspector frame field mismatch".into());}
        let index=F::ALL.iter().position(|f|*f==field).ok_or("unknown inspector field")?;
        values[index]=Some(session.edit.text().display());
        let found=session.picker.choices(animation.playback.inspection(),animation.project_revision,Some(selected),&animation.catalog_epoch)?;
        choices=found;
        if !choices.is_empty(){selected_choice=Some(session.picker.active(animation.playback.inspection(),animation.project_revision,Some(selected),&animation.catalog_epoch)?);}
        omitted_modules=session.picker.omitted_modules().to_vec();
    } else if popup {return Err("popup without inspector session".into());}
    let popup_input=if popup {active.map(|(field,_)|(field,choices.len(),popup_scroll))}else{None};
    let display:Vec<&str>=values.iter().map(|v|v.as_deref().unwrap_or("—")).collect();
    let values:[&str;9]=display.try_into().map_err(|_|"invalid inspector values")?;
    // Use the same logical text width as the hit/paint plan. A failed font
    // measurement keeps the old bounded layout instead of publishing a bad
    // or partially updated geometry.
    let viewport_width=viewport.intersect(window).ok_or("invalid inspector viewport")?.width;
    let text_width=((viewport_width.max(300.)-18.)/3.-32.).max(1.);
    let mut heights=[26f32;3];
    for (i,value) in values.iter().enumerate(){
        if let Ok(wrapped)=native_window_rig_demo::wrapped_text::WrappedText::new(value,text_width,inspector_coordinator::measure_text){
            heights[i/3]=heights[i/3].max((8.+wrapped.lines.len() as f32*18.).min(512.));
        }
    }
    let popup_width=(window.width-16.).min(320f32.max(text_width+32.));
    let search_width=(popup_width-16.).max(1.);
    let search_height=native_window_rig_demo::wrapped_text::WrappedText::new(search,search_width,inspector_coordinator::measure_text).map(|wrapped|(8.+wrapped.lines.len() as f32*18.).clamp(26.,128.)).unwrap_or(26.);
    let layout=native_ui_core::inspector_interaction::InspectorLayout::with_text_heights(viewport,window,grid_scroll,12.,popup_input,heights,search_height).ok_or("invalid inspector layout")?;
    let names:Vec<&str>=choices.iter().map(|item|item.name.as_str()).collect();
    let mut paint=native_ui_core::inspector_paint::frame(window,&layout,values,active.map(|(field,_)|field),&names,selected_choice,category,search).map_err(|e|format!("inspector paint: {e:?}"))?;
    // Render inactive fields from their first visual line; the active field
    // receives caret-aware scrolling from the coordinator instead.
    for (i,cell) in layout.grid.cells.iter().enumerate(){
        if active.is_some_and(|(field,_)|field==cell.field){continue;}let Some(visible)=cell.visible_input else{continue;};
        if let Ok(Some(plan))=inspector_text_edit::wrapped_plan(values[i],0,(0,0),cell.input,visible,24.,18.,inspector_coordinator::measure_text){
            let origin=[cell.input.x+4.,cell.input.y+4.];if let Some(index)=paint.base_text.iter().position(|s|s.origin==origin&&s.text==values[i]){paint.base_text.splice(index..=index,plan.spans);}
        }
    }
    Ok(InspectorViewFrame{layout,paint,omitted_modules})
}
/// Pointer bridge kept off the live event loop until focus/IME and popup
/// search are wired together. Generation must change on any layout, selection,
/// catalog or focus change; stale releases never open an editor or choose.
#[cfg(surface)]
#[allow(dead_code)]
struct InspectorPointerBridge {
    owner:u32,capture:native_ui_core::inspector_interaction::PointerCapture,
    session:Option<(native_ui_core::inspector_grid::BaseField,InspectorController)>,
    pressed_source:Option<(u64,String)>,
}
#[cfg(surface)]
#[allow(dead_code)]
#[derive(Debug,PartialEq,Eq)]
enum InspectorPointerResult {Ignored,Pressed,Editing,Closed{published:bool},NeedsFocus(native_ui_core::inspector_interaction::Target)}
#[cfg(surface)]
#[allow(dead_code)]
impl InspectorPointerBridge {
    fn new(owner:u32)->Result<Self,&'static str>{if owner==0{return Err("invalid inspector window");}Ok(Self{owner,capture:Default::default(),session:None,pressed_source:None})}
    fn cancel(&mut self){self.capture.cancel();self.pressed_source=None;self.session=None;}
    fn pointer(&mut self,event:&Event,generation:u64,layout:&native_ui_core::inspector_interaction::InspectorLayout,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<InspectorPointerResult,String>{
        use native_ui_core::{inspector_grid::BaseField as F,inspector_interaction::Target};
        use native_window_rig_demo::project_properties::BindingField as B;
        if event.window_id!=self.owner||owner.id!=self.owner{return Ok(InspectorPointerResult::Ignored);}
        if matches!(event.kind,1|2|6|7){self.cancel();return Ok(InspectorPointerResult::Ignored);}
        if event.kind==3 {
            let Some(id)=animation.playback.selected_id() else {self.capture.cancel();self.pressed_source=None;return Ok(InspectorPointerResult::Ignored);};
            self.pressed_source=Some((animation.project_revision,id.to_owned()));
            self.capture.down(generation,layout,event.x as f32,event.y as f32);return Ok(InspectorPointerResult::Pressed);
        }
        if event.kind!=5{return Ok(InspectorPointerResult::Ignored);}
        let source=self.pressed_source.take();
        let hit=self.capture.up(generation,layout,event.x as f32,event.y as f32);
        let current=source.as_ref().is_some_and(|(rev,id)|*rev==animation.project_revision&&animation.playback.selected_id()==Some(id.as_str()));
        let Some(hit)=hit.filter(|_|current) else{return Ok(InspectorPointerResult::Ignored);};
        match hit {
            Target::Field(field)|Target::Toggle(field)=>{
                if let Some((active,_))=&self.session {return if *active==field {Ok(InspectorPointerResult::Editing)}else{Ok(InspectorPointerResult::NeedsFocus(hit))};}
                let field_kind=match field {F::X=>B::X,F::Y=>B::Y,F::Rotation=>B::Rotation,F::SizeX=>B::SizeX,F::SizeY=>B::SizeY,F::Layer=>B::Layer,F::SkewX=>B::SkewX,F::SkewY=>B::SkewY,F::Opacity=>B::Opacity};
                self.session=Some((field,InspectorController::begin(self.owner,animation,field_kind)?));Ok(InspectorPointerResult::Editing)
            },
            Target::Choice(index)=>{
                let Some((_,controller))=self.session.as_mut() else{return Ok(InspectorPointerResult::Ignored);};
                let result=controller.choose(index,animation,owner,slot);
                let closed=controller.session.is_none();if closed{self.session=None;}
                match result? {InspectorDispatch::Closed{published}=>Ok(InspectorPointerResult::Closed{published}),InspectorDispatch::Editing=>Ok(InspectorPointerResult::Editing),InspectorDispatch::Ignored=>Ok(InspectorPointerResult::Ignored)}
            },
            _=>Ok(InspectorPointerResult::NeedsFocus(hit)),
        }
    }
}
#[cfg(surface)]
impl ProjectAnimation {
    /// Translate a focused field's already-dispatched SDL key/text event into
    /// the WebView ParamPicker behavior. This only prepares a guarded change;
    /// no host routing, draw, GPU commit or project write happens here.
    #[allow(dead_code)]
    fn inspector_key(&mut self,session:&mut ProjectInspectorSession,e:&Event)->Result<InspectorKeyResult,String>{
        use InspectorKeyResult::*;
        if !matches!(e.kind,10..=15|25..=33){return Ok(Ignored);}
        // Check ownership/catalog before mutating the edit buffer, including
        // ABA selection changes. A caller discards this session on error.
        session.picker.choices(self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;
        match e.kind {
            25=>return self.stage_inspector_enter(session).map(Confirmed),
            26=>return Ok(Cancel),
            30|31=>{
                if session.edit.text().composition().is_some(){return Ok(Updated);}
                session.picker.arrow(e.kind==31,self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;
            },
            10|11=>{
                let end=e.text.iter().position(|&b|b==0).unwrap_or(e.text.len());
                let value=std::str::from_utf8(&e.text[..end]).map_err(|_|"invalid SDL text")?;
                if e.kind==10{session.edit.text_mut().commit(value);}else{session.edit.text_mut().preedit(value,e.start,e.length);}
                if e.kind==10 {session.picker.input_changed(session.edit.text().text(),self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;}
            },
            12=>session.edit.text_mut().left(e.shift!=0),13=>session.edit.text_mut().right(e.shift!=0),
            14|15=>{
                if e.kind==14{session.edit.text_mut().backspace();}else{session.edit.text_mut().delete();}
                session.picker.input_changed(session.edit.text().text(),self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;
            },
            27=>session.edit.text_mut().home(e.shift!=0),28=>session.edit.text_mut().end(e.shift!=0),29=>session.edit.text_mut().select_all(),
            32|33=>{let before=session.edit.text().clone();let changed=if e.kind==32{session.edit.text_mut().undo()}else{session.edit.text_mut().redo()};
                if changed {if let Err(error)=session.picker.input_changed(session.edit.text().text(),self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch){*session.edit.text_mut()=before;return Err(error);}}},_=>{}
        }
        Ok(Updated)
    }
    /// Search focus has its own IME buffer. Search edits never change the
    /// scalar field; invalid/oversized queries restore the prior buffer.
    /// The caller owns popup focus and must stop SDL text input when it closes.
    #[allow(dead_code)]
    fn inspector_search_key(&mut self,session:&mut ProjectInspectorSession,search:&mut native_window_rig_demo::text::TextField,e:&Event)->Result<InspectorSearchResult,String>{
        use InspectorSearchResult::*;
        if !matches!(e.kind,10..=15|25..=33){return Ok(Ignored);}
        session.picker.choices(self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;
        if !search.focused(){return Err("inspector search is not focused".into());}
        if e.kind==26 {if search.composition().is_some(){return Err("inspector composition pending".into());}return Ok(ClosePopup);}
        if e.kind==25 {
            if search.composition().is_some(){return Err("inspector composition pending".into());}
            if session.picker.choices(self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?.is_empty(){return Ok(Updated);}
            let draft=self.editor_draft.as_ref().ok_or("missing editor draft")?;
            let stage=session.picker.stage_search_enter(&mut session.edit,self.playback.inspection(),draft,self.project_revision,self.playback.selected_id(),&self.catalog_epoch,Some(&self.project_path))?;
            return Ok(Confirmed(stage));
        }
        if matches!(e.kind,30|31) {if search.composition().is_none(){session.picker.search_arrow(e.kind==31,self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;}return Ok(Updated);}
        let before=search.clone();
        match e.kind {
            10|11=>{let end=e.text.iter().position(|&b|b==0).unwrap_or(e.text.len());let value=std::str::from_utf8(&e.text[..end]).map_err(|_|"invalid SDL text")?;
                if e.kind==10{search.commit(value);}else{search.preedit(value,e.start,e.length);}},
            12=>search.left(e.shift!=0),13=>search.right(e.shift!=0),14=>search.backspace(),15=>search.delete(),
            27=>search.home(e.shift!=0),28=>search.end(e.shift!=0),29=>search.select_all(),32=>{search.undo();},33=>{search.redo();},_=>{}
        }
        if matches!(e.kind,10|14|15|32|33) {
            if let Err(error)=session.picker.search_changed(search.text(),self.playback.inspection(),self.project_revision,self.playback.selected_id(),&self.catalog_epoch){*search=before;return Err(error);}
        }
        Ok(Updated)
    }
    /// Open from the actual selected project object, not the rounded property
    /// summary or a fixture. Draft creation is lazy and never touches disk.
    /// The host must still route lifecycle/IME, show incomplete-catalog warnings,
    /// and coordinate CPU/GPU/history before any edit is published.
    #[allow(dead_code)]
    /// Reset clears selection as well as visibility. Invalidate outstanding
    /// picker snapshots even if the user later selects the same object again.
    fn reset_preview(&mut self){self.catalog_epoch.invalidate();self.playback.preview_visibility().reset();}
    /// Same overwrite as Ctrl+S, without the confirmation. Called only when the
    /// autosave schedule is due and the draft differs from the opened project.
    #[cfg(surface)]
    fn autosave_attempt(&self)->Result<(),String> {
        let plan=self.prepare_copy()?;
        let draft=self.editor_draft.as_ref().ok_or_else(||"Черновик больше недоступен".to_owned())?;
        plan.overwrite_source(self.playback.inspection(),draft,self.project_revision).map_err(copy_error_text)
    }
    /// Preparation is read-only; the plan must be rechecked after any dialog.
    fn prepare_copy(&self)->Result<native_window_rig_demo::draft_copy_session::CopyPlan,String>{
        // Saving the authored draft does not advance playback or touch GPU.
        // A stopped/failed animation should not strand already accepted edits.
        let origin=self.copy_origin.as_ref().ok_or("Сначала измените параметр инспектора")?;
        let draft=self.editor_draft.as_ref().ok_or("Нет черновика инспектора")?;
        origin.prepare(self.playback.inspection(),draft,self.project_revision).map_err(copy_error_text)
    }
    fn prepare_native_copy(&self)->Result<native_window_rig_demo::draft_copy_session::CopyPlan,String>{
        // Saving the authored draft does not advance playback or touch GPU.
        // A stopped/failed animation should not strand already accepted edits.
        let origin=self.copy_origin.as_ref().ok_or("Сначала измените параметр инспектора")?;
        let draft=self.editor_draft.as_ref().ok_or("Нет черновика инспектора")?;
        origin.prepare_native(self.playback.inspection(),draft,self.project_revision).map_err(|error|{
            let resources=matches!(&error,native_window_rig_demo::draft_copy_session::CopyError::Snapshot(_)|native_window_rig_demo::draft_copy_session::CopyError::Path(_));
            let message=copy_error_text(error);
            if resources {format!("{message}\n\nОткрытый проект (источник ресурсов):\n{}",self.project_path.display())}else{message}
        })
    }
    fn begin_inspector(&mut self,field:native_window_rig_demo::project_properties::BindingField)->Result<ProjectInspectorSession,String>{
        use native_window_rig_demo::{inspector_edit::InspectorEdit,parameter_picker::ProjectPicker,project_properties::Draft};
        if !self.running||self.failed{return Err("project animation is not available".into());}
        let id=self.playback.selected_id().ok_or("no selected object")?.to_owned();
        if self.editor_draft.is_none(){
            let draft=Draft::new(self.playback.inspection().raw())?;
            let origin=native_window_rig_demo::draft_copy_session::CopyOrigin::new(&self.project_path,self.playback.inspection());
            let history=native_window_rig_demo::draft_selection_history::SelectionHistory::begin(&draft)?;
            self.editor_draft=Some(draft);self.copy_origin=Some(origin);self.selection_history=Some(history);
        }
        let draft=self.editor_draft.as_ref().ok_or("missing draft")?;
        let edit=InspectorEdit::begin_from_project(self.project_revision,self.playback.inspection(),draft,&id,field)?;
        let mut picker=ProjectPicker::begin(self.playback.inspection(),self.project_revision,&id,&self.catalog_epoch)?;
        picker.show(self.playback.inspection(),self.project_revision,Some(&id),&self.catalog_epoch)?;
        Ok(ProjectInspectorSession{edit,picker})
    }
    /// Resolve Enter through the same snapshot that opened the picker. The
    /// returned stage is isolated; it has not changed the displayed project.
    #[allow(dead_code)]
    fn stage_inspector_enter(&mut self,session:&mut ProjectInspectorSession)->Result<Option<native_window_rig_demo::parameter_picker::GuardedInspectorStage>,String>{
        let draft=self.editor_draft.as_ref().ok_or("missing editor draft")?;
        let now_ms=u64::try_from(self.started.elapsed().as_millis()).map_err(|_|"history clock exhausted")?;
        session.picker.stage_guarded_enter_at(&mut session.edit,self.playback.inspection(),draft,self.project_revision,self.playback.selected_id(),&self.catalog_epoch,Some(&self.project_path),now_ms)
    }
    /// Resolve a popup click using the same guarded session and history clock
    /// as Enter. This does not dispatch events or publish the candidate.
    #[allow(dead_code)]
    fn stage_inspector_choice(&mut self,session:&mut ProjectInspectorSession,index:usize)->Result<Option<native_window_rig_demo::parameter_picker::GuardedInspectorStage>,String>{
        let draft=self.editor_draft.as_ref().ok_or("missing editor draft")?;
        let now_ms=u64::try_from(self.started.elapsed().as_millis()).map_err(|_|"history clock exhausted")?;
        session.picker.stage_guarded_choice_at(index,&mut session.edit,self.playback.inspection(),draft,self.project_revision,self.playback.selected_id(),&self.catalog_epoch,Some(&self.project_path),now_ms)
    }
    /// The host must determine focus ownership from actual UI events. Unknown
    /// destinations fail closed; internal transitions retain the session.
    #[allow(dead_code)]
    fn stage_inspector_blur(&mut self,session:&mut ProjectInspectorSession,origin:native_window_rig_demo::parameter_picker::PickerBlur,destination:native_window_rig_demo::parameter_picker::PickerFocus)->Result<Option<native_window_rig_demo::parameter_picker::GuardedInspectorStage>,String>{
        let draft=self.editor_draft.as_ref().ok_or("missing editor draft")?;
        let now_ms=u64::try_from(self.started.elapsed().as_millis()).map_err(|_|"history clock exhausted")?;
        session.picker.stage_guarded_focus_blur_at(origin,destination,&mut session.edit,self.playback.inspection(),draft,self.project_revision,self.playback.selected_id(),&self.catalog_epoch,Some(&self.project_path),now_ms)
    }
    /// Prepare undo or redo from the current draft. WebView's history also
    /// uses shared-snapshot memory accounting and supports multi-selection;
    /// native accounting is conservative and selection is single-object only,
    /// so this is not bound to input commands.
    #[allow(dead_code)]
    fn stage_history(&self,undo:bool)->Result<Option<native_window_rig_demo::draft_scene_stage::StagedDraft>,String>{
        use native_window_rig_demo::draft_scene_stage::{prepare_action,DraftAction};
        if !self.running||self.failed{return Err("project animation is not available".into());}
        let Some(draft)=self.editor_draft.as_ref() else{return Ok(None)};
        prepare_action(self.project_revision,self.playback.inspection(),draft,if undo{DraftAction::Undo}else{DraftAction::Redo},Some(&self.project_path))
    }
    /// Synchronous event-thread publication for a previously staged inspector
    /// change. Opt-in experimental UI only. No event dispatch or window mutation may
    /// occur here; the caller must pass the actual PROJECT_STATIC slot and mark
    /// all windows dirty after success. Async GPU errors/device loss remain
    /// unhandled and this function must not be exposed as production-ready.
    #[allow(dead_code)]
    fn publish_staged(&mut self,guarded:&native_window_rig_demo::parameter_picker::GuardedInspectorStage,owner:&WindowView,static_slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<(),String>{
        let stage=guarded.checked(self.editor_draft.as_ref().ok_or("missing editor draft")?,self.project_revision,self.playback.selected_id(),&self.catalog_epoch)?;
        self.publish_prechecked(stage,owner,static_slot)
    }
    /// Only history transitions may enter this path without the inspector's
    /// selection/catalog guard. It remains an experimental event-thread API.
    #[allow(dead_code)]
    fn publish_history(&mut self,stage:&native_window_rig_demo::draft_scene_stage::StagedDraft,owner:&WindowView,static_slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<(),String>{
        if !matches!(stage.operation(),native_window_rig_demo::draft_scene_stage::HistoryOperation::Undo|native_window_rig_demo::draft_scene_stage::HistoryOperation::Redo){return Err("expected undo or redo".into());}
        self.publish_prechecked(stage,owner,static_slot)
    }
    /// Shared input sampling for ordinary and speculative frames. Consuming
    /// wheel/UDP input is irreversible; callers must never call this twice for
    /// one frame or claim failed staging restored the external input streams.
    fn sample_frame_inputs(&mut self,owner:Option<MouseWindow>,elapsed:f64)->Result<(),String>{
        if let Some(mouse)=&mut self.mouse {mouse.update(owner.ok_or("Главное окно отсутствует")?,&mut self.playback)?;}
        if let Some(microphone)=&self.microphone {let samples=microphone.snapshot()?;let sample_rate=unsafe{host_audio_rate()};if sample_rate<=0{return Err("Микрофон: неверная частота дискретизации".into());}self.playback.sample_microphone(&samples,elapsed,sample_rate as f64)?;}
        for (index,tracker) in self.trackers.iter_mut().enumerate() {tracker.poll(elapsed,|packet|self.playback.ingest_vtube(index,packet,elapsed).is_ok())?;}
        Ok(())
    }
    fn publish_prechecked(&mut self,stage:&native_window_rig_demo::draft_scene_stage::StagedDraft,owner:&WindowView,static_slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<(),String>{
        use native_window_rig_demo::{draft_gpu_transaction::HistoryBoundEdit,twitch_worker::WorkerEvent};
        use std::sync::mpsc::TryRecvError;
        if !self.running||self.failed{return Err("project animation is not available".into());}
        for source in stage.scene().added_mouse_inputs()?{
            if self.mouse.is_none() || !self.playback.provides_mouse_input(&source){return Err("mouse binding source is not active or is ambiguous".into());}
        }
        let (revision,scene)=static_slot.as_ref().ok_or("project scene is unavailable")?;
        if *revision!=self.project_revision || !std::rc::Rc::ptr_eq(scene,self.playback.scene_owner()){return Err("stale host project scene".into());}
        let now=self.started.elapsed().as_secs_f64();
        // Poll exactly as for an ordinary frame, before taking the host epoch
        // snapshot. These live inputs may advance even if later staging fails;
        // this is not a rollback of OS/network input. The caller supplies the
        // same main window used by the normal tick, on the event thread.
        self.host_epoch.invalidate();
        self.sample_frame_inputs(Some(publication_mouse_window(owner)),now)?;
        // Serialize worker notifications and shutdown. Drain all events already
        // queued before the snapshot; producer waits until commit/abort.
        let frozen=self.twitch.as_ref().map(|worker|worker.freeze_queue());
        let mut disconnected=None;
        if let Some(worker)=self.twitch.as_ref(){loop {match worker.try_recv(){
            Ok(WorkerEvent::Notification(packet))=>if let Err(error)=self.playback.ingest_twitch_bytes(0,&packet,now){disconnected=Some(error);break;},
            Ok(WorkerEvent::Error(error))=>{disconnected=Some(error);break;},
            Ok(WorkerEvent::AuthorizationCode(_)|WorkerEvent::Live)=>{disconnected=Some("unexpected Twitch worker state".into());break;},
            Err(TryRecvError::Empty)=>break,Err(TryRecvError::Disconnected)=>{disconnected=Some("Twitch worker disconnected".into());break;},
        }}}
        if let Some(error)=disconnected {drop(frozen);self.playback.disconnect_twitch();self.twitch.take();return Err(error);}
        let draft=self.editor_draft.as_mut().ok_or("missing editor draft")?;
        let history=self.selection_history.as_ref().ok_or("missing selection history")?;
        let selection_plan=history.prepare(draft,stage,self.project_revision,self.playback.selected_id(),&self.host_epoch)?;
        let (next_history,target_selection)=selection_plan.checked(history,draft,stage,self.project_revision,self.playback.selected_id(),&self.host_epoch)?;
        let next_frame=self.revision.checked_add(1).ok_or("project frame revision exhausted")?;
        // Reserve even on failure: a scene revision is never reused.
        let next_revision=PROJECT_REVISION.with(|r|{let n=r.get().checked_add(1).ok_or("project revision exhausted")?;r.set(n);Ok::<_,String>(n)})?;
        self.catalog_epoch.invalidate();
        let edit=HistoryBoundEdit::begin(stage,draft,self.project_revision,&self.host_epoch,&mut self.playback)?.with_selection(target_selection.as_deref());
        let candidate=edit.prepare(draft,&self.host_epoch,&self.playback,now,Default::default())?;
        let mut gpu=gpu_host_stager::SdlGpuStager;
        let pending=candidate.stage_gpu(draft,&self.playback,&self.host_epoch,next_revision,next_frame,&mut gpu)?;
        let next_scene=pending.candidate().gpu().scene_owner();
        // SAFETY: caller is on the event thread; the Twitch queue gate remains
        // held, there is no dispatch/re-entry, and SDL validates every surface.
        // The payload is installed below before control can return to drawing.
        let published=unsafe{pending.publish(draft,&mut self.playback,self.project_revision,&self.host_epoch)}?;
        self.frame=published.frame;self.published_gpu=Some(published.payload);self.window_gpu=None;self.window_masks=None;self.selection_history=Some(next_history);
        self.revision=next_frame;self.project_revision=next_revision;*static_slot=Some((next_revision,next_scene));
        drop(frozen);Ok(())
    }
}
#[cfg(surface)]
#[derive(Clone,Copy)]
struct MouseWindow {id:u32,width:i32,height:i32,scene:Option<Rect>}
#[cfg(surface)]
fn mouse_window(window:&WindowView)->MouseWindow {let (layout,_)=window.view.layout();MouseWindow{id:window.id,width:window.view.width,height:window.view.height,scene:layout.clip(2)}}
#[cfg(surface)]
thread_local! {static PRIMARY_MOUSE_WINDOW:std::cell::Cell<Option<MouseWindow>>=const {std::cell::Cell::new(None)};}
#[cfg(surface)]
fn publication_mouse_window(owner:&WindowView)->MouseWindow {PRIMARY_MOUSE_WINDOW.with(|primary|primary.get().unwrap_or_else(||mouse_window(owner)))}
#[cfg(surface)]
thread_local! {
    static PROJECT_ANIMATION:std::cell::RefCell<Option<ProjectAnimation>>=const {std::cell::RefCell::new(None)};
    // Runtime-only control selection; project open/close resets it. It never
    // modifies authored module configuration or project/history state.
    static MANUAL_SELECTION:std::cell::RefCell<Option<String>>=const {std::cell::RefCell::new(None)};
    // A staged animation is never displayed until its Twitch worker is Live.
    static PROJECT_PENDING:std::cell::RefCell<Option<ProjectAnimation>>=const {std::cell::RefCell::new(None)};
    static PROJECT_ANIMATION_ERROR:std::cell::RefCell<Option<String>>=const {std::cell::RefCell::new(None)};
    static PROJECT_STATUS:std::cell::RefCell<String>=const {std::cell::RefCell::new(String::new())};
    static PROJECT_DIAGNOSTIC_NOTICE:std::cell::RefCell<Option<String>>=const {std::cell::RefCell::new(None)};
    static PROJECT_INFO_NOTICE:std::cell::RefCell<Option<String>>=const {std::cell::RefCell::new(None)};
}
#[cfg(surface)]
thread_local! {
    static PROJECT_STATIC:std::cell::RefCell<Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>>=const {std::cell::RefCell::new(None)};
    static PROJECT_REVISION:std::cell::Cell<u64>=const {std::cell::Cell::new(0)};
}
#[cfg(surface)]
impl ProjectAnimation {
    /// Forget all borrowed arrays before releasing either owner. The legacy
    /// scene will be rebuilt on the next draw without dropping the draft.
    fn disable_window_masks(&mut self,reason:&str){
        unsafe{host_forget_project_gpu()};self.window_gpu=None;self.window_masks=None;self.window_masks_failed=true;
        let message=if self.playback.scene_owner().requires_window_masks||self.playback.scene_owner().requires_media {"Сцена скрыта, чтобы не показать неполный кадр."}else{"Продолжается обычный ограниченный просмотр."};
        set_project_status(format!("Экспериментальные маски отключены: {reason}. {message}"));
    }
    /// Experimental opt-in event-thread path. All windows participate, even
    /// hidden ones; scene owners remain alive until the replacement succeeds.
    fn publish_window_masks(&mut self,windows:&mut [WindowView])->Result<(),String>{
        self.publish_window_masks_at(windows,self.started.elapsed().as_secs_f64()*1000.)
    }
    fn publish_window_masks_at(&mut self,windows:&mut [WindowView],elapsed_ms:f64)->Result<(),String>{
        use native_window_rig_demo::{fixture_preview::{self,Panel},window_playback::{PendingWindowGpu,PendingWindowMediaGpu,WindowPlaybackMasks,WindowViewSpec}};
        if windows.is_empty()||windows.len()>64{return Err("invalid project window count".into());}
        let scene=self.playback.scene_owner().clone();let mut ids=Vec::new();let mut views=Vec::new();
        for window in windows.iter_mut(){
            if unsafe{host_select(window.id)}==0{return Err("window disappeared".into());}
            let previous=(window.view.width,window.view.height);window.view.refresh_size();if previous!=(window.view.width,window.view.height){window.dirty=true;}
            let (layout,_)=window.view.layout();let bounds=layout.clip(2).filter(|b|b.width>0.&&b.height>0.).unwrap_or(rect(0.,0.,window.view.width.max(0) as f32,window.view.height.max(0) as f32));
            let panel=Panel{x:bounds.x,y:bounds.y,width:bounds.width,height:bounds.height};
            let scale=window.view.fixture_scale.get().or_else(||fixture_preview::initial_scale(&scene.geometry,panel)).unwrap_or(1.);
            if window.view.fixture_mode{window.view.fixture_scale.set(Some(scale));}
            views.push(WindowViewSpec::from_preview(window.id,window.view.width,window.view.height,&scene.geometry,panel,scale)?);ids.push(window.id);
        }
        if !self.window_masks.as_ref().is_some_and(|cache|cache.compatible(&self.playback,&ids)){self.window_masks=Some(WindowPlaybackMasks::new(&self.playback,&ids)?);}
        let cache=self.window_masks.as_mut().ok_or("window mask cache missing")?;
        if scene.requires_media!=self.media.is_some(){return Err("animated media scene/timeline mismatch".into());}
        if unsafe{host_prepare_project_windows()}==0{return Err("window GPU pipeline initialization failed".into());}
        // Project and GPU staging share a monotonic allocator to prevent ABA
        // with editor publication. Reserve even when later GPU staging fails.
        let revision=PROJECT_REVISION.with(|r|{let n=r.get().checked_add(1).ok_or("GPU revision exhausted")?;r.set(n);Ok::<_,String>(n)})?;
        let mut gpu=gpu_host_stager::SdlGpuStager;
        // No event dispatch, external callbacks or host re-entry between these
        // guards and commit. The returned owner is installed immediately.
        let payload=if let Some(media)=self.media.as_mut(){
            let batch=media.prepare(elapsed_ms)?;
            let pending=PendingWindowMediaGpu::prepare(cache,&self.playback,&self.frame,&views,media,batch,&self.host_epoch,revision,self.revision,&mut gpu)?;
            unsafe{pending.publish(cache,&self.playback,&self.frame,media,&self.host_epoch)}?
        }else{
            let candidate=cache.stage(&self.playback,&self.frame,&views)?;
            let pending=PendingWindowGpu::prepare(cache,&self.playback,&self.frame,candidate,&self.host_epoch,revision,self.revision,&mut gpu)?;
            unsafe{pending.publish(cache,&self.playback,&self.frame,&self.host_epoch)}?
        };
        self.window_gpu=Some(payload);self.published_gpu=None;
        Ok(())
    }
}
#[cfg(surface)]
fn prepare_project_gpu(revision:u64,project:&native_window_rig_demo::static_project::StaticProject)->Result<(),String>{
    // This legacy upload cannot represent per-window feather. Enforce the
    // invariant at the upload boundary as well as at the drawing call site.
    if project.requires_window_masks||project.requires_media{return Err("scene requires per-window media/mask publication".into());}
    let images:Vec<_>=project.images.iter().map(|image|ProjectImageInput{rgba:image.rgba.as_ptr(),width:image.width,height:image.height}).collect();
    let count=u32::try_from(images.len()).map_err(|_|"too many project images")?;
    let draw_count=u32::try_from(project.draws.len()).map_err(|_|"too many project draws")?;
    if unsafe{host_gpu_project(images.as_ptr(),count,revision,project.draws.as_ptr(),draw_count)}==0 {return Err("GPU не поддерживает размер или количество изображений проекта".into());}Ok(())
}
/// Decode with explicit opt-ins so animated resources cannot enter a legacy
/// path merely because the GIF flag was set without per-window publication.
#[cfg(surface)]
fn decode_project_scene(bytes:&[u8],path:Option<&std::path::Path>,masks:bool,gifs:bool)->Result<(std::rc::Rc<native_window_rig_demo::static_project::StaticProject>,Option<native_window_rig_demo::gif_bindings::GifBindings>,native_window_rig_demo::project_inspect::Inspection),String>{
    if masks&&gifs {
        let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes).map_err(|e|format!("project inspection: {e:?}"))?;
        let (scene,media)=native_window_rig_demo::gif_scene::compile_for_runtime(&inspection,path)?;Ok((scene,media,inspection))
    }else{
        let scene=if masks{native_window_rig_demo::static_project::from_bytes_at_with_window_masks(bytes,path)}else{native_window_rig_demo::static_project::from_bytes_at(bytes,path)}?;
        let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes).map_err(|e|format!("project inspection: {e:?}"))?;Ok((std::rc::Rc::new(scene),None,inspection))
    }
}
#[cfg(surface)]
struct FixtureAnimation {rig:native_window_rig_demo::fixture_motion::FixtureMotion,points:Vec<native_window_rig_demo::fixture_preview::Point>,revision:u64,running:bool}
#[cfg(surface)]
thread_local! {static FIXTURE_MOTION:std::cell::RefCell<Option<FixtureAnimation>>=const {std::cell::RefCell::new(None)};}
#[cfg(surface)]
struct FixtureCache {viewport:[f32;2],panel:native_window_rig_demo::fixture_preview::Panel,points:Vec<native_window_rig_demo::fixture_preview::Point>}
struct FieldCache {display:String,caret:usize,selection:(usize,usize),width:f32,visible_lines:usize,upstream:bool,plan:Option<native_window_rig_demo::ordinary_field::FieldLayout>}
fn field_measure(s:&str)->f32 {std::ffi::CString::new(s).ok().map(|s|unsafe{host_text_measure(s.as_ptr())}.max(0) as f32).unwrap_or(0.)}
struct View { ratio:f32, router:Router, width:i32, height:i32, text:std::rc::Rc<std::cell::RefCell<native_window_rig_demo::text::TextField>>,
    text_metrics:std::cell::RefCell<Option<FieldCache>>,
    tabs:Vec<u64>,active_tab:Option<u64>,hint:Option<usize>,text_dragging:bool,
    motions:std::collections::HashMap<u64,Motion>,ghosts:Vec<Ghost>,motion_start:Option<Instant>,
    #[cfg(surface)] pose_x:f32,
    #[cfg(surface)] fixture_mode:bool,
    #[cfg(surface)] fixture_cache:std::cell::RefCell<Option<FixtureCache>>,
    #[cfg(surface)] fixture_scale:std::cell::Cell<Option<f64>>,
    #[cfg(surface)] list_scroll:std::cell::Cell<usize>,
    #[cfg(surface)] manual_panel:bool,
    #[cfg(surface)] manual_scroll:std::cell::Cell<usize>,
    #[cfg(surface)] manual_press:Option<ManualPress>,
    #[cfg(surface)] list_press:Option<(native_ui_core::object_list::Hit,u64)>,
    #[cfg(surface)] canvas_press:Option<(i32,i32)>,
    #[cfg(surface)] inspector:std::cell::RefCell<Option<inspector_coordinator::InspectorCoordinator>>,
}
impl View {
    fn new(text:std::rc::Rc<std::cell::RefCell<native_window_rig_demo::text::TextField>>)->Self { Self{ratio:0.4,router:Router::default(),width:800,height:600,text,text_metrics:std::cell::RefCell::new(None),tabs:Vec::new(),active_tab:None,hint:None,text_dragging:false,motions:std::collections::HashMap::new(),ghosts:Vec::new(),motion_start:None,
        #[cfg(surface)] pose_x:0.,
        #[cfg(surface)] fixture_mode:false,
        #[cfg(surface)] fixture_cache:std::cell::RefCell::new(None),
        #[cfg(surface)] fixture_scale:std::cell::Cell::new(None),
        #[cfg(surface)] list_scroll:std::cell::Cell::new(0),
        #[cfg(surface)] manual_panel:false,
        #[cfg(surface)] manual_scroll:std::cell::Cell::new(0),
        #[cfg(surface)] manual_press:None,
        #[cfg(surface)] list_press:None,
        #[cfg(surface)] canvas_press:None,
        #[cfg(surface)] inspector:std::cell::RefCell::new(None),} }
    fn refresh_size(&mut self) { unsafe { host_size(&mut self.width,&mut self.height) } }
    fn field_width(&self)->f32 {(self.width.max(0) as f32*self.ratio-16.).floor().clamp(0.,4096.)}
    fn field_plan_for(&self,active:Option<u64>)->Option<native_window_rig_demo::ordinary_field::FieldLayout>{
        if active!=Some(101){return None;}let width=self.field_width();if width<=8.{return None;}
        let visible_lines=(((self.height.max(0) as f32-48.)/24.).floor() as usize).clamp(1,native_window_rig_demo::ordinary_field::MAX_VISIBLE_LINES);
        let text=self.text.borrow();let (display,caret,selection)=text.display_parts();let upstream=text.caret_upstream_for(width-8.);drop(text);
        let mut cache=self.text_metrics.borrow_mut();
        if !cache.as_ref().is_some_and(|c|c.display==display&&c.caret==caret&&c.selection==selection&&c.width==width&&c.visible_lines==visible_lines&&c.upstream==upstream){
            let first=cache.as_ref().filter(|c|c.width==width).and_then(|c|c.plan.as_ref()).map_or(0,|p|p.first_line);
            let plan=native_window_rig_demo::ordinary_field::FieldLayout::with_viewport(&display,caret,selection,upstream,width,first,visible_lines,field_measure).ok();
            *cache=Some(FieldCache{display,caret,selection,width,visible_lines,upstream,plan});
        }cache.as_ref().and_then(|c|c.plan.clone())
    }
    fn field_plan(&self)->Option<native_window_rig_demo::ordinary_field::FieldLayout>{self.field_plan_for(self.active_tab)}
    fn tab_y_for(&self,active:Option<u64>)->f32 {self.field_plan_for(active).map_or(48.,|p|16.+p.height)}
    fn tab_y(&self)->f32 {self.tab_y_for(self.active_tab)}
    /// Decorations are clipped to the same field/panel as text, including when
    /// a small or resized window exposes only part of the field.
    fn field_decorations(&self,layout:&Layout)->Vec<(Rect,[f32;4])>{
        if !self.text.borrow().focused(){return Vec::new();}let Some(plan)=self.field_plan() else{return Vec::new();};let Some(clip)=layout.clip(layout.len()-3) else{return Vec::new();};
        let mut out=Vec::new();for (b,color) in plan.selection.into_iter().map(|r|(r,[0.27,0.39,0.59,1.])).chain(std::iter::once((plan.caret,[0.96,0.96,0.96,1.]))) {
            let bounds=rect(8.+b[0],8.+b[1],b[2],b[3]);if let Some(visible)=bounds.intersect(clip){out.push((visible,color));}
        }out
    }
    fn tab_position(&self,id:u64,index:usize,now:Instant)->Point {
        let target=Point{x:8.+index as f32*64.,y:self.tab_y()};
        match (self.motion_start,self.motions.get(&id)) {
            (Some(start),Some(m))=>Motion{from:m.from,to:target}.sample(now.saturating_duration_since(start).as_secs_f32()/TAB_MOTION.as_secs_f32()),
            _=>target,
        }
    }
    fn reset_motion(&mut self) {self.motions.clear();self.ghosts.clear();self.motion_start=None;}
    fn layout(&self)->(Layout,Vec<Rect>) {
        let vp=rect(0.,0.,self.width.max(0) as f32,self.height.max(0) as f32);
        let nodes=vec![dock::Node{id:1,kind:dock::Kind::Split{axis:Axis::Horizontal,ratio:self.ratio,first:1,second:2}},
          dock::Node{id:2,kind:dock::Kind::Leaf},dock::Node{id:3,kind:dock::Kind::Leaf}];
        let bounds=dock::layout(vp,&nodes,0).unwrap();
        let divider=rect(bounds[1].width-4.,0.,8.,vp.height);
        let nodes=vec![node(1,None,vp,PointerBehavior::PassThrough),
          node(2,Some(0),bounds[1],PointerBehavior::Target),node(3,Some(0),bounds[2],PointerBehavior::Target),
          node(4,Some(0),divider,PointerBehavior::Target)];
        #[cfg(surface)]
        let nodes={let mut nodes=nodes;
            let right=bounds[2];
            let model=rect(right.x+right.width*0.5-20.+self.pose_x, right.height*0.5-20.,40.,40.);
            nodes.push(node(5,Some(2),model,PointerBehavior::PassThrough));nodes};
        let nodes={let mut nodes=nodes;
            let now=Instant::now();
            let progress=self.motion_start.map(|start|now.saturating_duration_since(start).as_secs_f32()/TAB_MOTION.as_secs_f32()).unwrap_or(1.);
            for ghost in &self.ghosts {
                let p=ghost.motion.sample(progress);
                nodes.push(node(ghost.id,Some(1),rect(p.x,p.y,60.,24.),PointerBehavior::PassThrough));
            }
            for (i,id) in self.tabs.iter().enumerate() {
                let p=self.tab_position(*id,i,now);
                nodes.push(node(*id,Some(1),rect(p.x,p.y,60.,24.),PointerBehavior::Target));
            }
            let hint_x=self.hint.map(|i|8.+i as f32*64.).unwrap_or(0.);
            let hint=if self.hint.is_some(){rect(hint_x-1.,self.tab_y(),3.,24.)}else{rect(0.,0.,0.,0.)};
            nodes.push(node(9,Some(1),hint,PointerBehavior::PassThrough));
            let plan=self.field_plan();let field=if self.active_tab==Some(101) {rect(8.,8.,self.field_width(),plan.as_ref().map_or(32.,|p|p.height))} else {rect(0.,0.,0.,0.)};let field_idx=nodes.len();
            nodes.push(node(6,Some(1),field,PointerBehavior::Target));
            // Keep the stable suffix used by tab routing; multi-row highlights
            // are painted from the same field plan outside this node list.
            nodes.push(node(7,Some(field_idx),rect(0.,0.,0.,0.),PointerBehavior::PassThrough));
            let caret=if self.text.borrow().focused() {plan.as_ref().map(|p|rect(field.x+p.caret[0],field.y+p.caret[1],p.caret[2],p.caret[3])).unwrap_or(rect(0.,0.,0.,0.))}else{rect(0.,0.,0.,0.)};
            nodes.push(node(8,Some(field_idx),caret,PointerBehavior::PassThrough));nodes};
        let layout=Layout::new(vp,nodes).unwrap();
        (layout,vec![bounds[1],bounds[2],divider])
    }
    fn text_cursor_at(&mut self,x:f32,y:f32,extend:bool) {
        let Some(plan)=self.field_plan() else{return;};let Some((mut line,x))=plan.pointer(x-8.,y-8.) else{return;};
        if extend && y<12. {line=plan.first_line.saturating_sub(1);}else if extend && y>=8.+plan.height-4. {line=(plan.first_line+plan.lines.len()).min(plan.layout.lines.len()-1);}
        self.text.borrow_mut().move_to_wrapped(line,x,extend,plan.content_width,field_measure);
    }
    fn event(&mut self,e:&Event)->bool {
        if e.kind==6 {self.text_dragging=false;self.router.cancel_all();if self.active_tab==Some(101){self.text.borrow_mut().blur();unsafe{host_text_focus(0)}};unsafe{host_capture(0)};return true;}
        if e.kind==2 {self.refresh_size();return true;}
        let mut changed=false;
        if e.kind==3 {
            let (layout,_)=self.layout();
            if matches!(layout.hit_test(e.x as f32,e.y as f32),Some(native_ui_core::Hit::Target(6))) {
                self.text.borrow_mut().focus();unsafe{host_text_focus(1)};
                if e.length>=2 {self.text_dragging=false;self.text.borrow_mut().select_all();unsafe{host_capture(0)};}
                else {self.text_cursor_at(e.x as f32,e.y as f32,false);self.text_dragging=true;unsafe{host_capture(1)};}
                return true;
            }
            if self.active_tab==Some(101) && self.text.borrow().focused(){self.text.borrow_mut().blur();unsafe{host_text_focus(0)};changed=true;}
        }
        if self.text_dragging && (e.kind==4 || e.kind==5) {
            self.text_cursor_at(e.x as f32,e.y as f32,true);
            if e.kind==5 {self.text_dragging=false;unsafe{host_capture(0)};}
            return true;
        }
        if matches!(e.kind,34|35|46) {
            if self.active_tab!=Some(101) || !self.text.borrow().focused(){return false;}
            let mut state=self.text.borrow_mut();
            if state.composition().is_some(){return true;}
            if e.kind==46 {
                // Cut: copy first; remove the selection only after the copy succeeds.
                let selected=state.selected_text().map(str::to_owned);
                if let Some(value)=selected {match std::ffi::CString::new(value) {
                    Ok(value)=>{if unsafe{host_clipboard_set(value.as_ptr())}==0{eprintln!("text: clipboard cut failed");}else{state.cut_selection();}}
                    Err(_)=>eprintln!("text: clipboard cut failed: text contains NUL"),
                }}
            } else if e.kind==34 {
                if let Some(value)=state.selected_text(){if let Ok(value)=std::ffi::CString::new(value){if unsafe{host_clipboard_set(value.as_ptr())}==0{eprintln!("text: clipboard copy failed");}}}
            } else {
                let mut data=vec![0u8;65537];let len=unsafe{host_clipboard_get(data.as_mut_ptr() as *mut i8,data.len() as i32)};
                if len<0 {eprintln!("text: clipboard unavailable or exceeds 65536 bytes");}
                else if let Ok(value)=std::str::from_utf8(&data[..len as usize]){state.commit(value);}
                else {eprintln!("text: clipboard is not UTF-8");}
            }
            return true;
        }
        if (10..=15).contains(&e.kind) || (27..=33).contains(&e.kind) {
            if self.active_tab!=Some(101) || !self.text.borrow().focused(){return false;}
            let mut text_state=self.text.borrow_mut();
            let end=e.text.iter().position(|&b|b==0).unwrap_or(e.text.len());
            match e.kind {
                10=>if let Ok(text)=std::str::from_utf8(&e.text[..end]){text_state.commit(text)},
                11=>if let Ok(text)=std::str::from_utf8(&e.text[..end]){text_state.preedit(text,e.start,e.length)},
                12=>text_state.left(e.shift!=0),13=>text_state.right(e.shift!=0),
                14=>text_state.backspace(),15=>text_state.delete(),
                27=>text_state.home(e.shift!=0),28=>text_state.end(e.shift!=0),
                30|31=>{let width=(self.field_width()-8.).max(0.);text_state.move_wrapped_vertical(e.kind==31,e.shift!=0,width,field_measure);},29=>text_state.select_all(),32=>{text_state.undo();},33=>{text_state.redo();},_=>{}
            }
            return true;
        }
        let input=match e.kind {
            3=>Input::Down{pointer:1,x:e.x as f32,y:e.y as f32},
            4=>Input::Move{pointer:1,x:e.x as f32,y:e.y as f32},
            5=>Input::Up{pointer:1,x:e.x as f32,y:e.y as f32}, _=>return false,
        };
        let (layout,_)=self.layout();
        if let Ok(Some(routed))=self.router.route(&layout,input) {
            if routed.kind==Kind::Down { unsafe {host_capture(1)}; }
            if routed.kind==Kind::Up { unsafe {host_capture(0)}; }
            if routed.target==4 && routed.kind==Kind::Move && self.width>0 {
                self.ratio=(e.x as f32/self.width as f32).clamp(0.,1.); return true;
            }
        }
        changed
    }
    #[cfg(not(surface))]
    fn draw(&self)->Result<bool,String> {
        if self.width<=0 || self.height<=0 {return Ok(false);}
        let (layout,_)=self.layout();
        if unsafe {host_begin(self.width,self.height)}==0 {return Err("SDL clear failed".into());}
        for (i,color) in [(1,(115,55,60)),(2,(45,67,115)),(3,(180,180,180))] {
            if let Some(b)=layout.clip(i) {
                if unsafe {host_rect(b.x,b.y,b.width,b.height,color.0,color.1,color.2)}==0 {return Err("SDL rectangle failed".into());}
            }
        }
        let tab_start=layout.len()-4-self.tabs.len();
        for (i,ghost) in self.ghosts.iter().enumerate() {if let Some(b)=layout.clip(tab_start-self.ghosts.len()+i) {
            let color=if ghost.active {(90,130,180)}else{(55,75,100)};
            if unsafe{host_rect(b.x,b.y,b.width,b.height,color.0,color.1,color.2)}==0{return Err("SDL ghost drawing failed".into());}
        }}
        for (i,id) in self.tabs.iter().enumerate() {if let Some(b)=layout.clip(tab_start+i) {
            let color=if Some(*id)==self.active_tab {(90,130,180)}else{(55,75,100)};
            if unsafe{host_rect(b.x,b.y,b.width,b.height,color.0,color.1,color.2)}==0{return Err("SDL tab failed".into());}
        }}
        if let Some(b)=layout.clip(layout.len()-4) {if unsafe{host_rect(b.x,b.y,b.width,b.height,240,190,60)}==0{return Err("SDL tab hint failed".into());}}
        if let Some(b)=layout.clip(layout.len()-3) {
            if unsafe{host_rect(b.x,b.y,b.width,b.height,if self.text.borrow().focused(){80}else{55},70,80)}==0{return Err("SDL text field failed".into());}
        }
        for (b,color) in self.field_decorations(&layout) {if unsafe{host_rect(b.x,b.y,b.width,b.height,(color[0]*255.) as u8,(color[1]*255.) as u8,(color[2]*255.) as u8)}==0{return Err("SDL text decoration failed".into());}}
        if let Some(b)=layout.clip(layout.len()-3).filter(|b|b.width>8.&&b.height>8.) {
            let text=std::ffi::CString::new(self.field_plan().map_or_else(||"[text too long to wrap]".to_owned(),|p|p.lines.join("\n"))).map_err(|_|"invalid text")?;
            if unsafe{host_wrapped_text(text.as_ptr(),b.x as i32,b.y as i32,b.width as i32,b.height as i32)}==0{return Err("SDL text drawing failed".into());}
        }
        if let Some(c)=layout.clip(layout.len()-1) {unsafe{host_ime_rect(c.x as i32,c.y as i32,c.width.max(1.) as i32,c.height as i32)};}
        Ok(true)
    }
    #[cfg(surface)]
    fn draw(&self)->Result<bool,String> {
        use native_ui_core::paint::{Rectangle,rectangles};
        if self.width<=0 || self.height<=0 {return Ok(false);}
        let (layout,_)=self.layout();
        let mut commands=vec![Rectangle{node:1,color:[115./255.,55./255.,60./255.,1.]},
            Rectangle{node:2,color:[45./255.,67./255.,115./255.,1.]},
            Rectangle{node:3,color:[180./255.,180./255.,180./255.,1.]}];
        if !self.fixture_mode {commands.push(Rectangle{node:4,color:[0.9,0.7,0.2,1.]});}
        let tab_start=layout.len()-4-self.tabs.len();
        for (i,ghost) in self.ghosts.iter().enumerate() {commands.push(Rectangle{node:tab_start-self.ghosts.len()+i,
            color:if ghost.active {[0.35,0.51,0.71,1.]}else{[0.22,0.29,0.39,1.]}});}
        for (i,id) in self.tabs.iter().enumerate() {commands.push(Rectangle{node:tab_start+i,
            color:if Some(*id)==self.active_tab {[0.35,0.51,0.71,1.]}else{[0.22,0.29,0.39,1.]}});}
        commands.push(Rectangle{node:layout.len()-4,color:[0.94,0.75,0.24,1.]});
        commands.push(Rectangle{node:layout.len()-3,color:if self.text.borrow().focused(){[0.32,0.27,0.31,1.]}else{[0.22,0.27,0.31,1.]}});
        let mut vertices=rectangles(&layout,&commands).map_err(|e|format!("invalid UI geometry: {e:?}"))?;
        let decorations=self.field_decorations(&layout);let mut nodes=Vec::new();let mut commands=Vec::new();
        for (i,(bounds,color)) in decorations.into_iter().enumerate(){nodes.push(node(i as u64+1,None,bounds,PointerBehavior::PassThrough));commands.push(Rectangle{node:i,color});}
        let decoration_layout=Layout::new(layout.viewport(),nodes).map_err(|e|format!("invalid field decorations: {e:?}"))?;
        vertices.extend(rectangles(&decoration_layout,&commands).map_err(|e|format!("invalid field paint: {e:?}"))?);
        let list=project_list(self);
        let mut panel_text=None;
        let mut inspector_text=None;
        let mut interactive_plan=None;
        if self.manual_panel && self.fixture_mode && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {
            let bounds=manual_panel_bounds(self);let window=layout.viewport();
            PROJECT_ANIMATION.with(|slot|->Result<(),String>{let slot=slot.borrow();if let Some(a)=slot.as_ref(){let controls=a.playback.manual_controls();
                if let Some(panel)=manual_panel::Panel::new(bounds,controls.len(),self.manual_scroll.get()) {self.manual_scroll.set(panel.offset);
                    let selected=MANUAL_SELECTION.with(|s|s.borrow().clone());let frame=panel.frame(window,&controls,selected.as_deref(),a.running&&!a.failed)?;
                    vertices.extend(frame.boxes);inspector_text=Some((frame.text,bounds));
                }}Ok(())})?;
        } else if let Some((panel,ref list))=list {
            let mut nodes=vec![node(1,None,panel,PointerBehavior::PassThrough)];
            for row in &list.rows {nodes.push(node(row.index as u64+2,Some(0),row.bounds,PointerBehavior::PassThrough));}
            let list_layout=Layout::new(layout.viewport(),nodes).map_err(|e|format!("invalid object list: {e:?}"))?;
            let mut list_commands=vec![Rectangle{node:0,color:[0.13,0.17,0.22,1.]}];
            let full=project_panel_bounds(self);
            let show_properties=full.height-panel.height>=260.;
            // Explicit opt-in, read-only preview only; the legacy summary is
            // retained whenever the experimental plan cannot be built.
            let preview=if show_properties && self.inspector.borrow().is_none() && std::env::var("NATIVE_INSPECTOR_READONLY_PREVIEW").as_deref()==Ok("1") {
                PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().and_then(|a|inspector_readonly_plan(a,full,panel,layout.viewport())))
            }else{None};
            let mut text=String::new();let mut property_lines=Vec::new();
            PROJECT_ANIMATION.with(|slot| {
                let mut slot=slot.borrow_mut();if let Some(a)=slot.as_mut() {let visibility=a.playback.preview_visibility();
                    text.push_str(if visibility.has_tree(){"Объекты (дерево)\n"}else{"Объекты (плоский список)\n"});
                    for (j,row) in list.rows.iter().enumerate() {if let Some((label,hidden,selected,can_toggle,expand))=visibility.row_item(row.index) {
                        list_commands.push(Rectangle{node:j+1,color:if selected {[0.25,0.37,0.50,1.]}else if j%2==0 {[0.17,0.21,0.27,1.]}else{[0.14,0.18,0.24,1.]}});
                        text.push_str(if !can_toggle {"[ ] "}else if hidden {"[-] "}else{"[+] "});text.push(expand);text.push(' ');text.push_str(&label);text.push('\n');
                    }}
                    if show_properties && preview.is_none() {property_lines=a.playback.property_lines();}
                }
            });
            vertices.extend(rectangles(&list_layout,&list_commands).map_err(|e|format!("invalid list geometry: {e:?}"))?);
            let candidate=if show_properties {let guard=self.inspector.borrow();guard.as_ref().and_then(|coordinator|PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().and_then(|a|inspector_surface_plan::plan(coordinator,a,full,panel,layout.viewport(),&text).ok())))}else{None};
            if let Some(plan)=candidate {vertices.extend_from_slice(&plan.base);interactive_plan=Some(plan);}
            else if let Some((boxes,spans,region))=preview {vertices.extend(boxes);inspector_text=Some((spans,region));}
            else if show_properties {for _ in list.rows.len()..list.capacity {text.push('\n');}for line in property_lines{text.push_str(&line);text.push('\n');}}
            panel_text=Some((full,text));
        }
        let scene_first=u32::try_from(vertices.len()).map_err(|_|"too many UI vertices")?;
        let mut scene_clip=(0,0,0,0);
        let mut scene_overlay=Vec::new();
        let static_project=if self.fixture_mode {PROJECT_STATIC.with(|p|p.borrow().clone())} else {None};
        let window_staged=self.fixture_mode && PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().is_some_and(|a|a.window_gpu.is_some()));
        let scene_blocked=static_project.as_ref().is_some_and(|(_,project)|(project.requires_window_masks||project.requires_media)&&!window_staged);
        if let Some((revision,ref project))=static_project.as_ref().filter(|_|!scene_blocked) {
            if !window_staged{prepare_project_gpu(*revision,project)?;}
        } else if unsafe{host_gpu_project(std::ptr::null(),0,0,std::ptr::null(),0)}==0{return Err("project GPU reset failed".into());}
        let textured=self.fixture_mode && !PROJECT_PREVIEW.load(std::sync::atomic::Ordering::Relaxed);
        if unsafe{host_gpu_fixture_textures(FIXTURE_RGBA.as_ptr(),FIXTURE_RGBA.len(),textured as c_int)}==0 {return Err("fixture texture initialization failed".into());}
        if self.fixture_mode && !scene_blocked {
            use native_window_rig_demo::fixture_preview::{self,Panel};
            use native_ui_core::paint::Vertex;
            let project=PROJECT_SOURCE.with(|source|source.borrow().current());
            let fixture=if let Some((_,ref scene))=static_project {&scene.geometry} else if let Some(ref project)=project {project.as_ref()} else {FIXTURE_GEOMETRY.get_or_init(fixture_preview::bundled).as_ref().map_err(|e|e.clone())?};
            if let Some(bounds)=layout.clip(2) {
                let viewport=[self.width as f32,self.height as f32];
                let panel=Panel{x:bounds.x,y:bounds.y,width:bounds.width,height:bounds.height};
                let left=bounds.x.floor() as i32;let top=bounds.y.floor() as i32;
                let right=(bounds.x+bounds.width).ceil() as i32;let bottom=(bounds.y+bounds.height).ceil() as i32;
                scene_clip=(left,top,right-left,bottom-top);
                let scale=self.fixture_scale.get().or_else(||fixture_preview::initial_scale(fixture,panel));
                if let Some(scale)=scale {self.fixture_scale.set(Some(scale));}
                let scale=scale.unwrap_or(1.);
                let project_animated=if window_staged && static_project.is_some() && panel.width>0. && panel.height>0. {true}
                else if static_project.is_some() && panel.width>0. && panel.height>0. {
                    PROJECT_ANIMATION.with(|slot|->Result<bool,String>{
                        let mut slot=slot.borrow_mut();let Some(animation)=slot.as_mut() else{return Ok(false)};
                        let transform=fixture_preview::clip_transform(fixture,viewport,panel,scale)?;
                        let count=u32::try_from(animation.frame.points.len()).map_err(|_|"too many animated vertices")?;
                        let order_count=u32::try_from(animation.frame.order.len()).map_err(|_|"too many animated draws")?;
                        // Detect stale or incomplete CPU masks before writing
                        // any part of this frame to the shared GPU resources.
                        animation.playback.validate_frame_masks(&animation.frame)?;
                        if unsafe{host_gpu_project_order(animation.frame.order.as_ptr(),order_count,animation.revision)}==0{return Err("project draw order upload failed".into());}
                        if unsafe{host_gpu_project_frame(animation.frame.points.as_ptr().cast(),count,animation.revision,transform.as_ptr())}==0{return Err("project frame upload failed".into());}
                        let masks:Vec<_>=animation.frame.masks.iter().map(|u|ProjectMaskInput{index:u.index,rgba:u.image.rgba.as_ptr(),width:u.image.width,height:u.image.height}).collect();
                        let mask_count=u32::try_from(masks.len()).map_err(|_|"too many mask updates")?;
                        if unsafe{host_gpu_project_masks(masks.as_ptr(),mask_count,animation.revision)}==0{return Err("project mask upload failed".into());}
                        animation.playback.commit_frame_masks(&mut animation.frame)?;
                        Ok(true)
                    })?
                } else {false};
                if project_animated {
                    // Selection uses the same evaluated object transform and
                    // deformed frame, with a distinct projection per window.
                    let selected=PROJECT_ANIMATION.with(|slot| {
                        let mut slot=slot.borrow_mut();let a=slot.as_mut()?;
                        let (_,scene)=static_project.as_ref()?;
                        let selected=a.playback.preview_visibility().selected_id(scene)?;
                        a.frame.selection.as_ref().filter(|(id,_)|id==selected).map(|(_,corners)|*corners)
                    });
                    if let Some(corners)=selected {
                        let tr=fixture_preview::clip_transform(fixture,viewport,panel,scale)?;
                        let mapped=corners.map(|p|[(p[0]*tr[0]+tr[2]+1.)*viewport[0]*0.5,(1.-(p[1]*tr[1]+tr[3]))*viewport[1]*0.5]);
                        // Approximate selection overlay; clipping is applied by the GPU.
                        scene_overlay=native_ui_core::selection::oriented_outline(rect(0.,0.,viewport[0],viewport[1]),mapped).unwrap_or_default();
                    }
                    // Read-only mesh view (stage 4): vertices and edges of the selected
                    // object's current triangles. Oversized or non-mesh objects draw nothing.
                    let mesh=PROJECT_ANIMATION.with(|slot|{
                        let mut slot=slot.borrow_mut();let a=slot.as_mut()?;
                        let (_,scene)=static_project.as_ref()?;
                        let selected=a.playback.preview_visibility().selected_id(scene)?.to_owned();
                        let tr=fixture_preview::clip_transform(fixture,viewport,panel,scale).ok()?;
                        let map=|p:[f32;2]|[(p[0]*tr[0]+tr[2]+1.)*viewport[0]*0.5,(1.-(p[1]*tr[1]+tr[3]))*viewport[1]*0.5];
                        native_window_rig_demo::mesh_view::selected_quads(scene,a.playback.inspection(),&a.frame.points,&selected,map).ok()
                    });
                    if let Some(quads)=mesh {scene_overlay.extend(mesh_quad_vertices(&quads,viewport));}
                } else if PROJECT_PREVIEW.load(std::sync::atomic::Ordering::Relaxed) {
                    let mut cache=self.fixture_cache.borrow_mut();
                    if !cache.as_ref().is_some_and(|v|v.viewport==viewport && v.panel==panel) {
                        let points=if let Some((_,ref scene))=static_project {native_window_rig_demo::static_project::project(scene,viewport,panel,scale)?} else {fixture_preview::project_at_scale(fixture,viewport,panel,scale)?};
                        *cache=Some(FixtureCache{viewport,panel,points});
                    }
                    let points=&cache.as_ref().expect("preview cache initialized").points;
                    vertices.try_reserve(points.len()).map_err(|_|"preview vertex allocation failed")?;
                    vertices.extend(points.iter().map(|p|Vertex{x:p.x,y:p.y,r:p.color[0],g:p.color[1],b:p.color[2],a:p.color[3],u:p.uv[0],v:p.uv[1]}));
                } else if panel.width>0. && panel.height>0. {
                    let transform=fixture_preview::clip_transform(fixture,viewport,panel,scale)?;
                    FIXTURE_MOTION.with(|slot|->Result<(),String>{
                        let state=slot.borrow();let state=state.as_ref().ok_or("fixture animation not initialized")?;
                        let count=u32::try_from(state.points.len()).map_err(|_|"too many fixture vertices")?;
                        if unsafe{host_gpu_fixture_frame(state.points.as_ptr().cast(),count,state.revision,transform.as_ptr())}==0 {return Err("fixture geometry upload failed".into());}Ok(())
                    })?;
                }
            }
        }
        let overlay_count=u32::try_from(scene_overlay.len()).map_err(|_|"too many selection vertices")?;
        vertices.extend(scene_overlay);
        let ui_count=if let Some(plan)=&interactive_plan {vertices.extend_from_slice(&plan.overlay);u32::try_from(plan.overlay.len()).map_err(|_|"too many popup vertices")?}else{0};
        let count=u32::try_from(vertices.len()).map_err(|_|"too many vertices")?;
        if let Some(plan)=&interactive_plan {
            inspector_host_text::upload(&plan.panel_spans,plan.panel_region,false).map_err(|e|format!("inspector panel text: {e}"))?;
            if let Some(region)=plan.popup_region {inspector_host_text::upload(&plan.popup_spans,region,true).map_err(|e|format!("inspector popup text: {e}"))?;}else{unsafe{host_popup_hide()};}
        } else {
            if let Some((b,text))=panel_text {let text=std::ffi::CString::new(text).map_err(|_|"invalid object label")?;
                if unsafe{host_panel_text(text.as_ptr(),b.x as i32,b.y as i32,b.width as i32,b.height as i32,26)}==0{return Err("object list text preparation failed".into());}
            } else {unsafe{host_panel_hide()};}
            if let Some((spans,region))=inspector_text {let popup=!self.manual_panel;inspector_host_text::upload(&spans,region,popup).map_err(|e|format!("panel text: {e}"))?;if !popup {unsafe{host_popup_hide()};}}else{unsafe{host_popup_hide()};}
        }
        if let Some(b)=layout.clip(layout.len()-3).filter(|b|b.width>8.&&b.height>8.) {
            let text=std::ffi::CString::new(self.field_plan().map_or_else(||"[text too long to wrap]".to_owned(),|p|p.lines.join("\n"))).map_err(|_|"invalid text")?;
            if unsafe{host_wrapped_text(text.as_ptr(),b.x as i32,b.y as i32,b.width as i32,b.height as i32)}==0{return Err("wgpu text preparation failed".into());}
        } else if unsafe{host_text(c"".as_ptr(),0,0,0,0)}==0 {return Err("wgpu text clear failed".into());}
        if let Some(c)=layout.clip(layout.len()-1) {unsafe{host_ime_rect(c.x as i32,c.y as i32,c.width.max(1.) as i32,c.height as i32)};}
        if let Some(c)=interactive_plan.as_ref().and_then(|p|p.caret) {unsafe{host_ime_rect(c.x as i32,c.y as i32,c.width.max(1.) as i32,c.height.max(1.) as i32)};}
        unsafe {host_gpu_ui_overlay(ui_count);host_gpu_scene_clip(scene_first,overlay_count,scene_clip.0,scene_clip.1,scene_clip.2,scene_clip.3)};
        match unsafe {host_gpu_draw(vertices.as_ptr().cast(),count)} {
            1=>Ok(true),0=>Ok(false),_=>Err("wgpu surface draw failed".into())
        }
    }
}
/// Opt-in read-only preview. It never opens an editor, captures input, changes
/// project data or claims that the popup is available in the live window.
#[cfg(surface)]
fn inspector_readonly_plan(animation:&ProjectAnimation,full:Rect,list:Rect,window:Rect)->Option<(Vec<native_ui_core::paint::Vertex>,Vec<native_ui_core::inspector_paint::Span>,Rect)> {
    let x=full.x.ceil();let y=(list.y+list.height).ceil();let right=(full.x+full.width).floor();let bottom=(full.y+full.height).floor();
    let region=rect(x,y,right-x,bottom-y);if region.width<=0.||region.height<=30. {return None;}
    let grid=rect(x,y+26.,region.width,region.height-26.);
    let frame=inspector_view_frame(animation,grid,window,0.,0,None,false,0,"").ok()?;
    let mut spans=frame.paint.base_text;
    spans.push(native_ui_core::inspector_paint::Span{text:"База — только просмотр".into(),origin:[x+4.,y+4.],clip:rect(x,y,region.width,26.),color:[235,235,235,255]});
    Some((frame.paint.base,spans,region))
}
#[cfg(surface)]
fn project_panel_bounds(view:&View)->Rect {
    let (_,bounds)=view.layout();let left=bounds[0];
    let top=view.tab_y()+34.;rect(left.x+8.,top,(left.width-16.).clamp(0.,4096.),(left.height-top-8.).clamp(0.,4096.))
}
#[cfg(surface)]
fn manual_panel_bounds(view:&View)->Rect {
    let p=project_panel_bounds(view);let x=p.x.ceil();let y=p.y.ceil();let right=(p.x+p.width).floor();let bottom=(p.y+p.height).floor();rect(x,y,(right-x).max(0.),(bottom-y).max(0.))
}
#[cfg(surface)]
fn project_list(view:&View)->Option<(Rect,native_ui_core::object_list::List)> {
    if !view.fixture_mode {return None;}
    let count=PROJECT_ANIMATION.with(|slot|slot.borrow_mut().as_mut().filter(|a|a.running && !a.failed).map(|a|a.playback.preview_visibility().row_count()))?;
    let full=project_panel_bounds(view);
    let height=if full.height>=390. {((full.height-260.)/26.).floor()*26.} else {full.height};
    let panel=rect(full.x,full.y,full.width,height);
    let list=native_ui_core::object_list::List::new(panel,count,view.list_scroll.get(),26.);
    view.list_scroll.set(list.offset);Some((panel,list))
}
struct WindowView { id:u32, view:View, visible:bool, minimized:bool, dirty:bool, stats:native_window_rig_demo::frame_stats::FrameStats, api_timings:native_window_rig_demo::frame_stats::ApiTimings }
impl WindowView {
    fn new(id:u32,text:std::rc::Rc<std::cell::RefCell<native_window_rig_demo::text::TextField>>)->Self {
        #[cfg(surface)]
        if unsafe{host_select(id)}!=0 {
            if let Ok(title)=std::ffi::CString::new(format!("{} | YappyTuberPlus | Window {}",BUILD_VERSION,id)) {unsafe{host_set_title(title.as_ptr())};}
        }
        let mut view=View::new(text);view.refresh_size();
        #[cfg(surface)]
        if std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {*view.inspector.borrow_mut()=inspector_coordinator::InspectorCoordinator::new(id).ok();}
        Self{id,view,visible:true,minimized:false,dirty:true,stats:Default::default(),api_timings:Default::default()}
    }
    fn active(&self)->bool {self.visible && !self.minimized}
}
#[cfg(surface)]
fn cancel_inspectors(windows:&mut [WindowView]) {
    for w in windows {let mut inspector=w.view.inspector.borrow_mut();if let Some(c)=inspector.as_mut(){if c.active(){if unsafe{host_select(w.id)}!=0{unsafe{host_text_focus(0);host_capture(0)};}}c.cancel();}}
}
#[cfg(surface)]
fn reveal_selection(windows:&mut [WindowView],origin:u32) {
    cancel_inspectors(windows);
    // Invalidate source choices before a selection/tree change is exposed to
    // another window. A picker also compares its exact selected ID and project.
    PROJECT_ANIMATION.with(|slot|{if let Some(a)=slot.borrow_mut().as_mut(){a.catalog_epoch.invalidate();}});
    let (selected,count)=PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let Some(a)=slot.as_mut() else{return (None,0)};let v=a.playback.preview_visibility();(v.selected_row(),v.row_count())});
    for window in windows {
        // Selection is shared, but each tree's scroll position belongs to its
        // window. Redraw all windows without pulling inactive views to origin.
        window.dirty=true;
        if let (Some(index),Some((_,list)))=(selected,project_list(&window.view)) {
            window.view.list_scroll.set(list.reveal_in_window(index,count,window.id==origin));
        }
    }
}
#[cfg(surface)]
fn select_canvas_at(window_id:u32,view:&View,x:i32,y:i32)->bool {
    use native_window_rig_demo::fixture_preview::{self,Panel};
    let Some((_,scene))=PROJECT_STATIC.with(|slot|slot.borrow().clone()) else{return false;};
    let (layout,_)=view.layout();let Some(bounds)=layout.clip(2) else{return false;};
    let panel=Panel{x:bounds.x,y:bounds.y,width:bounds.width,height:bounds.height};
    let scale=view.fixture_scale.get().or_else(||fixture_preview::initial_scale(&scene.geometry,panel));
    let Some(scale)=scale else{return false;};
    let point=fixture_preview::unproject(&scene.geometry,[view.width as f32,view.height as f32],panel,scale,x as f32,y as f32).ok().flatten();
    let Some([x,y])=point else{return false;};
    PROJECT_ANIMATION.with(|slot| {
        let mut slot=slot.borrow_mut();let Some(a)=slot.as_mut().filter(|a|a.running && !a.failed) else{return false;};
        // A hidden feathered scene must not respond as if its unblurred
        // placeholder were visible, including after window staging fails.
        if (scene.requires_window_masks||scene.requires_media) && a.window_gpu.is_none(){return false;}
        let hit=if let Some(payload)=a.window_gpu.as_ref(){payload.hit_published_editor(window_id,x,y)}else{
            native_window_rig_demo::preview_hit::hit_editor(&scene.draws,&scene.images,&a.frame.order,&a.frame.points,&a.frame.pick_modes,x,y,|index| {
                a.frame.masks.iter().find(|m|m.index==index).map(|m|m.image.as_ref()).or_else(||a.playback.mask_image(index))
            })
        };
        match hit {Ok(Some(i))=>a.playback.preview_visibility().select_index(i),Ok(None)=>{a.playback.preview_visibility().clear_selection();true},Err(_)=>false}
    })
}
fn sync_tabs(windows:&mut [WindowView],workspace:&Workspace) {
    // Text data has one owner, keyed by its tab. Clear a focused preedit before
    // ownership or selection changes, without touching committed draft text.
    let old=windows.iter().find(|w|w.view.active_tab==Some(101) && w.view.text.borrow().focused()).map(|w|w.id);
    let new=windows.iter().find(|w|w.visible && workspace.group(group(w.id)).and_then(|g|g.active())==Some(101)).map(|w|w.id);
    if old!=new {if let Some(id)=old {
        if let Some(w)=windows.iter_mut().find(|w|w.id==id) {
            if unsafe{host_select(id)}!=0 {unsafe{host_text_focus(0)};}
            if w.view.text_dragging {unsafe{host_capture(0)};w.view.text_dragging=false;}
            w.view.text.borrow_mut().blur();w.dirty=true;
        }
    }}
    let now=Instant::now();
    let mut old=std::collections::HashMap::new();
    for w in windows.iter() {
        let(mut x,mut y)=(0,0);if unsafe{host_window_position(w.id,&mut x,&mut y)}==0 {continue;}
        for (i,id) in w.view.tabs.iter().enumerate() {
            let p=w.view.tab_position(*id,i,now);old.insert(*id,Point{x:p.x+x as f32,y:p.y+y as f32});
        }
    }
    // New locations in screen coordinates; used only for visual ghosts.
    let mut destinations=std::collections::HashMap::new();
    for w in windows.iter() {
        let(mut x,mut y)=(0,0);
        if unsafe{host_window_position(w.id,&mut x,&mut y)}==0 {continue;}
        if let Some(g)=workspace.group(group(w.id)) {
            for (i,id) in g.tabs().iter().enumerate() {
                destinations.insert(*id,Point{x:x as f32+8.+i as f32*64.,y:y as f32+w.view.tab_y_for(g.active())});
            }
        }
    }
    for w in windows.iter_mut() {
        if let Some(g)=workspace.group(group(w.id)) {
            if w.view.tabs!=g.tabs() {
                let(mut wx,mut wy)=(0,0);let positioned=unsafe{host_window_position(w.id,&mut wx,&mut wy)}!=0;
                let mut motions=std::collections::HashMap::new();
                for (i,id) in g.tabs().iter().enumerate() {
                    let to=Point{x:8.+i as f32*64.,y:w.view.tab_y_for(g.active())};
                    let from=old.get(id).filter(|_|positioned).map(|p|Point{x:p.x-wx as f32,y:p.y-wy as f32}).unwrap_or(to);
                    if (from.x-to.x).abs()>0.01 || (from.y-to.y).abs()>0.01 {motions.insert(*id,Motion{from,to});}
                }
                let mut ghosts=Vec::new();
                if positioned {
                    for id in &w.view.tabs {
                        if g.tabs().contains(id) {continue;}
                        if let (Some(from),Some(to))=(old.get(id),destinations.get(id)) {
                            let local=|p:&Point|Point{x:p.x-wx as f32,y:p.y-wy as f32};
                            ghosts.push(Ghost{id:*id,motion:Motion{from:local(from),to:local(to)},active:w.view.active_tab==Some(*id)});
                        }
                    }
                }
                w.view.tabs=g.tabs().to_vec();w.view.motion_start=if motions.is_empty() && ghosts.is_empty(){None}else{Some(now)};w.view.motions=motions;w.view.ghosts=ghosts;
            }
            w.view.active_tab=g.active();w.view.hint=None;w.dirty=true;
        }
    }
}
fn tab_target(windows:&[WindowView],id:u32,x:i32,y:i32)->Option<Target> {
    let w=windows.iter().find(|w|w.id==id && w.active())?;
    let (layout,_)=w.view.layout();let panel=layout.clip(1)?;
    let tab_y=w.view.tab_y();if (y as f32)<tab_y || (y as f32)>=tab_y+24. || x<8 || x as f32>=panel.x+panel.width {return None;}
    let index=(((x-8+32)/64) as usize).min(w.view.tabs.len());
    Some(Target{group:group(id),index})
}
#[cfg(surface)]
fn prepare_fixture()->Result<(),String> {
    FIXTURE_GEOMETRY.get_or_init(native_window_rig_demo::fixture_preview::bundled).as_ref().map_err(|e|e.clone())?;
    FIXTURE_MOTION.with(|slot|{
        let mut slot=slot.borrow_mut();
        if slot.is_none() {
            let rig=native_window_rig_demo::fixture_motion::FixtureMotion::bundled()?;
            let scene=FIXTURE_GEOMETRY.get().expect("fixture loaded").as_ref().map_err(|e|e.clone())?;
            let points=native_window_rig_demo::fixture_preview::animated_points(scene,&[])?;
            *slot=Some(FixtureAnimation{rig,points,revision:1,running:true});
        }
        Ok(())
    })
}
#[cfg(surface)]
fn project_status()->String {
    let mut text=format!("Сборка: {BUILD_VERSION}\n");
    let active=PROJECT_ANIMATION.with(|slot|{
        let mut slot=slot.borrow_mut();let a=slot.as_mut()?;
        let mode=if a.failed{"остановлена из-за ошибки"}else if a.running{"вычисляет кадры"}else{"на паузе"};
        let costs=&a.costs;let perf=if costs.samples>0 {let n=costs.samples as f64;format!("CPU общего тика: среднее {:.2} мс, максимум {:.2} мс ({} тиков)\nИз среднего: входы {:.2}, rig {:.2}, геометрия {:.2}, маски {:.2} мс\nМаски legacy-пути в общем тике: {} в {} тиках, всего {:.1} МиБ\nПодготовка оконных масок и GPU здесь не измеряется.\n",costs.total_ms/n,costs.max_ms,costs.samples,costs.inputs_ms/n,costs.rig_ms/n,costs.geometry_ms/n,costs.masks_ms/n,costs.masks_updated,costs.frames_with_masks,costs.bytes_updated as f64/(1024.*1024.))}else{String::new()};
        let result=format!("Анимация: {mode}\nПодготовленных кадров: {}\nМышь: {}\nМикрофон: {}\nVTube Studio: {} приёмников\nTwitch: {}\n{perf}",a.revision,
            if a.mouse.is_some(){"источник открыт"}else{"не открыт"},if a.microphone.is_some(){"источник открыт"}else{"не открыт"},a.trackers.len(),
            if a.twitch.is_some(){"worker сообщил Live"}else{"не подключён"});
        // F8 is an explicit interval boundary; subsequent measurements can be
        // compared without reopening the project or reauthorizing Twitch.
        a.costs=Default::default();Some(result)
    });
    if let Some(active)=active{text.push_str(&active);}else if PROJECT_PENDING.with(|slot|slot.borrow().is_some()){text.push_str("Анимация: ожидание входа и подписки Twitch; показана статическая сцена.\n");}
    else if PROJECT_STATIC.with(|slot|slot.borrow().is_some()){text.push_str("Анимация: статический просмотр.\n");}else{text.push_str("Пользовательский проект не открыт как анимированная сцена.\n");}
    if std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {
        PROJECT_ANIMATION.with(|slot|{if let Some(a)=slot.borrow().as_ref(){for line in a.playback.manual_diagnostics(){text.push_str(&line);text.push('\n');}}});
        if let Some(manual)=manual_status(){text.push_str(&manual);text.push('\n');}
    }
    PROJECT_STATUS.with(|status|{let status=status.borrow();if !status.is_empty(){text.push_str("Последний статус: ");text.push_str(&status);text.push('\n');}});
    text.push_str("\nВремя CPU включает ожидание планировщика и не является GPU time или FPS. Выборка с запуска или предыдущего F8; Twitch-очередь и загрузка на GPU вне измерения. Не пересылайте код входа или токен.");text
}
#[cfg(surface)]
fn set_project_status(message:impl Into<String>){let message:String=message.into().chars().filter(|c|*c!='\0').take(1000).collect();PROJECT_STATUS.with(|slot|*slot.borrow_mut()=message);}

// Leave the optional Twitch source offline without discarding the prepared
// project or other input adapters. Preserve the same shared frame for windows.
#[cfg(surface)]
fn activate_pending_without_twitch(windows:&mut [WindowView],reason:&str)->bool {
    let candidate=PROJECT_PENDING.with(|slot|slot.borrow_mut().take());
    if let Some(mut animation)=candidate {
        animation.twitch.take();animation.playback.disconnect_twitch();animation.started=Instant::now();
        for tracker in &mut animation.trackers {tracker.restart_clock();}
        PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=Some(animation));
        set_project_status(format!("Twitch не подключён: {reason}"));
        for window in windows {window.dirty=true;}true
    }else{false}
}

// Handle worker messages on the GUI thread. The staged project remains static
// until the worker has completed authentication and all subscriptions.
#[cfg(surface)]
fn poll_pending_twitch(windows:&mut [WindowView])->Option<(bool,String)> {
    use native_window_rig_demo::twitch_worker::WorkerEvent;
    use std::sync::mpsc::TryRecvError;
    let event=PROJECT_PENDING.with(|slot|{
        let slot=slot.borrow();let pending=slot.as_ref()?;
        Some(pending.twitch.as_ref().expect("pending worker").try_recv())
    })?;
    match event {
        Ok(WorkerEvent::AuthorizationCode(code))=>{set_project_status("Twitch: ожидается подтверждение кода пользователем");Some((false,format!("Запомните код: {code}\n\nНажмите OK, затем откройте вручную https://www.twitch.tv/activate и введите его. Код действует ограниченное время. Не вводите токен в приложение. F9 продолжает без Twitch, F7 закрывает проект.")))},
        Ok(WorkerEvent::Live)=>{
            let candidate=PROJECT_PENDING.with(|slot|slot.borrow_mut().take());
            if let Some(mut animation)=candidate {
                set_project_status("Twitch: worker сообщил Live");
                animation.started=Instant::now();for tracker in &mut animation.trackers{tracker.restart_clock();}
                PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=Some(animation));
                for window in windows {window.dirty=true;}
                // Do not block the event loop after going live: messages can
                // arrive immediately and the worker queue is bounded.
                None
            } else {None}
        }
        Ok(WorkerEvent::Error(error))=>{activate_pending_without_twitch(windows,&error);Some((false,format!("Twitch не подключён: {error}\n\nАнимация продолжится без событий Twitch.")))},
        Ok(WorkerEvent::Notification(_))=>{activate_pending_without_twitch(windows,"событие до подтверждения подключения");Some((false,"Twitch: событие до подтверждения подключения. Анимация продолжится без событий Twitch.".into()))},
        Err(TryRecvError::Empty)=>None,
        Err(TryRecvError::Disconnected)=>{activate_pending_without_twitch(windows,"соединение остановлено");Some((false,"Twitch: соединение остановлено. Анимация продолжится без событий Twitch.".into()))},
    }
}

// A saved copy is deliberately not treated as replacing the open source.
// Include active text edits even before they become part of the draft.
#[cfg(surface)]
fn confirm_discard_session(windows:&[WindowView],window_id:u32)->bool {
    let editing=windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()));
    let changed=PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().is_some_and(|a|{
        match (&a.copy_origin,&a.editor_draft){(Some(origin),Some(draft))=>origin.differs_from(draft),(None,None)=>false,_=>true}
    }));
    if !editing&&!changed{return true;}
    if unsafe{host_select(window_id)}==0{return false;}
    unsafe{host_confirm_discard_draft()!=0}
}

#[cfg(surface)]
fn manual_status()->Option<String>{
    let selected=MANUAL_SELECTION.with(|s|s.borrow().clone())?;
    PROJECT_ANIMATION.with(|slot|{
        let slot=slot.borrow();let control=slot.as_ref()?.playback.manual_controls().into_iter().find(|c|c.name==selected)?;
        let detail=if control.mode=="enum" {let i=control.value.round().clamp(0.,control.states.len().saturating_sub(1) as f64) as usize;format!("{} ({})",i,control.states.get(i).map(String::as_str).unwrap_or("?"))}else{control.value.to_string()};
        Some(format!("Manual {} = {} | Ctrl+PgUp/PgDn: выбор, PgUp/PgDn: значение, Shift: ×10, Ctrl+Shift+PgDn: сброс",control.name,detail))
    })
}
#[cfg(surface)]
fn manual_shortcut(kind:i32,shift:bool)->Result<String,String>{
    PROJECT_ANIMATION.with(|slot|->Result<(),String>{
        let mut slot=slot.borrow_mut();let a=slot.as_mut().ok_or("Сначала откройте анимированный проект")?;
        if a.failed || !a.running{return Err("Анимация остановлена; изменение временного входа недоступно".into());}
        let controls=a.playback.manual_controls();if controls.is_empty(){MANUAL_SELECTION.with(|s|*s.borrow_mut()=None);return Err("Нет доступных ручных входов. Подробности о модулях и причинах недоступности — в F8.".into());}
        let name=MANUAL_SELECTION.with(|s|s.borrow().clone());
        let current=name.as_ref().and_then(|name|controls.iter().position(|c|&c.name==name));
        if kind==40 || kind==44 {
            let previous=kind==44;let index=match current {None=>if previous{controls.len()-1}else{0},Some(i)=>if previous{(i+controls.len()-1)%controls.len()}else{(i+1)%controls.len()}};
            MANUAL_SELECTION.with(|s|*s.borrow_mut()=Some(controls[index].name.clone()));
        }else {
            let index=current.ok_or("Сначала выберите ручной вход сочетанием Ctrl+Page Up")?;
            let control=&controls[index];let value=if kind==43{control.initial()}else{control.adjusted(kind==41,shift)};
            a.host_epoch.invalidate();a.playback.set_manual(&control.name,value)?;
        }
        Ok(())
    })?;
    manual_status().ok_or("Ручной вход больше недоступен".into())
}

#[cfg(surface)]
struct ManualPress {hit:manual_panel::Hit,revision:u64,value:f64,track:Option<Rect>}
/// Publish temporary slider values only while the project, geometry and
/// previously observed runtime value remain exactly the ones captured.
#[cfg(surface)]
fn manual_slider_update(panel:&manual_panel::Panel,controls:&[native_window_rig_demo::manual_input::ManualControl],revision:u64,running:bool,press:&mut ManualPress,x:f32)->Result<(),String>{
    if !running||press.revision!=revision||press.track.is_none()||panel.slider_rect(controls,&press.hit.name)!=press.track{return Err("manual slider: stale capture".into());}
    let control=controls.iter().find(|c|c.name==press.hit.name && c.value==press.value).ok_or("manual slider: value changed")?;
    let value=panel.slider_value(controls,&control.name,x).ok_or("manual slider: invalid range")?;
    PROJECT_ANIMATION.with(|slot|->Result<(),String>{let mut slot=slot.borrow_mut();let a=slot.as_mut().ok_or("manual slider: project closed")?;
        if a.project_revision!=revision||a.failed||!a.running||!a.playback.manual_controls().iter().any(|c|c.name==control.name&&c.value==press.value){return Err("manual slider: project changed".into());}
        if value!=press.value{a.host_epoch.invalidate();a.playback.set_manual(&control.name,value)?;}Ok(())
    })?;
    press.value=value;MANUAL_SELECTION.with(|s|*s.borrow_mut()=Some(control.name.clone()));Ok(())
}

// Returns false only when the owner window or the application closes.
fn dispatch(windows:&mut Vec<WindowView>,workspace:&mut Workspace,main_id:u32,e:&Event)->bool {
    // Host events may affect windows, visibility or pending external state.
    // A future synchronous publication may start a fresh epoch only inside
    // this dispatch after the current event has been routed.
    #[cfg(surface)]
    PRIMARY_MOUSE_WINDOW.with(|primary|primary.set(windows.first().map(mouse_window)));
    #[cfg(surface)]
    PROJECT_ANIMATION.with(|slot|{if let Some(a)=slot.borrow_mut().as_mut(){a.host_epoch.invalidate();}});
    if e.kind==1 && (e.window_id==0 || e.window_id==main_id) {
        #[cfg(surface)]
        if !confirm_discard_session(windows,main_id){unsafe{host_discard_queued_action(main_id,1)};return true;}
        workspace.cancel();return false;
    }
    #[cfg(surface)]
    if matches!(e.kind,40..=44) && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible && w.view.fixture_mode){return true;}
        if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()) || (w.view.active_tab==Some(101) && w.view.text.borrow().focused())) {set_project_status("Сначала завершите ввод в текстовом поле.");return true;}
        let message=manual_shortcut(e.kind,e.shift!=0).unwrap_or_else(|e|e);set_project_status(message.clone());
        for w in windows.iter_mut().filter(|w|w.visible && w.view.fixture_mode) {if unsafe{host_select(w.id)}!=0 {if let Ok(title)=std::ffi::CString::new(format!("{} | {}",message,BUILD_VERSION)){unsafe{host_set_title(title.as_ptr())};}}w.dirty=true;}
        return true;
    }
    #[cfg(surface)]
    if (21..=23).contains(&e.kind) {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible && w.view.fixture_mode) {return true;}
        PROJECT_ANIMATION.with(|slot| {if let Some(a)=slot.borrow_mut().as_mut().filter(|a|a.running && !a.failed) {
            match e.kind {21=>a.playback.preview_visibility().select(e.shift!=0),22=>a.playback.preview_visibility().toggle(),23=>a.reset_preview(),_=>{}}
        }});
        if e.kind==21 || e.kind==23 {reveal_selection(windows,e.window_id);}
        return true;
    }
    #[cfg(surface)]
    if e.kind==20 {
        if windows.iter().any(|w|w.id==e.window_id && w.visible) && activate_pending_without_twitch(windows,"вход отменён пользователем") {
            if unsafe{host_select(e.window_id)}!=0 {let message=std::ffi::CString::new("Вход отменён. Анимация продолжится без событий Twitch.").unwrap();unsafe{host_preview_notice(0,message.as_ptr())};}
        }
        return true;
    }
    #[cfg(surface)]
    if e.kind==19 {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible) {return true;}
        let armed=PROJECT_ANIMATION.with(|slot|->Result<bool,String>{
            let mut slot=slot.borrow_mut();let Some(a)=slot.as_mut() else{return Ok(false)};
            if a.failed||!a.running||!windows.iter().any(|w|w.active()&&w.view.fixture_mode){return Ok(false);}
            let points=&a.frame.points;
            let bytes=points.len().checked_mul(std::mem::size_of::<native_window_rig_demo::fixture_preview::Point>()).ok_or("слишком много вершин")?;
            if bytes>64*1024*1024{return Err("снимок кадра превышает 64 МиБ".into());}
            let mut sample=Vec::new();sample.try_reserve_exact(points.len()).map_err(|_|"нет памяти для снимка кадра")?;sample.extend_from_slice(points);a.diagnostic_sample=Some(sample);Ok(true)
        });
        match armed {
            Ok(true)=>{},
            other=>{let mut text=project_status();if let Err(e)=other{text.push_str(&format!("\n\nСравнение кадров недоступно: {e}"));}if unsafe{host_select(e.window_id)}!=0{if let Ok(text)=std::ffi::CString::new(text){unsafe{host_preview_notice(0,text.as_ptr())};}}}
        }
        return true;
    }
    #[cfg(surface)]
    if e.kind==17 || e.kind==18 {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible) {return true;}
        if e.kind==18 {
            if !confirm_discard_session(windows,e.window_id){unsafe{host_discard_queued_action(e.window_id,18)};return true;}
            // Surfaces borrow the old scene/order: clear all window pointers
            // before releasing any active playback or scene owners.
            unsafe{host_forget_project_gpu()};
            PROJECT_SOURCE.with(|source|source.borrow_mut().clear());
            PROJECT_STATIC.with(|source|*source.borrow_mut()=None);PROJECT_ANIMATION.with(|s|*s.borrow_mut()=None);PROJECT_PENDING.with(|s|*s.borrow_mut()=None);
            PROJECT_PREVIEW.store(false,std::sync::atomic::Ordering::Relaxed);MANUAL_SELECTION.with(|s|*s.borrow_mut()=None);set_project_status("Проект закрыт");
            cancel_inspectors(windows);
            for w in windows.iter_mut() {if (w.view.list_press.is_some()||w.view.canvas_press.is_some()||w.view.manual_press.is_some()) && unsafe{host_select(w.id)}!=0 {unsafe{host_capture(0)};}w.view.list_press=None;w.view.canvas_press=None;w.view.manual_press=None;w.view.manual_panel=false;w.view.manual_scroll.set(0);w.view.fixture_mode=false;w.view.fixture_scale.set(None);*w.view.fixture_cache.borrow_mut()=None;w.dirty=true;}
            return true;
        }
        if unsafe{host_select(e.window_id)}==0 {return true;}
        let mut path=vec![0u8;131072];
        let chosen=unsafe{host_choose_project(path.as_mut_ptr().cast(),path.len() as c_int)};
        if chosen==0 {return true;}
        if chosen>0 && !confirm_discard_session(windows,e.window_id){unsafe{host_discard_queued_action(e.window_id,17)};return true;}
        enum Loaded {Fixture,Static(std::rc::Rc<native_window_rig_demo::static_project::StaticProject>,Option<native_window_rig_demo::gif_bindings::GifBindings>,native_window_rig_demo::project_inspect::Inspection,std::path::PathBuf),#[allow(dead_code)] Legacy(native_window_rig_demo::fixture_preview::FixtureGeometry)}
        let result=if chosen<0 {Err("Не удалось открыть системный выбор файла.".to_string())} else {
            let cpath=unsafe{std::ffi::CStr::from_ptr(path.as_ptr().cast())};
            match cpath.to_str() {
                Ok(path)=>native_window_rig_demo::preview_source::read_file(std::path::Path::new(path)).and_then(|bytes|{
                    if bytes.as_slice()==include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json") {return Ok(Loaded::Fixture);}
                    let project_path=Some(std::path::Path::new(path));
                    let masks=std::env::var("NATIVE_WINDOW_MASKS").as_deref()==Ok("1");
                    let gifs=masks&&std::env::var("NATIVE_GIF_EXPERIMENT").as_deref()==Ok("1");
                    let decoded=decode_project_scene(&bytes,project_path,masks,gifs);
                    match decoded {
                        Ok((scene,media,inspection))=>Ok(Loaded::Static(scene,media,inspection,std::path::PathBuf::from(path))),
                        // MVP rule: an unsupported project is refused as a whole. The old
                        // geometry-only fallback silently dropped text, light, shapes and media.
                        Err(static_error)=>Err(format!("Проект не открыт: {static_error}. Файл проекта не изменён.")),
                    }
                }),
                Err(_)=>Err("Недопустимый путь к файлу.".into()),
            }
        };
        match result {
            Ok(loaded)=>{
                MANUAL_SELECTION.with(|s|*s.borrow_mut()=None);
                let message=match loaded {
                    Loaded::Fixture=>{
                        if let Err(e)=prepare_fixture() {if let Ok(msg)=std::ffi::CString::new(format!("Тестовый проект не загружен: {e}")) {unsafe{host_preview_notice(1,msg.as_ptr())};}return true;}
                        unsafe{host_forget_project_gpu()};
                        PROJECT_SOURCE.with(|s|s.borrow_mut().clear());PROJECT_STATIC.with(|s|*s.borrow_mut()=None);PROJECT_ANIMATION.with(|s|*s.borrow_mut()=None);PROJECT_PENDING.with(|s|*s.borrow_mut()=None);
                        PROJECT_PREVIEW.store(false,std::sync::atomic::Ordering::Relaxed);set_project_status("Встроенный тестовый fixture");
                        std::ffi::CString::new("Тестовый проект: встроенные текстуры и веса состояний. Файл не изменяется.").unwrap()
                    }
                    Loaded::Static(scene,media,inspection,project_path)=>{
                        let revision=PROJECT_REVISION.with(|r|{let n=r.get().checked_add(1).expect("project revision exhausted");r.set(n);n});
                        let gpu_ready=if scene.requires_window_masks||scene.requires_media {if unsafe{host_prepare_project_windows()}==0{Err("не удалось подготовить GPU окон".to_owned())}else{Ok(())}}else{prepare_project_gpu(revision,&scene)};
                        if let Err(e)=gpu_ready {
                            if let Ok(msg)=std::ffi::CString::new(format!("Предыдущая сцена сохранена. Проект не загружен: {e}")) {unsafe{host_preview_notice(1,msg.as_ptr())};}
                            return true;
                        }
                        let twitch_modules:Vec<_>=inspection.raw().get("modules").and_then(|v|v.as_array()).into_iter().flatten()
                            .filter(|m|m.get("type").and_then(|v|v.as_str())==Some("twitch") && m.get("enabled").and_then(|v|v.as_bool())==Some(true)).cloned().collect();
                        let mut twitch_offline:Option<String>=None;
                        let animation_result=(|| {
                            let mut playback=if twitch_modules.is_empty(){native_window_rig_demo::project_playback::ProjectPlayback::new(scene.clone(),inspection)?}else{native_window_rig_demo::project_playback::ProjectPlayback::new_with_twitch(scene.clone(),inspection)?};
                            let mouse=if playback.needs_mouse(){Some(GlobalMouse::open()?)}else{None};
                            let microphone=if playback.needs_microphone(){Some(Microphone::open()?)}else{None};
                            #[cfg(surface)] let vtube_host=native_prefs().vtube_host;
                            #[cfg(not(surface))] let vtube_host:Option<std::net::Ipv4Addr>=None;
                            let endpoints:Vec<_>=playback.vtube_endpoints().into_iter().map(|e|native_window_rig_demo::native_preferences::vtube_endpoint(e,vtube_host)).collect();
                            // The existing project keeps its sockets while the candidate is
                            // prepared. Identical endpoints share a lease for the transition.
                            let old=PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().map(|a|a.trackers.clone()).unwrap_or_default());
                            let mut trackers=Vec::new();
                            for endpoint in &endpoints {
                                if endpoints.iter().filter(|other|other.listen_port==endpoint.listen_port).count()>1 {return Err(format!("VTube Studio: порт {} используется несколькими модулями",endpoint.listen_port));}
                                trackers.push(native_window_rig_demo::vtube_udp::VtubeUdp::open_reusing(endpoint,&old)?);
                            }
                            let frame=playback.prepare(0.,Default::default())?;
                            if frame.points.is_empty(){return Err("empty animated scene".into());}
                            #[cfg(windows)]
                            let twitch=if twitch_modules.len()>1 {twitch_offline=Some("подключение нескольких Twitch-модулей пока не поддерживается".into());None}
                            else if let Some(module)=twitch_modules.first(){
                                if unsafe{host_confirm_twitch()}==0 {twitch_offline=Some("вход не запущен пользователем".into());None}
                                else {match native_window_rig_demo::twitch_worker::TwitchWorker::start(module){Ok(worker)=>Some(worker),Err(e)=>{twitch_offline=Some(e.chars().filter(|c|*c!='\0').take(1000).collect());None}}}
                            }else{None};
                            #[cfg(not(windows))] let twitch={if !twitch_modules.is_empty(){twitch_offline=Some("подключение доступно только на Windows".into());}None};
                            Ok(ProjectAnimation{playback,frame,revision:1,started:Instant::now(),running:true,failed:false,microphone,trackers,mouse,twitch,diagnostic_sample:None,costs:Default::default(),project_revision:revision,project_path,host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,autosave:autosave_schedule_for_open(0),published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media})
                        })();
                        let animation_error=animation_result.as_ref().err().cloned();
                        if let Some(reason)=&animation_error{set_project_status(reason.clone());}else if let Some(reason)=&twitch_offline{set_project_status(format!("Twitch не подключён: {reason}"));}else if !twitch_modules.is_empty(){set_project_status("Twitch: ожидание кода и подписки");}else{set_project_status("Ограниченный просмотр подготовлен");}
                        let mut animation=animation_result.ok();let pending=animation.as_ref().is_some_and(|a|a.twitch.is_some());let animated=animation.is_some()&&!pending;
                        if animated {if let Some(a)=&mut animation {for tracker in &mut a.trackers {tracker.restart_clock();}}}
                        // Preparation succeeded. All old borrowed arrays must
                        // be detached before the previous owner is dropped;
                        // each window restores the new scene on its next draw.
                        unsafe{host_forget_project_gpu()};
                        PROJECT_SOURCE.with(|s|s.borrow_mut().clear());PROJECT_STATIC.with(|s|*s.borrow_mut()=Some((revision,scene)));
                        PROJECT_PENDING.with(|s|*s.borrow_mut()=None);PROJECT_ANIMATION.with(|s|*s.borrow_mut()=None);
                        if pending {PROJECT_PENDING.with(|s|*s.borrow_mut()=animation);}else{PROJECT_ANIMATION.with(|s|*s.borrow_mut()=animation);}
                        PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);
                        if pending {std::ffi::CString::new(if PROJECT_STATIC.with(|s|s.borrow().as_ref().is_some_and(|(_,p)|p.requires_window_masks||p.requires_media)){"Ожидание Twitch: сцена будет показана после подготовки анимации. F9 продолжает без Twitch, F7 закрывает проект. Файл не изменяется."}else{"Ожидание Twitch: пока показан статический проект. Код входа появится отдельно. F9 продолжает без Twitch, F7 закрывает проект. Файл не изменяется."}).unwrap()}
                        else if animated {let prefix=twitch_offline.as_ref().map(|reason|format!("Twitch не подключён: {reason}. События Twitch недоступны; остальные входы продолжают работать.\n\n")).unwrap_or_default();std::ffi::CString::new(format!("{prefix}Экспериментальная анимация ограниченного проекта: скрипты, меши и маски; GIF работает только в отдельном экспериментальном режиме и ещё не сверён с WebView (растушёвка только в отдельном экспериментальном режиме). Мышь, микрофон по умолчанию, виземы и VTube Studio поддерживаются экспериментально; прочие внешние источники пока не подключены. В экспериментальном инспекторе Ctrl+M открывает панель ручных входов; Ctrl+PgUp/PgDn выбирают ручной вход, PgUp/PgDn меняют значение, Ctrl+Shift+PgDn сбрасывает его. Значение временное; файл не изменяется.")).unwrap()} else {
                            let reason=animation_error.unwrap_or_else(||"неизвестная причина".into());
                            let reason:String=reason.chars().filter(|c|*c!='\0').take(1000).collect();
                            let blocked=PROJECT_STATIC.with(|s|s.borrow().as_ref().is_some_and(|(_,p)|p.requires_window_masks||p.requires_media));
                            let prefix=if blocked {"Сцена скрыта: для масок или GIF необходима работающая анимация"}else{"Статический просмотр: анимация недоступна"};
                            std::ffi::CString::new(format!("{prefix} ({reason}). Скрипты, состояния и модули не выполняются. Файл не изменяется.")).unwrap()
                        }
                    }
                    Loaded::Legacy(scene)=>{
                        unsafe{host_forget_project_gpu()};
                        PROJECT_SOURCE.with(|s|s.borrow_mut().replace(scene));PROJECT_STATIC.with(|s|*s.borrow_mut()=None);PROJECT_ANIMATION.with(|s|*s.borrow_mut()=None);PROJECT_PENDING.with(|s|*s.borrow_mut()=None);
                        PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);set_project_status("Только геометрия rest-мешей, без анимации и ресурсов");
                        std::ffi::CString::new("Показана только геометрия rest-мешей. Текстуры, позы, скрипты, состояния и модули не отображаются. Файл проекта не изменяется.").unwrap()
                    }
                };
                cancel_inspectors(windows);
                for w in windows.iter_mut() {w.view.list_scroll.set(0);w.view.manual_scroll.set(0);w.view.manual_panel=false;w.view.manual_press=None;w.view.list_press=None;w.view.canvas_press=None;w.view.fixture_mode=true;w.view.fixture_scale.set(None);*w.view.fixture_cache.borrow_mut()=None;w.dirty=true;}
                unsafe{host_preview_notice(0,message.as_ptr())};
            }
            Err(e)=>{
                let message=format!("Предыдущая сцена сохранена. Проект не поддерживается этим экспериментальным просмотром или не читается.\n\n{e}");
                if let Ok(message)=std::ffi::CString::new(message) {unsafe{host_preview_notice(1,message.as_ptr())};}
            }
        }
        return true;
    }
    #[cfg(surface)]
    if e.kind==16 {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible) {return true;}
        let enabled=!windows[0].view.fixture_mode;
        if enabled && !PROJECT_PREVIEW.load(std::sync::atomic::Ordering::Relaxed) {
            if let Err(e)=prepare_fixture() {eprintln!("fixture preview unavailable: {e}");return true;}
        }
        for w in windows.iter_mut() {
            if (w.view.list_press.is_some()||w.view.canvas_press.is_some()) && unsafe{host_select(w.id)}!=0 {unsafe{host_capture(0)};}w.view.list_press=None;w.view.canvas_press=None;
            w.view.manual_panel=false;w.view.manual_press=None;w.view.manual_scroll.set(0);w.view.fixture_mode=enabled;w.dirty=true;
            if !enabled {*w.view.fixture_cache.borrow_mut()=None;w.view.fixture_scale.set(None);}
        }
        return true;
    }
    if e.kind==9 {
        if !windows.iter().any(|w|w.id==e.window_id && w.visible) {return true;}
        workspace.cancel();sync_tabs(windows,workspace);
        if let Some(child)=windows.iter_mut().find(|w|w.id!=main_id && !w.visible) {
            if unsafe{host_select(child.id)}!=0 {unsafe{host_show()};child.visible=true;child.minimized=false;child.stats.reset();child.api_timings.reset();child.view.refresh_size();child.dirty=true;}
        } else {
            let id=unsafe{host_open_child()};
            if id!=0 {if workspace.add_group(group(id)).is_ok(){let child=WindowView::new(id,windows[0].view.text.clone());
                #[cfg(surface)] let child={let mut child=child;child.view.fixture_mode=windows[0].view.fixture_mode;child};
                windows.push(child);sync_tabs(windows,workspace);}}
            else {eprintln!("second view unavailable; main window remains open");}
        }
        return true;
    }
    let Some(index)=windows.iter().position(|w|w.id==e.window_id && w.visible) else{return true;};
    // Closing a secondary window discards only its in-progress text edit, not
    // the project draft. Ask before that happens and keep other windows alive.
    #[cfg(surface)]
    if e.kind==1 && windows[index].view.inspector.borrow().as_ref().is_some_and(|c|c.active()) {
        if unsafe{host_select(e.window_id)}==0{return true;}
        if unsafe{host_confirm_discard_draft()}==0 {unsafe{host_discard_queued_action(e.window_id,39)};return true;}
    }
    #[cfg(surface)]
    if e.kind==3 {for owner in windows.iter_mut().filter(|w|w.id!=e.window_id && w.view.manual_press.is_some()){if unsafe{host_select(owner.id)}!=0 {unsafe{host_capture(0)};}owner.view.manual_press=None;}}
    if e.kind==3 {
        if let Some(owner)=windows.iter_mut().find(|w|w.id!=e.window_id && w.view.active_tab==Some(101) && w.view.text.borrow().focused()) {
            if unsafe{host_select(owner.id)}!=0 {unsafe{host_text_focus(0)};}
            if owner.view.text_dragging {unsafe{host_capture(0)};owner.view.text_dragging=false;}
            owner.view.text.borrow_mut().blur();owner.dirty=true;
        }
    }
    if unsafe{host_select(e.window_id)}==0 {return true;}
    // F5 toggles native autosave; Shift+F5 cycles its WebView interval. Applies to the
    // open project at once and to the next project opened. F3/F4 stay reserved.
    #[cfg(surface)]
    if e.kind==49 {
        let current=native_prefs();
        let changed=if e.shift!=0 {current.cycled()} else {current.toggled()};
        let saved=store_native_prefs(changed);
        PROJECT_ANIMATION.with(|slot|{
            if let Some(a)=slot.borrow_mut().as_mut() {
                let now_ms=u64::try_from(a.started.elapsed().as_millis()).unwrap_or(u64::MAX);
                a.autosave=if changed.autosave {native_window_rig_demo::autosave_schedule::Schedule::new(changed.autosave_minutes,now_ms)} else {None};
            }
        });
        let mut text=changed.status_text();
        if let Err(error)=saved {text.push_str(&format!(" Настройка не записана на диск: {error}."));}
        set_project_status(text);
        return true;
    }
    #[cfg(surface)]
    if e.kind==47 && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {
        if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active())||(w.view.active_tab==Some(101)&&w.view.text.borrow().focused())) {
            copy_notice(true,"Сначала завершите ввод в инспекторе или текстовом поле.");return true;
        }
        // Read-only preparation; the candidate is an in-memory WebView-format copy.
        let plan=PROJECT_ANIMATION.with(|slot|{
            let slot=slot.borrow();let a=slot.as_ref().ok_or_else(||"Сначала откройте проект".to_owned())?;
            let draft=a.editor_draft.as_ref().ok_or_else(||"Нет изменений для сохранения.".to_owned())?;
            let origin=a.copy_origin.as_ref().ok_or_else(||"Нет изменений для сохранения.".to_owned())?;
            if !origin.differs_from(draft){return Err("Нет изменений для сохранения.".to_owned());}
            a.prepare_copy()
        });
        let plan=match plan {Ok(plan)=>plan,Err(error)=>{copy_notice(true,&format!("{error}\n\nФайл проекта не изменён."));return true;}};
        if unsafe{host_confirm_overwrite_project()}==0 {return true;}
        let result=PROJECT_ANIMATION.with(|slot|{
            let slot=slot.borrow();let a=slot.as_ref().ok_or_else(||"Проект больше не открыт".to_owned())?;
            let draft=a.editor_draft.as_ref().ok_or_else(||"Черновик больше недоступен".to_owned())?;
            plan.overwrite_source(a.playback.inspection(),draft,a.project_revision).map_err(|error|{
                let mut message=copy_error_text(error);
                message.push_str(&format!("\n\nФайл проекта: {}",a.project_path.display()));
                message
            })
        });
        match result {
            Ok(())=>copy_notice(false,"Проект сохранён в формате WebView. Окно показывает состояние до сохранения: переоткройте проект, чтобы продолжить редактирование."),
            Err(error)=>copy_notice(true,&error),
        }
        return true;
    }
    #[cfg(surface)]
    if e.kind==36 && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {
        if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active())) {
            copy_notice(true,"Сначала завершите ввод в инспекторе клавишей Enter или отмените его клавишей Escape.");return true;
        }
        let (legacy,native)=PROJECT_ANIMATION.with(|slot|{
            let slot=slot.borrow();let Some(a)=slot.as_ref() else{return (Err("Сначала откройте проект".to_owned()),None)};
            let legacy=a.prepare_copy();let native=if legacy.is_err(){Some(a.prepare_native_copy())}else{None};(legacy,native)
        });
        let plan=match (legacy,native) {
            (Ok(plan),_)=>plan,
            (Err(_),Some(Ok(plan)))=>{if unsafe{host_confirm_native_copy()}==0{return true;}plan},
            (Err(error),Some(Err(native_error)))=>{copy_notice(true,&format!("{error}\n\nNative-копия тоже недоступна: {native_error}\n\nИсходный проект не изменён."));return true;},
            (Err(error),None)=>{copy_notice(true,&format!("{error}\n\nИсходный проект не изменён."));return true;},
        };
        let native=plan.format()==native_window_rig_demo::draft_export::CopyFormat::NativeExperimental;
        let notice=if native {"Будет создана native-копия в НОВОЙ папке. Прежний WebView её не откроет. Исходный проект не перезаписывается. Далее укажите расположение и имя новой папки."}else{"Будет создана отдельная копия в НОВОЙ папке. Исходный проект не перезаписывается. Далее укажите расположение и имя новой папки."};
        copy_notice(false,notice);
        let mut path=vec![0u8;131072];let chosen=unsafe{host_choose_copy_directory(path.as_mut_ptr().cast(),path.len() as c_int)};
        if chosen==0{return true;}if chosen<0 {copy_notice(true,"Не удалось открыть выбор новой папки. Исходный проект не изменён.");return true;}
        let path=match std::ffi::CStr::from_bytes_until_nul(&path).ok().and_then(|p|p.to_str().ok()){Some(path)=>std::path::PathBuf::from(path),None=>{copy_notice(true,"Невозможно прочитать выбранный путь.");return true;}};
        let result=PROJECT_ANIMATION.with(|slot|{
            let slot=slot.borrow();let a=slot.as_ref().ok_or_else(||"Проект больше не открыт".to_owned())?;
            let draft=a.editor_draft.as_ref().ok_or_else(||"Черновик больше недоступен".to_owned())?;
            plan.create(a.playback.inspection(),draft,a.project_revision,&path).map_err(|error|{
                use native_window_rig_demo::{draft_copy_session::CopyError,draft_copy_create::Reason};
                let source_issue=matches!(&error,CopyError::Snapshot(_)|CopyError::Path(_)|CopyError::Write(native_window_rig_demo::draft_copy_create::Failure{reason:Reason::Snapshot(_)|Reason::SourceChanged,..}));
                let created=matches!(&error,CopyError::Write(native_window_rig_demo::draft_copy_create::Failure{created_directory:true,..}));
                let mut message=copy_error_text(error);
                if source_issue {message.push_str(&format!("\n\nОткрытый проект (источник ресурсов):\n{}",a.project_path.display()));}
                if created {message.push_str(&format!("\n\nНезавершённая папка:\n{}",path.display()));}
                message
            })
        });
        match result {
            Ok(copy)=>{let extra=if copy.leftover_staging().is_some(){"\nВ папке остался .partial — это ссылка на тот же файл копии, не редактируйте его."}else{""};let next=if native {"Откройте копию повторно в экспериментальном инспекторе. Прежний WebView её не откроет."}else{"Откройте копию в прежнем приложении для проверки."};copy_notice(false,&format!("Копия создана:\n{}\n\nИсходный проект не перезаписан. {next}{extra}",copy.path().display()));},
            Err(error)=>copy_notice(true,&format!("{error}\n\nИсходный проект не перезаписан.")),
        }
        return true;
    }
    #[cfg(surface)]
    if e.kind==45 && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") && windows[index].view.fixture_mode {
        if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()) || (w.view.active_tab==Some(101)&&w.view.text.borrow().focused())) {set_project_status("Сначала завершите ввод в текстовом поле.");return true;}
        if PROJECT_ANIMATION.with(|s|s.borrow().is_none()) {set_project_status("Панель ручных входов доступна для анимированного проекта.");return true;}
        if workspace.dragging().is_some() {set_project_status("Сначала завершите перетаскивание вкладки.");return true;}
        let view=&mut windows[index].view;view.manual_panel=!view.manual_panel;view.manual_press=None;view.list_press=None;view.canvas_press=None;unsafe{host_capture(0)};windows[index].dirty=true;return true;
    }
    #[cfg(surface)]
    if windows[index].view.manual_panel && windows[index].view.fixture_mode {
        if matches!(e.kind,2|6|7|38) {if windows[index].view.manual_press.take().is_some(){unsafe{host_capture(0)};}}
        let panel_data=PROJECT_ANIMATION.with(|slot|{let slot=slot.borrow();let a=slot.as_ref()?;let controls=a.playback.manual_controls();let panel=manual_panel::Panel::new(manual_panel_bounds(&windows[index].view),controls.len(),windows[index].view.manual_scroll.get())?;Some((panel,controls,a.project_revision,a.running&&!a.failed))});
        if let Some((panel,controls,revision,running))=panel_data {
            if e.kind==24 && manual_panel_bounds(&windows[index].view).contains(e.x as f32,e.y as f32) {windows[index].view.manual_scroll.set(panel.scroll(e.start.saturating_mul(3)));windows[index].view.manual_press=None;unsafe{host_capture(0)};windows[index].dirty=true;return true;}
            if e.kind==3 && manual_panel_bounds(&windows[index].view).contains(e.x as f32,e.y as f32) {
                if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()) || (w.view.active_tab==Some(101)&&w.view.text.borrow().focused())) {set_project_status("Сначала завершите ввод в текстовом поле.");return true;}
                let mut press=panel.hit(&controls,e.x as f32,e.y as f32).and_then(|hit|controls.iter().find(|c|c.name==hit.name).map(|c|{let track=if hit.action==manual_panel::Action::Slider{panel.slider_rect(&controls,&hit.name)}else{None};ManualPress{hit,revision,value:c.value,track}}));
                if let Some(p)=press.as_mut(){if p.hit.action==manual_panel::Action::Slider {if manual_slider_update(&panel,&controls,revision,running,p,e.x as f32).is_err(){press=None;}else{for w in windows.iter_mut(){w.dirty=true;}}}}
                windows[index].view.manual_press=press;if windows[index].view.manual_press.is_some(){unsafe{host_capture(1)};}return true;
            }
            if matches!(e.kind,4|5) && windows[index].view.manual_press.as_ref().is_some_and(|p|p.hit.action==manual_panel::Action::Slider) {
                let mut press=windows[index].view.manual_press.take().expect("slider capture");
                let editing=windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()) || (w.view.active_tab==Some(101)&&w.view.text.borrow().focused()));
                let valid=!editing&&manual_slider_update(&panel,&controls,revision,running,&mut press,e.x as f32).is_ok();
                if valid {for w in windows.iter_mut(){w.dirty=true;}if let Some(status)=manual_status(){set_project_status(status);}}
                if valid && e.kind==4 {windows[index].view.manual_press=Some(press);}else{unsafe{host_capture(0)};}return true;
            }
            if e.kind==5 && windows[index].view.manual_press.is_some() {
                let pressed=windows[index].view.manual_press.take();unsafe{host_capture(0)};let hit=panel.hit(&controls,e.x as f32,e.y as f32);
                if let (Some(old),Some(hit))=(pressed,hit) {if old.hit==hit && old.revision==revision && running && controls.iter().any(|c|c.name==hit.name && c.value==old.value) && !windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()) || (w.view.active_tab==Some(101)&&w.view.text.borrow().focused())) {
                    MANUAL_SELECTION.with(|s|*s.borrow_mut()=Some(hit.name));
                    if hit.action!=manual_panel::Action::Select {let kind=match hit.action {manual_panel::Action::Down=>42,manual_panel::Action::Up=>41,manual_panel::Action::Reset=>43,_=>unreachable!()};if let Err(error)=manual_shortcut(kind,false){set_project_status(error);}}
                    else if let Some(status)=manual_status(){set_project_status(status);}
                    for window in windows.iter_mut(){window.dirty=true;}
                }}return true;
            }
        }
    }
    #[cfg(surface)]
    {
        use inspector_coordinator::Outcome;
        // The experimental route is opt-in and only active while the matching
        // inspector area and selected animation are actually renderable.
        let geometry=project_list(&windows[index].view).and_then(|(panel,_)|{
            let full=project_panel_bounds(&windows[index].view);let window=rect(0.,0.,windows[index].view.width.max(0) as f32,windows[index].view.height.max(0) as f32);
            if full.height-panel.height<260.{return None;}inspector_surface_plan::viewport(full,panel,window).map(|vp|(vp,window))
        });
        // Never silently discard another window's in-progress text merely
        // because the user clicks a second inspector. Finish or cancel it first.
        let other_edit=windows.iter().any(|w|w.id!=e.window_id && w.view.inspector.borrow().as_ref().is_some_and(|c|c.active()));
        let project_click=matches!(e.kind,3|5) && windows[index].view.fixture_mode && {
            let view=&windows[index].view;let x=e.x as f32;let y=e.y as f32;
            project_panel_bounds(view).contains(x,y) || view.layout().0.clip(2).is_some_and(|scene|scene.contains(x,y))
        };
        if other_edit && (project_click || matches!(e.kind,30|31)) {
            if let Some(c)=windows[index].view.inspector.borrow_mut().as_mut(){c.note_error("other window editing");}
            set_project_status("Завершите ввод в другом окне: Enter применяет, Esc отменяет.");windows[index].dirty=true;return true;
        }
        let outcome={let owner=&windows[index];let mut state=owner.view.inspector.borrow_mut();
            if owner.view.manual_panel {None} else if let Some(coordinator)=state.as_mut(){
                if e.kind==2 {let _=coordinator.geometry_changed();None}
                else if e.kind==1 {coordinator.cancel();None}
                else if matches!(e.kind,6|7|38) {let _=coordinator.suspend();if e.kind!=38{unsafe{host_text_focus(0)};}None}
                else if e.kind==37 {if coordinator.active(){unsafe{host_text_focus(1)};}None}
                else if let Some((viewport,window))=geometry {
                    PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let Some(a)=slot.as_mut().filter(|a|a.running&&!a.failed&&a.playback.selected_id().is_some()) else{coordinator.cancel();return None;};
                        PROJECT_STATIC.with(|project|{let mut project=project.borrow_mut();
                            let result=coordinator.event(e,a,owner,&mut project,viewport,window).and_then(|result|if matches!(result,Outcome::NeedsFieldChange(_)) && e.kind==3 {coordinator.change_field(e,a,owner,&mut project,viewport,window)}else{Ok(result)});
                            Some((result,coordinator.active()))})})
                }else{let _=coordinator.suspend();None}
            }else{None}
        };
        if let Some((result,active))=outcome {
            match result {
                Ok(Outcome::Ignored)=>{},
                Ok(Outcome::Outside{published})=>{unsafe{host_text_focus(0)};if published{cancel_inspectors(windows);unsafe{host_select(e.window_id)};}for w in windows.iter_mut(){w.dirty=true;}},
                Ok(result) => {
                    if matches!(result,Outcome::Closed{published:true}) {cancel_inspectors(windows);unsafe{host_select(e.window_id)};}
                    if active && e.kind==5 { // acquire keyboard/IME only after a confirmed click
                        for w in windows.iter_mut().filter(|w|w.id!=e.window_id) {let mut other=w.view.inspector.borrow_mut();if let Some(c)=other.as_mut(){if c.active(){if unsafe{host_select(w.id)}!=0{unsafe{host_text_focus(0);host_capture(0)};}c.cancel();w.dirty=true;}}}
                        unsafe{host_select(e.window_id)};
                        if windows[index].view.active_tab==Some(101){windows[index].view.text.borrow_mut().blur();}
                        unsafe{host_text_focus(1)};
                    }
                    if e.kind==3 {unsafe{host_capture(1)};}else if e.kind==5 {unsafe{host_capture(0)};}
                    if !active {unsafe{host_text_focus(0)};}
                    for w in windows.iter_mut(){w.dirty=true;}return true;
                },
                Err(error)=>{if e.kind==5{unsafe{host_capture(0)};}if !active{unsafe{host_text_focus(0)};}if let Some(c)=windows[index].view.inspector.borrow_mut().as_mut(){c.note_error(&error);}set_project_status(format!("Инспектор: {error}"));eprintln!("inspector: {error}");for w in windows.iter_mut(){w.dirty=true;}return true;}
            }
        }
    }
    #[cfg(surface)]
    if matches!(e.kind,32|33) && windows[index].view.active_tab==Some(101) && windows[index].view.text.borrow().focused() {
        windows[index].view.event(e);windows[index].dirty=true;return true;
    }
    #[cfg(surface)]
    if matches!(e.kind,32|33) && windows[index].view.inspector.borrow().is_some() {
        // Do not turn a text field's Ctrl+Z into a project undo. Local text
        // undo is not implemented yet; while editing this is a safe no-op.
        if windows.iter().any(|w|w.view.inspector.borrow().as_ref().is_some_and(|c|c.active())){return true;}
        let result=PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let Some(a)=slot.as_mut().filter(|a|a.running&&!a.failed) else{return Ok(false)};
            let Some(stage)=a.stage_history(e.kind==32)? else{return Ok(false)};
            PROJECT_STATIC.with(|source|{let mut source=source.borrow_mut();a.publish_history(&stage,&windows[index],&mut source)?;Ok::<_,String>(true)})
        });
        match result {Ok(true)=>{reveal_selection(windows,e.window_id);},Ok(false)=>{},Err(error)=>{set_project_status(format!("История инспектора: {error}"));eprintln!("inspector history: {error}");}}
        for w in windows.iter_mut(){w.dirty=true;}return true;
    }
    if e.kind==1 {workspace.cancel();let w=&mut windows[index];
        #[cfg(surface)] {w.view.list_press=None;w.view.canvas_press=None;}
        w.view.router.cancel_all();if w.view.active_tab==Some(101){w.view.text.borrow_mut().blur();}unsafe{host_capture(0);host_text_focus(0);host_hide()};w.visible=false;w.dirty=false;w.stats.reset();w.api_timings.reset();sync_tabs(windows,workspace);return true;}
    #[cfg(surface)]
    if e.kind==6 || e.kind==7 || e.kind==2 || e.kind==38 {let view=&mut windows[index].view;let captured=view.list_press.take().is_some() | view.canvas_press.take().is_some();if captured{unsafe{host_capture(0)};}}
    #[cfg(surface)]
    if e.kind==24 && !windows[index].view.manual_panel {
        let view=&mut windows[index].view;
        if let Some((panel,list))=project_list(view) {if panel.contains(e.x as f32,e.y as f32) {
            let count=PROJECT_ANIMATION.with(|slot|slot.borrow_mut().as_mut().map(|a|a.playback.preview_visibility().row_count()).unwrap_or(0));
            view.list_scroll.set(list.scroll(e.start.saturating_mul(3),count));if view.list_press.take().is_some(){unsafe{host_capture(0)};}windows[index].dirty=true;return true;
        }}
    }
    #[cfg(surface)]
    if !windows[index].view.manual_panel && (e.kind==3 || (e.kind==5 && windows[index].view.list_press.is_some())) {
        let view=&mut windows[index].view;
        let hit=project_list(view).and_then(|(_,list)|list.hit(e.x as f32,e.y as f32));
        if e.kind==3 {if let Some(hit)=hit {
            if view.active_tab==Some(101) && view.text.borrow().focused(){view.text.borrow_mut().blur();unsafe{host_text_focus(0)};}
            let rev=PROJECT_ANIMATION.with(|slot|slot.borrow_mut().as_mut().map(|a|a.playback.preview_visibility().rows_revision()).unwrap_or(0));
            view.list_press=Some((hit,rev));unsafe{host_capture(1)};return true;
        }}
        else {
            let pressed=view.list_press.take();unsafe{host_capture(0)};
            let rev=PROJECT_ANIMATION.with(|slot|slot.borrow_mut().as_mut().map(|a|a.playback.preview_visibility().rows_revision()).unwrap_or(0));
            let confirmed=pressed.is_some_and(|(target,old_rev)|Some(target)==hit && old_rev==rev);
            if confirmed {if let Some(hit)=hit {PROJECT_ANIMATION.with(|slot| {if let Some(a)=slot.borrow_mut().as_mut() {
                let v=a.playback.preview_visibility();match hit {native_ui_core::object_list::Hit::Select(i)=>{v.select_row(i);},native_ui_core::object_list::Hit::Toggle(i)=>{v.toggle_row(i);},native_ui_core::object_list::Hit::Expand(i)=>{v.expand_row(i);}}
            }});}}
            for w in windows.iter_mut(){w.dirty=true;}
            if confirmed && matches!(hit,Some(native_ui_core::object_list::Hit::Select(_)|native_ui_core::object_list::Hit::Expand(_))) {reveal_selection(windows,e.window_id);}return true;
        }
    }
    #[cfg(surface)]
    if e.kind==3 && e.start!=0 && windows[index].view.fixture_mode {
        let view=&mut windows[index].view;let (layout,_)=view.layout();
        let inside=layout.clip(2).is_some_and(|r|r.contains(e.x as f32,e.y as f32));
        let ready=PROJECT_ANIMATION.with(|slot|slot.borrow().as_ref().is_some_and(|a|a.running && !a.failed));
        if inside && ready {
            if view.active_tab==Some(101) && view.text.borrow().focused(){view.text.borrow_mut().blur();unsafe{host_text_focus(0)};}
            view.canvas_press=Some((e.x,e.y));unsafe{host_capture(1)};return true;
        }
    }
    #[cfg(surface)]
    if e.kind==5 && windows[index].view.canvas_press.is_some() {
        let (x,y)=windows[index].view.canvas_press.take().unwrap();unsafe{host_capture(0)};
        if (e.x as i64-x as i64).abs()<=6 && (e.y as i64-y as i64).abs()<=6 && select_canvas_at(e.window_id,&windows[index].view,e.x,e.y) {for w in windows.iter_mut(){w.dirty=true;}reveal_selection(windows,e.window_id);}
        return true;
    }
    if e.kind==7 || e.kind==6 {workspace.cancel();sync_tabs(windows,workspace);}
    if e.kind==7 {let w=&mut windows[index];w.view.text_dragging=false;w.minimized=true;w.stats.reset();w.api_timings.reset();w.view.router.cancel_all();if w.view.active_tab==Some(101){w.view.text.borrow_mut().blur();}unsafe{host_capture(0);host_text_focus(0)};}
    if e.kind==8 {let w=&mut windows[index];w.minimized=false;w.stats.reset();w.api_timings.reset();w.view.refresh_size();w.dirty=true;}
    if e.kind==3 {
        let (layout,_)=windows[index].view.layout();
        if let Some(native_ui_core::Hit::Target(id))=layout.hit_test(e.x as f32,e.y as f32) {
            if windows[index].view.tabs.contains(&id) && workspace.begin(group(e.window_id),id).is_ok() {
                for w in windows.iter_mut(){w.view.reset_motion();w.dirty=true;}
                if windows[index].view.active_tab==Some(101){windows[index].view.text.borrow_mut().blur();}unsafe{host_text_focus(0);host_capture(1)};return true;
            }
        }
    }
    if workspace.dragging().is_some() && (e.kind==4 || e.kind==5) {
        let (mut id,mut x,mut y)=(e.window_id,e.x,e.y);
        let target=if unsafe{host_tab_target(&mut id,&mut x,&mut y)}!=0 {tab_target(windows,id,x,y)}else{None};
        let _=workspace.set_preview(target);
        for w in windows.iter_mut(){w.view.hint=workspace.preview().filter(|t|t.group==group(w.id)).map(|t|t.index);w.dirty=true;}
        if e.kind==5 {
            if workspace.preview().is_some() {let _=workspace.commit();}
            else if unsafe{host_drop_outside(e.window_id,e.x,e.y)}!=0 {
                // Create the OS window first. Publish the group/membership only
                // if both creation and the transactional move succeed.
                let new_id=unsafe{host_open_child_at(e.window_id,e.x,e.y)};
                if new_id==0 {workspace.cancel();}
                else if workspace.commit_new_group(group(new_id)).is_ok() {let child=WindowView::new(new_id,windows[0].view.text.clone());
                    #[cfg(surface)] let child={let mut child=child;child.view.fixture_mode=windows[0].view.fixture_mode;child};
                    windows.push(child);}
                else {unsafe{host_destroy_window(new_id)};}
            } else {workspace.cancel();}
            unsafe{host_capture(0)};sync_tabs(windows,workspace);
        }
        return true;
    }
    let w=&mut windows[index];w.dirty |= w.view.event(e);true
}
#[cfg(surface)]
type UiMetrics=native_window_rig_demo::diagnostic_log::CsvLog<std::io::BufWriter<std::fs::File>>;

/* Called only from the main loop or, while it waits in SDL, from the guarded
 * main-thread expose watch. Never pump or dispatch SDL events here. */
#[cfg(surface)]
fn surface_frame(windows:&mut [WindowView],demo:&mut native_window_rig_demo::Demo,started:Instant,
                 next_tick:&mut Instant,sim_active:bool,metrics:&mut Option<UiMetrics>)->Result<bool,String> {
    let now=Instant::now();let mut animating=false;
    for w in windows.iter_mut().filter(|w|w.active()) {
        if let Some(start)=w.view.motion_start {
            w.dirty=true;
            if now.saturating_duration_since(start)>=TAB_MOTION {w.view.reset_motion();}else{animating=true;}
        }
    }
    let fixture_active=sim_active && !PROJECT_PREVIEW.load(std::sync::atomic::Ordering::Relaxed) && windows.iter().any(|w|w.active() && w.view.fixture_mode);
    FIXTURE_MOTION.with(|slot|->Result<(),String>{
        if let Some(animation)=slot.borrow_mut().as_mut() {
            if animation.running && !fixture_active {animation.rig.pause()?;animation.running=false;}
            else if !animation.running && fixture_active {animation.rig.play()?;animation.running=true;}
            if fixture_active && now>=*next_tick {
                let deltas=animation.rig.deltas(now.duration_since(started).as_secs_f64())?;
                let scene=FIXTURE_GEOMETRY.get().expect("fixture loaded").as_ref().map_err(|e|e.clone())?;
                animation.points=native_window_rig_demo::fixture_preview::animated_points(scene,&deltas)?;
                animation.revision=animation.revision.checked_add(1).ok_or("fixture revision exhausted")?;
            }
        }
        Ok(())
    })?;
    let project_active=sim_active && windows.iter().any(|w|w.active() && w.view.fixture_mode);
    PROJECT_ANIMATION.with(|slot|->Result<(),String>{
        if let Some(a)=slot.borrow_mut().as_mut() {
            // Covers frame scheduling and draining host input queues before a
            // future synchronous edit transaction. No candidate is retained
            // across this call by the current application.
            a.host_epoch.invalidate();
            // Drain even while views are hidden so a paused view does not
            // silently lose network events. A bounded backlog fails explicitly.
            if !a.failed {
                let elapsed=now.saturating_duration_since(a.started).as_secs_f64();
                let incoming=(||->Result<Option<String>,String>{
                    if let Some(worker)=&a.twitch {for _ in 0..32 {match worker.try_recv() {
                        Ok(native_window_rig_demo::twitch_worker::WorkerEvent::Notification(packet))=>a.playback.ingest_twitch_bytes(0,&packet,elapsed)?,
                        Ok(native_window_rig_demo::twitch_worker::WorkerEvent::Error(error))=>return Ok(Some(error)),
                        Ok(_)=>return Err("Twitch: неожиданный статус после подключения".into()),
                        Err(std::sync::mpsc::TryRecvError::Empty)=>break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected)=>return Ok(Some("соединение остановлено".into())),
                    }}}Ok(None)
                })();
                match incoming {
                    Ok(Some(reason))=>{a.twitch.take();a.playback.disconnect_twitch();set_project_status(format!("Twitch не подключён: {reason}"));PROJECT_INFO_NOTICE.with(|slot|*slot.borrow_mut()=Some(format!("Twitch отключён: {reason}\n\nАнимация продолжится без событий Twitch. Для повторного входа откройте проект заново.")));}
                    Ok(None)=>{},
                    Err(e)=>{set_project_status(format!("Анимация остановлена: {e}"));a.failed=true;a.diagnostic_sample=None;a.mouse.take();a.microphone.take();a.trackers.clear();a.twitch.take();PROJECT_ANIMATION_ERROR.with(|slot|*slot.borrow_mut()=Some(format!("Анимация остановлена; сохранён последний кадр. {e}")));}
                }
            }
            // Autosave check: only with a schedule (preference on). The dirty test runs
            // only when the schedule is due, so idle frames stay cheap.
            #[cfg(surface)]
            if a.autosave.is_some() {
                let now_ms=u64::try_from(now.saturating_duration_since(a.started).as_millis()).unwrap_or(u64::MAX);
                let revision=a.project_revision;
                let dirty=|| a.copy_origin.as_ref().zip(a.editor_draft.as_ref()).is_some_and(|(origin,draft)|origin.differs_from(draft));
                let due=a.autosave.as_mut().is_some_and(|schedule|schedule.tick(now_ms,revision,dirty));
                if due {
                    match a.autosave_attempt() {
                        // Same rule as Ctrl+S: after one overwrite the window still shows the
                        // pre-save state, so later edits are not written until reopen.
                        Ok(())=>{a.autosave=None;set_project_status("Автосохранение: проект записан в формате WebView. Правки после этого не сохраняются автоматически: переоткройте проект.");},
                        Err(error)=>set_project_status(format!("Автосохранение не выполнено: {error}")),
                    }
                }
            }
            if a.running && !project_active {a.playback.pause()?;a.running=false;}
            else if !a.running && project_active && !a.failed {a.playback.play()?;a.running=true;}
            if project_active && !a.failed && now>=*next_tick {
                let elapsed=now.saturating_duration_since(a.started).as_secs_f64();
                let cost_started=Instant::now();let result=(|| {
                    a.sample_frame_inputs(windows.first().map(mouse_window),elapsed)?;
                    a.playback.prepare(elapsed,Default::default())
                })();
                match result {
                    Ok(frame)=>{
                        a.costs.record(frame.cost,cost_started.elapsed().as_secs_f64()*1000.);
                        if let Some(sample)=a.diagnostic_sample.take(){
                            let report=match native_window_rig_demo::playback_diagnostics::compare(&sample,&frame.points){
                                Ok(d)=>format!("За один тик CPU: переместилось {} из {} вершин; изменились атрибуты {} вершин. Ноль за один тик не исключает редкую анимацию. Маски, GPU и изображение не сравниваются.",d.moved,d.vertices,d.attributes),
                                Err(e)=>format!("Сравнение кадров недоступно: {e}"),
                            };PROJECT_DIAGNOSTIC_NOTICE.with(|slot|*slot.borrow_mut()=Some(report));
                        }
                        a.frame=frame;a.revision=a.revision.checked_add(1).ok_or("project frame revision exhausted")?;
                    }
                    Err(e)=>{set_project_status(format!("Анимация остановлена: {e}"));a.failed=true;a.diagnostic_sample=None;a.mouse.take();a.microphone.take();a.trackers.clear();a.twitch.take();PROJECT_ANIMATION_ERROR.with(|slot|*slot.borrow_mut()=Some(format!("Анимация остановлена; сохранён последний кадр. {e}")));}
                }
            }
        }Ok(())
    })?;
    if sim_active && now>=*next_tick {
        let pose=demo.tick(now.duration_since(started).as_secs_f64())?;
        for w in windows.iter_mut().filter(|w|w.active()) {w.view.pose_x=pose;w.dirty=true;}
        *next_tick=now+Duration::from_nanos(16_666_667);
    }
    // Explicit opt-in until real-device rendering, input and parity are
    // verified. Publication covers all windows before any one is drawn.
    if std::env::var("NATIVE_WINDOW_MASKS").as_deref()==Ok("1") && windows.iter().any(|w|w.active()&&w.dirty&&w.view.fixture_mode) {
        PROJECT_ANIMATION.with(|slot|{if let Some(a)=slot.borrow_mut().as_mut().filter(|a|!a.window_masks_failed){
            if let Err(reason)=a.publish_window_masks(windows){a.disable_window_masks(&reason);for w in windows.iter_mut(){w.dirty=true;}}
        }});
    }
    for w in windows.iter_mut().filter(|w|w.active() && w.dirty) {
        if unsafe{host_select(w.id)}==0 {return Err("window disappeared".into());}
        unsafe{host_gpu_reset_timings()};
        let draw_start=Instant::now();let drawn=w.view.draw()?;
        let end=Instant::now();
        let(mut acquire,mut present)=(-1.,-1.);unsafe{host_gpu_timings(&mut acquire,&mut present)};
        w.api_timings.record(acquire,present);
        if let Some(report)=w.stats.record(end.duration_since(started),end.duration_since(draw_start),drawn) {
            if let Some(log)=metrics.as_mut() {log.sample(end.duration_since(started).as_secs_f64(),w.id,report).map_err(|e|format!("metrics write failed: {e}"))?;}
            let(a,p)=w.api_timings.take();
            let value=|v:Option<f64>|v.map(|x|format!("{x:.2}")).unwrap_or_else(||"n/a".into());
            let backend=unsafe{std::ffi::CStr::from_ptr(host_gpu_backend())}.to_string_lossy();
            let visibility=if w.view.fixture_mode {PROJECT_ANIMATION.with(|p|p.borrow_mut().as_mut().and_then(|a|a.playback.preview_visibility().status()).unwrap_or_default())}else{String::new()};
            let autosave=if w.view.fixture_mode {autosave_title_status()} else {String::new()};
            let visibility=match (autosave.is_empty(),visibility.is_empty()) {(true,_)=>visibility,(false,true)=>autosave,(false,false)=>format!("{autosave} | {visibility}")};
            let manual=if w.view.fixture_mode && std::env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()==Ok("1") {manual_status().or_else(||PROJECT_ANIMATION.with(|p|p.borrow().as_ref().and_then(|a|if a.playback.manual_controls().is_empty(){None}else{Some("Ctrl+PgUp/PgDn: ручной вход".to_owned())}))).map(|s|format!("{s} | ")).unwrap_or_default()}else{String::new()};
            let title=format!("{}{}{}{} | {} {}| Window {} | present {:.1}/s | draw avg/max {:.2}/{:.2} ms | acquire {} ms | present {} ms | retries {}",manual,visibility,if visibility.is_empty(){""}else{" | "},BUILD_VERSION,backend,if w.view.fixture_mode && PROJECT_ANIMATION.with(|p|p.borrow().as_ref().is_some_and(|a|a.failed)) {"PROJECT ANIMATION STOPPED "} else if w.view.fixture_mode && PROJECT_ANIMATION.with(|p|p.borrow().is_some()) {"PROJECT ANIMATION (LIMITED) "} else if w.view.fixture_mode && PROJECT_STATIC.with(|p|p.borrow().is_some()) {"PROJECT STATIC (NO ANIMATION) "} else if w.view.fixture_mode && PROJECT_PREVIEW.load(std::sync::atomic::Ordering::Relaxed) {"PROJECT REST (NO ASSETS) "} else if w.view.fixture_mode {"MESH STATES + TEXTURES "} else {""},w.id,report.presents_per_second,report.mean_draw_ms,report.max_draw_ms,value(a),value(p),report.retries);
            if let Ok(title)=std::ffi::CString::new(title) {unsafe{host_set_title(title.as_ptr())};}
        }
        w.dirty=!drawn;
    }
    Ok(animating)
}
#[cfg(surface)]
struct LiveFrame<'a> {
    windows:&'a mut [WindowView],demo:&'a mut native_window_rig_demo::Demo,started:Instant,
    next_tick:&'a mut Instant,sim_active:bool,metrics:&'a mut Option<UiMetrics>,error:Option<String>,
}
#[cfg(surface)]
extern "C" fn live_frame_callback(userdata:*mut std::ffi::c_void,id:u32) {
    // C guards recursion and thread identity. The state lives only during the
    // synchronous host_event_live call; do not unwind through the C boundary.
    let state=unsafe{&mut *(userdata.cast::<LiveFrame<'_>>())};
    if state.error.is_some() || !state.sim_active || Instant::now()<*state.next_tick {return;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(w)=state.windows.iter_mut().find(|w|w.id==id && w.active()) {
            if unsafe{host_select(w.id)}!=0 {w.view.refresh_size();w.dirty=true;}
        }
        surface_frame(state.windows,state.demo,state.started,state.next_tick,state.sim_active,state.metrics).map(|_|())
    }));
    state.error=match result {Ok(Ok(()))=>None,Ok(Err(e))=>Some(e),Err(_)=>Some("panic in live window redraw".into())};
}
fn main()->Result<(),String> {
    // This path does not initialize SDL, GPU, or any project-saving subsystem.
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s|s=="--build-version") {
        if args.len()!=1 {return Err("usage: --build-version".into());}
        println!("{BUILD_VERSION}");return Ok(());
    }
    if args.first().is_some_and(|s|s=="--fixture-check") {
        if args.len()!=1 {return Err("usage: --fixture-check".into());}
        #[cfg(surface)]
        if FIXTURE_RGBA.len()!=100*64*64*4 || FIXTURE_RGBA[3]!=0 || FIXTURE_RGBA[(32*64+32)*4+3]!=255 {return Err("fixture texture bytes invalid".into());}
        let fixture=native_window_rig_demo::fixture_preview::bundled()?;
        let projected=native_window_rig_demo::fixture_preview::project(&fixture,[800.,600.],native_window_rig_demo::fixture_preview::Panel{x:320.,y:0.,width:480.,height:600.})?;
        println!("Fixture geometry: meshes={}, triangles={}, projected vertices={}; no textures, scripts, poses, GPU or files tested",fixture.meshes,fixture.triangles.len()/3,projected.len());
        return Ok(());
    }
    if args.first().is_some_and(|s|s=="--animation-check") {
        if args.len()!=2 {return Err("usage: --animation-check <file.yappy.json>".into());}
        let path=std::path::Path::new(&args[1]);let inspection=native_window_rig_demo::project_inspect::inspect_file(path).map_err(|e|format!("project inspection: {e:?}"))?;
        let scene=std::rc::Rc::new(native_window_rig_demo::static_project::from_inspection_at(&inspection,Some(path))?);
        let mut playback=native_window_rig_demo::project_playback::ProjectPlayback::new(scene,inspection)?;
        let mut first=playback.prepare(0.,Default::default())?;playback.commit_frame_masks(&mut first)?;
        let second=playback.prepare(std::f64::consts::PI/6.,Default::default())?;
        let changed=first.points.iter().zip(&second.points).filter(|(a,b)|a.x!=b.x||a.y!=b.y).count();
        println!("Limited animation CPU check: draws={}, vertices={}, changed={}; no live audio, network, GUI, GPU or file modifications",second.order.len(),second.points.len(),changed);return Ok(());
    }
    if args.first().is_some_and(|s|s=="--motion-check") {
        if args.len()!=2 {return Err("usage: --motion-check <file.yappy.json>".into());}
        let inspection=native_window_rig_demo::project_inspect::inspect_file(std::path::Path::new(&args[1])).map_err(|e|format!("project inspection: {e:?}"))?;
        let mut motion=native_window_rig_demo::project_motion::ProjectMotion::from_inspection(&inspection)?;
        let first=motion.tick(0.,Default::default())?;let next=motion.tick(1.,Default::default())?;
        println!("Experimental rig evaluation only: objects={}, watched objects={}, diagnostics at t=0: {}, t=1: {}",next.objects.len(),next.vars.len(),first.diagnostics.len(),next.diagnostics.len());
        for d in first.diagnostics.iter().chain(next.diagnostics.iter()) {eprintln!("rig diagnostic: {d}");}
        println!("Default inputs only; modules, input adapters, module physics and rendering are not tested. No files modified.");
        return Ok(());
    }
    if args.first().is_some_and(|s|s=="--static-check") {
        if args.len()!=2 {return Err("usage: --static-check <file.yappy.json>".into());}
        let inspection=native_window_rig_demo::project_inspect::inspect_file(std::path::Path::new(&args[1])).map_err(|e|format!("project inspection: {e:?}"))?;
        let scene=native_window_rig_demo::static_project::from_inspection_at(&inspection,Some(std::path::Path::new(&args[1])))?;
        println!("Static sprites and meshes: draws={}, unique images={}, vertices={}; no animation, GPU or project files modified",scene.draws.len(),scene.images.len(),scene.geometry.triangles.len());return Ok(());
    }
    if args.first().is_some_and(|s|s=="--inspect-project" || s=="--inspect-meshes" || s=="--inspect-sidecar" || s=="--inspect-images") {
        if args.len()!=2 {return Err("usage: --inspect-project|--inspect-meshes|--inspect-sidecar|--inspect-images <file.yappy.json>".into());}
        let data=native_window_rig_demo::project_inspect::inspect_file(std::path::Path::new(&args[1]))
            .map_err(|e|format!("read-only project inspection failed: {e:?}"))?;
        let s=data.summary();
        println!("Read-only JSON inspection: format={:?}, objects={}, modules={}, sidecar references={}, inline references={}",s.version,s.objects,s.modules,s.sidecar_references,s.inline_references);
        if args[0]=="--inspect-meshes" {
            let mesh=data.inspect_meshes().map_err(|e|format!("mesh topology inspection failed: {e:?}"))?;
            println!("Schema-1 mesh topology only: meshes={}, meshless objects skipped={}, vertices={}, triangles={}",mesh.meshes,mesh.skipped_objects,mesh.vertices,mesh.triangles);
            println!("Rest topology only: artPose, dynamic deformation, transforms and scripts were not evaluated.");
        }
        if args[0]=="--inspect-sidecar" {
            let r=data.inspect_sidecar(std::path::Path::new(&args[1])).map_err(|e|format!("sidecar inspection failed: {e:?}"))?;
            println!("Read-only sidecar: index present={}, candidate asset IDs={}, indexed entries={}, referenced in index={}, absent from index={}, unreferenced entries={}, matching sizes={}, missing files={}, size mismatches={}",
                r.index_present,r.unique_references,r.indexed,r.referenced_in_index,r.missing_from_index,r.unreferenced_entries,r.matching_files,r.missing_files,r.wrong_size_files);
            println!("References include unknown object fields; matching sizes do not verify contents or actual usability.");
        }
        if args[0]=="--inspect-images" {
            let images=native_window_rig_demo::project_images::project_pngs(&data,Some(std::path::Path::new(&args[1]))).map_err(|e|format!("embedded image inspection failed: object {}: {}",e.object,e.reason))?;
            println!("Read-only image decoding: objects with images={}, unique images={}, decoded RGBA bytes={}; static PNG/JPEG/WebP/BMP, embedded or indexed sidecar",images.images.iter().filter(|v|v.is_some()).count(),images.unique,images.decoded_bytes);
        } else {println!("No asset contents opened.");}
        println!("No project saved, model rendered, compatibility established, or modules evaluated.");
        return Ok(());
    }
    #[cfg(surface)]
    let project_preview=if args.first().is_some_and(|s|s=="--preview-project" || s=="--preview-check") {
        if args.len()!=2 {return Err("usage: --preview-project|--preview-check <file.yappy.json>".into());}
        let geometry=native_window_rig_demo::fixture_preview::from_file(std::path::Path::new(&args[1]))?;
        println!("Rest geometry only: meshes={}, triangles={}; textures, poses, scripts, modules and assets are not rendered or evaluated; no project files changed",geometry.meshes,geometry.triangles.len()/3);
        if args[0]=="--preview-check" {return Ok(());}
        PROJECT_SOURCE.with(|source|source.borrow_mut().replace(geometry));
        PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);
        true
    } else {false};
    #[cfg(surface)]
    let metrics_path={
        let matches:Vec<_>=args.iter().enumerate().filter(|(_,s)|*s=="--metrics-csv").map(|(i,_)|i).collect();
        if matches.len()>1 {return Err("--metrics-csv may be specified only once".into());}
        if let Some(&i)=matches.first() {
            Some(args.get(i+1).filter(|p|!p.is_empty() && !p.to_string_lossy().starts_with("--")).ok_or("--metrics-csv requires a new output file")?.clone())
        } else {None}
    };
    #[cfg(windows)]
    if args.first().is_some_and(|s|s=="--launcher-migration-test") {
        if args.len()!=1 {return Err("usage: --launcher-migration-test".into());}
        println!("launcher migration: {:?}",launcher::migrate_current_program().map_err(|e|format!("launcher migration: {e}"))?);
        return Ok(());
    }
    #[cfg(all(windows,surface))]
    if !project_preview {if let Err(e)=launcher::migrate_current_program() {eprintln!("DX12 launcher could not be created: {e}");}}
    #[cfg(all(windows,not(surface)))]
    if let Err(e)=launcher::migrate_current_program() {eprintln!("DX12 launcher could not be created: {e}");}
    let main_id=unsafe {host_open()};
    if main_id==0 {unsafe{host_close()};return Err("cannot open SDL window".into());}
    let _host=Host;
     #[cfg(surface)]
    let mut metrics=if let Some(path)=metrics_path {
        let file=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|format!("cannot create new metrics file: {e}"))?;
        Some(native_window_rig_demo::diagnostic_log::CsvLog::new(std::io::BufWriter::new(file)).map_err(|e|format!("cannot write metrics header: {e}"))?)
    } else {None};
    let text=std::rc::Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new("Привет")));
    let mut windows=vec![WindowView::new(main_id,text)];
    #[cfg(surface)]
    if project_preview {windows[0].view.fixture_mode=true;}
    let mut workspace=Workspace::default();workspace.add_group(group(main_id)).map_err(|e|format!("{e:?}"))?;
    for id in [101,102,103] {workspace.add_tab(group(main_id),id).map_err(|e|format!("{e:?}"))?;}
    sync_tabs(&mut windows,&workspace);
    #[cfg(not(surface))]
    if std::env::args().any(|arg|arg=="--smoke") {return smoke(&mut windows[0].view);}
    #[cfg(not(surface))]
    if std::env::args().any(|arg|arg=="--multi-smoke") {return multi_smoke(&mut windows,&mut workspace,main_id);}
    #[cfg(surface)]
    if std::env::args().any(|arg|arg.ends_with("smoke")) {return Err("software smoke not supported on surface".into());}
    #[cfg(surface)]
    let mut demo=native_window_rig_demo::Demo::new()?;
    #[cfg(surface)]
    let started=std::time::Instant::now();
    #[cfg(surface)]
    let mut next_tick=started;
    #[cfg(surface)]
    let mut sim_active=true;
    loop {
        #[cfg(surface)]
        let animating=surface_frame(&mut windows,&mut demo,started,&mut next_tick,sim_active,&mut metrics)?;
        #[cfg(surface)]
        if let Some((failed,message))=poll_pending_twitch(&mut windows) {
            unsafe{host_select(main_id)};
            if let Ok(message)=std::ffi::CString::new(message){unsafe{host_preview_notice(if failed{1}else{0},message.as_ptr())};}
        }
        #[cfg(surface)]
        if let Some(report)=PROJECT_DIAGNOSTIC_NOTICE.with(|slot|slot.borrow_mut().take()) {
            let text=format!("{}\n\n{report}",project_status());unsafe{host_select(main_id)};
            if let Ok(text)=std::ffi::CString::new(text){unsafe{host_preview_notice(0,text.as_ptr())};}
        }
        #[cfg(surface)]
        if let Some(message)=PROJECT_INFO_NOTICE.with(|slot|slot.borrow_mut().take()) {
            unsafe{host_select(main_id)};
            if let Ok(message)=std::ffi::CString::new(message){unsafe{host_preview_notice(0,message.as_ptr())};}
        }
        #[cfg(surface)]
        if let Some(message)=PROJECT_ANIMATION_ERROR.with(|slot|slot.borrow_mut().take()) {
            if let Ok(message)=std::ffi::CString::new(message){unsafe{host_preview_notice(1,message.as_ptr())};}
        }
        #[cfg(not(surface))]
        let animating={
            let now=Instant::now();let mut animating=false;
            for w in windows.iter_mut().filter(|w|w.active()) {
                if let Some(start)=w.view.motion_start {
                    w.dirty=true;
                    if now.saturating_duration_since(start)>=TAB_MOTION {w.view.reset_motion();}else{animating=true;}
                }
            }
            for w in windows.iter_mut().filter(|w|w.active() && w.dirty) {
                if unsafe{host_select(w.id)}==0 {return Err("window disappeared".into());}
                let drawn=w.view.draw()?;
                if drawn {unsafe{host_present()};}
                w.dirty=!drawn;
            }
            animating
        };
        #[cfg(not(surface))]
        let timeout=if animating {16} else if windows.iter().any(|w|w.active() && w.dirty){100}else{1000};
        #[cfg(surface)]
        let timeout=if !sim_active {1000} else {let remaining=next_tick.saturating_duration_since(std::time::Instant::now());
            (remaining.as_millis().saturating_add(1).min(if animating {16}else{1000})) as i32};
        let mut event=Event::default();
        #[cfg(not(surface))]
        let received=unsafe{host_event(&mut event,timeout)};
        #[cfg(surface)]
        let received={
            let mut frame=LiveFrame{windows:&mut windows,demo:&mut demo,started,next_tick:&mut next_tick,sim_active,metrics:&mut metrics,error:None};
            let received=unsafe{host_event_live(&mut event,timeout,live_frame_callback,(&mut frame as *mut LiveFrame<'_>).cast())};
            if let Some(error)=frame.error.take() {return Err(error);}
            received
        };
        if received!=0 {
            if !dispatch(&mut windows,&mut workspace,main_id,&event) {break;}
            #[cfg(surface)]
            {
                let active=windows.iter().any(WindowView::active);
                if active!=sim_active {
                    if active {demo.play()?;next_tick=std::time::Instant::now();} else {demo.pause()?;}
                    sim_active=active;
                }
            }
        }
    }
    for w in &mut windows {unsafe{host_select(w.id)};w.view.router.cancel_all();unsafe{host_capture(0)};}
    #[cfg(surface)] {unsafe{host_forget_project_gpu()};PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=None);PROJECT_PENDING.with(|slot|*slot.borrow_mut()=None);}
    Ok(())
}
#[cfg(not(surface))]
fn smoke(view:&mut View)->Result<(),String> {
    if unsafe{host_test_focus_clickthrough()}==0 {return Err("focus click-through not configured".into());}
    if view.width!=800 || view.height!=600 {return Err("unexpected test window size".into());}
    view.draw()?;
    let mut pixel=[0u8;4];
    if unsafe{host_pixel(400,300,pixel.as_mut_ptr())}==0 || pixel!=[45,67,115,255] {return Err(format!("before drag: {pixel:?}"));}
    // Synthetic events go through SDL's real queue and the host's normal translation.
    for (kind,x) in [(3,320),(4,560),(5,560)] {if unsafe{host_test_mouse(kind,x,300)}==0 {return Err("SDL event injection failed".into());}}
    let mut processed=0;
    while processed<3 {
        let mut e=Event::default();if unsafe{host_event(&mut e,1000)}==0 {return Err("event timeout".into());}
        if (3..=5).contains(&e.kind) {processed+=1;} view.event(&e);
    }
    if (view.ratio-0.7).abs()>0.001 {return Err(format!("drag ratio {}",view.ratio));}
    view.draw()?;
    if unsafe{host_pixel(400,300,pixel.as_mut_ptr())}==0 || pixel!=[115,55,60,255] {return Err(format!("after drag: {pixel:?}"));}
    // Losing focus during another drag cancels capture; later motion must not move it.
    if unsafe{host_test_mouse(3,560,300)}==0 || unsafe{host_test_focus_lost()}==0
        || unsafe{host_test_mouse(4,200,300)}==0 { return Err("focus test injection failed".into()); }
    let mut saw_focus=false; let mut saw_move=false;
    while !saw_move {
        let mut e=Event::default(); if unsafe{host_event(&mut e,1000)}==0 {return Err("focus test timeout".into());}
        if e.kind==6 {saw_focus=true;} if e.kind==4 {saw_move=true;} view.event(&e);
    }
    if !saw_focus || (view.ratio-0.7).abs()>0.001 {return Err("focus loss did not cancel drag".into());}
    unsafe{host_test_resize(640,480)};
    let mut resized=false;
    for _ in 0..20 { let mut e=Event::default(); if unsafe{host_event(&mut e,100)}==0 {continue;}
        view.event(&e); if e.kind==2 && view.width==640 && view.height==480 {resized=true;break;} }
    if !resized {return Err("resize event missing".into());}
    view.draw()?; unsafe {host_present()};
    fn until(view:&mut View,kind:i32)->Result<(),String> {
        for _ in 0..50 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}==0 {continue;}
            view.event(&e);if e.kind==kind{return Ok(());}}
        Err(format!("text event {kind} missing"))
    }
    assert_ne!(unsafe{host_test_mouse(3,250,20)},0);until(view,3)?;assert_ne!(unsafe{host_test_mouse(5,250,20)},0);until(view,5)?;
    let pre=std::ffi::CString::new("мир").unwrap();
    assert_ne!(unsafe{host_test_text(pre.as_ptr(),1,1,0)},0);until(view,11)?;
    if view.text.borrow().text()!="Привет" || view.text.borrow().composition().map(|c|c.text.as_str())!=Some("мир") {return Err("preedit state incorrect".into());}
    let committed=std::ffi::CString::new(" мир").unwrap();
    assert_ne!(unsafe{host_test_text(committed.as_ptr(),0,0,0)},0);until(view,10)?;
    assert_ne!(unsafe{host_test_backspace()},0);until(view,14)?;
    if view.text.borrow().text()!="Привет ми" {return Err("UTF-8 commit/backspace failed".into());}
    view.draw()?;if unsafe{host_test_text_pixels()}<=30 {return Err("Cyrillic text did not render".into());}
    let measured=unsafe{host_test_measure_count()};let rasterized=unsafe{host_test_raster_count()};view.draw()?;
    if unsafe{host_test_measure_count()}!=measured || unsafe{host_test_raster_count()}!=rasterized {
        return Err("unchanged text was reshaped or rasterized".into());
    }
    assert_ne!(unsafe{host_test_text(pre.as_ptr(),1,0,0)},0);until(view,11)?;
    assert_ne!(unsafe{host_test_focus_lost()},0);until(view,6)?;
    assert_ne!(unsafe{host_test_text(committed.as_ptr(),0,0,0)},0);until(view,10)?;
    if view.text.borrow().text()!="Привет ми" || view.text.borrow().composition().is_some() {return Err("late input after blur was accepted".into());}
    assert_ne!(unsafe{host_test_mouse_clicks(40,20,2)},0);until(view,3)?;
    let text=view.text.borrow();if text.display_parts().2!=(0,text.text().len()) {return Err("double click did not select text".into());}drop(text);
    let long="привет ABC ".repeat(35);view.text.borrow_mut().commit(&long);let plan=view.field_plan().ok_or("wrapped field layout failed")?;
    if plan.lines.len()<2||plan.height<=32.||view.tab_y()<=48. {return Err("ordinary field did not wrap".into());}
    view.draw()?;if unsafe{host_test_text_pixels()}<=30{return Err("wrapped text did not render".into());}
    let before=(unsafe{host_test_measure_count()},unsafe{host_test_raster_count()});view.draw()?;
    if before!=(unsafe{host_test_measure_count()},unsafe{host_test_raster_count()}){return Err("wrapped field cache missed".into());}
    if view.text.borrow().text()!=long {return Err("wrapping changed authored text".into());}
    println!("SDL dummy window: split, resize, UTF-8 input and wrapped field passed; no real display or IME tested");Ok(())
}

#[cfg(not(surface))]
fn multi_smoke(windows:&mut Vec<WindowView>,workspace:&mut Workspace,main_id:u32)->Result<(),String> {
    fn pump(windows:&mut Vec<WindowView>,workspace:&mut Workspace,main_id:u32,kind:i32,id:u32)->Result<(),String> {
        for _ in 0..50 {
            let mut e=Event::default();
            if unsafe{host_event(&mut e,100)}==0 {continue;}
            if !dispatch(windows,workspace,main_id,&e) {return Err("unexpected owner close".into());}
            if e.kind==kind && e.window_id==id {return Ok(());}
        }
        Err(format!("event {kind} for window {id} missing"))
    }
    if unsafe{host_test_live_watch()}==0 {return Err("live watch guard failed".into());}
    assert_ne!(unsafe{host_test_key_n()},0);pump(windows,workspace,main_id,9,main_id)?;
    if windows.len()!=2 {return Err("child not created".into());}
    let child_id=windows[1].id;
    // Separate virtual window rectangles for deterministic cross-window coordinates.
    assert_ne!(unsafe{host_select(main_id)},0);unsafe{host_test_position(0,0)};
    assert_ne!(unsafe{host_select(child_id)},0);unsafe{host_test_position(1000,0)};
    // Drag the child divider via the queue. The owner ratio must not change.
    assert_ne!(unsafe{host_select(child_id)},0);
    for (kind,x) in [(3,320),(4,560),(5,560)] {assert_ne!(unsafe{host_test_mouse(kind,x,300)},0);}
    for kind in [3,4,5] {pump(windows,workspace,main_id,kind,child_id)?;}
    if (windows[0].view.ratio-0.4).abs()>0.001 || (windows[1].view.ratio-0.7).abs()>0.001 {return Err("views share divider state".into());}
    // Each window retains its own pointer capture even with interleaved input.
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_mouse(3,320,300)},0);
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_mouse(3,560,300)},0);
    pump(windows,workspace,main_id,3,main_id)?;pump(windows,workspace,main_id,3,child_id)?;
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_mouse(4,400,300)},0);assert_ne!(unsafe{host_test_mouse(5,400,300)},0);
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_mouse(4,480,300)},0);assert_ne!(unsafe{host_test_mouse(5,480,300)},0);
    pump(windows,workspace,main_id,4,main_id)?;pump(windows,workspace,main_id,5,main_id)?;
    pump(windows,workspace,main_id,4,child_id)?;pump(windows,workspace,main_id,5,child_id)?;
    if (windows[0].view.ratio-0.5).abs()>0.001 || (windows[1].view.ratio-0.6).abs()>0.001 {return Err("pointer captures crossed windows".into());}
    // Edit the text-tab draft before transfer; it is owned once, not cloned per view.
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_mouse(3,250,20)},0);pump(windows,workspace,main_id,3,main_id)?;assert_ne!(unsafe{host_test_mouse(5,250,20)},0);pump(windows,workspace,main_id,5,main_id)?;
    let draft=std::ffi::CString::new(" черновик").unwrap();
    assert_ne!(unsafe{host_test_text(draft.as_ptr(),0,0,0)},0);pump(windows,workspace,main_id,10,main_id)?;
    if windows[0].view.text.borrow().text()!="Привет черновик" {return Err("initial draft missing".into());}
    // Drag the text tab to the child: only a hint is visible until drop.
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_mouse(3,12,55)},0);pump(windows,workspace,main_id,3,main_id)?;
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_mouse(4,12,55)},0);pump(windows,workspace,main_id,4,child_id)?;
    if workspace.location(101)!=Some(group(main_id)) || windows[1].view.hint!=Some(0) || windows[0].view.hint.is_some() || windows[0].view.motion_start.is_some() {return Err("drag hint changed membership, animated or leaked".into());}
    assert_ne!(unsafe{host_test_mouse(5,12,55)},0);pump(windows,workspace,main_id,5,child_id)?;
    if workspace.location(101)!=Some(group(child_id)) || !workspace.valid() || windows[0].view.motion_start.is_none() || windows[1].view.motion_start.is_none() {return Err("cross-window tab move/animation failed".into());}
    if windows[0].view.ghosts.len()!=1 || windows[0].view.ghosts[0].id!=101 {return Err("source tab exit animation missing".into());}
    let (ghost_layout,_)=windows[0].view.layout();
    if matches!(ghost_layout.hit_test(12.,55.),Some(native_ui_core::Hit::Target(101))) {return Err("transferred ghost is interactive".into());}
    if !std::rc::Rc::ptr_eq(&windows[0].view.text,&windows[1].view.text) || windows[1].view.text.borrow().text()!="Привет черновик" {return Err("draft lost during move".into());}
    let (main_layout,_)=windows[0].view.layout();let (child_layout,_)=windows[1].view.layout();
    if main_layout.clip(main_layout.len()-3).is_some() || child_layout.clip(child_layout.len()-3).is_none() {return Err("text view remained in wrong window".into());}
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_mouse(3,250,20)},0);pump(windows,workspace,main_id,3,child_id)?;assert_ne!(unsafe{host_test_mouse(5,250,20)},0);pump(windows,workspace,main_id,5,child_id)?;
    let edit=std::ffi::CString::new(" +").unwrap();assert_ne!(unsafe{host_test_text(edit.as_ptr(),0,0,0)},0);pump(windows,workspace,main_id,10,child_id)?;
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_text(draft.as_ptr(),0,0,0)},0);pump(windows,workspace,main_id,10,main_id)?;
    if windows[1].view.text.borrow().text()!="Привет черновик +" {return Err("late text reached moved tab".into());}
    let start=windows[1].view.motion_start.unwrap();let from=windows[1].view.tab_position(101,0,start);
    let final_position=windows[1].view.tab_position(101,0,start+TAB_MOTION);
    if (from.x-final_position.x).abs()<0.01 || final_position!=(Point{x:8.,y:48.}) {return Err("tab motion endpoints incorrect".into());}
    // Advance the synthetic clock without sleeping; actual animation timing is unverified here.
    for w in windows.iter_mut(){if w.view.motion_start.is_some(){w.view.motion_start=Some(Instant::now()-Duration::from_secs(1));}}
    // Return it using a captured-style event whose coordinates are outside source window.
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_mouse(3,12,55)},0);pump(windows,workspace,main_id,3,child_id)?;
    assert_ne!(unsafe{host_test_mouse(4,-988,55)},0);pump(windows,workspace,main_id,4,child_id)?;
    assert_ne!(unsafe{host_test_mouse(5,-988,55)},0);pump(windows,workspace,main_id,5,child_id)?;
    if workspace.location(101)!=Some(group(main_id)) || !workspace.valid() || windows[0].view.text.borrow().text()!="Привет черновик +" {return Err("tab return or draft failed".into());}
    // Detach another tab by dropping outside all windows. Creation failure must not move it.
    for w in windows.iter_mut(){if w.view.motion_start.is_some(){w.view.motion_start=Some(Instant::now()-Duration::from_secs(1));}}
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_mouse(3,76,55)},0);pump(windows,workspace,main_id,3,main_id)?;
    unsafe{host_test_fail_window()};assert_ne!(unsafe{host_test_mouse(5,2100,55)},0);pump(windows,workspace,main_id,5,main_id)?;
    if windows.len()!=2 || workspace.location(102)!=Some(group(main_id)) || workspace.dragging().is_some() {return Err("failed detach lost tab".into());}
    assert_ne!(unsafe{host_test_mouse(3,76,55)},0);pump(windows,workspace,main_id,3,main_id)?;
    assert_ne!(unsafe{host_test_mouse(5,2100,55)},0);pump(windows,workspace,main_id,5,main_id)?;
    if windows.len()!=3 || workspace.location(102)!=Some(group(windows[2].id)) || !workspace.valid() {return Err("detach into new window failed".into());}
    // Close hides the child and a later open reuses its state and identity.
    assert_ne!(unsafe{host_select(child_id)},0);assert_ne!(unsafe{host_test_close()},0);pump(windows,workspace,main_id,1,child_id)?;
    if windows[1].visible {return Err("child was not hidden".into());}
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_key_n()},0);pump(windows,workspace,main_id,9,main_id)?;
    if windows.len()!=3 || windows[1].id!=child_id || !windows[1].visible || (windows[1].view.ratio-0.6).abs()>0.001 {
        return Err("child state lost on reopen".into());
    }
    // N with no hidden views creates another child, rather than imposing a fixed count.
    assert_ne!(unsafe{host_select(main_id)},0);assert_ne!(unsafe{host_test_key_n()},0);pump(windows,workspace,main_id,9,main_id)?;
    if windows.len()!=4 || windows[3].id==child_id {return Err("additional child not created".into());}
    println!("SDL dummy multiwindow: split drag, tab transfer/return, detach/rollback, hide/reopen and additional view passed; not a real multi-monitor test");Ok(())
}

// Runs only in the separately linked fake-GPU CI test binary. This exercises
// the actual application transaction methods, not a second implementation.
#[cfg(all(test,surface,project_animation_test))]
#[path="test_project_animation.rs"] mod test_project_animation;
#[cfg(all(test,surface,project_animation_real_gpu_test))]
#[path="test_project_animation_gpu.rs"] mod test_project_animation_gpu;
