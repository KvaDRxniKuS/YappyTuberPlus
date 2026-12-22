//! Manual numeric, flag and enum inputs; host owns UI and explicit updates.
use rig_core::InputValues;
use serde_json::Value;
use std::collections::{BTreeMap,HashSet};
struct Manual {name:String,mode:String,states:Vec<String>,value:f64,disabled:HashSet<String>}
pub struct ManualInputs {modules:Vec<Manual>,constants:BTreeMap<String,f64>}
fn number(v:Option<&Value>,default:f64)->f64 {v.and_then(|v|v.as_f64().or_else(||v.as_str().and_then(|s|s.parse().ok()))).filter(|v|v.is_finite()).unwrap_or(default)}
fn ident(s:&str)->bool {let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
impl ManualInputs {
 pub fn compile(raw:&Value)->Result<Self,String>{
    let mut modules=Vec::new();let mut constants=BTreeMap::new();let mut names=HashSet::new();let empty=Vec::new();
    for module in raw.get("modules").and_then(Value::as_array).unwrap_or(&empty){
        if module.get("type").and_then(Value::as_str)!=Some("manual"){continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("manual: missing enabled flag")?{continue;}
        let name=module.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("manual: invalid name")?.to_string();if !names.insert(name.clone()){return Err("manual: duplicate module name".into());}
        let config=module.get("config").filter(|v|v.is_object()).ok_or("manual: invalid config")?;
        let mode=match config.get("mode").and_then(Value::as_str){Some("flag")=>"flag",Some("enum")=>"enum",_=>"number"}.to_string();
        let defaults=vec!["idle".to_string(),"walk".to_string(),"run".to_string()];
        let states=if mode=="enum" {match config.get("states").and_then(Value::as_array).filter(|v|!v.is_empty()){
            Some(raw)=>raw.iter().map(|x|x.get("name").and_then(Value::as_str).filter(|s|ident(s)).map(str::to_owned).ok_or("manual: noncanonical state".to_string())).collect::<Result<Vec<_>,_>>()?,None=>defaults,
        }} else {Vec::new()};
        let mut unique=HashSet::new();for (i,state) in states.iter().enumerate(){if !unique.insert(state.clone()){return Err("manual: duplicate state".into());}constants.entry(format!("{name}_{state}")).or_insert(i as f64);constants.entry(state.clone()).or_insert(i as f64);}
        let value=if mode=="enum" {0.}else{number(config.get("min"),0.).min(number(config.get("max"),1.))};
        let disabled=module.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        modules.push(Manual{name,mode,states,value,disabled});
    }Ok(Self{modules,constants})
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
 #[test] fn enum_flags_constants_and_explicit_updates(){
    let p=serde_json::json!({"modules":[{"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"}]},"disabledInputs":["idle"]}]});
    let mut m=ManualInputs::compile(&p).unwrap();assert_eq!(m.constants()["walk"],1.);assert_eq!(m.constants()["mode_walk"],1.);m.set("mode",1.).unwrap();let mut inputs=InputValues::default();m.apply(&mut inputs);
    assert_eq!(inputs.values["mode.value"],1.);assert_eq!(inputs.values["mode.walk"],1.);assert!(!inputs.values.contains_key("mode.idle"));assert!(m.set("mode",f64::NAN).is_err());
 }
}
