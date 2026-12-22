//! Experimental independent rig instances, without threads or GUI ownership.
//!
//! The caller provides monotonic seconds and latest inputs. This does not run a
//! scheduler, deliver frames, render, own project files, or replace the current
//! native scheduler. Event queues and marks must be scoped by the caller: this
//! primitive cannot distinguish an old event from a new event in those channels.
use crate::{runtime::Rig, Frame, InputValues, RigPreset};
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
}

struct Instance {
    preset: RigPreset,
    rig: Rig,
    mode: Mode,
    last_tick: Option<f64>,
    // Rebase the clock and previous scalar inputs on the first tick after a
    // pause. Do not use reset_clock: it resets more than just elapsed time.
    rebase: bool,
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
        self.items.insert(id, Instance { preset, rig, mode:Mode::Stopped, last_tick:None, rebase:false });
        self.next_id=next;
        Ok(id)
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
