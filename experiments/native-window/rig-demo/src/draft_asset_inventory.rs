//! Conservative, entirely in-memory inventory for a prospective project copy.
//! This is diagnostic only: it neither reads nor writes files, verifies asset
//! bytes, reserves names, copies a sidecar, or establishes save compatibility.
use std::collections::{BTreeMap,BTreeSet};
use serde_json::Value;

const MAX_INDEX_BYTES:usize=8*1024*1024;
const MAX_ENTRIES:usize=10_000;
const MAX_NODES:usize=1_000_000;
const MAX_ID_BYTES:usize=4096;

#[derive(Debug,PartialEq,Eq)]
pub enum InventoryError { TooLarge, InvalidReference, InvalidIndex, UnsupportedIndexVersion, UnsafeFileName, DuplicateId, DuplicateFileName }
#[derive(Debug,PartialEq,Eq)]
pub struct IndexedAsset {pub id:String,pub file:String,pub size:u64,pub references:usize}
#[derive(Debug,PartialEq,Eq)]
pub struct AssetInventory {
    /// True only if the caller supplied an index; never evidence a file exists.
    pub index_supplied:bool,
    /// Counts every exact `asset:` string in the entire JSON, including unknown
    /// fields. Some may not be live assets; none may be silently discarded.
    pub reference_count:usize,
    pub inline_count:usize,
    pub indexed:Vec<IndexedAsset>,
    pub missing_ids:Vec<String>,
}

/// The index is caller-supplied bytes, not a trusted or stable filesystem
/// snapshot. Indexed-but-unreferenced entries are included with count zero;
/// this report must not be used to decide what to delete or exclude from a copy.
pub fn inventory(project:&Value,index:Option<&[u8]>)->Result<AssetInventory,InventoryError>{
    let mut refs:BTreeMap<&str,usize>=BTreeMap::new();
    let mut stack=vec![project];let(mut nodes,mut reference_count,mut inline_count)=(0usize,0usize,0usize);
    while let Some(value)=stack.pop(){
        nodes+=1;if nodes>MAX_NODES{return Err(InventoryError::TooLarge);}
        match value {
            Value::String(s)=>if let Some(id)=s.strip_prefix("asset:") {
                if id.is_empty()||id.len()>MAX_ID_BYTES||id.chars().any(char::is_control){return Err(InventoryError::InvalidReference);}
                reference_count+=1;*refs.entry(id).or_default()+=1;
                if refs.len()>MAX_ENTRIES{return Err(InventoryError::TooLarge);}
            } else if s.starts_with("data:"){inline_count+=1},
            Value::Array(a)=>{if a.len()>MAX_NODES-nodes || stack.len()>MAX_NODES-nodes-a.len(){return Err(InventoryError::TooLarge);}stack.extend(a);},
            Value::Object(o)=>{if o.len()>MAX_NODES-nodes || stack.len()>MAX_NODES-nodes-o.len(){return Err(InventoryError::TooLarge);}stack.extend(o.values());},
            _=>{},
        }
    }
    let mut indexed=Vec::new();let mut ids=BTreeSet::new();let mut files=BTreeSet::new();
    if let Some(bytes)=index {
        if bytes.len()>MAX_INDEX_BYTES{return Err(InventoryError::TooLarge);}
        let value:Value=serde_json::from_slice(bytes).map_err(|_|InventoryError::InvalidIndex)?;
        if value.get("version").and_then(Value::as_u64)!=Some(1){return Err(InventoryError::UnsupportedIndexVersion);}
        let entries=value.get("assets").and_then(Value::as_array).ok_or(InventoryError::InvalidIndex)?;
        if entries.len()>MAX_ENTRIES{return Err(InventoryError::TooLarge);}
        for entry in entries {
            let id=entry.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()&&s.len()<=MAX_ID_BYTES&&!s.chars().any(char::is_control)).ok_or(InventoryError::InvalidIndex)?;
            let file=entry.get("file").and_then(Value::as_str).ok_or(InventoryError::InvalidIndex)?;
            let size=entry.get("size").and_then(Value::as_u64).ok_or(InventoryError::InvalidIndex)?;
            if !entry.get("name").is_some_and(Value::is_string)||!entry.get("mime").is_some_and(Value::is_string){return Err(InventoryError::InvalidIndex);}
            if !crate::project_inspect::safe_asset_filename(file)||file.len()>255||file.eq_ignore_ascii_case("index.json"){return Err(InventoryError::UnsafeFileName);}
            if !ids.insert(id.to_owned()){return Err(InventoryError::DuplicateId);}
            if !files.insert(file.to_ascii_lowercase()){return Err(InventoryError::DuplicateFileName);}
            indexed.push(IndexedAsset{id:id.into(),file:file.into(),size,references:refs.get(id).copied().unwrap_or(0)});
        }
    }
    indexed.sort_by(|a,b|a.id.cmp(&b.id));
    let missing_ids=refs.keys().filter(|id|!ids.contains(**id)).map(|id|(*id).to_owned()).collect();
    Ok(AssetInventory{index_supplied:index.is_some(),reference_count,inline_count,indexed,missing_ids})
}

