//! Geometry for the future native ParamPicker, not yet wired to any window.
//! Placement follows `ParamPicker.tsx::place` in CSS logical pixels; the
//! returned maximum height follows `.parameter-popup` in `styles.css`.
//! Field focus, scrolling, clipping ancestors, popup input and drawing belong
//! to the eventual host and are deliberately not implied by this module.
use crate::Rect;

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct PopupPlacement {pub left:f32,pub top:f32,pub width:f32,pub max_height:f32}

/// Match the WebView's 8px margin, 320px minimum requested width and 330px
/// above/below heuristic. Viewports smaller than the margin are rejected
/// rather than producing the WebView formula's negative CSS dimensions.
pub fn place(anchor:Rect,viewport_width:f32,viewport_height:f32)->Option<PopupPlacement>{
    if !anchor.valid() || !viewport_width.is_finite() || !viewport_height.is_finite() || viewport_width<=16. || viewport_height<=16. {return None;}
    let width=(viewport_width-16.).min(320f32.max(anchor.width));
    let left=8f32.max(anchor.x.min(viewport_width-width-8.));
    let bottom=anchor.y+anchor.height;
    let top=if bottom+330.>viewport_height {8f32.max(anchor.y-330.)} else {bottom+4.};
    if !left.is_finite()||!top.is_finite()||!width.is_finite(){return None;}
    Some(PopupPlacement{left,top,width,max_height:320f32.min(viewport_height-16.)})
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn matches_actual_param_picker_placement_reference(){
        let data=include_str!("../tests/fixtures/inspector_popup_reference.tsv");
        for line in data.lines(){
            let v:Vec<f32>=line.split('\t').map(|s|s.parse().unwrap()).collect();assert_eq!(v.len(),9);
            let p=place(Rect{x:v[2],y:v[3],width:v[4],height:v[5]},v[0],v[1]).unwrap();
            assert_eq!([p.left,p.top,p.width],[v[6],v[7],v[8]],"{line}");assert_eq!(p.max_height,320f32.min(v[1]-16.));
        }
    }
    #[test] fn narrow_or_invalid_windows_are_never_hit_targets(){
        let anchor=Rect{x:10.,y:10.,width:50.,height:26.};
        assert!(place(anchor,16.,200.).is_none());assert!(place(anchor,200.,16.).is_none());
        assert!(place(Rect{x:f32::NAN,..anchor},200.,200.).is_none());assert!(place(Rect{width:-1.,..anchor},200.,200.).is_none());
        assert!(place(anchor,f32::INFINITY,200.).is_none());
        let p=place(anchor,17.,17.).unwrap();assert_eq!(p.width,1.);assert_eq!(p.max_height,1.);
    }
}

/// Vertical bounds supplied by the host for each ancestor whose computed
/// overflow is `auto`, `scroll` or `hidden`. This intentionally mirrors the
/// WebView's vertical-only test rather than asserting full 2D visibility.
#[derive(Clone,Copy,Debug)]
pub struct VerticalClip {pub top:f32,pub bottom:f32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ScrollAction {Ignore,Close,Reposition}

/// A popup's own scrolling does not move it. External scrolling closes it once
/// the field is fully outside any clipping ancestor; otherwise it repositions.
/// The host must provide fresh window-local logical bounds on each event. Invalid
/// bounds close rather than leave an interactive popup at stale coordinates.
pub fn on_scroll(inside_popup:bool,field:Option<VerticalClip>,ancestors:&[VerticalClip])->ScrollAction {
    if inside_popup{return ScrollAction::Ignore;}
    let Some(field)=field else{return ScrollAction::Ignore;}; // WebView ref absent
    let valid=|r:VerticalClip|r.top.is_finite()&&r.bottom.is_finite()&&r.bottom>=r.top;
    if !valid(field){return ScrollAction::Close;}
    for &clip in ancestors {
        if !valid(clip)||field.bottom<=clip.top||field.top>=clip.bottom{return ScrollAction::Close;}
    }
    ScrollAction::Reposition
}

#[cfg(test)] mod scroll_tests {
    use super::*;
    #[test] fn matches_webview_scroll_callback(){
        for line in include_str!("../tests/fixtures/inspector_popup_scroll_reference.tsv").lines(){
            let v:Vec<&str>=line.split('\t').collect();assert_eq!(v.len(),10);
            let number=|i:usize|v[i].parse::<f32>().unwrap();
            let mut clips=Vec::new();
            for (style,top,bottom) in [(v[3],4,5),(v[6],7,8)] {
                if style.contains("auto")||style.contains("scroll")||style.contains("hidden") {clips.push(VerticalClip{top:number(top),bottom:number(bottom)});}
            }
            let expected=match v[9]{"close"=>ScrollAction::Close,"place"=>ScrollAction::Reposition,"ignore"=>ScrollAction::Ignore,_=>panic!("invalid fixture")};
            assert_eq!(on_scroll(v[0]=="1",Some(VerticalClip{top:number(1),bottom:number(2)}),&clips),expected,"{line}");
        }
    }
    #[test] fn missing_or_invalid_bounds_are_safe(){
        let valid=VerticalClip{top:1.,bottom:2.};let invalid=VerticalClip{top:f32::NAN,bottom:2.};
        assert_eq!(on_scroll(false,None,&[]),ScrollAction::Ignore);
        assert_eq!(on_scroll(true,Some(invalid),&[invalid]),ScrollAction::Ignore);
        assert_eq!(on_scroll(false,Some(invalid),&[]),ScrollAction::Close);
        assert_eq!(on_scroll(false,Some(valid),&[invalid]),ScrollAction::Close);
        assert_eq!(on_scroll(false,Some(valid),&[VerticalClip{top:3.,bottom:2.}]),ScrollAction::Close);
    }
}
