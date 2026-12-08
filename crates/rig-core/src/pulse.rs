//! Stateless procedural inputs evaluated on the shared rig clock.
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
#[derive(Debug,Clone,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase",default)]
pub struct Pulse {
 pub name:String,pub wave:String,pub frequency:f64,pub amplitude:f64,pub offset:f64,pub phase:f64,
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
  let cycles=self.frequency.max(0.)*(t+self.frequency_noise.clamp(0.,1.)*integral)+self.phase/360.;
  let p=cycles.rem_euclid(1.);
  let v=match self.wave.as_str() {
   "linear"=>2.*p-1.,"quadratic"=>2.*p*p-1.,"cubic"=>2.*p*p*p-1.,
   "triangle"=>1.-4.*(p-0.5).abs(),"square"=>if p<self.duty.clamp(0.001,0.999) {1.}else{-1.},
   _=>(cycles*TAU).sin(),
  };
  self.offset+self.amplitude*(1.+self.amplitude_noise.clamp(0.,1.)*noise)*v
 }
}
pub fn evaluate(config:&[Pulse],time:f64)->BTreeMap<String,f64> {config.iter().map(|p|(format!("{}.value",p.name),p.value(time))).collect()}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn wave_shapes_and_clock_independence() {
  let mut p=Pulse{frequency:1.,amplitude:2.,offset:3.,duty:0.5,..Pulse::default()};
  assert!((p.value(0.25)-5.).abs()<1e-9);
  p.wave="linear".into();assert!((p.value(0.25)-2.).abs()<1e-9);
  p.wave="quadratic".into();assert!((p.value(0.5)-2.).abs()<1e-9);
  p.wave="square".into();assert_eq!(p.value(0.75),1.);
 }
 #[test] fn seeded_noise_is_bounded_and_repeatable() {
  let p=Pulse{frequency:2.,amplitude:3.,offset:1.,amplitude_noise:0.5,frequency_noise:0.8,noise_frequency:1.,seed:42.,..Pulse::default()};
  for i in 0..1000 {let t=i as f64/120.;let v=p.value(t);assert_eq!(v,p.value(t));assert!((-3.5..=5.5).contains(&v));}
 }
}
