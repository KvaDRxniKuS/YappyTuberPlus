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
