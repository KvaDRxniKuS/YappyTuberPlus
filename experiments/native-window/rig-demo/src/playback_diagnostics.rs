//! One-shot comparison of two prepared CPU frames; never measures FPS or GPU.
use crate::fixture_preview::Point;
#[derive(Debug,PartialEq,Eq)]
pub struct FrameDifference {pub vertices:usize,pub moved:usize,pub attributes:usize}
pub fn compare(before:&[Point],after:&[Point])->Result<FrameDifference,&'static str>{
 if before.len()!=after.len(){return Err("число вершин изменилось между кадрами");}
 let mut result=FrameDifference{vertices:before.len(),moved:0,attributes:0};
 for (a,b) in before.iter().zip(after){if a.x!=b.x||a.y!=b.y{result.moved+=1;}if a.color!=b.color||a.uv!=b.uv{result.attributes+=1;}}
 Ok(result)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn compares_position_and_attributes_and_rejects_length_mismatch(){let p=Point{x:0.,y:0.,color:[0.;4],uv:[0.;2]};let mut q=p;q.x=1.;q.color[3]=1.;assert_eq!(compare(&[p,p],&[p,q]).unwrap(),FrameDifference{vertices:2,moved:1,attributes:1});assert!(compare(&[p],&[]).is_err());}
}

/// Wall-clock CPU intervals measured during one shared simulation frame. They
/// include scheduling delays and are not GPU timings. No project data stored.
#[derive(Clone,Copy,Debug,Default)]
pub struct FrameCost {pub inputs_ms:f64,pub rig_ms:f64,pub geometry_ms:f64,pub masks_ms:f64,pub mask_updates:u64,pub mask_bytes:u64}
#[derive(Default)]
pub struct CostStats {pub samples:u64,pub total_ms:f64,pub max_ms:f64,pub inputs_ms:f64,pub rig_ms:f64,pub geometry_ms:f64,pub masks_ms:f64,pub masks_updated:u64,pub bytes_updated:u64,pub frames_with_masks:u64}
impl CostStats {
 pub fn record(&mut self,c:FrameCost,total_ms:f64){
    if ![total_ms,c.inputs_ms,c.rig_ms,c.geometry_ms,c.masks_ms].iter().all(|v|v.is_finite()&&*v>=0.){return;}
    self.samples=self.samples.saturating_add(1);self.total_ms+=total_ms;self.max_ms=self.max_ms.max(total_ms);
    self.inputs_ms+=c.inputs_ms;self.rig_ms+=c.rig_ms;self.geometry_ms+=c.geometry_ms;self.masks_ms+=c.masks_ms;
    self.masks_updated=self.masks_updated.saturating_add(c.mask_updates);self.bytes_updated=self.bytes_updated.saturating_add(c.mask_bytes);
    if c.mask_updates>0{self.frames_with_masks=self.frames_with_masks.saturating_add(1);}
 }
}
#[cfg(test)] mod cost_tests {
 use super::*;
 #[test] fn tracks_mask_work_and_rejects_invalid_values(){let mut s=CostStats::default();let c=FrameCost{inputs_ms:0.2,rig_ms:1.,geometry_ms:2.,masks_ms:3.,mask_updates:2,mask_bytes:8000};s.record(c,6.5);s.record(FrameCost::default(),1.);s.record(c,f64::NAN);assert_eq!(s.samples,2);assert_eq!(s.total_ms,7.5);assert_eq!(s.max_ms,6.5);assert_eq!(s.frames_with_masks,1);assert_eq!(s.masks_updated,2);assert_eq!(s.bytes_updated,8000);}
}
