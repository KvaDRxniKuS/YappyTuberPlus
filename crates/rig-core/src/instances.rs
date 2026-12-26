//! Experimental independent rig instances, without threads or GUI ownership.
//!
//! The caller provides monotonic seconds and latest inputs. This does not run a
//! scheduler, deliver frames, render, own project files, or replace the current
//! native scheduler. Event queues and marks must be scoped by the caller: this
//! primitive cannot distinguish an old event from a new event in those channels.
use crate::{runtime::Rig, BasePose, BaseUpdate, Frame, InputValues, RigPreset};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Stopped, Paused, Playing }

#[derive(Debug, PartialEq)]
pub enum Error {
    MissingInstance,
    CannotPauseStopped,
    InvalidTime,
    TimeWentBackwards,
    IdExhausted,
    InvalidPreset(String),
    InvalidBaseUpdate(String),
    StaleBaseUpdate(String),
}

#[derive(Clone)]
struct Instance {
    preset: RigPreset,
    rig: Rig,
    mode: Mode,
    last_tick: Option<f64>,
    // Only bindings added through this narrow API can be removed safely.
    input_binding_origins:HashMap<String,Vec<InputBindingOrigin>>,
    // Rebase the clock and previous scalar inputs on the first tick after a
    // pause. Do not use reset_clock: it resets more than just elapsed time.
    rebase: bool,
}

#[derive(Clone)] struct InputBindingOrigin {field:String,source:String,base:BasePose,old_script:String,old_watch:Vec<String>,new_watch:Vec<String>,script:String,old_param_expr:Option<std::sync::Arc<crate::parser::Expr>>,param_expr:std::sync::Arc<crate::parser::Expr>,local_expr:std::sync::Arc<crate::parser::Expr>}

/// Expected and desired bases for a compare-and-apply operation.
#[derive(Clone,Debug,PartialEq)] pub struct BaseChange {pub id:String,pub before:BasePose,pub after:BasePose}

/// One conservative numeric layer edit; arbitrary script edits and source
/// bindings are deliberately unsupported. The caller must still coordinate
/// playback, scene, GPU, external inputs, windows and project revision.
#[derive(Clone,Debug,PartialEq)] pub struct LiteralLayerChange {
    pub id:String,pub before:BasePose,pub after:BasePose,pub before_script:String,pub after_script:String,
}

/// Validate the narrow text shape before allocating scene/GPU candidates.
/// The compiled rig is rechecked again when the change is applied to a fork.
pub fn validate_literal_layer_scripts(before:&str,after:&str,value:f64)->Result<(),Error>{
    crate::literal_layer::prepare(before,after,value).map(|_|()).map_err(|e|Error::InvalidBaseUpdate(e.into()))
}

/// Validate one binding target. An existing top-level literal is safe to
/// decorate: it has no retained call state. Nonliteral targets, conflicting
/// event writes, watch assignments and block comments remain unsupported.
fn binding_target_expression(script:&str,field:&str)->Result<Option<crate::parser::Expr>, &'static str>{
    use crate::parser::{parse_script,AssignTarget,Statement};
    if script.len()>1_000_000{return Err("binding script too long");}
    if !matches!(field,"x"|"y"|"rotation"|"sizeX"|"sizeY"|"skewX"|"skewY"|"opacity"|"layer"){return Err("unsupported binding field");}
    for line in script.lines(){let code=line.split("//").next().unwrap_or("");
        if code.contains("/*")||code.contains("*/"){return Err("block comments not supported");}}
    let parsed=parse_script(script).map_err(|_|"invalid binding script")?;
    // Function state is keyed by (parameter NodeKey, call id), both of
    // which are checked when the new AST is compiled. `in` instead keys its
    // timer by an expression address, so moving it is still unsafe.
    fn relocatable(expr:&crate::parser::Expr)->bool {
        use crate::parser::Expr;
        match expr {Expr::Number(_)|Expr::Text(_)|Expr::Name(_)=>true,
            Expr::Unary{expr,..}|Expr::Member{expr,..}=>relocatable(expr),
            Expr::Binary{left,right,..}=>relocatable(left)&&relocatable(right),
            Expr::Ternary{condition,yes,no}=>relocatable(condition)&&relocatable(yes)&&relocatable(no),
            Expr::Call{args,..}|Expr::FieldCall{args,..}=>args.iter().all(relocatable),Expr::In{..}=>false}
    }
    let watch=format!("base_bound_{field}");let mut target_expr=None;
    for (target,expr) in &parsed.assignments {match target {
        AssignTarget::Local(name) if name==field=>{if target_expr.is_some(){return Err("multiple target assignments");}if !relocatable(expr){return Err("binding target contains address-keyed timer");}target_expr=Some((**expr).clone());},
        AssignTarget::Local(name) if name==&watch=>return Err("existing binding watch"),
        AssignTarget::Foreign{param,..} if param==field||param==&watch=>return Err("foreign binding assignment"),
        _=>{}
    }}
    let conflicts=|target:&AssignTarget|match target {AssignTarget::Local(name)=>name==field||name==&watch,AssignTarget::Foreign{param,..}=>param==field||param==&watch};
    if parsed.events.iter().any(|event|event.body.iter().any(|statement|matches!(statement,Statement::Assign(target,_) if conflicts(target)))) {return Err("binding target assigned in event");}
    Ok(target_expr)
}
pub fn validate_binding_script_shape(script:&str,field:&str)->Result<(), &'static str>{binding_target_expression(script,field).map(|_|())}

/// Generate the same narrow formula as WebView, retaining all other script
/// lines. The caller must separately validate source availability and compile
/// the candidate rig; this function does not publish or modify project data.
pub fn compile_binding_script(script:&str,field:&str,source:&str,base:f64,parent:bool)->Result<(String,Option<crate::parser::Expr>), &'static str>{
    let old=binding_target_expression(script,field)?;
    if !base.is_finite()||base.abs()>1_000_000.||(matches!(field,"sizeX"|"sizeY"|"opacity")&&base==0.){return Err("invalid binding base");}
    let watch=format!("base_bound_{field}");let multiply=matches!(field,"sizeX"|"sizeY"|"opacity");let value=if field=="opacity"{format!("limit({watch}, 0, 1)")}else{watch.clone()};
    let fallback=if parent{"inherit"}else if multiply{"1"}else{"0"};
    let expression=|rhs:&str|if field=="layer" {watch.clone()}else if multiply{format!("({rhs}) * (({value}) / ({base}))")}else{format!("({rhs}) + (({watch}) - ({base}))")};
    if old.is_none(){return Ok((format!("{script}\n{field} = {}\n{watch} = {source}",expression(fallback)),None));}
    let mut replaced=false;let mut lines=Vec::new();
    for line in script.split('\n') {
        let rest=line.trim_start();let end=rest.bytes().take_while(|c|c.is_ascii_alphanumeric()||*c==b'_').count();
        if &rest[..end]==field && rest[end..].trim_start().starts_with('=') {
            if replaced{return Err("ambiguous binding line");}
            let after=rest[end..].trim_start().strip_prefix('=').ok_or("invalid binding line")?;
            let (rhs,comment)=match after.split_once("//"){Some((rhs,c))=>(rhs.trim(),Some(c)),None=>(after.trim(),None)};
            if rhs.is_empty(){return Err("invalid binding line");}let indent=&line[..line.len()-rest.len()];
            let suffix=comment.map(|c|format!(" //{c}")).unwrap_or_default();
            lines.push(format!("{indent}{field} = {}{suffix}",expression(rhs)));replaced=true;
        }else{lines.push(line.to_owned());}
    }
    if !replaced{return Err("missing binding line");}lines.push(format!("{watch} = {source}"));Ok((lines.join("\n"),old))
}

// All intermediate changes are confined to the caller's cloned instance.
fn add_binding_to_instance(item:&mut Instance,object_id:&str,field:&str,source:&str,expected:Option<&InputBindingOrigin>)->Result<(),Error>{
    let index=item.preset.objects.iter().position(|o|o.id==object_id).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
    let object=&item.preset.objects[index];let before=object.base.clone();let old_script=object.script.clone();let old_watch=object.watch.clone();
    let prepared=item.rig.prepare_input_binding(object_id,field,&before,&old_script,source,&old_watch).map_err(Error::InvalidBaseUpdate)?;
    if let Some(origin)=expected {if prepared.old_param_expr!=origin.old_param_expr || prepared.param_expr!=origin.param_expr || prepared.local_expr!=origin.local_expr {return Err(Error::InvalidBaseUpdate("binding reordering changes retained expression identity".into()));}}
    let origin=InputBindingOrigin{field:field.into(),source:source.into(),base:before,old_script,old_watch,new_watch:prepared.watch.clone(),script:prepared.script.clone(),old_param_expr:prepared.old_param_expr.clone(),param_expr:prepared.param_expr.clone(),local_expr:prepared.local_expr.clone()};
    let script=prepared.script.clone();let watch=prepared.watch.clone();item.rig.install_input_binding(prepared).map_err(Error::InvalidBaseUpdate)?;
    item.preset.objects[index].script=script;item.preset.objects[index].watch=watch;item.input_binding_origins.entry(object_id.to_owned()).or_default().push(origin);Ok(())
}
fn remove_top_binding(item:&mut Instance,object_id:&str)->Result<InputBindingOrigin,Error>{
    let index=item.preset.objects.iter().position(|o|o.id==object_id).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
    let origin=item.input_binding_origins.get(object_id).and_then(|s|s.last()).cloned().ok_or_else(||Error::InvalidBaseUpdate("binding origin unavailable".into()))?;
    let object=&item.preset.objects[index];if object.base!=origin.base || object.script!=origin.script || object.watch!=origin.new_watch{return Err(Error::StaleBaseUpdate(object_id.into()));}
    let patch=item.rig.prepare_remove_input_binding(object_id,&origin.field,&origin.base,&origin.script,&origin.new_watch,&origin.old_script,&origin.old_watch,origin.old_param_expr.clone()).map_err(Error::InvalidBaseUpdate)?;
    item.rig.install_remove_input_binding(patch);item.preset.objects[index].script=origin.old_script.clone();item.preset.objects[index].watch=origin.old_watch.clone();
    let origins=item.input_binding_origins.get_mut(object_id).expect("prechecked origin");origins.pop();if origins.is_empty(){item.input_binding_origins.remove(object_id);}Ok(origin)
}

