//! Fixed-step tree solver, owned and advanced exclusively by Rig::tick.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all="camelCase", default)]
pub struct Chain {
    pub bindings:BTreeMap<String,String>,
    pub name: String,
    pub x: Vec<Source>, pub y: Vec<Source>, pub rotation: Vec<Source>,
    pub gain_x: f64, pub gain_y: f64, pub gain_rotation: f64,
    pub nodes: Vec<Node>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Source { pub bindings:BTreeMap<String,String>, pub param:String, pub min:f64, pub max:f64, pub invert:bool, pub weight:f64, pub mode:String }
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all="camelCase", default)]
pub struct Node {
    pub bindings:BTreeMap<String,String>,
    pub parent:Option<String>,
    pub name:String, pub length:f64, pub rest:f64, pub rest_space:String,
    pub min:Option<f64>, pub max:Option<f64>, pub limit_space:String,
    pub stiffness:f64, pub damping:f64, pub output:String, pub output_space:String,
}
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Pose { pub x:f64, pub y:f64, pub angle:f64, pub value:f64 }
#[derive(Debug, Clone, Copy, Default)]
struct Particle { x:f64,y:f64,px:f64,py:f64 }
#[derive(Debug, Clone, Default)]
struct State { root:Pose, nodes:Vec<Particle>, acc:f64, topology:Vec<(String,Option<String>)>, initialized:bool }
#[derive(Debug, Clone, Default)]
pub struct Physics { states:BTreeMap<String,State> }
fn wrap(v:f64)->f64 { (v+180.).rem_euclid(360.)-180. }
fn mix(sources:&[Source],values:&BTreeMap<String,f64>,gain:f64)->f64 {
    let (mut sum,mut avg,mut weights)=(0.,0.,0.);
    for s in sources {
        let raw=match s.param.trim().replace(',',".").parse::<f64>() {
            Ok(v) if v.is_finite()=>v,
            _=>match values.get(&s.param) {Some(v) if v.is_finite()=>*v,_=>continue}
        };
        let mut v=if s.mode=="average" {if s.max>s.min {(2.*(raw-s.min)/(s.max-s.min)-1.).clamp(-1.,1.)}else{0.}}else{raw};
        if s.invert {v= -v;}
        if s.mode=="average" {avg+=v*s.weight;weights+=s.weight.abs();}else{sum+=v*s.weight;}
    }
    sum+if weights>0. {avg/weights*gain}else{0.}
}
fn binding(bindings:&BTreeMap<String,String>,key:&str,values:&BTreeMap<String,f64>)->Option<f64> {
    bindings.get(key).and_then(|source|values.get(source)).copied().filter(|v|v.is_finite())
}
fn resolved_chain(config:&Chain,values:&BTreeMap<String,f64>)->Chain {
    let mut c=config.clone();
    if let Some(v)=binding(&c.bindings,"gainX",values){c.gain_x=v;}
    if let Some(v)=binding(&c.bindings,"gainY",values){c.gain_y=v;}
    if let Some(v)=binding(&c.bindings,"gainRotation",values){c.gain_rotation=v;}
    for source in c.x.iter_mut().chain(c.y.iter_mut()).chain(c.rotation.iter_mut()) {
        if let Some(v)=binding(&source.bindings,"min",values){source.min=v;}
        if let Some(v)=binding(&source.bindings,"max",values){source.max=v;}
        if let Some(v)=binding(&source.bindings,"weight",values){source.weight=v;}
    }
    for n in &mut c.nodes {
        if let Some(v)=binding(&n.bindings,"length",values){n.length=v.clamp(0.01,10000.);}
        if let Some(v)=binding(&n.bindings,"rest",values){n.rest=v.clamp(-180.,180.);}
        if let Some(v)=binding(&n.bindings,"min",values){n.min=Some(v.clamp(-180.,180.));}
        if let Some(v)=binding(&n.bindings,"max",values){n.max=Some(v.clamp(-180.,180.));}
        if let Some(v)=binding(&n.bindings,"stiffness",values){n.stiffness=v.clamp(0.,14400.);}
        if let Some(v)=binding(&n.bindings,"damping",values){n.damping=v.max(0.);}
    }
    c
}
fn tree_order(c:&Chain)->(Vec<usize>,Vec<Option<usize>>) {
    let mut parents:Vec<Option<usize>>=c.nodes.iter().enumerate().map(|(i,n)|n.parent.as_ref().and_then(|name|c.nodes.iter().position(|v|&v.name==name)).filter(|p|*p!=i)).collect();
    let mut order=Vec::new();let mut done=vec![false;c.nodes.len()];
    while order.len()<c.nodes.len() {
        let before=order.len();
        for i in 0..c.nodes.len(){if !done[i]&&parents[i].map_or(true,|p|done[p]){done[i]=true;order.push(i);}}
        if order.len()==before {let i=done.iter().position(|v|!*v).unwrap();parents[i]=None;}
    }
    (order,parents)
}
impl Physics {
    pub fn reset(&mut self) {self.states.clear();}
    pub fn step(&mut self,chains:&[Chain],values:&mut BTreeMap<String,f64>,dt:f64)->BTreeMap<String,Vec<Pose>> {
        let mut poses=BTreeMap::new();
        // Inputs are sampled together before outputs, so ordering chains cannot add feedback.
        let inputs=values.clone();
        for config in chains {
            let resolved=resolved_chain(config,&inputs);let c=&resolved;
            let prefix=format!("__physics_test.{}",c.name);
            let xy=inputs.get(&format!("{}.xyEnabled",prefix)).copied().unwrap_or(0.)>0.;
            let turn=inputs.get(&format!("{}.rotationEnabled",prefix)).copied().unwrap_or(0.)>0.;
            let root=Pose{
                x:if xy {*inputs.get(&format!("{}.x",prefix)).unwrap_or(&0.)}else{mix(&c.x,&inputs,c.gain_x)},
                y:if xy {*inputs.get(&format!("{}.y",prefix)).unwrap_or(&0.)}else{mix(&c.y,&inputs,c.gain_y)},
                angle:if turn {*inputs.get(&format!("{}.rotation",prefix)).unwrap_or(&0.)}else{mix(&c.rotation,&inputs,c.gain_rotation)},value:0.
            };
            let (order,parents)=tree_order(c);
            let topology:Vec<_>=c.nodes.iter().map(|n|(n.name.clone(),n.parent.clone())).collect();
            let state=self.states.entry(c.name.clone()).or_default();
            if !state.initialized || state.topology!=topology || state.nodes.len()!=c.nodes.len() {
                let mut rest=vec![root;c.nodes.len()];
                let mut nodes=vec![Particle::default();c.nodes.len()];
                for &i in &order {let n=&c.nodes[i];let p=parents[i].map_or(root,|j|rest[j]);
                    let angle=if n.rest_space=="world" {n.rest}else{p.angle+n.rest};
                    let x=p.x-angle.to_radians().sin()*n.length;let y=p.y+angle.to_radians().cos()*n.length;
                    rest[i]=Pose{x,y,angle,value:0.};nodes[i]=Particle{x,y,px:x,py:y};
                }
                *state=State{root,nodes,acc:0.,topology,initialized:true};
            }
            // Bound pathological clock jumps, not ordinary frame deltas.
            state.acc+=if dt.is_finite() {dt.clamp(0.,1.)}else{0.};
            let steps=((state.acc+1e-10)*120.).floor() as usize;
            state.acc-=steps as f64/120.;
            for k in 0..steps {
                let t=(k+1) as f64/steps as f64;
                let step_root=Pose{x:state.root.x+(root.x-state.root.x)*t,y:state.root.y+(root.y-state.root.y)*t,angle:state.root.angle+wrap(root.angle-state.root.angle)*t,value:0.};
                let mut step_pose=vec![step_root;c.nodes.len()];
                for &i in &order {
                    let parent=parents[i].map_or(step_root,|j|step_pose[j]);
                    let n=&c.nodes[i];let p=&mut state.nodes[i];
                    let length=n.length.max(0.01);
                    let rest=if n.rest_space=="world" {n.rest}else{parent.angle+n.rest};
                    let tx=parent.x-rest.to_radians().sin()*length;
                    let ty=parent.y+rest.to_radians().cos()*length;
                    let damping=(-n.damping.max(0.)/120.).exp();
                    let stiffness=n.stiffness.clamp(0.,14400.);
                    let x=p.x+(p.x-p.px)*damping+(tx-p.x)*stiffness/14400.;
                    let y=p.y+(p.y-p.py)*damping+(ty-p.y)*stiffness/14400.;
                    let origin=if n.limit_space=="world" {0.}else{parent.angle};
                    let lo=n.min.unwrap_or(-180.).clamp(-180.,180.);
                    let hi=n.max.unwrap_or(180.).clamp(lo,180.);
                    let angle=origin+wrap((parent.x-x).atan2(y-parent.y).to_degrees()-origin).clamp(lo,hi);
                    p.px=p.x;p.py=p.y;p.x=parent.x-angle.to_radians().sin()*length;p.y=parent.y+angle.to_radians().cos()*length;
                    step_pose[i]=Pose{x:p.x,y:p.y,angle,value:0.};
                }
            }
            if steps>0 {state.root=root;}
            let mut pose=vec![state.root;c.nodes.len()+1];
            for &i in &order {
                let n=&c.nodes[i];let p=state.nodes[i];let parent=pose[parents[i].map_or(0,|j|j+1)];
                let absolute=(parent.x-p.x).atan2(p.y-parent.y).to_degrees();
                let angle=wrap(absolute-if n.output_space=="world" {0.}else{parent.angle});
                let rest=if n.rest_space=="world" {n.rest}else{parent.angle+n.rest};
                let origin=if n.limit_space=="world" {0.}else{parent.angle};
                let offset=wrap(absolute-rest);
                // Keep +/-180 endpoints distinct; wrapping them individually loses the upper half.
                let rest_in_limits=wrap(rest-origin);
                let min=n.min.unwrap_or(-180.).clamp(-180.,180.);
                let max=n.max.unwrap_or(180.).clamp(min,180.);
                let low=min-rest_in_limits;
                let high=max-rest_in_limits;
                let value=match n.output.as_str() {
                    "sin"=>angle.to_radians().sin(),"projection"=>n.length*angle.to_radians().sin(),
                    "normalized"=>(if offset<0. {offset/(-low).max(0.001)}else{offset/high.max(0.001)}).clamp(-1.,1.),_=>angle,
                };
                values.insert(format!("{}.{}",c.name,n.name),value);
                pose[i+1]=Pose{x:p.x,y:p.y,angle:absolute,value};
            }
            poses.insert(c.name.clone(),pose);
        }
        poses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chain()->Chain {serde_json::from_value(serde_json::json!({"name":"physics.tail","gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","length":60,"rest":40,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"sin","outputSpace":"parent"}]})).unwrap()}
    #[test] fn configuration_serializes_with_nested_sources_and_nullable_limits() {
        let mut c=chain();
        c.x.push(Source{param:"mouse.x".into(),min:-1.,max:1.,weight:1.,..Source::default()});
        c.nodes[0].min=None;
        let json=serde_json::to_value(&c).unwrap();
        assert_eq!(json["gainX"],100.);
        assert_eq!(json["x"][0]["param"],"mouse.x");
        assert!(json["nodes"][0]["min"].is_null());
        let decoded:Chain=serde_json::from_value(json).unwrap();
        assert_eq!(decoded.name,c.name);
        assert_eq!(decoded.nodes[0].min,None);
    }
    #[test] fn weighted_mix() {
        let sources:Vec<Source>=serde_json::from_value(serde_json::json!([
            {"param":"a","min":0,"max":10,"weight":1,"mode":"average"},
            {"param":"b","min":0,"max":10,"weight":3,"mode":"average"},
            {"param":"a","min":0,"max":10,"weight":1,"mode":"sum"}
        ])).unwrap();
        assert_eq!(mix(&sources,&BTreeMap::from([("a".into(),10.),("b".into(),0.)]),2.),9.);
    }
    #[test] fn literal_rotation_is_degrees_not_normalized_gain() {
        let source=Source{param:"-130".into(),weight:1.,mode:"sum".into(),..Source::default()};
        assert_eq!(mix(&[source],&BTreeMap::new(),45.),-130.);
        let mut c=chain();c.rotation=vec![Source{param:"-130".into(),weight:1.,mode:"sum".into(),..Source::default()}];
        let poses=Physics::default().step(&[c],&mut BTreeMap::new(),0.);
        assert_eq!(poses["physics.tail"][0].angle,-130.);
    }
    #[test] fn fixed_steps_and_output() {
        let run=|fps:usize|{let mut solver=Physics::default();let mut values=BTreeMap::new();for i in 0..=fps {solver.step(&[chain()],&mut values,if i==0 {0.}else{1./fps as f64});}values["physics.tail.tip"]};
        assert!((run(30)-run(120)).abs()<1e-10);
        assert!((run(60)-40_f64.to_radians().sin()).abs()<1e-10);
    }
    #[test] fn normalized_unbounded_endpoints() {
        let mut c=chain();c.nodes[0].output="normalized".into();c.nodes[0].rest=0.;c.nodes[0].min=None;c.nodes[0].max=None;
        let mut physics=Physics::default();let mut values=BTreeMap::new();let poses=physics.step(&[c],&mut values,0.);
        assert_eq!(poses["physics.tail"][1].value,0.);
        physics.reset();assert!(physics.states.is_empty());
    }
    #[test] fn moving_root_has_same_fixed_step_trajectory() {
        let mut c=chain();c.x=vec![Source{param:"input".into(),min:-1.,max:1.,weight:1.,mode:"sum".into(),..Source::default()}];
        c.nodes.push(c.nodes[0].clone());c.nodes[1].name="second".into();c.nodes[1].parent=Some("tip".into());
        let run=|fps:usize| {let mut solver=Physics::default();let mut poses=BTreeMap::new();for i in 0..=fps {
            let mut values=BTreeMap::from([("input".into(),i as f64/fps as f64)]);
            poses=solver.step(&[c.clone()],&mut values,if i==0 {0.}else{1./fps as f64});
        }poses};
        let a=run(30);let b=run(120);
        for (a,b) in a["physics.tail"].iter().zip(b["physics.tail"].iter()) {assert!((a.x-b.x).abs()<1e-8);assert!((a.y-b.y).abs()<1e-8);}
    }
    #[test] fn spaces_and_asymmetric_normalized_output() {
        let mut c=chain();let n=&mut c.nodes[0];n.rest=10.;n.min=Some(-20.);n.max=Some(40.);n.output="normalized".into();
        let mut solver=Physics::default();let mut values=BTreeMap::new();solver.step(&[c.clone()],&mut values,0.);
        // Place the shared particle at +25 degrees: halfway from rest 10 to max 40.
        let state=solver.states.get_mut("physics.tail").unwrap();state.nodes[0].x= -25_f64.to_radians().sin()*60.;state.nodes[0].y=25_f64.to_radians().cos()*60.;
        solver.step(&[c.clone()],&mut values,0.);assert!((values["physics.tail.tip"]-0.5).abs()<1e-9);
        c.nodes[0].rest_space="world".into();c.nodes[0].rest=30.;c.nodes[0].output_space="world".into();c.nodes[0].output="projection".into();
        solver.reset();solver.step(&[c],&mut values,0.);assert!((values["physics.tail.tip"]-30.).abs()<1e-9);
    }
    #[test] fn independent_world_limits_and_parent_output() {
        let mut c=chain();c.rotation=vec![Source{param:"turn".into(),min:-1.,max:1.,weight:1.,mode:"average".into(),..Source::default()}];
        let n=&mut c.nodes[0];n.rest=0.;n.limit_space="world".into();n.min=Some(-20.);n.max=Some(20.);n.output="angle".into();
        let mut solver=Physics::default();let mut values=BTreeMap::from([("turn".into(),1.)]);solver.step(&[c.clone()],&mut values,0.);solver.step(&[c],&mut values,1./120.);
        assert!((values["physics.tail.tip"]+25.).abs()<1e-9);
    }

    #[test] fn test_axes_are_independent() {
        let mut c=chain();c.rotation=vec![Source{param:"turn".into(),min:-1.,max:1.,weight:1.,mode:"average".into(),..Source::default()}];
        let mut solver=Physics::default();let mut values=BTreeMap::from([
            ("turn".into(),1.),("__physics_test.physics.tail.xyEnabled".into(),1.),
            ("__physics_test.physics.tail.x".into(),12.)]);
        let poses=solver.step(&[c.clone()],&mut values,0.);
        assert_eq!(poses["physics.tail"][0].x,12.);assert_eq!(poses["physics.tail"][0].angle,45.);
        solver.reset();values.insert("__physics_test.physics.tail.xyEnabled".into(),0.);
        values.insert("__physics_test.physics.tail.rotationEnabled".into(),1.);
        values.insert("__physics_test.physics.tail.rotation".into(),-30.);
        let poses=solver.step(&[c],&mut values,0.);
        assert_eq!(poses["physics.tail"][0].x,0.);assert_eq!(poses["physics.tail"][0].angle,-30.);
    }

    #[test] fn positive_angle_matches_canvas_rotation_from_down_axis() {
        let mut c=chain();c.nodes[0].rest=30.;c.nodes[0].output="angle".into();
        let mut state=Physics::default();let mut values=BTreeMap::new();
        let pose=state.step(&[c],&mut values,0.);
        assert!((pose["physics.tail"][1].x+30.).abs()<1e-9);
        assert!((values["physics.tail.tip"]-30.).abs()<1e-9);
    }

}

