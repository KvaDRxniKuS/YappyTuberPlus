//! Temporary, shared preview-only visibility overrides. Never edits the project
//! or changes rig inputs. A visible override merely removes our hiding; it does
//! not force an object that the project/animation hides to become visible.
use crate::{fixture_preview::Point,project_inspect::Inspection,static_project::StaticProject};
use std::collections::{HashMap,HashSet};
use crate::object_tree::{ObjectTree,TreeRow};
struct TreeState {tree:ObjectTree,rows:Vec<TreeRow>,collapsed:HashSet<String>,selected_node:Option<usize>,draw_nodes:Vec<usize>}
impl TreeState {
    fn refresh(&mut self){self.rows=self.tree.rows(&self.collapsed);}
    fn select_draw(&mut self,index:usize) {
        let Some(&node)=self.draw_nodes.get(index) else{return;};self.selected_node=Some(node);
        let mut current=self.tree.nodes()[node].parent;
        for _ in 0..self.tree.nodes().len() {let Some(i)=current else{break;};self.collapsed.remove(&self.tree.nodes()[i].id);current=self.tree.nodes()[i].parent;}
        self.refresh();
    }
}
pub struct PreviewVisibility { labels:Vec<String>, hidden:Vec<bool>, selected:Option<usize>, tree:Option<TreeState>, rows_revision:u64 }
impl PreviewVisibility {
    pub fn new(scene:&StaticProject,inspection:&Inspection)->Result<Self,String> {
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        let names:HashMap<&str,&str>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o["name"].as_str().filter(|s|!s.is_empty()).unwrap_or(id)))).collect();
        let labels=scene.draw_ids.iter().map(|id|names.get(id.as_str()).copied().unwrap_or(id).chars().filter(|c|!c.is_control()).take(100).collect()).collect();
        // Tree metadata is optional: if it is noncanonical, retain the already
        // supported flat sprite preview instead of stopping animation.
        let tree=ObjectTree::compile(inspection,scene).ok().and_then(|tree|{
            let mut draw_nodes=vec![usize::MAX;scene.draws.len()];
            for (node,entry) in tree.nodes().iter().enumerate(){if let Some(draw)=entry.draw_index {*draw_nodes.get_mut(draw)?=node;}}
            if draw_nodes.contains(&usize::MAX){return None;}
            let collapsed=HashSet::new();let rows=tree.rows(&collapsed);Some(TreeState{tree,rows,collapsed,selected_node:None,draw_nodes})
        });
        Ok(Self{labels,hidden:vec![false;scene.draws.len()],selected:None,tree,rows_revision:0})
    }
    /// Rebuild transient visibility against a staged scene whose draw order
    /// may have changed. Every sprite, selection and collapsed tree node is
    /// mapped by stable ID; no live state is modified. Reject mismatched layouts
    /// instead of accidentally transferring a hide/selection to another item.
    pub fn remap(&self,source:&StaticProject,target:&StaticProject,inspection:&Inspection)->Result<Self,String>{
        if source.draw_ids.len()!=source.draws.len() || source.draws.len()!=self.hidden.len() || self.labels.len()!=self.hidden.len() || target.draw_ids.len()!=target.draws.len() || target.draws.len()!=source.draws.len(){return Err("preview visibility layout mismatch".into());}
        let mut source_indices=HashMap::new();for (i,id) in source.draw_ids.iter().enumerate(){if source_indices.insert(id.as_str(),i).is_some(){return Err("duplicate source draw ID".into());}}
        let mut target_indices=HashMap::new();for (i,id) in target.draw_ids.iter().enumerate(){if target_indices.insert(id.as_str(),i).is_some() || !source_indices.contains_key(id.as_str()){return Err("draft draw IDs changed".into());}}
        let mut next=Self::new(target,inspection)?;
        for (i,id) in target.draw_ids.iter().enumerate(){next.hidden[i]=self.hidden[source_indices[id.as_str()]];}
        next.selected=match self.selected {Some(i)=>{let id=source.draw_ids.get(i).ok_or("invalid selected draw")?;Some(*target_indices.get(id.as_str()).ok_or("selected draw missing")?)},None=>None};
        match (&self.tree,&mut next.tree) {
            (Some(old),Some(new))=>{
                let by_id:HashMap<&str,usize>=new.tree.nodes().iter().enumerate().map(|(i,n)|(n.id.as_str(),i)).collect();
                for id in &old.collapsed {if !by_id.contains_key(id.as_str()){return Err("collapsed tree node missing".into());}}
                new.collapsed=old.collapsed.clone();
                new.selected_node=match old.selected_node {Some(i)=>{let id=&old.tree.nodes().get(i).ok_or("invalid selected tree node")?.id;Some(*by_id.get(id.as_str()).ok_or("selected tree node missing")?)},None=>None};
                new.refresh();
            },
            (None,None)=>{},_=>return Err("preview tree layout changed".into()),
        }
        next.rows_revision=if source.draw_ids==target.draw_ids {self.rows_revision}else{self.rows_revision.wrapping_add(1)};
        Ok(next)
    }
    pub fn select(&mut self,backward:bool) {
        let n=self.labels.len();if n==0{return;}
        let index=match self.selected {None=>if backward {n-1}else{0},Some(i)=>if backward {(i+n-1)%n}else{(i+1)%n}};self.select_index(index);
    }
    pub fn selected_index(&self)->Option<usize> {self.selected}
    pub fn len(&self)->usize {self.labels.len()}
    pub fn item(&self,i:usize)->Option<(&str,bool,bool)> {Some((self.labels.get(i)?,*self.hidden.get(i)?,self.selected==Some(i)))}
    pub fn select_index(&mut self,i:usize)->bool {if i>=self.labels.len(){return false;}self.selected=Some(i);if let Some(t)=&mut self.tree {t.select_draw(i);self.rows_revision=self.rows_revision.wrapping_add(1);}true}
    /// Restore a single history selection by ID without opening collapsed tree
    /// nodes or changing preview visibility. As in WebView's history snapshot,
    /// selection and tree expansion are separate. Invalid IDs fail before any
    /// mutation; the caller may then abandon the whole staged history change.
    pub fn restore_selection(&mut self,scene:&StaticProject,id:Option<&str>)->Result<(),String>{
        let Some(id)=id else{self.clear_selection();return Ok(());};
        if let Some(t)=&mut self.tree {
            let node=t.tree.nodes().iter().position(|n|n.id==id).ok_or("history selection missing")?;
            self.selected=t.tree.nodes()[node].draw_index;t.selected_node=Some(node);return Ok(());
        }
        let index=scene.draw_ids.iter().position(|v|v==id).ok_or("history selection missing")?;
        if index>=self.hidden.len(){return Err("history selection layout mismatch".into());}
        self.selected=Some(index);Ok(())
    }
    pub fn selected_id<'a>(&'a self,scene:&'a StaticProject)->Option<&'a str> {
        match &self.tree {Some(t)=>Some(t.tree.nodes().get(t.selected_node?)?.id.as_str()),None=>Some(scene.draw_ids.get(self.selected?)?.as_str())}
    }
    pub fn selected_tree(&self)->Option<(&ObjectTree,usize)> {let t=self.tree.as_ref()?;Some((&t.tree,t.selected_node?))}
    pub fn has_tree(&self)->bool {self.tree.is_some()}
    pub fn rows_revision(&self)->u64 {self.rows_revision}
    pub fn row_count(&self)->usize {self.tree.as_ref().map_or(self.labels.len(),|t|t.rows.len())}
    pub fn selected_row(&self)->Option<usize> {match &self.tree {Some(t)=>t.rows.iter().position(|r|Some(r.node)==t.selected_node),None=>self.selected}}
    /// (label, hidden, selected, supports preview toggle, expansion marker).
    pub fn row_item(&self,row:usize)->Option<(String,bool,bool,bool,char)> {
        if let Some(t)=&self.tree {let r=t.rows.get(row)?;let n=t.tree.nodes().get(r.node)?;
            let mut label=String::new();for _ in 0..r.depth.min(12){label.push_str("  ");}
            match n.kind.as_str(){"group"=>label.push_str("[группа] "),"shape"=>label.push_str("[фигура] "),_=>{}}
            label.push_str(&n.name);if !n.enabled {label.push_str(" [отключён]");}else if !n.base_visible {label.push_str(" [скрыт в модели]");}
            if !n.mask_users.is_empty(){label.push_str(&format!(" [маска: {}]",n.mask_users.len()));}
            if let Some(source)=n.mask_source.and_then(|i|t.tree.nodes().get(i)) {label.push_str(" [маска ← ");label.push_str(&source.name);label.push(']');}
            else if let Some(id)=&n.missing_mask {label.push_str(" [нет маски: ");label.extend(id.chars().filter(|c|!c.is_control()).take(100));label.push(']');}
            let enabled=n.draw_index.is_some();let hidden=n.draw_index.and_then(|i|self.hidden.get(i)).copied().unwrap_or(false);
            let expand=if !r.has_children {' '}else if t.collapsed.contains(&n.id) {'>'}else{'v'};
            Some((label,hidden,t.selected_node==Some(r.node),enabled,expand))
        }else {let (label,hidden,selected)=self.item(row)?;Some((label.to_owned(),hidden,selected,true,' '))}
    }
    pub fn select_row(&mut self,row:usize)->bool {
        if let Some(t)=&mut self.tree {let Some(r)=t.rows.get(row) else{return false;};t.selected_node=Some(r.node);self.selected=t.tree.nodes()[r.node].draw_index;true}
        else {self.select_index(row)}
    }
    pub fn toggle_row(&mut self,row:usize)->bool {
        let index=if let Some(t)=&self.tree {t.rows.get(row).and_then(|r|t.tree.nodes()[r.node].draw_index)}else{Some(row)};
        index.is_some_and(|i|self.toggle_index(i))
    }
    /// Expanding/collapsing is a view-only operation shared by the windows.
    pub fn expand_row(&mut self,row:usize)->bool {
        let Some(t)=&mut self.tree else{return self.select_row(row);};let Some(r)=t.rows.get(row) else{return false;};
        if !r.has_children{return self.select_row(row);}
        let id=t.tree.nodes()[r.node].id.clone();if !t.collapsed.remove(&id){t.collapsed.insert(id);}t.refresh();self.rows_revision=self.rows_revision.wrapping_add(1);true
    }
    pub fn toggle_index(&mut self,i:usize)->bool {if let Some(hidden)=self.hidden.get_mut(i) {*hidden=!*hidden;true}else{false}}
    pub fn toggle(&mut self) {if let Some(i)=self.selected {self.toggle_index(i);}}
    pub fn clear_selection(&mut self) {self.selected=None;if let Some(t)=&mut self.tree {t.selected_node=None;}}
    pub fn reset(&mut self) {self.hidden.fill(false);self.clear_selection();}
    /// Canvas-space AABB of current deformed triangles, including a hidden
    /// preview item. This is an editor aid, not an exact silhouette or hit test.
    pub fn selected_bounds(&self,scene:&StaticProject,points:&[Point])->Option<[f32;4]> {
        let d=scene.draws.get(self.selected?)?;let start=d.first as usize;
        let end=start.checked_add(d.count as usize)?;let selected=points.get(start..end)?;
        let first=selected.first()?;let mut bounds=[first.x,first.y,first.x,first.y];
        for p in selected {if !p.x.is_finite() || !p.y.is_finite(){return None;}
            bounds[0]=bounds[0].min(p.x);bounds[1]=bounds[1].min(p.y);bounds[2]=bounds[2].max(p.x);bounds[3]=bounds[3].max(p.y);
        } Some(bounds)
    }
    pub fn status(&self)->Option<String> {
        if let Some(i)=self.selected{return Some(format!("Элемент {}/{}: {} [{}] — F10 далее, Shift+F10 назад, F11 скрыть/вернуть, F12 сброс",i+1,self.labels.len(),self.labels[i],if self.hidden[i]{"скрыт в просмотре"}else{"по модели"}));}
        let t=self.tree.as_ref()?;let node=t.tree.nodes().get(t.selected_node?)?;Some(format!("{}: {} (только просмотр) — F10 следующий спрайт, F12 сброс",node.kind,node.name))
    }
    pub fn apply(&self,scene:&StaticProject,points:&mut [Point])->Result<(),String> {
        if self.hidden.len()!=scene.draws.len(){return Err("preview visibility draw count mismatch".into());}
        // Validate first so malformed geometry cannot leave a partially modified frame.
        for (hidden,draw) in self.hidden.iter().zip(&scene.draws) {if *hidden {
            let end=(draw.first as usize).checked_add(draw.count as usize).ok_or("invalid preview draw")?;
            if end>points.len(){return Err("invalid preview draw".into());}
        }}
        for (hidden,draw) in self.hidden.iter().zip(&scene.draws) {if *hidden {
            for p in &mut points[draw.first as usize..draw.first as usize+draw.count as usize] {p.color[3]=0.;}
        }}
        Ok(())
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn history_selection_restores_hidden_tree_nodes_without_expanding_or_unhiding(){
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["parentId"]="group".into();
        let child_id=child["id"].as_str().unwrap().to_owned();let mut group=child.clone();group["id"]="group".into();group["kind"]="group".into();group["parentId"]=serde_json::Value::Null;group["image"]=serde_json::Value::Null;
        raw["objects"]=serde_json::json!([group,child]);let bytes=serde_json::to_vec(&raw).unwrap();let source=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=crate::static_project::from_inspection(&source).unwrap();
        let mut v=PreviewVisibility::new(&scene,&source).unwrap();assert!(v.has_tree());assert!(v.toggle_index(0));assert!(v.expand_row(0));assert_eq!(v.row_count(),1);
        v.restore_selection(&scene,Some(&child_id)).unwrap();assert_eq!(v.selected_id(&scene),Some(child_id.as_str()));assert_eq!(v.selected_row(),None);assert_eq!(v.row_count(),1);assert!(v.item(0).unwrap().1);
        assert!(v.restore_selection(&scene,Some("missing")).is_err());assert_eq!(v.selected_id(&scene),Some(child_id.as_str()));assert_eq!(v.row_count(),1);
        v.restore_selection(&scene,Some("group")).unwrap();assert_eq!(v.selected_id(&scene),Some("group"));assert_eq!(v.selected_row(),Some(0));assert_eq!(v.selected_index(),None);
        v.restore_selection(&scene,None).unwrap();assert!(v.selected_id(&scene).is_none());assert_eq!(v.row_count(),1);assert!(v.item(0).unwrap().1);
    }
    #[test] fn reorders_overrides_and_selection_by_id_and_rejects_layout_changes(){
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
        a["base"]["layer"]=0.into();b["base"]["layer"]=1.into();a["script"]="layer = 0".into();b["script"]="layer = 1".into();p["objects"]=serde_json::json!([a,b]);
        let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=inspect(&p);
        let source=crate::static_project::from_inspection(&original).unwrap();let a_id=p["objects"][0]["id"].as_str().unwrap();let b_id=p["objects"][1]["id"].as_str().unwrap();
        let mut old=PreviewVisibility::new(&source,&original).unwrap();let ai=source.draw_ids.iter().position(|v|v==a_id).unwrap();let bi=source.draw_ids.iter().position(|v|v==b_id).unwrap();
        assert!(old.select_index(ai));assert!(old.toggle_index(bi));let revision=old.rows_revision();let mut edited=p.clone();edited["objects"][0]["base"]["layer"]=2.into();edited["objects"][0]["script"]="layer = 2".into();let candidate=inspect(&edited);
        let mut target=crate::static_project::from_inspection(&candidate).unwrap();assert_ne!(source.draw_ids,target.draw_ids);
        let mapped=old.remap(&source,&target,&candidate).unwrap();let ai2=target.draw_ids.iter().position(|v|v==a_id).unwrap();let bi2=target.draw_ids.iter().position(|v|v==b_id).unwrap();
        assert_eq!(mapped.selected_index(),Some(ai2));assert_eq!(mapped.selected_id(&target),Some(a_id));assert!(!mapped.item(ai2).unwrap().1);assert!(mapped.item(bi2).unwrap().1);assert_eq!(mapped.rows_revision(),revision.wrapping_add(1));
        assert_eq!(old.selected_id(&source),Some(a_id));assert!(old.item(bi).unwrap().1);target.draw_ids[bi2]=target.draw_ids[ai2].clone();assert!(old.remap(&source,&target,&candidate).is_err());
    }
    #[test] fn temporary_override_hides_only_selected_draw_and_reset_preserves_animation(){
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        p["objects"]=serde_json::json!([p["objects"][0].clone(),p["objects"][1].clone()]);
        let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=crate::static_project::from_inspection(&inspection).unwrap();
        let mut visibility=PreviewVisibility::new(&scene,&inspection).unwrap();assert!(!visibility.select_index(2));assert!(visibility.select_index(0));assert_eq!(visibility.item(0).unwrap().1,false);visibility.toggle();assert!(visibility.item(0).unwrap().1);assert!(visibility.toggle_index(1));assert_eq!(visibility.selected_index(),Some(0));assert!(!visibility.toggle_index(9));visibility.toggle_index(1);
        let original=scene.geometry.triangles.clone();let bounds=visibility.selected_bounds(&scene,&original).unwrap();let mut points=original.clone();visibility.apply(&scene,&mut points).unwrap();assert_eq!(visibility.selected_bounds(&scene,&points),Some(bounds));points[scene.draws[0].first as usize].x=bounds[0]-10.;assert_eq!(visibility.selected_bounds(&scene,&points).unwrap()[0],bounds[0]-10.);
        let a=scene.draws[0];let b=scene.draws[1];assert!(points[a.first as usize..(a.first+a.count) as usize].iter().all(|p|p.color[3]==0.));
        assert_eq!(points[b.first as usize].color[3],original[b.first as usize].color[3]);
        visibility.reset();assert!(visibility.status().is_none());let mut next=original.clone();next[a.first as usize].color[3]=0.;visibility.apply(&scene,&mut next).unwrap();assert_eq!(next[a.first as usize].color[3],0.);
        assert_eq!(serde_json::to_vec(inspection.raw()).unwrap(),bytes);
    }
    #[test] fn tree_selection_expansion_and_visibility_are_independent(){
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a["parentId"]="group".into();b["parentId"]="group".into();
        a["mask"]=serde_json::json!({"kind":"shape","shapeId":"mask"});b["mask"]=serde_json::json!({"kind":"shape","shapeId":"missing"});
        let mut group=a.clone();group["id"]="group".into();group["kind"]="group".into();group["parentId"]=serde_json::Value::Null;group["image"]=serde_json::Value::Null;group.as_object_mut().unwrap().remove("artMesh");group.as_object_mut().unwrap().remove("mask");
        let mut shape=group.clone();shape["id"]="mask".into();shape["kind"]="shape".into();shape["shape"]=serde_json::json!({"draw":false,"items":[]});
        p["objects"]=serde_json::json!([group,a,b,shape]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();
        let mut scene_input=p.clone();scene_input["objects"][1].as_object_mut().unwrap().remove("mask");scene_input["objects"][2].as_object_mut().unwrap().remove("mask");
        let scene_data=crate::project_inspect::inspect_reader(serde_json::to_vec(&scene_input).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&scene_data).unwrap();
        let mut v=PreviewVisibility::new(&scene,&data).unwrap();assert!(v.has_tree());assert_eq!(v.row_count(),4);assert!(v.row_item(0).unwrap().0.contains("[группа]"));assert!(v.row_item(3).unwrap().0.contains("[фигура]"));
        assert!(v.row_item(3).unwrap().0.contains("[маска: 1]"));assert!(v.row_item(1).unwrap().0.contains("[маска ← "));
        assert!(v.row_item(2).unwrap().0.contains("[нет маски: missing]"));
        assert!(v.select_row(3));assert_eq!(v.selected_row(),Some(3));assert_eq!(v.selected_index(),None);assert!(!v.toggle_row(3));assert!(v.toggle_row(1));assert_eq!(v.selected_row(),Some(3));
        let rev=v.rows_revision();assert!(v.expand_row(0));assert!(v.rows_revision()!=rev);assert_eq!(v.row_count(),2);assert_eq!(v.selected_row(),Some(1));
        let id=data.raw()["objects"][1]["id"].as_str().unwrap();let draw=scene.draw_ids.iter().position(|v|v==id).unwrap();assert!(v.select_index(draw));assert_eq!(v.row_count(),4);assert_eq!(v.selected_row(),Some(1));
    }
    #[test] fn remap_retains_collapsed_group_and_non_drawable_selection(){
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
        a["parentId"]="group".into();a["base"]["layer"]=0.into();b["base"]["layer"]=1.into();a["script"]="layer = 0".into();b["script"]="layer = 1".into();
        let mut group=a.clone();group["id"]="group".into();group["kind"]="group".into();group["parentId"]=serde_json::Value::Null;group["image"]=serde_json::Value::Null;
        p["objects"]=serde_json::json!([group,a,b]);let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();
        let original=inspect(&p);let source=crate::static_project::from_inspection(&original).unwrap();let mut old=PreviewVisibility::new(&source,&original).unwrap();
        assert!(old.has_tree());assert!(old.select_row(0));assert_eq!(old.selected_id(&source),Some("group"));assert!(old.expand_row(0));assert_eq!(old.row_count(),2);assert_eq!(old.row_item(0).unwrap().4,'>');
        let mut changed=p.clone();changed["objects"][1]["base"]["layer"]=2.into();changed["objects"][1]["script"]="layer = 2".into();let next_inspection=inspect(&changed);let target=crate::static_project::from_inspection(&next_inspection).unwrap();assert_ne!(source.draw_ids,target.draw_ids);
        let mut mapped=old.remap(&source,&target,&next_inspection).unwrap();assert_eq!(mapped.selected_id(&target),Some("group"));assert_eq!(mapped.selected_index(),None);assert_eq!(mapped.row_count(),2);assert_eq!(mapped.row_item(0).unwrap().4,'>');
        assert!(mapped.expand_row(0));assert_eq!(mapped.row_count(),3);assert_eq!(mapped.selected_id(&target),Some("group"));assert_eq!(old.row_count(),2);assert_eq!(old.row_item(0).unwrap().4,'>');
    }
    #[test] fn bad_tree_metadata_falls_back_to_supported_flat_list(){
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut a=p["objects"][0].clone();a["parentId"]="group".into();let mut g=a.clone();g["id"]="group".into();g["kind"]="group".into();g["parentId"]=serde_json::Value::Null;g["base"].as_object_mut().unwrap().remove("visible");g["image"]=serde_json::Value::Null;g.as_object_mut().unwrap().remove("artMesh");
        p["objects"]=serde_json::json!([g,a]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();let v=PreviewVisibility::new(&scene,&data).unwrap();
        assert!(!v.has_tree());assert_eq!(v.row_count(),1);assert!(v.row_item(0).unwrap().3);
    }
    #[test] fn invalid_range_does_not_partially_modify_frame(){
        let data=crate::project_inspect::inspect_reader(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json").as_slice()).unwrap();let mut scene=crate::static_project::from_inspection(&data).unwrap();
        let mut v=PreviewVisibility::new(&scene,&data).unwrap();v.select(false);v.toggle();v.select(false);v.toggle();scene.draws[1].first=u32::MAX;
        let mut points=scene.geometry.triangles.clone();let before=points[scene.draws[0].first as usize].color[3];assert!(v.apply(&scene,&mut points).is_err());assert_eq!(points[scene.draws[0].first as usize].color[3],before);
    }
}
