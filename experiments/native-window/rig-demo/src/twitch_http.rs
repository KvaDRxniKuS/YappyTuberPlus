//! Bounded Twitch HTTPS operations. This module does not start threads, create
//! a UI, persist credentials or connect to EventSub. Callers must execute it off
//! the render thread. Responses and transport errors never include tokens or
//! response bodies in diagnostics. Endpoints are fixed; redirects are refused.
use serde_json::Value;
use std::io::Read;
use std::time::Duration;
const DEVICE:&str="https://id.twitch.tv/oauth2/device";
const TOKEN:&str="https://id.twitch.tv/oauth2/token";
const USERS:&str="https://api.twitch.tv/helix/users";
const SUBSCRIPTIONS:&str="https://api.twitch.tv/helix/eventsub/subscriptions";
const MAX_RESPONSE:usize=1024*1024;

// Intentionally no Debug/Display implementations: these may hold credentials.
struct Request {method:Method,url:String,client_id:Option<String>,bearer:Option<String>,body:Body}
enum Method {Get,Post}
enum Body {Empty,Form(Vec<(String,String)>),Json(Vec<u8>)}
struct Response {status:u16,body:Vec<u8>}
trait Transport {fn request(&self,request:&Request)->Result<Response,&'static str>;}
fn safe_credential(s:&str,max:usize)->bool{!s.is_empty()&&s.len()<=max&&!s.chars().any(char::is_control)}
fn client_id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|c|c.is_ascii_alphanumeric())}
fn login(s:&str)->bool{!s.is_empty()&&s.len()<=25&&s.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_')}
fn response_json(response:Response)->Result<(u16,Value),String>{
    if response.body.len()>MAX_RESPONSE{return Err("Twitch: ответ слишком велик".into());}
    let body=serde_json::from_slice(&response.body).map_err(|_|"Twitch: некорректный ответ JSON".to_string())?;Ok((response.status,body))
}
fn text<'a>(v:&'a Value,key:&str,max:usize)->Result<&'a str,String>{v.get(key).and_then(Value::as_str).filter(|s|safe_credential(s,max)).ok_or_else(||format!("Twitch: некорректное поле {key}"))}
fn number(v:&Value,key:&str,default:u64,max:u64)->Result<u64,String>{match v.get(key){None|Some(Value::Null)=>Ok(default),Some(v)=>v.as_u64().filter(|n|*n>0&&*n<=max).ok_or_else(||format!("Twitch: некорректное поле {key}"))}}
fn form(values:&[(&str,&str)])->Body{Body::Form(values.iter().map(|(k,v)|((*k).into(),(*v).into())).collect())}

