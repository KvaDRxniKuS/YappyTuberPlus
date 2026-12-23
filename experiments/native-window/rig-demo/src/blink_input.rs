//! Independent, frame-sampled AutoBlink outputs. The host supplies monotonic
//! milliseconds and nonzero entropy for configured seed=0; no UI or RNG owned.
use rig_core::InputValues;
use serde_json::Value;
use std::collections::HashSet;
#[derive(Clone)] struct Output {key:String,period:f64,hold:f64,jitter:f64,min:f64,max:f64,next:f64,until:f64,rng:u32}
#[derive(Clone)] pub struct BlinkInputs {outputs:Vec<Output>}
fn valid_name(s:&str)->bool {let mut i=s.bytes();i.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&i.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
fn finite(o:&Value,k:&str,default:f64)->f64{o.get(k).and_then(Value::as_f64).filter(|v|v.is_finite()).unwrap_or(default)}
fn hash(s:&str)->u32 {let mut v=2166136261u32;for c in s.encode_utf16(){v=(v ^ c as u32).wrapping_mul(16777619);}v}
fn random(seed:&mut u32)->f64 {
 *seed=seed.wrapping_add(0x6d2b79f5);let mut value=*seed;
 value=(value^(value>>15)).wrapping_mul(value|1);
 value^=value.wrapping_add((value^(value>>7)).wrapping_mul(value|61));
 (value^(value>>14)) as f64/4294967296.
}
fn add(a:f64,b:f64)->f64 {let x=a+b;if x.is_finite(){x}else{f64::MAX}}
impl BlinkInputs {
 pub fn compile(raw:&Value,start_ms:f64,entropy:u32)->Result<Self,String>{
    if !start_ms.is_finite()||start_ms<0.{return Err("blink: invalid time".into());}
    let mut outputs=Vec::new();let mut keys=HashSet::new();let empty=Vec::new();
    for module in raw.get("modules").and_then(Value::as_array).unwrap_or(&empty) {
        if module.get("type").and_then(Value::as_str)!=Some("autoblink"){continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("blink: missing enabled flag")?{continue;}
        let name=module.get("name").and_then(Value::as_str).filter(|v|valid_name(v)).ok_or("blink: invalid module name")?;
        let config=module.get("config").filter(|v|v.is_object()).ok_or("blink: invalid config")?;
        let raw_outputs=config.get("outputs").and_then(Value::as_array).filter(|a|!a.is_empty()).cloned().unwrap_or_else(||vec![config.clone()]);
        for (index,o) in raw_outputs.iter().enumerate() {
            let default=if index==0{"blink".to_owned()}else{format!("blink_{}",index+1)};
            let short=o.get("name").and_then(Value::as_str).filter(|s|!s.is_empty()).unwrap_or(&default);
            if !valid_name(short){return Err("blink: noncanonical output name".into());}
            let key=format!("{name}.{short}");if !keys.insert(key.clone()){return Err("blink: duplicate output name".into());}
            if module.get("disabledInputs").and_then(Value::as_array).is_some_and(|v|v.iter().any(|v|v.as_str()==Some(short))){continue;}
            let period=finite(o,"period",4200.).max(0.);let hold=finite(o,"hold",140.).max(0.);let jitter=finite(o,"jitter",35.).max(0.)/100.;
            let min=finite(o,"min",0.);let max=finite(o,"max",1.);let raw_seed=finite(o,"seed",0.).round().clamp(0.,u32::MAX as f64) as u32;
            let seed=if raw_seed==0 {entropy.wrapping_add(index as u32).max(1)}else{raw_seed};let mut rng=hash(&format!("{name}/{short}")) ^ seed.wrapping_mul(0x9e3779b1);
            let delay=period*(0.5+random(&mut rng)*0.5);let next=add(start_ms,delay);
            outputs.push(Output{key,period,hold,jitter,min:min.min(max),max:min.max(max),next,until:0.,rng});
        }
    }
    Ok(Self{outputs})
 }
 pub fn apply(&mut self,now_ms:f64,inputs:&mut InputValues)->Result<(),String>{
    if !now_ms.is_finite()||now_ms<0.{return Err("blink: invalid time".into());}
    for o in &mut self.outputs {
        if now_ms>=o.next {o.until=add(now_ms,o.hold);let spread=o.period*(1.+(random(&mut o.rng)*2.-1.)*o.jitter);let spread=if spread.is_nan()||spread<=0.{0.}else if spread.is_finite(){spread}else{f64::MAX};o.next=add(now_ms,add(o.hold,40.).max(spread));}
        inputs.values.insert(o.key.clone(),if now_ms<o.until{o.max}else{o.min});
    }
    Ok(())
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn seeded_blinks_run_independently_and_honor_disabled(){
    let p=serde_json::json!({"modules":[{"type":"autoblink","name":"auto","enabled":true,"config":{"outputs":[{"name":"blink","period":1000,"hold":100,"jitter":0,"min":0,"max":1,"seed":42},{"name":"other","period":1000,"hold":100,"seed":42}]},"disabledInputs":["other"]}]});
    let mut blink=BlinkInputs::compile(&p,0.,123).unwrap();let mut frame=InputValues::default();blink.apply(0.,&mut frame).unwrap();assert_eq!(frame.values["auto.blink"],0.);assert!(!frame.values.contains_key("auto.other"));
    blink.apply(1000.,&mut frame).unwrap();assert_eq!(frame.values["auto.blink"],1.);blink.apply(1100.,&mut frame).unwrap();assert_eq!(frame.values["auto.blink"],0.);
 }
 #[test] fn mulberry_matches_reference_stream(){let mut seed=1;let actual=random(&mut seed);assert!((actual-0.6270739405881613).abs()<1e-15);}
}
