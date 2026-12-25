//! Experimental, renderer-independent UI geometry. Not wired to the application.
//!
//! The windowing, text, drawing and event libraries have not been selected. This
//! crate only establishes a deterministic clipping/hit-test contract to share
//! between a future native UI and its renderer; it does not implement a shell.

pub mod dock;
pub mod paint;
pub mod pointer;
pub mod tabs;
pub mod motion;
pub mod selection;
pub mod object_list;
pub mod inspector_popup;
pub mod inspector_grid;
pub mod inspector_interaction;
pub mod inspector_paint;
pub mod text_geometry;

use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn valid(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.width.is_finite()
            && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
            && (self.x + self.width).is_finite() && (self.y + self.height).is_finite()
    }

    /// Half-open edges give adjacent widgets an unambiguous shared boundary.
    pub fn contains(self, x: f32, y: f32) -> bool {
        x.is_finite() && y.is_finite() && self.valid() && self.width > 0.0
            && self.height > 0.0 && x >= self.x && y >= self.y
            && x < self.x + self.width && y < self.y + self.height
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        if !self.valid() || !other.valid() { return None; }
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        if right <= x || bottom <= y { return None; }
        Some(Self { x, y, width: right - x, height: bottom - y })
    }
}

/// Nodes are listed in paint order, with every parent before its descendants.
/// Bounds are window-local logical pixels; scaling to physical pixels is the
/// platform adapter's responsibility. Each node clips its descendants.
/// Transparent decorations may pass through, while modal backdrops must block
/// underlying controls even though they do not handle a pointer themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerBehavior {
    Target,
    Block,
    PassThrough,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Target(u64),
    Blocked(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub id: u64,
    pub parent: Option<usize>,
    pub bounds: Rect,
    pub pointer: PointerBehavior,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    DuplicateId(u64),
    InvalidBounds(u64),
    InvalidParent(u64),
}

#[derive(Clone, Debug)]
pub struct Layout {
    nodes: Vec<Node>,
    clips: Vec<Option<Rect>>,
    viewport: Rect,
}

impl Layout {
    /// Validate the entire frame before publishing it; invalid input never
    /// produces a partially usable layout.
    pub fn new(viewport: Rect, nodes: Vec<Node>) -> Result<Self, LayoutError> {
        if !viewport.valid() { return Err(LayoutError::InvalidBounds(0)); }
        let mut ids = HashSet::with_capacity(nodes.len());
        let mut clips: Vec<Option<Rect>> = Vec::with_capacity(nodes.len());
        for (index, node) in nodes.iter().enumerate() {
            if !ids.insert(node.id) { return Err(LayoutError::DuplicateId(node.id)); }
            if !node.bounds.valid() { return Err(LayoutError::InvalidBounds(node.id)); }
            let parent_clip = match node.parent {
                None => Some(viewport),
                Some(parent) if parent < index => clips[parent],
                Some(_) => return Err(LayoutError::InvalidParent(node.id)),
            };
            clips.push(parent_clip.and_then(|clip| clip.intersect(node.bounds)));
        }
        Ok(Self { nodes, clips, viewport })
    }

    pub fn viewport(&self) -> Rect { self.viewport }
    pub fn len(&self) -> usize { self.nodes.len() }
    pub fn is_empty(&self) -> bool { self.nodes.is_empty() }
    /// A clipped or offscreen target can remain valid for pointer capture.
    pub fn has_target(&self, id: u64) -> bool {
        self.nodes.iter().any(|node| node.id == id && node.pointer == PointerBehavior::Target)
    }

    /// Visible portion of a node, useful to apply the same clip at draw time.
    pub fn clip(&self, index: usize) -> Option<Rect> {
        self.clips.get(index).copied().flatten()
    }

