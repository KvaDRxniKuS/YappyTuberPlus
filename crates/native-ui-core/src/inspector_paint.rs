//! Render plan for the isolated inspector geometry. It owns no GPU resources
//! and performs no host event handling; text rasterization remains external.
use crate::{inspector_grid::BaseField,inspector_interaction::InspectorLayout,paint::{self,Rectangle,Vertex},Layout,Node,PointerBehavior,Rect};

#[derive(Clone,Debug)]
pub struct Span {pub text:String,pub origin:[f32;2],pub clip:Rect,pub color:[u8;4]}
#[derive(Clone,Debug)]
pub struct Frame {pub base:Vec<Vertex>,pub overlay:Vec<Vertex>,pub base_text:Vec<Span>,pub popup_text:Vec<Span>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error {InvalidWindow,InvalidText,InvalidChoices,Geometry}

fn valid_text(s:&str)->bool{s.len()<=4096&&!s.chars().any(|c|matches!(c,'\0'|'\r'|'\n'))}
fn span(out:&mut Vec<Span>,text:&str,origin:[f32;2],bounds:Rect,clip:Rect,color:[u8;4])->Result<(),Error>{
    if !valid_text(text){return Err(Error::InvalidText);}
    if let Some(clip)=bounds.intersect(clip){out.push(Span{text:text.into(),origin,clip,color});}Ok(())
}
fn batch(window:Rect,boxes:Vec<(Rect,[f32;4])>)->Result<Vec<Vertex>,Error>{
    let mut nodes=Vec::with_capacity(boxes.len());let mut commands=Vec::with_capacity(boxes.len());
    for (i,(bounds,color)) in boxes.into_iter().enumerate(){nodes.push(Node{id:i as u64+1,parent:None,bounds,pointer:PointerBehavior::PassThrough});commands.push(Rectangle{node:i,color});}
    let layout=Layout::new(window,nodes).map_err(|_|Error::InvalidWindow)?;
    paint::rectangles(&layout,&commands).map_err(|_|Error::Geometry)
}
/// Caller must provide exactly one label for each choice used to build the
/// current layout. Choice identity/catalog freshness remain host responsibilities.
/// Bounds are kept separately from origins to preserve clipping when scrolled.
pub fn frame(window:Rect,layout:&InspectorLayout,values:[&str;9],focused:Option<BaseField>,choices:&[&str],active:Option<usize>,category:usize,search:&str)->Result<Frame,Error>{
    if !window.valid()||window.width<=0.||window.height<=0.{return Err(Error::InvalidWindow);}
    if choices.len()>10000||category>3||active.is_some_and(|i|i>=choices.len()){return Err(Error::InvalidChoices);}
    if !valid_text(search)||values.iter().any(|s|!valid_text(s)){return Err(Error::InvalidText);}
    let mut base_boxes=Vec::new();let mut base_text=Vec::new();
    for (i,cell) in layout.grid.cells.iter().enumerate(){
        if let Some(visible)=cell.visible_input {
            base_boxes.push((visible,if focused==Some(cell.field){[0.24,0.31,0.40,1.]}else{[0.16,0.20,0.25,1.]}));
            let value_bounds=Rect{width:(cell.input.width-24.).max(0.),..cell.input};
            span(&mut base_text,values[i],[cell.input.x+4.,cell.input.y+4.],value_bounds,visible,[245,245,245,255])?;
            let arrow=Rect{x:(cell.input.x+cell.input.width-24.).max(cell.input.x),y:cell.input.y,width:cell.input.width.min(24.),height:cell.input.height};
            if let Some(visible_arrow)=visible.intersect(arrow){span(&mut base_text,"v",[arrow.x+8.,arrow.y+4.],arrow,visible_arrow,[200,210,220,255])?;}
        }
        if let Some(visible)=cell.visible_label{span(&mut base_text,cell.field.label(),[cell.label.x,cell.label.y],cell.label,visible,[210,220,230,255])?;}
    }
    let mut overlay_boxes=Vec::new();let mut popup_text=Vec::new();
    if let Some(p)=&layout.popup {
        if p.count!=choices.len()||p.rows.iter().any(|row|row.index>=choices.len()){return Err(Error::InvalidChoices);}
        overlay_boxes.push((p.bounds,[0.12,0.15,0.19,1.]));
        if let Some(bounds)=p.search.intersect(p.bounds){overlay_boxes.push((bounds,[0.19,0.23,0.28,1.]));span(&mut popup_text,search,[p.search.x+4.,p.search.y+4.],p.search,bounds,[245,245,245,255])?;}
        for (i,tab) in p.tabs.iter().enumerate(){if let Some(bounds)=tab.intersect(p.bounds){overlay_boxes.push((bounds,if i==category{[0.28,0.38,0.49,1.]}else{[0.18,0.22,0.27,1.]}));span(&mut popup_text,["Все","Модули","Локальные","Глобальные"][i],[tab.x+3.,tab.y+3.],*tab,bounds,[230,235,240,255])?;}}
        for row in &p.rows {if let Some(visible)=row.visible {
            overlay_boxes.push((visible,if active==Some(row.index){[0.29,0.40,0.53,1.]}else{[0.16,0.20,0.25,1.]}));
            span(&mut popup_text,choices[row.index],[row.bounds.x+4.,row.bounds.y+4.],row.bounds,visible,[245,245,245,255])?;
        }}
    }
    Ok(Frame{base:batch(window,base_boxes)?,overlay:batch(window,overlay_boxes)?,base_text,popup_text})
}

#[cfg(test)] mod tests {
    use super::*;use crate::inspector_interaction::InspectorLayout;
    fn r(x:f32,y:f32,width:f32,height:f32)->Rect{Rect{x,y,width,height}}
    #[test] fn frame_separates_popup_geometry_text_and_preserves_clip_origin(){
        let win=r(0.,0.,800.,600.);let l=InspectorLayout::new(r(0.,0.,300.,90.),win,5.,12.,Some((BaseField::X,2,0))).unwrap();
        let f=frame(win,&l,["1";9],Some(BaseField::X),&["mouse.x","mouse.y"],Some(1),0,"").unwrap();
        assert!(!f.base.is_empty()&&!f.overlay.is_empty());assert!(f.base_text.iter().any(|s|s.text=="Позиция X"&&s.origin[1]<s.clip.y));
        assert!(f.popup_text.iter().any(|s|s.text=="mouse.y"));assert!(f.base_text.iter().all(|s|!s.text.starts_with("mouse.")));
        assert!(matches!(frame(win,&l,["1";9],None,&["only"],None,0,""),Err(Error::InvalidChoices)));
        assert!(matches!(frame(win,&l,["\0";9],None,&["a","b"],None,0,""),Err(Error::InvalidText)));
    }
    #[test] fn hidden_popup_has_no_overlay_or_popup_text(){
        let win=r(0.,0.,320.,180.);let l=InspectorLayout::new(win,win,0.,12.,None).unwrap();
        let f=frame(win,&l,["";9],None,&[],None,0,"").unwrap();assert!(f.overlay.is_empty()&&f.popup_text.is_empty());
    }
}