#[derive(Default)]
pub struct Instances {
    next_id: u64,
    items: HashMap<InstanceId, Instance>,
}

impl Instances {
    pub fn new() -> Self { Self::default() }
    pub fn create(&mut self, preset: RigPreset) -> Result<InstanceId, Error> {
        let rig = Rig::new(preset.clone()).map_err(Error::InvalidPreset)?;
        let next = self.next_id.checked_add(1).ok_or(Error::IdExhausted)?;
        let id=InstanceId(next);
        self.items.insert(id, Instance { preset, rig, mode:Mode::Stopped, last_tick:None, input_binding_origins:HashMap::new(), rebase:false });
        self.next_id=next;
        Ok(id)
    }
    /// Create an isolated copy of one live instance, including time, physics,
    /// event edges and runtime history. A fork is only a speculative snapshot:
    /// publishing it requires the caller to guard against *all* live changes,
    /// including input, time, pause/resume and project/scene revisions.
    /// Expressions are shared immutably, while mutable state is independent.
    pub fn fork(&self,id:InstanceId)->Result<Instances,Error> {
        let instance=self.items.get(&id).ok_or(Error::MissingInstance)?.clone();
        let mut items=HashMap::new();items.insert(id,instance);
        Ok(Instances{next_id:id.0,items})
    }
    pub fn mode(&self, id: InstanceId) -> Result<Mode, Error> {
        self.items.get(&id).map(|item|item.mode).ok_or(Error::MissingInstance)
    }
    pub fn play(&mut self, id: InstanceId) -> Result<(), Error> {
        let item=self.items.get_mut(&id).ok_or(Error::MissingInstance)?;
        if item.mode==Mode::Paused { item.rebase=true; }
        item.mode=Mode::Playing;
        Ok(())
    }
    pub fn pause(&mut self, id: InstanceId) -> Result<(), Error> {
        let item=self.items.get_mut(&id).ok_or(Error::MissingInstance)?;
        if item.mode==Mode::Stopped { return Err(Error::CannotPauseStopped); }
        item.mode=Mode::Paused;
        Ok(())
    }
    /// Apply validated base poses to one existing rig without resetting its
    /// clock, event history, physics or input edges. This is deliberately not
    /// a renderer transaction; callers must stage scene/GPU changes separately.
    /// Both the live rig and the preset used by `stop` are updated together.
    pub fn update_bases(&mut self,id:InstanceId,updates:&[BaseUpdate])->Result<(),Error> {
        let item=self.items.get_mut(&id).ok_or(Error::MissingInstance)?;
        let indices:HashMap<&str,usize>=item.preset.objects.iter().enumerate().map(|(i,o)|(o.id.as_str(),i)).collect();
        let mut seen=std::collections::HashSet::new();let mut targets=Vec::with_capacity(updates.len());
        for update in updates {
            let index=*indices.get(update.id.as_str()).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
            if !seen.insert(update.id.as_str()){return Err(Error::InvalidBaseUpdate("duplicate object".into()));}
            let b=&update.base;if [b.x,b.y,b.rotation,b.size_x,b.size_y,b.skew_x,b.skew_y,b.opacity,b.visible,b.layer].iter().any(|v|!v.is_finite()) {return Err(Error::InvalidBaseUpdate("nonfinite base".into()));}
            if let Some(origins)=item.input_binding_origins.get(&update.id) {
                let current=&item.preset.objects[index].base;
                for origin in origins {
                let bound_value=|base:&BasePose|match origin.field.as_str(){"x"=>base.x,"y"=>base.y,"rotation"=>base.rotation,"sizeX"=>base.size_x,"sizeY"=>base.size_y,"skewX"=>base.skew_x,"skewY"=>base.skew_y,"opacity"=>base.opacity,"layer"=>base.layer,_=>f64::NAN};
                if *current!=origin.base || bound_value(current)!=bound_value(b){return Err(Error::InvalidBaseUpdate("bound field update requires recompilation".into()));}
                }
            }
            targets.push(index);
        }
        for (index,update) in targets.into_iter().zip(updates) {
            item.preset.objects[index].base=update.base.clone();
            if let Some(origins)=item.input_binding_origins.get_mut(&update.id){for origin in origins {origin.base=update.base.clone();}}
        }
        item.rig.update_base(updates);Ok(())
    }
    /// Reject stale or invalid batches before touching the current rig. This
    /// guards against out-of-order edit preparation; it is still rig-only.
    pub fn compare_and_update_bases(&mut self,id:InstanceId,changes:&[BaseChange])->Result<(),Error> {
        let item=self.items.get(&id).ok_or(Error::MissingInstance)?;
        let by_id:HashMap<&str,&BasePose>=item.preset.objects.iter().map(|o|(o.id.as_str(),&o.base)).collect();
        let mut seen=std::collections::HashSet::new();let mut updates=Vec::with_capacity(changes.len());
        for c in changes {
            if !seen.insert(c.id.as_str()){return Err(Error::InvalidBaseUpdate("duplicate object".into()));}
            let current=by_id.get(c.id.as_str()).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
            if **current!=c.before{return Err(Error::StaleBaseUpdate(c.id.clone()));}
            updates.push(BaseUpdate{id:c.id.clone(),base:c.after.clone()});
        }
        self.update_bases(id,&updates)
    }
    /// Apply a validated literal layer change to this rig without recompiling
    /// unrelated expressions or resetting clock, events, inputs or physics.
    /// Stale or unsupported edits leave both current rig and stop preset intact.
    pub fn compare_and_update_literal_layer(&mut self,id:InstanceId,change:&LiteralLayerChange)->Result<(),Error>{
        let original=self.items.get(&id).ok_or(Error::MissingInstance)?;let mut item=original.clone();
        let index=item.preset.objects.iter().position(|o|o.id==change.id).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
        let object=&item.preset.objects[index];let origins=item.input_binding_origins.get(&change.id);
        let authored=origins.and_then(|s|s.first()).map(|o|o.old_script.as_str()).unwrap_or(&object.script);
        if object.base!=change.before || authored!=change.before_script{return Err(Error::StaleBaseUpdate(change.id.clone()));}
        if origins.is_some_and(|s|s.iter().any(|o|o.field=="layer")){return Err(Error::InvalidBaseUpdate("bound layer requires binding removal".into()));}
        let old_script=object.script.clone();
        let new_script=if origins.is_some(){crate::literal_layer::rebase_existing(&old_script,&change.before_script,&change.after_script,change.after.layer).map_err(|e|Error::InvalidBaseUpdate(e.into()))?}else{change.after_script.clone()};
        let prepared=item.rig.prepare_literal_layer(&change.id,&change.before,&change.after,&old_script,&new_script,origins.is_some()).map_err(Error::InvalidBaseUpdate)?;
        if let Some(origins)=item.input_binding_origins.get_mut(&change.id){for origin in origins {
            origin.old_script=crate::literal_layer::rebase_existing(&origin.old_script,&change.before_script,&change.after_script,change.after.layer).map_err(|e|Error::InvalidBaseUpdate(e.into()))?;
            origin.script=crate::literal_layer::rebase_existing(&origin.script,&change.before_script,&change.after_script,change.after.layer).map_err(|e|Error::InvalidBaseUpdate(e.into()))?;
            origin.base=change.after.clone();
        }}
        item.rig.install_literal_layer(prepared).map_err(Error::InvalidBaseUpdate)?;item.preset.objects[index].script=new_script;item.preset.objects[index].base=change.after.clone();
        *self.items.get_mut(&id).ok_or(Error::MissingInstance)?=item;Ok(())
    }
    /// Experimental rig-only update, not a general binding hot reload: only an
    /// script without conflicting target writes may bind a supported transform
    /// to one validated input source, including on a child object. The caller
    /// must verify that the named live adapter actually provides this source. Call on
    /// an isolated fork; the caller must guard and stage scene, GPU, history,
    /// input queues and time separately. No project data or files are changed.
    pub fn compare_and_add_input_binding(&mut self,id:InstanceId,object_id:&str,field:&str,before:&BasePose,old_script:&str,source:&str)->Result<(),Error>{
        let original=self.items.get(&id).ok_or(Error::MissingInstance)?;
        let mut candidate=original.clone();
        let object=candidate.preset.objects.iter().find(|o|o.id==object_id).ok_or_else(||Error::InvalidBaseUpdate("unknown object".into()))?;
        let origins=candidate.input_binding_origins.get(object_id);
        let authored=origins.and_then(|s|s.first()).map(|o|o.old_script.as_str()).unwrap_or(&object.script);
        if object.base!=*before || authored!=old_script || origins.is_some_and(|s|s.iter().any(|o|o.field==field)){return Err(Error::StaleBaseUpdate(object_id.into()));}
        add_binding_to_instance(&mut candidate,object_id,field,source,None)?;
        *self.items.get_mut(&id).ok_or(Error::MissingInstance)?=candidate;Ok(())
    }
    /// Restore one origin, temporarily removing and then re-applying later
    /// bindings on an isolated clone. Unchanged expressions must remain exactly
    /// equal including parser call IDs; otherwise the entire operation fails.
    pub fn compare_and_remove_input_binding(&mut self,id:InstanceId,object_id:&str,field:&str,before:&BasePose,old_script:&str,source:&str)->Result<(),Error>{
        let original=self.items.get(&id).ok_or(Error::MissingInstance)?;let mut candidate=original.clone();
        let origins=candidate.input_binding_origins.get(object_id).ok_or_else(||Error::InvalidBaseUpdate("binding origin unavailable".into()))?;
        let target=origins.iter().position(|o|o.field==field && o.source==source).ok_or_else(||Error::InvalidBaseUpdate("binding origin unavailable".into()))?;
        if origins.first().map_or(true,|o|o.old_script!=old_script) || origins[target].base!=*before{return Err(Error::StaleBaseUpdate(object_id.into()));}
        let mut later=Vec::new();while candidate.input_binding_origins.get(object_id).map_or(0,Vec::len)>target+1 {later.push(remove_top_binding(&mut candidate,object_id)?);}
        remove_top_binding(&mut candidate,object_id)?;
        for origin in later.into_iter().rev(){add_binding_to_instance(&mut candidate,object_id,&origin.field,&origin.source,Some(&origin))?;}
        *self.items.get_mut(&id).ok_or(Error::MissingInstance)?=candidate;Ok(())
    }
    /// Recreate only this rig, with no frame emitted. The caller supplies any
    /// desired neutral frame and delivery sequence. Other instances are intact.
    pub fn stop(&mut self, id: InstanceId) -> Result<(), Error> {
        let item=self.items.get_mut(&id).ok_or(Error::MissingInstance)?;
        if item.mode==Mode::Stopped { return Ok(()); }
        let rig=Rig::new(item.preset.clone()).map_err(Error::InvalidPreset)?;
        item.rig=rig;item.mode=Mode::Stopped;item.last_tick=None;item.rebase=false;
        Ok(())
    }
    pub fn remove(&mut self, id: InstanceId) -> Result<(), Error> {
        self.items.remove(&id).map(|_|()).ok_or(Error::MissingInstance)
    }
    pub fn tick(&mut self, id: InstanceId, now:f64, inputs:InputValues) -> Result<Option<Frame>, Error> {
        let item=self.items.get_mut(&id).ok_or(Error::MissingInstance)?;
        if !now.is_finite() || now < 0.0 { return Err(Error::InvalidTime); }
        if item.last_tick.is_some_and(|last|now<last) { return Err(Error::TimeWentBackwards); }
        if item.mode!=Mode::Playing { return Ok(None); }
        if item.rebase {
            // The paused tick updates previous scalar inputs and last_now, but
            // does not advance physics or execute events. The following tick
            // consumes the latest values with dt=0 and preserves prior state.
            let _=item.rig.tick(now,inputs.clone(),true,false,None);
            item.rebase=false;
        }
        item.last_tick=Some(now);
        Ok(Some(item.rig.tick(now,inputs,false,false,None)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn preset() -> RigPreset {
        serde_json::from_value(json!({"objects":[{"id":"o","script":"x = time\ny = mouse.x"}]})).unwrap()
    }
    fn input(x:f64)->InputValues {
        let mut v=InputValues::default();v.values.insert("mouse.x".into(),x);v
    }
    #[test]
    fn bound_unrelated_base_change_rebases_origin_without_changing_formula(){
        let p:RigPreset=serde_json::from_value(json!({"objects":[{"id":"o","script":"y = time","base":{"x":10,"y":0,"sizeX":1,"sizeY":1}}]})).unwrap();
        let mut instances=Instances::new();let id=instances.create(p).unwrap();instances.play(id).unwrap();
        let original=BasePose{x:10.,..Default::default()};instances.compare_and_add_input_binding(id,"o","x",&original,"y = time","mouse.x").unwrap();
        let mut changed=original.clone();changed.y=7.;instances.compare_and_update_bases(id,&[BaseChange{id:"o".into(),before:original.clone(),after:changed.clone()}]).unwrap();
        let mut bad=changed.clone();bad.x=11.;assert!(instances.compare_and_update_bases(id,&[BaseChange{id:"o".into(),before:changed.clone(),after:bad}]).is_err());
        assert!(instances.compare_and_remove_input_binding(id,"o","x",&original,"y = time","mouse.x").is_err());
        instances.tick(id,0.,input(20.)).unwrap();let f=instances.tick(id,1.,input(20.)).unwrap().unwrap();assert_eq!(f.objects["o"]["x"],10.);assert_eq!(f.objects["o"]["y"],1.);
        instances.compare_and_remove_input_binding(id,"o","x",&changed,"y = time","mouse.x").unwrap();
        instances.compare_and_add_input_binding(id,"o","x",&changed,"y = time","mouse.x").unwrap();
        instances.compare_and_update_bases(id,&[BaseChange{id:"o".into(),before:changed.clone(),after:original.clone()}]).unwrap();
        instances.compare_and_remove_input_binding(id,"o","x",&original,"y = time","mouse.x").unwrap();
    }
    #[test]
    fn independent_pause_resume_and_stop_preserve_other_instances() {
        let mut s=Instances::new();let a=s.create(preset()).unwrap();let b=s.create(preset()).unwrap();
        s.play(a).unwrap();s.play(b).unwrap();
        s.tick(a,0.,input(0.)).unwrap();s.tick(b,0.,input(0.)).unwrap();
        assert_eq!(s.tick(a,1.,input(0.)).unwrap().unwrap().time,1.);
        s.pause(a).unwrap();assert!(s.tick(a,10.,input(3.)).unwrap().is_none());
        assert_eq!(s.tick(b,10.,input(4.)).unwrap().unwrap().time,10.);
        s.play(a).unwrap();let resumed=s.tick(a,10.,input(5.)).unwrap().unwrap();
        assert_eq!(resumed.time,1.);assert_eq!(resumed.dt,0.);assert_eq!(resumed.objects["o"]["y"],5.);
        assert_eq!(s.tick(a,11.,input(5.)).unwrap().unwrap().time,2.);
        s.stop(a).unwrap();assert_eq!(s.mode(a),Ok(Mode::Stopped));
        assert_eq!(s.tick(b,11.,input(4.)).unwrap().unwrap().time,11.);
        s.play(a).unwrap();let fresh=s.tick(a,12.,input(5.)).unwrap().unwrap();
        assert_eq!(fresh.time,0.);assert_eq!(fresh.seq,1);
    }
    #[test]
    fn scalar_input_change_while_paused_does_not_replay_edge() {
        let mut cfg=preset();cfg.globals="event click() { mouse.left.up }\non click {\n a = a + 1\n}".into();
        let mut s=Instances::new();let id=s.create(cfg).unwrap();s.play(id).unwrap();
        let values=|n|{let mut x=input(0.);x.values.insert("mouse.left".into(),n);x};
        s.tick(id,0.,values(0.)).unwrap();
        assert_eq!(s.tick(id,0.1,values(1.)).unwrap().unwrap().globals["a"],1.);
        s.tick(id,0.2,values(0.)).unwrap();s.pause(id).unwrap();s.play(id).unwrap();
        assert_eq!(s.tick(id,3.,values(1.)).unwrap().unwrap().globals["a"],1.);
        s.tick(id,3.1,values(0.)).unwrap();
        assert_eq!(s.tick(id,3.2,values(1.)).unwrap().unwrap().globals["a"],2.);
    }
    #[test]
    fn physics_pose_stays_frozen_across_pause() {
        let mut cfg=preset();
        cfg.physics=serde_json::from_value(json!([{
            "name":"physics.tail","gainX":100,"gainRotation":45,
            "x":[{"param":"mouse.x","min":-1,"max":1,"weight":1,"mode":"sum"}],
            "nodes":[{"name":"tip","length":60,"rest":30,"stiffness":30,"damping":6,"output":"angle"}]
        }])).unwrap();
        let mut s=Instances::new();let id=s.create(cfg).unwrap();s.play(id).unwrap();
        s.tick(id,0.,input(0.)).unwrap();let before=s.tick(id,0.1,input(1.)).unwrap().unwrap();
        s.pause(id).unwrap();s.play(id).unwrap();let after=s.tick(id,20.,input(1.)).unwrap().unwrap();
        assert_eq!(before.physics["physics.tail"][1].x,after.physics["physics.tail"][1].x);
        assert_eq!(after.dt,0.);assert_eq!(after.time,before.time);
    }
    #[test]
    fn base_updates_preserve_event_history_clock_pause_and_stop_baseline() {
        let mut cfg=preset();cfg.globals="event click() { mouse.left.up }\non click {\n a = a + 1\n}".into();
        let mut s=Instances::new();let id=s.create(cfg).unwrap();s.play(id).unwrap();
        let values=|n|{let mut v=input(0.);v.values.insert("mouse.left".into(),n);v};
        s.tick(id,0.,values(0.)).unwrap();let before=s.tick(id,1.,values(1.)).unwrap().unwrap();assert_eq!(before.globals["a"],1.);
        let base=crate::BasePose{x:25.,rotation:45.,..Default::default()};let update=BaseUpdate{id:"o".into(),base};
        s.update_bases(id,&[update]).unwrap();let after=s.tick(id,2.,values(1.)).unwrap().unwrap();
        assert_eq!(after.time,2.);assert_eq!(after.seq,before.seq+1);assert_eq!(after.globals["a"],1.);
        assert_eq!(s.items[&id].preset.objects[0].base.x,25.);
        s.pause(id).unwrap();s.update_bases(id,&[BaseUpdate{id:"o".into(),base:crate::BasePose{x:37.,..Default::default()}}]).unwrap();
        assert_eq!(s.mode(id),Ok(Mode::Paused));s.play(id).unwrap();let resumed=s.tick(id,5.,values(1.)).unwrap().unwrap();assert_eq!(resumed.time,2.);assert_eq!(resumed.globals["a"],1.);
        s.stop(id).unwrap();assert_eq!(s.items[&id].preset.objects[0].base.x,37.);
    }
    #[test]
    fn fork_preserves_timed_event_and_physics_without_mutating_live_instance(){
        let mut cfg=preset();
        cfg.globals="event speak() { mic.talking > 0.5 in 0.3 }\non speak {\n ticks = ticks + 1\n}".into();
        cfg.physics=serde_json::from_value(json!([{
            "name":"physics.tail","gainX":100,"x":[{"param":"mouse.x","weight":1,"mode":"sum"}],
            "nodes":[{"name":"tip","length":60,"rest":30,"stiffness":30,"damping":6,"output":"angle"}]
        }])).unwrap();
        let values=|x|{let mut v=input(x);v.values.insert("mic.talking".into(),1.);v};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
        live.tick(id,0.,values(0.)).unwrap();live.tick(id,0.2,values(1.)).unwrap();
        let mut candidate=live.fork(id).unwrap();
        let before=BasePose::default();let after=BasePose{x:25.,..before.clone()};
        candidate.compare_and_update_bases(id,&[BaseChange{id:"o".into(),before:before.clone(),after:after.clone()}]).unwrap();
        let staged=candidate.tick(id,0.4,values(1.)).unwrap().unwrap();
        let current=live.tick(id,0.4,values(1.)).unwrap().unwrap();
        assert_eq!(staged.time,current.time);assert_eq!(staged.seq,current.seq);
        assert_eq!(staged.globals["ticks"],1.);assert_eq!(current.globals["ticks"],1.);
        assert_eq!(staged.physics["physics.tail"][1].x,current.physics["physics.tail"][1].x);
        assert_eq!(live.items[&id].preset.objects[0].base,before);assert_eq!(candidate.items[&id].preset.objects[0].base,after);
        candidate.tick(id,0.8,values(0.)).unwrap();
        assert!(live.tick(id,0.5,values(1.)).is_ok());
        live.pause(id).unwrap();let mut paused=live.fork(id).unwrap();
        assert_eq!(paused.mode(id),Ok(Mode::Paused));paused.play(id).unwrap();
        assert_eq!(paused.tick(id,5.,values(1.)).unwrap().unwrap().dt,0.);
        assert_eq!(live.mode(id),Ok(Mode::Paused));
        live.remove(id).unwrap();assert!(matches!(live.fork(id),Err(Error::MissingInstance)));
    }
    #[test]
    fn compare_and_update_rejects_stale_candidates_atomically(){
        let mut cfg=preset();let mut second=cfg.objects[0].clone();second.id="other".into();cfg.objects.push(second);
        let mut s=Instances::new();let id=s.create(cfg).unwrap();s.play(id).unwrap();s.tick(id,0.,input(0.)).unwrap();
        let before=crate::BasePose::default();let after=crate::BasePose{x:5.,..before.clone()};
        let first=BaseChange{id:"o".into(),before:before.clone(),after:after.clone()};s.compare_and_update_bases(id,&[first.clone()]).unwrap();
        let stale=BaseChange{id:"o".into(),before:before.clone(),after:crate::BasePose{x:10.,..before.clone()}};
        let other=BaseChange{id:"other".into(),before:before.clone(),after:after.clone()};
        assert_eq!(s.compare_and_update_bases(id,&[other.clone(),stale]),Err(Error::StaleBaseUpdate("o".into())));
        assert_eq!(s.items[&id].preset.objects[0].base,after);assert_eq!(s.items[&id].preset.objects[1].base,before);
        assert!(s.compare_and_update_bases(id,&[other.clone(),other]).is_err());
        assert_eq!(s.tick(id,1.,input(0.)).unwrap().unwrap().time,1.);
    }
    #[test]
    fn literal_layer_patch_preserves_live_history_forks_and_stop_baseline(){
        let mut cfg=preset();cfg.objects[0].script="x = time\nlayer = 0".into();
        cfg.globals="event speak() { mic.talking > 0.5 in 0.3 }\non speak {\n ticks = ticks + 1\n}".into();
        cfg.physics=serde_json::from_value(json!([{ "name":"physics.tail","gainX":100,"x":[{"param":"mouse.x","weight":1,"mode":"sum"}],"nodes":[{"name":"tip","length":60,"rest":30,"stiffness":30,"damping":6,"output":"angle"}] }])).unwrap();
        let values=|x|{let mut v=input(x);v.values.insert("mic.talking".into(),1.);v};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values(0.)).unwrap();live.tick(id,0.2,values(1.)).unwrap();
        let mut candidate=live.fork(id).unwrap();let before=BasePose::default();let after=BasePose{layer:3.,..before.clone()};
        let patch=LiteralLayerChange{id:"o".into(),before:before.clone(),after:after.clone(),before_script:"x = time\nlayer = 0".into(),after_script:"x = time\nlayer = 3".into()};
        let mut bad=patch.clone();bad.after_script="x = time + 1\nlayer = 3".into();assert!(candidate.compare_and_update_literal_layer(id,&bad).is_err());
        assert_eq!(candidate.items[&id].preset.objects[0].base,before);assert_eq!(candidate.items[&id].preset.objects[0].script,patch.before_script);
        candidate.compare_and_update_literal_layer(id,&patch).unwrap();assert!(candidate.compare_and_update_literal_layer(id,&patch).is_err());
        let a=candidate.tick(id,0.4,values(1.)).unwrap().unwrap();let b=live.tick(id,0.4,values(1.)).unwrap().unwrap();
        assert_eq!(a.time,b.time);assert_eq!(a.seq,b.seq);assert_eq!(a.globals["ticks"],1.);assert_eq!(a.globals["ticks"],b.globals["ticks"]);
        assert_eq!(a.physics["physics.tail"][1].x,b.physics["physics.tail"][1].x);assert_eq!(a.objects["o"]["x"],b.objects["o"]["x"]);
        assert_eq!(a.objects["o"]["layer"],3.);assert_eq!(b.objects["o"]["layer"],0.);assert_eq!(live.items[&id].preset.objects[0].base,before);
        candidate.stop(id).unwrap();candidate.play(id).unwrap();let restarted=candidate.tick(id,1.,values(0.)).unwrap().unwrap();assert_eq!(restarted.objects["o"]["layer"],3.);
    }
    #[test]
    fn appended_literal_layer_can_be_undone_without_resetting_other_state(){
        let mut cfg=preset();cfg.objects[0].script="y = smooth(mouse.x, 100)".into();
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(0.)).unwrap();live.tick(id,50.,input(1.)).unwrap();let mut control=live.fork(id).unwrap();
        let before=BasePose::default();let after=BasePose{layer:3.,..before.clone()};let original="y = smooth(mouse.x, 100)";
        let forward=LiteralLayerChange{id:"o".into(),before:before.clone(),after:after.clone(),before_script:original.into(),after_script:format!("{original}\nlayer = 3")};
        live.compare_and_update_literal_layer(id,&forward).unwrap();let a=live.tick(id,100.,input(1.)).unwrap().unwrap();let b=control.tick(id,100.,input(1.)).unwrap().unwrap();assert_eq!(a.objects["o"]["y"],b.objects["o"]["y"]);assert_eq!(a.objects["o"]["layer"],3.);
        let reverse=LiteralLayerChange{id:"o".into(),before:after,after:before,before_script:forward.after_script,after_script:original.into()};live.compare_and_update_literal_layer(id,&reverse).unwrap();
        let a=live.tick(id,150.,input(0.)).unwrap().unwrap();let b=control.tick(id,150.,input(0.)).unwrap().unwrap();assert_eq!(a.objects,b.objects);assert_eq!(a.time,b.time);assert_eq!(live.items[&id].preset.objects[0].script,original);
        live.stop(id).unwrap();live.play(id).unwrap();let frame=live.tick(id,200.,input(0.)).unwrap().unwrap();assert_eq!(frame.objects["o"]["layer"],0.);
    }
    #[test]
    fn simple_mouse_binding_on_fork_preserves_clock_events_physics_and_stop_preset(){
        let mut cfg=preset();cfg.objects[0].script="".into();cfg.objects[0].base.x=10.;
        cfg.globals="event speak() { mic.talking > 0.5 in 300 }\non speak {\n ticks = ticks + 1\n}".into();
        cfg.physics=serde_json::from_value(json!([{ "name":"physics.tail","gainX":100,"x":[{"param":"mouse.x","weight":1,"mode":"sum"}],"nodes":[{"name":"tip","length":60,"rest":30,"stiffness":30,"damping":6,"output":"angle"}] }])).unwrap();
        let values=|x|{let mut v=input(x);v.values.insert("mic.talking".into(),1.);v};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values(10.)).unwrap();live.tick(id,200.,values(20.)).unwrap();
        let before=BasePose{x:10.,..BasePose::default()};let mut candidate=live.fork(id).unwrap();let mut stale=before.clone();stale.x=11.;
        assert!(candidate.compare_and_add_input_binding(id,"o","x",&stale,"","mouse.x").is_err());assert_eq!(candidate.items[&id].preset.objects[0].script,"");
        candidate.compare_and_add_input_binding(id,"o","x",&before,"","mouse.x").unwrap();assert!(candidate.compare_and_add_input_binding(id,"o","x",&before,"","mouse.x").is_err());
        let a=candidate.tick(id,400.,values(27.)).unwrap().unwrap();let b=live.tick(id,400.,values(27.)).unwrap().unwrap();
        assert!(a.diagnostics.is_empty(),"{:?}",a.diagnostics);assert_eq!(a.time,b.time);assert_eq!(a.seq,b.seq);assert_eq!(a.globals["ticks"],1.);assert_eq!(a.globals["ticks"],b.globals["ticks"]);
        assert_eq!(a.physics["physics.tail"][1].x,b.physics["physics.tail"][1].x);assert_eq!(a.objects["o"]["x"],17.);assert_eq!(a.vars["o"]["base_bound_x"],27.);assert_eq!(b.objects["o"]["x"],0.);
        assert_eq!(live.items[&id].preset.objects[0].script,"");candidate.stop(id).unwrap();candidate.play(id).unwrap();let restarted=candidate.tick(id,500.,values(22.)).unwrap().unwrap();assert_eq!(restarted.objects["o"]["x"],12.);assert_eq!(restarted.vars["o"]["base_bound_x"],22.);
    }
    #[test]
    fn simple_mouse_binding_remove_and_readd_preserves_unrelated_runtime(){
        let mut cfg=preset();cfg.objects[0].script="".into();cfg.objects[0].base.x=10.;cfg.objects[0].watch=vec!["base_bound_x".into(),"other".into()];
        cfg.globals="event speak() { mic.talking > 0.5 in 300 }\non speak {\n ticks = ticks + 1\n}".into();
        let values=|x|{let mut v=input(x);v.values.insert("mic.talking".into(),1.);v};let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values(10.)).unwrap();
        let before=BasePose{x:10.,..BasePose::default()};assert!(live.compare_and_remove_input_binding(id,"o","x",&before,"","mouse.x").is_err());
        live.compare_and_add_input_binding(id,"o","x",&before,"","mouse.x").unwrap();live.tick(id,200.,values(20.)).unwrap();let mut fork=live.fork(id).unwrap();
        let mut stale=before.clone();stale.x=11.;assert!(fork.compare_and_remove_input_binding(id,"o","x",&stale,"","mouse.x").is_err());
        fork.compare_and_remove_input_binding(id,"o","x",&before,"","mouse.x").unwrap();assert!(fork.compare_and_remove_input_binding(id,"o","x",&before,"","mouse.x").is_err());
        assert_eq!(fork.items[&id].preset.objects[0].script,"");assert_eq!(fork.items[&id].preset.objects[0].watch,["base_bound_x","other"]);
        let a=fork.tick(id,400.,values(27.)).unwrap().unwrap();let b=live.tick(id,400.,values(27.)).unwrap().unwrap();
        assert_eq!(a.time,b.time);assert_eq!(a.seq,b.seq);assert_eq!(a.globals["ticks"],1.);assert_eq!(a.globals["ticks"],b.globals["ticks"]);assert_eq!(a.objects["o"]["x"],0.);assert_eq!(b.objects["o"]["x"],17.);
        fork.compare_and_add_input_binding(id,"o","x",&before,"","mouse.x").unwrap();let c=fork.tick(id,500.,values(22.)).unwrap().unwrap();assert_eq!(c.objects["o"]["x"],12.);assert_eq!(c.vars["o"]["base_bound_x"],22.);
        fork.compare_and_remove_input_binding(id,"o","x",&before,"","mouse.x").unwrap();fork.stop(id).unwrap();fork.play(id).unwrap();let stopped=fork.tick(id,600.,values(22.)).unwrap().unwrap();assert_eq!(stopped.objects["o"]["x"],0.);
    }
    #[test]
    fn mouse_binding_append_keeps_stateful_unrelated_script_nodes(){
        let script="y = smooth(mouse.y, 100)";let mut cfg=preset();cfg.objects[0].script=script.into();cfg.objects[0].base.x=10.;
        let values=|x,y|{let mut v=input(x);v.values.insert("mouse.y".into(),y);v};let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
        live.tick(id,0.,values(10.,0.)).unwrap();live.tick(id,0.2,values(10.,1.)).unwrap();let mut fork=live.fork(id).unwrap();let before=BasePose{x:10.,..BasePose::default()};
        assert!(fork.compare_and_add_input_binding(id,"o","x",&before,"wrong script","mouse.x").is_err());fork.compare_and_add_input_binding(id,"o","x",&before,script,"mouse.x").unwrap();
        let a=fork.tick(id,0.4,values(27.,1.)).unwrap().unwrap();let b=live.tick(id,0.4,values(27.,1.)).unwrap().unwrap();assert_eq!(a.time,b.time);assert_eq!(a.seq,b.seq);assert_eq!(a.objects["o"]["y"],b.objects["o"]["y"]);assert_eq!(a.objects["o"]["x"],17.);
        fork.compare_and_remove_input_binding(id,"o","x",&before,script,"mouse.x").unwrap();assert_eq!(fork.items[&id].preset.objects[0].script,script);let a=fork.tick(id,0.5,values(20.,0.)).unwrap().unwrap();let b=live.tick(id,0.5,values(20.,0.)).unwrap().unwrap();assert_eq!(a.objects["o"]["y"],b.objects["o"]["y"]);assert_eq!(a.objects["o"]["x"],0.);
    }
    #[test]
    fn x_binding_can_follow_mouse_y_and_survive_remove_readd(){
        let mut cfg=preset();cfg.objects[0].script="y = time".into();cfg.objects[0].base.x=10.;let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
        let before=BasePose{x:10.,..BasePose::default()};let values=|y|{let mut input=input(100.);input.values.insert("mouse.y".into(),y);input};
        live.tick(id,0.,values(10.)).unwrap();let mut fork=live.fork(id).unwrap();
        assert!(fork.compare_and_add_input_binding(id,"o","x",&before,"y = time","mouse..left").is_err());
        fork.compare_and_add_input_binding(id,"o","x",&before,"y = time","mouse.y").unwrap();
        assert!(fork.compare_and_remove_input_binding(id,"o","x",&before,"y = time","mouse.x").is_err());
        assert!(fork.compare_and_remove_input_binding(id,"o","x",&before,"wrong script","mouse.y").is_err());
        let f=fork.tick(id,1.,values(15.)).unwrap().unwrap();assert_eq!(f.objects["o"]["x"],5.);assert_eq!(f.vars["o"]["base_bound_x"],15.);assert_eq!(f.objects["o"]["y"],1.);
        fork.compare_and_remove_input_binding(id,"o","x",&before,"y = time","mouse.y").unwrap();let f=fork.tick(id,2.,values(17.)).unwrap().unwrap();assert_eq!(f.objects["o"]["x"],0.);assert_eq!(f.objects["o"]["y"],2.);
        fork.compare_and_add_input_binding(id,"o","x",&before,"y = time","mouse.y").unwrap();fork.stop(id).unwrap();fork.play(id).unwrap();let f=fork.tick(id,3.,values(18.)).unwrap().unwrap();assert_eq!(f.objects["o"]["x"],8.);
    }
    #[test]
    fn y_binding_preserves_other_axis_and_checks_origin_field(){
        for source in ["mouse.x","mouse.y"] {
            let mut cfg=preset();cfg.objects[0].script="x = time".into();cfg.objects[0].base.y=4.;let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();let before=BasePose{y:4.,..BasePose::default()};
            live.tick(id,0.,input(9.)).unwrap();let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","y",&before,"x = time",source).unwrap();
            let mut values=input(11.);values.values.insert("mouse.y".into(),13.);let f=fork.tick(id,1.,values).unwrap().unwrap();assert_eq!(f.objects["o"]["y"],if source=="mouse.x" {7.}else{9.});assert_eq!(f.objects["o"]["x"],1.);
            assert!(fork.compare_and_remove_input_binding(id,"o","x",&before,"","mouse.x").is_err());fork.compare_and_remove_input_binding(id,"o","y",&before,"x = time",source).unwrap();assert_eq!(fork.items[&id].preset.objects[0].script,"x = time");
            let f=fork.tick(id,2.,input(20.)).unwrap().unwrap();assert_eq!(f.objects["o"]["y"],0.);assert_eq!(f.objects["o"]["x"],2.);
        }
    }
    #[test]
    fn rotation_binding_preserves_unrelated_animation_and_origin(){
        for source in ["mouse.x","mouse.y"] {
            let mut cfg=preset();cfg.objects[0].script="x = time".into();cfg.objects[0].base.rotation=15.;let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
            let before=BasePose{rotation:15.,..BasePose::default()};live.tick(id,0.,input(0.)).unwrap();let mut fork=live.fork(id).unwrap();
            fork.compare_and_add_input_binding(id,"o","rotation",&before,"x = time",source).unwrap();let mut inputs=input(35.);inputs.values.insert("mouse.y".into(),45.);
            let f=fork.tick(id,1.,inputs).unwrap().unwrap();let expected=if source=="mouse.x" {35.}else{45.};assert_eq!(f.objects["o"]["rotation"],expected-15.);assert_eq!(f.vars["o"]["base_bound_rotation"],expected);assert_eq!(f.objects["o"]["x"],1.);
            assert!(fork.compare_and_remove_input_binding(id,"o","rotation",&before,"x = time",if source=="mouse.x" {"mouse.y"}else{"mouse.x"}).is_err());
            fork.compare_and_remove_input_binding(id,"o","rotation",&before,"x = time",source).unwrap();let f=fork.tick(id,2.,input(0.)).unwrap().unwrap();assert_eq!(f.objects["o"]["rotation"],0.);assert_eq!(f.objects["o"]["x"],2.);
            fork.compare_and_add_input_binding(id,"o","rotation",&before,"x = time",source).unwrap();fork.stop(id).unwrap();fork.play(id).unwrap();let mut v=input(35.);v.values.insert("mouse.y".into(),45.);let f=fork.tick(id,3.,v).unwrap().unwrap();assert_eq!(f.objects["o"]["rotation"],expected-15.);
        }
    }
    #[test]
    fn scale_bindings_use_ratio_and_reject_zero_base(){
        for (field,base) in [("sizeX",2.),("sizeY",-2.)] {for source in ["mouse.x","mouse.y"] {
            let mut cfg=preset();cfg.objects[0].script="x = time".into();if field=="sizeX"{cfg.objects[0].base.size_x=base;}else{cfg.objects[0].base.size_y=base;}
            let before=cfg.objects[0].base.clone();let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(0.)).unwrap();let mut fork=live.fork(id).unwrap();
            fork.compare_and_add_input_binding(id,"o",field,&before,"x = time",source).unwrap();
            for (t,value) in [(1.,4.),(2.,0.),(3.,-3.)] {let mut v=input(if source=="mouse.x" {value}else{99.});v.values.insert("mouse.y".into(),if source=="mouse.y" {value}else{99.});let f=fork.tick(id,t,v).unwrap().unwrap();assert!((f.objects["o"][field]-value/base).abs()<1e-9);assert_eq!(f.vars["o"][&format!("base_bound_{field}")],value);assert_eq!(f.objects["o"]["x"],t);}
            fork.compare_and_remove_input_binding(id,"o",field,&before,"x = time",source).unwrap();let f=fork.tick(id,4.,input(0.)).unwrap().unwrap();assert_eq!(f.objects["o"][field],1.);assert_eq!(f.objects["o"]["x"],4.);
            fork.compare_and_add_input_binding(id,"o",field,&before,"x = time",source).unwrap();fork.stop(id).unwrap();fork.play(id).unwrap();let mut v=input(4.);v.values.insert("mouse.y".into(),4.);let f=fork.tick(id,5.,v).unwrap().unwrap();assert!((f.objects["o"][field]-4./base).abs()<1e-9);
        }}
        let mut cfg=preset();cfg.objects[0].script="".into();cfg.objects[0].base.size_x=0.;let before=cfg.objects[0].base.clone();let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
        assert!(live.compare_and_add_input_binding(id,"o","sizeX",&before,"","mouse.x").is_err());assert_eq!(live.items[&id].preset.objects[0].script,"");
    }
    #[test]
    fn binding_allows_line_comments_and_rejects_invalid_scripts(){
        for text in ["// @states {metadata}\ny = time // {ignored}","y = time // /* marker */\n// }",""] {assert!(validate_binding_script_shape(text,"x").is_ok(),"{text}");}
        for text in ["on start { x = 1 }", "y = 1 /* block */", "y = 1\n }", "y = 1 */"] {assert!(validate_binding_script_shape(text,"x").is_err(),"{text}");}
        let script="// @states {metadata}\ny = time // { comment }";
        let mut cfg=preset();cfg.objects[0].script=script.into();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(0.)).unwrap();
        let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();
        let frame=fork.tick(id,0.1,input(13.)).unwrap().unwrap();assert!(frame.diagnostics.is_empty(),"{:?}",frame.diagnostics);assert_eq!(frame.objects["o"]["x"],3.);assert_eq!(frame.objects["o"]["y"],0.1);
        fork.compare_and_remove_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();assert_eq!(fork.items[&id].preset.objects[0].script,script);
    }
    #[test]
    fn skew_and_opacity_bindings_match_fresh_rig_and_reverse_without_reset(){
        for field in ["skewX","skewY","opacity"] {
            let script=format!("{field} = {}\ny = time",if field=="opacity"{"0.8"}else{"10"});
            let mut cfg=preset();cfg.objects[0].script=script.clone();let base=cfg.objects[0].base.clone();let value=match field {"skewX"=>base.skew_x,"skewY"=>base.skew_y,_=>base.opacity};
            let (compiled,_)=compile_binding_script(&script,field,"mouse.x",value,false).unwrap();let mut reference=cfg.clone();reference.objects[0].script=compiled;reference.objects[0].watch.push(format!("base_bound_{field}"));
            let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(0.5)).unwrap();
            let mut fresh=Instances::new();let fid=fresh.create(reference).unwrap();fresh.play(fid).unwrap();fresh.tick(fid,0.,input(0.5)).unwrap();
            let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o",field,&base,&script,"mouse.x").unwrap();
            for (time,value) in [(1.,0.5),(2.,2.),(3.,-1.)] {let changed=fork.tick(id,time,input(value)).unwrap().unwrap();let expected=fresh.tick(fid,time,input(value)).unwrap().unwrap();assert!(changed.diagnostics.is_empty(),"{field}: {:?}",changed.diagnostics);assert_eq!(changed.objects,expected.objects,"{field}");}
            fork.compare_and_remove_input_binding(id,"o",field,&base,&script,"mouse.x").unwrap();let restored=fork.tick(id,4.,input(0.)).unwrap().unwrap();let baseline=live.tick(id,4.,input(0.)).unwrap().unwrap();assert_eq!(restored.objects,baseline.objects,"{field}");
        }
    }
    #[test]
    fn literal_target_binding_keeps_expression_and_restores_it_after_stop(){
        for field in ["x","y","rotation","sizeX","sizeY"] {
            let script=format!("  {field} = -2 // retained\non start {{ y = 7 }}");
            // The event must not assign the field being bound.
            let script=if field=="y"{script.replace("y = 7","rotation = 7")}else{script};
            let mut cfg=preset();cfg.objects[0].script=script.clone();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
            let value=match field {"x"=>base.x,"y"=>base.y,"rotation"=>base.rotation,"sizeX"=>base.size_x,"sizeY"=>base.size_y,_=>unreachable!()};
            let (compiled,old)=compile_binding_script(&script,field,"mouse.x",value,false).unwrap();assert_eq!(old.as_ref().and_then(crate::literal_layer::literal),Some(-2.));
            let mut fresh_cfg=cfg.clone();fresh_cfg.objects[0].script=compiled;fresh_cfg.objects[0].watch.push(format!("base_bound_{field}"));
            let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(13.)).unwrap();
            let mut fresh=Instances::new();let fid=fresh.create(fresh_cfg).unwrap();fresh.play(fid).unwrap();fresh.tick(fid,0.,input(13.)).unwrap();
            let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o",field,&base,&script,"mouse.x").unwrap();
            let actual=fork.tick(id,1.,input(13.)).unwrap().unwrap();let expected=fresh.tick(fid,1.,input(13.)).unwrap().unwrap();assert!(actual.diagnostics.is_empty(),"{field}: {:?}",actual.diagnostics);assert_eq!(actual.objects,expected.objects,"{field}");
            fork.stop(id).unwrap();fork.play(id).unwrap();fork.tick(id,2.,input(13.)).unwrap();
            fork.compare_and_remove_input_binding(id,"o",field,&base,&script,"mouse.x").unwrap();let restored=fork.tick(id,3.,input(13.)).unwrap().unwrap();assert_eq!(restored.objects["o"][field],-2.);assert_eq!(fork.items[&id].preset.objects[0].script,script);
        }
        assert!(compile_binding_script("x = time","x","mouse.x",1.,false).is_ok());assert!(compile_binding_script("x = smooth(mouse.x, 100)","x","mouse.x",1.,false).is_ok());
    }
    #[test]
    fn stateless_expression_binding_matches_fresh_rig_and_restores_original(){
        let script="x = time * 2 + 3\ny = time";let mut cfg=preset();cfg.objects[0].script=script.into();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
        let (compiled,_)=compile_binding_script(script,"x","mouse.x",10.,false).unwrap();let mut reference=cfg.clone();reference.objects[0].script=compiled;reference.objects[0].watch.push("base_bound_x".into());
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(15.)).unwrap();
        let mut fresh=Instances::new();let rid=fresh.create(reference).unwrap();fresh.play(rid).unwrap();fresh.tick(rid,0.,input(15.)).unwrap();
        let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();
        let a=fork.tick(id,1.,input(15.)).unwrap().unwrap();let b=fresh.tick(rid,1.,input(15.)).unwrap().unwrap();assert_eq!(a.objects,b.objects);assert_eq!(a.objects["o"]["x"],10.);
        fork.compare_and_remove_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();let a=fork.tick(id,2.,input(15.)).unwrap().unwrap();let b=live.tick(id,2.,input(15.)).unwrap().unwrap();assert_eq!(a.objects,b.objects);assert_eq!(a.objects["o"]["x"],7.);
        for bad in ["x = mouse.x > 0 in 100", "x = smooth(mouse.x > 0 in 100, 20)"] {assert!(compile_binding_script(bad,"x","mouse.x",10.,false).is_err());}
    }
    #[test]
    fn multiple_bindings_can_remove_non_last_without_losing_other_state(){
        let script="x = smooth(mouse.x, 100)\ny = smooth(mouse.y, 100)\nrotation = 10";let mut cfg=preset();cfg.objects[0].script=script.into();let base=cfg.objects[0].base.clone();
        let values=|x:f64,y:f64|{let mut v=input(x);v.values.insert("mouse.y".into(),y);v};
        let mut rig=Instances::new();let id=rig.create(cfg).unwrap();rig.play(id).unwrap();rig.tick(id,0.,values(0.,0.)).unwrap();rig.tick(id,0.05,values(1.,1.)).unwrap();
        rig.compare_and_add_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();rig.compare_and_add_input_binding(id,"o","y",&base,script,"mouse.y").unwrap();
        let mut control=rig.fork(id).unwrap();let prior=rig.tick(id,0.1,values(3.,5.)).unwrap().unwrap();control.tick(id,0.1,values(3.,5.)).unwrap();
        rig.compare_and_remove_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();let after=rig.tick(id,0.15,values(4.,8.)).unwrap().unwrap();let baseline=control.tick(id,0.15,values(4.,8.)).unwrap().unwrap();
        assert_eq!(after.objects["o"]["y"],baseline.objects["o"]["y"]);assert_eq!(after.vars["o"]["base_bound_y"],8.);assert!(!after.vars["o"].contains_key("base_bound_x"));assert!(after.seq>prior.seq);
        assert!(rig.compare_and_remove_input_binding(id,"o","x",&base,script,"mouse.x").is_err());rig.compare_and_add_input_binding(id,"o","x",&base,script,"mouse.y").unwrap();
        let result=rig.tick(id,0.2,values(5.,9.)).unwrap().unwrap();assert_eq!(result.vars["o"]["base_bound_x"],9.);assert_eq!(result.vars["o"]["base_bound_y"],9.);
    }
    #[test]
    fn binding_and_replacement_preserve_smooth_call_state_and_ids(){
        let script="y = smooth(mouse.y, 100)\nx = smooth(mouse.x, 100)";
        let mut cfg=preset();cfg.globals="global_a = 10\nglobal_b = 10".into();cfg.objects[0].script=script.into();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
        let values=|v:f64|{let mut inputs=input(v);inputs.values.insert("mouse.y".into(),v*2.);inputs};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values(0.)).unwrap();let first=live.tick(id,0.05,values(100.)).unwrap().unwrap();assert!(first.objects["o"]["x"]<100.);
        let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,script,"global_a").unwrap();
        let actual=fork.tick(id,0.10,values(100.)).unwrap().unwrap();let expected=live.tick(id,0.10,values(100.)).unwrap().unwrap();assert_eq!(actual.objects,expected.objects);assert!(actual.objects["o"]["x"]<100.);
        fork.compare_and_remove_input_binding(id,"o","x",&base,script,"global_a").unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,script,"global_b").unwrap();
        let actual=fork.tick(id,0.15,values(100.)).unwrap().unwrap();let expected=live.tick(id,0.15,values(100.)).unwrap().unwrap();assert_eq!(actual.objects,expected.objects);
        fork.compare_and_remove_input_binding(id,"o","x",&base,script,"global_b").unwrap();let actual=fork.tick(id,0.20,values(100.)).unwrap().unwrap();let expected=live.tick(id,0.20,values(100.)).unwrap().unwrap();assert_eq!(actual.objects,expected.objects);
        assert!(compile_binding_script("x = smooth(mouse.x > 0 in 100, 20)","x","global_a",10.,false).is_err());
    }
    #[test]
    fn global_binding_rejects_missing_shadowed_and_arbitrary_sources(){
        let mut cfg=preset();cfg.globals="global_value = 20 + time".into();cfg.objects[0].script="y = time".into();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
        let mut live=Instances::new();let id=live.create(cfg.clone()).unwrap();live.play(id).unwrap();live.tick(id,0.,InputValues::default()).unwrap();
        for bad in ["missing", "global_value; x = 99"] {let mut fork=live.fork(id).unwrap();assert!(fork.compare_and_add_input_binding(id,"o","x",&base,"y = time",bad).is_err(),"{bad}");}
        let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,"y = time","global_value").unwrap();let frame=fork.tick(id,1.,InputValues::default()).unwrap().unwrap();assert!(frame.diagnostics.is_empty());assert_eq!(frame.objects["o"]["x"],11.);
        fork.compare_and_remove_input_binding(id,"o","x",&base,"y = time","global_value").unwrap();assert_eq!(fork.tick(id,2.,InputValues::default()).unwrap().unwrap().objects["o"]["x"],0.);
        cfg.objects[0].script="global_value = 99".into();let mut shadow=Instances::new();let sid=shadow.create(cfg).unwrap();assert!(shadow.compare_and_add_input_binding(sid,"o","x",&base,"global_value = 99","global_value").is_err());
    }
    #[test]
    fn input_binding_preserves_timed_event_in_same_object(){
        let script="event speak() { mic.talking > 0.5 in 300 }\non speak {\n y = 7\n}";
        let mut cfg=preset();cfg.objects[0].script=script.into();cfg.objects[0].base.x=10.;let base=cfg.objects[0].base.clone();
        let values=||{let mut v=input(13.);v.values.insert("mic.talking".into(),1.);v};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values()).unwrap();live.tick(id,200.,values()).unwrap();
        let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();
        let changed=fork.tick(id,400.,values()).unwrap().unwrap();let original=live.tick(id,400.,values()).unwrap().unwrap();
        assert!(changed.diagnostics.is_empty(),"{:?}",changed.diagnostics);assert_eq!(changed.time,original.time);assert_eq!(changed.seq,original.seq);assert_eq!(changed.objects["o"]["y"],7.);assert_eq!(changed.objects["o"]["y"],original.objects["o"]["y"]);assert_eq!(changed.objects["o"]["x"],3.);
        fork.compare_and_remove_input_binding(id,"o","x",&base,script,"mouse.x").unwrap();let restored=fork.tick(id,500.,values()).unwrap().unwrap();let original=live.tick(id,500.,values()).unwrap().unwrap();assert_eq!(restored.objects,original.objects);
        for bad in ["on start { x = 1 }","on start { base_bound_x = 2 }","on start { other.x = 1 }"] {assert!(validate_binding_script_shape(bad,"x").is_err());}
    }
    #[test]
    fn child_mouse_bindings_match_fresh_compilation_and_restore_default_inheritance(){
        for field in ["x","y","rotation","sizeX","sizeY"] {
            let mut cfg=preset();cfg.objects[0].parent_id=Some("parent".into());cfg.objects[0].script="".into();
            cfg.objects[0].base.x=10.;cfg.objects[0].base.y=-4.;cfg.objects[0].base.rotation=-10.;cfg.objects[0].base.size_x=2.;cfg.objects[0].base.size_y=-2.;
            let mut parent=cfg.objects[0].clone();parent.id="parent".into();parent.parent_id=None;parent.script="x = time\ny = time * 2\nrotation = 30\nsizeX = 1.5\nsizeY = 0.5".into();cfg.objects.push(parent);
            let base=cfg.objects[0].base.clone();let value=match field {"x"=>base.x,"y"=>base.y,"rotation"=>base.rotation,"sizeX"=>base.size_x,"sizeY"=>base.size_y,_=>unreachable!()};
            let expr=if field=="sizeX"||field=="sizeY" {format!("(inherit) * ((base_bound_{field}) / ({value}))")}else{format!("(inherit) + ((base_bound_{field}) - ({value}))")};
            let mut reference=cfg.clone();reference.objects[0].script=format!("\n{field} = {expr}\nbase_bound_{field} = mouse.x");reference.objects[0].watch=vec![format!("base_bound_{field}")];
            let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,input(5.)).unwrap();
            let mut fresh=Instances::new();let fresh_id=fresh.create(reference).unwrap();fresh.play(fresh_id).unwrap();fresh.tick(fresh_id,0.,input(5.)).unwrap();
            let mut fork=live.fork(id).unwrap();fork.compare_and_add_input_binding(id,"o",field,&base,"","mouse.x").unwrap();
            let changed=fork.tick(id,200.,input(12.)).unwrap().unwrap();let expected=fresh.tick(fresh_id,200.,input(12.)).unwrap().unwrap();
            assert!(changed.diagnostics.is_empty(),"{field}: {:?}",changed.diagnostics);assert_eq!(changed.objects,expected.objects,"{field}");assert_eq!(changed.vars["o"][&format!("base_bound_{field}")],12.);
            fork.compare_and_remove_input_binding(id,"o",field,&base,"","mouse.x").unwrap();
            let restored=fork.tick(id,400.,input(6.)).unwrap().unwrap();let original=live.tick(id,400.,input(6.)).unwrap().unwrap();assert_eq!(restored.objects,original.objects,"{field}");
        }
    }
    #[test]
    fn simple_mouse_binding_rejects_unsupported_target_without_mutating_rig(){
        for (script,parent) in [("x = mouse.x > 0 in 100",None),("x = mouse.x > 0 in 100",Some("other"))] {
            let mut cfg=preset();cfg.objects[0].script=script.into();cfg.objects[0].parent_id=parent.map(str::to_owned);
            if parent.is_some(){let mut parent=cfg.objects[0].clone();parent.id="other".into();parent.parent_id=None;parent.script="".into();cfg.objects.push(parent);}
            let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();
            let before=live.items[&id].preset.objects[0].clone();assert!(live.compare_and_add_input_binding(id,"o","x",&before.base,script,"mouse.x").is_err());
            assert_eq!(live.items[&id].preset.objects[0].script,before.script);assert_eq!(live.items[&id].preset.objects[0].watch,before.watch);
        }
    }
    #[test]
    fn literal_layer_patch_preserves_timed_event_in_same_object(){
        let mut cfg=preset();cfg.objects[0].script="event speak() { mic.talking > 0.5 in 300 }\non speak {\n y = 7\n}\nx = time\nlayer = 0".into();
        let values=||{let mut v=input(0.);v.values.insert("mic.talking".into(),1.);v};
        let mut live=Instances::new();let id=live.create(cfg).unwrap();live.play(id).unwrap();live.tick(id,0.,values()).unwrap();live.tick(id,200.,values()).unwrap();
        let mut fork=live.fork(id).unwrap();let before=BasePose::default();let after=BasePose{layer:4.,..before.clone()};
        let old="event speak() { mic.talking > 0.5 in 300 }\non speak {\n y = 7\n}\nx = time\nlayer = 0";
        let new="event speak() { mic.talking > 0.5 in 300 }\non speak {\n y = 7\n}\nx = time\nlayer = 4";
        let change=LiteralLayerChange{id:"o".into(),before,after,before_script:old.into(),after_script:new.into()};fork.compare_and_update_literal_layer(id,&change).unwrap();
        let a=fork.tick(id,400.,values()).unwrap().unwrap();let b=live.tick(id,400.,values()).unwrap().unwrap();
        assert_eq!(a.time,b.time);assert_eq!(a.seq,b.seq);assert_eq!(a.objects["o"]["y"],7.);assert_eq!(a.objects["o"]["y"],b.objects["o"]["y"]);
        assert_eq!(a.objects["o"]["layer"],4.);assert_eq!(b.objects["o"]["layer"],0.);
    }
    #[test]
    fn literal_layer_patch_rejects_dynamic_or_unrelated_changes_without_mutation(){
        let mut cfg=preset();cfg.objects[0].script="layer = time".into();let mut s=Instances::new();let id=s.create(cfg).unwrap();s.play(id).unwrap();
        let before=BasePose::default();let after=BasePose{layer:2.,..before.clone()};let p=LiteralLayerChange{id:"o".into(),before:before.clone(),after,before_script:"layer = time".into(),after_script:"layer = 2".into()};
        assert!(s.compare_and_update_literal_layer(id,&p).is_err());assert_eq!(s.items[&id].preset.objects[0].script,"layer = time");
        let frame=s.tick(id,1.,input(0.)).unwrap().unwrap();assert_eq!(frame.objects["o"]["layer"],0.);assert_eq!(s.items[&id].preset.objects[0].base,before);
    }
    #[test]
    fn base_update_does_not_reset_physics_or_perturb_other_instances(){
        let mut cfg=preset();cfg.physics=serde_json::from_value(json!([{
            "name":"physics.tail","gainX":100,"x":[{"param":"mouse.x","weight":1,"mode":"sum"}],
            "nodes":[{"name":"tip","length":60,"rest":30,"stiffness":30,"damping":6,"output":"angle"}]
        }])).unwrap();
        let mut s=Instances::new();let a=s.create(cfg.clone()).unwrap();let b=s.create(cfg).unwrap();s.play(a).unwrap();s.play(b).unwrap();
        for (t,x) in [(0.,0.),(0.1,1.),(0.2,1.)] {s.tick(a,t,input(x)).unwrap();s.tick(b,t,input(x)).unwrap();}
        s.update_bases(a,&[BaseUpdate{id:"o".into(),base:crate::BasePose{x:25.,..Default::default()}}]).unwrap();
        let fa=s.tick(a,0.3,input(1.)).unwrap().unwrap();let fb=s.tick(b,0.3,input(1.)).unwrap().unwrap();
        assert_eq!(fa.time,fb.time);assert_eq!(fa.seq,fb.seq);assert_eq!(fa.physics["physics.tail"][1].x,fb.physics["physics.tail"][1].x);
        assert_eq!(s.items[&b].preset.objects[0].base.x,0.);
    }
    #[test]
    fn base_updates_reject_invalid_batch_without_partial_mutation(){
        let mut s=Instances::new();let id=s.create(preset()).unwrap();let good=BaseUpdate{id:"o".into(),base:crate::BasePose{x:5.,..Default::default()}};
        let unknown=BaseUpdate{id:"missing".into(),base:Default::default()};assert!(matches!(s.update_bases(id,&[good.clone(),unknown]),Err(Error::InvalidBaseUpdate(_))));
        assert_eq!(s.items[&id].preset.objects[0].base.x,0.);assert!(s.update_bases(id,&[good.clone(),good]).is_err());
        let bad=BaseUpdate{id:"o".into(),base:crate::BasePose{x:f64::NAN,..Default::default()}};assert!(s.update_bases(id,&[bad]).is_err());
        assert_eq!(s.items[&id].preset.objects[0].base.x,0.);s.play(id).unwrap();assert_eq!(s.tick(id,0.,input(0.)).unwrap().unwrap().time,0.);
    }
    #[test]
    fn invalid_time_and_missing_instance_are_rejected_without_advancing() {
        let mut s=Instances::new();let id=s.create(preset()).unwrap();
        assert_eq!(s.pause(id),Err(Error::CannotPauseStopped));s.play(id).unwrap();
        assert!(matches!(s.tick(id,f64::NAN,input(0.)),Err(Error::InvalidTime)));
        s.tick(id,1.,input(0.)).unwrap();
        assert!(matches!(s.tick(id,0.5,input(0.)),Err(Error::TimeWentBackwards)));
        assert_eq!(s.tick(id,2.,input(0.)).unwrap().unwrap().time,1.);
        s.remove(id).unwrap();assert_eq!(s.mode(id),Err(Error::MissingInstance));
        assert_eq!(s.remove(id),Err(Error::MissingInstance));
    }
    #[test]
    fn instance_ids_do_not_wrap_or_overwrite_existing_instances() {
        let mut s=Instances::new();let first=s.create(RigPreset::default()).unwrap();
        s.next_id=u64::MAX;
        assert_eq!(s.create(RigPreset::default()),Err(Error::IdExhausted));
        assert_eq!(s.mode(first),Ok(Mode::Stopped));
    }
    #[test]
    fn many_instances_have_no_small_fixed_count_limit() {
        let mut s=Instances::new();let ids:Vec<_>=(0..1300).map(|_|s.create(RigPreset::default()).unwrap()).collect();
        s.play(ids[1299]).unwrap();assert!(s.tick(ids[1299],0.,InputValues::default()).unwrap().is_some());
        assert_eq!(s.mode(ids[0]),Ok(Mode::Stopped));
    }
    #[test]
    fn failed_create_does_not_replace_existing_rig() {
        let mut s=Instances::new();let good=s.create(preset()).unwrap();
        let bad:RigPreset=serde_json::from_value(json!({"objects":[{"id":"x"},{"id":"x"}]})).unwrap();
        assert!(matches!(s.create(bad),Err(Error::InvalidPreset(_))));
        s.play(good).unwrap();assert!(s.tick(good,0.,input(0.)).unwrap().is_some());
        let next=s.create(preset()).unwrap();assert_ne!(good,next);
    }
}

