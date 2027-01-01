//! In-memory preflight for legacy-compatible and isolated native-only copies.
//! This module never opens, creates, renames, or writes files. Passing its
//! checks is necessary, not sufficient, for an eventual save: asset sidecars,
//! original-file identity, atomic writes, overwrite policy and the legacy
//! application's complete load/save behavior still need separate validation.
use crate::{project_inspect::Inspection,project_properties::{Draft,DraftCheckpoint}};
use serde_json::{Map,Value};

/// Reserved experimental discriminator: old WebView rejects this file version
/// rather than silently dropping expressions. Not the public project format.
pub const NATIVE_COPY_VERSION:u64=2_147_483_647;
pub const NATIVE_COPY_MARKER:&str="yappytuber.native-experimental-copy/1";
const MARKER_KEY:&str="nativeExperimentalCopy";
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum CopyFormat {Legacy,NativeExperimental}
/// Reserved versions and markers are never interpreted without an exact match.
pub(crate) fn validate_native_discriminator(root:&Value)->Result<Option<u64>,String>{
    let version=root.get("version").and_then(Value::as_u64);
    if version==Some(NATIVE_COPY_VERSION) {
        let marker=root.get(MARKER_KEY).and_then(Value::as_object).ok_or("native copy: missing format marker")?;
        let source=marker.get("sourceFormat").and_then(Value::as_u64).filter(|v|matches!(*v,6|9|10)).ok_or("native copy: unsupported source schema")?;
        if marker.len()!=2||marker.get("kind").and_then(Value::as_str)!=Some(NATIVE_COPY_MARKER){return Err("native copy: unsupported format marker".into());}
        Ok(Some(source))
    } else if root.get(MARKER_KEY).is_some(){Err("native copy: marker requires experimental format version".into())}else{Ok(None)}
}

