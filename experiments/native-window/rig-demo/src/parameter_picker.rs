//! Isolated navigation state for the original ParamPicker interaction.
//! Groups are provided by the caller; this does not construct a real project
//! catalog, render a popup, authenticate sources, or publish a draft.
use crate::parameter_search::{self,Category,Group,Item};

pub struct Picker {groups:Vec<Group>,query:String,category:Option<Category>,active:usize,navigating:bool,open:bool,results:Vec<Item>}
impl Picker {
    /// Freeze a bounded catalog for this session, so ordering cannot change
    /// between navigation and selection. The host must still invalidate this
    /// session when the project, source catalog, or selected object changes.
    pub fn new(groups:Vec<Group>)->Result<Self,&'static str>{let results=parameter_search::search(&groups,"",None)?.into_iter().cloned().collect();Ok(Self{groups,query:String::new(),category:None,active:0,navigating:false,open:false,results})}
    fn results_for(&self,query:&str,category:Option<Category>)->Result<Vec<Item>,&'static str>{Ok(parameter_search::search(&self.groups,query,category)?.into_iter().cloned().collect())}
    pub fn show(&mut self){self.results=self.results_for("",self.category).expect("validated picker catalog");self.open=true;self.query.clear();self.active=0;self.navigating=false;}
    pub fn is_open(&self)->bool{self.open}
    pub fn active(&self)->usize{self.active}
    /// Search/sort only on input or category changes, not on every render.
    /// Results are owned by this frozen session and remain subject to epoch guards.
    pub fn choices(&self)->Result<Vec<&Item>,&'static str>{if !self.open{return Ok(Vec::new());}Ok(self.results.iter().collect())}
    /// Main input onChange updates the search and stops keyboard navigation.
    pub fn input_changed(&mut self,text:&str)->Result<(),&'static str>{let results=self.results_for(text,self.category)?;self.results=results;self.query=text.into();self.active=0;self.navigating=false;self.open=true;Ok(())}
    /// Search box changes the query, but does not edit the input field.
    pub fn search_changed(&mut self,text:&str)->Result<(),&'static str>{let results=self.results_for(text,self.category)?;self.results=results;self.query=text.into();self.active=0;Ok(())}
    pub fn set_category(&mut self,category:Option<Category>){self.results=self.results_for(&self.query,category).expect("validated picker query and catalog");self.category=category;self.active=0;}
    /// Input arrow handling follows ParamPicker: opening does not advance the
    /// initial result, subsequent arrows clamp; typing resets navigating.
    pub fn arrow(&mut self,down:bool)->Result<(),&'static str>{
        if !self.open{self.show();return Ok(());}let len=self.choices()?.len();self.navigating=true;
        self.active=if down{self.active.saturating_add(1).min(len.saturating_sub(1))}else{self.active.saturating_sub(1)};Ok(())
    }
    /// The separate search input does not set the main input's navigating
    /// flag. Its arrows operate only while the popup is open.
    pub fn search_arrow(&mut self,down:bool)->Result<(),&'static str>{
        if !self.open{return Err("source picker is closed");}let len=self.choices()?.len();
        self.active=if down{self.active.saturating_add(1).min(len.saturating_sub(1))}else{self.active.saturating_sub(1)};Ok(())
    }
    /// Hover highlights but does not mark the main input as keyboard-navigated.
    pub fn hover(&mut self,index:usize)->Result<(),&'static str>{
        if index>=self.choices()?.len(){return Err("parameter choice no longer available");}self.active=index;Ok(())
    }
    /// Search Enter chooses even without prior navigation; with no result it
    /// leaves the popup and draft unchanged, just like the search input.
    pub fn search_enter(&mut self)->Result<Option<String>,&'static str>{
        if !self.open{return Err("source picker is closed");}
        let picked=self.choices()?.get(self.active).map(|i|i.name.clone());
        if picked.is_some(){self.open=false;}Ok(picked)
    }
    /// Explicit navigation always selects the highlighted item. Without
    /// navigation, complete a nonempty identifier prefix only if the active
    /// choice actually starts with it. Numbers and expressions remain literal;
    /// an empty field or unrelated fuzzy match must never select by accident.
    pub fn enter(&mut self,text:&str)->Result<String,&'static str>{
        let trimmed=text.trim_matches(parameter_search::js_space);
        let first=trimmed.bytes().next();
        // Generated object IDs may start with digits. Require an underscore
        // and a letter before completing such prefixes, so ordinary numbers
        // and unfinished scientific notation are never replaced by a choice.
        let identifier_start=first.is_some_and(|c|c.is_ascii_alphabetic()||c==b'_') || first.is_some_and(|c|c.is_ascii_digit())&&trimmed.contains('_')&&trimmed.bytes().any(|c|c.is_ascii_alphabetic());
        let prefix=identifier_start && trimmed.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'.'));
        let picked=if self.open {self.choices()?.get(self.active).and_then(|i| {
            if self.navigating || (prefix && i.name.starts_with(trimmed) && i.name!=trimmed) {Some(i.name.clone())}else{None}
        })}else{None};
        self.open=false;Ok(picked.unwrap_or_else(||trimmed.to_owned()))
    }
    pub fn choose(&mut self,index:usize)->Result<String,&'static str>{
        let picked=self.choices()?.get(index).map(|i|i.name.clone()).ok_or("parameter choice no longer available")?;self.open=false;Ok(picked)
    }
    pub fn close(&mut self){self.open=false;self.navigating=false;}
}
/// Explicit source-list guard for the future host integration. The host must
/// invalidate *before* any module config, script, catalog or project change.
/// This does not observe live devices or project changes automatically.
pub struct CatalogEpoch(std::rc::Rc<()>);
pub struct GuardedPicker {token:std::rc::Rc<()>,picker:Picker}
impl CatalogEpoch {
    pub fn new()->Self{Self(std::rc::Rc::new(()))}
    pub fn invalidate(&mut self){self.0=std::rc::Rc::new(());}
}
impl Default for CatalogEpoch{fn default()->Self{Self::new()}}
impl GuardedPicker {
    pub fn new(groups:Vec<Group>,epoch:&CatalogEpoch)->Result<Self,&'static str>{Ok(Self{token:epoch.0.clone(),picker:Picker::new(groups)?})}
    pub fn is_current(&self,epoch:&CatalogEpoch)->bool{std::rc::Rc::ptr_eq(&self.token,&epoch.0)}
    fn check(&self,epoch:&CatalogEpoch)->Result<(),&'static str>{if self.is_current(epoch){Ok(())}else{Err("stale source catalog")}}
    pub fn show(&mut self,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.show();Ok(())}
    pub fn input_changed(&mut self,text:&str,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.input_changed(text)}
    pub fn search_changed(&mut self,text:&str,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.search_changed(text)}
    pub fn set_category(&mut self,category:Option<Category>,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.set_category(category);Ok(())}
    pub fn arrow(&mut self,down:bool,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.arrow(down)}
    pub fn search_arrow(&mut self,down:bool,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.search_arrow(down)}
    pub fn hover(&mut self,index:usize,epoch:&CatalogEpoch)->Result<(),&'static str>{self.check(epoch)?;self.picker.hover(index)}
    pub fn search_enter(&mut self,epoch:&CatalogEpoch)->Result<Option<String>,&'static str>{self.check(epoch)?;self.picker.search_enter()}
    pub fn choices(&self,epoch:&CatalogEpoch)->Result<Vec<&Item>,&'static str>{self.check(epoch)?;self.picker.choices()}
    pub fn active(&self,epoch:&CatalogEpoch)->Result<usize,&'static str>{self.check(epoch)?;Ok(self.picker.active())}
    pub fn enter(&mut self,text:&str,epoch:&CatalogEpoch)->Result<String,&'static str>{self.check(epoch)?;self.picker.enter(text)}
    pub fn choose(&mut self,index:usize,epoch:&CatalogEpoch)->Result<String,&'static str>{self.check(epoch)?;self.picker.choose(index)}
    pub fn close(&mut self){self.picker.close();}
    /// Resolve a popup choice directly into an isolated staged draft while the
    /// catalog and edit source still match. This is not GPU or host publication.
    pub fn stage_choice(&mut self,index:usize,epoch:&CatalogEpoch,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,path:Option<&std::path::Path>)->Result<Option<crate::draft_scene_stage::StagedDraft>,String>{
        self.check(epoch)?;if edit.text().composition().is_some(){return Err("inspector composition pending".into());}let source=self.picker.choose(index)?;self.check(epoch)?;
        let stage=edit.confirm_value(&source,current,draft,revision,selected,path)?;
        self.check(epoch)?;Ok(stage)
    }
}
#[cfg(test)] mod tests {
 use super::*;
 fn groups()->Vec<Group>{vec![Group{title:"входы".into(),category:Some(Category::Modules),items:vec![Item{name:"mouse.x".into(),note:Some("Мышь X".into())},Item{name:"mouse.y".into(),note:Some("Мышь Y".into())}]},Group{title:"свои".into(),category:None,items:vec![Item{name:"local_var".into(),note:None}]}]}
 #[test] fn cached_results_remain_stable_until_a_successful_query_or_category_change(){
    let mut p=Picker::new(groups()).unwrap();p.show();let ptr=p.choices().unwrap()[0] as *const Item;
    assert_eq!(ptr,p.choices().unwrap()[0] as *const Item);
    assert!(p.search_changed(&"x".repeat(513)).is_err());assert_eq!(ptr,p.choices().unwrap()[0] as *const Item);
    p.search_changed("мышь").unwrap();assert_eq!(p.choices().unwrap().len(),2);
    p.set_category(Some(Category::Locals));assert!(p.choices().unwrap().is_empty());
    p.set_category(Some(Category::Modules));assert_eq!(p.choices().unwrap()[0].name,"mouse.x");
    p.close();assert!(p.choices().unwrap().is_empty());p.show();assert_eq!(p.choices().unwrap().len(),2);
 }
 #[test] fn typing_navigation_category_and_selection_match_picker_contract(){
    let mut p=Picker::new(groups()).unwrap();assert!(p.choices().unwrap().is_empty());p.arrow(true).unwrap();assert!(p.is_open());assert_eq!(p.active(),0);
    p.arrow(true).unwrap();assert_eq!(p.active(),1);assert_eq!(p.enter("unused").unwrap(),"mouse.y");assert!(!p.is_open());
    p.show();p.input_changed("mouse").unwrap();assert_eq!(p.choices().unwrap().len(),2);assert_eq!(p.enter(" mouse ").unwrap(),"mouse.x");
    p.show();p.search_changed("мышь").unwrap();assert_eq!(p.choices().unwrap().len(),2);p.arrow(false).unwrap();assert_eq!(p.active(),0);assert_eq!(p.enter("2").unwrap(),"mouse.x");
    p.show();p.set_category(Some(Category::Locals));assert_eq!(p.choices().unwrap()[0].name,"local_var");assert!(p.choose(1).is_err());assert!(p.is_open());assert_eq!(p.choose(0).unwrap(),"local_var");
    p.show();p.input_changed("none").unwrap();assert!(p.choices().unwrap().is_empty());p.arrow(true).unwrap();assert_eq!(p.active(),0);assert_eq!(p.enter(" 7 ").unwrap(),"7");
    p.show();let before=p.choices().unwrap().len();assert!(p.input_changed(&"a".repeat(513)).is_err());assert_eq!(p.choices().unwrap().len(),before);p.close();assert!(!p.is_open());
 }
 #[test] fn main_enter_completes_prefix_but_never_overwrites_number_expression_or_empty(){
    for (input,expected) in [("mouse","mouse.x"),("mouse.x","mouse.x"),("mouse.x*200","mouse.x*200"),("1","1"),("",""),("unknown","unknown")] {
        let mut p=Picker::new(groups()).unwrap();p.show();p.input_changed(input).unwrap();assert_eq!(p.enter(input).unwrap(),expected,"{input:?}");
    }
    let mut p=Picker::new(groups()).unwrap();p.show();p.input_changed("mouse").unwrap();p.arrow(true).unwrap();assert_eq!(p.enter("mouse").unwrap(),"mouse.y");
 }
 #[test] fn generated_object_id_prefix_completes_without_stealing_numbers(){
    let groups=vec![Group{title:"locals".into(),category:Some(Category::Locals),items:vec![Item{name:"0000s_0002.sway".into(),note:None}]}];
    for (input,expected) in [("0000s_","0000s_0002.sway"),("0000s_0002.","0000s_0002.sway"),("0000","0000"),("1e","1e"),("1e3","1e3"),("0000s_0002.sway*2","0000s_0002.sway*2")] {
        let mut p=Picker::new(groups.clone()).unwrap();p.show();p.input_changed(input).unwrap();assert_eq!(p.enter(input).unwrap(),expected,"{input}");
    }
 }
 #[test] fn search_and_hover_do_not_change_main_enter_navigation(){
    let mut p=Picker::new(groups()).unwrap();assert!(p.search_arrow(true).is_err());assert!(p.search_enter().is_err());
    p.show();p.hover(1).unwrap();assert_eq!(p.enter(" 4 ").unwrap(),"4");
    p.show();p.search_arrow(true).unwrap();assert_eq!(p.active(),1);assert_eq!(p.enter(" 6 ").unwrap(),"6");
    p.show();p.search_arrow(true).unwrap();assert_eq!(p.search_enter().unwrap().as_deref(),Some("mouse.y"));assert!(!p.is_open());
    p.show();p.search_changed("not-found").unwrap();assert!(p.hover(0).is_err());p.search_arrow(true).unwrap();assert_eq!(p.active(),0);assert_eq!(p.search_enter().unwrap(),None);assert!(p.is_open());
    p.search_changed("mouse").unwrap();p.hover(1).unwrap();assert_eq!(p.search_enter().unwrap().as_deref(),Some("mouse.y"));
 }
 #[test] fn search_and_hover_reject_stale_catalog(){
    let mut epoch=CatalogEpoch::new();let mut p=GuardedPicker::new(groups(),&epoch).unwrap();p.show(&epoch).unwrap();p.hover(1,&epoch).unwrap();epoch.invalidate();
    assert!(p.search_arrow(true,&epoch).is_err());assert!(p.hover(0,&epoch).is_err());assert!(p.search_enter(&epoch).is_err());
 }
 #[test] fn stale_or_distinct_catalog_never_returns_an_old_choice(){
    let mut epoch=CatalogEpoch::new();let other=CatalogEpoch::new();let mut picker=GuardedPicker::new(groups(),&epoch).unwrap();
    assert!(picker.show(&other).is_err());picker.show(&epoch).unwrap();picker.arrow(true,&epoch).unwrap();assert_eq!(picker.active(&epoch).unwrap(),1);
    epoch.invalidate();assert!(!picker.is_current(&epoch));assert!(picker.choices(&epoch).is_err());assert!(picker.choose(1,&epoch).is_err());assert!(picker.enter("0",&epoch).is_err());assert!(picker.arrow(false,&epoch).is_err());picker.close();
    let mut next=GuardedPicker::new(groups(),&epoch).unwrap();next.show(&epoch).unwrap();assert_eq!(next.choose(0,&epoch).unwrap(),"mouse.x");
 }
 #[test] fn selected_source_can_only_prepare_isolated_guarded_draft(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft},project_playback::ProjectPlayback};use std::rc::Rc;
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene,inspect()).unwrap();let first=playback.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let draft=Draft::new(&raw).unwrap();
    let mut epoch=CatalogEpoch::new();let mut picker=GuardedPicker::new(groups(),&epoch).unwrap();picker.show(&epoch).unwrap();picker.arrow(true,&epoch).unwrap();
    let mut edit=InspectorEdit::begin(12,&original,&draft,id,BindingField::X,"0").unwrap();epoch.invalidate();assert!(picker.stage_choice(1,&epoch,&mut edit,&original,&draft,12,Some(id),None).is_err());assert_eq!(draft.raw(),&raw);
    let mut picker=GuardedPicker::new(groups(),&epoch).unwrap();picker.show(&epoch).unwrap();picker.arrow(true,&epoch).unwrap();let stage=picker.stage_choice(1,&epoch,&mut edit,&original,&draft,12,Some(id),None).unwrap().unwrap();
    let input=serde_json::from_value(serde_json::json!({"values":{"mouse.x":100.,"mouse.y":5.}})).unwrap();let candidate=playback.begin_speculative_edit(12,stage.scene()).unwrap().render(&playback,12,1.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&playback,12).unwrap();assert!((candidate.frame().points[0].x-first.points[0].x-5.).abs()<1e-5);assert!((candidate.frame().points[0].y-first.points[0].y-1.).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
}

