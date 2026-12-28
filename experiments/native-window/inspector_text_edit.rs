//! Apply selection/caret geometry to an already built inspector frame. Font
//! measurement is supplied by the host; IME candidate placement remains the
//! host's responsibility. No project mutation or event dispatch occurs here.
use super::*;
use native_ui_core::{inspector_grid::BaseField,paint::{self,Rectangle},text_geometry};
use native_window_rig_demo::text::TextField;

#[allow(dead_code)]
pub(super) enum TextTarget {Field(BaseField),Search}
#[allow(dead_code)]
pub(super) fn decorate(frame:&mut InspectorViewFrame,window:Rect,target:TextTarget,text:&TextField,mut measure:impl FnMut(&str)->Result<f32,String>)->Result<Option<Rect>,String>{
    if !text.focused(){return Ok(None);}
    let (display,caret,(start,end))=text.display_parts();
    if !display.is_char_boundary(caret)||!display.is_char_boundary(start)||!display.is_char_boundary(end){return Err("invalid text boundaries".into());}
    let full=measure(&display)?;let caret_width=measure(&display[..caret])?;let start_width=measure(&display[..start])?;let end_width=measure(&display[..end])?;
    let (input,visible,reserved,spans,vertices)=match target {
        TextTarget::Field(field)=>{
            let cell=frame.layout.grid.cells.iter().find(|cell|cell.field==field).ok_or("missing inspector field")?;
            let Some(visible)=cell.visible_input else{return Ok(None)};
            (cell.input,visible,24.,&mut frame.paint.base_text,&mut frame.paint.base)
        },
        TextTarget::Search=>{
            let popup=frame.layout.popup.as_ref().ok_or("missing inspector popup")?;
            let Some(visible)=popup.search.intersect(popup.bounds) else{return Ok(None)};
            (popup.search,visible,0.,&mut frame.paint.popup_text,&mut frame.paint.overlay)
        }
    };
    let Some(geometry)=text_geometry::single_line(input,visible,reserved,full,caret_width,start_width,end_width) else{return Ok(None)};
    let original=[input.x+4.,input.y+4.];
    let span=spans.iter_mut().find(|s|s.origin==original && s.text==display).ok_or("inspector text span missing")?;
    span.origin=geometry.origin;span.clip=geometry.clip;
    let mut nodes=Vec::new();let mut commands=Vec::new();
    for (rect,color) in [(geometry.selection,[0.27,0.39,0.59,1.]),(geometry.caret,[0.96,0.96,0.96,1.])] {
        if let Some(bounds)=rect {let index=nodes.len();nodes.push(node(index as u64+1,None,bounds,PointerBehavior::PassThrough));commands.push(Rectangle{node:index,color});}
    }
    let layer=Layout::new(window,nodes).map_err(|e|format!("invalid text geometry: {e:?}"))?;
    vertices.extend(paint::rectangles(&layer,&commands).map_err(|e|format!("invalid text paint: {e:?}"))?);
    Ok(geometry.caret)
}
/// Position a caret in the same scrolled coordinate system used for drawing.
/// Pending composition is owned by the IME and is never moved by pointer input.
#[allow(dead_code)]
pub(super) fn pointer_caret(text:&mut TextField,input:Rect,visible:Rect,reserved:f32,x:f32,extend:bool,select_all:bool,mut measure:impl FnMut(&str)->f32)->bool{
    if !text.focused()||text.composition().is_some()||!x.is_finite(){return false;}
    if select_all{text.select_all();return true;}
    let (display,caret,(start,end))=text.display_parts();
    let full=measure(&display);let at=measure(&display[..caret]);let a=measure(&display[..start]);let b=measure(&display[..end]);
    let Some(geometry)=text_geometry::single_line(input,visible,reserved,full,at,a,b) else{return false;};
    text.move_to_x(x-geometry.origin[0],extend,measure)
}
/// A complete measured paint plan for a wrapped display string. Geometry is
/// separate from mutation so a caller can stage paint, pointer mapping and IME
/// placement from one consistent snapshot. It is not yet the live input path.
#[allow(dead_code)]
pub(super) struct WrappedPlan {pub layout:native_window_rig_demo::wrapped_text::WrappedText,pub spans:Vec<native_ui_core::inspector_paint::Span>,pub selection:Vec<Rect>,pub caret:Option<Rect>,pub origin:[f32;2],pub clip:Rect,pub scroll:f32}
#[allow(dead_code)]
pub(super) fn wrapped_plan(display:&str,caret:usize,selection:(usize,usize),input:Rect,visible:Rect,reserved:f32,line_height:f32,measure:impl FnMut(&str)->f32)->Result<Option<WrappedPlan>,String>{
    wrapped_plan_affine(display,caret,selection,false,input,visible,reserved,line_height,measure)
}
fn wrapped_plan_affine(display:&str,caret:usize,selection:(usize,usize),upstream:bool,input:Rect,visible:Rect,reserved:f32,line_height:f32,mut measure:impl FnMut(&str)->f32)->Result<Option<WrappedPlan>,String>{
    if !reserved.is_finite()||reserved<0.||!line_height.is_finite()||!(1. ..=128.).contains(&line_height){return Err("invalid wrapped text geometry".into());}
    let content=rect(input.x+4.,input.y+4.,(input.width-reserved-8.).max(0.),(input.height-8.).max(0.));
    let Some(clip)=content.intersect(visible) else{return Ok(None)};
    if selection.0>selection.1||![caret,selection.0,selection.1].iter().all(|&offset|display.is_char_boundary(offset)){return Err("invalid wrapped text boundaries".into());}
    let layout=native_window_rig_demo::wrapped_text::WrappedText::new(display,content.width,&mut measure).map_err(str::to_string)?;
    // An IME can place its scalar cursor between characters that form one
    // grapheme. Keep text untouched and position/highlight whole clusters.
    let caret=layout.snap_after(caret).ok_or("invalid wrapped caret")?;
    let (start,end)=if selection.0==selection.1 {(caret,caret)}else{(layout.snap_before(selection.0).ok_or("invalid wrapped selection")?,layout.snap_after(selection.1).ok_or("invalid wrapped selection")?)};
    let (line,x)=layout.caret_affine(caret,upstream).ok_or("invalid wrapped caret")?;
    let selected=layout.selection(start,end).ok_or("invalid wrapped selection")?;
    let height=layout.lines.len() as f32*line_height;
    if !height.is_finite(){return Err("invalid wrapped text height".into());}
    let caret_bottom=(line+1) as f32*line_height;
    let scroll=(caret_bottom-content.height).max(0.).min((height-content.height).max(0.));
    let origin=[content.x,content.y-scroll];
    let mut spans=Vec::new();
    for (i,row) in layout.lines.iter().enumerate(){
        let bounds=rect(content.x,origin[1]+i as f32*line_height,content.width,line_height);
        if let Some(row_clip)=bounds.intersect(clip){spans.push(native_ui_core::inspector_paint::Span{text:display[row.start..row.end].into(),origin:[bounds.x,bounds.y],clip:row_clip,color:[245,245,245,255]});}
    }
    let mut rectangles=Vec::new();for (i,a,b) in selected {let bounds=rect(content.x+a,origin[1]+i as f32*line_height,b-a,line_height);if let Some(visible)=bounds.intersect(clip){rectangles.push(visible);}}
    let caret=rect(content.x+x.min((content.width-1.).max(0.)),origin[1]+line as f32*line_height,1.,line_height).intersect(clip);
    Ok(Some(WrappedPlan{layout,spans,selection:rectangles,caret,origin,clip,scroll}))
}

