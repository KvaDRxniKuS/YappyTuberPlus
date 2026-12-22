//! Device authorization polling scheduler, with no HTTP, token storage or UI.
//! The caller sends the device code only to Twitch's fixed token endpoint over
//! an authenticated TLS connection, and must never log or save that code.
//! This module is not itself a Twitch login implementation.

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State {Waiting,InFlight,Authorized,Denied,Expired,Cancelled}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Reply {Pending,SlowDown,Denied,Expired,Authorized,TransientFailure}

pub struct DeviceFlow {
    // Intentionally no Debug or serialization; the server-issued code is a
    // credential. Dropping/clearing String does not guarantee memory erasure.
    code:String,user_code:String,interval:f64,next:f64,deadline:f64,clock:f64,state:State,
}
impl DeviceFlow {
 pub fn new(device_code:String,user_code:String,interval:f64,expires_in:f64,now:f64)->Result<Self,&'static str>{
    if device_code.is_empty()||device_code.len()>2048||device_code.chars().any(char::is_control){return Err("invalid device code");}
    if user_code.is_empty()||user_code.len()>32||!user_code.bytes().all(|b|b.is_ascii_uppercase()||b.is_ascii_digit()||b==b'-'){return Err("invalid user code");}
    if !now.is_finite()||now<0.||!interval.is_finite()||!(1. ..=3600.).contains(&interval)||!expires_in.is_finite()||!(1. ..=86400.).contains(&expires_in){return Err("invalid device timing");}
    let deadline=now+expires_in;let next=now+interval;if !deadline.is_finite()||!next.is_finite(){return Err("invalid device timing");}
    Ok(Self{code:device_code,user_code,interval,next,deadline,clock:now,state:State::Waiting})
 }
 pub fn user_code(&self)->&str{&self.user_code}
 pub fn state(&self)->State{self.state}
 fn update_clock(&mut self,now:f64)->Result<(),&'static str>{
    if !now.is_finite()||now<self.clock{return Err("invalid device clock");}self.clock=now;
    if matches!(self.state,State::Waiting|State::InFlight)&&now>=self.deadline{self.code.clear();self.state=State::Expired;}
    Ok(())
 }
 /// Returns the sensitive code at most once per polling interval. While a
 /// request is outstanding another cannot be issued. The caller owns the
 /// bounded request timeout and must report transport failures as a reply.
 pub fn poll(&mut self,now:f64)->Result<Option<&str>,&'static str>{
    self.update_clock(now)?;
    if self.state==State::Waiting&&now>=self.next {self.state=State::InFlight;return Ok(Some(&self.code));}Ok(None)
 }
 /// `Authorized` is valid only after the caller has validated a successful
 /// token response. A reply after cancellation/expiry is never accepted.
 pub fn reply(&mut self,now:f64,reply:Reply)->Result<(),&'static str>{
    self.update_clock(now)?;if self.state!=State::InFlight{return Err("no active device request");}
    match reply {
        Reply::Pending|Reply::TransientFailure=>{self.state=State::Waiting;self.next=now+self.interval;}
        Reply::SlowDown=>{self.interval=(self.interval+5.).min(3600.);self.state=State::Waiting;self.next=now+self.interval;}
        Reply::Denied=>{self.code.clear();self.state=State::Denied;}
        Reply::Expired=>{self.code.clear();self.state=State::Expired;}
        Reply::Authorized=>{self.code.clear();self.state=State::Authorized;}
    }Ok(())
 }
 pub fn cancel(&mut self){if matches!(self.state,State::Waiting|State::InFlight){self.code.clear();self.state=State::Cancelled;}}
}
#[cfg(test)] mod tests {
 use super::*;
 fn start()->DeviceFlow{DeviceFlow::new("private-code".into(),"ABCD-1234".into(),5.,30.,0.).unwrap()}
 #[test] fn bounded_polling_backoff_and_success(){let mut f=start();assert_eq!(f.user_code(),"ABCD-1234");assert_eq!(f.poll(4.).unwrap(),None);assert_eq!(f.poll(5.).unwrap(),Some("private-code"));assert_eq!(f.poll(6.).unwrap(),None);f.reply(6.,Reply::Pending).unwrap();assert_eq!(f.poll(10.).unwrap(),None);assert!(f.poll(11.).unwrap().is_some());f.reply(11.,Reply::SlowDown).unwrap();assert_eq!(f.poll(20.).unwrap(),None);assert!(f.poll(21.).unwrap().is_some());f.reply(22.,Reply::Authorized).unwrap();assert_eq!(f.state(),State::Authorized);assert_eq!(f.poll(23.).unwrap(),None);assert!(f.code.is_empty());}
 #[test] fn expiry_cancel_and_late_responses_cannot_authorize(){let mut f=start();assert!(f.poll(5.).unwrap().is_some());assert!(f.reply(30.,Reply::Authorized).is_err());assert_eq!(f.state(),State::Expired);assert!(f.code.is_empty());let mut f=start();assert!(f.poll(5.).unwrap().is_some());f.cancel();assert!(f.reply(6.,Reply::Authorized).is_err());assert_eq!(f.state(),State::Cancelled);}
 #[test] fn invalid_clock_and_device_values_are_rejected(){assert!(DeviceFlow::new("x".into(),"<script>".into(),5.,30.,0.).is_err());let mut f=start();assert!(f.poll(f64::NAN).is_err());assert!(f.poll(5.).unwrap().is_some());assert!(f.reply(4.,Reply::Pending).is_err());f.reply(6.,Reply::TransientFailure).unwrap();assert!(f.poll(11.).unwrap().is_some());}
}
