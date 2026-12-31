//! Native-only preferences: autosave on/off and its interval. They are not
//! project data. The window stores them as JSON under %APPDATA%\YappyTuberPlus.
//! This module only parses, validates and changes values. A broken or unknown
//! file falls back to the defaults (autosave off, 5 minutes).
use crate::autosave_schedule::{ALLOWED_MINUTES,DEFAULT_MINUTES};
use serde_json::Value;

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct NativePrefs {pub autosave:bool,pub autosave_minutes:u32}

impl Default for NativePrefs {
    fn default()->Self {Self{autosave:false,autosave_minutes:DEFAULT_MINUTES}}
}

impl NativePrefs {
    pub fn parse(bytes:&[u8])->Self {
        let Ok(value)=serde_json::from_slice::<Value>(bytes) else {return Self::default();};
        let autosave=value.get("autosave").and_then(Value::as_bool).unwrap_or(false);
        let autosave_minutes=value.get("autosaveMinutes").and_then(Value::as_u64)
            .and_then(|m|u32::try_from(m).ok()).filter(|m|ALLOWED_MINUTES.contains(m)).unwrap_or(DEFAULT_MINUTES);
        Self{autosave,autosave_minutes}
    }
    pub fn to_json(&self)->String {
        serde_json::json!({"autosave":self.autosave,"autosaveMinutes":self.autosave_minutes}).to_string()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn valid_file_is_read(){
        let p=NativePrefs::parse(br#"{"autosave":true,"autosaveMinutes":15}"#);
        assert_eq!(p,NativePrefs{autosave:true,autosave_minutes:15});
    }
    #[test] fn broken_values_fall_back_per_field(){
        assert_eq!(NativePrefs::parse(b"not json"),NativePrefs::default());
        assert_eq!(NativePrefs::parse(br#"{"autosave":"yes","autosaveMinutes":2}"#),NativePrefs{autosave:false,autosave_minutes:DEFAULT_MINUTES});
        assert_eq!(NativePrefs::parse(br#"{"autosave":true,"autosaveMinutes":-5}"#),NativePrefs{autosave:true,autosave_minutes:DEFAULT_MINUTES});
    }
    #[test] fn toggle_and_cycle_wrap_and_round_trip(){
        let off=NativePrefs::default();
        assert!(off.toggled().autosave);assert!(!off.toggled().toggled().autosave);
        let mut p=NativePrefs{autosave:true,autosave_minutes:60};
        p=p.cycled();assert_eq!(p.autosave_minutes,1);
        assert_eq!(NativePrefs::parse(p.to_json().as_bytes()),p);
    }
}
