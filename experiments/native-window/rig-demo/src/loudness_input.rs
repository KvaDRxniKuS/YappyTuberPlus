//! Loudness input evaluation; the host provides one shared microphone snapshot.
use crate::audio_level::{Level,LevelAnalyzer,Settings};
use rig_core::InputValues;
use serde_json::Value;
use std::collections::HashSet;

struct Module {name:String,disabled:HashSet<String>,analyzer:LevelAnalyzer,level:Level}
pub struct LoudnessInputs {modules:Vec<Module>,last_sample:Option<f64>}
fn num(c:&Value,key:&str,default:f64)->Result<f64,String>{match c.get(key) {None|Some(Value::Null)=>Ok(default),Some(v)=>v.as_f64().or_else(||v.as_str().and_then(|s|s.parse().ok())).filter(|v|v.is_finite()).ok_or_else(||format!("loudness: invalid {key}"))}}
fn ident(s:&str)->bool{let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
impl LoudnessInputs {
 pub fn compile(raw:&Value)->Result<Self,String>{
    let mut modules=Vec::new();let mut names=HashSet::new();let empty=Vec::new();
    for module in raw.get("modules").and_then(Value::as_array).unwrap_or(&empty){
        if module.get("type").and_then(Value::as_str)!=Some("loudness"){continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("loudness: missing enabled flag")?{continue;}
        let name=module.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("loudness: invalid name")?.to_owned();
        if !names.insert(name.clone()){return Err("loudness: duplicate name".into());}
        if module.get("source").and_then(Value::as_str)!=Some("live"){return Err("loudness: only live input is supported".into());}
        let c=module.get("config").filter(|v|v.is_object()).ok_or("loudness: invalid config")?;
        if !matches!(c.get("deviceId"),None|Some(Value::Null)) && !matches!(c["deviceId"].as_str(),Some(""|"default")){return Err("loudness: selected microphone is not supported yet".into());}
        if c.get("processing").is_some_and(|v|!v.is_null() && v.as_bool()!=Some(false)){return Err("loudness: microphone processing is not supported yet".into());}
        let settings=Settings{gain:num(c,"gain",1.)?,threshold:num(c,"threshold",-43.)?,attack_ms:num(c,"attack",70.)?,release_ms:num(c,"release",220.)?};
        let disabled=module.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        modules.push(Module{name,disabled,analyzer:LevelAnalyzer::new(settings,0.)?,level:Level{speak:0.,loudness:0.,db:-60.,talking:0.}});
    }
    Ok(Self{modules,last_sample:None})
 }
 pub fn needs_capture(&self)->bool{!self.modules.is_empty()}
 /// Updates no faster than the original 40ms audio timer. Between updates,
 /// all windows and the core see the same immutable level snapshot.
 pub fn sample(&mut self,samples:&[f32],now:f64)->Result<(),String>{
    if !now.is_finite()||now<0.||self.last_sample.is_some_and(|t|now<t){return Err("loudness: invalid time".into());}
    if self.last_sample.is_some_and(|t|now-t<0.04){return Ok(());}
    if samples.is_empty()||samples.iter().any(|x|!x.is_finite()){return Err("loudness: invalid audio sample".into());}
    for module in &mut self.modules {module.level=module.analyzer.sample(samples,now)?;}
    self.last_sample=Some(now);Ok(())
 }
 pub fn apply(&self,values:&mut InputValues){for m in &self.modules {
    for (key,value) in [("speak",m.level.speak),("loudness",m.level.loudness),("db",m.level.db),("talking",m.level.talking)]{
        if !m.disabled.contains(key){values.values.insert(format!("{}.{}",m.name,key),value);}
    }
 }}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn live_modules_share_samples_but_keep_own_settings(){
    let raw=serde_json::json!({"modules":[{"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"default","gain":1,"attack":0},"disabledInputs":["db"]},{"type":"loudness","name":"quiet","enabled":true,"source":"live","config":{"gain":0.1,"attack":0}}]});
    let mut a=LoudnessInputs::compile(&raw).unwrap();assert!(a.needs_capture());a.sample(&[0.1;1024],0.04).unwrap();let mut values=InputValues::default();a.apply(&mut values);
    assert!(!values.values.contains_key("mic.db"));assert_eq!(values.values["mic.talking"],1.);assert!(values.values["mic.speak"]>values.values["quiet.speak"]);
    a.sample(&[0.;1024],0.05).unwrap();let mut unchanged=InputValues::default();a.apply(&mut unchanged);assert_eq!(values.values,unchanged.values);
    a.sample(&[0.;1024],0.09).unwrap();let mut silent=InputValues::default();a.apply(&mut silent);assert_eq!(silent.values["mic.talking"],0.);
 }
 #[test] fn unsupported_device_and_processing_fail_explicitly(){
    let mut p=serde_json::json!({"modules":[{"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"other"}}]});assert!(LoudnessInputs::compile(&p).is_err());
    p["modules"][0]["config"]=serde_json::json!({"processing":true});assert!(LoudnessInputs::compile(&p).is_err());
 }
}
