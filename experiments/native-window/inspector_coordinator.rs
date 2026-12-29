//! Event-thread coordinator for the experimental inspector. This is not wired
//! into the live window: host focus/capture and event replay remain external.
use super::*;
use native_ui_core::inspector_interaction::Target;
use native_window_rig_demo::{parameter_picker::{PickerBlur,PickerFocus},text::TextField};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Focus {Field,Search}
#[derive(Debug,PartialEq,Eq)]
pub(super) enum Outcome {Ignored,Consumed,Closed{published:bool},Outside{published:bool},NeedsFieldChange(Target)}
struct TextDrag {target:Target,down_x:i32,down_y:i32,shift:i32,length:i32,generation:u64,revision:u64,selected:String,active:bool}
pub(super) struct InspectorCoordinator {
    pointer:InspectorPointerBridge,focus:Focus,search:TextField,popup:bool,category:usize,
    grid_scroll:f32,popup_scroll:usize,generation:u64,click_info:Option<(bool,bool)>,drag:Option<TextDrag>,error:Option<&'static str>,
}
pub(super) fn measure_text(s:&str)->f32 {
    let width=std::ffi::CString::new(s).ok().map(|s|unsafe{host_text_measure(s.as_ptr())} as f32).filter(|v|*v>=0.);
    #[cfg(test)] let width=width.or_else(||Some(s.chars().count() as f32*8.)); // SDL dummy has no font
    width.unwrap_or(f32::NAN)
}
// Short, bounded headings only; the unmodified technical diagnostic remains
// in the explicit F8 status. Unknown errors never claim a specific cause.
pub(super) fn error_label(detail:&str)->&'static str {
    if detail=="other window editing" {"Сначала завершите ввод в другом окне"}
    else if detail.contains("composition pending") {"Завершите ввод IME"}
    else if detail.contains("stale") {"Проект изменился — откройте поле снова"}
    else if detail.contains("GPU") || detail.contains("gpu") || detail.contains("surface") {"Ошибка изображения — повторите ввод"}
    else if detail.contains("clipboard") {"Проверьте буфер обмена и длину"}
    else if detail.contains("too long") || detail.contains("exceeds") {"Превышен предел длины"}
    else if detail.contains("unavailable") || detail.contains("disabled") || detail.contains("ambiguous") {"Источник недоступен или неоднозначен"}
    else {"Ошибка инспектора — F8: детали"}
}
impl InspectorCoordinator {
    pub(super) fn new(owner:u32)->Result<Self,String>{Ok(Self{pointer:InspectorPointerBridge::new(owner)?,focus:Focus::Field,search:TextField::new(""),popup:false,category:0,grid_scroll:0.,popup_scroll:0,generation:1,click_info:None,drag:None,error:None})}
    fn invalidate(&mut self)->Result<(),String>{self.generation=self.generation.checked_add(1).ok_or("inspector generation exhausted")?;Ok(())}
    pub(super) fn cancel(&mut self){self.pointer.cancel();self.search=TextField::new("");self.popup=false;self.focus=Focus::Field;self.category=0;self.popup_scroll=0;self.click_info=None;self.drag=None;self.error=None;}
    /// Focus loss cancels only uncommitted IME preedit and pointer capture;
    /// authored text stays in the guarded session until Enter/Escape or stale.
    pub(super) fn suspend(&mut self)->Result<(),String>{
        self.pointer.capture.cancel();self.pointer.pressed_source=None;self.click_info=None;self.drag=None;
        self.search.preedit("",0,0);
        if let Some((_,controller))=&mut self.pointer.session {if let Some(session)=&mut controller.session{session.edit.text_mut().preedit("",0,0);}}
        self.invalidate()
    }
    pub(super) fn geometry_changed(&mut self)->Result<(),String>{self.pointer.capture.cancel();self.pointer.pressed_source=None;self.click_info=None;self.drag=None;self.invalidate()}
    pub(super) fn active(&self)->bool{self.pointer.session.as_ref().is_some_and(|(_,c)|c.session.is_some())}
    pub(super) fn note_error(&mut self,detail:&str){self.error=Some(error_label(detail));}
    pub(super) fn error_label(&self)->Option<&'static str>{self.error}
    pub(super) fn has_error(&self)->bool{self.error.is_some()}
    #[cfg(test)]
    pub(super) fn active_text_for_test(&self)->Option<(&str,bool)>{self.pointer.session.as_ref().and_then(|(_,c)|c.session.as_ref()).map(|s|(s.edit.text().text(),s.edit.text().composition().is_some()))}
    /// Attach caret/selection using actual font measurements. If a field is
    /// completely clipped or the font cannot measure it, draw without a caret.
    pub(super) fn render_frame(&self,animation:&ProjectAnimation,viewport:Rect,window:Rect)->Result<(InspectorViewFrame,Option<Rect>),String>{
        let mut frame=self.frame(animation,viewport,window)?;let mut caret=None;
        if let Some((field,controller))=&self.pointer.session {if let Some(session)=&controller.session {
            caret=inspector_text_edit::decorate_wrapped(&mut frame,window,inspector_text_edit::TextTarget::Field(*field),session.edit.text(),self.focus==Focus::Field,18.,measure_text).ok().flatten();
            if self.focus==Focus::Search {
                caret=inspector_text_edit::decorate_wrapped(&mut frame,window,inspector_text_edit::TextTarget::Search,&self.search,true,18.,measure_text).ok().flatten();
            }else if frame.layout.popup.is_some(){
                let mut search=TextField::new(&self.search.display());search.focus();
                let _=inspector_text_edit::decorate_wrapped(&mut frame,window,inspector_text_edit::TextTarget::Search,&search,false,18.,measure_text);
            }
        }}
        Ok((frame,caret))
    }
    pub(super) fn change_field(&mut self,e:&Event,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>,viewport:Rect,window:Rect)->Result<Outcome,String>{
        match self.blur_outside(animation,owner,slot)? {Outcome::Outside{..}=>self.event(e,animation,owner,slot,viewport,window),other=>Ok(other)}
    }
    pub(super) fn frame(&self,animation:&ProjectAnimation,viewport:Rect,window:Rect)->Result<InspectorViewFrame,String>{
        let active=self.pointer.session.as_ref().and_then(|(field,controller)|controller.session.as_ref().map(|session|(*field,session)));
        inspector_view_frame(animation,viewport,window,self.grid_scroll,self.popup_scroll,active,self.popup,self.category,&self.search.display())
    }
    fn blur_outside(&mut self,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>)->Result<Outcome,String>{
        let Some((_,controller))=self.pointer.session.as_mut() else{return Ok(Outcome::Ignored);};
        if self.focus==Focus::Search && self.search.composition().is_some(){return Err("inspector composition pending".into());}
        let origin=if self.focus==Focus::Search{PickerBlur::Search}else{PickerBlur::Field};
        let result=controller.blur(origin,PickerFocus::Outside,animation,owner,slot);
        let closed=controller.session.is_none();if closed{self.pointer.session=None;self.popup=false;self.search.blur();self.focus=Focus::Field;}
        self.pointer.capture.cancel();self.pointer.pressed_source=None;self.drag=None;self.invalidate()?;
        match result? {InspectorDispatch::Closed{published}=>Ok(Outcome::Outside{published}),_=>Ok(Outcome::Consumed)}
    }
    pub(super) fn event(&mut self,e:&Event,animation:&mut ProjectAnimation,owner:&WindowView,slot:&mut Option<(u64,std::rc::Rc<native_window_rig_demo::static_project::StaticProject>)>,viewport:Rect,window:Rect)->Result<Outcome,String>{
        if e.window_id!=self.pointer.owner||owner.id!=self.pointer.owner{return Ok(Outcome::Ignored);}
        if matches!(e.kind,3|10|14|15|25|26|34|35|46){self.error=None;}
        if e.kind==2{self.geometry_changed()?;return Ok(Outcome::Ignored);}
        if e.kind==1{self.cancel();self.invalidate()?;return Ok(Outcome::Consumed);}
        if matches!(e.kind,6|7|38){self.suspend()?;return Ok(Outcome::Consumed);}
        // A press stays a normal click until the pointer moves. On the first
        // move, confirm the original press at its original location, then keep
        // its anchor while captured motion/release moves the caret. Stale
        // selection, focus loss, resize and scrolling cancel the gesture.
        if matches!(e.kind,4|5) && self.drag.is_some(){
            let valid=self.drag.as_ref().is_some_and(|d|d.revision==animation.project_revision && animation.playback.selected_id()==Some(d.selected.as_str()) && (d.active||d.generation==self.generation));
            if !valid {self.drag=None;self.pointer.capture.cancel();self.pointer.pressed_source=None;self.click_info=None;return Ok(Outcome::Consumed);}
            if e.kind==5 && !self.drag.as_ref().unwrap().active {self.drag=None;}else{
                if !self.drag.as_ref().unwrap().active {
                    let d=self.drag.take().unwrap();let mut release=Event::default();release.window_id=e.window_id;release.kind=5;release.x=d.down_x;release.y=d.down_y;release.shift=d.shift;release.length=d.length;
                    let result=self.event(&release,animation,owner,slot,viewport,window)?;
                    if !matches!(result,Outcome::Consumed) || !self.active(){return Ok(result);}
                    self.drag=Some(TextDrag{active:true,..d});
                }
                let target=self.drag.as_ref().unwrap().target;let frame=self.frame(animation,viewport,window)?;
                match target {
                    Target::Field(field)=>if let Some(cell)=frame.layout.grid.cells.iter().find(|c|c.field==field){if let (Some(visible),Some((active,controller)))=(cell.visible_input,self.pointer.session.as_mut()){if *active==field {if let Some(session)=controller.session.as_mut(){inspector_text_edit::pointer_caret_wrapped(session.edit.text_mut(),cell.input,visible,24.,18.,e.x as f32,e.y as f32,true,false,measure_text);}}}},
                    Target::Search=>if let Some(p)=&frame.layout.popup {if let Some(visible)=p.search.intersect(p.bounds){inspector_text_edit::pointer_caret_wrapped(&mut self.search,p.search,visible,0.,18.,e.x as f32,e.y as f32,true,false,measure_text);}},
                    _=>{}
                }
                if e.kind==5{self.drag=None;}self.invalidate()?;return Ok(Outcome::Consumed);
            }
        }
        if matches!(e.kind,34|35|46) {
            let Some((_,controller))=self.pointer.session.as_mut() else{return Ok(Outcome::Ignored)};
            let Some(session)=controller.session.as_mut() else{return Ok(Outcome::Ignored)};
            session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch)?;
            let text=if self.focus==Focus::Search {&mut self.search}else{session.edit.text_mut()};
            if !text.focused() || text.composition().is_some(){return Ok(Outcome::Consumed);}
            if e.kind==34 {
                if let Some(selected)=text.selected_text(){let value=std::ffi::CString::new(selected).map_err(|_|"invalid clipboard text")?;
                    if unsafe{host_clipboard_set(value.as_ptr())}==0{return Err("clipboard copy failed".into());}}
            } else {
                let mut candidate=text.clone();
                if e.kind==46 {
                    // Cut: copy first; the removal is kept only after a successful copy.
                    let Some(selected)=text.selected_text().map(str::to_owned) else{return Ok(Outcome::Consumed)};
                    let value=std::ffi::CString::new(selected).map_err(|_|"invalid clipboard text")?;
                    if unsafe{host_clipboard_set(value.as_ptr())}==0{return Err("clipboard cut failed".into());}
                    candidate.cut_selection();
                } else {
                    let mut bytes=[0u8;513];let len=unsafe{host_clipboard_get(bytes.as_mut_ptr() as *mut i8,bytes.len() as i32)};
                    if len<0{return Err("clipboard unavailable or exceeds 512 bytes".into());}
                    let value=std::str::from_utf8(&bytes[..len as usize]).map_err(|_|"clipboard is not UTF-8")?;
                    candidate.commit(value);
                }
                if self.focus==Focus::Search {session.picker.search_changed(candidate.text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch)?;}
                else {session.picker.input_changed(candidate.text(),animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch)?;self.popup=true;}
                *text=candidate;
            }
            self.invalidate()?;return Ok(Outcome::Consumed);
        }
        // Preserve the picker's existing Up/Down navigation while it is open.
        // With the picker closed, a multi-line field uses the keys to move its
        // caret between visual rows; no authored text or confirmation changes.
        if self.focus==Focus::Field && !self.popup && matches!(e.kind,30|31) && self.active(){
            let frame=self.frame(animation,viewport,window)?;
            if let Some((field,controller))=self.pointer.session.as_mut(){if let Some(session)=controller.session.as_mut(){
                session.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch)?;
                if let Some(cell)=frame.layout.grid.cells.iter().find(|cell|cell.field==*field){
                    let width=(cell.input.width-32.).max(1.);
                    let layout=native_window_rig_demo::wrapped_text::WrappedText::new(session.edit.text().text(),width,measure_text);
                    if layout.as_ref().is_ok_and(|layout|layout.lines.len()>1){
                        session.edit.text_mut().move_wrapped_vertical(e.kind==31,e.shift!=0,width,measure_text);
                        self.invalidate()?;return Ok(Outcome::Consumed);
                    }
                }
            }}
        }
        if matches!(e.kind,10..=15|25..=33) {
            let Some((_,controller))=self.pointer.session.as_mut() else{return Ok(Outcome::Ignored);};
            let result=if self.focus==Focus::Field{controller.key(e,animation,owner,slot)}else{controller.search_key(e,&mut self.search,animation,owner,slot)};
            let closed=controller.session.is_none();
            if closed{self.pointer.session=None;self.popup=false;self.search.blur();self.focus=Focus::Field;}
            else if result.is_err() && self.focus==Focus::Search && !self.search.focused(){self.focus=Focus::Field;}
            let result=result?;
            match result {
                InspectorDispatch::Ignored=>return Ok(Outcome::Ignored),
                InspectorDispatch::Closed{published}=>{self.invalidate()?;return Ok(Outcome::Closed{published});},
                InspectorDispatch::Editing=>{
                    if self.focus==Focus::Search&&e.kind==26{self.popup=false;self.focus=Focus::Field;}
                    else if self.focus==Focus::Field&&matches!(e.kind,10|14|15|30|31){self.popup=true;}
                    self.invalidate()?;return Ok(Outcome::Consumed);
                }
            }
        }
        if e.kind==24 {
            self.drag=None;
            let frame=match self.frame(animation,viewport,window){Ok(frame)=>frame,Err(error)=>{self.cancel();self.invalidate()?;return Err(error);}};
            let x=e.x as f32;let y=e.y as f32;
            if let Some(p)=&frame.layout.popup {if p.list.contains(x,y){
                let delta=(e.start as i64).saturating_mul(3);self.popup_scroll=(self.popup_scroll as i64).saturating_sub(delta).clamp(0,p.max_scroll.min(i64::MAX as usize) as i64) as usize;
                self.pointer.capture.cancel();self.pointer.pressed_source=None;self.invalidate()?;return Ok(Outcome::Consumed);
            }}
            if viewport.contains(x,y){
                if self.search.composition().is_some(){return Err("inspector composition pending".into());}
                self.grid_scroll=(self.grid_scroll-(e.start as f32)*30.).clamp(0.,frame.layout.grid.max_scroll);
                self.pointer.capture.cancel();self.pointer.pressed_source=None;
                if self.popup && self.frame(animation,viewport,window)?.layout.popup.is_none(){
                    self.popup=false;self.search.blur();self.focus=Focus::Field;
                    if let Some((_,controller))=&mut self.pointer.session {if let Some(session)=&mut controller.session{session.picker.close();}}
                }
                self.invalidate()?;return Ok(Outcome::Consumed);
            }
            return Ok(Outcome::Ignored);
        }
        if !matches!(e.kind,3|5){return Ok(Outcome::Ignored);}
        let frame=match self.frame(animation,viewport,window){Ok(frame)=>frame,Err(error)=>{self.cancel();self.invalidate()?;return Err(error);}};
        let target=frame.layout.hit(e.x as f32,e.y as f32);
        // Blur on pointer-down, before the host routes that same down to the
        // underlying widget. Replaying only an up would lose normal clicks.
        if e.kind==3 && target==Target::Outside{return self.blur_outside(animation,owner,slot);}
        if e.kind==3 {if let (Some((active,_)),Target::Field(field)|Target::Toggle(field))=(&self.pointer.session,target){
            if *active!=field{return Ok(Outcome::NeedsFieldChange(target));}
        }}
        if e.kind==3 {
            self.drag=None;
            if matches!(target,Target::Field(_)|Target::Search) {if let Some(id)=animation.playback.selected_id(){
                self.drag=Some(TextDrag{target,down_x:e.x,down_y:e.y,shift:e.shift,length:e.length,generation:self.generation,revision:animation.project_revision,selected:id.to_owned(),active:false});
            }}
        }
        let click=if e.kind==3 {self.click_info=Some((e.shift!=0,e.length>=2));None}else{self.click_info.take()};
        let was_active=self.active();
        let result=self.pointer.pointer(e,self.generation,&frame.layout,animation,owner,slot);
        let result=match result {Ok(value)=>value,Err(error)=>{if self.pointer.session.is_none(){self.popup=false;}self.search.blur();self.focus=Focus::Field;self.invalidate()?;return Err(error);}};
        match result {
            InspectorPointerResult::Ignored=>Ok(Outcome::Ignored),InspectorPointerResult::Pressed=>Ok(Outcome::Consumed),
            InspectorPointerResult::Closed{published}=>{self.popup=false;self.search.blur();self.focus=Focus::Field;self.invalidate()?;Ok(Outcome::Closed{published})},
            InspectorPointerResult::Editing=>{
                if self.focus==Focus::Search && self.search.composition().is_some(){return Err("inspector composition pending".into());}
                self.search.blur();self.focus=Focus::Field;
                if let (Target::Field(field),Some((extend,all)))=(target,click) {
                    if let Some(cell)=frame.layout.grid.cells.iter().find(|c|c.field==field) {if let (Some(visible),Some((_,controller)))=(cell.visible_input,self.pointer.session.as_mut()) {if let Some(session)=controller.session.as_mut(){
                        inspector_text_edit::pointer_caret_wrapped(session.edit.text_mut(),cell.input,visible,24.,18.,e.x as f32,e.y as f32,extend,all,measure_text);
                    }}}
                }
                if !was_active{self.category=0;self.popup_scroll=0;self.search=TextField::new("");}
                if matches!(target,Target::Toggle(_)) && self.popup {self.popup=false;if let Some((_,c))=&mut self.pointer.session {if let Some(s)=&mut c.session{s.picker.close();}}}
                else {
                    if !self.popup {self.search=TextField::new("");if let Some((_,c))=&mut self.pointer.session {if let Some(s)=&mut c.session {
                        s.picker.show(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch)?;
                    }}}
                    self.popup=true;
                }
                self.invalidate()?;Ok(Outcome::Consumed)
            },
            InspectorPointerResult::NeedsFocus(target)=>match target {
                Target::Search=>{
                    if self.search.composition().is_some(){return Err("inspector composition pending".into());}
                    self.search.focus();self.focus=Focus::Search;
                    if let (Some(p),Some((extend,all)))=(&frame.layout.popup,click){if let Some(visible)=p.search.intersect(p.bounds){inspector_text_edit::pointer_caret_wrapped(&mut self.search,p.search,visible,0.,18.,e.x as f32,e.y as f32,extend,all,measure_text);}}
                    self.invalidate()?;Ok(Outcome::Consumed)
                },
                Target::Category(index)=>{
                    let Some((_,controller))=self.pointer.session.as_mut() else{return Ok(Outcome::Ignored);};
                    controller.category(index,&self.search,animation,owner)?;self.category=index;self.popup_scroll=0;self.invalidate()?;Ok(Outcome::Consumed)
                },
                Target::Outside=>self.blur_outside(animation,owner,slot),
                Target::Field(_)|Target::Toggle(_)=>Ok(Outcome::NeedsFieldChange(target)),
                _=>Ok(Outcome::Consumed),
            }
        }
    }
}
