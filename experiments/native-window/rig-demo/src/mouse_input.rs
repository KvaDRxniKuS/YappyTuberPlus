//! Platform-independent mouse module mapping. Screen data must be sampled by
//! the host; this module does not install a global hook or choose monitors.
use rig_core::InputValues;
use serde_json::Value;
use std::collections::{BTreeMap,HashSet};
#[derive(Clone,Copy,Debug)] pub struct Rect {pub x:f64,pub y:f64,pub width:f64,pub height:f64}
#[derive(Default)] pub struct MouseSample {pub x:f64,pub y:f64,pub dx:f64,pub dy:f64,pub wheel:f64,pub buttons:BTreeMap<String,f64>}
struct Module {name:String,space:String,monitor:i32,offset_x:f64,offset_y:f64,invert_y:bool,disabled:HashSet<String>,buttons:Vec<(String,String)>}
pub struct MouseInputs {modules:Vec<Module>}
pub struct Screen<'a> {pub window:Rect,pub scene:Option<Rect>,pub monitors:&'a [(i32,bool,Rect)]}
fn signed(v:f64,start:f64,size:f64,offset:f64)->f64 {
    if !v.is_finite()||!start.is_finite()||!size.is_finite()||size<=0.{return 0.;}
    let origin=start+size*((offset.clamp(-1.,1.)+1.)/2.);
    if v>=origin {let span=start+size-origin;if span>0.{((v-origin)/span).clamp(0.,1.)}else{0.}}
    else {let span=origin-start;if span>0.{((v-origin)/span).clamp(-1.,0.)}else{0.}}
}
fn numeric(v:Option<&Value>,default:f64)->f64 {v.and_then(|v|v.as_f64().or_else(||v.as_str().and_then(|s|s.trim().parse().ok()))).filter(|v|v.is_finite()).unwrap_or(default)}
impl MouseInputs {
 pub fn compile(raw:&Value)->Result<Self,String> {
    let mut modules=Vec::new();let mut names=HashSet::new();let empty=vec![];
    for m in raw.get("modules").and_then(Value::as_array).unwrap_or(&empty) {
        if m.get("type").and_then(Value::as_str)!=Some("mouse"){continue;}
        if !m.get("enabled").and_then(Value::as_bool).ok_or("mouse: missing enabled flag")?{continue;}
        let name=m.get("name").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("mouse: invalid name")?.to_owned();
        if !names.insert(name.clone()){return Err("mouse: duplicate module name".into());}
        let c=m.get("config").filter(|v|v.is_object()).ok_or("mouse: invalid config")?;
        let space=match c.get("space").and_then(Value::as_str){Some("window")=>"window",Some("scene")=>"scene",_=>"monitor"}.to_owned();
        let monitor=numeric(c.get("monitor"),0.);if monitor.fract()!=0.||monitor<i32::MIN as f64||monitor>i32::MAX as f64{return Err("mouse: invalid monitor".into());}let monitor=monitor as i32;let offset_x=numeric(c.get("offsetX"),0.);let offset_y=numeric(c.get("offsetY"),0.);let invert_y=c.get("invertY").and_then(Value::as_bool)==Some(true);
        let disabled=m.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let mut buttons=Vec::new();let mut seen_names=HashSet::new();let mut seen_buttons=HashSet::new();
        if let Some(raw_buttons)=c.get("buttons").and_then(Value::as_array){for b in raw_buttons {
            let button=b.get("button").and_then(Value::as_str).unwrap_or("").trim();let name=b.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if !button.is_empty()&&!name.is_empty()&&seen_names.insert(name.to_owned())&&seen_buttons.insert(button.to_owned()){buttons.push((name.to_owned(),button.to_owned()));}
        }}
        modules.push(Module{name,space,monitor,offset_x,offset_y,invert_y,disabled,buttons});
    }Ok(Self{modules})
 }
 pub fn needs_input(&self)->bool{!self.modules.is_empty()}
 /// A configured, enabled numeric axis; this says nothing about whether the
 /// OS input device/hook is currently open or reporting valid coordinates.
 pub fn provides_axis(&self,source:&str)->bool {
    let Some((provider,axis))=source.split_once('.') else{return false;};
    matches!(axis,"x"|"y") && self.modules.iter().any(|m|m.name==provider && !m.disabled.contains(axis))
 }
 /// Validate against the exact set emitted by `apply`, including configured
 /// buttons; a catalog entry alone does not prove an enabled live input.
 pub fn provides_numeric_input(&self,source:&str)->bool {
    let Some((provider,input))=source.split_once('.') else{return false;};
    self.modules.iter().any(|m|m.name==provider && !m.disabled.contains(input) && (matches!(input,"x"|"y"|"dx"|"dy"|"wheel"|"left"|"right"|"middle") || m.buttons.iter().any(|(name,_)|name==input)))
 }
 /// Writes one input snapshot. Only explicitly enabled channels are emitted.
 pub fn apply(&self,sample:Option<&MouseSample>,screen:Option<&Screen<'_>>,inputs:&mut InputValues) {
    for m in &self.modules {
        let area=screen.map(|s|match m.space.as_str(){"window"=>s.window,"scene"=>s.scene.unwrap_or(s.window),_=>s.monitors.iter().find(|(i,_,_)|*i==m.monitor).or_else(||s.monitors.iter().find(|(_,p,_)|*p)).or_else(||s.monitors.first()).map(|(_,_,r)|*r).unwrap_or(s.window)});
        let mut set=|name:&str,v:f64|{if !m.disabled.contains(name){inputs.values.insert(format!("{}.{}",m.name,name),if v.is_finite(){v}else{0.});}};
        let sx=sample.map_or(0.,|s|area.map_or(0.,|r|signed(s.x,r.x,r.width,m.offset_x)));let sy=sample.map_or(0.,|s|area.map_or(0.,|r|signed(s.y,r.y,r.height,m.offset_y)));
        set("x",sx);set("y",if m.invert_y{-sy}else{sy});set("dx",sample.map_or(0.,|s|s.dx));set("dy",sample.map_or(0.,|s|if m.invert_y{-s.dy}else{s.dy}));set("wheel",sample.map_or(0.,|s|s.wheel));
        for button in ["left","right","middle"] {set(button,sample.and_then(|s|s.buttons.get(button)).copied().unwrap_or(0.));}
        // WebView resolves every spec by name through mouseValue. A custom
        // entry named like a built-in therefore reads the built-in channel,
        // rather than overwriting it with an unrelated button-map value.
        for (name,_) in &m.buttons {
            if matches!(name.as_str(),"x"|"y"|"dx"|"dy"|"wheel"|"left"|"right"|"middle"){continue;}
            set(name,sample.and_then(|s|s.buttons.get(name)).copied().unwrap_or(0.));
        }
    }
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn availability_requires_enabled_axis_and_matching_provider(){
    let mut p=serde_json::json!({"modules":[{"type":"mouse","name":"mouse","enabled":true,"config":{}}]});
    let m=MouseInputs::compile(&p).unwrap();assert!(m.provides_axis("mouse.x"));assert!(m.provides_axis("mouse.y"));assert!(!m.provides_axis("mouse.left"));assert!(!m.provides_axis("other.x"));
    p["modules"][0]["disabledInputs"]=serde_json::json!(["x"]);let m=MouseInputs::compile(&p).unwrap();assert!(!m.provides_axis("mouse.x"));assert!(m.provides_axis("mouse.y"));
    p["modules"][0]["enabled"]=false.into();let m=MouseInputs::compile(&p).unwrap();assert!(!m.provides_axis("mouse.y"));
 }
 #[test] fn binding_inputs_match_emitted_buttons_and_disabled_flags(){
    let mut raw=serde_json::json!({"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{"buttons":[{"name":"side","button":"back"}]},"disabledInputs":["wheel"]}]});let mouse=MouseInputs::compile(&raw).unwrap();let mut values=InputValues::default();mouse.apply(None,None,&mut values);
    for source in ["cursor.x","cursor.y","cursor.dx","cursor.dy","cursor.left","cursor.right","cursor.middle","cursor.side"] {assert!(mouse.provides_numeric_input(source),"{source}");assert!(values.values.contains_key(source),"{source}");}
    for source in ["cursor.wheel","cursor.back","cursor.missing","other.x"] {assert!(!mouse.provides_numeric_input(source),"{source}");assert!(!values.values.contains_key(source));}
    raw["modules"][0]["enabled"]=false.into();assert!(!MouseInputs::compile(&raw).unwrap().provides_numeric_input("cursor.left"));
 }
 #[test] fn custom_names_cannot_overwrite_builtin_mouse_channels(){
    let p=serde_json::json!({"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{"space":"window","buttons":[
        {"button":"back","name":"x"},{"button":"forward","name":"y"},{"button":"middle","name":"dx"},
        {"button":"custom","name":"wheel"},{"button":"other","name":"extra"}]}}]});
    let m=MouseInputs::compile(&p).unwrap();let rect=Rect{x:0.,y:0.,width:100.,height:100.};
    let screen=Screen{window:rect,scene:None,monitors:&[]};let mut sample=MouseSample{x:75.,y:25.,dx:12.,wheel:2.,..Default::default()};
    for name in ["x","y","dx","wheel","extra"] {sample.buttons.insert(name.into(),1.);}
    let mut inputs=InputValues::default();m.apply(Some(&sample),Some(&screen),&mut inputs);
    assert_eq!(inputs.values["cursor.x"],0.5);assert_eq!(inputs.values["cursor.y"],-0.5);
    assert_eq!(inputs.values["cursor.dx"],12.);assert_eq!(inputs.values["cursor.wheel"],2.);assert_eq!(inputs.values["cursor.extra"],1.);
    assert!(m.provides_axis("cursor.x"));
 }
 #[test] fn shifted_origin_inverted_y_and_monitor_fallback(){
    let p=serde_json::json!({"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{"space":"monitor","monitor":"7","offsetX":0.5,"invertY":true,"buttons":[]},"disabledInputs":["wheel"]}]});
    let m=MouseInputs::compile(&p).unwrap();let monitor=Rect{x:100.,y:0.,width:200.,height:100.};let monitors=[(0,true,monitor)];let screen=Screen{window:monitor,scene:None,monitors:&monitors};
    let sample=MouseSample{x:150.,y:100.,dy:3.,..Default::default()};let mut inputs=InputValues::default();m.apply(Some(&sample),Some(&screen),&mut inputs);
    assert!((inputs.values["cursor.x"]+2./3.).abs()<1e-9);assert_eq!(inputs.values["cursor.y"],-1.);assert_eq!(inputs.values["cursor.dy"],-3.);assert!(!inputs.values.contains_key("cursor.wheel"));
 }
}

