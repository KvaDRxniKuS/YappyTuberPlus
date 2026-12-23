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
        let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/base_binding_reference.json")).unwrap();assert_eq!(cases.len(),9);
        for case in cases {let compiled=compile_empty_root(&case["object"]).unwrap();assert_eq!(compiled.script,case["script"].as_str().unwrap());assert_eq!(serde_json::json!([compiled.watch]),case["watch"]);}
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
