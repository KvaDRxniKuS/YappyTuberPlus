//! Validated render plan for the future interactive inspector surface. No GPU
//! upload occurs here and the caller must use the same plan for hit testing.
use super::*;
use native_ui_core::{inspector_paint::Span,paint::Vertex};
use inspector_coordinator::InspectorCoordinator;

#[allow(dead_code)]
pub(super) struct SurfacePlan {
    pub base:Vec<Vertex>,pub overlay:Vec<Vertex>,pub panel_spans:Vec<Span>,pub panel_region:Rect,
    pub popup_spans:Vec<Span>,pub popup_region:Option<Rect>,pub caret:Option<Rect>,
}
fn integer_region(bounds:Rect,window:Rect)->Option<Rect>{
    let b=bounds.intersect(window)?;let x=b.x.ceil();let y=b.y.ceil();let right=(b.x+b.width).floor();let bottom=(b.y+b.height).floor();
    if right<=x||bottom<=y||right-x>4096.||bottom-y>4096.{return None;}Some(rect(x,y,right-x,bottom-y))
}
pub(super) fn viewport(full:Rect,list:Rect,window:Rect)->Option<Rect>{
    let panel=integer_region(full,window)?;let y=(list.y+list.height).ceil()+26.;
    let area=rect(panel.x,y,panel.width,(panel.y+panel.height-y).max(0.));if area.height<=0.{None}else{Some(area)}
}
#[allow(dead_code)]
pub(super) fn plan(coordinator:&InspectorCoordinator,animation:&ProjectAnimation,full:Rect,list:Rect,window:Rect,list_text:&str)->Result<SurfacePlan,String>{
    let panel_region=integer_region(full,window).ok_or("invalid inspector panel region")?;
    let panel_clip=list.intersect(panel_region).ok_or("invalid inspector list region")?;
    let y=(list.y+list.height).ceil();
    let viewport=viewport(full,list,window).ok_or("inspector area too small")?;
    let (frame,caret)=coordinator.render_frame(animation,viewport,window)?;
    let mut spans=Vec::new();
    for (i,line) in list_text.lines().enumerate(){
        if i>=160{return Err("too many object list lines".into());}
        let line_rect=rect(full.x+4.,full.y+4.+i as f32*26.,(full.width-4.).max(0.),26.);
        if let Some(clip)=line_rect.intersect(panel_clip) {spans.push(Span{text:line.into(),origin:[line_rect.x,line_rect.y],clip,color:[245,245,245,255]});}
    }
    let heading=if coordinator.has_error()&&coordinator.active(){"Ошибка: исправьте ввод или Esc"}else if coordinator.has_error(){"Ошибка инспектора — F8: детали"}else if frame.omitted_modules.is_empty(){"База — несохранённый черновик"}else{"База — не все источники доступны"};
    let title=rect(panel_region.x,y,panel_region.width,26.);
    if let Some(clip)=title.intersect(panel_region){spans.push(Span{text:heading.into(),origin:[title.x+4.,title.y+4.],clip,color:[235,235,235,255]});}
    spans.extend(frame.paint.base_text);
    if spans.len()>256{return Err("too many inspector text spans".into());}
    let popup_region=frame.layout.popup.as_ref().and_then(|p|integer_region(p.bounds,window));
    if frame.layout.popup.is_some()&&popup_region.is_none(){return Err("invalid popup region".into());}
    Ok(SurfacePlan{base:frame.paint.base,overlay:frame.paint.overlay,panel_spans:spans,panel_region,popup_spans:frame.paint.popup_text,popup_region,caret})
}