pub struct PreparedDraftCopy {
    original:Value,
    checkpoint:DraftCheckpoint,
    revision:u64,
    bytes:Vec<u8>,
    format:CopyFormat,
}
impl PreparedDraftCopy {
    /// Bytes are an isolated candidate, not permission to write them to disk.
    pub fn bytes(&self)->&[u8]{&self.bytes}
    pub fn format(&self)->CopyFormat{self.format}
    /// Audit only the candidate JSON and caller-supplied index bytes. The
    /// caller must separately verify freshness and actual sidecar contents.
    pub fn asset_inventory(&self,index:Option<&[u8]>)->Result<crate::draft_asset_inventory::AssetInventory,crate::draft_asset_inventory::InventoryError>{
        let value:Value=serde_json::from_slice(&self.bytes).map_err(|_|crate::draft_asset_inventory::InventoryError::InvalidIndex)?;
        crate::draft_asset_inventory::inventory(&value,index)
    }
    /// Snapshot indexed asset bytes in memory only. See `bundle` limitations;
    /// neither the source directory nor candidate freshness is checked here.
    pub fn indexed_asset_bundle(&self,index:&[u8],files:&[(&str,&[u8])])->Result<crate::draft_asset_inventory::IndexedAssetBundle,crate::draft_asset_inventory::BundleError>{
        let value:Value=serde_json::from_slice(&self.bytes).map_err(|_|crate::draft_asset_inventory::BundleError::Inventory(crate::draft_asset_inventory::InventoryError::InvalidIndex))?;
        crate::draft_asset_inventory::bundle(&value,index,files)
    }
    pub(crate) fn indexed_asset_bundle_owned(&self,index:Vec<u8>,files:Vec<(String,Vec<u8>)>)->Result<crate::draft_asset_inventory::IndexedAssetBundle,crate::draft_asset_inventory::BundleError>{
        let value:Value=serde_json::from_slice(&self.bytes).map_err(|_|crate::draft_asset_inventory::BundleError::Inventory(crate::draft_asset_inventory::InventoryError::InvalidIndex))?;
        crate::draft_asset_inventory::bundle_owned(&value,index,files)
    }
    /// A project revision and history identity are both required: identical
    /// JSON after an undo/redo is still a different editing history.
    pub fn is_current(&self,original:&Inspection,draft:&Draft,revision:u64)->bool {
        revision!=0 && revision==self.revision && original.raw()==&self.original && self.checkpoint.is_current(draft)
    }
}
fn same_except(a:&Map<String,Value>,b:&Map<String,Value>,allowed:&[&str])->bool {
    a.iter().filter(|(k,_)|!allowed.contains(&k.as_str())).all(|(k,v)|b.get(k)==Some(v)) &&
    b.iter().filter(|(k,_)|!allowed.contains(&k.as_str())).all(|(k,v)|a.get(k)==Some(v))
}
// The old WebView accepts only ASCII identifier paths as string bindings.
// Deliberately reject whitespace and other borderline cases rather than
// normalize or silently drop them when a previous version opens the copy.
fn legacy_source(s:&str)->bool {
    !s.is_empty() && s.len()<=256 && s.split('.').all(|part|{
        let mut bytes=part.bytes();bytes.next().is_some_and(|v|v.is_ascii_alphabetic()||v==b'_') && bytes.all(|v|v.is_ascii_alphanumeric()||v==b'_')
    })
}
fn check_binding_map(bindings:Option<&Value>,objects:&[Value])->Result<(),String>{
    let Some(value)=bindings.filter(|v|!v.is_null()) else{return Ok(())};
    let map=value.as_object().ok_or("legacy export: invalid binding map")?;
    for (field,value) in map {
        if !["x","y","rotation","sizeX","sizeY","skewX","skewY","opacity","layer"].contains(&field.as_str()){return Err(format!("legacy export: unsupported binding field {field}"));}
        let source=value.as_str().ok_or("legacy export: non-text binding")?;
        if !legacy_source(source){return Err(format!("legacy export: expression or unsupported source in {field}"));}
        if let Some((owner,member))=source.split_once('.') {
            // Legacy core 37 resolves object parameters, but not object-local
            // variables. Do not mistake the new native feature for a legacy
            // capability just because both use the same source-name syntax.
            if objects.iter().any(|o|o.get("id").and_then(Value::as_str)==Some(owner)) &&
               (member.contains('.')||!rig_core::instances::binding_object_parameter(member)) {
                return Err(format!("legacy export: object-local source in {field}"));
            }
        }
    }
    Ok(())
}
/// Prepare exact JSON bytes only for changes confined to inspector-controlled
/// bases, scalar bindings and guarded literal layer lines. Reject any data the
/// old scalar contract would drop, including native-only expression strings.
pub fn prepare(original:&Inspection,draft:&Draft,revision:u64)->Result<PreparedDraftCopy,String>{
    prepare_format(original,draft,revision,CopyFormat::Legacy)
}
/// Prepare an isolated native-only candidate; never write or replace a project.
/// The legacy WebView must refuse its version. Native runtime validation is
/// required before returning bytes, but is not a full GUI/GPU compatibility proof.
pub fn prepare_native(original:&Inspection,draft:&Draft,revision:u64)->Result<PreparedDraftCopy,String>{
    prepare_format(original,draft,revision,CopyFormat::NativeExperimental)
}
fn prepare_format(original:&Inspection,draft:&Draft,revision:u64,format:CopyFormat)->Result<PreparedDraftCopy,String>{
    if revision==0{return Err("legacy export: invalid revision".into());}
    let old=original.raw().as_object().ok_or("legacy export: invalid source")?;
    let new=draft.raw().as_object().ok_or("legacy export: invalid draft")?;
    // Keep in sync with PRESET_FORMATS_READABLE; a reference test checks the
    // actual WebView list. Never prepare an unknown future format as a copy.
    let source_version=new.get("version").and_then(Value::as_u64).ok_or("copy: missing version")?;
    let native_source_format=match format {
        CopyFormat::Legacy=>{if !(2..=10).contains(&source_version){return Err("legacy export: unsupported project version".into());}None},
        CopyFormat::NativeExperimental=>{
            let marked=validate_native_discriminator(draft.raw())?;
            let schema=marked.or_else(||if matches!(source_version,6|9|10){Some(source_version)}else{None}).ok_or("native copy: unsupported source version")?;
            Some(schema)
        }
    };
    if !new.get("canvas").is_some_and(Value::is_object){return Err("legacy export: missing project canvas".into());}
    if !same_except(old,new,&["objects"]){return Err("legacy export: project metadata changed".into());}
    let before=old.get("objects").and_then(Value::as_array).ok_or("legacy export: missing objects")?;
    let after=new.get("objects").and_then(Value::as_array).ok_or("legacy export: missing objects")?;
    if before.len()!=after.len(){return Err("legacy export: object count changed".into());}
    let mut ids=std::collections::HashSet::new();
    for (a,b) in before.iter().zip(after){
        let a=a.as_object().ok_or("legacy export: invalid source object")?;let b=b.as_object().ok_or("legacy export: invalid target object")?;
        let id=a.get("id").and_then(Value::as_str).filter(|id|!id.is_empty()).ok_or("legacy export: invalid object id")?;
        if !ids.insert(id) || b.get("id").and_then(Value::as_str)!=Some(id){return Err("legacy export: duplicate or reordered object".into());}
        if !same_except(a,b,&["base","baseBindings","script"]){return Err(format!("legacy export: unrelated object data changed: {id}"));}
        let old_base=a.get("base").and_then(Value::as_object).ok_or("legacy export: missing source base")?;
        let new_base=b.get("base").and_then(Value::as_object).ok_or("legacy export: missing target base")?;
        let fields=["x","y","rotation","sizeX","sizeY","skewX","skewY","opacity","layer"];
        if old_base.len()!=new_base.len() || old_base.keys().any(|key|!new_base.contains_key(key)) || !same_except(old_base,new_base,&fields){return Err("legacy export: unsupported base change".into());}
        for field in fields {
            if old_base.get(field)!=new_base.get(field){
                let value=new_base.get(field).and_then(Value::as_f64).filter(|v|v.is_finite()&&v.abs()<=1_000_000.).ok_or("legacy export: invalid base value")?;
                if field=="opacity" && !(0. ..=1.).contains(&value){return Err("legacy export: invalid opacity".into());}
            }
        }
        match format {
            CopyFormat::Legacy=>check_binding_map(b.get("baseBindings"),after)?,
            CopyFormat::NativeExperimental=>{
                let bindings=crate::project_properties::canonical_bindings(b.get("baseBindings")).map_err(str::to_owned)?;
                for source in bindings.values(){let text=source.as_str().ok_or("native copy: invalid binding")?;if text.len()>256||text.chars().any(|c|c.is_control()){return Err("native copy: unsupported binding text".into());}}
            }
        }
        // WebView's normalizeBindingBase silently replaces a zero bound
        // multiplicative base with one during load. Preserve authored values
        // by refusing such a candidate rather than changing it on reopen.
        if let Some(bindings)=b.get("baseBindings").and_then(Value::as_object) {
            for field in ["sizeX","sizeY","opacity"] {
                if bindings.get(field).is_some_and(|v|!v.is_null()) && new_base.get(field).and_then(Value::as_f64)==Some(0.) {
                    return Err(format!("legacy export: zero multiplicative base changes on load: {id}.{field}"));
                }
            }
        }
        if a.get("script")!=b.get("script") {
            let old_script=a.get("script").and_then(Value::as_str).ok_or("legacy export: missing old script")?;
            let new_script=b.get("script").and_then(Value::as_str).ok_or("legacy export: missing new script")?;
            let layer=new_base.get("layer").and_then(Value::as_f64).ok_or("legacy export: missing layer")?;
            rig_core::instances::validate_literal_layer_scripts(old_script,new_script,layer).map_err(|_|"legacy export: unsupported script edit")?;
        } else if old_base.get("layer")!=new_base.get("layer") {return Err("legacy export: layer script not updated".into());}
    }
    let mut payload=draft.raw().clone();
    if format==CopyFormat::NativeExperimental {
        payload["version"]=NATIVE_COPY_VERSION.into();payload[MARKER_KEY]=serde_json::json!({"kind":NATIVE_COPY_MARKER,"sourceFormat":native_source_format.expect("native schema validated")});
    }
    let bytes=serde_json::to_vec(&payload).map_err(|_|"copy: JSON serialization failed")?;
    // Validate size, project structure and numeric round trip. If conversion
    // loses any bit or unknown field, refuse instead of producing a copy.
    let roundtrip=crate::project_inspect::inspect_reader(bytes.as_slice()).map_err(|_|"legacy export: serialized project invalid or too large")?;
    if roundtrip.raw()!=&payload{return Err("copy: JSON round trip changed project data".into());}
    if format==CopyFormat::NativeExperimental {
        validate_native_discriminator(roundtrip.raw())?;
        crate::project_motion::ProjectMotion::with_physics(&roundtrip).map_err(|error|format!("native copy: cannot reload binding: {error}"))?;
    }
    Ok(PreparedDraftCopy{original:original.raw().clone(),checkpoint:draft.checkpoint(),revision,bytes,format})
}

