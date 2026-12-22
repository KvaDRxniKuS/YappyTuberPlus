//! Selection outline geometry. The four original edges are clipped separately,
//! so a clipped object does not acquire a false border on the panel boundary.
use crate::{Layout,Node,PointerBehavior,Rect};
use crate::paint::{self,Rectangle,Vertex};

/// `bounds` and `panel` are window-local logical pixels. Rectangular bounds are
/// an approximation of evaluated geometry, not the visible silhouette.
pub fn outline(viewport:Rect,panel:Rect,bounds:Rect)->Result<Vec<Vertex>,String> {
    if [bounds.x,bounds.y,bounds.width,bounds.height].iter().any(|v|!v.is_finite()) || bounds.width<0. || bounds.height<0. {return Err("invalid selection bounds".into());}
    let t=2.;let w=bounds.width.max(t);let h=bounds.height.max(t);
    let edges=[Rect{x:bounds.x,y:bounds.y,width:w,height:t},Rect{x:bounds.x,y:bounds.y+h-t,width:w,height:t},
        Rect{x:bounds.x,y:bounds.y,width:t,height:h},Rect{x:bounds.x+w-t,y:bounds.y,width:t,height:h}];
    let mut nodes=vec![Node{id:1,parent:None,bounds:panel,pointer:PointerBehavior::PassThrough}];
    for (i,bounds) in edges.into_iter().enumerate(){nodes.push(Node{id:i as u64+2,parent:Some(0),bounds,pointer:PointerBehavior::PassThrough});}
    let layout=Layout::new(viewport,nodes).map_err(|e|format!("invalid selection layout: {e:?}"))?;
    let commands=(1..5).map(|node|Rectangle{node,color:[1.,0.78,0.1,1.]}).collect::<Vec<_>>();
    paint::rectangles(&layout,&commands).map_err(|e|format!("invalid selection geometry: {e:?}"))
}
#[cfg(test)] mod tests {
    use super::*;
    fn r(x:f32,y:f32,width:f32,height:f32)->Rect{Rect{x,y,width,height}}
    #[test] fn outline_is_clipped_without_inventing_panel_edge(){
        let v=outline(r(0.,0.,100.,100.),r(20.,20.,60.,60.),r(10.,30.,40.,30.)).unwrap();
        // Left edge lies fully outside. Top, bottom and right still draw.
        assert_eq!(v.len(),18);assert!(v.iter().all(|p|p.x>=-0.60001 && p.x<=0.60001 && p.y>=-0.60001 && p.y<=0.60001));
    }
    #[test] fn hidden_outside_and_degenerate_and_invalid_are_safe(){
        assert!(outline(r(0.,0.,100.,100.),r(0.,0.,100.,100.),r(200.,200.,3.,3.)).unwrap().is_empty());
        assert!(!outline(r(0.,0.,100.,100.),r(0.,0.,100.,100.),r(10.,10.,0.,0.)).unwrap().is_empty());
        assert!(outline(r(0.,0.,100.,100.),r(0.,0.,100.,100.),r(f32::NAN,0.,1.,1.)).is_err());
    }
}
