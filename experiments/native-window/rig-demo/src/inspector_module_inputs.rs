//! Partial inspector module input catalog: mouse and Twitch only. Other module
//! types are explicitly reported as unsupported, never silently represented as
//! complete. This enumerates names/labels, not live input or binding support.
use crate::parameter_search::{self,Item};
use serde_json::Value;
use std::collections::HashSet;

pub struct ModuleInputs {pub items:Vec<Item>,pub unsupported:Vec<String>}
fn trim(s:&str)->&str{s.trim_matches(parameter_search::js_space)}
fn identifier(s:&str)->bool{let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
fn definitions(raw:&str)->Result<Vec<(String,String)>,String>{
    let v:Value=serde_json::from_str(raw).map_err(|_|"module definition JSON")?;
    v.get("inputs").and_then(Value::as_array).ok_or("missing module inputs")?.iter().map(|v|Ok((v.get("name").and_then(Value::as_str).ok_or("missing input name")?.into(),v.get("label").and_then(Value::as_str).ok_or("missing input label")?.into()))).collect()
}
fn button_label(s:&str)->&str{match s{"left"=>"ЛКМ","right"=>"ПКМ","middle"=>"СКМ","back"=>"Назад (4)","forward"=>"Вперёд (5)",_=>s}}
/// Mirrors moduleInputs' presentation for a conservative supported subset. The
/// original enumerates disabled modules and disabled inputs too; doing so here
/// must not be confused with those inputs being live or editable.
pub fn enumerate(modules:&[Value])->Result<ModuleInputs,String>{
    if modules.len()>1024{return Err("too many modules".into());}
    let mouse=definitions(include_str!("../../../../public/modules/mouse.json"))?;
    let twitch=definitions(include_str!("../../../../public/modules/twitch.json"))?;
    let mut items=Vec::new();let mut unsupported=Vec::new();
    for module in modules {
        let kind=module.get("type").and_then(Value::as_str).ok_or("missing module type")?;
        let name=module.get("name").and_then(Value::as_str).filter(|s|s.len()<=256&&identifier(s)).ok_or("unsupported module name")?;
        let config=module.get("config").filter(|v|v.is_object()).ok_or("invalid module config")?;
        let mut inputs=Vec::new();
        match kind {
            "mouse"=>{
                inputs.extend(mouse.iter().cloned());let mut names=HashSet::new();let mut buttons=HashSet::new();
                if let Some(raw)=config.get("buttons") {let list=raw.as_array().ok_or("unsupported mouse buttons")?;if list.len()>1024{return Err("too many mouse buttons".into());}
                    for row in list {let button=trim(row.get("button").and_then(Value::as_str).ok_or("unsupported mouse button")?);let input=trim(row.get("name").and_then(Value::as_str).ok_or("unsupported mouse input")?);
                        if button.is_empty()||input.is_empty(){continue;}if button.len()>256||input.len()>256{return Err("mouse button too long".into());}
                        if names.contains(input)||buttons.contains(button){continue;}names.insert(input.to_owned());buttons.insert(button.to_owned());inputs.push((input.into(),button_label(button).into()));
                    }
                }
            },
            "twitch"=>{
                let source=config.get("source").filter(|v|v.is_object()).ok_or("missing Twitch source")?;
                if source.get("transport").and_then(Value::as_str)!=Some("twitch"){return Err("unsupported Twitch transport".into());}
                let mapping=source.get("mapping").and_then(Value::as_array).ok_or("missing Twitch mapping")?;if mapping.len()>1024{return Err("too many Twitch mappings".into());}
                let mut names=HashSet::new();
                for row in mapping {let input=trim(row.get("input").and_then(Value::as_str).ok_or("unsupported Twitch input")?);
                    // WebView normalizes/transliterates arbitrary input names;
                    // require already-normalized ASCII here rather than guess.
                    if input.len()>24||!identifier(input){return Err("Twitch input requires normalization".into());}
                    let path=trim(row.get("path").and_then(Value::as_str).ok_or("unsupported Twitch path")?);if path.is_empty(){continue;}
                    if !names.insert(input.to_owned()){continue;}
                    let label=match row.get("label").and_then(Value::as_str).map(trim).filter(|s|!s.is_empty()){Some(s) if s.encode_utf16().count()<=24=>s,Some(_)=>return Err("Twitch label requires truncation".into()),None=>input};
                    inputs.push((input.into(),label.into()));
                }
                if inputs.is_empty(){inputs.extend(twitch.iter().cloned());}
            },
            _=>{unsupported.push(format!("{name} ({kind})"));continue;}
        }
        for (input,label) in inputs {if items.len()>=10000{return Err("too many module inputs".into());}items.push(Item{name:format!("{name}.{input}"),note:Some(label)});}
    }
    Ok(ModuleInputs{items,unsupported})
}
#[cfg(test)] mod tests{
 use super::*;
 #[test] fn limited_inputs_match_actual_webview(){
    let fixture:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/inspector_module_inputs_reference.json")).unwrap();
    for case in fixture {let modules=case["modules"].as_array().unwrap();let actual=enumerate(modules).unwrap();assert!(actual.unsupported.is_empty());let values:Vec<_>=actual.items.iter().map(|item|serde_json::json!({"name":item.name,"note":item.note})).collect();assert_eq!(Value::Array(values),case["items"],"{}",case["label"]);}
 }
 #[test] fn incomplete_and_unnormalized_inputs_are_explicit(){
    let mut project=vec![serde_json::json!({"type":"mouse","name":"mouse","enabled":false,"disabledInputs":["x"],"config":{}}),serde_json::json!({"type":"manual","name":"manual","config":{}})];let got=enumerate(&project).unwrap();assert_eq!(got.unsupported,["manual (manual)"]);assert!(got.items.iter().any(|i|i.name=="mouse.x"));
    project.push(serde_json::json!({"type":"twitch","name":"twitch","config":{"source":{"transport":"twitch","mapping":[{"input":"Русский","path":"$.a"}]}}}));assert!(enumerate(&project).is_err());
 }
}
