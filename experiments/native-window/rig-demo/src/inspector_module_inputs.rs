//! Partial inspector module input catalog for explicitly supported module kinds.
//! Other types are reported as unsupported, never silently represented as complete. This enumerates names/labels, not live input or binding support.
use crate::parameter_search::{self,Item};
use serde_json::Value;
use std::collections::HashSet;

pub struct ModuleInputs {pub items:Vec<Item>,pub unsupported:Vec<String>}
fn trim(s:&str)->&str{s.trim_matches(parameter_search::js_space)}
fn identifier(s:&str)->bool{let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')}
// Conservative subset of external.ts::readInputName: ASCII and the Russian
// alphabet. Reject other Unicode instead of approximating JavaScript casing.
fn external_input_name(raw:&str)->Result<String,String>{
    if raw.len()>4096{return Err("external input too long".into());}
    let mut latin=String::new();
    for ch in raw.chars(){
        if ch.is_ascii(){latin.push(ch.to_ascii_lowercase());continue;}
        let mapped=match ch.to_lowercase().next().unwrap_or(ch){
            'а'=>"a",'б'=>"b",'в'=>"v",'г'=>"g",'д'=>"d",'е'|'ё'=>"e",'ж'=>"zh",'з'=>"z",'и'=>"i",'й'=>"y",'к'=>"k",'л'=>"l",'м'=>"m",'н'=>"n",'о'=>"o",'п'=>"p",'р'=>"r",'с'=>"s",'т'=>"t",'у'=>"u",'ф'=>"f",'х'=>"h",'ц'=>"c",'ч'=>"ch",'ш'=>"sh",'щ'=>"sch",'ъ'|'ь'=>"",'ы'=>"y",'э'=>"e",'ю'=>"yu",'я'=>"ya",
            _=>return Err("external input requires unsupported Unicode normalization".into()),
        };latin.push_str(mapped);
    }
    let mut name=String::new();let mut separator=false;
    for ch in latin.chars(){
        if ch.is_ascii_lowercase()||ch.is_ascii_digit()||ch=='_' {
            if separator && !name.is_empty(){name.push('_');}separator=false;name.push(ch);
        }else{separator=true;}
    }
    let name=name.trim_matches('_');if name.is_empty(){return Ok(String::new());}
    let prefixed=if name.as_bytes()[0].is_ascii_digit(){format!("v_{name}")}else{name.to_owned()};
    Ok(prefixed.chars().take(24).collect())
}
// JavaScript slice uses UTF-16 code units. Rust strings cannot represent an
// unpaired surrogate; fail closed when a 24-unit boundary cuts a pair.
fn external_label(raw:&str)->Result<&str,String>{
    let raw=trim(raw);let mut units=0;
    for (index,ch) in raw.char_indices(){
        if units==24{return Ok(&raw[..index]);}
        let next=units+ch.len_utf16();
        if next>24{return Err("Twitch label truncation splits surrogate pair".into());}
        units=next;
    }
    Ok(raw)
}
fn physics_identifier(s:&str)->bool{let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_')&&b.all(|c|c.is_ascii_alphanumeric()||c==b'_')}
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
    let external_def=|kind:&str|->Result<Vec<(String,String)>,String>{definitions(match kind{
        "twitch"=>include_str!("../../../../public/modules/twitch.json"),"external"=>include_str!("../../../../public/modules/external.json"),
        "vtuberstudio"=>include_str!("../../../../public/modules/vtuberstudio.json"),"ifacialmocap"=>include_str!("../../../../public/modules/ifacialmocap.json"),
        "facemotion3d"=>include_str!("../../../../public/modules/facemotion3d.json"),"pulse"=>include_str!("../../../../public/modules/pulse.json"),_=>return Err("unsupported external template".into())})};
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
            "twitch"|"external"|"vtuberstudio"|"ifacialmocap"|"facemotion3d"|"pulse"=>{
                let source=config.get("source").filter(|v|v.is_object()).ok_or("missing external source")?;
                let mapping=source.get("mapping").and_then(Value::as_array).ok_or("missing Twitch mapping")?;if mapping.len()>1024{return Err("too many Twitch mappings".into());}
                let mut names=HashSet::new();
                for row in mapping {let input=external_input_name(row.get("input").and_then(Value::as_str).ok_or("unsupported Twitch input")?)?;
                    let path=trim(row.get("path").and_then(Value::as_str).ok_or("unsupported Twitch path")?);if input.is_empty()||path.is_empty(){continue;}
                    if !names.insert(input.clone()){continue;}
                    let label=match row.get("label").and_then(Value::as_str).map(trim).filter(|s|!s.is_empty()){Some(s)=>external_label(s)?,None=>input.as_str()};
                    inputs.push((input.clone(),label.into()));
                }
                if inputs.is_empty(){inputs.extend(external_def(kind)?);}
            },
            "loudness"=>inputs.extend(definitions(include_str!("../../../../public/modules/loudness.json"))?),
            "key"=>inputs.extend(definitions(include_str!("../../../../public/modules/key.json"))?),
            "oscillator"=>inputs.push(("value".into(),"Сигнал".into())),
            "manual"=>{
                if config.get("mode").and_then(Value::as_str)==Some("enum"){
                    inputs.push(("value".into(),"Состояние".into()));
                    match config.get("states").and_then(Value::as_array).filter(|a|!a.is_empty()){
                        None=>inputs.extend([("idle".into(),"Покой".into()),("walk".into(),"Идёт".into()),("run".into(),"Бежит".into())]),
                        Some(rows)=>{if rows.len()>1024{return Err("too many manual states".into());}for row in rows{let n=row.get("name").and_then(Value::as_str).ok_or("invalid manual state")?;let label=row.get("label").and_then(Value::as_str).ok_or("invalid manual label")?;if n.len()>256||label.len()>4096{return Err("manual state too long".into());}inputs.push((n.into(),label.into()));}}
                    }
                }else{inputs.extend(definitions(include_str!("../../../../public/modules/manual.json"))?);}
            },
            "viseme"=>match config.get("visemes").and_then(Value::as_array).filter(|a|!a.is_empty()){
                None=>for n in ["a","e","i","o","u"]{inputs.push((n.into(),n.into()));},
                Some(rows)=>{if rows.len()>1024{return Err("too many visemes".into());}for row in rows{let n=row.get("name").and_then(Value::as_str).ok_or("invalid viseme name")?;let label=row.get("label").and_then(Value::as_str).ok_or("invalid viseme label")?;if !row.get("templates").is_some_and(Value::is_array)||n.len()>256||label.len()>4096{return Err("unsupported viseme".into());}inputs.push((n.into(),label.into()));}}
            },
            "autoblink"=>{
                let rows=config.get("outputs").and_then(Value::as_array).filter(|a|!a.is_empty());let mut seen=HashSet::new();
                if let Some(rows)=rows {if rows.len()>1024{return Err("too many blink outputs".into());}for (i,row) in rows.iter().enumerate(){if !row.is_object(){return Err("unsupported blink output".into());}let fallback=if i==0{"blink".to_owned()}else{format!("blink_{}",i+1)};let n=row.get("name").and_then(Value::as_str).map(trim).filter(|s|!s.is_empty()).unwrap_or(&fallback);if n.len()>24||!identifier(n)||!seen.insert(n.to_owned()){return Err("blink name requires normalization".into());}let label=row.get("label").and_then(Value::as_str).filter(|s|!s.is_empty()).unwrap_or(n);if label.encode_utf16().count()>32{return Err("blink label requires truncation".into());}inputs.push((n.into(),label.into()));}}
                else {let n=config.get("name").and_then(Value::as_str).map(trim).filter(|s|!s.is_empty()).unwrap_or("blink");if n.len()>24||!identifier(n){return Err("blink name requires normalization".into());}let label=config.get("label").and_then(Value::as_str).filter(|s|!s.is_empty()).unwrap_or(n);if label.encode_utf16().count()>32{return Err("blink label requires truncation".into());}inputs.push((n.into(),label.into()));}
            },
            "physics"=>{
                // physicsChains filters non-objects before assigning positional
                // fallback names, and makes repeated names unique with `_`.
                if let Some(chains)=config.get("chains").and_then(Value::as_array){let mut seen_chains=HashSet::new();if chains.len()>1024{return Err("too many physics chains".into());}
                    for (i,chain) in chains.iter().filter(|v|v.is_object()||v.is_array()).enumerate(){
                        let mut cn=chain.get("name").and_then(Value::as_str).filter(|s|physics_identifier(s)).map(str::to_owned).unwrap_or_else(||format!("chain{}",i+1));
                        if cn.len()>256{return Err("physics chain name too long".into());}while seen_chains.contains(&cn){cn.push('_');if cn.len()>4096{return Err("physics chain name too long".into());}}seen_chains.insert(cn.clone());
                        let mut seen_nodes=HashSet::new();
                        if let Some(nodes)=chain.get("nodes").and_then(Value::as_array){if nodes.len()>1024{return Err("too many physics nodes".into());}
                            for (j,node) in nodes.iter().filter(|v|v.is_object()||v.is_array()).enumerate(){
                                let mut nn=node.get("name").and_then(Value::as_str).filter(|s|physics_identifier(s)).map(str::to_owned).unwrap_or_else(||format!("node{}",j+1));
                                if nn.len()>256{return Err("physics node name too long".into());}while seen_nodes.contains(&nn){nn.push('_');if nn.len()>4096{return Err("physics node name too long".into());}}seen_nodes.insert(nn.clone());
                                inputs.push((format!("{cn}.{nn}"),format!("{cn} / {nn}")));
                            }
                        }
                    }
                }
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
 #[test] fn external_labels_use_utf16_and_reject_split_surrogates(){
    assert_eq!(external_label("  123456789012345678901234more ").unwrap(),"123456789012345678901234");
    assert_eq!(external_label("1234567890123456789012😀x").unwrap(),"1234567890123456789012😀");
    assert!(external_label("12345678901234567890123😀x").is_err());
 }
 #[test] fn incomplete_and_unnormalized_inputs_are_explicit(){
    let mut project=vec![serde_json::json!({"type":"mouse","name":"mouse","enabled":false,"disabledInputs":["x"],"config":{}}),serde_json::json!({"type":"unknown","name":"manual","config":{}})];let got=enumerate(&project).unwrap();assert_eq!(got.unsupported,["manual (unknown)"]);assert!(got.items.iter().any(|i|i.name=="mouse.x"));
    project.push(serde_json::json!({"type":"twitch","name":"twitch","config":{"source":{"transport":"twitch","mapping":[{"input":"😀","path":"$.a"}]}}}));assert!(enumerate(&project).is_err());
 }
}