/// Parse one scalar expression for a live inspector binding. It cannot inject
/// statements or comments into a generated script. Timers use AST addresses,
/// so they remain unsupported until their state can be relocated safely.
/// Numeric fields the actual runtime recognizes on an object or `state`.
/// This is queried by the experimental bridge instead of maintaining a second
/// list of parameter names and aliases in the UI layer.
pub fn binding_object_parameter(name:&str)->bool {crate::model::Param::parse(name).is_some()}

pub fn binding_expression_references(source:&str)->Result<Vec<String>, &'static str>{
    use crate::parser::Expr;
    if source.is_empty() || source.len()>256 || !source.is_ascii() || source.contains(['\n','\r','\0']) || source.contains("//") || source.contains("/*") || source.contains("*/") {return Err("invalid binding expression");}
    let expr=crate::parser::parse_expression(source).map_err(|_|"invalid binding expression")?;
    fn walk(e:&Expr,refs:&mut Vec<String>)->Result<(),&'static str>{match e {
        Expr::Number(n) if n.is_finite()=>Ok(()),Expr::Number(_)|Expr::Text(_)=>Err("unsupported binding literal"),
        Expr::Name(name)=>{refs.push(name.clone());Ok(())},
        Expr::Member{..}=>{
            fn path(e:&Expr)->Option<String>{match e {Expr::Name(name)=>Some(name.clone()),Expr::Member{expr,name}=>Some(format!("{}.{name}",path(expr)?)),_=>None}}
            let value=path(e).ok_or("binding member requires a named source")?;refs.push(value);Ok(())
        },
        Expr::Unary{expr,..}=>walk(expr,refs),Expr::Binary{left,right,..}=>{walk(left,refs)?;walk(right,refs)},
        Expr::Ternary{condition,yes,no}=>{walk(condition,refs)?;walk(yes,refs)?;walk(no,refs)},
        Expr::Call{args,..}=>{for arg in args{walk(arg,refs)?;}Ok(())},
        Expr::FieldCall{..}|Expr::In{..}=>Err("binding expression requires unsupported retained state"),
    }}
    let mut refs=Vec::new();walk(&expr,&mut refs)?;refs.sort();refs.dedup();Ok(refs)
}

#[cfg(test)] mod inspector_expression_tests {
 use super::binding_expression_references as refs;
 #[test] fn bounded_expression_parser_collects_dependencies_without_script_injection(){
    assert_eq!(refs("mouse.x*200 + global_a").unwrap(),["global_a","mouse.x"]);
    assert_eq!(refs("smooth(mouse.x, 100) + mouse.y").unwrap(),["mouse.x","mouse.y"]);
    assert_eq!(refs("1 + 2").unwrap(),Vec::<String>::new());assert_eq!(refs("physics.tail.tip * 2").unwrap(),["physics.tail.tip"]);
    for text in ["", "mouse.x\nx = 2", "mouse.x; x = 2", "mouse.x // comment", "mouse.x > 0 in 100", "foo..x", "\"text\""] {assert!(refs(text).is_err(),"{text:?}");}
 }
}