#[cfg(test)] mod binding_tests {
 use super::*;
 #[test] fn numeric_configuration_bindings_resolve_without_recreating_state() {
  let mut chain:Chain=serde_json::from_value(serde_json::json!({"name":"physics.tail","gainX":100,"nodes":[{"name":"tip","length":60,"rest":0,"bindings":{"length":"head.length","rest":"angle"}}],"bindings":{"gainX":"gain"}})).unwrap();
  chain.x.push(Source{param:"12".into(),weight:1.,mode:"sum".into(),..Source::default()});
  let values=BTreeMap::from([("head.length".into(),90.),("angle".into(),-130.),("gain".into(),200.)]);
  let resolved=resolved_chain(&chain,&values);
  assert_eq!(resolved.nodes[0].length,90.);assert_eq!(resolved.nodes[0].rest,-130.);assert_eq!(resolved.gain_x,200.);
  assert_eq!(mix(&resolved.x,&values,resolved.gain_x),12.);
  assert_eq!(chain.nodes[0].length,60.);
 }
}

#[cfg(test)] mod tree_tests {
 use super::*;
 fn tree()->Chain {
  serde_json::from_value(serde_json::json!({"name":"tree","nodes":[
   {"name":"tip","parent":"left","length":20,"rest":10,"restSpace":"parent"},
   {"name":"stem","parent":null,"length":60,"rest":30,"restSpace":"parent"},
   {"name":"right","parent":"stem","length":40,"rest":-20,"restSpace":"parent"},
   {"name":"left","parent":"stem","length":40,"rest":20,"restSpace":"parent"}
  ]})).unwrap()
 }
 #[test] fn forward_references_and_siblings_use_their_actual_parent() {
  let mut solver=Physics::default();let mut values=BTreeMap::new();
  let poses=solver.step(&[tree()],&mut values,0.);let p=&poses["tree"];
  assert!((p[1].angle-60.).abs()<1e-9);assert!((p[3].angle-10.).abs()<1e-9);assert!((p[4].angle-50.).abs()<1e-9);
  for i in [3,4] {assert!(((p[i].x-p[2].x).hypot(p[i].y-p[2].y)-40.).abs()<1e-9);}
  assert!((values["tree.tip"]-10.).abs()<1e-9);
 }
 #[test] fn adding_removing_and_reparenting_nodes_rebuilds_valid_particles() {
  let mut solver=Physics::default();let mut values=BTreeMap::new();let mut c=tree();
  solver.step(&[c.clone()],&mut values,1./60.);
  c.nodes[3].parent=Some("right".into());
  let p=solver.step(&[c.clone()],&mut values,0.);
  assert!((p["tree"][4].angle-30.).abs()<1e-9);
  c.nodes.remove(0);
  assert_eq!(solver.step(&[c.clone()],&mut values,1./60.)["tree"].len(),4);
  c.nodes.clear();assert_eq!(solver.step(&[c],&mut values,0.)["tree"].len(),1);
 }
 #[test] fn invalid_cycles_cannot_hang_the_solver() {
  let mut c=tree();c.nodes[1].parent=Some("tip".into());
  let (order,_)=tree_order(&c);assert_eq!(order.len(),4);
  let mut solver=Physics::default();let mut values=BTreeMap::new();
  assert!(solver.step(&[c],&mut values,1./60.)["tree"].iter().all(|p|p.x.is_finite()&&p.y.is_finite()));
 }
 #[test] fn a_sibling_does_not_change_an_existing_branch() {
  let c=tree();let mut short=c.clone();short.nodes.remove(2);
  let run=|config:Chain|{let mut solver=Physics::default();let mut values=BTreeMap::new();
   let mut poses=BTreeMap::new();for _ in 0..60 {poses=solver.step(&[config.clone()],&mut values,1./60.);}poses["tree"][1]};
  let a=run(c);let b=run(short);assert!((a.x-b.x).abs()<1e-9);assert!((a.y-b.y).abs()<1e-9);
 }
}
