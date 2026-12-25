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
#[cfg(test)] mod tests {
    use super::*;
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
