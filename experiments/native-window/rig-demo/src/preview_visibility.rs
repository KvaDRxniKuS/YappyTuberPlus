//! Temporary, shared preview-only visibility overrides. Never edits the project
//! or changes rig inputs. A visible override merely removes our hiding; it does
//! not force an object that the project/animation hides to become visible.
use crate::{fixture_preview::Point,project_inspect::Inspection,static_project::StaticProject};
use std::collections::HashMap;

pub struct PreviewVisibility { labels:Vec<String>, hidden:Vec<bool>, selected:Option<usize> }
impl PreviewVisibility {
    pub fn new(scene:&StaticProject,inspection:&Inspection)->Result<Self,String> {
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        let names:HashMap<&str,&str>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o["name"].as_str().filter(|s|!s.is_empty()).unwrap_or(id)))).collect();
        let labels=scene.draw_ids.iter().map(|id|names.get(id.as_str()).copied().unwrap_or(id).chars().filter(|c|!c.is_control()).take(100).collect()).collect();
        Ok(Self{labels,hidden:vec![false;scene.draws.len()],selected:None})
    }
    pub fn select(&mut self,backward:bool) {
        let n=self.labels.len();if n==0{return;}
        self.selected=Some(match self.selected {None=>if backward {n-1}else{0},Some(i)=>if backward {(i+n-1)%n}else{(i+1)%n}});
    }
    pub fn selected_index(&self)->Option<usize> {self.selected}
    pub fn len(&self)->usize {self.labels.len()}
    pub fn item(&self,i:usize)->Option<(&str,bool,bool)> {Some((self.labels.get(i)?,*self.hidden.get(i)?,self.selected==Some(i)))}
    pub fn select_index(&mut self,i:usize)->bool {if i>=self.labels.len(){return false;}self.selected=Some(i);true}
    pub fn toggle_index(&mut self,i:usize)->bool {if let Some(hidden)=self.hidden.get_mut(i) {*hidden=!*hidden;true}else{false}}
    pub fn toggle(&mut self) {if let Some(i)=self.selected {self.toggle_index(i);}}
    pub fn clear_selection(&mut self) {self.selected=None;}
    pub fn reset(&mut self) {self.hidden.fill(false);self.selected=None;}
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
    pub fn status(&self)->Option<String> {let i=self.selected?;Some(format!("Элемент {}/{}: {} [{}] — F10 далее, Shift+F10 назад, F11 скрыть/вернуть, F12 сброс",i+1,self.labels.len(),self.labels[i],if self.hidden[i]{"скрыт в просмотре"}else{"по модели"}))}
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
    #[test] fn invalid_range_does_not_partially_modify_frame(){
        let data=crate::project_inspect::inspect_reader(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json").as_slice()).unwrap();let mut scene=crate::static_project::from_inspection(&data).unwrap();
        let mut v=PreviewVisibility::new(&scene,&data).unwrap();v.select(false);v.toggle();v.select(false);v.toggle();scene.draws[1].first=u32::MAX;
        let mut points=scene.geometry.triangles.clone();let before=points[scene.draws[0].first as usize].color[3];assert!(v.apply(&scene,&mut points).is_err());assert_eq!(points[scene.draws[0].first as usize].color[3],before);
    }
}
