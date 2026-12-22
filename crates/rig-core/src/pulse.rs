//! Stateless procedural inputs evaluated on the shared rig clock.
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
#[derive(Debug,Clone,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase",default)]
pub struct Pulse {
 #[serde(skip)]
 pub cycles:Option<f64>,
 pub name:String,pub wave:String,pub frequency:f64,pub amplitude:f64,pub offset:f64,pub phase:f64,
 pub curve:f64,pub invert:bool,pub bindings:BTreeMap<String,String>,
 pub amplitude_noise:f64,pub frequency_noise:f64,pub noise_frequency:f64,pub seed:f64,pub duty:f64,
}
fn hash(seed:f64)->f64 {(seed.sin()*43758.5453123).rem_euclid(1.)*2.-1.}
impl Pulse {
 pub fn value(&self,time:f64)->f64 {
  let t=time.max(0.);let rate=self.noise_frequency.max(0.001);
  // Analytic integral of a bounded, seeded multi-frequency modulation. Its
  // derivative stays within [-1,1], so frequency noise <=1 never reverses time.
  let mut integral=0.;let mut noise=0.;
  for (i,(speed,weight)) in [(1.,0.5),(1.731,0.3),(2.417,0.2)].iter().enumerate() {
   let phase=hash(self.seed+i as f64*13.7)*TAU;let w=rate*speed*TAU;
   integral+=weight*((w*t+phase).sin()-phase.sin())/w;
   noise+=weight*(w*t+phase).sin();
  }
  let cycles=self.cycles.unwrap_or(self.frequency.max(0.)*(t+self.frequency_noise.clamp(0.,1.)*integral))+self.phase/360.;
  let p=cycles.rem_euclid(1.);
  let v=match self.wave.as_str() {
   "linear"=>2.*p-1.,
   "triangle"=>1.-4.*(p-0.5).abs(),"square"=>if p<self.duty.clamp(0.001,0.999) {1.}else{-1.},
   _=>(cycles*TAU).sin(),
  };
  let power=if self.curve.abs()<0.001 {1.}else{self.curve.abs().min(20.)};
  let unit=((v+1.)*0.5).clamp(0.,1.);
  let shaped=if self.curve<0. {1.-(1.-unit).powf(power)}else{unit.powf(power)};
  let v=(2.*shaped-1.)*if self.invert {-1.}else{1.};
  self.offset+self.amplitude*(1.+self.amplitude_noise.clamp(0.,1.)*noise)*v
 }
}
fn resolve(p:&Pulse,time:f64,values:&BTreeMap<String,f64>)->Pulse {
 let mut resolved=p.clone();
 for (field,source) in &p.bindings {
  let value=if source=="time" {time}else{match values.get(source){Some(v) if v.is_finite()=>*v,_=>continue}};
  match field.as_str(){"frequency"=>resolved.frequency=value,"amplitude"=>resolved.amplitude=value,"offset"=>resolved.offset=value,"phase"=>resolved.phase=value,"curve"=>resolved.curve=value,"amplitudeNoise"=>resolved.amplitude_noise=value,"frequencyNoise"=>resolved.frequency_noise=value,"noiseFrequency"=>resolved.noise_frequency=value,"seed"=>resolved.seed=value,"duty"=>resolved.duty=value,_=>{}}
 }
 resolved
}
fn integral(p:&Pulse,time:f64)->f64 {
 let rate=p.noise_frequency.max(0.001);let mut sum=0.;
 for(i,(speed,weight))in [(1.,0.5),(1.731,0.3),(2.417,0.2)].iter().enumerate(){
  let phase=hash(p.seed+i as f64*13.7)*TAU;let w=rate*speed*TAU;
  sum+=weight*((w*time+phase).sin()-phase.sin())/w;
 }
 sum
}
#[derive(Clone, Default)]
pub struct PulseRuntime {cycles:BTreeMap<String,f64>}
impl PulseRuntime {
 pub fn reset(&mut self){self.cycles.clear();}
 pub fn step(&mut self,config:&[Pulse],time:f64,dt:f64,values:&BTreeMap<String,f64>)->BTreeMap<String,f64>{
  config.iter().map(|p|{
   let mut p=resolve(p,time,values);let cycles=self.cycles.entry(p.name.clone()).or_insert(0.);
   *cycles+=p.frequency.max(0.)*(dt+p.frequency_noise.clamp(0.,1.)*(integral(&p,time)-integral(&p,time-dt)));
   // Frequency changes affect future phase only; no frequency*time jumps.
   p.cycles=Some(*cycles);
   (format!("{}.value",p.name),p.value(time))
  }).collect()
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn wave_shapes_and_clock_independence() {
  let mut p=Pulse{frequency:1.,amplitude:2.,offset:3.,duty:0.5,..Pulse::default()};
  assert!((p.value(0.25)-5.).abs()<1e-9);
  p.wave="linear".into();assert!((p.value(0.25)-2.).abs()<1e-9);
  p.wave="linear".into();p.curve=2.;assert!((p.value(0.5)-2.).abs()<1e-9);
  p.wave="square".into();p.curve=1.;assert_eq!(p.value(0.75),1.);
 }
 #[test] fn seeded_noise_is_bounded_and_repeatable() {
  let p=Pulse{frequency:2.,amplitude:3.,offset:1.,amplitude_noise:0.5,frequency_noise:0.8,noise_frequency:1.,seed:42.,..Pulse::default()};
  for i in 0..1000 {let t=i as f64/120.;let v=p.value(t);assert_eq!(v,p.value(t));assert!((-3.5..=5.5).contains(&v));}
 }
 #[test] fn signed_curve_and_inversion() {
  let mut p=Pulse{wave:"linear".into(),frequency:1.,amplitude:1.,curve:2.,..Pulse::default()};
  assert!((p.value(0.5)+0.5).abs()<1e-9);
  p.curve= -2.;assert!((p.value(0.5)-0.5).abs()<1e-9);
  p.invert=true;assert!((p.value(0.5)+0.5).abs()<1e-9);
 }
 #[test] fn variable_frequency_preserves_accumulated_phase() {
  let mut p=Pulse{name:"oscillator".into(),frequency:1.,amplitude:1.,..Pulse::default()};
  p.bindings.insert("frequency".into(),"speed".into());
  let mut state=PulseRuntime::default();let mut values=BTreeMap::from([("speed".into(),1.)]);
  state.step(&[p.clone()],0.,0.,&values);state.step(&[p.clone()],0.125,0.125,&values);
  values.insert("speed".into(),2.);
  let result=state.step(&[p],0.25,0.125,&values);
  assert!((result["oscillator.value"]-(0.375*TAU).sin()).abs()<1e-9);
 }

}