/// Device code is a credential and has no Debug/serialization implementation.
pub struct DeviceStart {device_code:String,pub user_code:String,pub interval:u64,pub expires_in:u64}
impl DeviceStart {
 pub fn into_flow(self,now:f64)->Result<crate::twitch_device_flow::DeviceFlow,String>{crate::twitch_device_flow::DeviceFlow::new(self.device_code,self.user_code,self.interval as f64,self.expires_in as f64,now).map_err(str::to_owned)}
}
/// Secrets exist only in memory here; persistence and secure deletion are not
/// implemented. Never write these into a project or application logs.
pub struct Token {access:String,refresh:Option<String>,pub expires_in:u64}
impl Token {pub fn access_token(&self)->&str{&self.access} pub fn refresh_token(&self)->Option<&str>{self.refresh.as_deref()}}
pub enum Poll {Pending,SlowDown,Denied,Expired,Authorized(Token)}
pub struct Api<T>{transport:T,client_id:String}
impl<T:Transport> Api<T> {
 fn new(transport:T,client:&str)->Result<Self,String>{if !client_id(client){return Err("Twitch: неверный Client ID".into());}Ok(Self{transport,client_id:client.into()})}
 fn request(&self,req:Request)->Result<(u16,Value),String>{let result=self.transport.request(&req).map_err(|_|"Twitch: ошибка защищённого соединения".to_string())?;response_json(result)}
 fn request_auth(&self,method:Method,url:&str,bearer:&str,body:Body)->Result<(u16,Value),String>{if !safe_credential(bearer,4096){return Err("Twitch: неверный токен".into());}self.request(Request{method,url:url.into(),client_id:Some(self.client_id.clone()),bearer:Some(bearer.into()),body})}
 fn start_device(&self,scopes:&[&str])->Result<DeviceStart,String>{
    if scopes.len()>64||scopes.iter().any(|s|s.is_empty()||s.len()>128||!s.bytes().all(|c|c.is_ascii_lowercase()||matches!(c,b':'|b'_'))){return Err("Twitch: неверные права".into());}
    let scopes=scopes.join(" ");let req=Request{method:Method::Post,url:DEVICE.into(),client_id:None,bearer:None,body:form(&[("client_id",&self.client_id),("scopes",&scopes)])};
    let(status,body)=self.request(req)?;if status!=200{return Err(format!("Twitch: не удалось получить код входа ({status})"));}
    Ok(DeviceStart{device_code:text(&body,"device_code",2048)?.into(),user_code:text(&body,"user_code",32)?.into(),interval:number(&body,"interval",5,3600)?,expires_in:number(&body,"expires_in",1800,86400)?})
 }
 fn poll_device(&self,device_code:&str,scopes:&[&str])->Result<Poll,String>{
    if !safe_credential(device_code,2048)||scopes.len()>64||scopes.iter().any(|s|s.is_empty()||s.len()>128||!s.bytes().all(|c|c.is_ascii_lowercase()||matches!(c,b':'|b'_'))){return Err("Twitch: неверные параметры входа".into());}
    let scopes=scopes.join(" ");let req=Request{method:Method::Post,url:TOKEN.into(),client_id:None,bearer:None,body:form(&[("client_id",&self.client_id),("scopes",&scopes),("device_code",device_code),("grant_type","urn:ietf:params:oauth:grant-type:device_code")])};
    let(status,body)=self.request(req)?;if status==200{return Ok(Poll::Authorized(parse_token(&body,None)?));}
    Ok(match body.get("message").and_then(Value::as_str){Some("authorization_pending")=>Poll::Pending,Some("slow_down")=>Poll::SlowDown,Some("access_denied")=>Poll::Denied,Some("expired_token")=>Poll::Expired,_=>return Err(format!("Twitch: ошибка входа ({status})"))})
 }
 fn refresh(&self,refresh:&str)->Result<Token,String>{
    if !safe_credential(refresh,4096){return Err("Twitch: неверный refresh-токен".into());}
    let req=Request{method:Method::Post,url:TOKEN.into(),client_id:None,bearer:None,body:form(&[("client_id",&self.client_id),("grant_type","refresh_token"),("refresh_token",refresh)])};
    let(status,body)=self.request(req)?;if status!=200{return Err(format!("Twitch: не удалось обновить вход ({status})"));}parse_token(&body,Some(refresh))
 }
 fn user(&self,access:&str,channel:Option<&str>)->Result<String,String>{
    let url=if let Some(channel)=channel{if !login(channel){return Err("Twitch: неверное имя канала".into());}format!("{USERS}?login={channel}")}else{USERS.into()};
    let(status,body)=self.request_auth(Method::Get,&url,access,Body::Empty)?;if status!=200{return Err(format!("Twitch: не удалось получить пользователя ({status})"));}
    let id=body["data"].as_array().and_then(|a|a.first()).and_then(|u|u["id"].as_str()).filter(|s|!s.is_empty()&&s.len()<=32&&s.bytes().all(|b|b.is_ascii_digit())).ok_or("Twitch: пользователь не найден")?;Ok(id.into())
 }
 fn subscribe(&self,access:&str,body:&Value)->Result<String,String>{
    let bytes=serde_json::to_vec(body).map_err(|_|"Twitch: некорректная подписка")?;if bytes.len()>32*1024{return Err("Twitch: подписка слишком велика".into());}
    let(status,body)=self.request_auth(Method::Post,SUBSCRIPTIONS,access,Body::Json(bytes))?;if status!=202{return Err(format!("Twitch: подписка отклонена ({status})"));}
    let id=body["data"].as_array().and_then(|a|a.first()).and_then(|v|v["id"].as_str()).filter(|s|safe_credential(s,256)).ok_or("Twitch: подписка не вернула ID")?;Ok(id.into())
 }
}
fn parse_token(body:&Value,old_refresh:Option<&str>)->Result<Token,String>{
 let access=text(body,"access_token",4096)?.to_owned();let refresh=match body.get("refresh_token"){Some(Value::String(s)) if safe_credential(s,4096)=>Some(s.clone()),None|Some(Value::Null)=>old_refresh.map(str::to_owned),_=>return Err("Twitch: некорректный refresh-токен".into())};
 Ok(Token{access,refresh,expires_in:number(body,"expires_in",3600,365*24*3600)?})
}