#[cfg(test)] mod tests {
 use super::*;use crate::project_properties::{Draft,Field,BindingField};
 fn fixture()->(Inspection,Draft){
    let raw=serde_json::json!({"version":9,"canvas":{"width":1000,"height":600},"future":{"nested":[1,"keep"]},"objects":[{"id":"a","script":"x = 0\nlayer = 0","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"image":"asset:keep","extra":{"x":7}},{"id":"other","script":"v = 2","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0}}]});
    (crate::project_inspect::inspect_value(raw.clone()).unwrap(),Draft::new(&raw).unwrap())
 }
 #[test] fn prepares_only_an_isolated_exact_candidate_and_guards_history(){
    let (original,mut draft)=fixture();draft.set("a",Field::X,12.).unwrap();draft.set("a",Field::Layer,3.).unwrap();draft.set_binding("a",BindingField::Y,"mouse.x").unwrap();
    let candidate=prepare(&original,&draft,9).unwrap();assert!(candidate.is_current(&original,&draft,9));assert!(!candidate.is_current(&original,&draft,10));
    let inventory=candidate.asset_inventory(None).unwrap();assert_eq!(inventory.missing_ids,["keep"]);
    let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"keep","file":"keep.png","name":"keep","mime":"image/png","size":3}]})).unwrap();
    let bundle=candidate.indexed_asset_bundle(&index,&[("keep.png",b"png")]).unwrap();assert_eq!(bundle.index(),&index);assert_eq!(bundle.files()[0].1,b"png");
    assert!(candidate.indexed_asset_bundle(&index,&[]).is_err());
    let decoded:Value=serde_json::from_slice(candidate.bytes()).unwrap();assert_eq!(decoded,*draft.raw());assert_eq!(decoded["objects"][0]["image"],"asset:keep");assert_eq!(decoded["future"],original.raw()["future"]);assert_eq!(original.raw()["objects"][0]["base"]["x"],0);
    draft.undo().unwrap();draft.redo().unwrap();assert_eq!(decoded,*draft.raw());assert!(!candidate.is_current(&original,&draft,9));
 }
 #[test] fn rejects_native_only_bindings_and_unrelated_changes_without_mutation(){
    let (original,draft)=fixture();for source in ["mouse.x*200","0000s_0002.value","other.v"] {
        let mut changed=draft.clone();changed.set_binding("a",BindingField::X,source).unwrap();let before=changed.raw().clone();assert!(prepare(&original,&changed,1).is_err(),"{source}");assert_eq!(changed.raw(),&before);assert_eq!(draft.raw(),original.raw());
    }
    let mut raw=draft.raw().clone();raw["future"]["nested"][0]=9.into();assert!(prepare(&original,&Draft::new(&raw).unwrap(),1).is_err());
    let mut raw=draft.raw().clone();raw["objects"][0]["image"]="asset:other".into();assert!(prepare(&original,&Draft::new(&raw).unwrap(),1).is_err());
    let mut raw=draft.raw().clone();raw["objects"].as_array_mut().unwrap().swap(0,1);assert!(prepare(&original,&Draft::new(&raw).unwrap(),1).is_err());
    assert!(prepare(&original,&draft,0).is_err());
 }
 #[test] fn refuses_legacy_normalization_of_zero_bound_multiplicative_bases(){
    for field in ["sizeX","sizeY","opacity"] {
        let (original,draft)=fixture();let mut raw=draft.raw().clone();raw["objects"][0]["base"][field]=0.into();raw["objects"][0]["baseBindings"]=serde_json::json!({(field):"mouse.x"});
        // Use the same source and draft to isolate legacy load normalization.
        let original_zero=crate::project_inspect::inspect_value(raw.clone()).unwrap();let zero=Draft::new(&raw).unwrap();
        assert!(prepare(&original_zero,&zero,1).is_err(),"{field}");assert_eq!(original.raw(),draft.raw());
    }
 }
 #[test] fn native_formula_copy_reloads_live_and_can_be_edited_again(){
    use std::rc::Rc;
    let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="target".into();sprite["parentId"]=Value::Null;sprite["base"]["x"]=0.into();sprite["script"]="x = 0\ny = 0".into();
    raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);raw["untouchedFuture"]=serde_json::json!({"data":[1,2,3]});
    let original=crate::project_inspect::inspect_value(raw.clone()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut baseline=crate::project_playback::ProjectPlayback::new(scene,original.clone()).unwrap();let initial=baseline.prepare(0.,Default::default()).unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set_binding("target",BindingField::X,"manual.value*200 + 3").unwrap();assert!(prepare(&original,&draft,1).is_err());let candidate=prepare_native(&original,&draft,1).unwrap();assert_eq!(candidate.format(),CopyFormat::NativeExperimental);assert!(candidate.is_current(&original,&draft,1));
    let reloaded=crate::project_inspect::inspect_reader(candidate.bytes()).unwrap();assert_eq!(reloaded.raw()["version"],NATIVE_COPY_VERSION);assert_eq!(reloaded.raw()[MARKER_KEY],serde_json::json!({"kind":NATIVE_COPY_MARKER,"sourceFormat":9}));assert_eq!(reloaded.raw()["untouchedFuture"],raw["untouchedFuture"]);assert_eq!(reloaded.raw()["objects"][0]["baseBindings"]["x"],"manual.value*200 + 3");
    let scene=Rc::new(crate::static_project::from_inspection(&reloaded).unwrap());let mut playback=crate::project_playback::ProjectPlayback::new(scene,reloaded.clone()).unwrap();playback.set_manual("manual",0.5).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();assert!((frame.points[0].x-initial.points[0].x-103.).abs()<1e-4);
    let mut again=Draft::new(reloaded.raw()).unwrap();again.set_binding("target",BindingField::Y,"manual.value*2").unwrap();let next=prepare_native(&reloaded,&again,2).unwrap();let decoded:Value=serde_json::from_slice(next.bytes()).unwrap();assert_eq!(decoded["objects"][0]["baseBindings"]["x"],"manual.value*200 + 3");assert_eq!(decoded["objects"][0]["baseBindings"]["y"],"manual.value*2");assert_eq!(original.raw(),&raw);
 }
 #[test] fn native_copy_rejects_bad_markers_unknown_sources_and_unrelated_data(){
    let (original,draft)=fixture();let mut collision=draft.raw().clone();collision[MARKER_KEY]="future user data".into();let inspected=crate::project_inspect::inspect_value(collision.clone()).unwrap();assert!(prepare_native(&inspected,&Draft::new(&collision).unwrap(),1).is_err());
    let mut invalid=draft.raw().clone();invalid["version"]=NATIVE_COPY_VERSION.into();invalid[MARKER_KEY]="different".into();let inspected=crate::project_inspect::inspect_value(invalid.clone()).unwrap();assert!(prepare_native(&inspected,&Draft::new(&invalid).unwrap(),1).is_err());assert!(crate::project_motion::ProjectMotion::with_physics(&inspected).is_err());
    let mut missing=draft.clone();missing.set_binding("a",BindingField::X,"missing.value*2").unwrap();assert!(prepare_native(&original,&missing,1).is_err());
    let mut changed=draft.raw().clone();changed["future"]["nested"][0]=9.into();assert!(prepare_native(&original,&Draft::new(&changed).unwrap(),1).is_err());assert_eq!(original.raw(),draft.raw());
 }
 #[test] fn synthetic_candidates_match_actual_webview_reference(){
    let fixture:Value=serde_json::from_str(include_str!("../tests/fixtures/copy_webview_reference.json")).unwrap();
    assert_eq!(fixture["formats"],serde_json::json!([2,3,4,5,6,7,8,9,10]));
    for case in fixture["cases"].as_array().unwrap(){
        let name=case["name"].as_str().unwrap();let original=crate::project_inspect::inspect_value(case["original"].clone()).unwrap();let draft=Draft::new(&case["candidate"]).unwrap();
        let prepared=prepare(&original,&draft,42);assert_eq!(prepared.is_ok(),case["accepted"].as_bool().unwrap(),"{name}");
        if let Ok(prepared)=prepared {let copy:Value=serde_json::from_slice(prepared.bytes()).unwrap();assert_eq!(copy,case["candidate"],"{name}");assert!(prepared.is_current(&original,&draft,42));}
    }
 }
 #[test] fn refuses_unreadable_versions_and_missing_canvas(){
    let (_,draft)=fixture();
    for version in [0,1,11,999] {let mut raw=draft.raw().clone();raw["version"]=version.into();let original=crate::project_inspect::inspect_value(raw.clone()).unwrap();assert!(prepare(&original,&Draft::new(&raw).unwrap(),1).is_err());}
    let mut raw=draft.raw().clone();raw.as_object_mut().unwrap().remove("canvas");let original=crate::project_inspect::inspect_value(raw.clone()).unwrap();assert!(prepare(&original,&Draft::new(&raw).unwrap(),1).is_err());
 }
 #[test] fn accepts_old_object_parameter_but_not_unknown_binding_fields(){
    let (original,draft)=fixture();let mut candidate=draft.clone();candidate.set_binding("a",BindingField::X,"other.x").unwrap();assert!(prepare(&original,&candidate,2).is_ok());
    let mut raw=draft.raw().clone();raw["objects"][0]["baseBindings"]=serde_json::json!({"futureField":"mouse.x"});assert!(prepare(&original,&Draft::new(&raw).unwrap(),2).is_err());
 }
}