/// A project-derived picker snapshot for the future host. Every operation
/// checks project JSON, revision, selected ID and the external catalog epoch;
/// changes to live device availability still require host invalidation. This
/// does not render a popup or publish a staged edit.
/// A confirmed inspector change still depends on the original selection and
/// catalog until the host starts publication. The epoch must be invalidated
/// for every selection change (including A -> B -> A) and catalog change.
/// This is not a playback, host lifecycle, GPU or external-input guard.
pub struct GuardedInspectorStage {
    stage:crate::draft_scene_stage::StagedDraft,selected:String,token:std::rc::Rc<()>,
}
impl GuardedInspectorStage {
    pub fn checked<'a>(&'a self,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<&'a crate::draft_scene_stage::StagedDraft,String>{
        if selected!=Some(self.selected.as_str()) || !std::rc::Rc::ptr_eq(&self.token,&epoch.0) || !self.stage.is_current(draft,revision){return Err("stale inspector stage".into());}
        Ok(&self.stage)
    }
}
/// Focus locations as observed by the host for a ParamPicker blur. `Unknown`
/// is deliberately not treated as outside: an unclassified focus transition
/// must not silently commit a pending edit.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PickerFocus { Field, Popup, Outside, Unknown }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PickerBlur { Field, Search }

pub struct ProjectPicker {
    picker:GuardedPicker,source:crate::project_inspect::Inspection,revision:u64,selected:String,
    omitted_modules:Vec<String>,
}
impl ProjectPicker {
    pub fn begin(source:&crate::project_inspect::Inspection,revision:u64,selected:&str,epoch:&CatalogEpoch)->Result<Self,String>{
        if revision==0{return Err("invalid project revision".into());}
        let matches=source.raw().get("objects").and_then(|v|v.as_array()).ok_or("invalid project objects")?.iter()
            .filter(|o|o.get("id").and_then(|v|v.as_str())==Some(selected)).count();
        if matches!=1{return Err("selected object missing or ambiguous".into());}
        let catalog=crate::inspector_catalog::ProjectCatalog::from_inspection(source)?;
        Ok(Self{picker:GuardedPicker::new(catalog.groups,epoch)?,source:source.clone(),revision,selected:selected.into(),omitted_modules:catalog.omitted_modules})
    }
    fn check(&self,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        if self.revision!=revision||selected!=Some(self.selected.as_str())||self.source.raw()!=current.raw()||!self.picker.is_current(epoch){return Err("stale project picker".into());}Ok(())
    }
    pub fn omitted_modules(&self)->&[String]{&self.omitted_modules}
    pub fn show(&mut self,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.show(epoch)?;Ok(())
    }
    pub fn choices(&self,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<Vec<&Item>,String>{
        self.check(current,revision,selected,epoch)?;Ok(self.picker.choices(epoch)?)
    }
    pub fn input_changed(&mut self,text:&str,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.input_changed(text,epoch)?;Ok(())
    }
    pub fn search_changed(&mut self,text:&str,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.search_changed(text,epoch)?;Ok(())
    }
    pub fn set_category(&mut self,category:Option<Category>,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.set_category(category,epoch)?;Ok(())
    }
    pub fn arrow(&mut self,down:bool,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.arrow(down,epoch)?;Ok(())
    }
    pub fn search_arrow(&mut self,down:bool,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.search_arrow(down,epoch)?;Ok(())
    }
    pub fn hover(&mut self,index:usize,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<(),String>{
        self.check(current,revision,selected,epoch)?;self.picker.hover(index,epoch)?;Ok(())
    }
    /// Search Enter with no results is a no-op. Pending IME and stale state
    /// are rejected before consuming the selected item; this only stages.
    pub fn stage_search_enter(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<GuardedInspectorStage>,String>{
        self.check(current,revision,selected,epoch)?;
        if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        let Some(value)=self.picker.search_enter(epoch)? else{return Ok(None);};
        let stage=edit.confirm_value(&value,current,draft,revision,selected,path)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    pub fn active(&self,current:&crate::project_inspect::Inspection,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch)->Result<usize,String>{
        self.check(current,revision,selected,epoch)?;Ok(self.picker.active(epoch)?)
    }
    /// Enter in the main field chooses the highlighted item only after arrow
    /// navigation, otherwise it validates the typed text. Blur always uses the
    /// typed text. A pending IME composition keeps both session and popup alive.
    pub fn stage_enter(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<crate::draft_scene_stage::StagedDraft>,String>{
        self.check(current,revision,selected,epoch)?;
        if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        let text=edit.text().text().to_owned();let value=self.picker.enter(&text,epoch)?;
        edit.confirm_value(&value,current,draft,revision,selected,path)
    }
    /// Like stage_enter, but binds the proposed change to selection and catalog
    /// identity until publication. Call checked immediately before beginning a
    /// synchronous transaction; do not allow host events between check/commit.
    pub fn stage_guarded_enter(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<GuardedInspectorStage>,String>{
        let stage=self.stage_enter(edit,current,draft,revision,selected,epoch,path)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    pub fn stage_blur(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<crate::draft_scene_stage::StagedDraft>,String>{
        self.check(current,revision,selected,epoch)?;
        if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        self.picker.close();edit.confirm(current,draft,revision,selected,path)
    }
    pub fn stage_choice(&mut self,index:usize,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<crate::draft_scene_stage::StagedDraft>,String>{
        self.check(current,revision,selected,epoch)?;self.picker.stage_choice(index,epoch,edit,current,draft,revision,selected,path)
    }
    /// Blur confirms the typed value rather than the highlighted suggestion.
    pub fn stage_guarded_blur(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<GuardedInspectorStage>,String>{
        let stage=self.stage_blur(edit,current,draft,revision,selected,epoch,path)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    /// Route blur using the original two input handlers: leaving the field for
    /// any popup child does not commit; leaving search for popup or field does
    /// not commit. The host must classify the *new* focus before calling this;
    /// this model does not manage SDL focus, composition or event ordering.
    pub fn stage_guarded_focus_blur_at(&mut self,origin:PickerBlur,destination:PickerFocus,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>,now_ms:u64)->Result<Option<GuardedInspectorStage>,String>{
        self.check(current,revision,selected,epoch)?;
        match (origin,destination) {
            (_,PickerFocus::Unknown)=>Err("unknown picker focus destination".into()),
            (PickerBlur::Field,PickerFocus::Field)|(PickerBlur::Search,PickerFocus::Popup)=>Ok(None),
            (PickerBlur::Field,PickerFocus::Popup)|(PickerBlur::Search,PickerFocus::Field)=>Ok(None),
            (_,PickerFocus::Outside)=>self.stage_guarded_blur_at(edit,current,draft,revision,selected,epoch,path,now_ms),
        }
    }
    /// Pointer selection must use the same publication guard as keyboard Enter.
    pub fn stage_guarded_choice(&mut self,index:usize,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>)->Result<Option<GuardedInspectorStage>,String>{
        let stage=self.stage_choice(index,edit,current,draft,revision,selected,epoch,path)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    /// Timed variants use the same source/IME guards but stage numeric changes
    /// with the original multi-base history key. No UI events are routed here.
    pub fn stage_guarded_enter_at(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>,now_ms:u64)->Result<Option<GuardedInspectorStage>,String>{
        self.check(current,revision,selected,epoch)?;if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        let text=edit.text().text().to_owned();let value=self.picker.enter(&text,epoch)?;
        let stage=edit.confirm_value_at(&value,current,draft,revision,selected,path,now_ms)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    pub fn stage_guarded_blur_at(&mut self,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>,now_ms:u64)->Result<Option<GuardedInspectorStage>,String>{
        self.check(current,revision,selected,epoch)?;if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        self.picker.close();let text=edit.text().text().to_owned();let stage=edit.confirm_value_at(&text,current,draft,revision,selected,path,now_ms)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    pub fn stage_guarded_choice_at(&mut self,index:usize,edit:&mut crate::inspector_edit::InspectorEdit,current:&crate::project_inspect::Inspection,draft:&crate::project_properties::Draft,revision:u64,selected:Option<&str>,epoch:&CatalogEpoch,path:Option<&std::path::Path>,now_ms:u64)->Result<Option<GuardedInspectorStage>,String>{
        self.check(current,revision,selected,epoch)?;if edit.text().composition().is_some(){return Err("inspector composition pending".into());}
        let value=self.picker.choose(index,epoch)?;let stage=edit.confirm_value_at(&value,current,draft,revision,selected,path,now_ms)?;
        Ok(stage.map(|stage|GuardedInspectorStage{stage,selected:self.selected.clone(),token:epoch.0.clone()}))
    }
    pub fn close(&mut self){self.picker.close();}
}

#[cfg(test)] mod project_picker_tests {
 use super::*;
 fn inspect(raw:&serde_json::Value)->crate::project_inspect::Inspection{let bytes=serde_json::to_vec(raw).unwrap();crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()}
 #[test] fn project_picker_invalidates_on_project_selection_revision_and_catalog_change(){
    let raw:serde_json::Value=serde_json::json!({"version":9,"globals":"speed = 1","modules":[{"type":"mouse","name":"mouse","config":{}}],"objects":[{"id":"one","script":"local = 1"},{"id":"two","script":"other = 1"}]});
    let source=inspect(&raw);let mut epoch=CatalogEpoch::new();let mut picker=ProjectPicker::begin(&source,4,"one",&epoch).unwrap();
    assert!(picker.omitted_modules().is_empty());picker.show(&source,4,Some("one"),&epoch).unwrap();
    assert!(picker.choices(&source,4,Some("one"),&epoch).unwrap().iter().any(|i|i.name=="mouse.x"));
    assert!(picker.choices(&source,5,Some("one"),&epoch).is_err());assert!(picker.choices(&source,4,Some("two"),&epoch).is_err());
    let mut changed=raw.clone();changed["objects"][1]["script"]=serde_json::json!("changed = 1");
    assert!(picker.choices(&inspect(&changed),4,Some("one"),&epoch).is_err());
    epoch.invalidate();assert!(picker.choices(&source,4,Some("one"),&epoch).is_err());
    assert!(ProjectPicker::begin(&source,4,"missing",&epoch).is_err());
    let mut duplicate=raw.clone();duplicate["objects"][1]["id"]=serde_json::json!("one");assert!(ProjectPicker::begin(&inspect(&duplicate),4,"one",&epoch).is_err());
 }
 #[test] fn search_enter_stages_only_current_selection_and_keeps_ime_pending(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let source=inspect(&raw);let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    picker.search_changed("not-found",&source,3,Some(id),&epoch).unwrap();let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();
    assert!(picker.stage_search_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().is_none());
    picker.search_changed("mouse.x",&source,3,Some(id),&epoch).unwrap();let index=picker.choices(&source,3,Some(id),&epoch).unwrap().iter().position(|i|i.name=="mouse.x").unwrap();
    picker.hover(index,&source,3,Some(id),&epoch).unwrap();edit.text_mut().preedit("1",0,1);
    assert!(picker.stage_search_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).is_err());
    assert_eq!(picker.active(&source,3,Some(id),&epoch).unwrap(),index);edit.text_mut().commit("1");
    let stage=picker.stage_search_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();
    assert_eq!(stage.checked(&draft,3,Some(id),&epoch).unwrap().draft().raw()["objects"][0]["baseBindings"]["x"],"mouse.x");
    epoch.invalidate();assert!(stage.checked(&draft,3,Some(id),&epoch).is_err());assert_eq!(draft.raw(),&raw);
 }
 #[test] fn timed_enter_blur_and_choice_keep_guard_and_history_semantics(){
    use crate::{draft_scene_stage::HistoryOperation,inspector_edit::InspectorEdit,project_properties::{BindingField,Draft}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let mut source=inspect(&raw);let mut draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,1,id,&epoch).unwrap();picker.show(&source,1,Some(id),&epoch).unwrap();let mut edit=InspectorEdit::begin_from_project(1,&source,&draft,id,BindingField::X).unwrap();edit.text_mut().backspace();edit.text_mut().commit("2");
    let staged=picker.stage_guarded_enter_at(&mut edit,&source,&draft,1,Some(id),&epoch,None,100).unwrap().unwrap();let stage=staged.checked(&draft,1,Some(id),&epoch).unwrap();assert_eq!(stage.operation(),HistoryOperation::Edit);draft=stage.draft().clone();source=inspect(draft.raw());
    let mut picker=ProjectPicker::begin(&source,2,id,&epoch).unwrap();picker.show(&source,2,Some(id),&epoch).unwrap();picker.arrow(true,&source,2,Some(id),&epoch).unwrap();let mut edit=InspectorEdit::begin_from_project(2,&source,&draft,id,BindingField::Y).unwrap();edit.text_mut().backspace();edit.text_mut().commit("3");
    let staged=picker.stage_guarded_blur_at(&mut edit,&source,&draft,2,Some(id),&epoch,None,799).unwrap().unwrap();let stage=staged.checked(&draft,2,Some(id),&epoch).unwrap();assert_eq!(stage.operation(),HistoryOperation::CoalescedEdit);draft=stage.draft().clone();assert_eq!(draft.history_depths(),(1,0));source=inspect(draft.raw());
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();let choices=picker.choices(&source,3,Some(id),&epoch).unwrap();let index=choices.iter().position(|i|i.name=="mouse.x").unwrap();drop(choices);
    let mut edit=InspectorEdit::begin_from_project(3,&source,&draft,id,BindingField::X).unwrap();edit.text_mut().preedit("1",0,1);assert!(picker.stage_guarded_choice_at(index,&mut edit,&source,&draft,3,Some(id),&epoch,None,800).is_err());edit.text_mut().commit("1");
    let staged=picker.stage_guarded_choice_at(index,&mut edit,&source,&draft,3,Some(id),&epoch,None,800).unwrap().unwrap();assert_eq!(staged.checked(&draft,3,Some(id),&epoch).unwrap().operation(),HistoryOperation::Edit);epoch.invalidate();assert!(staged.checked(&draft,3,Some(id),&epoch).is_err());assert_eq!(draft.history_depths(),(1,0));
 }
 #[test] fn confirmed_stage_rejects_selection_aba_and_other_stale_sources(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft,Field}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();raw["objects"]=serde_json::json!([sprite]);
    let source=inspect(&raw);let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("4");
    let stage=picker.stage_guarded_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();
    assert_eq!(stage.checked(&draft,3,Some(id),&epoch).unwrap().draft().raw()["objects"][0]["base"]["x"],4.);
    assert!(stage.checked(&draft,3,None,&epoch).is_err());assert!(stage.checked(&draft,3,Some("other"),&epoch).is_err());assert!(stage.checked(&draft,4,Some(id),&epoch).is_err());
    let mut changed=draft.clone();changed.set(id,Field::X,1.).unwrap();changed.undo().unwrap();assert_eq!(changed.raw(),draft.raw());assert!(stage.checked(&changed,3,Some(id),&epoch).is_err());
    epoch.invalidate();assert!(stage.checked(&draft,3,Some(id),&epoch).is_err());assert_eq!(draft.raw(),&raw);
 }
 // This exercises the same guard -> history -> fake GPU handoff used by the
 // host. It is not an SDL/window, physical GPU, or live-input test.
 #[test] fn selection_aba_blocks_fake_gpu_publication_before_staging(){
    use std::rc::Rc;
    use crate::{draft_gpu_payload::GpuPayload,draft_gpu_transaction::{GpuCommitter,GpuStager,HistoryBoundEdit,HostEpoch},inspector_edit::InspectorEdit,project_playback::ProjectPlayback,project_properties::{BindingField,Draft}};
    struct Fake {staged:usize,committed:usize,pending:bool}
    impl GpuStager for Fake {type Token=();fn stage(&mut self,_:&GpuPayload,_:u64,_:u64)->Result<(),String>{self.staged+=1;self.pending=true;Ok(())}fn is_pending(&self,_:&())->bool{self.pending}fn abort(&mut self,_:()){self.pending=false;}}
    unsafe impl GpuCommitter for Fake {fn commit(&mut self,_:&())->Result<(),String>{self.committed+=1;self.pending=false;Ok(())}}
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut first=raw["objects"][0].clone();first.as_object_mut().unwrap().remove("artMesh");first["base"]["x"]=0.into();first["script"]="y = time".into();let mut second=first.clone();second["id"]="other_object".into();raw["objects"]=serde_json::json!([first,second]);
    let source=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&source).unwrap());let mut live=ProjectPlayback::new(scene,source.clone()).unwrap();live.prepare(0.,Default::default()).unwrap();
    assert!(live.preview_visibility().select_index(0));let id=live.selected_id().unwrap().to_owned();let mut draft=Draft::new(&raw).unwrap();let mut epoch=CatalogEpoch::new();let host=HostEpoch::new();let mut gpu=Fake{staged:0,committed:0,pending:false};
    let mut picker=ProjectPicker::begin(&source,7,&id,&epoch).unwrap();picker.show(&source,7,Some(&id),&epoch).unwrap();let mut edit=InspectorEdit::begin(7,&source,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("5");
    let stale=picker.stage_guarded_enter(&mut edit,&source,&draft,7,Some(&id),&epoch,None).unwrap().unwrap();
    assert!(live.preview_visibility().select_index(1));epoch.invalidate();assert!(live.preview_visibility().select_index(0));epoch.invalidate();assert_eq!(live.selected_id(),Some(id.as_str()));
    assert!(stale.checked(&draft,7,live.selected_id(),&epoch).is_err());assert_eq!((gpu.staged,gpu.committed),(0,0));assert_eq!(draft.raw(),&raw);
    let mut picker=ProjectPicker::begin(&source,7,&id,&epoch).unwrap();picker.show(&source,7,Some(&id),&epoch).unwrap();let mut edit=InspectorEdit::begin(7,&source,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("5");
    let guarded=picker.stage_guarded_enter(&mut edit,&source,&draft,7,Some(&id),&epoch,None).unwrap().unwrap();let stage=guarded.checked(&draft,7,live.selected_id(),&epoch).unwrap();
    let candidate=HistoryBoundEdit::begin(stage,&draft,7,&host,&mut live).unwrap().prepare(&draft,&host,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&draft,&live,&host,8,2,&mut gpu).unwrap();let published=unsafe{pending.publish(&mut draft,&mut live,7,&host)}.unwrap();
    assert_eq!((gpu.staged,gpu.committed),(1,1));let edited=draft.raw()["objects"].as_array().unwrap().iter().find(|o|o["id"].as_str()==Some(id.as_str())).unwrap();assert_eq!(edited["base"]["x"],5.);assert_eq!(live.selected_id(),Some(id.as_str()));assert_eq!(source.raw(),&raw);drop(published);
 }
 #[test] fn focus_blur_keeps_internal_transitions_and_stages_only_when_leaving(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let source=inspect(&raw);let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("2");
    for (origin,destination) in [(PickerBlur::Field,PickerFocus::Popup),(PickerBlur::Search,PickerFocus::Popup),(PickerBlur::Search,PickerFocus::Field)] {
        assert!(picker.stage_guarded_focus_blur_at(origin,destination,&mut edit,&source,&draft,3,Some(id),&epoch,None,100).unwrap().is_none());
    }
    assert!(picker.stage_guarded_focus_blur_at(PickerBlur::Field,PickerFocus::Unknown,&mut edit,&source,&draft,3,Some(id),&epoch,None,100).is_err());
    epoch.invalidate();assert!(picker.stage_guarded_focus_blur_at(PickerBlur::Search,PickerFocus::Field,&mut edit,&source,&draft,3,Some(id),&epoch,None,100).is_err());
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    edit.text_mut().preedit("3",0,1);assert!(picker.stage_guarded_focus_blur_at(PickerBlur::Search,PickerFocus::Outside,&mut edit,&source,&draft,3,Some(id),&epoch,None,100).is_err());
    edit.text_mut().commit("3");let value=edit.text().text().parse::<f64>().unwrap();
    let stage=picker.stage_guarded_focus_blur_at(PickerBlur::Search,PickerFocus::Outside,&mut edit,&source,&draft,3,Some(id),&epoch,None,100).unwrap().unwrap();
    assert_eq!(stage.checked(&draft,3,Some(id),&epoch).unwrap().draft().raw()["objects"][0]["base"]["x"].as_f64(),Some(value));assert_eq!(draft.raw(),&raw);assert_eq!(draft.history_depths(),(0,0));
 }
 #[test] fn guarded_blur_and_pointer_choice_share_selection_guard(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let source=inspect(&raw);let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let mut epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();picker.arrow(true,&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("2");
    let stage=picker.stage_guarded_blur(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();assert_eq!(stage.checked(&draft,3,Some(id),&epoch).unwrap().draft().raw()["objects"][0]["base"]["x"],2.);
    epoch.invalidate();assert!(stage.checked(&draft,3,Some(id),&epoch).is_err());
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    let choices=picker.choices(&source,3,Some(id),&epoch).unwrap();let index=choices.iter().position(|i|i.name=="mouse.x").unwrap();drop(choices);
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().preedit("1",0,1);
    assert!(picker.stage_guarded_choice(index,&mut edit,&source,&draft,3,Some(id),&epoch,None).is_err());edit.text_mut().commit("1");
    let stage=picker.stage_guarded_choice(index,&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();assert_eq!(stage.checked(&draft,3,Some(id),&epoch).unwrap().draft().raw()["objects"][0]["baseBindings"]["x"],"mouse.x");
    epoch.invalidate();assert!(stage.checked(&draft,3,Some(id),&epoch).is_err());assert_eq!(draft.raw(),&raw);
 }
 #[test] fn project_picker_enter_blur_and_ime_do_not_mutate_live_draft(){
    use crate::{inspector_edit::InspectorEdit,project_properties::{BindingField,Draft}};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    raw["modules"]=serde_json::json!([{"type":"mouse","name":"mouse","enabled":true,"config":{}}]);
    let source=inspect(&raw);let draft=Draft::new(&raw).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let epoch=CatalogEpoch::new();
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();
    edit.text_mut().preedit("1",0,1);assert!(picker.stage_choice(0,&mut edit,&source,&draft,3,Some(id),&epoch,None).is_err());
    assert!(!picker.choices(&source,3,Some(id),&epoch).unwrap().is_empty());
    edit.text_mut().commit("1");let stage=picker.stage_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();
    assert_eq!(stage.draft().raw()["objects"][0]["base"]["x"],1.);assert_eq!(draft.raw(),&raw);
    // Typing a prefix in the field and pressing Enter selects the visible
    // suggestion through the same guarded staging path as search Enter.
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();picker.input_changed("mouse",&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();edit.text_mut().select_all();edit.text_mut().commit("mouse");
    let stage=picker.stage_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();assert_eq!(stage.draft().raw()["objects"][0]["baseBindings"]["x"],"mouse.x");assert_eq!(draft.raw(),&raw);
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();picker.input_changed("mouse",&source,3,Some(id),&epoch).unwrap();picker.arrow(true,&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();
    let chosen=picker.choices(&source,3,Some(id),&epoch).unwrap()[picker.active(&source,3,Some(id),&epoch).unwrap()].name.clone();
    let stage=picker.stage_enter(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().unwrap();assert_eq!(stage.draft().raw()["objects"][0]["baseBindings"]["x"],chosen);assert_eq!(draft.raw(),&raw);
    let mut picker=ProjectPicker::begin(&source,3,id,&epoch).unwrap();picker.show(&source,3,Some(id),&epoch).unwrap();picker.arrow(true,&source,3,Some(id),&epoch).unwrap();
    let mut edit=InspectorEdit::begin(3,&source,&draft,id,BindingField::X,"0").unwrap();assert!(picker.stage_blur(&mut edit,&source,&draft,3,Some(id),&epoch,None).unwrap().is_none());assert_eq!(draft.raw(),&raw);
 }

}