#[cfg(windows)]
mod windows {
 use super::*;
 /// This synchronous client belongs on a background worker, never the UI or
 /// simulation thread. ureq/rustls default certificate and hostname checks are
 /// retained. Redirects are disabled, including cross-host redirects.
 pub struct Https {agent:ureq::Agent}
 impl Https {pub fn new()->Self{Self{agent:ureq::AgentBuilder::new().redirects(0).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(15)).timeout_write(Duration::from_secs(15)).build()}}}
 impl Transport for Https {
  fn request(&self,r:&Request)->Result<Response,&'static str>{
    let mut req=match r.method{Method::Get=>self.agent.get(&r.url),Method::Post=>self.agent.post(&r.url)};
    if let Some(id)=&r.client_id{req=req.set("Client-Id",id);}if let Some(token)=&r.bearer{req=req.set("Authorization",&format!("Bearer {token}"));}
    let response=match &r.body {Body::Empty=>req.call(),Body::Form(pairs)=>{let values:Vec<(&str,&str)>=pairs.iter().map(|(k,v)|(k.as_str(),v.as_str())).collect();req.send_form(&values)},Body::Json(bytes)=>req.set("Content-Type","application/json").send_bytes(bytes)};
    let response=match response{Ok(r)=>r,Err(ureq::Error::Status(_,r))=>r,Err(ureq::Error::Transport(_))=>return Err("network")};
    let status=response.status();let mut bytes=Vec::new();response.into_reader().take((MAX_RESPONSE+1) as u64).read_to_end(&mut bytes).map_err(|_|"read")?;if bytes.len()>MAX_RESPONSE{return Err("response too large");}Ok(Response{status,body:bytes})
  }
 }
 pub struct TwitchHttp {api:Api<Https>}
 impl TwitchHttp {
    pub fn new(client_id:&str)->Result<Self,String>{Ok(Self{api:Api::new(Https::new(),client_id)?})}
    pub fn start_device(&self,scopes:&[&str])->Result<DeviceStart,String>{self.api.start_device(scopes)}
    pub fn poll_device(&self,device_code:&str,scopes:&[&str])->Result<Poll,String>{self.api.poll_device(device_code,scopes)}
    pub fn refresh(&self,refresh:&str)->Result<Token,String>{self.api.refresh(refresh)}
    pub fn user(&self,access:&str,channel:Option<&str>)->Result<String,String>{self.api.user(access,channel)}
    pub fn subscribe(&self,access:&str,body:&Value)->Result<String,String>{self.api.subscribe(access,body)}
 }
}
#[cfg(windows)] pub use windows::TwitchHttp;

#[cfg(test)] mod tests {
 use super::*;use std::cell::RefCell;
 struct Fake {response:RefCell<Response>}
 impl Transport for Fake {fn request(&self,r:&Request)->Result<Response,&'static str>{assert!(!r.url.contains("secret"));assert!(!r.url.contains("\n"));let response=self.response.borrow();Ok(Response{status:response.status,body:response.body.clone()})}}
 fn api(status:u16,body:Value)->Api<Fake>{Api::new(Fake{response:RefCell::new(Response{status,body:serde_json::to_vec(&body).unwrap()})},"client123").unwrap()}
 #[test] fn device_and_token_flow_does_not_put_secrets_in_urls(){let a=api(200,serde_json::json!({"device_code":"secret_device","user_code":"ABCD-1234","interval":5,"expires_in":60}));let start=a.start_device(&["channel:read:redemptions"]).unwrap();let mut flow=start.into_flow(0.).unwrap();assert_eq!(flow.poll(5.).unwrap(),Some("secret_device"));let t=api(200,serde_json::json!({"access_token":"secret_access","refresh_token":"secret_refresh","expires_in":3600}));let Poll::Authorized(token)=t.poll_device("secret_device",&[]).unwrap() else{panic!("expected token")};assert_eq!(token.access_token(),"secret_access");assert_eq!(token.refresh_token(),Some("secret_refresh"));}
 #[test] fn oauth_failures_are_typed_and_do_not_echo_server_body(){let a=api(400,serde_json::json!({"message":"authorization_pending"}));assert!(matches!(a.poll_device("secret_device",&[]).unwrap(),Poll::Pending));let a=api(400,serde_json::json!({"message":"secret token"}));let error=match a.poll_device("secret_device",&[]){Err(e)=>e,_=>panic!("expected failure")};assert!(!error.contains("secret"));assert!(a.user("secret_access",Some("a?token=secret")).is_err());}
 #[test] fn user_subscription_and_refresh_responses_are_validated(){let a=api(200,serde_json::json!({"data":[{"id":"123"}]}));assert_eq!(a.user("secret_access",Some("test_user")).unwrap(),"123");let a=api(202,serde_json::json!({"data":[{"id":"sub-id"}]}));assert_eq!(a.subscribe("secret_access",&serde_json::json!({"type":"channel.cheer"})).unwrap(),"sub-id");let a=api(200,serde_json::json!({"access_token":"secret_next"}));assert_eq!(a.refresh("secret_refresh").unwrap().refresh_token(),Some("secret_refresh"));}
}
