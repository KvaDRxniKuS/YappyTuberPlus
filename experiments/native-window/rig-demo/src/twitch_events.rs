//! Offline EventSub-to-input adapter. This is NOT a Twitch connection: callers
//! must provide authenticated, deduplicated notifications and a monotonic clock.
//! Unsupported mapping shapes are rejected rather than silently approximated.
use rig_core::{InputMark,InputMeta,InputText,InputValues,TextLine};
use serde_json::Value;
use std::collections::{HashMap,HashSet,VecDeque};

const LIMIT:usize=400;
const TTL:f64=120.;
#[derive(Clone)] struct Condition {path:String,equals:Option<String>,contains:Option<String>,ignore_case:bool}
#[derive(Clone)] struct Rule {input:String,path:String,condition:Option<Condition>,min:Option<f64>,max:Option<f64>,fallback:Option<f64>,count:bool,hold:f64,toggle:u8,meta:InputMeta}
#[derive(Clone)] struct TextConfig {path:String,author:Option<String>,input:String,history:usize,retain:f64}
#[derive(Clone)] pub struct TwitchEvents {name:String,rules:Vec<Rule>,disabled:HashSet<String>,values:HashMap<String,f64>,counts:HashMap<String,f64>,holds:HashMap<String,f64>,marks:HashMap<String,VecDeque<(f64,f64)>>,text:Option<TextConfig>,lines:VecDeque<(f64,TextLine)>,clock:f64}
fn ident(s:&str)->bool {let mut b=s.bytes();b.next().is_some_and(|x|x.is_ascii_lowercase()||x==b'_')&&b.all(|x|x.is_ascii_lowercase()||x.is_ascii_digit()||x==b'_')}
fn path(v:&Value,key:&str)->Result<String,String>{let p=v.get(key).and_then(Value::as_str).map(str::trim).filter(|s|s.starts_with("$.")&&s[2..].split('.').all(|p|!p.is_empty()&&p.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'))).ok_or_else(||format!("Twitch: unsupported {key} path"))?;Ok(p.into())}
fn read<'a>(v:&'a Value,path:&str)->Option<&'a Value>{let mut v=v;for key in path[2..].split('.') {v=v.get(key)?;}Some(v)}
fn number(v:&Value)->Option<f64>{let n=match v {Value::Number(n)=>n.as_f64(),Value::Bool(b)=>Some(if *b{1.}else{0.}),Value::String(s) if !s.trim().is_empty()=>s.trim().parse().ok(),_=>None}?;n.is_finite().then_some(n)}
fn optional(v:&Value,key:&str)->Result<Option<f64>,String>{match v.get(key){None|Some(Value::Null)=>Ok(None),Some(v)=>number(v).map(Some).ok_or_else(||format!("Twitch: invalid {key}"))}}
fn matches(rule:&Rule,payload:&Value)->bool {let Some(c)=&rule.condition else{return true;};let text=match read(payload,&c.path){Some(Value::String(s))=>s.clone(),Some(Value::Number(n))=>n.to_string(),Some(Value::Bool(b))=>b.to_string(),_=>String::new()};let text=if c.ignore_case{text.to_lowercase()}else{text};if let Some(expected)=&c.equals{return text==if c.ignore_case{expected.to_lowercase()}else{expected.clone()};}if let Some(expected)=&c.contains{return text.contains(&if c.ignore_case{expected.to_lowercase()}else{expected.clone()});}!text.is_empty()}
impl TwitchEvents {
 pub fn compile(module:&Value)->Result<Self,String>{
    let name=module.get("name").and_then(Value::as_str).filter(|s|ident(s)).ok_or("Twitch: invalid module name")?.to_owned();
    let source=&module["config"]["source"];if source["transport"]!="twitch" {return Err("Twitch: invalid transport".into());}
    let disabled=module.get("disabledInputs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    let list=source.get("mapping").and_then(Value::as_array).ok_or("Twitch: missing mapping")?;if list.len()>1024{return Err("Twitch: too many rules".into());}
    let mut rules=Vec::new();let mut seen=HashSet::new();
    for r in list {
        let input=r.get("input").and_then(Value::as_str).filter(|s|ident(s)).ok_or("Twitch: invalid input")?.to_owned();if !seen.insert(input.clone()){return Err("Twitch: duplicate input".into());}
        let condition=match r.get("when").filter(|v|!v.is_null()){Some(c)=>Some(Condition{path:path(c,"path")?,equals:c.get("equals").and_then(Value::as_str).map(str::to_owned),contains:c.get("contains").and_then(Value::as_str).map(str::to_owned),ignore_case:c["ignoreCase"]==true}),None=>None};
        let min=optional(r,"min")?;let max=optional(r,"max")?;let hold=optional(r,"holdMs")?.unwrap_or(0.).max(0.)/1000.;
        let mode=r.get("rewardMode").and_then(Value::as_str).unwrap_or("");let is_reward=r["event"]=="channel.channel_points_custom_reward_redemption.add"&&input.starts_with("redeem_");
        let toggle=if is_reward && mode=="toggle"{1}else if is_reward && mode=="timed-toggle"{2}else if mode.is_empty(){0}else{return Err("Twitch: unsupported reward mode".into());};
        let kind=r.get("kind").and_then(Value::as_str).unwrap_or("level");if !matches!(kind,"level"|"db"|"flag"){return Err("Twitch: invalid kind".into());}
        let meta=InputMeta{label:r.get("label").and_then(Value::as_str).unwrap_or(&input).into(),min:min.unwrap_or(if kind=="db"{-80.}else{0.}),max:max.unwrap_or(if kind=="db"{0.}else{1.}),step:optional(r,"step")?.unwrap_or(if kind=="flag"{1.}else{0.01}),kind:kind.into()};
        rules.push(Rule{input,path:path(r,"path")?,condition,min,max,fallback:optional(r,"fallback")?,count:r["count"]==true,hold,toggle,meta});
    }
    let text=if let Some(t)=source.get("text").filter(|v|v.is_object()) {let input=t.get("input").and_then(Value::as_str).map(str::to_owned).or_else(||rules.iter().find(|r|r.count).map(|r|r.input.clone())).or_else(||rules.first().map(|r|r.input.clone())).unwrap_or_else(||"text".into());if !ident(&input){return Err("Twitch: invalid text input".into());}Some(TextConfig{path:path(t,"path")?,author:if t.get("authorPath").and_then(Value::as_str).is_some_and(|s|!s.trim().is_empty()){Some(path(t,"authorPath")?)}else{None},input,history:optional(t,"history")?.unwrap_or(12.).round().clamp(1.,100.) as usize,retain:optional(t,"retainSeconds")?.unwrap_or(300.).round().clamp(0.,86400.)})}else{None};
    Ok(Self{name,rules,disabled,values:HashMap::new(),counts:HashMap::new(),holds:HashMap::new(),marks:HashMap::new(),text,lines:VecDeque::new(),clock:0.})
 }
 /// True only for an enabled numeric mapping of this exact adapter. This
 /// confirms configuration, not a live connection or delivery of an event.
 pub fn provides_numeric_input(&self,source:&str)->bool {
    let Some((name,input))=source.split_once('.') else{return false;};
    name==self.name && !self.disabled.contains(input) && self.rules.iter().any(|r|r.input==input)
 }
 /// Match the original external-source error/needs-auth transition: clear
 /// live values and holds, retain count/mark/text history until normal expiry.
 /// This does not imply an active connection or manufacture an event.
 pub fn disconnect(&mut self){self.values.clear();self.holds.clear();}
 fn check(&mut self,now:f64)->Result<(),String>{if !now.is_finite()||now<self.clock{return Err("Twitch: invalid clock".into());}self.clock=now;Ok(())}
 fn mark(&mut self,key:&str,now:f64,weight:f64){let q=self.marks.entry(key.to_owned()).or_default();q.push_back((now,weight));while q.len()>LIMIT||q.front().is_some_and(|(at,_)|now-at>TTL){q.pop_front();}}
 pub fn ingest(&mut self,payload:&Value,now:f64)->Result<(),String>{
    self.check(now)?;let mut mapped=Vec::new();
    for rule in &self.rules {if !matches(rule,payload){continue;}let value=if rule.count{let c=self.counts.entry(rule.input.clone()).or_default();*c+=1.;Some(*c)}else{let raw=read(payload,&rule.path).and_then(number).or(rule.fallback);raw.map(|v|{let v=rule.min.map_or(v,|m|v.max(m));rule.max.map_or(v,|m|v.min(m))})};if let Some(value)=value {mapped.push((rule.input.clone(),value,rule.count,rule.hold,rule.toggle));}}
    for (input,value,count,hold,toggle) in mapped {if count||value!=0.{self.mark(&input,now,if count{1.}else{value});}if toggle>0&&value!=0. {let active=self.holds.get(&input).map_or_else(||self.values.get(&input).copied().unwrap_or(0.)!=0.,|until|*until>now);let next=if active{0.}else{1.};self.holds.remove(&input);if next!=0.&&toggle==2&&hold>0.{self.holds.insert(input.clone(),now+hold);}self.values.insert(input,next);} else {if hold>0.&&value!=0.{self.holds.insert(input.clone(),now+hold);}else if !count{self.holds.remove(&input);}self.values.insert(input,value);}}
    if let Some(t)=&self.text {if let Some(body)=read(payload,&t.path).and_then(Value::as_str).map(str::trim).filter(|s|!s.is_empty()){let author=t.author.as_deref().and_then(|p|read(payload,p)).and_then(Value::as_str).map(str::trim).filter(|s|!s.is_empty()).map(|s|s.chars().take(40).collect());let line=TextLine{text:body.chars().take(200).collect(),author};let input=t.input.clone();let limit=t.history;self.lines.push_back((now,line));while self.lines.len()>limit{self.lines.pop_front();}self.mark(&input,now,1.);}}
    Ok(())
 }
 pub fn apply(&mut self,now:f64,out:&mut InputValues)->Result<(),String>{
    self.check(now)?;let expired:Vec<_>=self.holds.iter().filter(|(_,until)|**until<=now).map(|(k,_)|k.clone()).collect();for key in expired{self.holds.remove(&key);self.values.insert(key,0.);}
    for rule in &self.rules {let key=format!("{}.{}",self.name,rule.input);out.meta.insert(key.clone(),rule.meta.clone());if !self.disabled.contains(&rule.input){out.values.insert(key,*self.values.get(&rule.input).unwrap_or(&0.));}}
    for (key,list) in &mut self.marks {while list.front().is_some_and(|(at,_)|now-at>TTL){list.pop_front();}if !list.is_empty(){out.marks.insert(format!("{}.{}",self.name,key),list.iter().map(|(at,weight)|InputMark{age_ms:(now-at)*1000.,weight:*weight}).collect());}}
    if let Some(t)=&self.text {while t.retain>0.&&self.lines.front().is_some_and(|(at,_)|now-at>t.retain){self.lines.pop_front();}if !self.lines.is_empty(){out.texts.insert(format!("{}.{}",self.name,t.input),InputText{lines:self.lines.iter().map(|(_,l)|l.clone()).collect()});}}
    Ok(())
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn config()->Value{serde_json::json!({"name":"twitch","config":{"source":{"transport":"twitch","text":{"path":"$.payload.event.message.text","authorPath":"$.payload.event.chatter_user_name","input":"chat","history":2,"retainSeconds":5},"mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","min":0,"max":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"},"fallback":1},{"input":"chat","path":"$.payload.event.message.text","count":true,"when":{"path":"$.metadata.subscription_type","equals":"channel.chat.message"}}]}}})}
 #[test] fn reward_timed_toggle_and_marks(){let mut m=TwitchEvents::compile(&config()).unwrap();let e=serde_json::json!({"payload":{"event":{"reward":{"title":"Reward"}}}});m.ingest(&e,1.).unwrap();let mut out=InputValues::default();m.apply(1.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],1.);assert_eq!(out.meta["twitch.redeem_test"].kind,"flag");m.ingest(&e,2.).unwrap();let mut out=InputValues::default();m.apply(2.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],0.);assert_eq!(out.marks["twitch.redeem_test"].len(),2);m.ingest(&e,3.).unwrap();let mut out=InputValues::default();m.apply(6.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],0.);assert!(m.apply(5.,&mut out).is_err());}
 #[test] fn disconnect_clears_active_values_but_preserves_activity_history(){
  let mut m=TwitchEvents::compile(&config()).unwrap();let event=serde_json::json!({"payload":{"event":{"reward":{"title":"Reward"}}}});m.ingest(&event,1.).unwrap();
  let mut out=InputValues::default();m.apply(1.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],1.);assert_eq!(out.marks["twitch.redeem_test"].len(),1);
  m.disconnect();let mut out=InputValues::default();m.apply(2.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],0.);assert_eq!(out.marks["twitch.redeem_test"].len(),1);
  m.ingest(&event,3.).unwrap();let mut out=InputValues::default();m.apply(3.,&mut out).unwrap();assert_eq!(out.values["twitch.redeem_test"],1.);
 }
 #[test] fn chat_history_count_and_expiry(){let mut m=TwitchEvents::compile(&config()).unwrap();for i in 0..3 {let e=serde_json::json!({"metadata":{"subscription_type":"channel.chat.message"},"payload":{"event":{"message":{"text":format!(" hi {i} ")},"chatter_user_name":"alice"}}});m.ingest(&e,i as f64).unwrap();}let mut out=InputValues::default();m.apply(2.,&mut out).unwrap();assert_eq!(out.values["twitch.chat"],3.);assert_eq!(out.texts["twitch.chat"].lines.iter().map(|l|l.text.as_str()).collect::<Vec<_>>(),["hi 1","hi 2"]);assert_eq!(out.marks["twitch.chat"].len(),6);let mut out=InputValues::default();m.apply(121.,&mut out).unwrap();assert!(!out.texts.contains_key("twitch.chat"));assert_eq!(out.marks["twitch.chat"].len(),4);}
 #[test] fn refuses_unsupported_paths_and_nonfinite_time(){let mut c=config();c["config"]["source"]["mapping"][0]["path"]="$['bad']".into();assert!(TwitchEvents::compile(&c).is_err());let mut m=TwitchEvents::compile(&config()).unwrap();assert!(m.ingest(&serde_json::json!({}),f64::NAN).is_err());}
}
