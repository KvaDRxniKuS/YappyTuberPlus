//! Experimental transactional tab membership for native views.
//!
//! This owns identities/order only, never panel content, drafts, windows or OS
//! capture. A drag produces an optional hint; membership changes only at commit.
//! The caller must create/destroy native windows and preserve the associated view
//! state. No dock split mutation, animation or persistence is implemented here.
use std::collections::{BTreeMap,HashMap,HashSet};

pub type TabId=u64;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupKey { pub window:u64,pub group:u64 }
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Group {tabs:Vec<TabId>,active:Option<TabId>}
impl Group {
    pub fn tabs(&self)->&[TabId] {&self.tabs}
    pub fn active(&self)->Option<TabId> {self.active}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {pub group:GroupKey,pub index:usize}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drag {tab:TabId,source:GroupKey,index:usize,preview:Option<Target>}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {MissingGroup,DuplicateGroup,DuplicateTab,MissingTab,InvalidIndex,DragActive,NoDrag,NoPreview,GroupNotEmpty,StaleDrag}
#[derive(Clone, Debug, Default)]
pub struct Workspace {groups:BTreeMap<GroupKey,Group>,owners:HashMap<TabId,GroupKey>,drag:Option<Drag>}
impl Workspace {
    pub fn group(&self,key:GroupKey)->Option<&Group> {self.groups.get(&key)}
    pub fn location(&self,tab:TabId)->Option<GroupKey> {self.owners.get(&tab).copied()}
    pub fn preview(&self)->Option<Target> {self.drag.and_then(|d|d.preview)}
    pub fn dragging(&self)->Option<TabId> {self.drag.map(|d|d.tab)}
    fn idle(&self)->Result<(),Error> {if self.drag.is_some(){Err(Error::DragActive)}else{Ok(())}}
    pub fn add_group(&mut self,key:GroupKey)->Result<(),Error> {
        self.idle()?;if self.groups.contains_key(&key){return Err(Error::DuplicateGroup);}
        self.groups.insert(key,Group::default());Ok(())
    }
    /// Closing/hiding an OS window is separate. This only removes an empty group.
    pub fn remove_empty_group(&mut self,key:GroupKey)->Result<(),Error> {
        self.idle()?;let g=self.groups.get(&key).ok_or(Error::MissingGroup)?;
        if !g.tabs.is_empty(){return Err(Error::GroupNotEmpty);}self.groups.remove(&key);Ok(())
    }
    pub fn add_tab(&mut self,key:GroupKey,tab:TabId)->Result<(),Error> {
        self.idle()?;if self.owners.contains_key(&tab){return Err(Error::DuplicateTab);}
        let g=self.groups.get_mut(&key).ok_or(Error::MissingGroup)?;g.tabs.push(tab);if g.active.is_none(){g.active=Some(tab);}
        self.owners.insert(tab,key);Ok(())
    }
    pub fn activate(&mut self,key:GroupKey,tab:TabId)->Result<(),Error> {
        self.idle()?;let g=self.groups.get_mut(&key).ok_or(Error::MissingGroup)?;
        if !g.tabs.contains(&tab){return Err(Error::MissingTab);}g.active=Some(tab);Ok(())
    }
    pub fn begin(&mut self,key:GroupKey,tab:TabId)->Result<(),Error> {
        self.idle()?;let g=self.groups.get(&key).ok_or(Error::MissingGroup)?;
        let index=g.tabs.iter().position(|&id|id==tab).ok_or(Error::MissingTab)?;
        self.drag=Some(Drag{tab,source:key,index,preview:None});Ok(())
    }
    /// Invalid targets clear the previous hint so a failed hover cannot commit
    /// an earlier destination. Index is in the destination before removal.
    pub fn set_preview(&mut self,target:Option<Target>)->Result<(),Error> {
        if self.drag.is_none(){return Err(Error::NoDrag);}
        let valid=match target {
            None=>Ok(()),
            Some(t)=>match self.groups.get(&t.group){None=>Err(Error::MissingGroup),Some(g) if t.index>g.tabs.len()=>Err(Error::InvalidIndex),Some(_)=>Ok(())},
        };
        self.drag.as_mut().unwrap().preview=if valid.is_ok(){target}else{None};valid
    }
    pub fn cancel(&mut self)->bool {self.drag.take().is_some()}
    /// Validate everything before changing either group. If validation fails,
    /// membership and selection remain unchanged and the drag is cancelled.
    pub fn commit(&mut self)->Result<TabId,Error> {
        let drag=self.drag.take().ok_or(Error::NoDrag)?;
        let target=drag.preview.ok_or(Error::NoPreview)?;
        self.transfer(drag,target)
    }
    /// The caller creates the platform window first; if creation fails it must
    /// cancel. The new group and move are committed together or neither is.
    pub fn commit_new_group(&mut self,key:GroupKey)->Result<TabId,Error> {
        let drag=self.drag.take().ok_or(Error::NoDrag)?;
        if self.groups.contains_key(&key){return Err(Error::DuplicateGroup);}
        self.validate_source(drag)?;
        self.groups.insert(key,Group::default());
        match self.transfer(drag,Target{group:key,index:0}) {
            Ok(id)=>Ok(id),Err(e)=>{self.groups.remove(&key);Err(e)}
        }
    }
    fn validate_source(&self,drag:Drag)->Result<(),Error> {
        let src=self.groups.get(&drag.source).ok_or(Error::StaleDrag)?;
        if src.tabs.get(drag.index)!=Some(&drag.tab){return Err(Error::StaleDrag);}Ok(())
    }
    fn transfer(&mut self,drag:Drag,target:Target)->Result<TabId,Error> {
        self.validate_source(drag)?;
        let dst=self.groups.get(&target.group).ok_or(Error::MissingGroup)?;
        if target.index>dst.tabs.len(){return Err(Error::InvalidIndex);}
        if drag.source==target.group {
            let g=self.groups.get_mut(&drag.source).unwrap();g.tabs.remove(drag.index);
            let index=target.index.saturating_sub(usize::from(target.index>drag.index));
            g.tabs.insert(index,drag.tab);g.active=Some(drag.tab);return Ok(drag.tab);
        }
        let src=self.groups.get_mut(&drag.source).unwrap();src.tabs.remove(drag.index);
        if src.active==Some(drag.tab){src.active=src.tabs.get(drag.index.min(src.tabs.len().saturating_sub(1))).copied();}
        let dst=self.groups.get_mut(&target.group).unwrap();dst.tabs.insert(target.index,drag.tab);dst.active=Some(drag.tab);
        self.owners.insert(drag.tab,target.group);Ok(drag.tab)
    }
    /// Internal invariant useful for tests and callers restoring a snapshot.
    pub fn valid(&self)->bool {
        let mut ids=HashSet::new();let valid=self.groups.iter().all(|(key,g)| {
            g.active.map_or(g.tabs.is_empty(),|id|g.tabs.contains(&id)) &&
            g.tabs.iter().all(|id|ids.insert(*id) && self.owners.get(id)==Some(key))
        });valid && ids.len()==self.owners.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(window:u64)->GroupKey{GroupKey{window,group:1}}
    fn setup()->Workspace{let mut w=Workspace::default();w.add_group(key(1)).unwrap();w.add_group(key(2)).unwrap();for id in 1..=3{w.add_tab(key(1),id).unwrap();}w.add_tab(key(2),4).unwrap();w}
    #[test] fn hint_never_moves_and_cancel_preserves_everything() {
        let mut w=setup();let before=w.groups.clone();w.begin(key(1),2).unwrap();w.set_preview(Some(Target{group:key(2),index:1})).unwrap();
        assert_eq!(w.groups,before);assert_eq!(w.add_tab(key(1),8),Err(Error::DragActive));assert!(w.cancel());assert_eq!(w.groups,before);assert!(w.valid());
    }
    #[test] fn transfer_and_selection_are_atomic() {
        let mut w=setup();w.activate(key(1),2).unwrap();w.begin(key(1),2).unwrap();w.set_preview(Some(Target{group:key(2),index:0})).unwrap();assert_eq!(w.commit(),Ok(2));
        assert_eq!(w.group(key(1)).unwrap().tabs(),[1,3]);assert_eq!(w.group(key(1)).unwrap().active(),Some(3));
        assert_eq!(w.group(key(2)).unwrap().tabs(),[2,4]);assert_eq!(w.group(key(2)).unwrap().active(),Some(2));assert_eq!(w.location(2),Some(key(2)));assert!(w.valid());
    }
    #[test] fn reorder_uses_pre_removal_insertion_index() {
        let mut w=setup();w.begin(key(1),1).unwrap();w.set_preview(Some(Target{group:key(1),index:3})).unwrap();w.commit().unwrap();assert_eq!(w.group(key(1)).unwrap().tabs(),[2,3,1]);
        w.begin(key(1),1).unwrap();w.set_preview(Some(Target{group:key(1),index:0})).unwrap();w.commit().unwrap();assert_eq!(w.group(key(1)).unwrap().tabs(),[1,2,3]);assert!(w.valid());
    }
    #[test] fn invalid_hover_clears_old_preview_and_preserves_tabs() {
        let mut w=setup();let before=w.groups.clone();w.begin(key(1),2).unwrap();w.set_preview(Some(Target{group:key(2),index:0})).unwrap();
        assert_eq!(w.set_preview(Some(Target{group:key(2),index:9})),Err(Error::InvalidIndex));assert_eq!(w.commit(),Err(Error::NoPreview));assert_eq!(w.groups,before);assert!(w.valid());
    }
    #[test] fn detach_group_is_transactional_and_empty_groups_only_are_removable() {
        let mut w=setup();assert_eq!(w.remove_empty_group(key(1)),Err(Error::GroupNotEmpty));w.begin(key(1),1).unwrap();
        assert_eq!(w.commit_new_group(key(2)),Err(Error::DuplicateGroup));assert_eq!(w.group(key(1)).unwrap().tabs(),[1,2,3]);
        w.begin(key(1),1).unwrap();assert_eq!(w.commit_new_group(key(3)),Ok(1));assert_eq!(w.group(key(3)).unwrap().tabs(),[1]);assert!(w.valid());
    }
    #[test] fn no_small_fixed_tab_or_group_limit() {
        let mut w=Workspace::default();w.add_group(key(1)).unwrap();for id in 0..1300{w.add_tab(key(1),id).unwrap();}
        for id in 2..103{w.add_group(key(id)).unwrap();}w.begin(key(1),1299).unwrap();w.set_preview(Some(Target{group:key(102),index:0})).unwrap();w.commit().unwrap();
        assert_eq!(w.group(key(1)).unwrap().tabs().len(),1299);assert!(w.valid());
    }
}
