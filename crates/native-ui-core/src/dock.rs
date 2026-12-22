//! Split geometry for native dock experiments; this is not a docking UI.
//!
//! Split layout operates in logical pixels and does not close tabs, enforce a
//! minimum panel width, create windows, persist layouts, or perform animations.

use crate::Rect;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Leaf,
    Split { axis: Axis, ratio: f32, first: usize, second: usize },
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidViewport,
    InvalidRoot,
    DuplicateId(u64),
    InvalidSplit(u64),
    InvalidTree,
}

/// Returns bounds indexed like `nodes`. The complete tree is validated before
/// returning; malformed trees and non-finite ratios never publish partial data.
/// A fully collapsed panel is allowed: layout must not delete user data merely
/// because the window is narrow. The view may show a warning instead.
pub fn layout(viewport: Rect, nodes: &[Node], root: usize) -> Result<Vec<Rect>, Error> {
    if !viewport.valid() { return Err(Error::InvalidViewport); }
    if root >= nodes.len() { return Err(Error::InvalidRoot); }
    let mut ids = HashSet::with_capacity(nodes.len());
    let mut incoming = vec![0usize; nodes.len()];
    for node in nodes {
        if !ids.insert(node.id) { return Err(Error::DuplicateId(node.id)); }
        if let Kind::Split { ratio, first, second, .. } = node.kind {
            if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio)
                || first >= nodes.len() || second >= nodes.len() || first == second {
                return Err(Error::InvalidSplit(node.id));
            }
            incoming[first] += 1;
            incoming[second] += 1;
        }
    }
    if incoming[root] != 0 || incoming.iter().enumerate().any(|(i, &n)| i != root && n != 1) {
        return Err(Error::InvalidTree);
    }
    let empty = Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
    let mut result = vec![empty; nodes.len()];
    let mut seen = vec![false; nodes.len()];
    let mut stack = vec![(root, viewport)];
    let mut count = 0;
    while let Some((index, bounds)) = stack.pop() {
        if seen[index] { return Err(Error::InvalidTree); }
        seen[index] = true;
        count += 1;
        result[index] = bounds;
        if let Kind::Split { axis, ratio, first, second } = nodes[index].kind {
            let (a, b) = match axis {
                Axis::Horizontal => {
                    let width = bounds.width * ratio;
                    (Rect { width, ..bounds }, Rect { x: bounds.x + width, width: bounds.width - width, ..bounds })
                }
                Axis::Vertical => {
                    let height = bounds.height * ratio;
                    (Rect { height, ..bounds }, Rect { y: bounds.y + height, height: bounds.height - height, ..bounds })
                }
            };
            stack.push((second, b));
            stack.push((first, a));
        }
    }
    if count != nodes.len() { return Err(Error::InvalidTree); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x:f32,y:f32,width:f32,height:f32)->Rect { Rect{x,y,width,height} }
    fn leaf(id:u64)->Node { Node{id,kind:Kind::Leaf} }
    fn split(id:u64,axis:Axis,ratio:f32,first:usize,second:usize)->Node {
        Node{id,kind:Kind::Split{axis,ratio,first,second}}
    }
    #[test]
    fn nested_splits_fit_without_gaps_or_overlap() {
        let nodes=vec![split(1,Axis::Horizontal,0.25,1,2),leaf(2),split(3,Axis::Vertical,0.5,3,4),leaf(4),leaf(5)];
        let output=layout(rect(10.,20.,200.,100.),&nodes,0).unwrap();
        assert_eq!(output[1],rect(10.,20.,50.,100.));
        assert_eq!(output[3],rect(60.,20.,150.,50.));
        assert_eq!(output[4],rect(60.,70.,150.,50.));
    }
    #[test]
    fn zero_size_does_not_drop_a_panel() {
        let nodes=vec![split(1,Axis::Horizontal,0.,1,2),leaf(2),leaf(3)];
        let output=layout(rect(0.,0.,100.,20.),&nodes,0).unwrap();
        assert_eq!(output[1],rect(0.,0.,0.,20.));
        assert_eq!(output[2],rect(0.,0.,100.,20.));
    }
    #[test]
    fn rejects_invalid_graphs_and_values() {
        let r=rect(0.,0.,100.,100.);
        assert_eq!(layout(r,&[],0),Err(Error::InvalidRoot));
        assert_eq!(layout(r,&[leaf(1),leaf(1)],0),Err(Error::DuplicateId(1)));
        assert_eq!(layout(r,&[split(1,Axis::Horizontal,f32::NAN,1,2),leaf(2),leaf(3)],0),Err(Error::InvalidSplit(1)));
        assert_eq!(layout(r,&[split(1,Axis::Horizontal,0.5,1,1),leaf(2)],0),Err(Error::InvalidSplit(1)));
        assert_eq!(layout(r,&[leaf(1),leaf(2)],0),Err(Error::InvalidTree));
        assert_eq!(layout(r,&[split(1,Axis::Horizontal,0.5,1,2),split(2,Axis::Horizontal,0.5,0,2),leaf(3)],0),Err(Error::InvalidTree));
    }
    #[test]
    fn deep_tree_has_no_recursive_layout() {
        let depth=10_000;
        let mut nodes=Vec::with_capacity(depth*2+1);
        for i in 0..depth { nodes.push(split(i as u64,Axis::Horizontal,0.5,i+1,depth+1+i)); }
        for i in depth..=depth*2 { nodes.push(leaf(i as u64)); }
        let bounds=layout(rect(0.,0.,100.,100.),&nodes,0).unwrap();
        assert_eq!(bounds.len(),depth*2+1);
        assert_eq!(bounds[depth],rect(0.,0.,0.,100.));
    }
}
