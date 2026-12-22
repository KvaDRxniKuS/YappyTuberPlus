//! A minimal, untextured rectangle batch for offscreen UI experiments.
//!
//! No text, surface, production renderer, GPU resources or color management is
//! implemented here. Colors are straight RGBA; the experimental shader must
//! premultiply them when compositing. Rectangles are emitted in caller order.

use crate::{Layout, Rect};

#[derive(Clone, Copy, Debug)]
pub struct Rectangle {
    /// Index into the validated Layout. Its visible clip supplies geometry.
    /// Commands must follow node paint order so hit-test and drawing agree.
    pub node: usize,
    pub color: [f32; 4],
}

/// Position in clip space, straight RGBA and a white-texture UV, in the format
/// consumed by the existing isolated native-gpu probe. This is not a public
/// application renderer ABI.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    EmptyViewport,
    InvalidColor(usize),
    InvalidNode(usize),
    OutOfOrder { previous: usize, next: usize },
}

/// Validate every command before returning any vertices; no hidden node or
/// zero-area clip emits geometry. No reordering or cross-layer batching occurs.
pub fn rectangles(layout: &Layout, commands: &[Rectangle]) -> Result<Vec<Vertex>, Error> {
    let viewport = layout.viewport();
    if viewport.width <= 0.0 || viewport.height <= 0.0 { return Err(Error::EmptyViewport); }
    let mut previous = None;
    for cmd in commands {
        if let Some(last) = previous {
            if cmd.node < last { return Err(Error::OutOfOrder { previous: last, next: cmd.node }); }
        }
        previous = Some(cmd.node);
        if cmd.node >= layout.len() { return Err(Error::InvalidNode(cmd.node)); }
        if cmd.color.iter().any(|x| !x.is_finite() || !(0.0..=1.0).contains(x)) {
            return Err(Error::InvalidColor(cmd.node));
        }
    }
    let mut vertices = Vec::new();
    for cmd in commands {
        if let Some(rect) = layout.clip(cmd.node) {
            quad(&mut vertices, viewport, rect, cmd.color);
        }
    }
    Ok(vertices)
}

fn quad(out: &mut Vec<Vertex>, viewport: Rect, rect: Rect, color: [f32;4]) {
    let point = |x: f32, y: f32| Vertex {
        x: (x - viewport.x) / viewport.width * 2.0 - 1.0,
        y: 1.0 - (y - viewport.y) / viewport.height * 2.0,
        r: color[0], g: color[1], b: color[2], a: color[3], u: 0.5, v: 0.5,
    };
    let a = point(rect.x, rect.y);
    let b = point(rect.x + rect.width, rect.y);
    let c = point(rect.x + rect.width, rect.y + rect.height);
    let d = point(rect.x, rect.y + rect.height);
    out.extend([a,b,c,a,c,d]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, PointerBehavior};
    fn rect(x:f32,y:f32,width:f32,height:f32)->Rect {Rect{x,y,width,height}}
    fn node(id:u64,parent:Option<usize>,bounds:Rect)->Node {Node{id,parent,bounds,pointer:PointerBehavior::Target}}
    #[test]
    fn clips_nested_geometry_and_converts_to_clip_space() {
        let l=Layout::new(rect(10.,20.,100.,100.),vec![node(1,None,rect(20.,30.,20.,20.)),node(2,Some(0),rect(30.,40.,30.,30.))]).unwrap();
        let v=rectangles(&l,&[Rectangle{node:1,color:[1.,0.,0.,0.5]}]).unwrap();
        assert_eq!(v.len(),6);
        assert!((v[0].x + 0.6).abs() < 1e-6 && (v[0].y - 0.6).abs() < 1e-6);
        assert!((v[2].x + 0.4).abs() < 1e-6 && (v[2].y - 0.4).abs() < 1e-6);
        assert_eq!((v[0].r,v[0].a,v[0].u),(1.,0.5,0.5));
    }
    #[test]
    fn invalid_commands_are_rejected_and_clipped_nodes_are_skipped() {
        let l=Layout::new(rect(0.,0.,10.,10.),vec![node(1,None,rect(20.,20.,2.,2.))]).unwrap();
        assert!(rectangles(&l,&[Rectangle{node:0,color:[1.;4]}]).unwrap().is_empty());
        assert_eq!(rectangles(&l,&[Rectangle{node:1,color:[1.;4]}]),Err(Error::InvalidNode(1)));
        assert_eq!(rectangles(&l,&[Rectangle{node:0,color:[f32::NAN,0.,0.,1.]}]),Err(Error::InvalidColor(0)));
        assert_eq!(rectangles(&l,&[Rectangle{node:0,color:[-0.1,0.,0.,1.]}]),Err(Error::InvalidColor(0)));
        let zero=Layout::new(rect(0.,0.,0.,10.),vec![]).unwrap();
        assert_eq!(rectangles(&zero,&[]),Err(Error::EmptyViewport));
    }
    #[test]
    fn preserves_command_order_and_alpha() {
        let l=Layout::new(rect(0.,0.,10.,10.),vec![node(1,None,rect(0.,0.,10.,10.)),node(2,None,rect(0.,0.,10.,10.))]).unwrap();
        let v=rectangles(&l,&[Rectangle{node:0,color:[1.,0.,0.,1.]},Rectangle{node:1,color:[0.,0.,1.,0.5]}]).unwrap();
        assert_eq!((v[0].r,v[0].b,v[0].a),(1.,0.,1.));
        assert_eq!((v[6].r,v[6].b,v[6].a),(0.,1.,0.5));
        assert_eq!(rectangles(&l,&[Rectangle{node:1,color:[1.;4]},Rectangle{node:0,color:[1.;4]}]),Err(Error::OutOfOrder{previous:1,next:0}));
    }
}