#[cfg(test)] mod tests {
 use super::*;
 fn entry(id:&str,file:&str)->Value{serde_json::json!({"id":id,"file":file,"name":"x","mime":"image/png","size":3})}
 fn index(entries:Vec<Value>)->Vec<u8>{serde_json::to_vec(&serde_json::json!({"version":1,"assets":entries})).unwrap()}
 #[test] fn inventories_all_json_and_preserves_unreferenced_entries(){
    let project=serde_json::json!({"objects":[{"image":"asset:a","media":{"src":"asset:a"},"mask":{"file":"asset:b"},"normal":{"src":"data:image/png;base64,AA=="},"material":{"future":{"file":"asset:c"}}}],"future":["asset:outside"]});
    let original=project.clone();let bytes=index(vec![entry("a","A.png"),entry("b","b.png"),entry("unused","other.png")]);
    let got=inventory(&project,Some(&bytes)).unwrap();assert_eq!(got.reference_count,5);assert_eq!(got.inline_count,1);assert!(got.index_supplied);
    assert_eq!(got.missing_ids,["c","outside"]);assert_eq!(got.indexed.len(),3);assert_eq!(got.indexed[0].references,2);assert_eq!(got.indexed[2].references,0);assert_eq!(project,original);
    let missing=inventory(&project,None).unwrap();assert!(!missing.index_supplied);assert_eq!(missing.missing_ids,["a","b","c","outside"]);
    assert_eq!(inventory(&serde_json::json!({"objects":[]}),None).unwrap().reference_count,0);
 }
 #[test] fn rejects_unsafe_or_ambiguous_indexes_and_references(){
    let project=serde_json::json!({"objects":[]});
    for file in ["../x","CON.png","index.json","INDEX.JSON","x/y.png"] {assert_eq!(inventory(&project,Some(&index(vec![entry("a",file)]))),Err(InventoryError::UnsafeFileName));}
    assert_eq!(inventory(&project,Some(&index(vec![entry("a","x.png"),entry("a","y.png")]))),Err(InventoryError::DuplicateId));
    assert_eq!(inventory(&project,Some(&index(vec![entry("a","x.png"),entry("b","X.PNG")]))),Err(InventoryError::DuplicateFileName));
    assert_eq!(inventory(&project,Some(br#"{"version":2,"assets":[]}"#)),Err(InventoryError::UnsupportedIndexVersion));
    assert_eq!(inventory(&project,Some(b"{")),Err(InventoryError::InvalidIndex));
    assert_eq!(inventory(&project,Some(&vec![b' ';MAX_INDEX_BYTES+1])),Err(InventoryError::TooLarge));
    for reference in ["asset:","asset:abc\n"] {assert_eq!(inventory(&serde_json::json!({"x":reference}),None),Err(InventoryError::InvalidReference));}
 }
}

const MAX_BUNDLE_BYTES:usize=256*1024*1024;
/// Owned, isolated bytes of every *indexed* entry, including entries not
/// referenced by the JSON. This cannot represent unindexed sidecar files and
/// does not prove the caller supplied a complete or current filesystem view.
pub struct IndexedAssetBundle {index:Vec<u8>,files:Vec<(String,Vec<u8>)>}
impl IndexedAssetBundle {
    pub fn index(&self)->&[u8]{&self.index}
    pub fn files(&self)->&[(String,Vec<u8>)]{&self.files}
}
#[derive(Debug,PartialEq,Eq)]
pub enum BundleError {Inventory(InventoryError),MissingReferences,DuplicateFile,UnexpectedFile,MissingFile,WrongSize,TooLarge}
/// Snapshot caller-supplied bytes with bounded memory and exact index bytes.
/// No implicit deletion or exclusion of indexed-but-unreferenced assets.
/// It is not an authorisation to write, and cannot detect missing *unindexed*
/// files, symlinks, races, changed content at the same size, or stale inputs.
pub fn bundle(project:&Value,index:&[u8],files:&[(&str,&[u8])])->Result<IndexedAssetBundle,BundleError>{
    let audit=inventory(project,Some(index)).map_err(BundleError::Inventory)?;
    if !audit.missing_ids.is_empty(){return Err(BundleError::MissingReferences);}
    if files.len()>MAX_ENTRIES{return Err(BundleError::TooLarge);}
    let mut provided=BTreeMap::new();let mut total=index.len();
    for &(name,bytes) in files {
        total=total.checked_add(bytes.len()).filter(|n|*n<=MAX_BUNDLE_BYTES).ok_or(BundleError::TooLarge)?;
        if provided.insert(name,bytes).is_some(){return Err(BundleError::DuplicateFile);}
    }
    let expected:BTreeSet<&str>=audit.indexed.iter().map(|entry|entry.file.as_str()).collect();
    if provided.keys().any(|name|!expected.contains(name)){return Err(BundleError::UnexpectedFile);}
    let mut copied=Vec::with_capacity(audit.indexed.len());
    for entry in &audit.indexed {
        let bytes=provided.get(entry.file.as_str()).ok_or(BundleError::MissingFile)?;
        if u64::try_from(bytes.len()).ok()!=Some(entry.size){return Err(BundleError::WrongSize);}
        copied.push((entry.file.clone(),bytes.to_vec()));
    }
    Ok(IndexedAssetBundle{index:index.to_vec(),files:copied})
}

/// Consume already-owned snapshots instead of duplicating potentially large
/// sidecars. Same complete-index and size checks as `bundle`; no filesystem IO.
pub(crate) fn bundle_owned(project:&Value,index:Vec<u8>,files:Vec<(String,Vec<u8>)>)->Result<IndexedAssetBundle,BundleError>{
    let audit=inventory(project,Some(&index)).map_err(BundleError::Inventory)?;
    if !audit.missing_ids.is_empty(){return Err(BundleError::MissingReferences);}
    if files.len()>MAX_ENTRIES{return Err(BundleError::TooLarge);}
    let mut provided=BTreeMap::new();let mut total=index.len();
    for (name,bytes) in files {
        total=total.checked_add(bytes.len()).filter(|n|*n<=MAX_BUNDLE_BYTES).ok_or(BundleError::TooLarge)?;
        if provided.insert(name,bytes).is_some(){return Err(BundleError::DuplicateFile);}
    }
    let expected:BTreeSet<&str>=audit.indexed.iter().map(|entry|entry.file.as_str()).collect();
    if provided.keys().any(|name|!expected.contains(name.as_str())){return Err(BundleError::UnexpectedFile);}
    let mut accepted=Vec::with_capacity(audit.indexed.len());
    for entry in &audit.indexed {
        let bytes=provided.remove(&entry.file).ok_or(BundleError::MissingFile)?;
        if u64::try_from(bytes.len()).ok()!=Some(entry.size){return Err(BundleError::WrongSize);}
        accepted.push((entry.file.clone(),bytes));
    }
    Ok(IndexedAssetBundle{index,files:accepted})
}

#[cfg(test)] mod bundle_tests {
 use super::*;
 fn index()->Vec<u8>{serde_json::to_vec(&serde_json::json!({"version":1,"future":{"keep":true},"assets":[{"id":"used","file":"a.png","name":"a","mime":"image/png","size":3},{"id":"unused","file":"b.png","name":"b","mime":"image/png","size":2}]})).unwrap()}
 #[test] fn owns_every_indexed_file_and_exact_index_without_touching_inputs(){
    let project=serde_json::json!({"objects":[{"image":"asset:used"}]});let mut index=index();let original=index.clone();let(mut a,mut b)=(b"abc".to_vec(),b"de".to_vec());
    let result=bundle(&project,&index,&[("a.png",&a),("b.png",&b)]).unwrap();index[0]=b' ';a[0]=0;b[0]=0;
    assert_eq!(result.index(),original);assert_eq!(result.files(),&[("b.png".into(),b"de".to_vec()),("a.png".into(),b"abc".to_vec())]);
 }
 #[test] fn consumed_bundle_matches_borrowed_and_rejects_invalid_data(){
    let project=serde_json::json!({"objects":[{"image":"asset:used"}]});let index=index();
    let bytes_a=b"abc".to_vec();let bytes_b=b"de".to_vec();let a_ptr=bytes_a.as_ptr();let b_ptr=bytes_b.as_ptr();
    let owned=bundle_owned(&project,index.clone(),vec![("a.png".into(),bytes_a),("b.png".into(),bytes_b)]).unwrap();
    let borrowed=bundle(&project,&index,&[("a.png",b"abc"),("b.png",b"de")]).unwrap();assert_eq!(owned.index(),borrowed.index());assert_eq!(owned.files(),borrowed.files());
    assert_eq!(owned.files()[0].1.as_ptr(),b_ptr);assert_eq!(owned.files()[1].1.as_ptr(),a_ptr);
    assert!(matches!(bundle_owned(&project,index.clone(),vec![("a.png".into(),b"abc".to_vec())]),Err(BundleError::MissingFile)));
    assert!(matches!(bundle_owned(&project,index.clone(),vec![("a.png".into(),b"abc".to_vec()),("a.png".into(),b"abc".to_vec())]),Err(BundleError::DuplicateFile)));
    assert!(matches!(bundle_owned(&project,index.clone(),vec![("a.png".into(),b"ab".to_vec()),("b.png".into(),b"de".to_vec())]),Err(BundleError::WrongSize)));
    assert!(matches!(bundle_owned(&project,index,vec![("other".into(),b"abc".to_vec())]),Err(BundleError::UnexpectedFile)));
 }
 #[test] fn fails_closed_for_missing_mismatched_duplicate_or_extra_files(){
    let project=serde_json::json!({"objects":[{"image":"asset:used"}]});let index=index();
    assert!(matches!(bundle(&project,&index,&[("a.png",b"abc")]),Err(BundleError::MissingFile)));
    assert!(matches!(bundle(&project,&index,&[("a.png",b"ab"),("b.png",b"de")]),Err(BundleError::WrongSize)));
    assert!(matches!(bundle(&project,&index,&[("a.png",b"abc"),("a.png",b"abc"),("b.png",b"de")]),Err(BundleError::DuplicateFile)));
    assert!(matches!(bundle(&project,&index,&[("A.png",b"abc"),("b.png",b"de")]),Err(BundleError::UnexpectedFile)));
    let missing=serde_json::json!({"objects":[{"image":"asset:missing"}]});assert!(matches!(bundle(&missing,&index,&[("a.png",b"abc"),("b.png",b"de")]),Err(BundleError::MissingReferences)));
 }
}
