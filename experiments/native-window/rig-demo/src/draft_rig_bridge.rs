//! Builds conservative, compare-and-apply base updates for an existing rig.
//! It does not commit a draft, change a scene, upload GPU data or write files.
use rig_core::{BasePose,instances::BaseChange};
use serde_json::{Map,Value};
use std::collections::HashSet;

fn same_except(a:&Map<String,Value>,b:&Map<String,Value>,skip:&str)->bool {
    a.iter().filter(|(k,_)|k.as_str()!=skip).all(|(k,v)|b.get(k)==Some(v)) &&
    b.iter().filter(|(k,_)|k.as_str()!=skip).all(|(k,v)|a.get(k)==Some(v))
}
/// Reject changes outside numeric base transform fields. Object order, IDs,
/// bindings, scripts and every unknown field must remain untouched; this is
/// intentionally stricter than the general editor. The caller must compare
/// the entire project revision and stage rendering separately before commit.
pub fn plan(before:&Value,after:&Value)->Result<Vec<BaseChange>,String>{
    let a=before.as_object().ok_or("invalid previous project")?;let b=after.as_object().ok_or("invalid candidate project")?;
    if !same_except(a,b,"objects"){return Err("project metadata changed".into());}
    let old=a.get("objects").and_then(Value::as_array).ok_or("missing previous objects")?;
    let new=b.get("objects").and_then(Value::as_array).ok_or("missing candidate objects")?;
    if old.len()!=new.len(){return Err("object count changed".into());}
    let mut ids=HashSet::new();let mut updates=Vec::new();
    for (left,right) in old.iter().zip(new) {
        let left=left.as_object().ok_or("invalid object")?;let right=right.as_object().ok_or("invalid object")?;
        let id=left.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("invalid object id")?;
        if !ids.insert(id){return Err("duplicate object id".into());}
        if !same_except(left,right,"base"){return Err(format!("object {id}: non-base data changed"));}
        let prev=left.get("base").and_then(Value::as_object).ok_or("missing old base")?;
        let next=right.get("base").and_then(Value::as_object).ok_or("missing new base")?;
        // The rig can rebase the origin when unrelated fields change, but a
        // bound field is embedded in its script and requires recompilation.
        if prev!=next {
            let bindings=crate::project_properties::canonical_bindings(left.get("baseBindings")).map_err(str::to_owned)?;
            for field in bindings.keys(){if prev.get(field)!=next.get(field){return Err(format!("object {id}: bound field update requires recompilation"));}}
        }
        if prev.len()!=next.len() || prev.keys().any(|k|!next.contains_key(k)){return Err(format!("object {id}: base fields changed"));}
        for (key,value) in prev {
            let new_value=&next[key];if value==new_value {continue;}
            if !["x","y","rotation","sizeX","sizeY","skewX","skewY","opacity"].contains(&key.as_str()){return Err(format!("object {id}: unsupported base field"));}
            if !value.as_f64().is_some_and(f64::is_finite) || !new_value.as_f64().is_some_and(|v|v.is_finite()&&v.abs()<=1_000_000.) {return Err(format!("object {id}: invalid base value"));}
            if key=="opacity" && !new_value.as_f64().is_some_and(|v|(0. ..=1.).contains(&v)){return Err(format!("object {id}: invalid opacity"));}
        }
        let before:BasePose=serde_json::from_value(Value::Object(prev.clone())).map_err(|_|"invalid previous base")?;
        let after:BasePose=serde_json::from_value(Value::Object(next.clone())).map_err(|_|"invalid candidate base")?;
        if before!=after {updates.push(BaseChange{id:id.to_owned(),before,after});}
    }
    Ok(updates)
}
/// Restrictive single-object literal-layer plan. No changes to other objects,
/// bindings, metadata or other base fields are accepted. Script shape is
/// checked here and the compiled expression is checked again on the rig fork.
pub fn plan_literal_layer(before:&Value,after:&Value)->Result<rig_core::instances::LiteralLayerChange,String>{
    let left=before.as_object().ok_or("invalid previous project")?;let right=after.as_object().ok_or("invalid candidate project")?;
    if !same_except(left,right,"objects"){return Err("project metadata changed".into());}
    let old=left.get("objects").and_then(Value::as_array).ok_or("missing previous objects")?;
    let new=right.get("objects").and_then(Value::as_array).ok_or("missing candidate objects")?;
    if old.len()!=new.len(){return Err("object count changed".into());}
    let mut ids=HashSet::new();let mut result=None;
    for (a,b) in old.iter().zip(new) {
        let a=a.as_object().ok_or("invalid object")?;let b=b.as_object().ok_or("invalid object")?;
        let id=a.get("id").and_then(Value::as_str).filter(|v|!v.is_empty()).ok_or("invalid object id")?;
        if !ids.insert(id){return Err("duplicate object id".into());}if a==b{continue;}
        if crate::project_properties::canonical_bindings(a.get("baseBindings")).map_err(str::to_owned)?.contains_key("layer"){return Err("bound layer update requires binding removal".into());}
        if result.is_some(){return Err("multiple objects changed".into());}
        if a.iter().filter(|(k,_)|!matches!(k.as_str(),"base"|"script")).any(|(k,v)|b.get(k)!=Some(v)) ||
           b.iter().filter(|(k,_)|!matches!(k.as_str(),"base"|"script")).any(|(k,v)|a.get(k)!=Some(v)){return Err("non-layer object data changed".into());}
        let old_base=a.get("base").and_then(Value::as_object).ok_or("missing previous base")?;
        let new_base=b.get("base").and_then(Value::as_object).ok_or("missing candidate base")?;
        if old_base.len()!=new_base.len() || !same_except(old_base,new_base,"layer") || !old_base.contains_key("layer") || !new_base.contains_key("layer"){return Err("non-layer base changed".into());}
        let before:BasePose=serde_json::from_value(Value::Object(old_base.clone())).map_err(|_|"invalid previous base")?;
        let after:BasePose=serde_json::from_value(Value::Object(new_base.clone())).map_err(|_|"invalid candidate base")?;
        let mut only_layer=before.clone();only_layer.layer=after.layer;if only_layer!=after{return Err("non-layer base changed".into());}
        let before_script=a.get("script").and_then(Value::as_str).ok_or("missing previous script")?;
        let after_script=b.get("script").and_then(Value::as_str).ok_or("missing candidate script")?;
        rig_core::instances::validate_literal_layer_scripts(before_script,after_script,after.layer).map_err(|e|format!("unsupported layer script: {e:?}"))?;
        result=Some(rig_core::instances::LiteralLayerChange{id:id.to_owned(),before,after,before_script:before_script.to_owned(),after_script:after_script.to_owned()});
    }
    result.ok_or_else(||"no layer change".into())
}
/// One constrained binding addition. This plan is still speculative: only an
/// object with no prior bindings or conflicting target assignment may bind a supported transform to a mouse axis or a configured Twitch input.
#[derive(Clone,Debug,PartialEq)] pub struct InputBindingChange {pub id:String,pub field:String,pub before:BasePose,pub old_script:String,pub source:String,pub remove:bool,pub replaces:Option<Box<InputBindingChange>>}
pub fn plan_input_binding(before:&Value,after:&Value)->Result<InputBindingChange,String>{
    let a=before.as_object().ok_or("invalid previous project")?;let b=after.as_object().ok_or("invalid candidate project")?;
    if !same_except(a,b,"objects"){return Err("project metadata changed".into());}
    let old=a.get("objects").and_then(Value::as_array).ok_or("missing previous objects")?;let new=b.get("objects").and_then(Value::as_array).ok_or("missing candidate objects")?;
    if old.len()!=new.len(){return Err("object count changed".into());}
    let mut ids=HashSet::new();let mut result=None;
    for (left,right) in old.iter().zip(new){
        let left=left.as_object().ok_or("invalid object")?;let right=right.as_object().ok_or("invalid object")?;
        let id=left.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("invalid id")?;if !ids.insert(id){return Err("duplicate object id".into());}
        if left==right {continue;}if result.is_some(){return Err("multiple objects changed".into());}
        if left.iter().filter(|(k,_)|!matches!(k.as_str(),"baseBindings"|"base")).any(|(k,v)|right.get(k)!=Some(v)) ||
           right.iter().filter(|(k,_)|!matches!(k.as_str(),"baseBindings"|"base")).any(|(k,v)|left.get(k)!=Some(v)){return Err("non-binding data changed".into());}
        let previous=crate::project_properties::canonical_bindings(left.get("baseBindings")).map_err(str::to_owned)?;
        let bindings=crate::project_properties::canonical_bindings(right.get("baseBindings")).map_err(str::to_owned)?;
        if bindings.len()!=previous.len()+1 || previous.iter().any(|(key,value)|bindings.get(key)!=Some(value)){return Err("expected one added binding without changing other bindings".into());}
        let (field,source)=bindings.iter().find(|(key,_)|!previous.contains_key(*key)).ok_or("missing added binding")?;let source=source.as_str().ok_or("missing binding source")?;
        if !matches!(field.as_str(),"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"layer"){return Err("unsupported transform input binding".into());}
        // Numeric inspector commits may serialize an unchanged integer as a
        // float. Permit only that field's equivalent finite value; never hide
        // changes to any other base field or a real value change.
        let old_base=left.get("base").and_then(Value::as_object).ok_or("missing base")?;
        let new_base=right.get("base").and_then(Value::as_object).ok_or("missing base")?;
        if !same_except(old_base,new_base,field) || !old_base.get(field).and_then(Value::as_f64).filter(|x|x.is_finite()&&x.abs()<=1_000_000.).is_some_and(|x|new_base.get(field).and_then(Value::as_f64)==Some(x)){return Err("binding base changed".into());}
        let mut target=right.clone();let mut selected=Map::new();selected.insert(field.clone(),Value::String(source.into()));target.insert("baseBindings".into(),Value::Object(selected));
        crate::draft_binding_compile::compile_append_input(&Value::Object(target))?;
        crate::draft_binding_compile::validate_expression_sources(before,left,source,true)?;
        let before:BasePose=serde_json::from_value(left.get("base").cloned().ok_or("missing base")?).map_err(|_|"invalid base")?;
        let base=match field.as_str(){"x"=>before.x,"y"=>before.y,"rotation"=>before.rotation,"sizeX"=>before.size_x,"sizeY"=>before.size_y,"skewX"=>before.skew_x,"skewY"=>before.skew_y,"opacity"=>before.opacity,"layer"=>before.layer,_=>unreachable!()};if !base.is_finite()||base.abs()>1_000_000.||(matches!(field.as_str(),"sizeX"|"sizeY"|"opacity")&&base==0.){return Err("invalid binding base".into());}
        let old_script=left.get("script").and_then(Value::as_str).ok_or("missing script")?.to_owned();
        result=Some(InputBindingChange{id:id.into(),field:field.clone(),before,old_script,source:source.into(),remove:false,replaces:None});
    }
    result.ok_or_else(||"no binding change".into())
}
/// Removing the same constrained binding is planned in reverse; the rig will
/// additionally require proof that this instance originally installed it.
pub fn plan_remove_input_binding(before:&Value,after:&Value)->Result<InputBindingChange,String>{
    let mut change=plan_input_binding(after,before)?;change.remove=true;Ok(change)
}
/// Replace exactly one supported binding on the same field. Both halves must
/// independently pass the original addition/removal guards; the temporary
/// unbound JSON is never published. Playback executes removal then addition
/// only on an isolated rig fork and checks the origin token again there.
pub fn plan_replace_input_binding(before:&Value,after:&Value)->Result<InputBindingChange,String>{
    let old=before.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
    let new=after.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
    if old.len()!=new.len(){return Err("object count changed".into());}
    let mut index=None;
    for (i,(a,b)) in old.iter().zip(new).enumerate(){if a!=b {if index.replace(i).is_some(){return Err("multiple objects changed".into());}}}
    let index=index.ok_or("no replacement")?;
    let a=old[index].get("baseBindings").and_then(Value::as_object).ok_or("missing prior binding")?;
    let b=new[index].get("baseBindings").and_then(Value::as_object).ok_or("missing replacement binding")?;
    if a.len()!=b.len(){return Err("replacement must retain other bindings".into());}
    let changed:Vec<_>=a.iter().filter(|(field,source)|b.get(*field)!=Some(*source)).collect();
    if changed.len()!=1 || a.keys().any(|field|!b.contains_key(field)){return Err("replacement must change one field's source".into());}
    let (field,_)=changed[0];
    let mut middle=before.clone();let object=middle.get_mut("objects").and_then(Value::as_array_mut).and_then(|v|v.get_mut(index)).and_then(Value::as_object_mut).ok_or("invalid object")?;
    let bindings=object.get_mut("baseBindings").and_then(Value::as_object_mut).ok_or("missing prior bindings")?;bindings.remove(field);if bindings.is_empty(){object.remove("baseBindings");}
    let removal=plan_remove_input_binding(before,&middle)?;let mut addition=plan_input_binding(&middle,after)?;
    if !removal.remove || addition.remove || removal.id!=addition.id || removal.field!=addition.field || removal.before!=addition.before || removal.old_script!=addition.old_script {return Err("replacement guards disagree".into());}
    addition.replaces=Some(Box::new(removal));Ok(addition)
}
/// An inspector numeric edit can remove an existing binding and propagate a
/// new base through descendants in the same history entry. Only accept an
/// exact Draft::set round-trip; this rules out unrelated project edits. The
/// intermediate JSON exists solely for compare-and-apply planning.
pub fn plan_numeric_binding_transition(before:&Value,after:&Value)->Result<(Vec<BaseChange>,InputBindingChange),String>{
    fn removal(bound:&Value,plain:&Value)->Result<(Vec<BaseChange>,InputBindingChange),String>{
        use crate::project_properties::{Draft,Field};
        let old=bound.get("objects").and_then(Value::as_array).ok_or("missing bound objects")?;
        let new=plain.get("objects").and_then(Value::as_array).ok_or("missing plain objects")?;
        if old.len()!=new.len(){return Err("object count changed".into());}
        let mut target=None;
        for (a,b) in old.iter().zip(new){
            if a.get("baseBindings")==b.get("baseBindings"){continue;}
            if target.is_some(){return Err("multiple binding changes".into());}
            let map=crate::project_properties::canonical_bindings(a.get("baseBindings")).map_err(str::to_owned)?;
            let remaining=crate::project_properties::canonical_bindings(b.get("baseBindings")).map_err(str::to_owned)?;
            if map.len()!=remaining.len()+1 || remaining.iter().any(|(key,value)|map.get(key)!=Some(value)){return Err("unsupported binding transition".into());}
            let (key,_)=map.iter().find(|(key,_)|!remaining.contains_key(*key)).ok_or("missing removed binding")?;let field=match key.as_str(){"x"=>Field::X,"y"=>Field::Y,"rotation"=>Field::Rotation,"sizeX"=>Field::SizeX,"sizeY"=>Field::SizeY,"skewX"=>Field::SkewX,"skewY"=>Field::SkewY,"opacity"=>Field::Opacity,_=>return Err("unsupported binding field".into())};
            let id=a.get("id").and_then(Value::as_str).ok_or("missing object id")?;
            let value=b.get("base").and_then(|v|v.get(key)).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid numeric target")?;
            target=Some((id.to_owned(),field,value));
        }
        let (id,field,value)=target.ok_or("no binding change")?;
        let mut expected=Draft::new(bound).map_err(str::to_owned)?;
        if !expected.set(&id,field,value).map_err(str::to_owned)? || expected.raw()!=plain{return Err("transition is not a single numeric inspector edit".into());}
        let mut middle=bound.clone();let objects=middle.get_mut("objects").and_then(Value::as_array_mut).ok_or("missing objects")?;
        let target=objects.iter_mut().find(|o|o.get("id").and_then(Value::as_str)==Some(id.as_str())).and_then(Value::as_object_mut).ok_or("missing target")?;
        let bindings=target.get_mut("baseBindings").and_then(Value::as_object_mut).ok_or("missing prior binding")?;bindings.remove(field.key());if bindings.is_empty(){target.remove("baseBindings");}
        let binding=plan_remove_input_binding(bound,&middle)?;let bases=plan(&middle,plain)?;
        if bases.is_empty(){return Err("no numeric base change".into());}Ok((bases,binding))
    }
    if let Ok(plan)=removal(before,after){return Ok(plan);}
    let (mut bases,mut binding)=removal(after,before)?;
    for change in &mut bases{std::mem::swap(&mut change.before,&mut change.after);}binding.remove=false;Ok((bases,binding))
}
/// Removing a layer binding and replacing the authored layer literal is one
/// atomic history step. Plan both halves against an exact inspector edit.
pub fn plan_numeric_layer_binding(before:&Value,after:&Value)->Result<(rig_core::instances::LiteralLayerChange,InputBindingChange),String>{
    fn removal(bound:&Value,plain:&Value)->Result<(rig_core::instances::LiteralLayerChange,InputBindingChange),String>{
        use crate::project_properties::{Draft,Field};
        let old=bound.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let new=plain.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        if old.len()!=new.len(){return Err("object count changed".into());}
        let mut target=None;
        for (a,b) in old.iter().zip(new){if a.get("baseBindings")==b.get("baseBindings"){continue;}
            if target.is_some(){return Err("multiple binding changes".into());}
            let bindings=crate::project_properties::canonical_bindings(a.get("baseBindings")).map_err(str::to_owned)?;
            let remaining=crate::project_properties::canonical_bindings(b.get("baseBindings")).map_err(str::to_owned)?;
            if !bindings.contains_key("layer")||bindings.len()!=remaining.len()+1||remaining.iter().any(|(k,v)|bindings.get(k)!=Some(v)){return Err("not a layer binding removal".into());}
            let id=a.get("id").and_then(Value::as_str).ok_or("missing id")?;
            let value=b.get("base").and_then(|v|v.get("layer")).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid layer")?;
            target=Some((id.to_owned(),value));
        }
        let (id,value)=target.ok_or("no layer binding change")?;let mut expected=Draft::new(bound).map_err(str::to_owned)?;
        if !expected.set(&id,Field::Layer,value).map_err(str::to_owned)?||expected.raw()!=plain{return Err("not a single numeric layer edit".into());}
        let mut middle=bound.clone();let obj=middle.get_mut("objects").and_then(Value::as_array_mut).and_then(|xs|xs.iter_mut().find(|o|o.get("id").and_then(Value::as_str)==Some(id.as_str()))).and_then(Value::as_object_mut).ok_or("missing target")?;
        let map=obj.get_mut("baseBindings").and_then(Value::as_object_mut).ok_or("missing bindings")?;map.remove("layer");if map.is_empty(){obj.remove("baseBindings");}
        let binding=plan_remove_input_binding(bound,&middle)?;let layer=plan_literal_layer(&middle,plain)?;Ok((layer,binding))
    }
    if let Ok(plan)=removal(before,after){return Ok(plan);}
    let (mut layer,mut binding)=removal(after,before)?;std::mem::swap(&mut layer.before,&mut layer.after);std::mem::swap(&mut layer.before_script,&mut layer.after_script);binding.remove=false;Ok((layer,binding))
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::project_properties::{Draft,Field};
 #[test] fn plans_real_draft_and_rejects_non_base_edits(){
    let original=serde_json::json!({"objects":[{"id":"g","base":{"x":1,"y":2,"rotation":0,"sizeX":1,"sizeY":1},"unknown":{"a":1}},
      {"id":"c","parentId":"g","base":{"x":3,"y":4,"rotation":0,"sizeX":1,"sizeY":1}}],"future":"kept"});
    let mut draft=Draft::new(&original).unwrap();draft.set("g",Field::X,11.).unwrap();let changes=plan(&original,draft.raw()).unwrap();assert_eq!(changes.len(),2);
    assert_eq!(changes[0].before.x,1.);assert_eq!(changes[0].after.x,11.);assert_eq!(changes[1].after.x,13.);
    let mut bad=draft.raw().clone();bad["objects"][0]["unknown"]["a"]=2.into();assert!(plan(&original,&bad).is_err());
    let mut bad=draft.raw().clone();bad["objects"][0]["baseBindings"]=serde_json::json!({"x":"mouse.x"});assert!(plan(&original,&bad).is_err());
    let mut bad=draft.raw().clone();bad["objects"][0]["base"]["opacity"]=0.into();assert!(plan(&original,&bad).is_err());
    let mut bad=draft.raw().clone();bad["future"]="changed".into();assert!(plan(&original,&bad).is_err());
    let mut bad=draft.raw().clone();bad["objects"].as_array_mut().unwrap().swap(0,1);assert!(plan(&original,&bad).is_err());
 }
 #[test] fn bound_bases_cannot_be_changed_without_rebasing_binding_origin(){
    let p=serde_json::json!({"objects":[{"id":"g","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"layer":0},"script":""},
      {"id":"c","parentId":"g","base":{"x":2,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"layer":0},"script":"layer = 0","baseBindings":{"x":"mouse.x"}}]});
    let mut d=Draft::new(&p).unwrap();d.set("c",Field::Y,2.).unwrap();assert!(plan(&p,d.raw()).is_ok());
    let mut d=Draft::new(&p).unwrap();d.set("g",Field::X,1.).unwrap();assert!(plan(&p,d.raw()).is_err());
    let mut d=Draft::new(&p).unwrap();d.set("c",Field::Layer,2.).unwrap();assert!(plan_literal_layer(&p,d.raw()).is_ok());
    let mut d=Draft::new(&p).unwrap();d.set("g",Field::Y,0.).unwrap();assert_eq!(d.raw(),&p);
 }
 #[test] fn literal_layer_plan_rejects_extra_edits_and_ambiguous_scripts(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"layer":0},"script":"x = time\nlayer = 0"},
      {"id":"b","base":{"x":3,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"layer":1},"script":"layer = 1"}],"future":"kept"});
    let mut d=Draft::new(&p).unwrap();d.set("a",Field::Layer,2.).unwrap();let change=plan_literal_layer(&p,d.raw()).unwrap();assert_eq!(change.id,"a");assert_eq!(change.after.layer,2.);
    let mut bad=d.raw().clone();bad["objects"][1]["base"]["x"]=9.into();assert!(plan_literal_layer(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["base"]["x"]=9.into();assert!(plan_literal_layer(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["baseBindings"]=serde_json::json!({"x":"mouse.x"});assert!(plan_literal_layer(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["script"]="x = time + 1\nlayer = 2".into();assert!(plan_literal_layer(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["script"]="x = time\nlayer = 2\nlayer = 2".into();assert!(plan_literal_layer(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["future"]="changed".into();assert!(plan_literal_layer(&p,&bad).is_err());
 }
 #[test] fn compound_binding_numeric_propagation_matches_webview_reference(){
    let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/inspector_propagation_reference.json")).unwrap();assert_eq!(cases.len(),7);
    for case in cases {
        let name=case["field"].as_str().unwrap();let field=match name{"x"=>Field::X,"y"=>Field::Y,"rotation"=>Field::Rotation,"sizeX"=>Field::SizeX,"sizeY"=>Field::SizeY,_=>panic!("invalid field")};
        let mut p=serde_json::json!({"objects":case["objects"],"future":"retained"});for obj in p["objects"].as_array_mut().unwrap(){obj["script"]="".into();}
        p["objects"][0]["baseBindings"]=serde_json::json!({});p["objects"][0]["baseBindings"][name]="mouse.x".into();let mut draft=Draft::new(&p).unwrap();draft.set("group",field,case["value"].as_f64().unwrap()).unwrap();
        let (changes,remove)=plan_numeric_binding_transition(&p,draft.raw()).unwrap();assert!(remove.remove,"{name}");
        for (actual,expected) in draft.raw()["objects"].as_array().unwrap().iter().zip(case["expected"].as_array().unwrap()){
            for key in ["x","y","rotation","sizeX","sizeY"] {let a=actual["base"][key].as_f64().unwrap();let b=expected["base"][key].as_f64().unwrap();assert!((a-b).abs()<1e-8,"{name} {key}: {a} != {b}");}
        }
        let (reverse,add)=plan_numeric_binding_transition(draft.raw(),&p).unwrap();assert!(!add.remove);assert_eq!(changes.len(),reverse.len());
        for (a,b) in changes.iter().zip(reverse.iter()){assert_eq!(a.id,b.id);assert_eq!(a.before,b.after);assert_eq!(a.after,b.before);}
        assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&p);
    }
 }
 #[test] fn compound_binding_numeric_change_is_exact_and_reversible(){
    let p=serde_json::json!({"objects":[{"id":"g","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1},"script":"y = time","baseBindings":{"x":"cursor.x"}},
      {"id":"c","parentId":"g","base":{"x":10,"y":0,"rotation":0,"sizeX":1,"sizeY":1},"script":""}],"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{}}],"extra":"keep"});
    let mut d=Draft::new(&p).unwrap();d.set("g",Field::X,3.).unwrap();let (bases,binding)=plan_numeric_binding_transition(&p,d.raw()).unwrap();
    assert!(binding.remove);assert_eq!(bases.len(),2);assert_eq!(bases[0].after.x,3.);assert_eq!(bases[1].after.x,13.);
    let (reverse,binding)=plan_numeric_binding_transition(d.raw(),&p).unwrap();assert!(!binding.remove);assert_eq!(reverse[0].before.x,3.);assert_eq!(reverse[0].after.x,0.);
    let mut bad=d.raw().clone();bad["objects"][1]["base"]["x"]=14.into();assert!(plan_numeric_binding_transition(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["extra"]="changed".into();assert!(plan_numeric_binding_transition(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["script"]="x = time".into();assert!(plan_numeric_binding_transition(&p,&bad).is_err());
 }
 #[test] fn mouse_binding_plan_is_narrow_and_rejects_unrelated_edits(){
    use crate::project_properties::BindingField;
    let p=serde_json::json!({"objects":[{"id":"a","parentId":null,"script":"","base":{"x":10,"y":2,"rotation":0,"sizeX":1,"sizeY":1}},{"id":"b","script":"","base":{"x":3,"y":4,"rotation":0,"sizeX":1,"sizeY":1}}],"future":"kept"});
    let mut d=Draft::new(&p).unwrap();assert!(d.set_binding("a",BindingField::X,"mouse.x").unwrap());let plan=plan_input_binding(&p,d.raw()).unwrap();assert_eq!(plan.id,"a");assert_eq!(plan.before.x,10.);
    let mut bad=d.raw().clone();bad["objects"][1]["base"]["x"]=9.into();assert!(plan_input_binding(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["script"]="x = time".into();assert!(plan_input_binding(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["baseBindings"]["x"]="mouse.left".into();assert!(plan_input_binding(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["objects"][0]["baseBindings"]["y"]="mouse.y".into();assert!(plan_input_binding(&p,&bad).is_err());
    let mut bad=d.raw().clone();bad["future"]="changed".into();assert!(plan_input_binding(&p,&bad).is_err());
    let mut prior=p.clone();prior["objects"][0]["parentId"]="b".into();let mut d=Draft::new(&prior).unwrap();d.set_binding("a",BindingField::X,"mouse.x").unwrap();assert!(plan_input_binding(&prior,d.raw()).is_ok());
    let mut literal=p.clone();literal["objects"][0]["script"]="  x = -2 // keep".into();let mut d=Draft::new(&literal).unwrap();d.set_binding("a",BindingField::X,"mouse.x").unwrap();assert!(plan_input_binding(&literal,d.raw()).is_ok());assert_eq!(d.raw()["objects"][0]["script"],literal["objects"][0]["script"]);
    let mut prior=p.clone();prior["objects"][0]["baseBindings"]=serde_json::json!({"x":"mouse.y"});let mut d=Draft::new(&prior).unwrap();d.set_binding("a",BindingField::X,"mouse.x").unwrap();assert!(plan_input_binding(&prior,d.raw()).is_err());
 }
 #[test] fn named_mouse_source_requires_enabled_unambiguous_axis(){
    use crate::project_properties::BindingField;
    let p=serde_json::json!({"objects":[{"id":"a","parentId":null,"script":"y = time","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1}}],"modules":[{"type":"mouse","name":"cursor","enabled":true,"config":{}}]});
    let stage=|p:&Value,source:&str|{let mut d=Draft::new(p).unwrap();d.set_binding("a",BindingField::X,source).unwrap();plan_input_binding(p,d.raw())};
    assert!(stage(&p,"cursor.x").is_ok());assert!(stage(&p,"cursor.y").is_ok());assert!(stage(&p,"cursor.left").is_ok());assert!(stage(&p,"cursor.back").is_err());assert!(stage(&p,"missing.x").is_err());
    let mut bad=p.clone();bad["modules"][0]["enabled"]=false.into();assert!(stage(&bad,"cursor.x").is_err());
    let mut bad=p.clone();bad["modules"][0]["disabledInputs"]=serde_json::json!(["x"]);assert!(stage(&bad,"cursor.x").is_err());assert!(stage(&bad,"cursor.y").is_ok());
    let mut bad=p.clone();bad["modules"].as_array_mut().unwrap().push(serde_json::json!({"type":"twitch","name":"cursor","enabled":true,"config":{}}));assert!(stage(&bad,"cursor.x").is_err());
    let mut bad=p.clone();bad["objects"].as_array_mut().unwrap().push(serde_json::json!({"id":"cursor","script":"","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1}}));assert!(stage(&bad,"cursor.x").is_err());
 }
 #[test] fn twitch_source_requires_one_enabled_unambiguous_numeric_mapping(){
    use crate::project_properties::BindingField;
    let p=serde_json::json!({"objects":[{"id":"a","parentId":null,"script":"y = time","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1}}],"modules":[{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.value"}]}}}]});
    let stage=|p:&Value,source:&str|{let mut d=Draft::new(p).unwrap();d.set_binding("a",BindingField::X,source).unwrap();plan_input_binding(p,d.raw())};
    assert!(stage(&p,"twitch.redeem_test").is_ok());assert!(stage(&p,"twitch.unknown").is_err());assert!(stage(&p,"missing.redeem_test").is_err());assert!(stage(&p,"mouse.left").is_err());
    let mut bad=p.clone();bad["modules"][0]["enabled"]=false.into();assert!(stage(&bad,"twitch.redeem_test").is_err());
    let mut bad=p.clone();bad["modules"][0]["disabledInputs"]=serde_json::json!(["redeem_test"]);assert!(stage(&bad,"twitch.redeem_test").is_err());
    let mut bad=p.clone();let duplicate=bad["modules"][0].clone();bad["modules"].as_array_mut().unwrap().push(duplicate);assert!(stage(&bad,"twitch.redeem_test").is_err());
    let mut bad=p.clone();bad["objects"][0]["id"]="twitch".into();let mut d=Draft::new(&bad).unwrap();d.set_binding("twitch",BindingField::X,"twitch.redeem_test").unwrap();assert!(plan_input_binding(&bad,d.raw()).is_err());
 }
 #[test] fn original_rig_keeps_time_and_rejects_replayed_plan(){
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    p["objects"]=serde_json::json!([p["objects"][0].clone()]);let id=p["objects"][0]["id"].as_str().unwrap().to_owned();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let mut motion=crate::project_motion::ProjectMotion::from_inspection(&inspection).unwrap();
    motion.tick(0.,Default::default()).unwrap();let prior=motion.tick(1.,Default::default()).unwrap();let mut d=Draft::new(&p).unwrap();d.set(&id,Field::X,x+8.).unwrap();let changes=plan(&p,d.raw()).unwrap();
    motion.compare_and_update_bases(&changes).unwrap();assert!(motion.compare_and_update_bases(&changes).is_err());let next=motion.tick(2.,Default::default()).unwrap();assert_eq!(next.time,2.);assert_eq!(next.seq,prior.seq+1);assert_eq!(p["objects"][0]["base"]["x"].as_f64(),Some(x));
 }
}
