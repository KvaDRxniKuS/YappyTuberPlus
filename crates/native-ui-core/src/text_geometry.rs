//! Geometry for a single-line text field given externally measured UTF-8
//! prefixes. Platform text shaping and hit-to-grapheme mapping are external.
use crate::Rect;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct TextGeometry {pub origin:[f32;2],pub clip:Rect,pub caret:Option<Rect>,pub selection:Option<Rect>,pub scroll:f32}
/// `reserved_right` excludes a picker button. Widths must come from the same
/// display string (including IME preedit), with sorted selection endpoints.
/// A caret at the right edge scrolls the text just enough to remain visible.
pub fn single_line(input:Rect,viewport:Rect,reserved_right:f32,text_width:f32,caret:f32,start:f32,end:f32)->Option<TextGeometry>{
    if !input.valid()||!viewport.valid()||![reserved_right,text_width,caret,start,end].iter().all(|v|v.is_finite())||reserved_right<0.||text_width<0.||caret<0.||caret>text_width||start<0.||end<start||end>text_width{return None;}
    let content=Rect{x:input.x+4.,y:input.y+4.,width:(input.width-reserved_right-8.).max(0.),height:(input.height-8.).max(0.)};
    if !content.valid()||content.width<1.||content.height<=0.{return None;}
    let clip=content.intersect(viewport)?;
    let scroll=(caret-(content.width-1.)).max(0.).min((text_width-content.width+1.).max(0.));
    let origin=[content.x-scroll,content.y];
    let caret_rect=Rect{x:origin[0]+caret,y:content.y,width:1.,height:content.height};
    let selection_rect=Rect{x:origin[0]+start,y:content.y,width:end-start,height:content.height};
    Some(TextGeometry{origin,clip,caret:caret_rect.intersect(clip),selection:selection_rect.intersect(clip),scroll})
}
#[cfg(test)] mod tests {
    use super::*;fn r(x:f32,y:f32,width:f32,height:f32)->Rect{Rect{x,y,width,height}}
    #[test] fn long_value_scrolls_to_caret_and_clips_selection(){
        let g=single_line(r(10.,20.,100.,26.),r(0.,0.,200.,200.),24.,120.,120.,30.,120.).unwrap();
        assert_eq!(g.clip,r(14.,24.,68.,18.));assert_eq!(g.scroll,53.);assert_eq!(g.origin,[-39.,24.]);
        assert_eq!(g.caret,Some(r(81.,24.,1.,18.)));assert_eq!(g.selection,Some(r(14.,24.,67.,18.)));
    }
    #[test] fn partly_hidden_and_bad_measurements_are_safe(){
        let g=single_line(r(0.,0.,100.,26.),r(20.,0.,30.,30.),24.,30.,10.,0.,15.).unwrap();
        assert_eq!(g.clip,r(20.,4.,30.,18.));assert_eq!(g.caret,None);assert_eq!(g.selection,None);
        assert!(single_line(r(0.,0.,20.,20.),r(0.,0.,100.,100.),24.,0.,0.,0.,0.).is_none());
        assert!(single_line(r(0.,0.,100.,26.),r(0.,0.,100.,100.),0.,10.,11.,0.,0.).is_none());
        assert!(single_line(r(0.,0.,100.,26.),r(0.,0.,100.,100.),0.,f32::NAN,0.,0.,0.).is_none());
        assert!(single_line(r(0.,0.,100.,26.),r(0.,0.,100.,100.),0.,10.,0.,8.,7.).is_none());
    }
}
