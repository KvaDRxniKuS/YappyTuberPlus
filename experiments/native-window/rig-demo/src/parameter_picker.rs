//! Isolated navigation state for the original ParamPicker interaction.
//! Groups are provided by the caller; this does not construct a real project
//! catalog, render a popup, authenticate sources, or publish a draft.
use crate::parameter_search::{self,Category,Group,Item};

pub struct Picker {groups:Vec<Group>,query:String,category:Option<Category>,active:usize,navigating:bool,open:bool}
impl Picker {
    /// Freeze a bounded catalog for this session, so ordering cannot change
    /// between navigation and selection. The host must still invalidate this
    /// session when the project, source catalog, or selected object changes.
    pub fn new(groups:Vec<Group>)->Result<Self,&'static str>{parameter_search::search(&groups,"",None)?;Ok(Self{groups,query:String::new(),category:None,active:0,navigating:false,open:false})}
    pub fn show(&mut self){self.open=true;self.query.clear();self.active=0;self.navigating=false;}
    pub fn is_open(&self)->bool{self.open}
    pub fn active(&self)->usize{self.active}
    pub fn choices(&self)->Result<Vec<&Item>,&'static str>{if !self.open{return Ok(Vec::new());}parameter_search::search(&self.groups,&self.query,self.category)}
    /// Main input onChange updates the search and stops keyboard navigation.
    pub fn input_changed(&mut self,text:&str)->Result<(),&'static str>{parameter_search::search(&self.groups,text,self.category)?;self.query=text.into();self.active=0;self.navigating=false;self.open=true;Ok(())}
    /// Search box changes the query, but does not edit the input field.
    pub fn search_changed(&mut self,text:&str)->Result<(),&'static str>{parameter_search::search(&self.groups,text,self.category)?;self.query=text.into();self.active=0;Ok(())}
    pub fn set_category(&mut self,category:Option<Category>){self.category=category;self.active=0;}
    /// Input arrow handling follows ParamPicker: opening does not advance the
    /// initial result, subsequent arrows clamp; typing resets navigating.
    pub fn arrow(&mut self,down:bool)->Result<(),&'static str>{
        if !self.open{self.show();return Ok(());}let len=self.choices()?.len();self.navigating=true;
        self.active=if down{self.active.saturating_add(1).min(len.saturating_sub(1))}else{self.active.saturating_sub(1)};Ok(())
    }
    /// Enter in the main field picks the active choice only after navigation;
    /// otherwise it confirms the field's trimmed text. Empty/unsupported text
    /// must subsequently be validated by the scalar/draft staging path.
    pub fn enter(&mut self,text:&str)->Result<String,&'static str>{
        let picked=if self.open && self.navigating {self.choices()?.get(self.active).map(|i|i.name.clone())}else{None};
        self.open=false;Ok(picked.unwrap_or_else(||text.trim_matches(parameter_search::js_space).to_owned()))
    }
    pub fn choose(&mut self,index:usize)->Result<String,&'static str>{
        let picked=self.choices()?.get(index).map(|i|i.name.clone()).ok_or("parameter choice no longer available")?;self.open=false;Ok(picked)
    }
    pub fn close(&mut self){self.open=false;self.navigating=false;}
}
#[cfg(test)] mod tests {
 use super::*;
 fn groups()->Vec<Group>{vec![Group{title:"входы".into(),category:Some(Category::Modules),items:vec![Item{name:"mouse.x".into(),note:Some("Мышь X".into())},Item{name:"mouse.y".into(),note:Some("Мышь Y".into())}]},Group{title:"свои".into(),category:None,items:vec![Item{name:"local_var".into(),note:None}]}]}
 #[test] fn typing_navigation_category_and_selection_match_picker_contract(){
    let mut p=Picker::new(groups()).unwrap();assert!(p.choices().unwrap().is_empty());p.arrow(true).unwrap();assert!(p.is_open());assert_eq!(p.active(),0);
    p.arrow(true).unwrap();assert_eq!(p.active(),1);assert_eq!(p.enter("unused").unwrap(),"mouse.y");assert!(!p.is_open());
    p.show();p.input_changed("mouse").unwrap();assert_eq!(p.choices().unwrap().len(),2);assert_eq!(p.enter(" mouse ").unwrap(),"mouse");
    p.show();p.search_changed("мышь").unwrap();assert_eq!(p.choices().unwrap().len(),2);p.arrow(false).unwrap();assert_eq!(p.active(),0);assert_eq!(p.enter("2").unwrap(),"mouse.x");
    p.show();p.set_category(Some(Category::Locals));assert_eq!(p.choices().unwrap()[0].name,"local_var");assert!(p.choose(1).is_err());assert!(p.is_open());assert_eq!(p.choose(0).unwrap(),"local_var");
    p.show();p.input_changed("none").unwrap();assert!(p.choices().unwrap().is_empty());p.arrow(true).unwrap();assert_eq!(p.active(),0);assert_eq!(p.enter(" 7 ").unwrap(),"7");
    p.show();let before=p.choices().unwrap().len();assert!(p.input_changed(&"a".repeat(513)).is_err());assert_eq!(p.choices().unwrap().len(),before);p.close();assert!(!p.is_open());
 }
 #[test] fn selected_source_can_only_prepare_isolated_guarded_draft(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft},project_playback::ProjectPlayback};use std::rc::Rc;
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene,inspect()).unwrap();let first=playback.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let draft=Draft::new(&raw).unwrap();
    let mut picker=Picker::new(groups()).unwrap();picker.show();picker.arrow(true).unwrap();let choice=picker.enter("ignored").unwrap();assert_eq!(choice,"mouse.y");
    let mut edit=InspectorEdit::begin(12,&original,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().select_all();edit.text_mut().commit(&choice);let stage=edit.confirm(&original,&draft,12,Some(id),None).unwrap().unwrap();
    let input=serde_json::from_value(serde_json::json!({"values":{"mouse.x":100.,"mouse.y":5.}})).unwrap();let candidate=playback.begin_speculative_edit(12,stage.scene()).unwrap().render(&playback,12,1.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&playback,12).unwrap();assert!((candidate.frame().points[0].x-first.points[0].x-5.).abs()<1e-5);assert!((candidate.frame().points[0].y-first.points[0].y-1.).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
}
