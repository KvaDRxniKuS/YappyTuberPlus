//! Offline subscription planning only. No HTTP, WebSocket or authentication.
//! Event definitions follow the existing TypeScript Twitch integration.
use serde_json::{json,Value};
use std::collections::HashSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)] enum Extra {None,User,Moderator,From}
#[derive(Clone,Copy,Debug,PartialEq,Eq)] struct Spec {kind:&'static str,version:&'static str,scope:&'static str,extra:Extra}
const SPECS:&[Spec]=&[
 Spec{kind:"channel.chat.message",version:"1",scope:"user:read:chat",extra:Extra::User},
 Spec{kind:"channel.channel_points_custom_reward_redemption.add",version:"1",scope:"channel:read:redemptions",extra:Extra::None},
 Spec{kind:"channel.cheer",version:"1",scope:"bits:read",extra:Extra::None},
 Spec{kind:"channel.follow",version:"2",scope:"moderator:read:followers",extra:Extra::Moderator},
 Spec{kind:"channel.subscribe",version:"1",scope:"channel:read:subscriptions",extra:Extra::None},
 Spec{kind:"channel.subscription.gift",version:"1",scope:"channel:read:subscriptions",extra:Extra::None},
 Spec{kind:"channel.raid",version:"1",scope:"",extra:Extra::From},
 Spec{kind:"channel.hype_train.end",version:"1",scope:"channel:read:hype_train",extra:Extra::None},
];
pub struct TwitchPlan {specs:Vec<Spec>}
impl TwitchPlan {
 /// Compile selected events, deduplicated in the reference list's order. No
 /// credentials are read from project data or returned by this function.
 pub fn compile(module:&Value)->Result<Self,String>{
    let source=&module["config"]["source"];if source["transport"]!="twitch" {return Err("Twitch: invalid transport".into());}
    let mapping=source.get("mapping").and_then(Value::as_array).ok_or("Twitch: missing mapping")?;
    if mapping.len()>1024{return Err("Twitch: too many rules".into());}
    let mut selected=HashSet::new();
    for rule in mapping {if let Some(event)=rule.get("event").and_then(Value::as_str).filter(|s|!s.is_empty()) {
        if !SPECS.iter().any(|s|s.kind==event){return Err(format!("Twitch: unsupported event {event}"));}selected.insert(event);
    }}
    Ok(Self{specs:SPECS.iter().copied().filter(|s|selected.contains(s.kind)).collect()})
 }
 pub fn scopes(&self)->Vec<&'static str>{let mut result=Vec::new();for s in &self.specs {if !s.scope.is_empty()&&!result.contains(&s.scope){result.push(s.scope);}}result}
 pub fn len(&self)->usize{self.specs.len()}
 pub fn is_empty(&self)->bool{self.specs.is_empty()}
 /// Build Helix subscription request bodies after the caller has obtained user
 /// IDs and session ID via authenticated endpoints. Never includes OAuth tokens.
 pub fn subscriptions(&self,broadcaster:&str,own:&str,session:&str)->Result<Vec<Value>,String>{
    fn id(s:&str)->bool {!s.is_empty()&&s.len()<=32&&s.bytes().all(|b|b.is_ascii_digit())}
    if !id(broadcaster)||!id(own){return Err("Twitch: invalid user id".into());}
    if session.is_empty()||session.len()>512||session.chars().any(|c|c.is_control()){return Err("Twitch: invalid session id".into());}
    let mut result=Vec::new();for s in &self.specs {
        let mut condition=serde_json::Map::new();condition.insert("broadcaster_user_id".into(),broadcaster.into());
        let extra=match s.extra {Extra::None=>None,Extra::User=>Some("user_id"),Extra::Moderator=>Some("moderator_user_id"),Extra::From=>Some("from_broadcaster_user_id")};
        if let Some(extra)=extra{condition.insert(extra.into(),own.into());}
        result.push(json!({"type":s.kind,"version":s.version,"condition":condition,"transport":{"method":"websocket","session_id":session}}));
    }Ok(result)
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn module(events:&[&str])->Value{json!({"config":{"source":{"transport":"twitch","mapping":events.iter().map(|e|json!({"event":e})).collect::<Vec<_>>()}}})}
 #[test] fn selects_deduplicates_scopes_and_preserves_reference_order(){
    let plan=TwitchPlan::compile(&module(&["channel.subscription.gift","channel.follow","channel.subscribe","channel.follow","channel.chat.message"])).unwrap();
    assert_eq!(plan.scopes(),["user:read:chat","moderator:read:followers","channel:read:subscriptions"]);assert_eq!(plan.len(),4);
    let requests=plan.subscriptions("100","200","AQID=abc").unwrap();assert_eq!(requests[0]["condition"],json!({"broadcaster_user_id":"100","user_id":"200"}));assert_eq!(requests[1]["version"],"2");assert_eq!(requests[1]["condition"]["moderator_user_id"],"200");assert_eq!(requests[2]["condition"],json!({"broadcaster_user_id":"100"}));
 }
 #[test] fn reward_and_raid_reference_conditions_and_reject_unknown(){
    let plan=TwitchPlan::compile(&module(&["channel.raid","channel.channel_points_custom_reward_redemption.add"])).unwrap();assert_eq!(plan.scopes(),["channel:read:redemptions"]);
    let requests=plan.subscriptions("100","100","session").unwrap();assert_eq!(requests[0]["type"],"channel.channel_points_custom_reward_redemption.add");assert_eq!(requests[1]["condition"],json!({"broadcaster_user_id":"100","from_broadcaster_user_id":"100"}));
    assert!(TwitchPlan::compile(&module(&["unknown.event"])).is_err());assert!(plan.subscriptions("", "100","session").is_err());assert!(plan.subscriptions("100","100","session\nsecret").is_err());
 }
}