/// Apply the wrapped snapshot to an inspector field only after every layout
/// check succeeds. Painting, pointer mapping and IME placement use this same
/// geometry for the active inspector field.
#[allow(dead_code)]
pub(super) fn decorate_wrapped(frame:&mut InspectorViewFrame,window:Rect,target:TextTarget,text:&TextField,show_caret:bool,line_height:f32,measure:impl FnMut(&str)->f32)->Result<Option<Rect>,String>{
    if !text.focused(){return Ok(None);}
    let (input,visible,reserved,spans,vertices)=match target {
        TextTarget::Field(field)=>{
            let cell=frame.layout.grid.cells.iter().find(|cell|cell.field==field).ok_or("missing inspector field")?;
            let Some(visible)=cell.visible_input else{return Ok(None)};
            (cell.input,visible,24.,&mut frame.paint.base_text,&mut frame.paint.base)
        },
        TextTarget::Search=>{
            let popup=frame.layout.popup.as_ref().ok_or("missing inspector popup")?;
            let Some(visible)=popup.search.intersect(popup.bounds) else{return Ok(None)};
            (popup.search,visible,0.,&mut frame.paint.popup_text,&mut frame.paint.overlay)
        }
    };
    let (display,caret,selection)=text.display_parts();
    let Some(plan)=wrapped_plan_affine(&display,caret,selection,text.caret_upstream_for((input.width-reserved-8.).max(0.)),input,visible,reserved,line_height,measure)? else{return Ok(None)};
    let original=[input.x+4.,input.y+4.];let index=spans.iter().position(|span|span.origin==original&&span.text==display).ok_or("inspector text span missing")?;
    let mut nodes=Vec::new();let mut commands=Vec::new();
    let selection=if show_caret{plan.selection.as_slice()}else{&[]};let caret=if show_caret{plan.caret}else{None};
    for (bounds,color) in selection.iter().copied().map(|r|(r,[0.27,0.39,0.59,1.])).chain(caret.into_iter().map(|r|(r,[0.96,0.96,0.96,1.]))) {
        let index=nodes.len();nodes.push(node(index as u64+1,None,bounds,PointerBehavior::PassThrough));commands.push(Rectangle{node:index,color});
    }
    let layer=Layout::new(window,nodes).map_err(|e|format!("invalid wrapped text geometry: {e:?}"))?;
    let added=paint::rectangles(&layer,&commands).map_err(|e|format!("invalid wrapped text paint: {e:?}"))?;
    spans.splice(index..=index,plan.spans);vertices.extend(added);Ok(caret)
}
/// Hit-test the same wrapped geometry, including vertical caret scrolling.
/// Drag coordinates may leave the input; nearest first/last line is selected.
#[allow(dead_code)]
pub(super) fn pointer_caret_wrapped(text:&mut TextField,input:Rect,visible:Rect,reserved:f32,line_height:f32,x:f32,y:f32,extend:bool,select_all:bool,mut measure:impl FnMut(&str)->f32)->bool{
    if !text.focused()||text.composition().is_some()||!x.is_finite()||!y.is_finite(){return false;}
    if select_all{text.select_all();return true;}
    let (display,caret,selection)=text.display_parts();
    let Ok(Some(plan))=wrapped_plan_affine(&display,caret,selection,text.caret_upstream_for((input.width-reserved-8.).max(0.)),input,visible,reserved,line_height,&mut measure) else{return false;};
    let line=((y-plan.origin[1])/line_height).floor().max(0.).min((plan.layout.lines.len()-1) as f32) as usize;
    text.move_to_wrapped(line,x-plan.origin[0],extend,(input.width-reserved-8.).max(0.),measure)
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn wrapped_plan_clips_lines_selection_and_keeps_caret_visible(){
        let measure=|s:&str|s.chars().count() as f32*10.;let input=rect(10.,20.,42.,44.);let visible=rect(0.,0.,100.,100.);
        let plan=wrapped_plan("abcdefghi",9,(1,8),input,visible,4.,18.,measure).unwrap().unwrap();
        assert_eq!(plan.layout.lines.len(),3);assert_eq!(plan.scroll,18.);assert_eq!(plan.spans.iter().map(|s|s.text.as_str()).collect::<Vec<_>>(),vec!["def","ghi"]);
        assert_eq!(plan.selection,vec![rect(14.,24.,30.,18.),rect(14.,42.,20.,18.)]);assert_eq!(plan.caret,Some(rect(43.,42.,1.,18.)));
        let composed="ae\u{301}b";let ime=wrapped_plan(composed,2,(1,2),input,visible,4.,18.,measure).unwrap().unwrap();assert_eq!(ime.selection.len(),1);assert!(ime.caret.is_some());let empty=wrapped_plan(composed,2,(2,2),input,visible,4.,18.,measure).unwrap().unwrap();assert!(empty.selection.is_empty());
        assert!(wrapped_plan("ab",1,(0,2),input,visible,4.,f32::NAN,measure).is_err());assert!(wrapped_plan("ё",1,(0,2),input,visible,4.,18.,measure).is_err());
        assert!(wrapped_plan("ab",0,(0,0),input,rect(200.,200.,10.,10.),4.,18.,measure).unwrap().is_none());
    }
    #[test] fn wrapped_field_paint_and_pointer_share_geometry_without_changing_text(){
        let win=rect(0.,0.,800.,600.);let layout=native_ui_core::inspector_interaction::InspectorLayout::with_row_heights(rect(0.,0.,300.,180.),win,0.,12.,None,[62.,26.,26.]).unwrap();
        let mut frame=InspectorViewFrame{paint:native_ui_core::inspector_paint::frame(win,&layout,["abcdefghijkl","0","0","0","0","0","0","0","0"],Some(BaseField::X),&[],None,0,"").unwrap(),layout,omitted_modules:vec![]};
        let mut value=TextField::new("abcdefghijkl");value.focus();value.home(false);value.end(true);let input=frame.layout.grid.cells[0].input;let visible=frame.layout.grid.cells[0].visible_input.unwrap();
        let measure=|s:&str|s.chars().count() as f32*10.;let old=frame.paint.base.len();let caret=decorate_wrapped(&mut frame,win,TextTarget::Field(BaseField::X),&value,true,18.,measure).unwrap().unwrap();
        assert!(frame.paint.base.len()>old);assert!(frame.paint.base_text.iter().any(|s|s.text=="abcdef"));assert!(frame.paint.base_text.iter().any(|s|s.text=="ghijkl"));assert_eq!(caret.y,input.y+22.);
        assert!(pointer_caret_wrapped(&mut value,input,visible,24.,18.,input.x+14.,input.y+24.,false,false,measure));assert_eq!(value.caret(),7);
        assert!(pointer_caret_wrapped(&mut value,input,visible,24.,18.,input.x+24.,input.y+5.,true,false,measure));assert_eq!(value.selected_text(),Some("cdefg"));
        assert!(pointer_caret_wrapped(&mut value,input,visible,24.,18.,input.x+60.,input.y+5.,false,false,measure));assert!(value.caret_upstream());
        let plan=wrapped_plan_affine(value.text(),value.caret(),(value.caret(),value.caret()),value.caret_upstream(),input,visible,24.,18.,measure).unwrap().unwrap();assert_eq!(plan.caret.unwrap().y,input.y+4.);
        value.preedit("я",0,0);assert!(!pointer_caret_wrapped(&mut value,input,visible,24.,18.,input.x,input.y,false,false,measure));
    }
    #[test] fn field_selection_scroll_and_search_caret_are_independent(){
        let win=rect(0.,0.,800.,600.);let layout=native_ui_core::inspector_interaction::InspectorLayout::new(rect(0.,0.,300.,180.),win,0.,12.,Some((BaseField::X,0,0))).unwrap();
        let mut f=InspectorViewFrame{paint:native_ui_core::inspector_paint::frame(win,&layout,["12345678901234567890","0","0","0","0","0","0","0","0"],Some(BaseField::X),&[],None,0,"abc").unwrap(),layout,omitted_modules:vec![]};
        let mut value=TextField::new("12345678901234567890");value.focus();value.select_all();
        let old=f.paint.base.len();let measure=|s:&str|Ok(s.chars().count() as f32*10.);
        let caret=decorate(&mut f,win,TextTarget::Field(BaseField::X),&value,measure).unwrap().unwrap();assert!(caret.x<94.);assert!(f.paint.base.len()>old);
        let span=f.paint.base_text.iter().find(|s|s.text==value.text()).unwrap();assert!(span.origin[0]<0.);
        let mut search=TextField::new("abc");search.focus();let old=f.paint.overlay.len();assert!(decorate(&mut f,win,TextTarget::Search,&search,measure).unwrap().is_some());assert!(f.paint.overlay.len()>old);
        search.preedit("я",0,1);assert!(decorate(&mut f,win,TextTarget::Search,&search,measure).is_err()); // frame must be rebuilt for preedit
        search.preedit("",0,0);assert!(pointer_caret(&mut search,rect(0.,0.,100.,26.),win,0.,14.,false,false,|s|s.chars().count() as f32*10.));assert_eq!(search.caret(),1);
        assert!(pointer_caret(&mut search,rect(0.,0.,100.,26.),win,0.,5.,false,true,|s|s.chars().count() as f32*10.));assert_eq!(search.display_parts().2,(0,3));
    }
}
