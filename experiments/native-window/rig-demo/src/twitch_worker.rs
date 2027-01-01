//! Experimental Twitch worker. Authentication and network operations run off
//! the UI thread. The window opens it only for a project with one enabled Twitch
//! module, after the user confirms the login dialog; the events reach playback
//! through ProjectPlayback::new_with_twitch. Plain ProjectPlayback::new refuses.
//! Tokens remain memory-only, and are never included in status messages.
use crate::{twitch_device_flow::{DeviceFlow,Reply,State},twitch_notifications::NotificationGate,twitch_plan::TwitchPlan};
use serde_json::Value;
use std::{sync::{atomic::{AtomicBool,Ordering},mpsc::{self,Receiver,SyncSender,TrySendError},Arc,Mutex,MutexGuard},thread,time::{Duration,Instant}};

/// Only `user_code` is intended for display. Never display a device or OAuth token.
pub enum WorkerEvent {AuthorizationCode(String),Live,Notification(Vec<u8>),Error(String)}
pub struct TwitchWorker {rx:Receiver<WorkerEvent>,cancel:Arc<AtomicBool>,queue_gate:Arc<Mutex<()>>}
impl TwitchWorker {
 pub fn try_recv(&self)->Result<WorkerEvent,mpsc::TryRecvError>{self.rx.try_recv()}
 /// Temporarily serialize queue sends and sender shutdown with the host.
 /// The caller must drain the queue and handle an already-disconnected worker
 /// while holding this guard before preparing an edit; keep it until commit or
 /// abort, then release promptly. This does not pause the Twitch server, guard
 /// OS/network buffers, guarantee event delivery, or guard any other input.
 /// The producer holds the lock only for a nonblocking send or sender drop.
 pub fn freeze_queue(&self)->MutexGuard<'_,()>{self.queue_gate.lock().unwrap_or_else(|e|e.into_inner())}
 pub fn cancel(&self){self.cancel.store(true,Ordering::Release);}
}
impl Drop for TwitchWorker {fn drop(&mut self){self.cancel();}}

