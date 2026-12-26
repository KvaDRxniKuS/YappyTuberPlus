//! Isolated first slice of original compileBaseBindings semantics.
//! Never changes an inspection, live rig, playback, GPU, or project file.
//! The append-only path supports one guarded input; the restarted preview
//! remains limited to an empty root script. This is not general hot-reload.
use serde_json::Value;

/// Prove that a live adapter actually emits this exact input. Validation uses
/// an isolated adapter instance, never the running capture, clock or network.
/// The caller must separately check module enablement and name ambiguity.
pub(crate) fn adapter_provides(module:&Value,source:&str)->Result<bool,String>{
    let raw=serde_json::json!({"modules":[module]});let mut values=rig_core::InputValues::default();
    match module.get("type").and_then(Value::as_str){
        Some("manual")=>crate::manual_input::ManualInputs::compile(&raw)?.apply(&mut values),
        Some("autoblink")=>crate::blink_input::BlinkInputs::compile(&raw,0.,1)?.apply(0.,&mut values)?,
        Some("loudness")=>crate::loudness_input::LoudnessInputs::compile(&raw)?.apply(&mut values),
        Some("viseme")=>crate::viseme_input::VisemeInputs::compile(&raw)?.apply(&mut values),
        Some("vtuberstudio")=>crate::vtube_input::VtubeInput::compile(module)?.apply(0.,&mut values)?,
        _=>return Err("unsupported input provider".into()),
    }
    Ok(values.values.contains_key(source))
}

