//! In-memory preflight for a *possible* legacy-compatible project copy.
//! This module never opens, creates, renames, or writes files. Passing its
//! checks is necessary, not sufficient, for an eventual save: asset sidecars,
//! original-file identity, atomic writes, overwrite policy and the legacy
//! application's complete load/save behavior still need separate validation.
use crate::{project_inspect::Inspection,project_properties::{Draft,DraftCheckpoint}};
use serde_json::{Map,Value};

pub struct PreparedDraftCopy {
    original:Value,
    checkpoint:DraftCheckpoint,
    revision:u64,
    bytes:Vec<u8>,
}
impl PreparedDraftCopy {
    /// Bytes are an isolated candidate, not permission to write them to disk.
    pub fn bytes(&self)->&[u8]{&self.bytes}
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
    if revision==0{return Err("legacy export: invalid revision".into());}
    let old=original.raw().as_object().ok_or("legacy export: invalid source")?;
    let new=draft.raw().as_object().ok_or("legacy export: invalid draft")?;
    // Keep in sync with PRESET_FORMATS_READABLE; a reference test checks the
    // actual WebView list. Never prepare an unknown future format as a copy.
    if !new.get("version").and_then(Value::as_u64).is_some_and(|v|(2..=10).contains(&v)) {return Err("legacy export: unsupported project version".into());}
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
        check_binding_map(b.get("baseBindings"),after)?;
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
    let bytes=serde_json::to_vec(draft.raw()).map_err(|_|"legacy export: JSON serialization failed")?;
    // Validate size, project structure and numeric round trip. If conversion
    // loses any bit or unknown field, refuse instead of producing a copy.
    let roundtrip=crate::project_inspect::inspect_reader(bytes.as_slice()).map_err(|_|"legacy export: serialized project invalid or too large")?;
    if roundtrip.raw()!=draft.raw(){return Err("legacy export: JSON round trip changed project data".into());}
    Ok(PreparedDraftCopy{original:original.raw().clone(),checkpoint:draft.checkpoint(),revision,bytes})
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