    /// Topmost target or explicit blocker; later nodes paint on top.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<Hit> {
        self.nodes.iter().zip(&self.clips).rev().find_map(|(node, clip)| {
            if !clip.is_some_and(|rect| rect.contains(x, y)) { return None; }
            match node.pointer {
                PointerBehavior::Target => Some(Hit::Target(node.id)),
                PointerBehavior::Block => Some(Hit::Blocked(node.id)),
                PointerBehavior::PassThrough => None,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }
    fn node(id: u64, parent: Option<usize>, bounds: Rect, interactive: bool) -> Node {
        Node { id, parent, bounds, pointer: if interactive { PointerBehavior::Target } else { PointerBehavior::PassThrough } }
    }
    #[test]
    fn children_are_clipped_and_topmost_interactive_wins() {
        let l = Layout::new(rect(0., 0., 100., 100.), vec![
            node(1, None, rect(10., 10., 30., 30.), true),
            node(2, Some(0), rect(30., 30., 30., 30.), true),
            node(3, None, rect(32., 32., 3., 3.), false),
        ]).unwrap();
        assert_eq!(l.clip(1), Some(rect(30., 30., 10., 10.)));
        assert_eq!(l.hit_test(33., 33.), Some(Hit::Target(2)));
        assert_eq!(l.hit_test(45., 35.), None);
        assert_eq!(l.hit_test(15., 15.), Some(Hit::Target(1)));
    }
    #[test]
    fn later_interactive_nodes_occlude_and_shared_edges_are_unambiguous() {
        let l = Layout::new(rect(0., 0., 100., 100.), vec![
            node(1, None, rect(0., 0., 20., 20.), true),
            node(2, None, rect(10., 0., 10., 20.), true),
            node(3, None, rect(20., 0., 10., 20.), true),
        ]).unwrap();
        assert_eq!(l.hit_test(10., 5.), Some(Hit::Target(2)));
        assert_eq!(l.hit_test(20., 5.), Some(Hit::Target(3)));
        assert_eq!(l.hit_test(30., 5.), None);
    }
    #[test]
    fn modal_blocker_stops_click_through_but_decoration_does_not() {
        let mut backdrop = node(2, None, rect(0., 0., 100., 100.), false);
        backdrop.pointer = PointerBehavior::Block;
        let l = Layout::new(rect(0., 0., 100., 100.), vec![
            node(1, None, rect(0., 0., 100., 100.), true),
            backdrop,
            node(3, None, rect(10., 10., 20., 20.), true),
            node(4, None, rect(10., 10., 20., 20.), false),
        ]).unwrap();
        assert_eq!(l.hit_test(15., 15.), Some(Hit::Target(3)));
        assert_eq!(l.hit_test(50., 50.), Some(Hit::Blocked(2)));
        assert_eq!(l.hit_test(101., 50.), None);
    }
    #[test]
    fn offscreen_parent_hides_all_descendants() {
        let l = Layout::new(rect(0., 0., 10., 10.), vec![
            node(1, None, rect(20., 20., 5., 5.), true),
            node(2, Some(0), rect(0., 0., 5., 5.), true),
        ]).unwrap();
        assert_eq!(l.clip(1), None);
        assert_eq!(l.hit_test(1., 1.), None);
    }
    #[test]
    fn invalid_frames_are_rejected() {
        let viewport = rect(0., 0., 10., 10.);
        assert!(matches!(Layout::new(viewport, vec![node(1, Some(0), viewport, true)]), Err(LayoutError::InvalidParent(1))));
        assert!(matches!(Layout::new(viewport, vec![node(1, None, viewport, true), node(1, None, viewport, true)]), Err(LayoutError::DuplicateId(1))));
        assert!(matches!(Layout::new(viewport, vec![node(2, None, rect(f32::NAN, 0., 1., 1.), true)]), Err(LayoutError::InvalidBounds(2))));
        assert!(matches!(Layout::new(viewport, vec![node(3, None, rect(f32::MAX, 0., f32::MAX, 1.), true)]), Err(LayoutError::InvalidBounds(3))));
        assert_eq!(Rect::intersect(viewport, rect(10., 0., 1., 1.)), None);
        assert!(!viewport.contains(f32::NAN, 0.));
    }
    #[test]
    fn deep_hierarchy_does_not_recurse() {
        let nodes = (0..20_000).map(|i| node(i as u64, (i > 0).then(|| i - 1), rect(0., 0., 10., 10.), true)).collect();
        let l = Layout::new(rect(0., 0., 10., 10.), nodes).unwrap();
        assert_eq!(l.hit_test(1., 1.), Some(Hit::Target(19_999)));
    }
}
