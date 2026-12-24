//! Bounded catalog assembly for the original inspector's source picker.
//! Module inputs must be supplied by a separately verified catalog provider;
//! this module does not infer module specs or guarantee input availability.
use crate::parameter_search::{Category,Group,Item};
use std::collections::HashSet;

fn variable_name(s:&str)->bool {
    !matches!(s,"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"visible"|"layer"|"x_behaviour"|"y_behaviour"|"rotation_behaviour"|"sizeX_behaviour"|"sizeY_behaviour"|"opacity_behaviour"|"visible_behaviour"|"mask"|"roughness"|"metallic"|"ao"|"emissive"|"ior"|"play"|"speed"|"volume"|"rot"|"size_x"|"size_y"|"skew_x"|"skew_y"|"rate"|"gain"|"text"|"time"|"dt"|"signal"|"parent"|"inherit"|"offset"|"width"|"height"|"canvasWidth"|"canvasHeight"|"state")
}
/// Extract top-level assigned names using the WebView maskScript/localNames
/// rules, not the rig parser. Block comments are intentionally not recognized
/// by the WebView mask; this function mirrors its behavior for bounded input.
pub fn local_names(source:&str)->Result<Vec<String>,&'static str>{
    if source.len()>1_000_000{return Err("script too large");}
    let bytes=source.as_bytes();let mut masked=Vec::with_capacity(bytes.len());let mut i=0;
    while i<bytes.len(){let b=bytes[i];let next=bytes.get(i+1).copied();
        if b==b'/'&&next==Some(b'/'){while i<bytes.len()&&bytes[i]!=b'\n'{masked.push(b' ');i+=1;}continue;}
        if b==b'\''||b==b'"'{let quote=b;masked.push(b' ');i+=1;
            while i<bytes.len()&&bytes[i]!=quote&&bytes[i]!=b'\n'{if bytes[i]==b'\\'{masked.push(b' ');i+=1;if i<bytes.len(){masked.push(b' ');i+=1;}}else{masked.push(b' ');i+=1;}}
            if i<bytes.len()&&bytes[i]==quote{masked.push(b' ');i+=1;}continue;}
        masked.push(b);i+=1;
    }
    let mut depth=0usize;let mut seen=HashSet::new();let mut out=Vec::new();
    for line in masked.split(|b|*b==b'\n'){
        if depth==0 {let mut pos=0;while pos<line.len()&&matches!(line[pos],b' '|b'\t'){pos+=1;}let start=pos;
            if line.get(pos).is_some_and(|b|b.is_ascii_alphabetic()||*b==b'_'){pos+=1;while line.get(pos).is_some_and(|b|b.is_ascii_alphanumeric()||*b==b'_'){pos+=1;}
                let end=pos;while pos<line.len()&&matches!(line[pos],b' '|b'\t'){pos+=1;}
                if line.get(pos)==Some(&b'=')&&line.get(pos+1)!=Some(&b'='){let name=std::str::from_utf8(&line[start..end]).map_err(|_|"invalid identifier")?;if variable_name(name)&&seen.insert(name.to_owned()){out.push(name.to_owned());}}
            }
        }
        for b in line {match b {b'{'=>depth=depth.saturating_add(1),b'}'=>depth=depth.saturating_sub(1),_=>{}}}
    }
    Ok(out)
}
/// Assemble the same inspector groups as RightPanel's `catalogs.modules`,
/// given already-enumerated module inputs in WebView order. Global and object
/// names are derived from scripts; unknown module providers remain the caller's
/// responsibility. Results are presentation only and never authorize staging.
pub fn build(module_inputs:Vec<Item>,global_script:&str,objects:&[(String,String)])->Result<Vec<Group>,&'static str>{
    if module_inputs.len()>10000||objects.len()>10000{return Err("catalog too large");}
    let mut groups=Vec::new();let mut seen=HashSet::new();let mut modules=Vec::new();
    for item in module_inputs {if item.name.len()>4096||item.note.as_ref().is_some_and(|n|n.len()>4096){return Err("catalog item too large");}if !item.name.is_empty()&&seen.insert(item.name.clone()){modules.push(item);}}
    if !modules.is_empty(){groups.push(Group{title:"входы".into(),category:Some(Category::Modules),items:modules});}
    let mut globals=Vec::new();for name in local_names(global_script)?{if seen.insert(name.clone()){globals.push(Item{name,note:None});}}
    if !globals.is_empty(){groups.push(Group{title:"глобальные".into(),category:Some(Category::Globals),items:globals});}
    let mut locals=Vec::new();for (id,script) in objects {if id.len()>4096{return Err("object id too large");}for name in local_names(script)?{if locals.len()>=10000{return Err("catalog too large");}locals.push(Item{name:format!("{id}.{name}"),note:None});}}
    // RightPanel adds this group even if empty and does not pre-deduplicate it.
    groups.push(Group{title:"Локальные".into(),category:Some(Category::Locals),items:locals});Ok(groups)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn local_names_match_webview_reference(){
    let cases:Vec<serde_json::Value>=serde_json::from_str(include_str!("../tests/fixtures/inspector_names_reference.json")).unwrap();
    for case in cases {let script=case["script"].as_str().unwrap();let expected=case["names"].as_array().unwrap().iter().map(|x|x.as_str().unwrap().to_owned()).collect::<Vec<_>>();assert_eq!(local_names(script).unwrap(),expected,"{script:?}");}
 }
 #[test] fn inspector_groups_keep_order_and_dedupe_at_original_stages(){
    let item=|name:&str,note:Option<&str>|Item{name:name.into(),note:note.map(str::to_owned)};
    let groups=build(vec![item("mouse.x",Some("Курсор X")),item("mouse.x",Some("duplicate")),item("v",None)],"v = 1\nglobal = 2\n",&[("first".into(),"local = 1\nx = 2".into()),("second".into(),"local = 3".into())]).unwrap();
    assert_eq!(groups.len(),3);assert_eq!(groups[0].items.iter().map(|i|i.name.as_str()).collect::<Vec<_>>(),["mouse.x","v"]);assert_eq!(groups[1].items[0].name,"global");assert_eq!(groups[2].items.iter().map(|i|i.name.as_str()).collect::<Vec<_>>(),["first.local","second.local"]);
    let search=crate::parameter_search::search(&groups,"local",None).unwrap();assert_eq!(search.iter().map(|i|i.name.as_str()).collect::<Vec<_>>(),["first.local","second.local"]);
    assert!(local_names(&"x".repeat(1_000_001)).is_err());
 }
}