/// Resolve every dependency against the project's actual numeric adapters and
/// script namespace. The compiled rig and staged frame still detect cycles,
/// unavailable functions and runtime diagnostics before publication.
pub(crate) fn validate_expression_sources(raw:&Value,object:&serde_json::Map<String,Value>,source:&str,allow_implicit_mouse:bool)->Result<(),String>{
    let refs=rig_core::instances::binding_expression_references(source).map_err(str::to_owned)?;
    let objects=raw.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
    for dependency in refs {
        if let Some((provider,_))=dependency.split_once('.') {
            if provider=="state" && !raw.get("modules").and_then(Value::as_array).into_iter().flatten().any(|m|m.get("enabled").and_then(Value::as_bool)==Some(true)&&m.get("name").and_then(Value::as_str)==Some("state")) {
                if objects.iter().any(|v|v.get("id").and_then(Value::as_str)==Some("state")){return Err("ambiguous state source".into());}
                let member=dependency.strip_prefix("state.").ok_or("invalid state source")?;if member.contains('.') {return Err("nested state source unsupported".into());}
                let local=crate::inspector_catalog::local_names(object.get("script").and_then(Value::as_str).ok_or("missing object script")?).map_err(str::to_owned)?;
                let global=crate::inspector_catalog::local_names(raw.get("globals").and_then(Value::as_str).unwrap_or("")).map_err(str::to_owned)?;
                if !rig_core::instances::binding_object_parameter(member)&&!local.iter().chain(global.iter()).any(|name|name==member){return Err(format!("previous-frame variable unavailable: {dependency}"));}
                continue;
            }
            let named_objects:Vec<_>=objects.iter().filter(|v|v.get("id").and_then(Value::as_str)==Some(provider)).collect();
            if !named_objects.is_empty(){
                if named_objects.len()!=1 || raw.get("modules").and_then(Value::as_array).into_iter().flatten().any(|m|m.get("enabled").and_then(Value::as_bool)==Some(true)&&m.get("name").and_then(Value::as_str)==Some(provider)){return Err("ambiguous object or module source".into());}
                let member=dependency.strip_prefix(provider).and_then(|s|s.strip_prefix('.')).ok_or("invalid object source")?;
                if member.contains('.') {return Err("nested object source unsupported".into());}
                let script=named_objects[0].get("script").and_then(Value::as_str).ok_or("missing source object script")?;
                if !rig_core::instances::binding_object_parameter(member) && !crate::inspector_catalog::local_names(script).map_err(str::to_owned)?.iter().any(|name|name==member){return Err(format!("object variable unavailable: {dependency}"));}
                let local=crate::inspector_catalog::local_names(object.get("script").and_then(Value::as_str).ok_or("missing object script")?).map_err(str::to_owned)?;
                let global=crate::inspector_catalog::local_names(raw.get("globals").and_then(Value::as_str).unwrap_or("")).map_err(str::to_owned)?;
                if local.iter().chain(global.iter()).any(|name|name==provider)||matches!(provider,"time"|"dt"|"state"|"signal"|"offset"|"text"|"parent"|"inherit"|"pi"|"e"|"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"layer"|"width"|"height"|"canvasWidth"|"canvasHeight") {return Err(format!("object source name is shadowed: {provider}"));}
                continue;
            }
            if allow_implicit_mouse && matches!(dependency.as_str(),"mouse.x"|"mouse.y") {continue;}
            let modules:Vec<_>=raw.get("modules").and_then(Value::as_array).into_iter().flatten().filter(|m|m.get("enabled").and_then(Value::as_bool)==Some(true)&&m.get("name").and_then(Value::as_str)==Some(provider)).collect();
            if modules.len()!=1{return Err("unavailable or ambiguous input provider".into());}
            let provides=match modules[0].get("type").and_then(Value::as_str){
                Some("mouse")=>crate::mouse_input::MouseInputs::compile(raw)?.provides_numeric_input(&dependency),
                Some("oscillator")=>crate::module_pulse::extract(raw)?.iter().any(|pulse|format!("{}.value",pulse.name)==dependency),
                Some("physics")=>crate::module_physics::extract(raw)?.iter().any(|chain|chain.nodes.iter().any(|node|format!("{}.{}",chain.name,node.name)==dependency)),
                Some("twitch")=>crate::twitch_events::TwitchEvents::compile(modules[0])?.provides_numeric_input(&dependency),
                _=>adapter_provides(modules[0],&dependency)?,
            };
            let short=dependency.strip_prefix(provider).and_then(|s|s.strip_prefix('.')).unwrap_or("");
            let disabled=modules[0].get("disabledInputs").and_then(Value::as_array).is_some_and(|xs|xs.iter().any(|v|v.as_str()==Some(short)));
            if !provides||disabled{return Err(format!("input is disabled or unavailable: {dependency}"));}
        } else {
            if matches!(dependency.as_str(),"pi"|"e"|"time"|"dt"|"canvasWidth"|"canvasHeight"|"width"|"height"|"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"layer"){continue;}
            let globals=raw.get("globals").and_then(Value::as_str).unwrap_or("");let script=object.get("script").and_then(Value::as_str).ok_or("missing object script")?;
            let local=crate::inspector_catalog::local_names(script).map_err(str::to_owned)?;
            let global=crate::inspector_catalog::local_names(globals).map_err(str::to_owned)?;
            if local.contains(&dependency)&&global.contains(&dependency){return Err(format!("binding variable is shadowed: {dependency}"));}
            if !local.contains(&dependency)&&!global.contains(&dependency){return Err(format!("binding variable unavailable: {dependency}"));}
        }
    }
    Ok(())
}

pub struct CompiledBinding {pub script:String,pub watch:String}
/// Mirrors the original fallback expression for an unparented object with an
/// empty script. Reject unhandled cases rather than discarding authored content
/// or assuming a rig can be recompiled without resetting live state.
pub fn compile_empty_root(object:&Value)->Result<CompiledBinding,String>{
    let object=object.as_object().ok_or("invalid object")?;
    if object.get("script").and_then(Value::as_str)!=Some(""){return Err("only an empty script is supported".into());}
    if object.get("parentId").is_some_and(|v|!v.is_null()){return Err("parent bindings not supported".into());}
    let bindings=crate::project_properties::canonical_bindings(object.get("baseBindings")).map_err(str::to_owned)?;
    if bindings.len()!=1{return Err("exactly one base binding required".into());}
    let (field,source)=bindings.iter().next().unwrap();let source=source.as_str().ok_or("invalid binding")?;
    let base=object.get("base").and_then(Value::as_object).and_then(|b|b.get(field)).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid bound base")?;
    let multiplicative=matches!(field.as_str(),"sizeX"|"sizeY"|"opacity");
    // The original preset normalization changes a zero multiplicative base to
    // 1. This narrow compiler refuses unnormalized inputs rather than changing
    // authored data or silently producing a result for a different base.
    if multiplicative && base==0. {return Err("zero multiplicative base requires normalization".into());}
    let watch=format!("base_bound_{field}");let value=if field=="opacity"{format!("limit({watch}, 0, 1)")}else{watch.clone()};
    let expression=if field=="layer"{watch.clone()}else if multiplicative{format!("(1) * (({value}) / ({base}))")}else{format!("(0) + (({value}) - ({base}))")};
    Ok(CompiledBinding{script:format!("\n{field} = {expression}\n{watch} = {source}"),watch})
}
/// A single input on a root or child; a pre-existing target may only be a
/// literal. Other script lines stay intact and the rig validates the AST.
pub fn compile_append_input(object:&Value)->Result<CompiledBinding,String>{
    let source=object.get("script").and_then(Value::as_str).ok_or("missing script")?;
    let bindings=object.get("baseBindings").and_then(Value::as_object).ok_or("missing base binding")?;
    if bindings.len()!=1{return Err("only one binding is supported".into());}
    let (field,value)=bindings.iter().next().unwrap();let value=value.as_str().ok_or("invalid binding source")?;
    rig_core::instances::binding_expression_references(value).map_err(str::to_owned)?;
    if !matches!(field.as_str(),"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"layer"){return Err("unsupported binding field".into());}
    let watch=format!("base_bound_{field}");
    let parent=match object.get("parentId") {None|Some(Value::Null)=>false,Some(Value::String(id)) if !id.is_empty()=>true,_=>return Err("invalid parent id".into())};
    let base=object.get("base").and_then(Value::as_object).and_then(|b|b.get(field)).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid bound base")?;
    let (script,_)=rig_core::instances::compile_binding_script(source,field,value,base,parent).map_err(str::to_owned)?;
    Ok(CompiledBinding{script,watch})
}
/// A restarted synthetic CPU preview, never a replacement for live playback.
/// Its generated script exists only in `scene`/`frame` preparation, not in
/// the authored draft. The history guard does not cover host, inputs or time.
pub struct BindingPreview {
    draft:crate::project_properties::Draft,source:crate::project_properties::DraftCheckpoint,revision:u64,
    pub scene:std::rc::Rc<crate::static_project::StaticProject>,pub frame:crate::project_playback::PreparedFrame,
}
impl BindingPreview {
    pub fn draft(&self)->&crate::project_properties::Draft{&self.draft}
    pub fn is_current(&self,draft:&crate::project_properties::Draft,revision:u64)->bool{revision==self.revision && self.source.is_current(draft)}
}
/// Compile one draft binding into an entirely new synthetic CPU playback.
/// This intentionally restarts rig/clock and cannot be published into an
/// existing playback. Unsupported other bindings/modules remain errors in the
/// normal ProjectPlayback constructor; no saved project or live state is used.
pub fn preview(revision:u64,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,id:&str,field:crate::project_properties::BindingField,source:&str,inputs:rig_core::InputValues,path:Option<&std::path::Path>)->Result<Option<BindingPreview>,String>{
    if revision==0{return Err("invalid project revision".into());}
    if current.raw()!=draft.raw(){return Err("draft does not match current project".into());}
    let checkpoint=draft.checkpoint();let mut next=draft.clone();
    if !next.set_binding(id,field,source).map_err(str::to_owned)?{return Ok(None);}
    let mut synthetic=next.raw().clone();
    let objects=synthetic.get_mut("objects").and_then(Value::as_array_mut).ok_or("missing objects")?;
    let object=objects.iter_mut().find(|o|o.get("id").and_then(Value::as_str)==Some(id)).ok_or("missing target")?;
    let compiled=compile_empty_root(object)?;let object=object.as_object_mut().ok_or("invalid target")?;
    object.insert("script".into(),compiled.script.into());object.remove("baseBindings");
    let watches=object.entry("watch").or_insert_with(||Value::Array(Vec::new())).as_array_mut().ok_or("invalid watch list")?;
    if !watches.iter().all(Value::is_string){return Err("invalid watch list".into());}
    if !watches.iter().any(|v|v.as_str()==Some(compiled.watch.as_str())){watches.push(compiled.watch.into());}
    let json=serde_json::to_vec(&synthetic).map_err(|e|format!("synthetic binding JSON: {e}"))?;
    let inspect=crate::project_inspect::inspect_reader(json.as_slice()).map_err(|e|format!("synthetic binding inspection: {e:?}"))?;
    let scene=std::rc::Rc::new(crate::static_project::from_inspection_at(&inspect,path)?);
    let mut playback=crate::project_playback::ProjectPlayback::new(scene.clone(),inspect)?;
    let frame=playback.prepare(0.,inputs)?;
    Ok(Some(BindingPreview{draft:next,source:checkpoint,revision,scene,frame}))
}
#[cfg(test)] mod tests {
    use super::*;
    use rig_core::{instances::Instances,InputValues,RigPreset};
    fn object(field:&str,base:f64,source:&str)->Value{let mut o=serde_json::json!({"id":"o","script":"","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"baseBindings":{}});o["base"][field]=base.into();o["baseBindings"][field]=source.into();o}
    fn eval(field:&str,base:f64,input:f64)->(f64,f64){
        let mut raw=object(field,base,"mouse.x");let compiled=compile_empty_root(&raw).unwrap();raw["script"]=compiled.script.into();raw["watch"]=serde_json::json!([compiled.watch.clone()]);
        let preset:RigPreset=serde_json::from_value(serde_json::json!({"objects":[raw]})).unwrap();let mut instances=Instances::new();let id=instances.create(preset).unwrap();instances.play(id).unwrap();
        let mut inputs=InputValues::default();inputs.values.insert("mouse.x".into(),input);let frame=instances.tick(id,0.,inputs).unwrap().unwrap();assert!(frame.diagnostics.is_empty(),"{:?}",frame.diagnostics);
        (frame.objects["o"][field],frame.vars["o"][&compiled.watch])
    }
    #[test] fn qualified_local_sources_require_unique_unshadowed_objects(){
        let mut raw=serde_json::json!({"objects":[{"id":"leader","script":"sway = 2"},{"id":"follower","script":""}],"globals":"","modules":[]});
        let valid=|p:&Value,src:&str|validate_expression_sources(p,p["objects"][1].as_object().unwrap(),src,false).is_ok();
        assert!(valid(&raw,"leader.sway * 2"));assert!(!valid(&raw,"leader.missing"));assert!(!valid(&raw,"leader.sway.x"));
        raw["globals"]="leader = 3".into();assert!(!valid(&raw,"leader.sway"));raw["globals"]="".into();
        raw["objects"][1]["script"]="leader = 1".into();assert!(!valid(&raw,"leader.sway"));raw["objects"][1]["script"]="".into();
        raw["modules"]=serde_json::json!([{"type":"manual","name":"leader","enabled":true}]);assert!(!valid(&raw,"leader.sway"));
        raw["modules"]=serde_json::json!([]);let duplicate=raw["objects"][0].clone();raw["objects"].as_array_mut().unwrap().push(duplicate);assert!(!valid(&raw,"leader.sway"));
    }
    #[test] fn previous_frame_and_object_parameters_use_runtime_names(){
        let mut raw=serde_json::json!({"objects":[{"id":"leader","script":"sway = 2"},{"id":"follower","script":"own = 1"}],"globals":"global = 3","modules":[]});
        let valid=|p:&Value,src:&str|validate_expression_sources(p,p["objects"][1].as_object().unwrap(),src,false).is_ok();
        for source in ["state.x","state.own","state.global","leader.rotation","leader.size_x","leader.sway"] {assert!(valid(&raw,source),"{source}");}
        for source in ["state.missing","state.own.x","leader.missing"] {assert!(!valid(&raw,source),"{source}");}
        raw["modules"]=serde_json::json!([{"type":"manual","name":"state","enabled":true,"config":{"mode":"number"}}]);assert!(valid(&raw,"state.value"));assert!(!valid(&raw,"state.x"));
    }
    #[test] fn matches_webview_compiler_reference_cases(){
        let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/base_binding_reference.json")).unwrap();assert_eq!(cases.len(),33);
        for case in cases {let object=&case["object"];let compiled=if object["script"]=="" && object["parentId"].is_null(){compile_empty_root(object)}else{compile_append_input(object)}.unwrap();assert_eq!(compiled.script,case["script"].as_str().unwrap());assert_eq!(serde_json::json!([compiled.watch]),case["watch"]);}
    }
    #[test] fn empty_root_fallback_matches_original_binding_formulas(){
        // Rig-frame values are deltas/factors; as in rigCanvas.objectMatrix,
        // additive channels are added to base and scale/opacity are multiplied.
        // Layer is already absolute (layers.ts::resolveLayer).
        for (field,base,input,frame_value,composed) in [("x",10.,25.,15.,25.),("y",-4.,3.,7.,3.),("rotation",-10.,15.,25.,15.),("sizeX",2.,4.,2.,4.),("sizeY",-2.,3.,-1.5,3.),("skewX",10.,-5.,-15.,-5.),("skewY",-3.,4.,7.,4.),("opacity",0.5,2.,2.,1.),("opacity",0.5,-1.,0.,0.),("layer",3.,-2.,-2.,-2.)] {
            let (actual,watched)=eval(field,base,input);assert!((actual-frame_value).abs()<1e-8,"{field}: {actual}");assert_eq!(watched,input);
            let output=match field {"sizeX"|"sizeY"|"opacity"=>base*actual,"layer"=>actual,_=>base+actual};assert!((output-composed).abs()<1e-8,"{field}: {output}");
        }
    }
    #[test] fn append_rejects_existing_assignments_and_block_syntax(){
        for script in ["x = mouse.x > 0 in 100","base_bound_x = 4","on start { x = 1 }","y = 1 /* block */"] {
            let mut obj=object("x",2.,"mouse.x");obj["script"]=script.into();assert!(compile_append_input(&obj).is_err(),"{script}");
        }
        for script in ["y = mouse.y > 0 in 100","base_bound_y = time"] {let mut obj=object("y",2.,"mouse.y");obj["script"]=script.into();assert!(compile_append_input(&obj).is_err());}
        let mut obj=object("x",2.,"mouse.x");obj["script"]="// x = ignored\ny = time".into();let compiled=compile_append_input(&obj).unwrap();assert!(compiled.script.starts_with("// x = ignored\ny = time\n"));
    }
    #[test] fn restarted_binding_preview_stays_isolated_and_checks_draft_history(){
        use crate::project_properties::{BindingField,Draft};
        let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="".into();raw["objects"]=serde_json::json!([sprite]);
        let bytes=serde_json::to_vec(&raw).unwrap();let current=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let source_scene=crate::static_project::from_inspection(&current).unwrap();
        let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();let draft=Draft::new(&raw).unwrap();let mut inputs=InputValues::default();inputs.values.insert("mouse.x".into(),x+12.);
        let candidate=preview(8,&current,&draft,id,BindingField::X,"mouse.x",inputs,None).unwrap().unwrap();
        assert!((candidate.frame.points[0].x-source_scene.geometry.triangles[0].x-12.).abs()<1e-5);assert_eq!(candidate.draft().raw()["objects"][0]["baseBindings"]["x"],"mouse.x");
        assert_eq!(candidate.draft().raw()["objects"][0]["script"],"");assert_eq!(draft.raw(),&raw);assert_eq!(current.raw(),&raw);assert!(candidate.is_current(&draft,8));assert!(!candidate.is_current(&draft,9));
        let mut aba=draft.clone();aba.set(id,crate::project_properties::Field::X,x+1.).unwrap();aba.undo().unwrap();assert_eq!(aba.raw(),draft.raw());assert!(!candidate.is_current(&aba,8));
        assert!(preview(0,&current,&draft,id,BindingField::X,"mouse.x",Default::default(),None).is_err());
        assert!(preview(8,&current,&draft,id,BindingField::X,"not a source",Default::default(),None).is_err());
        assert!(preview(8,&current,&draft,id,BindingField::X,"missing.value",Default::default(),None).is_err());
        assert_eq!(draft.raw(),&raw);let mut unchanged=draft.clone();assert!(!unchanged.undo().unwrap());assert!(!unchanged.redo().unwrap());
        let mut authored=raw.clone();authored["objects"][0]["script"]="x = time".into();let bytes=serde_json::to_vec(&authored).unwrap();let inspect=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let authored_draft=Draft::new(&authored).unwrap();
        assert!(preview(8,&inspect,&authored_draft,id,BindingField::X,"mouse.x",Default::default(),None).is_err());assert_eq!(authored_draft.raw(),&authored);
    }
    #[test] fn isolated_binding_drives_fixture_geometry_without_editing_project(){
        use crate::project_properties::{BindingField,Draft};
        let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="".into();raw["objects"]=serde_json::json!([sprite]);
        let id=raw["objects"][0]["id"].as_str().unwrap();let base=raw["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&raw).unwrap();
        assert!(draft.set_binding(id,BindingField::X,"mouse.x").unwrap());let compiled=compile_empty_root(&draft.raw()["objects"][0]).unwrap();
        // Only this synthetic rig receives the generated script; neither the
        // authored project nor the draft is rewritten or connected to playback.
        let mut synthetic=draft.raw().clone();synthetic["objects"][0]["script"]=compiled.script.into();synthetic["objects"][0]["watch"]=serde_json::json!([compiled.watch]);synthetic["objects"][0].as_object_mut().unwrap().remove("baseBindings");
        let bytes=serde_json::to_vec(&synthetic).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let scene=crate::static_project::from_inspection(&inspection).unwrap();let meshes=crate::animated_meshes::AnimatedMeshes::compile(&inspection).unwrap();
        let mut rig=crate::project_motion::ProjectMotion::from_inspection(&inspection).unwrap();let mut input=InputValues::default();input.values.insert("mouse.x".into(),base+12.);
        let frame=rig.tick(0.,input).unwrap();assert!(frame.diagnostics.is_empty(),"{:?}",frame.diagnostics);
        let points=crate::animated_scene::evaluate(&scene,&inspection,&meshes,&frame).unwrap();assert!((points[0].x-scene.geometry.triangles[0].x-12.).abs()<1e-5);
        assert_eq!(raw["objects"][0]["script"],"");assert!(raw["objects"][0].get("baseBindings").is_none());assert_eq!(draft.raw()["objects"][0]["script"],"");
        assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&raw);
    }
    #[test] fn draft_binding_normalizes_zero_without_mutating_original_and_undoes(){
        use crate::project_properties::{BindingField,Draft};
        let mut original=object("sizeX",0.,"mouse.x");original.as_object_mut().unwrap().remove("baseBindings");
        let project=serde_json::json!({"objects":[original.clone()],"future":{"preserved":true}});let mut draft=Draft::new(&project).unwrap();
        assert!(draft.set_binding("o",BindingField::SizeX,"mouse.x").unwrap());assert_eq!(draft.raw()["objects"][0]["base"]["sizeX"],1.);
        let compiled=compile_empty_root(&draft.raw()["objects"][0]).unwrap();assert!(compiled.script.contains("base_bound_sizeX = mouse.x"));
        assert_eq!(project["objects"][0],original);assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&project);assert!(draft.redo().unwrap());assert!(compile_empty_root(&draft.raw()["objects"][0]).is_ok());
    }
    #[test] fn rejects_unhandled_scripts_bindings_and_parent_without_mutation(){
        let original=object("x",2.,"mouse.x");let mut o=original.clone();o["script"]="x = time".into();assert!(compile_empty_root(&o).is_err());
        let mut o=original.clone();o["parentId"]="parent".into();assert!(compile_empty_root(&o).is_err());
        let mut o=original.clone();o["baseBindings"]["y"]="mouse.y".into();assert!(compile_empty_root(&o).is_err());
        let mut o=original.clone();o["baseBindings"]["x"]="mouse.x + 1".into();assert!(compile_empty_root(&o).is_ok());
        let mut o=object("sizeX",0.,"mouse.x");assert!(compile_empty_root(&o).is_err());o["base"]["sizeX"]=1.into();assert!(compile_empty_root(&o).is_ok());
        assert_eq!(original,object("x",2.,"mouse.x"));
    }
}