struct Config {plan:TwitchPlan,channel:String}
enum Auth<T> {Pending,Slow,Denied,Expired,Authorized(T)}
enum SocketMessage {Text(Vec<u8>),Idle,Control,Closed}
trait Service:Send+'static {
 type Token;type Socket;
 fn challenge(&mut self,scopes:&[&str],now:f64)->Result<(String,DeviceFlow),String>;
 fn poll(&mut self,code:&str,scopes:&[&str])->Result<Auth<Self::Token>,String>;
 fn expires(&self,token:&Self::Token)->u64;
 fn refresh(&mut self,token:&Self::Token)->Result<Self::Token,String>;
 fn user(&mut self,token:&Self::Token,channel:Option<&str>)->Result<String,String>;
 fn open(&mut self,url:Option<&str>)->Result<Self::Socket,String>;
 fn receive(&mut self,socket:&mut Self::Socket)->Result<SocketMessage,String>;
 fn subscribe(&mut self,token:&Self::Token,body:&Value)->Result<String,String>;
}
fn cancelled(cancel:&AtomicBool)->Result<(),String>{if cancel.load(Ordering::Acquire){Err("Twitch: вход отменён".into())}else{Ok(())}}
fn send(tx:&SyncSender<WorkerEvent>,gate:&Mutex<()>,event:WorkerEvent)->Result<(),String>{
 let _guard=gate.lock().unwrap_or_else(|e|e.into_inner());
 match tx.try_send(event){Ok(())=>Ok(()),Err(TrySendError::Full(_))=>Err("Twitch: переполнена очередь событий; соединение остановлено".into()),Err(TrySendError::Disconnected(_))=>Err("Twitch: получатель закрыт".into())}
}
fn parse_message(raw:&[u8])->Result<Value,String>{if raw.len()>1024*1024{return Err("Twitch: событие слишком велико".into());}serde_json::from_slice(raw).map_err(|_|"Twitch: некорректное сообщение EventSub".into())}
fn welcome<S:Service>(service:&mut S,socket:&mut S::Socket,started:Instant,cancel:&AtomicBool)->Result<(String,f64),String>{
 let deadline=Instant::now()+Duration::from_secs(30);
 loop {cancelled(cancel)?;if Instant::now()>=deadline{return Err("Twitch: не получено приветствие EventSub".into());}
  match service.receive(socket)? {SocketMessage::Idle|SocketMessage::Control=>continue,SocketMessage::Closed=>return Err("Twitch: EventSub закрылся до приветствия".into()),SocketMessage::Text(raw)=>{
   let msg=parse_message(&raw)?;if msg["metadata"]["message_type"]!="session_welcome"{return Err("Twitch: ожидалось приветствие EventSub".into());}
   let session=msg["payload"]["session"]["id"].as_str().filter(|s|!s.is_empty()&&s.len()<=512&&!s.chars().any(char::is_control)).ok_or("Twitch: неверная сессия")?.to_owned();
   let timeout=msg["payload"]["session"]["keepalive_timeout_seconds"].as_u64().filter(|n|(1..=600).contains(n)).ok_or("Twitch: неверный интервал EventSub")?;
   let _=started;return Ok((session,timeout as f64));
  }}
 }
}
fn run<S:Service>(mut service:S,config:Config,tx:&SyncSender<WorkerEvent>,queue_gate:&Mutex<()>,cancel:&AtomicBool)->Result<(),String>{
 let started=Instant::now();let now=||started.elapsed().as_secs_f64();let scopes=config.plan.scopes();
 cancelled(cancel)?;let(code,mut flow)=service.challenge(&scopes,now())?;send(tx,queue_gate,WorkerEvent::AuthorizationCode(code))?;
 let mut token=loop {cancelled(cancel)?;let time=now();if let Some(code)=flow.poll(time).map_err(str::to_owned)? {
    let result=service.poll(code,&scopes);cancelled(cancel)?;let response=match result{Ok(r)=>r,Err(e)=>{flow.reply(now(),Reply::TransientFailure).map_err(str::to_owned)?;return Err(e)}};
    match response {Auth::Pending=>flow.reply(now(),Reply::Pending),Auth::Slow=>flow.reply(now(),Reply::SlowDown),Auth::Denied=>{flow.reply(now(),Reply::Denied).map_err(str::to_owned)?;return Err("Twitch: во входе отказано".into());},Auth::Expired=>{flow.reply(now(),Reply::Expired).map_err(str::to_owned)?;return Err("Twitch: код входа истёк".into());},Auth::Authorized(token)=>{flow.reply(now(),Reply::Authorized).map_err(str::to_owned)?;break token;}}.map_err(str::to_owned)?;
   }else if flow.state()==State::Expired{return Err("Twitch: код входа истёк".into());}else{thread::sleep(Duration::from_millis(50));}
 };
 let mut refresh_at=now()+(service.expires(&token) as f64*0.8).max(1.);
 cancelled(cancel)?;let own=service.user(&token,None)?;cancelled(cancel)?;let broadcaster=service.user(&token,Some(&config.channel))?;
 cancelled(cancel)?;let mut socket=service.open(None)?;let(session,mut keepalive)=welcome(&mut service,&mut socket,started,cancel)?;
 let mut gate=NotificationGate::default();for body in config.plan.subscriptions(&broadcaster,&own,&session)? {cancelled(cancel)?;let id=service.subscribe(&token,&body)?;let kind=body["type"].as_str().ok_or("Twitch: неверный тип подписки")?;gate.register(&id,kind).map_err(str::to_owned)?;}
 cancelled(cancel)?;send(tx,queue_gate,WorkerEvent::Live)?;let mut last_message=now();
 loop {cancelled(cancel)?;
   if now()>=refresh_at {token=service.refresh(&token)?;refresh_at=now()+(service.expires(&token) as f64*0.8).max(1.);}
   match service.receive(&mut socket)? {
    SocketMessage::Idle=>{if now()-last_message>keepalive+5.{return Err("Twitch: EventSub не отвечает".into());}},
    SocketMessage::Control=>{},SocketMessage::Closed=>return Err("Twitch: EventSub отключён".into()),
    SocketMessage::Text(raw)=>{last_message=now();let msg=parse_message(&raw)?;match msg["metadata"]["message_type"].as_str(){
      Some("session_keepalive")=>{},
      Some("notification")=>{if let Some(pending)=gate.inspect(&raw,now()).map_err(str::to_owned)?{send(tx,queue_gate,WorkerEvent::Notification(raw))?;gate.commit(pending);}},
      Some("session_reconnect")=>{let url=msg["payload"]["session"]["reconnect_url"].as_str().ok_or("Twitch: отсутствует адрес переподключения")?;cancelled(cancel)?;let mut next=service.open(Some(url))?;let(_,timeout)=welcome(&mut service,&mut next,started,cancel)?;socket=next;keepalive=timeout;last_message=now();},
      Some("revocation")=>return Err("Twitch: подписка отозвана".into()),
      _=>return Err("Twitch: неизвестное сообщение EventSub".into()),
    }}
   }
 }
}
fn spawn<S:Service>(service:S,config:Config)->TwitchWorker{
 let(tx,rx)=mpsc::sync_channel(32);let cancel=Arc::new(AtomicBool::new(false));let worker_cancel=cancel.clone();
 let queue_gate=Arc::new(Mutex::new(()));let worker_gate=queue_gate.clone();
 thread::spawn(move||{
  // A producer panic must not drop the sender outside the same gate; otherwise
  // a frozen queue could become disconnected during a host publication.
  let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||run(service,config,&tx,&worker_gate,&worker_cancel)));
  let error=match result {Ok(Ok(()))=>None,Ok(Err(e))=>Some(e),Err(_)=>Some("Twitch: внутренний поток остановился".into())};
  if let Some(e)=error {let _=send(&tx,&worker_gate,WorkerEvent::Error(e));}
  // The receiver must not become disconnected while a host snapshot holds the
  // gate, even if the worker exits between sending its last event and drop.
  let _guard=worker_gate.lock().unwrap_or_else(|e|e.into_inner());drop(tx);
 });
 TwitchWorker{rx,cancel,queue_gate}
}