/// Event accumulator independent of the platform hook. A single snapshot is
/// taken per simulation tick, then shared by every module and window.
#[derive(Default)]
pub struct MouseAccumulator {position:Option<(f64,f64)>,dx:f64,dy:f64,wheel:f64,buttons:BTreeMap<String,f64>}
impl MouseAccumulator {
 pub fn move_to(&mut self,x:f64,y:f64){
    if !x.is_finite()||!y.is_finite(){return;}
    if let Some((px,py))=self.position {self.dx+=x-px;self.dy+=y-py;}
    self.position=Some((x,y));
 }
 pub fn button(&mut self,name:&str,down:bool){if !name.is_empty(){self.buttons.insert(name.to_owned(),if down{1.}else{0.});}}
 pub fn wheel(&mut self,delta:f64){if delta.is_finite(){self.wheel+=delta;}}
 pub fn release_all(&mut self){for v in self.buttons.values_mut(){*v=0.;}}
 pub fn snapshot(&mut self)->MouseSample {
    let (x,y)=self.position.unwrap_or((0.,0.));let integral=self.wheel.trunc();
    let clamp=|v:f64,limit:f64|if v.is_finite(){v.clamp(-limit,limit)}else{0.};
    let sample=MouseSample{x,y,dx:clamp(self.dx,10000.),dy:clamp(self.dy,10000.),wheel:clamp(integral,20.),buttons:self.buttons.clone()};
    self.dx=0.;self.dy=0.;self.wheel=if self.wheel.is_finite(){self.wheel-integral}else{0.};sample
 }
}
#[cfg(test)] mod accumulator_tests {
 use super::*;
 #[test] fn motion_buttons_and_fractional_wheel_are_sampled_once(){
    let mut p=MouseAccumulator::default();p.move_to(100.,50.);let a=p.snapshot();assert_eq!((a.dx,a.dy),(0.,0.));
    p.move_to(120.,45.);p.move_to(150.,40.);p.button("left",true);p.wheel(0.6);let b=p.snapshot();assert_eq!((b.dx,b.dy,b.wheel),(50.,-10.,0.));assert_eq!(b.buttons["left"],1.);
    p.wheel(0.6);let c=p.snapshot();assert_eq!((c.dx,c.dy,c.wheel),(0.,0.,1.));p.wheel(0.8);assert_eq!(p.snapshot().wheel,1.);
    p.release_all();assert_eq!(p.snapshot().buttons["left"],0.);
 }
 #[test] fn nonfinite_and_oversized_input_do_not_escape_bounds(){
    let mut p=MouseAccumulator::default();p.move_to(1.,1.);p.move_to(f64::NAN,2.);p.move_to(20001.,-20000.);p.wheel(999.);let x=p.snapshot();assert_eq!((x.dx,x.dy,x.wheel),(10000.,-10000.,20.));assert_eq!(p.snapshot().wheel,0.);
 }
}
