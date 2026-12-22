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