#[cfg(windows)] mod windows {
 use super::*;use crate::{twitch_http::{Poll,Token,TwitchHttp},twitch_socket::{EventSocket,SocketEvent}};
 struct Network(TwitchHttp);
 impl Service for Network {
  type Token=Token;type Socket=EventSocket;
  fn challenge(&mut self,scopes:&[&str],now:f64)->Result<(String,DeviceFlow),String>{let result=self.0.start_device(scopes)?;let code=result.user_code.clone();Ok((code,result.into_flow(now)?))}
  fn poll(&mut self,code:&str,scopes:&[&str])->Result<Auth<Token>,String>{Ok(match self.0.poll_device(code,scopes)?{Poll::Pending=>Auth::Pending,Poll::SlowDown=>Auth::Slow,Poll::Denied=>Auth::Denied,Poll::Expired=>Auth::Expired,Poll::Authorized(t)=>Auth::Authorized(t)})}
  fn expires(&self,t:&Token)->u64{t.expires_in}
  fn refresh(&mut self,t:&Token)->Result<Token,String>{self.0.refresh(t.refresh_token().ok_or("Twitch: нет токена обновления")?)}
  fn user(&mut self,t:&Token,channel:Option<&str>)->Result<String,String>{self.0.user(t.access_token(),channel)}
  fn open(&mut self,url:Option<&str>)->Result<EventSocket,String>{EventSocket::connect(url)}
  fn receive(&mut self,s:&mut EventSocket)->Result<SocketMessage,String>{Ok(match s.receive()?{SocketEvent::Text(v)=>SocketMessage::Text(v),SocketEvent::Idle=>SocketMessage::Idle,SocketEvent::Control=>SocketMessage::Control,SocketEvent::Closed=>SocketMessage::Closed})}
  fn subscribe(&mut self,t:&Token,body:&Value)->Result<String,String>{self.0.subscribe(t.access_token(),body)}
 }
 impl TwitchWorker {
  /// Call only after explicit user action. The caller must display the code and
  /// explain https://www.twitch.tv/activate; no browser is opened automatically.
  /// Tokens are memory-only and login repeats after the worker stops.
  pub fn start(module:&Value)->Result<Self,String>{
    let source=&module["config"]["source"];let client=source["clientId"].as_str().ok_or("Twitch: не указан Client ID")?;
    let channel=source["channel"].as_str().map(str::trim).map(|s|s.strip_prefix('@').unwrap_or(s)).filter(|s|!s.is_empty()&&s.len()<=25&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')).ok_or("Twitch: неверный канал")?.to_ascii_lowercase();
    let plan=TwitchPlan::compile(module)?;if plan.is_empty(){return Err("Twitch: события не выбраны".into());}
    Ok(spawn(Network(TwitchHttp::new(client)?),Config{plan,channel}))
  }
 }
}

