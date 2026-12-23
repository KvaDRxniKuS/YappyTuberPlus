//! VTube Studio frame normalization and mapping. This stage does not open a
//! socket; the host will supply packets and a monotonic clock.
use rig_core::InputValues;
use serde_json::Value;
use std::collections::{BTreeMap,HashSet};
type Frame=BTreeMap<String,f64>;
fn number(v:&Value)->Option<f64>{match v {Value::Number(n)=>n.as_f64(),Value::Bool(b)=>Some(if *b{1.}else{0.}),Value::String(s) if !s.trim().is_empty()=>s.trim().parse().ok(),_=>None}.filter(|n|n.is_finite())}
fn js_number(v:&Value)->Option<f64>{match v {Value::Null=>Some(0.),Value::String(s) if s.trim().is_empty()=>Some(0.),_=>number(v)}}
fn name(raw:&str)->Option<String>{
    let raw=raw.trim().strip_prefix('=').unwrap_or(raw.trim());let start=raw.find(|c:char|c.is_ascii_alphabetic())?;let mut n=&raw[start..];
    let suffix=if let Some(s)=n.strip_suffix("_L"){n=s;"Left"}else if let Some(s)=n.strip_suffix("_R"){n=s;"Right"}else{""};
    if n.is_empty()||!n.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){return None;}
    let mut out=n.to_owned();out.replace_range(..1,&n[..1].to_ascii_lowercase());out.push_str(suffix);Some(out)
}
fn first<'a>(v:&'a Value,keys:&[&str])->Option<&'a Value>{keys.iter().filter_map(|k|v.get(k)).find(|v|!v.is_null())}
/// Converts one untrusted JSON datagram into the canonical flattened tracker
/// fields. Timestamps are intentionally omitted: they do not prevent staleness.
pub fn parse_frame(bytes:&[u8])->Result<Frame,String>{
    if bytes.len()>65_535{return Err("VTube Studio: packet too large".into());}
    let v:Value=serde_json::from_slice(bytes).map_err(|_|"VTube Studio: invalid JSON")?;if !v.is_object(){return Err("VTube Studio: expected object".into());}
    let mut out=Frame::new();
    if let Some(list)=first(&v,&["BlendShapes","blendShapes","blend_shapes"]).and_then(Value::as_array){for item in list {
        let Some(key)=first(item,&["k","K","key"]).and_then(Value::as_str).and_then(name) else{continue;};
        if let Some(value)=first(item,&["v","V","value"]).and_then(js_number){out.insert(format!("arkit.{key}"),value);}
    }}
    for (keys,prefix,angles) in [(&["Rotation","rotation"][..],"head",true),(&["Position","position"][..],"head",false),(&["EyeLeft","eyeLeft"][..],"eyeLeft",true),(&["EyeRight","eyeRight"][..],"eyeRight",true)] {
        if let Some(vector)=first(&v,keys).filter(|x|x.is_object()){for axis in ["x","y","z"]{if let Some(value)=vector.get(axis).and_then(js_number){out.insert(format!("{prefix}.{}{axis}",if angles{"r"}else{""}),value);}}}
    }
    if out.is_empty(){return Err("VTube Studio: no tracker fields".into());}
    let found=first(&v,&["FaceFound","faceFound"]);let false_found=matches!(found,Some(Value::Bool(false)))||found.and_then(Value::as_f64)==Some(0.);
    out.insert("faceFound".into(),if false_found{0.}else{1.});
    let hotkey=first(&v,&["Hotkey","hotkey"]).and_then(js_number).unwrap_or(0.);out.insert("hotkey".into(),if hotkey>0.{hotkey.round()}else{0.});Ok(out)
}
fn ident(s:&str)->bool {let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
#[derive(Clone)] struct Rule {input:String,path:String,min:Option<f64>,max:Option<f64>,fallback:Option<f64>,offset:f64}
#[derive(Clone,Debug,PartialEq,Eq)] pub struct Endpoint {pub listen_port:u16,pub target:std::net::IpAddr,pub port:u16}
#[derive(Clone)] pub struct VtubeInput {name:String,endpoint:Endpoint,rules:Vec<Rule>,disabled:HashSet<String>,values:Frame,previous:Option<Frame>,changed_at:Option<f64>,stale_seconds:f64}
impl VtubeInput {
 pub fn compile(module:&Value)->Result<Self,String>{
    let name=module.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("VTube Studio: invalid module name")?.to_owned();
    let source=module.get("config").and_then(|c|c.get("source")).filter(|v|v.is_object()).ok_or("VTube Studio: invalid source")?;
    if source.get("transport").and_then(Value::as_str)!=Some("vtuberstudio"){return Err("VTube Studio: unsupported transport".into());}
    let stale=source.get("trackerStaleMs").and_then(number).unwrap_or(3000.).max(0.)/1000.;
    let port=|key:&str|->Result<u16,String>{match source.get(key) {None|Some(Value::Null)=>Ok(21412),Some(v)=>number(v).filter(|n|n.fract()==0. && *n>=1. && *n<=65535.).map(|n|n as u16).ok_or_else(||format!("VTube Studio: invalid {key}"))}};
    let host=source.get("host").and_then(Value::as_str).unwrap_or("").trim();let target=if host.is_empty(){std::net::IpAddr::V4(std::net::Ipv4Addr::BROADCAST)}else{host.parse().map_err(|_|"VTube Studio: host must be an IP address")?};
    if !target.is_ipv4(){return Err("VTube Studio: IPv6 not supported yet".into());}
    let endpoint=Endpoint{listen_port:port("listenPort")?,target,port:port("port")?};
    let offsets=source.get("calibration").and_then(|c|c.get("offsets")).and_then(Value::as_object);
    let disabled=module.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let mapping=source.get("mapping").and_then(Value::as_array).ok_or("VTube Studio: invalid mapping")?;let mut rules=Vec::new();let mut values=Frame::new();
    for r in mapping {
        let input=r.get("input").and_then(Value::as_str).filter(|s|ident(s)).ok_or("VTube Studio: invalid input")?.to_owned();
        let path=r.get("path").and_then(Value::as_str).and_then(|s|s.trim().strip_prefix("$.")).filter(|s|!s.is_empty()&&s.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'.')).ok_or("VTube Studio: unsupported mapping path")?.to_owned();
        if r.get("when").is_some_and(|v|!v.is_null())||r.get("count").and_then(Value::as_bool)==Some(true)||r.get("holdMs").and_then(number).unwrap_or(0.)!=0. {return Err("VTube Studio: conditional, count or hold mapping not supported".into());}
        let optional=|key:&str|->Result<Option<f64>,String>{match r.get(key) {None|Some(Value::Null)=>Ok(None),Some(v)=>number(v).map(Some).ok_or_else(||format!("VTube Studio: invalid {key}"))}};
        let min=optional("min")?;let max=optional("max")?;let fallback=optional("fallback")?;
        let calibratable=path.starts_with("head.")||path.starts_with("eyeLeft.")||path.starts_with("eyeRight.");
        let offset=if calibratable{offsets.and_then(|o|o.get(&path)).and_then(number).unwrap_or(0.)}else{0.};
        values.insert(input.clone(),0.);rules.push(Rule{input,path,min,max,fallback,offset});
    }
    Ok(Self{name,endpoint,rules,disabled,values,previous:None,changed_at:None,stale_seconds:stale})
 }
 pub fn endpoint(&self)->Endpoint{self.endpoint.clone()}
 pub fn ingest(&mut self,bytes:&[u8],now:f64)->Result<(),String>{
    if !now.is_finite()||now<0.||self.changed_at.is_some_and(|t|now<t){return Err("VTube Studio: invalid time".into());}
    let frame=parse_frame(bytes)?;
    if self.previous.as_ref()!=Some(&frame){self.changed_at=Some(now);self.previous=Some(frame.clone());}
    if self.stale(now){self.values.values_mut().for_each(|v|*v=0.);return Ok(());}
    for r in &self.rules {if let Some(mut v)=frame.get(&r.path).map(|v|v-r.offset).or(r.fallback){if let Some(min)=r.min{v=v.max(min);}if let Some(max)=r.max{v=v.min(max);}self.values.insert(r.input.clone(),v);}}
    Ok(())
 }
 fn stale(&self,now:f64)->bool{self.stale_seconds>0.&&self.changed_at.is_some_and(|t|now-t>=self.stale_seconds)}
 pub fn apply(&mut self,now:f64,inputs:&mut InputValues)->Result<(),String>{
    if !now.is_finite()||now<0.||self.changed_at.is_some_and(|t|now<t){return Err("VTube Studio: invalid time".into());}
    if self.stale(now){self.values.values_mut().for_each(|v|*v=0.);}
    for (key,value) in &self.values {if !self.disabled.contains(key){inputs.values.insert(format!("{}.{}",self.name,key),*value);}}Ok(())
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn normalizes_tracks_calibrates_and_resets_stale(){
    let m=serde_json::json!({"name":"vts","config":{"source":{"transport":"vtuberstudio","trackerStaleMs":3000,"calibration":{"offsets":{"head.rx":10}},"mapping":[{"input":"head_x","path":"$.head.rx","min":-90,"max":90,"holdMs":0},{"input":"blink","path":"$.arkit.eyeBlinkLeft","min":0,"max":1},{"input":"found","path":"$.faceFound","min":0,"max":1}]}}});
    let mut input=VtubeInput::compile(&m).unwrap();let packet=br#"{"Rotation":{"x":35},"BlendShapes":[{"k":"EyeBlink_L","v":0.8}],"FaceFound":true}"#;
    input.ingest(packet,1.).unwrap();let mut values=InputValues::default();input.apply(1.,&mut values).unwrap();assert_eq!(values.values["vts.head_x"],25.);assert_eq!(values.values["vts.blink"],0.8);assert_eq!(values.values["vts.found"],1.);
    input.ingest(packet,3.).unwrap();input.apply(4.,&mut values).unwrap();assert_eq!(values.values["vts.head_x"],0.);assert_eq!(values.values["vts.blink"],0.);
    assert!(input.ingest(b"not JSON",5.).is_err());input.ingest(br#"{"Rotation":{"x":41},"FaceFound":false}"#,5.).unwrap();input.apply(5.,&mut values).unwrap();assert_eq!(values.values["vts.head_x"],31.);assert_eq!(values.values["vts.found"],0.);
 }
 #[test] fn refuses_unsupported_mapping_instead_of_faking_it(){
    let m=serde_json::json!({"name":"vts","config":{"source":{"transport":"vtuberstudio","mapping":[{"input":"flag","path":"$.faceFound","holdMs":100}]}}});assert!(VtubeInput::compile(&m).is_err());
 }
}
