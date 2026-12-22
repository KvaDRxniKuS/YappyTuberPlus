//! Experimental per-window pointer routing and capture; no OS integration.
//!
//! Platform adapters must use stable unique IDs for live targets, forward
//! capture loss/focus loss and create a router per native window. A target ID
//! must not be reused for a different widget while a capture is active.
use std::collections::BTreeMap;
use crate::{Hit, Layout};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Down { pointer: u64, x: f32, y: f32 },
    Move { pointer: u64, x: f32, y: f32 },
    Up { pointer: u64, x: f32, y: f32 },
    Cancel { pointer: u64 },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Down, Move, Up, Cancel, Hover }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Routed {
    pub pointer: u64,
    pub target: u64,
    pub kind: Kind,
    pub position: Option<(f32, f32)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { InvalidPosition, AlreadyCaptured }

#[derive(Default)]
pub struct Router { captures: BTreeMap<u64, u64> }

impl Router {
    /// Capture is established only for an actual target, not a modal blocker.
    /// Captured movement and release continue outside widget/window bounds;
    /// click recognition is deliberately left to the widget layer.
    pub fn route(&mut self, layout: &Layout, input: Input) -> Result<Option<Routed>, Error> {
        let (pointer, pos) = match input {
            Input::Down{pointer,x,y} | Input::Move{pointer,x,y} | Input::Up{pointer,x,y} => {
                if !x.is_finite() || !y.is_finite() { return Err(Error::InvalidPosition); }
                (pointer, Some((x,y)))
            }
            Input::Cancel{pointer} => (pointer, None),
        };
        let hit = || pos.and_then(|(x,y)| match layout.hit_test(x,y) {
            Some(Hit::Target(id)) => Some(id),
            Some(Hit::Blocked(_)) | None => None,
        });
        let (target,kind) = match input {
            Input::Down{..} => {
                if self.captures.contains_key(&pointer) { return Err(Error::AlreadyCaptured); }
                let Some(target)=hit() else { return Ok(None); };
                self.captures.insert(pointer,target);
                (target,Kind::Down)
            }
            Input::Move{..} => match self.captures.get(&pointer).copied() {
                Some(target)=>(target,Kind::Move),
                None=>match hit(){Some(target)=>(target,Kind::Hover),None=>return Ok(None)},
            },
            Input::Up{..} => match self.captures.remove(&pointer) {
                Some(target)=>(target,Kind::Up),None=>return Ok(None),
            },
            Input::Cancel{..} => match self.captures.remove(&pointer) {
                Some(target)=>(target,Kind::Cancel),None=>return Ok(None),
            },
        };
        Ok(Some(Routed{pointer,target,kind,position:pos}))
    }

    /// Call after replacing a layout: cancel captures whose target was removed
    /// or ceased to be interactive. An offscreen/clipped target may remain
    /// captured while a drag is underway. Events are ordered by pointer ID.
    pub fn retain_targets(&mut self, layout: &Layout) -> Vec<Routed> {
        let removed:Vec<_>=self.captures.iter().filter(|(_,target)|!layout.has_target(**target))
            .map(|(&pointer,&target)|(pointer,target)).collect();
        removed.into_iter().map(|(pointer,target)| {
            self.captures.remove(&pointer);
            Routed{pointer,target,kind:Kind::Cancel,position:None}
        }).collect()
    }
    /// Focus loss, window teardown or lost OS capture must cancel all gestures.
    pub fn cancel_all(&mut self) -> Vec<Routed> {
        std::mem::take(&mut self.captures).into_iter().map(|(pointer,target)|
            Routed{pointer,target,kind:Kind::Cancel,position:None}).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node,PointerBehavior,Rect};
    fn node(id:u64,pointer:PointerBehavior,x:f32)->Node {
        Node{id,parent:None,bounds:Rect{x,y:0.,width:10.,height:10.},pointer}
    }
    fn layout(nodes:Vec<Node>)->Layout {
        Layout::new(Rect{x:0.,y:0.,width:100.,height:100.},nodes).unwrap()
    }
    #[test]
    fn capture_survives_outside_moves_and_releases_only_once() {
        let l=layout(vec![node(1,PointerBehavior::Target,0.)]);let mut r=Router::default();
        assert_eq!(r.route(&l,Input::Down{pointer:7,x:5.,y:5.}).unwrap().unwrap().kind,Kind::Down);
        let m=r.route(&l,Input::Move{pointer:7,x:500.,y:500.}).unwrap().unwrap();assert_eq!((m.target,m.kind),(1,Kind::Move));
        assert_eq!(r.route(&l,Input::Up{pointer:7,x:-1.,y:0.}).unwrap().unwrap().kind,Kind::Up);
        assert_eq!(r.route(&l,Input::Up{pointer:7,x:5.,y:5.}),Ok(None));
    }
    #[test]
    fn blocker_and_pass_through_do_not_leak_to_lower_widgets() {
        let l=layout(vec![node(1,PointerBehavior::Target,0.),node(2,PointerBehavior::Block,0.),node(3,PointerBehavior::PassThrough,0.)]);let mut r=Router::default();
        assert_eq!(r.route(&l,Input::Down{pointer:1,x:2.,y:2.}),Ok(None));
        assert_eq!(r.route(&l,Input::Move{pointer:1,x:2.,y:2.}),Ok(None));
        assert_eq!(r.route(&l,Input::Up{pointer:1,x:2.,y:2.}),Ok(None));
    }
    #[test]
    fn layout_change_and_focus_loss_cancel_each_pointer() {
        let l=layout(vec![node(1,PointerBehavior::Target,0.),node(2,PointerBehavior::Target,20.)]);let mut r=Router::default();
        r.route(&l,Input::Down{pointer:9,x:2.,y:2.}).unwrap();r.route(&l,Input::Down{pointer:3,x:22.,y:2.}).unwrap();
        let changed=layout(vec![node(1,PointerBehavior::Target,0.),node(2,PointerBehavior::Block,20.)]);
        assert_eq!(r.retain_targets(&changed),vec![Routed{pointer:3,target:2,kind:Kind::Cancel,position:None}]);
        assert_eq!(r.cancel_all(),vec![Routed{pointer:9,target:1,kind:Kind::Cancel,position:None}]);
        assert!(r.cancel_all().is_empty());
    }
    #[test]
    fn nonfinite_or_duplicate_down_does_not_discard_existing_capture() {
        let l=layout(vec![node(1,PointerBehavior::Target,0.)]);let mut r=Router::default();
        r.route(&l,Input::Down{pointer:1,x:1.,y:1.}).unwrap();
        assert_eq!(r.route(&l,Input::Down{pointer:1,x:1.,y:1.}),Err(Error::AlreadyCaptured));
        assert_eq!(r.route(&l,Input::Up{pointer:1,x:f32::NAN,y:0.}),Err(Error::InvalidPosition));
        assert_eq!(r.route(&l,Input::Cancel{pointer:1}).unwrap().unwrap().kind,Kind::Cancel);
    }
    #[test]
    fn hover_and_multiple_windows_do_not_share_capture() {
        let l=layout(vec![node(1,PointerBehavior::Target,0.)]);let mut a=Router::default();let mut b=Router::default();
        assert_eq!(a.route(&l,Input::Move{pointer:1,x:1.,y:1.}).unwrap().unwrap().kind,Kind::Hover);
        a.route(&l,Input::Down{pointer:1,x:1.,y:1.}).unwrap();
        assert_eq!(b.route(&l,Input::Up{pointer:1,x:1.,y:1.}),Ok(None));
        assert_eq!(a.cancel_all().len(),1);
    }
}
