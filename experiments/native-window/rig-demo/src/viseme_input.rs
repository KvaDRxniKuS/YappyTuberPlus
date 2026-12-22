//! Read-only viseme calibration adapter. Host-side FFT integration is pending.
use crate::{audio_level::{LevelAnalyzer,Settings},viseme_analysis::{Spectrum,SpectrumAnalyzer,VisemeAnalysis,BANDS}};
use rig_core::InputValues;
use serde_json::Value;
use std::collections::HashSet;
struct Module {name:String,names:Vec<String>,enabled:Vec<bool>,normalize:bool,model:VisemeAnalysis,analyzer:LevelAnalyzer,values:Vec<f64>}
pub struct VisemeInputs {modules:Vec<Module>,spectrum:SpectrumAnalyzer,last_sample:Option<f64>}
fn ident(s:&str)->bool {let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
fn numeric(v:&Value)->Option<f64>{
 match v {Value::Number(n)=>n.as_f64(),Value::Bool(b)=>Some(if *b{1.}else{0.}),Value::Null=>Some(0.),Value::String(s)=>{let s=s.trim();if s.is_empty(){Some(0.)}else{s.parse().ok()}},_=>None}.filter(|v|v.is_finite())
}
fn template(v:&Value)->Option<Spectrum> {
 let data:Vec<f64>=match v {
    Value::Array(a)=>a.iter().map(numeric).collect::<Option<_>>()?,
    Value::Object(o)=>{let mut indices:Vec<(usize,&Value)>=o.iter().filter(|(k,_)|!k.is_empty()&&k.bytes().all(|c|c.is_ascii_digit())).filter_map(|(k,v)|k.parse::<usize>().ok().map(|i|(i,v))).collect();indices.sort_by_key(|(i,_)|*i);indices.into_iter().map(|(_,v)|numeric(v)).collect::<Option<_>>()?},
    Value::String(s)=>s.split(|c:char|c.is_whitespace()||c==','||c==';').filter(|s|!s.is_empty()).map(|s|s.parse::<f64>().ok().filter(|x|x.is_finite())).collect::<Option<_>>()?,
    _=>return None,
 };
 if data.len()<2{return None;}let mut out=[0.;BANDS];
 for (i,value) in out.iter_mut().enumerate(){let x=i as f64*(data.len()-1) as f64/(BANDS-1) as f64;let left=x.floor() as usize;let right=(left+1).min(data.len()-1);let t=x-left as f64;*value=data[left]*(1.-t)+data[right]*t;}
 let norm=out.iter().map(|x|x*x).sum::<f64>().sqrt();if norm>1e-9{for v in &mut out {*v/=norm;}}else{out.fill(0.);}Some(out)
}
fn templates(entry:&Value)->Vec<Spectrum>{
 let raw=entry.get("templates");let mut values=Vec::new();
 if let Some(raw)=raw.filter(|v|!v.is_null()) {
    if let Some(list)=raw.as_array().filter(|a|a.iter().any(|v|v.is_array()||v.is_object())) {values.extend(list.iter().filter_map(template));}
    else if let Some(value)=template(raw){values.push(value);}
 }
 if values.is_empty(){if let Some(value)=entry.get("template").and_then(template){values.push(value);}}values
}
impl VisemeInputs {
 pub fn compile(raw:&Value)->Result<Self,String>{
    let empty=Vec::new();let mut modules=Vec::new();let mut module_names=HashSet::new();
    for m in raw.get("modules").and_then(Value::as_array).unwrap_or(&empty) {
        if m.get("type").and_then(Value::as_str)!=Some("viseme"){continue;}
        if !m.get("enabled").and_then(Value::as_bool).ok_or("viseme: missing enabled flag")?{continue;}
        let name=m.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("viseme: invalid module name")?.to_owned();if !module_names.insert(name.clone()){return Err("viseme: duplicate module name".into());}
        if m.get("source").and_then(Value::as_str)!=Some("live"){return Err("viseme: only live input supported".into());}
        let c=m.get("config").filter(|v|v.is_object()).ok_or("viseme: invalid config")?;
        if !matches!(c.get("deviceId"),None|Some(Value::Null)) && !matches!(c["deviceId"].as_str(),Some(""|"default")){return Err("viseme: selected microphone not supported".into());}
        if c.get("processing").is_some_and(|v|!v.is_null()&&v.as_bool()!=Some(false)){return Err("viseme: audio processing not supported".into());}
        let defaults=vec![serde_json::json!({"name":"a"}),serde_json::json!({"name":"e"}),serde_json::json!({"name":"i"}),serde_json::json!({"name":"o"}),serde_json::json!({"name":"u"})];
        let entries=c.get("visemes").and_then(Value::as_array).filter(|a|!a.is_empty()).unwrap_or(&defaults);
        let mut names=Vec::new();let mut all=Vec::new();let mut unique=HashSet::new();
        for e in entries {
            let n=e.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("viseme: invalid entry name")?.to_owned();if !unique.insert(n.clone()){return Err("viseme: duplicate entry name".into());}
            names.push(n);all.push(templates(e));
        }
        let disabled:HashSet<&str>=m.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        let enabled=names.iter().map(|n|!disabled.contains(n.as_str())).collect();let values=vec![0.;names.len()];
        let gate=c.get("gate").and_then(numeric).unwrap_or(-50.);let contrast=c.get("contrast").and_then(numeric).unwrap_or(3.);
        let settings=Settings{gain:c.get("gain").and_then(numeric).unwrap_or(1.),..Settings::default()};
        modules.push(Module{name,names,enabled,normalize:c.get("normalize").and_then(Value::as_bool)==Some(true),model:VisemeAnalysis::new(all,gate,contrast)?,analyzer:LevelAnalyzer::new(settings,0.)?,values});
    }
    Ok(Self{modules,spectrum:SpectrumAnalyzer::default(),last_sample:None})
 }
 pub fn needs_capture(&self)->bool{!self.modules.is_empty()}
 pub fn sample(&mut self,bands:&Spectrum,db:f64)->Result<(),String>{for m in &mut self.modules{m.values=m.model.evaluate(bands,db,&m.enabled,m.normalize)?;}Ok(())}
 pub fn sample_audio(&mut self,samples:&[f32],now:f64,sample_rate:f64)->Result<(),String>{
    if !now.is_finite()||now<0.||self.last_sample.is_some_and(|t|now<t){return Err("viseme: invalid time".into());}
    if self.last_sample.is_some_and(|t|now-t<0.04){return Ok(());}
    let bands=self.spectrum.sample(samples,sample_rate)?;
    for m in &mut self.modules {let db=m.analyzer.sample(samples,now)?.db;m.values=m.model.evaluate(&bands,db,&m.enabled,m.normalize)?;}
    self.last_sample=Some(now);Ok(())
 }
 pub fn apply(&self,values:&mut InputValues){for m in &self.modules {for ((name,value),enabled) in m.names.iter().zip(&m.values).zip(&m.enabled) {if *enabled{values.values.insert(format!("{}.{}",m.name,name),*value);}}}}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn reads_calibration_resamples_and_filters_disabled(){
    let p=serde_json::json!({"modules":[{"type":"viseme","enabled":true,"name":"mouth","source":"live","config":{"normalize":true,"visemes":[{"name":"a","templates":[[1,2,3],[1,3,4]]},{"name":"e","template":{"0":1,"1":2,"2":3}}]},"disabledInputs":["e"]}]});
    let mut model=VisemeInputs::compile(&p).unwrap();assert!(model.needs_capture());let shape=template(&serde_json::json!([1,2,3])).unwrap();model.sample(&shape,-20.).unwrap();let mut values=InputValues::default();model.apply(&mut values);assert_eq!(values.values["mouth.a"],1.);assert!(!values.values.contains_key("mouth.e"));
 }
 #[test] fn template_forms_match_frontend_fallbacks(){
    assert_eq!(template(&serde_json::json!([0,1])).unwrap(),template(&serde_json::json!("0, 1")).unwrap());
    assert_eq!(templates(&serde_json::json!({"templates":[["bad",1]],"template":[0,1]})).len(),1);
    assert!(template(&serde_json::json!([1])).is_none());
 }
}