#[cfg(test)] mod adapter_binding_tests {
 use super::*;
 #[test] fn only_real_enabled_adapter_outputs_are_accepted(){
    let cases=vec![
      (serde_json::json!({"type":"manual","name":"manual","enabled":true,"config":{"mode":"number"}}),"manual.value"),
      (serde_json::json!({"type":"autoblink","name":"auto","enabled":true,"config":{}}),"auto.blink"),
      (serde_json::json!({"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"default"}}),"mic.loudness"),
      (serde_json::json!({"type":"viseme","name":"viseme","enabled":true,"source":"live","config":{"deviceId":"default"}}),"viseme.a"),
      (serde_json::json!({"type":"vtuberstudio","name":"vts","enabled":true,"config":{"source":{"transport":"vtuberstudio","mapping":[{"input":"head_x","path":"$.head.rx"}]}}}),"vts.head_x"),
    ];
    for (module,source) in cases {assert!(adapter_provides(&module,source).unwrap(),"{source}");assert!(!adapter_provides(&module,"unknown.value").unwrap());
      let mut disabled=module.clone();disabled["disabledInputs"]=serde_json::json!([source.split_once('.').unwrap().1]);assert!(!adapter_provides(&disabled,source).unwrap(),"{source}");}
    assert!(adapter_provides(&serde_json::json!({"type":"future"}),"future.value").is_err());
 }
}
