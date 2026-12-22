//! Compile oscillator module definitions to the rig-core procedural generator.
use rig_core::Pulse;
use serde_json::Value;
use std::collections::{BTreeMap,HashSet};
fn identifier(s:&str)->bool {let mut chars=s.bytes();chars.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_')&&chars.all(|c|c.is_ascii_alphanumeric()||c==b'_')}
fn binding(s:&str)->bool {let p:Vec<_>=s.split('.').collect();p.len()<=3 && p.iter().all(|x|identifier(x))}
fn number(c:&Value,key:&str,default:f64)->f64 {c.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()).unwrap_or(default)}
pub fn extract(raw:&Value)->Result<Vec<Pulse>,String> {
    let modules=match raw.get("modules") {None|Some(Value::Null)=>return Ok(vec![]),Some(v)=>v.as_array().ok_or("oscillator: invalid modules")?};
    let mut result=Vec::new();let mut names=HashSet::new();
    for module in modules {
        if module.get("type").and_then(Value::as_str)!=Some("oscillator"){continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("oscillator: missing enabled flag")?{continue;}
        let name=module.get("name").and_then(Value::as_str).filter(|s|identifier(s)).ok_or("oscillator: invalid name")?;
        if !names.insert(name.to_owned()){return Err("oscillator: duplicate name".into());}
        let config=module.get("config").filter(|v|v.is_object()).ok_or("oscillator: invalid config")?;
        let mut bindings=BTreeMap::new();
        for key in ["frequency","amplitude","offset","phase","curve","amplitudeNoise","frequencyNoise","noiseFrequency","seed","duty"] {
            if let Some(s)=config.get(key).and_then(Value::as_str).filter(|s|binding(s)){bindings.insert(key.to_string(),s.to_string());}
        }
        let wave=config.get("wave").and_then(Value::as_str).filter(|s|matches!(*s,"sine"|"linear"|"triangle"|"square")).unwrap_or("sine");
        result.push(Pulse{name:name.into(),wave:wave.into(),frequency:number(config,"frequency",1.).max(0.),amplitude:number(config,"amplitude",1.),offset:number(config,"offset",0.),phase:number(config,"phase",0.),curve:number(config,"curve",1.),invert:config.get("invert").and_then(Value::as_bool)==Some(true),bindings,
            amplitude_noise:number(config,"amplitudeNoise",0.).clamp(0.,1.),frequency_noise:number(config,"frequencyNoise",0.).clamp(0.,1.),noise_frequency:number(config,"noiseFrequency",1.).max(0.001),seed:number(config,"seed",1.),duty:number(config,"duty",0.5).clamp(0.001,0.999),cycles:None});
    }
    Ok(result)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn frontend_defaults_clamping_and_bindings(){
        let p=serde_json::json!({"modules":[{"type":"oscillator","name":"osc","enabled":true,"config":{"frequency":"mouse.x","wave":"bad","amplitudeNoise":2,"duty":0}}]});
        let pulses=extract(&p).unwrap();let q=&pulses[0];assert_eq!(q.wave,"sine");assert_eq!(q.frequency,1.);assert_eq!(q.bindings["frequency"],"mouse.x");assert_eq!(q.amplitude_noise,1.);assert_eq!(q.duty,0.001);
    }
}
