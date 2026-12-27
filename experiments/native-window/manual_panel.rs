//! Temporary, per-window manual input panel. Geometry and hit-testing are pure;
//! project identity, pointer capture and publication remain the host's job.
use native_ui_core::{Rect,Layout,Node,PointerBehavior,paint::{self,Rectangle,Vertex},inspector_paint::Span};
use native_window_rig_demo::manual_input::ManualControl;
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Action {Select,Down,Up,Reset}
#[derive(Clone,Debug,PartialEq,Eq)] pub struct Hit {pub name:String,pub action:Action}
struct Row {index:usize,bounds:Rect,buttons:[Rect;3]}
pub struct Panel {region:Rect,rows:Vec<Row>,pub offset:usize,pub capacity:usize,pub count:usize}
pub struct Frame {pub boxes:Vec<Vertex>,pub text:Vec<Span>}
fn r(x:f32,y:f32,width:f32,height:f32)->Rect {Rect{x,y,width,height}}
impl Panel {
 pub fn new(region:Rect,count:usize,offset:usize)->Option<Self>{
    if ![region.x,region.y,region.width,region.height,region.x+region.width,region.y+region.height].iter().all(|x|x.is_finite()) || region.width<120. || region.height<30. {return None;}
    // Limit text spans and host texture dimensions even on very large monitors.
    let capacity=(((region.height-30.)/52.).floor() as usize).min(40);
    let offset=offset.min(count.saturating_sub(capacity));let mut rows=Vec::new();
    for n in 0..capacity.min(count.saturating_sub(offset)) {
        let bounds=r(region.x,region.y+30.+n as f32*52.,region.width,52.);
        let button_width=32.;let start=region.x+region.width-3.*button_width;
        rows.push(Row{index:offset+n,bounds,buttons:[r(start,bounds.y+10.,32.,30.),r(start+32.,bounds.y+10.,32.,30.),r(start+64.,bounds.y+10.,32.,30.)]});
    }
    Some(Self{region,rows,offset,capacity,count})
 }
 pub fn hit(&self,controls:&[ManualControl],x:f32,y:f32)->Option<Hit>{
    let row=self.rows.iter().find(|row|row.bounds.contains(x,y))?;let control=controls.get(row.index)?;
    let action=if row.buttons[0].contains(x,y){Action::Down}else if row.buttons[1].contains(x,y){Action::Up}else if row.buttons[2].contains(x,y){Action::Reset}else{Action::Select};
    Some(Hit{name:control.name.clone(),action})
 }
 pub fn scroll(&self,delta:i32)->usize {if delta>=0 {self.offset.saturating_sub(delta as usize)}else{self.offset.saturating_add(delta.unsigned_abs() as usize).min(self.count.saturating_sub(self.capacity))}}
 pub fn frame(&self,window:Rect,controls:&[ManualControl],selected:Option<&str>,running:bool)->Result<Frame,String>{
    if controls.len()!=self.count{return Err("manual panel catalog changed".into());}
    let mut boxes=vec![(self.region,[0.13,0.17,0.22,1.])];let mut text=Vec::new();
    let mut span=|text_value:String,bounds:Rect|{if let Some(clip)=bounds.intersect(self.region){text.push(Span{text:text_value,origin:[bounds.x+3.,bounds.y+3.],clip,color:[235,240,245,255]});}};
    span(if running {"Ручные входы  Ctrl+M".into()}else{"Ручные входы: анимация остановлена".into()},r(self.region.x,self.region.y,self.region.width,30.));
    for row in &self.rows {
        let control=&controls[row.index];boxes.push((row.bounds,if selected==Some(control.name.as_str()){[0.25,0.37,0.50,1.]}else{[0.17,0.21,0.27,1.]}));
        let width=(row.bounds.width-98.).max(0.);let name:String=control.name.chars().filter(|c|!c.is_control()).take(80).collect();
        span(name,r(row.bounds.x,row.bounds.y,width,24.));
        let value=if control.mode=="enum"{let i=control.value.round().clamp(0.,control.states.len().saturating_sub(1) as f64) as usize;format!("{}: {}",i,control.states.get(i).map(String::as_str).unwrap_or("?").chars().filter(|c|!c.is_control()).take(80).collect::<String>())}else{control.value.to_string()};
        span(value,r(row.bounds.x,row.bounds.y+24.,width,26.));
        for (i,button) in row.buttons.iter().enumerate(){boxes.push((*button,if running{[0.28,0.34,0.42,1.]}else{[0.20,0.22,0.24,1.]}));span(["−","+","R"][i].into(),*button);}
    }
    if self.count==0 {span("Нет доступных входов; причины — F8".into(),r(self.region.x,self.region.y+30.,self.region.width,26.));}
    let nodes=boxes.iter().enumerate().map(|(i,(bounds,_))|Node{id:i as u64+1,parent:None,bounds:*bounds,pointer:PointerBehavior::PassThrough}).collect();
    let layout=Layout::new(window,nodes).map_err(|e|format!("manual panel layout: {e:?}"))?;
    let commands=boxes.iter().enumerate().map(|(i,(_,color))|Rectangle{node:i,color:*color}).collect::<Vec<_>>();
    Ok(Frame{boxes:paint::rectangles(&layout,&commands).map_err(|e|format!("manual panel paint: {e:?}"))?,text})
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn controls(n:usize)->Vec<ManualControl>{(0..n).map(|i|ManualControl{name:format!("m{i}"),mode:"number".into(),states:vec![],value:0.,min:0.,max:1.,step:0.1}).collect()}
 #[test] fn geometry_scroll_selection_and_buttons(){let c=controls(10);let p=Panel::new(r(10.,20.,260.,134.),10,0).unwrap();assert_eq!(p.capacity,2);assert_eq!(p.hit(&c,20.,55.).unwrap().action,Action::Select);assert_eq!(p.hit(&c,180.,65.).unwrap().action,Action::Down);assert_eq!(p.hit(&c,210.,65.).unwrap().action,Action::Up);assert_eq!(p.hit(&c,250.,65.).unwrap().action,Action::Reset);assert_eq!(p.scroll(i32::MIN),8);let p=Panel::new(r(10.,20.,260.,134.),10,99).unwrap();assert_eq!(p.offset,8);assert_eq!(p.hit(&c,20.,55.).unwrap().name,"m8");assert_eq!(p.scroll(i32::MAX),0);assert!(p.hit(&c,10.,19.).is_none());}
 #[test] fn frame_empty_and_capacity_are_bounded(){let c=controls(50);let p=Panel::new(r(0.,0.,300.,4000.),50,0).unwrap();assert_eq!(p.capacity,40);let frame=p.frame(r(0.,0.,800.,4000.),&c,Some("m3"),true).unwrap();assert!(frame.text.len()<=256);assert!(!frame.boxes.is_empty());assert!(p.frame(r(0.,0.,800.,4000.),&c[..1],None,true).is_err());let empty=Panel::new(r(0.,0.,300.,100.),0,0).unwrap();assert!(empty.frame(r(0.,0.,300.,100.),&[],None,false).unwrap().text.iter().any(|s|s.text.contains("Нет доступных")));assert!(Panel::new(r(0.,0.,100.,200.),1,0).is_none());}
}
