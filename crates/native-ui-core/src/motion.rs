//! Small deterministic interpolation primitive for experimental dock motion.
//! Timing, layout transitions, visibility and animation settings belong to the
//! caller. It does not implement a complete docking animation system.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Point {pub x:f32,pub y:f32}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Motion {pub from:Point,pub to:Point}
impl Motion {
    /// Progress is clamped to [0,1]; non-finite progress is treated as zero.
    pub fn sample(self,progress:f32)->Point {
        let t=if progress.is_finite(){progress.clamp(0.,1.)}else{0.};
        let eased=t*t*(3.-2.*t);
        Point{x:self.from.x+(self.to.x-self.from.x)*eased,y:self.from.y+(self.to.y-self.from.y)*eased}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reaches_endpoints_and_retarget_uses_visible_position() {
        let m=Motion{from:Point{x:0.,y:2.},to:Point{x:100.,y:12.}};
        assert_eq!(m.sample(-1.),m.from);assert_eq!(m.sample(2.),m.to);assert_eq!(m.sample(f32::NAN),m.from);
        let mid=m.sample(0.5);assert_eq!(mid,Point{x:50.,y:7.});
        let next=Motion{from:mid,to:Point{x:0.,y:0.}};assert_eq!(next.sample(0.),mid);assert_eq!(next.sample(1.),next.to);
    }
}
