//! Manual numeric, flag and enum inputs; host owns UI and explicit updates.
use rig_core::InputValues;
use serde_json::Value;
use std::collections::{BTreeMap,HashSet};
struct Manual {name:String,mode:String,states:Vec<String>,value:f64,disabled:HashSet<String>,min:f64,max:f64,step:f64,ambiguous:bool}
/// Experimental runtime control, never an authored module configuration.
#[derive(Clone,Debug,PartialEq)]
pub struct ManualControl {pub name:String,pub mode:String,pub states:Vec<String>,pub value:f64,pub min:f64,pub max:f64,pub step:f64}
impl ManualControl {
    pub fn initial(&self)->f64 {if self.mode=="enum"{0.}else{self.min}}
    /// Slider snaps to the nearest step anchored at min, like an HTML range.
    /// Extremely large/ill-conditioned ranges remain accessible via buttons.
    fn slider_steps(&self)->Option<f64> {
        if self.mode!="number"||![self.min,self.max,self.step,self.value].iter().all(|v|v.is_finite())||self.step<=0. {return None;}
        let span=self.max-self.min;let steps=span/self.step;
        if !span.is_finite()||span<=0.||!steps.is_finite()||steps<1.||steps>4_503_599_627_370_496. {return None;}Some(steps)
    }
    pub fn slider_fraction(&self)->Option<f64>{self.slider_steps()?;Some(((self.value.clamp(self.min,self.max)-self.min)/(self.max-self.min)).clamp(0.,1.))}
    pub fn slider_value(&self,fraction:f64)->Option<f64>{
        let steps=self.slider_steps()?;if !fraction.is_finite(){return None;}
        // Decimal project metadata often produces ratios just below an integer
        // in binary (for example 0.3 / 0.1). Do not lose the final step.
        let nearest=steps.round();let integral=(steps-nearest).abs()<=4.*f64::EPSILON*steps.max(1.);
        let max_step=if integral {nearest}else{steps.floor()};let scaled=if integral {nearest}else{steps};
        let index=(fraction.clamp(0.,1.)*scaled).round().min(max_step);
        let value=self.min+index*self.step;if value.is_finite(){Some(value.clamp(self.min,self.max))}else{None}
    }
    /// Adjacent temporary runtime value. A reversed range is normalized;
    /// flags and enum states jump, numeric controls use configured steps.
    pub fn adjusted(&self,up:bool,coarse:bool)->f64 {
        if self.mode=="enum" {return (self.value.round()+if up{1.}else{-1.}).clamp(0.,self.states.len().saturating_sub(1) as f64);}
        if self.mode=="flag" {return if up{self.max}else{self.min};}
        let delta=self.step*if coarse{10.}else{1.};let next=self.value+if up{delta}else{-delta};
        if !next.is_finite(){return if up{self.max}else{self.min};}next.clamp(self.min,self.max)
    }
}
pub struct ManualInputs {modules:Vec<Manual>,constants:BTreeMap<String,f64>,disabled_modules:Vec<String>}
fn number(v:Option<&Value>,default:f64)->f64 {v.and_then(|v|v.as_f64().or_else(||v.as_str().and_then(|s|s.parse().ok()))).filter(|v|v.is_finite()).unwrap_or(default)}
fn ident(s:&str)->bool {let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
impl ManualInputs {
 pub fn compile(raw:&Value)->Result<Self,String>{
    let mut modules=Vec::new();let mut constants=BTreeMap::new();let mut names=HashSet::new();let mut disabled_modules=Vec::new();let empty=Vec::new();
    let all=raw.get("modules").and_then(Value::as_array).unwrap_or(&empty);let mut owners=BTreeMap::<&str,usize>::new();
    for m in all {if m.get("enabled").and_then(Value::as_bool)==Some(true){if let Some(name)=m.get("name").and_then(Value::as_str){*owners.entry(name).or_default()+=1;}}}
    for module in all{
        if module.get("type").and_then(Value::as_str)!=Some("manual"){continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("manual: missing enabled flag")?{disabled_modules.push(module.get("name").and_then(Value::as_str).unwrap_or("?").to_owned());continue;}
        let name=module.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("manual: invalid name")?.to_string();if !names.insert(name.clone()){return Err("manual: duplicate module name".into());}
        let config=module.get("config").filter(|v|v.is_object()).ok_or("manual: invalid config")?;
        let mode=match config.get("mode").and_then(Value::as_str){Some("flag")=>"flag",Some("enum")=>"enum",_=>"number"}.to_string();
        let defaults=vec!["idle".to_string(),"walk".to_string(),"run".to_string()];
        let states=if mode=="enum" {match config.get("states").and_then(Value::as_array).filter(|v|!v.is_empty()){
            Some(raw)=>raw.iter().map(|x|x.get("name").and_then(Value::as_str).filter(|s|ident(s)).map(str::to_owned).ok_or("manual: noncanonical state".to_string())).collect::<Result<Vec<_>,_>>()?,None=>defaults,
        }} else {Vec::new()};
        let mut unique=HashSet::new();for (i,state) in states.iter().enumerate(){if !unique.insert(state.clone()){return Err("manual: duplicate state".into());}constants.entry(format!("{name}_{state}")).or_insert(i as f64);constants.entry(state.clone()).or_insert(i as f64);}
        let a=number(config.get("min"),0.);let b=number(config.get("max"),1.);let min=a.min(b);let max=a.max(b);
        let step=number(config.get("step"),0.01);let value=if mode=="enum" {0.}else{min};
        let disabled=module.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        // Other enabled modules with the same name may overwrite these values.
        let ambiguous=owners.get(name.as_str()).copied()!=Some(1);
        modules.push(Manual{name,mode,states,value,disabled,min,max,step,ambiguous});
    }Ok(Self{modules,constants,disabled_modules})
 }
 /// Only controls with an unambiguous enabled output and a usable step are
 /// offered. Invalid metadata is not silently written back to the project.
 pub fn controls(&self)->Vec<ManualControl>{self.modules.iter().filter(|m|{
    let output=!m.disabled.contains("value") || (m.mode=="enum" && m.states.iter().any(|s|!m.disabled.contains(s)));
    output && !m.ambiguous && (m.mode!="number" || (m.step.is_finite() && m.step>0.))
 }).map(|m|ManualControl{name:m.name.clone(),mode:m.mode.clone(),states:m.states.clone(),value:m.value,min:m.min,max:m.max,step:m.step}).collect()}
 /// Bounded, read-only diagnostics for the temporary controls. Module names
 /// originate in projects, so strip control characters and cap displayed text.
 pub fn diagnostic_lines(&self)->Vec<String>{
    fn safe(s:&str)->String {let mut t:String=s.chars().filter(|c|!c.is_control()).take(80).collect();if s.chars().count()>80{t.push_str("…");}t}
    let mut lines=Vec::new();
    let available=self.controls();
    lines.push(format!("Ручные входы: доступны {}, включены {}, выключены {}",available.len(),self.modules.len(),self.disabled_modules.len()));
    for m in self.modules.iter().take(32){
        let reason=if m.ambiguous {Some("имя совпадает с другим включённым модулем")}
        else if m.disabled.contains("value") && (m.mode!="enum" || m.states.iter().all(|s|m.disabled.contains(s))){Some("все выходы выключены")}
        else if m.mode=="number" && m.step<=0. {Some("шаг должен быть больше нуля")}
        else {None};
        let name=safe(&m.name);
        if let Some(reason)=reason {lines.push(format!("  {name}: недоступен — {reason}"));continue;}
        let detail=match m.mode.as_str(){
            "enum"=>{let index=m.value.round().clamp(0.,m.states.len().saturating_sub(1) as f64) as usize;format!("состояние {index}: {} (всего {})",safe(m.states.get(index).map(String::as_str).unwrap_or("?")),m.states.len())},
            "flag"=>format!("флаг: {} (значения {} / {})",m.value,m.min,m.max),
            _=>format!("число: {} (диапазон {}…{}, шаг {})",m.value,m.min,m.max,m.step),
        };
        let disabled=m.disabled.len();let suffix=if disabled>0 {format!("; отключённых выходов: {disabled}")}else{String::new()};
        lines.push(format!("  {name}: {detail}{suffix}"));
    }
    for name in self.disabled_modules.iter().take(32usize.saturating_sub(self.modules.len().min(32))){lines.push(format!("  {}: модуль выключен",safe(name)));}
    let total=self.modules.len()+self.disabled_modules.len();if total>32{lines.push(format!("  Ещё модулей не показано: {}",total-32));}
    lines.push("Значения временные: не сохраняются в проект и не входят в историю.".into());lines
 }
 pub fn constants(&self)->&BTreeMap<String,f64>{&self.constants}
 pub fn set(&mut self,name:&str,value:f64)->Result<(),String>{if !value.is_finite(){return Err("manual: nonfinite value".into());}let m=self.modules.iter_mut().find(|m|m.name==name).ok_or("manual: missing module")?;m.value=value;Ok(())}
 pub fn apply(&self,inputs:&mut InputValues){for m in &self.modules {
    let value=if m.mode=="enum"{m.value.round().clamp(0.,(m.states.len()-1) as f64)}else{m.value};
    if !m.disabled.contains("value"){inputs.values.insert(format!("{}.value",m.name),value);}
    if m.mode=="enum" {for (i,state) in m.states.iter().enumerate(){if !m.disabled.contains(state){inputs.values.insert(format!("{}.{}",m.name,state),if i as f64==value {1.}else{0.});}}}
 }}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn slider_matches_browser_range_reference(){
    let cases:serde_json::Value=serde_json::from_slice(include_bytes!("../tests/fixtures/manual-slider-reference.json")).unwrap();
    for item in cases.as_array().unwrap(){let n=|field:&str|item[field].as_f64().unwrap();let c=ManualControl{name:"n".into(),mode:"number".into(),states:vec![],value:n("min"),min:n("min"),max:n("max"),step:n("step")};let actual=c.slider_value(n("fraction")).unwrap();let expected=n("expected");assert!((actual-expected).abs()<1e-10,"{item}: {actual} != {expected}");}
 }
 #[test] fn slider_snaps_to_min_anchored_steps_and_rejects_unsafe_ranges(){
    let mut c=ManualControl{name:"n".into(),mode:"number".into(),states:vec![],value:-1.,min:-1.,max:2.,step:0.25};
    for (p,expected) in [(-1.,-1.),(0.,-1.),(0.5,0.5),(1.,2.),(2.,2.)]{assert_eq!(c.slider_value(p),Some(expected));}
    assert_eq!(c.slider_fraction(),Some(0.));c.value=0.5;assert_eq!(c.slider_fraction(),Some(0.5));assert_eq!(c.slider_value(f64::NAN),None);
    c.min=0.;c.max=1.;c.step=0.3;c.value=0.6;assert!((c.slider_value(1.).unwrap()-0.9).abs()<1e-12);
    c.max=0.3;c.step=0.1;assert!((c.slider_value(1.).unwrap()-0.3).abs()<1e-12);
    c.mode="flag".into();assert_eq!(c.slider_value(0.5),None);c.mode="number".into();c.step=0.;assert_eq!(c.slider_fraction(),None);
    c.step=1.;c.min=-1e308;c.max=1e308;assert_eq!(c.slider_fraction(),None);c.min=0.;c.max=1.;c.step=1e-20;assert_eq!(c.slider_value(0.5),None);
 }
 #[test] fn temporary_controls_handle_ranges_steps_modes_and_disabled_outputs(){
    let p=serde_json::json!({"modules":[
        {"type":"manual","name":"num","enabled":true,"config":{"mode":"number","min":2,"max":-1,"step":0.25}},
        {"type":"manual","name":"flag","enabled":true,"config":{"mode":"flag","min":0,"max":1}},
        {"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"},{"name":"run"}]},"disabledInputs":["value","idle"]},
        {"type":"manual","name":"hidden","enabled":true,"config":{},"disabledInputs":["value"]},
        {"type":"manual","name":"off","enabled":false,"config":{}},
        {"type":"manual","name":"invalid_step","enabled":true,"config":{"step":0}},
        {"type":"manual","name":"collision","enabled":true,"config":{}},
        {"type":"mouse","name":"collision","enabled":true,"config":{}}
    ]});let original=p.clone();let mut m=ManualInputs::compile(&p).unwrap();let c=m.controls();assert_eq!(c.iter().map(|x|x.name.as_str()).collect::<Vec<_>>(),["num","flag","mode"]);
    assert_eq!((c[0].min,c[0].max,c[0].step,c[0].value),(-1.,2.,0.25,-1.));assert_eq!(c[0].adjusted(true,false),-0.75);assert_eq!(c[0].adjusted(true,true),1.5);assert_eq!(c[0].adjusted(false,true),-1.);
    assert_eq!(c[0].initial(),-1.);assert_eq!(c[1].initial(),0.);assert_eq!(c[2].initial(),0.);assert_eq!(c[1].adjusted(true,false),1.);assert_eq!(c[1].adjusted(false,false),0.);assert_eq!(c[2].adjusted(true,true),1.);assert_eq!(c[2].adjusted(false,false),0.);
    m.set("mode",2.).unwrap();let c=m.controls();assert_eq!(c[2].adjusted(true,false),2.);assert_eq!(c[2].adjusted(false,false),1.);let mut inputs=InputValues::default();m.apply(&mut inputs);assert_eq!(inputs.values["mode.run"],1.);assert!(!inputs.values.contains_key("mode.value"));
    let report=m.diagnostic_lines().join("\n");for expected in ["доступны 3", "включены 6", "выключены 1", "num: число", "flag: флаг", "mode: состояние 2: run", "отключённых выходов: 2", "hidden: недоступен", "off: модуль выключен", "шаг должен быть больше нуля", "имя совпадает", "не сохраняются"] {assert!(report.contains(expected),"missing {expected}: {report}");}
    assert!(m.set("num",f64::NAN).is_err());assert_eq!(p,original);
 }
 #[test] fn finite_overflow_and_bad_steps_do_not_escape_runtime_range(){
    let p=serde_json::json!({"modules":[{"type":"manual","name":"large","enabled":true,"config":{"min":-1e300,"max":1e300,"step":1e300}},{"type":"manual","name":"bad","enabled":true,"config":{"step":-1}}]});let mut m=ManualInputs::compile(&p).unwrap();assert_eq!(m.controls().len(),1);m.set("large",1e300).unwrap();assert_eq!(m.controls()[0].adjusted(true,true),1e300);assert_eq!(m.controls()[0].adjusted(false,true),-1e300);
 }
 #[test] fn diagnostics_are_bounded_and_do_not_change_values(){
    let modules=(0..40).map(|i|serde_json::json!({"type":"manual","name":format!("m{i}"),"enabled":i!=39,"config":{"mode":"number","step":0.5}})).collect::<Vec<_>>();
    let raw=serde_json::json!({"modules":modules});let mut m=ManualInputs::compile(&raw).unwrap();m.set("m0",0.5).unwrap();let before=m.controls();let report=m.diagnostic_lines().join("\n");assert!(report.contains("доступны 39"));assert!(report.contains("Ещё модулей не показано: 8"));assert!(!report.contains("m39:"));assert_eq!(m.controls(),before);
 }
 #[test] fn enum_flags_constants_and_explicit_updates(){
    let p=serde_json::json!({"modules":[{"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"}]},"disabledInputs":["idle"]}]});
    let mut m=ManualInputs::compile(&p).unwrap();assert_eq!(m.constants()["walk"],1.);assert_eq!(m.constants()["mode_walk"],1.);m.set("mode",1.).unwrap();let mut inputs=InputValues::default();m.apply(&mut inputs);
    assert_eq!(inputs.values["mode.value"],1.);assert_eq!(inputs.values["mode.walk"],1.);assert!(!inputs.values.contains_key("mode.idle"));assert!(m.set("mode",f64::NAN).is_err());
 }
}