/// Catalog extracted from an inspected project. Unsupported or unrecognized
/// modules are reported individually: a partial list must never look complete.
/// Names describe presentation, not whether the runtime can bind that input.
pub struct ProjectCatalog { pub groups:Vec<Group>, pub omitted_modules:Vec<String> }
impl ProjectCatalog {
    pub fn from_inspection(inspection:&crate::project_inspect::Inspection)->Result<Self,String>{
        let raw=inspection.raw();
        let modules=raw.get("modules").and_then(|v|v.as_array()).ok_or("project modules are not an array")?;
        if modules.len()>1024{return Err("too many modules".into());}
        let objects=raw.get("objects").and_then(|v|v.as_array()).ok_or("project objects are not an array")?;
        if objects.len()>10000{return Err("too many objects".into());}
        let globals=raw.get("globals").and_then(|v|v.as_str()).ok_or("project globals are not a string")?;
        let mut module_inputs=Vec::new();let mut omitted_modules=Vec::new();
        for (index,module) in modules.iter().enumerate(){
            match crate::inspector_module_inputs::enumerate(std::slice::from_ref(module)){
                Ok(result)=>{module_inputs.extend(result.items);omitted_modules.extend(result.unsupported);},
                Err(reason)=>omitted_modules.push(format!("module {}: {}",index+1,reason)),
            }
            if module_inputs.len()>10000{return Err("catalog too large".into());}
        }
        let mut scripts=Vec::with_capacity(objects.len());
        for object in objects{
            let id=object.get("id").and_then(|v|v.as_str()).ok_or("object id is not a string")?;
            let script=object.get("script").and_then(|v|v.as_str()).ok_or("object script is not a string")?;
            scripts.push((id.to_owned(),script.to_owned()));
        }
        let groups=build(module_inputs,globals,&scripts)?;
        Ok(Self{groups,omitted_modules})
    }
}

#[cfg(test)] mod project_tests {
 use super::*;
 fn inspect(raw:&serde_json::Value)->crate::project_inspect::Inspection{
    let bytes=serde_json::to_vec(raw).unwrap();crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()
 }
 #[test] fn project_catalog_uses_actual_project_and_reports_incomplete_modules(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    raw["objects"]=serde_json::json!([{"id":"sprite","script":"local = 1\nx = 2"}]);
    raw["globals"]=serde_json::json!("global_speed = 1\nx = 3");
    raw["modules"]=serde_json::json!([
        {"type":"mouse","name":"mouse","enabled":false,"config":{}},
        {"type":"physics","name":"physics","config":{"chains":[{"name":"хвост","nodes":[{"name":"узел"}]}]}},
        {"type":"new_kind","name":"new","config":{}},
        {"type":"twitch","name":"twitch","config":{"source":{"transport":"twitch","mapping":[{"input":"redeem","path":"$.event","label":"Награда"}]}}}
    ]);
    let before=raw.clone();let inspection=inspect(&raw);let catalog=ProjectCatalog::from_inspection(&inspection).unwrap();
    assert_eq!(catalog.omitted_modules.len(),1);
    let names:Vec<_>=catalog.groups.iter().flat_map(|g|g.items.iter().map(|i|i.name.as_str())).collect();
    assert!(names.contains(&"physics.chain1.node1"));assert!(names.contains(&"mouse.x"));assert!(names.contains(&"twitch.redeem"));assert!(names.contains(&"global_speed"));assert!(names.contains(&"sprite.local"));assert!(!names.contains(&"sprite.x"));
    assert_eq!(inspection.raw(),&before);assert_eq!(raw,before);
 }
}
