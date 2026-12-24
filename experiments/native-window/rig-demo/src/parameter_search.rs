//! Isolated search over caller-provided parameter groups. This is not a module
//! catalog or UI and does not imply that an offered source can be staged.
//! Ordering/deduplication follow the WebView parameterSearch for bounded input.
use std::collections::HashSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Category {Modules,Locals,Globals}
#[derive(Clone,Debug,PartialEq,Eq)] pub struct Item {pub name:String,pub note:Option<String>}
#[derive(Clone,Debug)] pub struct Group {pub title:String,pub category:Option<Category>,pub items:Vec<Item>}
impl Group {
    fn category(&self)->Category {self.category.unwrap_or_else(||if self.title.contains("локаль")||self.title.contains("свои"){Category::Locals}else if self.title.contains("глобаль"){Category::Globals}else{Category::Modules})}
}
// ECMAScript String.trim whitespace (not all Rust Unicode whitespace).
pub(crate) fn js_space(c:char)->bool {matches!(c,'\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')}
fn find(hay:&[u16],needle:&[u16],start:usize)->Option<usize>{if needle.is_empty(){return Some(start.min(hay.len()));}if needle.len()>hay.len(){return None;} (start..=hay.len().saturating_sub(needle.len())).find(|&i|hay[i..].starts_with(needle))}
/// UTF-16 positions and stable sorting mirror JS string indexing. Rust/JS
/// Unicode case mappings may differ across runtime versions; this is not a
/// guarantee for every locale or future Unicode version.
pub fn score(text:&str,query:&str)->Option<f64>{
    let s=text.to_lowercase();let q=query.trim_matches(js_space).to_lowercase();if q.is_empty(){return Some(0.);}
    let hay:Vec<u16>=s.encode_utf16().collect();let needle:Vec<u16>=q.encode_utf16().collect();
    if let Some(i)=find(&hay,&needle,0){return Some(i as f64*0.01);}
    let mut at:isize=-1;let mut gaps=0usize;
    for ch in q.chars(){let mut buf=[0u16;2];let piece=ch.encode_utf16(&mut buf);let next=find(&hay,piece,(at+1) as usize)?;gaps+=next-(at+1) as usize;at=next as isize;}
    Some(10.+gaps as f64*0.1+hay.len() as f64*0.001)
}
/// Stable results; deduplicate by name *after* category filtering and before
/// scoring, just as the original. No implicit catalog or project mutation.
pub fn search<'a>(groups:&'a [Group],query:&str,category:Option<Category>)->Result<Vec<&'a Item>,&'static str>{
    if query.len()>512||groups.len()>1024{return Err("parameter search limit");}
    let mut seen=HashSet::new();let mut matches=Vec::new();let mut count=0usize;
    for group in groups {if category.is_some_and(|c|c!=group.category()){continue;}
        for item in &group.items {count+=1;if count>10000||item.name.len()>4096||item.note.as_ref().is_some_and(|n|n.len()>4096){return Err("parameter search limit");}
            if !seen.insert(item.name.as_str()){continue;}
            let name=score(&item.name,query);let note=item.note.as_deref().filter(|s|!s.is_empty()).and_then(|s|score(s,query)).map(|v|v+1.);
            let result=match (name,note){(Some(a),Some(b))=>Some(a.min(b)),(Some(a),None)=>Some(a),(None,Some(b))=>Some(b),(None,None)=>None};
            if let Some(value)=result {matches.push((item,value));}
        }
    }
    matches.sort_by(|a,b|a.1.total_cmp(&b.1));Ok(matches.into_iter().map(|(item,_)|item).collect())
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn matches_webview_reference_search(){
    let fixture:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/parameter_search_reference.json")).unwrap();
    let category=|v:&str|match v {"modules"=>Some(Category::Modules),"locals"=>Some(Category::Locals),"globals"=>Some(Category::Globals),"all"=>None,_=>panic!("invalid category")};
    let groups:Vec<_>=fixture["groups"].as_array().unwrap().iter().map(|g|Group{title:g["title"].as_str().unwrap().into(),category:g.get("category").and_then(|x|x.as_str()).and_then(category),items:g["items"].as_array().unwrap().iter().map(|i|Item{name:i["name"].as_str().unwrap().into(),note:i.get("note").and_then(|n|n.as_str()).map(str::to_owned)}).collect()}).collect();
    for case in fixture["cases"].as_array().unwrap() {let query=case["query"].as_str().unwrap();let cat=category(case["category"].as_str().unwrap());let actual=search(&groups,query,cat).unwrap().iter().map(|i|i.name.as_str()).collect::<Vec<_>>();let expected=case["names"].as_array().unwrap().iter().map(|v|v.as_str().unwrap()).collect::<Vec<_>>();assert_eq!(actual,expected,"query={query:?}, category={cat:?}");}
 }
 #[test] fn bounded_and_stable_with_duplicate_names(){
    let group=|title:&str,category,items:Vec<Item>|Group{title:title.into(),category,items};let item=|name:&str,note:&str|Item{name:name.into(),note:Some(note.into())};
    let g=vec![group("входы",None,vec![item("a.x","none"),item("b.x","match")]),group("локальные",None,vec![item("a.x","match"),item("c.x","match")])];
    assert_eq!(search(&g,"match",None).unwrap().iter().map(|x|x.name.as_str()).collect::<Vec<_>>(),["b.x","c.x"]);
    assert_eq!(search(&g,"match",Some(Category::Locals)).unwrap().iter().map(|x|x.name.as_str()).collect::<Vec<_>>(),["a.x","c.x"]);
    assert!(search(&g,&"x".repeat(513),None).is_err());assert_eq!(score("a😀b","😀b"),Some(0.01));
 }
}
