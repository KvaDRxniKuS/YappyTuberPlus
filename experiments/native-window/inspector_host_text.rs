//! Converts an inspector text plan to bounded SDL text canvases. The caller
//! selects the actual window and keeps the prior rendered frame on failure.
//! This adapter does not handle focus, events, DPI scaling or publication.
use native_ui_core::{inspector_paint::Span,Rect};
use std::ffi::{c_char,c_int,CString};

#[repr(C)]
struct HostPanelSpan {text:*const c_char,x:c_int,y:c_int,w:c_int,h:c_int,r:u8,g:u8,b:u8,a:u8,dx:c_int,dy:c_int}
unsafe extern "C" {
    fn host_panel_spans(spans:*const HostPanelSpan,count:u32,x:c_int,y:c_int,w:c_int,h:c_int)->c_int;
    fn host_popup_spans(spans:*const HostPanelSpan,count:u32,x:c_int,y:c_int,w:c_int,h:c_int)->c_int;
}
struct Prepared {strings:Vec<CString>,spans:Vec<HostPanelSpan>,region:[i32;4]}
impl Prepared {
    fn new(spans:&[Span],region:Rect)->Result<Self,&'static str>{
        if spans.len()>256||![region.x,region.y,region.width,region.height].iter().all(|x|x.is_finite()&&x.fract()==0.)||region.width<=0.||region.height<=0.||region.width>4096.||region.height>4096.||region.x.abs()>100000.||region.y.abs()>100000.{return Err("invalid inspector text region");}
        let mut strings=Vec::with_capacity(spans.len());let mut positions=Vec::with_capacity(spans.len());
        for span in spans {
            if !span.origin.iter().all(|x|x.is_finite()) {return Err("invalid text origin");}
            let Some(clip)=span.clip.intersect(region) else {continue;};
            // Inward rounding cannot put glyph pixels outside the logical clip.
            let x=(clip.x-region.x).ceil() as i32;let y=(clip.y-region.y).ceil() as i32;
            let right=(clip.x+clip.width-region.x).floor() as i32;let bottom=(clip.y+clip.height-region.y).floor() as i32;
            if right<=x||bottom<=y {continue;}
            let ox=(span.origin[0]-region.x).floor();let oy=(span.origin[1]-region.y).floor();
            if ox < -8192. || ox > 12288. || oy < -8192. || oy > 12288. {return Err("text origin outside canvas");}
            let dx=ox as i32-x;let dy=oy as i32-y;if dx.abs()>8192||dy.abs()>8192{return Err("text offset outside canvas");}
            let text=CString::new(span.text.as_str()).map_err(|_|"invalid text")?;if text.as_bytes().len()>4096{return Err("text too long");}
            strings.push(text);positions.push((x,y,right-x,bottom-y,dx,dy,span.color));
        }
        let spans=positions.into_iter().zip(strings.iter()).map(|((x,y,w,h,dx,dy,c),s)|HostPanelSpan{text:s.as_ptr(),x,y,w,h,r:c[0],g:c[1],b:c[2],a:c[3],dx,dy}).collect();
        Ok(Self{strings,spans,region:[region.x as i32,region.y as i32,region.width as i32,region.height as i32]})
    }
    fn upload(&self,popup:bool)->Result<(),&'static str>{
        let [x,y,w,h]=self.region;let count=self.spans.len() as u32;
        // C copies the strings synchronously; CString allocations survive the call.
        let ok=unsafe{if popup{host_popup_spans(self.spans.as_ptr(),count,x,y,w,h)}else{host_panel_spans(self.spans.as_ptr(),count,x,y,w,h)}};
        if ok==0{Err("inspector text upload failed")}else{Ok(())}
    }
}
#[allow(dead_code)]
pub fn upload(spans:&[Span],region:Rect,popup:bool)->Result<(),&'static str>{Prepared::new(spans,region)?.upload(popup)}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn clips_without_moving_origin_and_rejects_bad_input(){
        let s=Span{text:"Привет".into(),origin:[8.,6.],clip:Rect{x:10.5,y:11.2,width:15.,height:10.},color:[1,2,3,4]};
        let region=Rect{x:10.,y:10.,width:100.,height:50.};let p=Prepared::new(&[s.clone()],region).unwrap();
        assert_eq!((p.spans[0].x,p.spans[0].y,p.spans[0].w,p.spans[0].h,p.spans[0].dx,p.spans[0].dy),(1,2,14,9,-3,-6));
        assert_eq!(p.strings[0].to_str().unwrap(),"Привет");
        let bad=Span{text:"a\0b".into(),..s};assert!(Prepared::new(&[bad],region).is_err());
        assert!(Prepared::new(&[],Rect{width:4097.,..region}).is_err());
    }
}
