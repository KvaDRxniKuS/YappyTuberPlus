//! Read-only object hierarchy and shape-mask relationships for the native UI.
//! This is a model for a future tree, not an editor or a project serializer.
use crate::{project_inspect::Inspection,static_project::StaticProject};
use serde_json::Value;
use std::collections::{HashMap,HashSet};

#[derive(Debug,PartialEq,Eq)]
pub struct ObjectNode {
    pub id:String,pub name:String,pub kind:String,pub parent:Option<usize>,pub missing_parent:Option<String>,
    pub enabled:bool,pub base_visible:bool,pub draw_index:Option<usize>,
    pub mask_source:Option<usize>,pub missing_mask:Option<String>,pub mask_users:Vec<usize>,
}
#[derive(Debug,PartialEq,Eq)] pub struct TreeRow {pub node:usize,pub depth:usize,pub has_children:bool}
pub struct ObjectTree {nodes:Vec<ObjectNode>,children:Vec<Vec<usize>>,roots:Vec<usize>}
impl ObjectTree {
    pub fn compile(inspection:&Inspection,scene:&StaticProject)->Result<Self,String> {Self::from_raw(inspection.raw(),&scene.draw_ids)}
    fn from_raw(raw:&Value,draw_ids:&[String])->Result<Self,String> {
        let objects=raw.get("objects").and_then(Value::as_array).ok_or("tree: missing objects")?;
        if objects.len()>1_000_000{return Err("tree: object count exceeds preparation budget".into());}
        let mut by_id=HashMap::with_capacity(objects.len());
        for (i,o) in objects.iter().enumerate(){let id=o.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("tree: invalid object id")?;if by_id.insert(id,i).is_some(){return Err("tree: duplicate object id".into());}}
        let mut draws=HashMap::with_capacity(draw_ids.len());
        for (i,id) in draw_ids.iter().enumerate(){if !by_id.contains_key(id.as_str())||draws.insert(id.as_str(),i).is_some(){return Err("tree: invalid draw mapping".into());}}
        let mut nodes=Vec::with_capacity(objects.len());let mut children=vec![Vec::new();objects.len()];let mut roots=Vec::new();
        for (i,o) in objects.iter().enumerate(){
            let id=o["id"].as_str().unwrap();let kind=o.get("kind").and_then(Value::as_str).ok_or("tree: invalid object kind")?;
            let parent_id=match o.get("parentId"){None|Some(Value::Null)=>None,Some(v)=>Some(v.as_str().filter(|s|!s.is_empty()).ok_or("tree: invalid parent id")?)};
            let parent=parent_id.and_then(|id|by_id.get(id).copied());
            if let Some(parent)=parent{children[parent].push(i);}else if parent_id.is_none(){roots.push(i);}
            let mask_id=o.get("mask").filter(|m|m.get("kind").and_then(Value::as_str)==Some("shape")).and_then(|m|m.get("shapeId")).and_then(Value::as_str).filter(|s|!s.is_empty());
            let mask_source=mask_id.and_then(|id|by_id.get(id).copied()).filter(|&index|objects[index]["kind"]=="shape");
            let enabled=o.get("enabled").and_then(Value::as_bool).ok_or("tree: invalid enabled flag")?;
            let visible=o.get("base").and_then(|b|b.get("visible")).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("tree: invalid base visibility")?;
            nodes.push(ObjectNode{id:id.to_owned(),name:o.get("name").and_then(Value::as_str).filter(|s|!s.is_empty()).unwrap_or(id).chars().filter(|c|!c.is_control()).take(200).collect(),kind:kind.to_owned(),parent,
                missing_parent:parent_id.filter(|_|parent.is_none()).map(str::to_owned),enabled,base_visible:visible!=0.,draw_index:draws.get(id).copied(),
                mask_source,missing_mask:mask_id.filter(|_|mask_source.is_none()).map(str::to_owned),mask_users:Vec::new()});
        }
        for i in 0..nodes.len(){if let Some(source)=nodes[i].mask_source{nodes[source].mask_users.push(i);}}
        Ok(Self{nodes,children,roots})
    }
    pub fn nodes(&self)->&[ObjectNode] {&self.nodes}
    /// Descendants in source order, with cycles guarded and bounded work.
    pub fn descendants(&self,node:usize)->Option<Vec<usize>> {
        if node>=self.nodes.len() || self.nodes.len()>10_000{return None;}
        let mut seen=vec![false;self.nodes.len()];seen[node]=true;let mut stack=self.children[node].clone();let mut result=Vec::new();
        while let Some(i)=stack.pop(){if seen[i]{continue;}seen[i]=true;result.push(i);stack.extend(self.children[i].iter().copied());}Some(result)
    }
    /// Same source-order traversal as treeRows in the existing UI; collapse
    /// hides entire subtrees, and disconnected/cyclic objects remain listed.
    pub fn rows(&self,collapsed:&HashSet<String>)->Vec<TreeRow> {
        let mut visited=vec![false;self.nodes.len()];let mut rows=Vec::with_capacity(self.nodes.len());let mut stack=Vec::new();
        for &root in self.roots.iter().rev(){stack.push((root,0usize,true));}
        while let Some((i,depth,show))=stack.pop(){
            if visited[i]{continue;}visited[i]=true;
            if show{rows.push(TreeRow{node:i,depth,has_children:!self.children[i].is_empty()});}
            let show_children=show && !collapsed.contains(&self.nodes[i].id);
            for &child in self.children[i].iter().rev(){stack.push((child,depth.saturating_add(1),show_children));}
        }
        for (i,seen) in visited.into_iter().enumerate(){if !seen {rows.push(TreeRow{node:i,depth:0,has_children:!self.children[i].is_empty()});}}
        rows
    }
}
#[cfg(test)] mod tests {
 use super::*;
 fn obj(id:&str,kind:&str,parent:Value,enabled:bool,visible:i32)->Value {serde_json::json!({"id":id,"name":id,"kind":kind,"parentId":parent,"enabled":enabled,"base":{"visible":visible}})}
 #[test] fn preserves_hierarchy_order_mask_relations_and_non_drawable_objects(){
    let mut a=obj("masked","sprite",serde_json::json!("group"),true,1);a["mask"]=serde_json::json!({"kind":"shape","shapeId":"mask"});
    let p=serde_json::json!({"objects":[a,obj("group","group",Value::Null,true,1),obj("mask","shape",Value::Null,true,1),obj("disabled","sprite",serde_json::json!("group"),false,0)]});let source=p.clone();
    let t=ObjectTree::from_raw(&p,&["masked".to_owned()]).unwrap();
    let ids=|rows:Vec<TreeRow>|rows.into_iter().map(|r|(t.nodes()[r.node].id.clone(),r.depth)).collect::<Vec<_>>();
    assert_eq!(ids(t.rows(&HashSet::new())),[("group".into(),0),("masked".into(),1),("disabled".into(),1),("mask".into(),0)]);
    assert_eq!(t.nodes()[0].mask_source,Some(2));assert_eq!(t.nodes()[2].mask_users,[0]);assert_eq!(t.nodes()[0].draw_index,Some(0));assert_eq!(t.nodes()[3].draw_index,None);assert!(!t.nodes()[3].enabled && !t.nodes()[3].base_visible);
    assert_eq!(ids(t.rows(&HashSet::from(["group".into()]))),[("group".into(),0),("mask".into(),0)]);assert_eq!(p,source);
 }
 #[test] fn compiles_real_fixture_draw_mapping_without_changing_data(){
    let bytes=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
    let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let before=inspection.raw().clone();let scene=crate::static_project::from_inspection(&inspection).unwrap();let tree=ObjectTree::compile(&inspection,&scene).unwrap();
    assert_eq!(tree.nodes().len(),100);assert_eq!(tree.rows(&HashSet::new()).len(),100);assert!(tree.nodes().iter().all(|n|n.draw_index.is_some()));assert_eq!(inspection.raw(),&before);
 }
 #[test] fn handles_missing_references_cycles_and_bad_draw_mapping(){
    let mut o=obj("orphan","sprite",serde_json::json!("absent"),true,1);o["mask"]=serde_json::json!({"kind":"shape","shapeId":"missing"});
    let p=serde_json::json!({"objects":[o,obj("a","group",serde_json::json!("b"),true,1),obj("b","group",serde_json::json!("a"),true,1)]});
    let t=ObjectTree::from_raw(&p,&[]).unwrap();assert_eq!(t.nodes()[0].missing_parent.as_deref(),Some("absent"));assert_eq!(t.nodes()[0].missing_mask.as_deref(),Some("missing"));assert_eq!(t.rows(&HashSet::new()).len(),3);
    assert!(ObjectTree::from_raw(&p,&["unknown".into()]).is_err());assert!(ObjectTree::from_raw(&p,&["orphan".into(),"orphan".into()]).is_err());
    let mut duplicate=p.clone();duplicate["objects"][1]["id"]="orphan".into();assert!(ObjectTree::from_raw(&duplicate,&[]).is_err());
 }
}
