//! Native-only preferences: autosave on/off and its interval. They are not
//! project data. The window stores them as JSON under %APPDATA%\YappyTuberPlus.
//! This module only parses, validates and changes values. A broken or unknown
//! file falls back to the defaults (autosave off, 5 minutes).
use crate::autosave_schedule::{ALLOWED_MINUTES,DEFAULT_MINUTES};
use crate::vtube_input::Endpoint;
use serde_json::Value;
use std::net::{IpAddr,Ipv4Addr};

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct NativePrefs {pub autosave:bool,pub autosave_minutes:u32,pub vtube_host:Option<Ipv4Addr>}

impl Default for NativePrefs {
    fn default()->Self {Self{autosave:false,autosave_minutes:DEFAULT_MINUTES,vtube_host:None}}
}

impl NativePrefs {
    pub fn parse(bytes:&[u8])->Self {
        let Ok(value)=serde_json::from_slice::<Value>(bytes) else {return Self::default();};
        let autosave=value.get("autosave").and_then(Value::as_bool).unwrap_or(false);
        let autosave_minutes=value.get("autosaveMinutes").and_then(Value::as_u64)
            .and_then(|m|u32::try_from(m).ok()).filter(|m|ALLOWED_MINUTES.contains(m)).unwrap_or(DEFAULT_MINUTES);
        // The editor keeps the phone address in the window profile, not in the project.
        let vtube_host=value.get("vtubeHost").and_then(Value::as_str).map(str::trim).filter(|s|!s.is_empty()).and_then(|s|s.parse::<Ipv4Addr>().ok());
        Self{autosave,autosave_minutes,vtube_host}
    }
    pub fn to_json(&self)->String {
        serde_json::json!({"autosave":self.autosave,"autosaveMinutes":self.autosave_minutes,"vtubeHost":self.vtube_host.map(|ip|ip.to_string())}).to_string()
    }
    pub fn toggled(self)->Self {Self{autosave:!self.autosave,..self}}
    /// Next WebView interval; 60 minutes wraps to 1 minute.
    pub fn cycled(self)->Self {
        let index=ALLOWED_MINUTES.iter().position(|m|*m==self.autosave_minutes).unwrap_or(0);
        Self{autosave_minutes:ALLOWED_MINUTES[(index+1)%ALLOWED_MINUTES.len()],..self}
    }
    pub fn status_text(&self)->String {
        if self.autosave {
            format!("Автосохранение включено: каждые {} мин. Файл перезаписывается без диалога. F5 — выкл, Shift+F5 — интервал.",self.autosave_minutes)
        } else {
            format!("Автосохранение выключено (интервал {} мин). F5 — вкл, Shift+F5 — интервал.",self.autosave_minutes)
        }
    }
}

/// Phone address for VTube Studio when the project has none. Only a broadcast
/// target is replaced; an address written into the project always wins.
pub fn vtube_endpoint(mut endpoint:Endpoint,host:Option<Ipv4Addr>)->Endpoint {
    if let Some(ip)=host {if endpoint.target==IpAddr::V4(Ipv4Addr::BROADCAST) {endpoint.target=IpAddr::V4(ip);}}
    endpoint
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn valid_file_is_read(){
        let p=NativePrefs::parse(br#"{"autosave":true,"autosaveMinutes":15}"#);
        assert_eq!(p,NativePrefs{autosave:true,autosave_minutes:15,vtube_host:None});
    }
    #[test] fn broken_values_fall_back_per_field(){
        assert_eq!(NativePrefs::parse(b"not json"),NativePrefs::default());
        assert_eq!(NativePrefs::parse(br#"{"autosave":"yes","autosaveMinutes":2}"#),NativePrefs{autosave:false,autosave_minutes:DEFAULT_MINUTES,vtube_host:None});
        assert_eq!(NativePrefs::parse(br#"{"autosave":true,"autosaveMinutes":-5}"#),NativePrefs{autosave:true,autosave_minutes:DEFAULT_MINUTES,vtube_host:None});
    }
    #[test] fn vtube_host_is_read_trimmed_and_invalid_is_ignored(){
        let p=NativePrefs::parse(br#"{"autosave":true,"autosaveMinutes":15,"vtubeHost":" 192.168.1.20 "}"#);
        assert_eq!(p.vtube_host,Some(Ipv4Addr::new(192,168,1,20)));
        assert_eq!(NativePrefs::parse(br#"{"vtubeHost":"not an ip"}"#).vtube_host,None);
        assert_eq!(NativePrefs::parse(br#"{"vtubeHost":""}"#).vtube_host,None);
        assert_eq!(NativePrefs::parse(p.to_json().as_bytes()),p);
    }
    #[test] fn vtube_host_replaces_only_a_broadcast_target(){
        let phone=Ipv4Addr::new(192,168,1,20);
        let broadcast=Endpoint{listen_port:21412,target:IpAddr::V4(Ipv4Addr::BROADCAST),port:21412};
        assert_eq!(vtube_endpoint(broadcast.clone(),Some(phone)).target,IpAddr::V4(phone));
        assert_eq!(vtube_endpoint(broadcast.clone(),None),broadcast);
        let explicit=Endpoint{target:IpAddr::V4(Ipv4Addr::new(10,0,0,5)),..broadcast.clone()};
        assert_eq!(vtube_endpoint(explicit.clone(),Some(phone)),explicit);
    }
    #[test] fn toggle_and_cycle_wrap_and_round_trip(){
        let off=NativePrefs::default();
        assert!(off.toggled().autosave);assert!(!off.toggled().toggled().autosave);
        let mut p=NativePrefs{autosave:true,autosave_minutes:60,vtube_host:None};
        p=p.cycled();assert_eq!(p.autosave_minutes,1);
        assert_eq!(NativePrefs::parse(p.to_json().as_bytes()),p);
    }
}
