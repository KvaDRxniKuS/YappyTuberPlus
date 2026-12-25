//! Isolated first slice of original compileBaseBindings semantics.
//! Never changes an inspection, live rig, playback, GPU, or project file.
//! Intentionally limited to one binding, an empty script and a root object;
//! arbitrary authored scripts and live hot-reload are not supported here.
use serde_json::Value;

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
/// Narrow append-only variant: a supported transform bound to a single input on a root
/// object, including a child with `inherit`, whose block-free script has no existing target/watch assignment.
/// Other authored lines stay byte-for-byte; the rig validates the parsed AST.
pub fn compile_append_input(object:&Value)->Result<CompiledBinding,String>{
    let source=object.get("script").and_then(Value::as_str).ok_or("missing script")?;
    if source.len()>1_000_000 || source.contains('{') || source.contains('}') || source.contains("/*") || source.contains("*/"){return Err("block-bearing script not supported".into());}
    let bindings=object.get("baseBindings").and_then(Value::as_object).ok_or("missing base binding")?;
    if bindings.len()!=1{return Err("only one binding is supported".into());}
    let (field,value)=bindings.iter().next().unwrap();let value=value.as_str().ok_or("invalid binding source")?;
    let valid_source=if let Some((provider,input))=value.split_once('.') {
        let ident=|s:&str|{let mut b=s.bytes();b.next().is_some_and(|c|c.is_ascii_lowercase()||c==b'_')&&b.all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||c==b'_')};
        value.len()<=256 && ident(provider) && ident(input) && (provider!="mouse" || matches!(input,"x"|"y"))
    }else{false};
    if !matches!(field.as_str(),"x"|"y"|"rotation"|"sizeX"|"sizeY") || !valid_source{return Err("unsupported transform input binding".into());}
    let watch=format!("base_bound_{field}");
    for line in source.split('\n') {
        let rest=line.trim_start();let end=rest.bytes().take_while(|c|c.is_ascii_alphanumeric()||*c==b'_').count();let name=&rest[..end];
        if (name==field || name==watch) && rest[end..].trim_start().starts_with('='){return Err("existing binding assignment".into());}
    }
    let parent=match object.get("parentId") {None|Some(Value::Null)=>false,Some(Value::String(id)) if !id.is_empty()=>true,_=>return Err("invalid parent id".into())};
    let base=object.get("base").and_then(Value::as_object).and_then(|b|b.get(field)).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid bound base")?;
    let multiplicative=matches!(field.as_str(),"sizeX"|"sizeY");
    if multiplicative && base==0. {return Err("zero multiplicative base requires normalization".into());}
    let fallback=if parent {"inherit"} else if multiplicative {"1"} else {"0"};
    let expression=if multiplicative {format!("({fallback}) * (({watch}) / ({base}))")} else {format!("({fallback}) + (({watch}) - ({base}))")};
    Ok(CompiledBinding{script:format!("{source}\n{field} = {expression}\n{watch} = {value}"),watch})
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
    #[test] fn matches_webview_compiler_reference_cases(){
        let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/base_binding_reference.json")).unwrap();assert_eq!(cases.len(),26);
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
        for script in ["x = time","  x  = 7","base_bound_x = 4","on start { y = 1 }","y = 1 /* block */"] {
            let mut obj=object("x",2.,"mouse.x");obj["script"]=script.into();assert!(compile_append_input(&obj).is_err(),"{script}");
        }
        for script in ["y = 4","base_bound_y = time"] {let mut obj=object("y",2.,"mouse.y");obj["script"]=script.into();assert!(compile_append_input(&obj).is_err());}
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
        let mut o=original.clone();o["baseBindings"]["x"]="mouse.x + 1".into();assert!(compile_empty_root(&o).is_err());
        let mut o=object("sizeX",0.,"mouse.x");assert!(compile_empty_root(&o).is_err());o["base"]["sizeX"]=1.into();assert!(compile_empty_root(&o).is_ok());
        assert_eq!(original,object("x",2.,"mouse.x"));
    }
}
