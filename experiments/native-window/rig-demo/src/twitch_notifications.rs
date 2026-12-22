//! Offline validation/deduplication of EventSub notifications from an already
//! authenticated TLS WebSocket. This does not connect, authenticate a channel,
//! create subscriptions or validate TLS: those are responsibilities of a future
//! transport. Registration must use subscription IDs from Helix responses.
use serde_json::Value;
use std::collections::{HashMap,VecDeque};
const MAX_PACKET:usize=1024*1024;
const MAX_SUBSCRIPTIONS:usize=256;
const MAX_SEEN:usize=4096;
const TTL:f64=600.;

pub struct PendingNotification {id:String,payload:Value}
impl PendingNotification {pub fn payload(&self)->&Value{&self.payload}}
pub struct NotificationGate {subscriptions:HashMap<String,String>,seen:HashMap<String,f64>,order:VecDeque<(String,f64)>,clock:f64}
fn valid_id(s:&str)->bool{!s.is_empty()&&s.len()<=256&&!s.chars().any(char::is_control)}
impl Default for NotificationGate {fn default()->Self{Self{subscriptions:HashMap::new(),seen:HashMap::new(),order:VecDeque::new(),clock:0.}}}
impl NotificationGate {
 /// Register only after the caller has checked the subscription creation
 /// response. Re-registration is idempotent but cannot change an ID's type.
 pub fn register(&mut self,id:&str,kind:&str)->Result<(),&'static str>{
    if !valid_id(id)||!valid_id(kind){return Err("invalid subscription");}
    if let Some(old)=self.subscriptions.get(id){return if old==kind{Ok(())}else{Err("conflicting subscription")};}
    if self.subscriptions.len()>=MAX_SUBSCRIPTIONS{return Err("too many subscriptions");}
    self.subscriptions.insert(id.to_owned(),kind.to_owned());Ok(())
 }
 pub fn unregister(&mut self,id:&str){self.subscriptions.remove(id);}
 /// The caller must handle welcome/keepalive/reconnect/revocation separately.
 /// On a valid but previously committed duplicate this returns `Ok(None)`.
 /// A new notification is not marked seen until `commit` is called, so an
 /// application error cannot silently discard it before ingestion succeeds.
 pub fn inspect(&mut self,raw:&[u8],now:f64)->Result<Option<PendingNotification>,&'static str>{
    if !now.is_finite()||now<self.clock{return Err("invalid notification clock");}self.clock=now;
    while self.order.front().is_some_and(|(_,at)|now-at>TTL){let (id,at)=self.order.pop_front().unwrap();if self.seen.get(&id)==Some(&at){self.seen.remove(&id);}}
    if raw.len()>MAX_PACKET{return Err("notification too large");}
    let payload:Value=serde_json::from_slice(raw).map_err(|_|"invalid notification JSON")?;
    if payload["metadata"]["message_type"]!="notification"{return Err("not a notification");}
    let message_id=payload["metadata"]["message_id"].as_str().filter(|s|valid_id(s)).ok_or("invalid message id")?;
    let kind=payload["metadata"]["subscription_type"].as_str().filter(|s|valid_id(s)).ok_or("invalid subscription type")?;
    let sub=&payload["payload"]["subscription"];
    let id=sub["id"].as_str().filter(|s|valid_id(s)).ok_or("invalid subscription id")?;
    if self.subscriptions.get(id).map(String::as_str)!=Some(kind)||sub["type"].as_str()!=Some(kind)||!payload["payload"]["event"].is_object(){return Err("unregistered notification");}
    if self.seen.contains_key(message_id){return Ok(None);}
    Ok(Some(PendingNotification{id:message_id.to_owned(),payload}))
 }
 /// Commit only after the input adapter accepted the event. The bounded cache
 /// covers reconnect duplicates without unbounded memory. Evicted IDs can recur.
 pub fn commit(&mut self,notification:PendingNotification){
    if self.seen.contains_key(&notification.id){return;}
    self.seen.insert(notification.id.clone(),self.clock);self.order.push_back((notification.id,self.clock));
    while self.order.len()>MAX_SEEN{let (id,at)=self.order.pop_front().unwrap();if self.seen.get(&id)==Some(&at){self.seen.remove(&id);}}
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn event(message:&str,subscription:&str,kind:&str)->Vec<u8>{serde_json::to_vec(&serde_json::json!({"metadata":{"message_type":"notification","message_id":message,"subscription_type":kind},"payload":{"subscription":{"id":subscription,"type":kind},"event":{"value":1}}})).unwrap()}
 #[test] fn accepts_only_registered_notifications_and_deduplicates_after_commit(){let mut g=NotificationGate::default();g.register("sub","channel.cheer").unwrap();let e=event("message","sub","channel.cheer");assert!(g.inspect(&e,0.).unwrap().is_some());let pending=g.inspect(&e,1.).unwrap().unwrap();assert_eq!(pending.payload()["payload"]["event"]["value"],1);g.commit(pending);assert!(g.inspect(&e,2.).unwrap().is_none());assert!(g.inspect(&e,602.).unwrap().is_some());g.unregister("sub");assert!(g.inspect(&e,603.).is_err());}
 #[test] fn rejects_conflicting_registration_and_wrong_envelopes(){let mut g=NotificationGate::default();g.register("sub","channel.cheer").unwrap();assert!(g.register("sub","channel.follow").is_err());assert!(g.inspect(&event("id","sub","channel.follow"),0.).is_err());assert!(g.inspect(br#"{"metadata":{"message_type":"session_keepalive"}}"#,0.).is_err());assert!(g.inspect(&vec![0;MAX_PACKET+1],0.).is_err());assert!(g.inspect(b"{}",f64::NAN).is_err());}
 #[test] fn memory_bound_allows_eviction(){let mut g=NotificationGate::default();g.register("sub","channel.cheer").unwrap();for i in 0..=MAX_SEEN{let e=event(&format!("id{i}"),"sub","channel.cheer");let n=g.inspect(&e,0.).unwrap().unwrap();g.commit(n);}assert_eq!(g.order.len(),MAX_SEEN);assert!(g.inspect(&event("id0","sub","channel.cheer"),0.).unwrap().is_some());assert!(g.inspect(&event("id1","sub","channel.cheer"),0.).unwrap().is_none());}
}