#[cfg(test)] mod tests {
 use super::*;use std::collections::VecDeque;
 struct Fake{messages:VecDeque<SocketMessage>}
 impl Service for Fake {
  type Token=();type Socket=();
  fn challenge(&mut self,_:&[&str],now:f64)->Result<(String,DeviceFlow),String>{Ok(("ABCD-1234".into(),DeviceFlow::new("secret".into(),"ABCD-1234".into(),1.,30.,now).unwrap()))}
  fn poll(&mut self,_:&str,_:&[&str])->Result<Auth<()>,String>{Ok(Auth::Authorized(()))}fn expires(&self,_:&())->u64{3600}fn refresh(&mut self,_:&())->Result<(),String>{Ok(())}
  fn user(&mut self,_:&(),_:Option<&str>)->Result<String,String>{Ok("123".into())}fn open(&mut self,_:Option<&str>)->Result<(),String>{Ok(())}
  fn receive(&mut self,_:&mut())->Result<SocketMessage,String>{Ok(self.messages.pop_front().unwrap_or(SocketMessage::Closed))}fn subscribe(&mut self,_:&(),_:&Value)->Result<String,String>{Ok("sub".into())}
 }
 fn text(v:Value)->SocketMessage{SocketMessage::Text(serde_json::to_vec(&v).unwrap())}
 #[test] fn mocked_auth_session_and_deduplication_feed_one_event(){
  let module=serde_json::json!({"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer"}]}}});let plan=TwitchPlan::compile(&module).unwrap();
  let welcome=serde_json::json!({"metadata":{"message_type":"session_welcome"},"payload":{"session":{"id":"session","keepalive_timeout_seconds":10}}});
  let notification=serde_json::json!({"metadata":{"message_type":"notification","message_id":"m","subscription_type":"channel.cheer"},"payload":{"subscription":{"id":"sub","type":"channel.cheer"},"event":{"bits":5}}});
  let fake=Fake{messages:VecDeque::from([text(welcome),text(notification.clone()),text(notification),SocketMessage::Closed])};let worker=spawn(fake,Config{plan,channel:"test".into()});
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::AuthorizationCode(c) if c=="ABCD-1234"));assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Live));assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Notification(_)));assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Error(_)));
 }
 #[test] fn mocked_server_reconnect_keeps_subscription_and_deduplicates(){
  let module=serde_json::json!({"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer"}]}}});let plan=TwitchPlan::compile(&module).unwrap();
  let welcome=||serde_json::json!({"metadata":{"message_type":"session_welcome"},"payload":{"session":{"id":"session","keepalive_timeout_seconds":10}}});
  let event=|id:&str|serde_json::json!({"metadata":{"message_type":"notification","message_id":id,"subscription_type":"channel.cheer"},"payload":{"subscription":{"id":"sub","type":"channel.cheer"},"event":{"bits":5}}});
  let reconnect=serde_json::json!({"metadata":{"message_type":"session_reconnect"},"payload":{"session":{"reconnect_url":"wss://eventsub.wss.twitch.tv/ws?opaque"}}});
  let fake=Fake{messages:VecDeque::from([text(welcome()),text(event("1")),text(reconnect),text(welcome()),text(event("1")),text(event("2")),SocketMessage::Closed])};
  let worker=spawn(fake,Config{plan,channel:"test".into()});assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::AuthorizationCode(_)));assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Live));
  for id in ["1","2"]{let WorkerEvent::Notification(bytes)=worker.rx.recv_timeout(Duration::from_secs(3)).unwrap() else{panic!("missing event")};let v:Value=serde_json::from_slice(&bytes).unwrap();assert_eq!(v["metadata"]["message_id"],id);}
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Error(_)));
 }
 // The transport here is entirely fake: this verifies the worker's queued,
 // deduplicated notifications through the speculative binding, not Twitch login.
 #[test] fn mocked_worker_events_invalidate_staged_input_and_disconnect(){
  use std::rc::Rc;
  use crate::{draft_scene_stage::{self,DraftAction},project_properties::{Draft,BindingField},project_playback::ProjectPlayback};
  let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
  let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
  raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer","input":"cheer","path":"$.payload.event.bits"}]}}}]);
  let plan=TwitchPlan::compile(&raw["modules"][0]).unwrap();
  let welcome=serde_json::json!({"metadata":{"message_type":"session_welcome"},"payload":{"session":{"id":"session","keepalive_timeout_seconds":10}}});
  let event=serde_json::json!({"metadata":{"message_type":"notification","message_id":"m","subscription_type":"channel.cheer"},"payload":{"subscription":{"id":"sub","type":"channel.cheer"},"event":{"bits":5}}});
  let worker=spawn(Fake{messages:VecDeque::from([text(welcome),text(event.clone()),text(event),SocketMessage::Closed])},Config{plan,channel:"test".into()});
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::AuthorizationCode(_)));assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Live));
  let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();let baseline=playback.prepare(0.,Default::default()).unwrap();
  let id=raw["objects"][0]["id"].as_str().unwrap();let draft=Draft::new(&raw).unwrap();let stage=draft_scene_stage::prepare_action(27,&original,&draft,DraftAction::SetBinding{id,field:BindingField::X,source:"twitch.cheer"},None).unwrap().unwrap();
  let stale=playback.begin_speculative_edit(27,stage.scene()).unwrap().render(&playback,27,0.5,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&playback,27).unwrap();
  let WorkerEvent::Notification(packet)=worker.rx.recv_timeout(Duration::from_secs(3)).unwrap() else{panic!("missing event")};playback.ingest_twitch_bytes(0,&packet,1.).unwrap();assert!(!stale.is_current(&playback,27));drop(stale);
  let active=playback.begin_speculative_edit(27,stage.scene()).unwrap().render(&playback,27,1.1,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&playback,27).unwrap();assert!((active.frame().points[0].x-baseline.points[0].x-5.).abs()<1e-5);assert!((active.frame().points[0].y-baseline.points[0].y-1.1).abs()<1e-5);
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Error(_)));playback.disconnect_twitch();assert!(!active.is_current(&playback,27));drop(active);
  let offline=playback.begin_speculative_edit(27,stage.scene()).unwrap().render(&playback,27,1.2,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&playback,27).unwrap();assert!((offline.frame().points[0].x-baseline.points[0].x).abs()<1e-5);assert!((offline.frame().points[0].y-baseline.points[0].y-1.2).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn cancelled_worker_does_not_continue_authentication(){
  let module=serde_json::json!({"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer"}]}}});let plan=TwitchPlan::compile(&module).unwrap();let fake=Fake{messages:VecDeque::new()};let worker=spawn(fake,Config{plan,channel:"test".into()});
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::AuthorizationCode(_)));worker.cancel();assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Error(_)));
 }
 #[test] fn live_worker_queue_stays_stable_during_snapshot(){
  struct Controlled{messages:mpsc::Receiver<SocketMessage>,seen:mpsc::Sender<()>}
  impl Service for Controlled {
   type Token=();type Socket=();
   fn challenge(&mut self,_:&[&str],now:f64)->Result<(String,DeviceFlow),String>{Ok(("ABCD-1234".into(),DeviceFlow::new("secret".into(),"ABCD-1234".into(),1.,30.,now).unwrap()))}
   fn poll(&mut self,_:&str,_:&[&str])->Result<Auth<()>,String>{Ok(Auth::Authorized(()))}fn expires(&self,_:&())->u64{3600}fn refresh(&mut self,_:&())->Result<(),String>{Ok(())}
   fn user(&mut self,_:&(),_:Option<&str>)->Result<String,String>{Ok("123".into())}fn open(&mut self,_:Option<&str>)->Result<(),String>{Ok(())}
   fn receive(&mut self,_:&mut())->Result<SocketMessage,String>{let m=self.messages.recv_timeout(Duration::from_secs(3)).map_err(|_|"mock timeout")?;self.seen.send(()).map_err(|_|"mock closed")?;Ok(m)}
   fn subscribe(&mut self,_:&(),_:&Value)->Result<String,String>{Ok("sub".into())}
  }
  let module=serde_json::json!({"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer"}]}}});let plan=TwitchPlan::compile(&module).unwrap();
  let (messages,rx)=mpsc::channel();let (seen_tx,seen)=mpsc::channel();let worker=spawn(Controlled{messages:rx,seen:seen_tx},Config{plan,channel:"test".into()});
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::AuthorizationCode(_)));
  messages.send(text(serde_json::json!({"metadata":{"message_type":"session_welcome"},"payload":{"session":{"id":"session","keepalive_timeout_seconds":10}}}))).unwrap();seen.recv_timeout(Duration::from_secs(3)).unwrap();
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Live));
  let guard=worker.freeze_queue();messages.send(text(serde_json::json!({"metadata":{"message_type":"notification","message_id":"m","subscription_type":"channel.cheer"},"payload":{"subscription":{"id":"sub","type":"channel.cheer"},"event":{"bits":5}}}))).unwrap();
  seen.recv_timeout(Duration::from_secs(3)).unwrap();assert!(matches!(worker.try_recv(),Err(mpsc::TryRecvError::Empty)));drop(guard);
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Notification(_)));
  let guard=worker.freeze_queue();messages.send(SocketMessage::Closed).unwrap();seen.recv_timeout(Duration::from_secs(3)).unwrap();assert!(matches!(worker.try_recv(),Err(mpsc::TryRecvError::Empty)));drop(guard);
  assert!(matches!(worker.rx.recv_timeout(Duration::from_secs(3)).unwrap(),WorkerEvent::Error(_)));
 }
 #[test] fn frozen_queue_serializes_send_and_sender_disconnect(){
  let (tx,rx)=mpsc::sync_channel(2);let gate=Arc::new(Mutex::new(()));let held=gate.lock().unwrap();
  let (started_tx,started_rx)=mpsc::channel();let worker_gate=gate.clone();
  let thread=std::thread::spawn(move||{started_tx.send(()).unwrap();send(&tx,&worker_gate,WorkerEvent::Live).unwrap();let _guard=worker_gate.lock().unwrap();drop(tx);});
  started_rx.recv_timeout(Duration::from_secs(1)).unwrap();assert!(matches!(rx.try_recv(),Err(mpsc::TryRecvError::Empty)));
  drop(held);assert!(matches!(rx.recv_timeout(Duration::from_secs(1)),Ok(WorkerEvent::Live)));thread.join().unwrap();assert!(matches!(rx.try_recv(),Err(mpsc::TryRecvError::Disconnected)));
 }
 #[test] fn queue_overflow_is_error_not_silent_drop(){let(tx,_rx)=mpsc::sync_channel(1);send(&tx,&Mutex::new(()),WorkerEvent::Live).unwrap();assert!(send(&tx,&Mutex::new(()),WorkerEvent::Live).unwrap_err().contains("очеред"));}
}
