//! Measured soft-wrap geometry for the prototype's ordinary single-line field.
//! Enter and pasted newlines keep their existing single-line semantics: visual
//! line breaks here never change the stored string. Host rendering and events
//! must publish and use the same snapshot.
use crate::wrapped_text::WrappedText;

pub const LINE_HEIGHT:f32=24.;
pub const MAX_VISIBLE_LINES:usize=4;

#[derive(Clone,Debug)]
pub struct FieldLayout {
    pub layout:WrappedText,
    /// Field height, including its four-pixel padding on every side.
    pub height:f32,
    /// Index of the first visible line. Scrolling is vertical, in whole lines.
    pub first_line:usize,
    pub lines:Vec<String>,
    /// Rectangles relative to the field origin, clipped to its content box.
    pub selection:Vec<[f32;4]>,
    pub caret:[f32;4],
    pub content_width:f32,
}
impl FieldLayout {
    pub fn new(text:&str,caret:usize,selection:(usize,usize),upstream:bool,field_width:f32,measure:impl FnMut(&str)->f32)->Result<Self,&'static str>{
        Self::with_scroll(text,caret,selection,upstream,field_width,0,measure)
    }
    /// Keep the previous viewport while the caret remains visible. Scrolling
    /// follows the caret only when necessary, avoiding jumps during a drag.
    pub fn with_scroll(text:&str,caret:usize,selection:(usize,usize),upstream:bool,field_width:f32,previous_first:usize,measure:impl FnMut(&str)->f32)->Result<Self,&'static str>{
        Self::with_viewport(text,caret,selection,upstream,field_width,previous_first,MAX_VISIBLE_LINES,measure)
    }
    /// The host limits rows to the available window height before measuring.
    pub fn with_viewport(text:&str,caret:usize,selection:(usize,usize),upstream:bool,field_width:f32,previous_first:usize,max_lines:usize,measure:impl FnMut(&str)->f32)->Result<Self,&'static str>{
        if max_lines==0 || max_lines>MAX_VISIBLE_LINES{return Err("invalid field viewport");}
        if !field_width.is_finite()||field_width<=8.||selection.0>selection.1||![caret,selection.0,selection.1].iter().all(|&i|text.is_char_boundary(i)){return Err("invalid field geometry");}
        let content_width=field_width-8.;let layout=WrappedText::new(text,content_width,measure)?;
        let caret=layout.snap_after(caret).ok_or("invalid field caret")?;
        let (start,end)=if selection.0==selection.1 {(caret,caret)}else{(layout.snap_before(selection.0).ok_or("invalid field selection")?,layout.snap_after(selection.1).ok_or("invalid field selection")?)};
        let (line,x)=layout.caret_affine(caret,upstream).ok_or("invalid field caret")?;
        let visible=layout.lines.len().min(max_lines);let mut first_line=previous_first.min(layout.lines.len()-visible);
        if line<first_line{first_line=line;}else if line>=first_line+visible{first_line=line+1-visible;}
        let height=8.+visible as f32*LINE_HEIGHT;
        let lines=layout.lines.iter().skip(first_line).take(visible).map(|row|text[row.start..row.end].to_owned()).collect();
        let mut rects=Vec::new();for (row,a,b) in layout.selection(start,end).ok_or("invalid field selection")? {
            if row<first_line||row>=first_line+visible{continue;}let a=a.clamp(0.,content_width);let b=b.clamp(0.,content_width);if b>a{rects.push([4.+a,4.+(row-first_line) as f32*LINE_HEIGHT,b-a,LINE_HEIGHT]);}
        }
        let caret=[4.+x.clamp(0.,(content_width-1.).max(0.)),4.+(line-first_line) as f32*LINE_HEIGHT,1.,LINE_HEIGHT];
        Ok(Self{layout,height,first_line,lines,selection:rects,caret,content_width})
    }
    /// Map a pointer relative to the field to the closest visible visual line.
    /// Horizontal position is measured from the content origin.
    pub fn pointer(&self,x:f32,y:f32)->Option<(usize,f32)>{
        if !x.is_finite()||!y.is_finite()||self.lines.is_empty(){return None;}
        let row=((y-4.)/LINE_HEIGHT).floor().max(0.).min((self.lines.len()-1) as f32) as usize;
        Some((self.first_line+row,x-4.))
    }
}
#[cfg(test)] mod tests {
 use super::*;
 fn measure(s:&str)->f32{use unicode_segmentation::UnicodeSegmentation;s.graphemes(true).count() as f32*10.}
 #[test] fn expands_then_scrolls_without_changing_the_text(){
    let text="абвгдежзий";let f=FieldLayout::new(text,text.len(),(0,text.len()),false,28.,measure).unwrap();
    assert_eq!(f.height,104.);assert_eq!(f.first_line,1);assert_eq!(f.lines,vec!["вг","де","жз","ий"]);assert_eq!(f.selection.len(),4);assert_eq!(f.caret,[23.,76.,1.,24.]);
    assert_eq!(f.pointer(14.,5.),Some((1,10.)));assert_eq!(f.pointer(14.,-100.),Some((1,10.)));assert_eq!(f.pointer(14.,1000.),Some((4,10.)));assert_eq!(text,"абвгдежзий");
 }
 #[test] fn affinity_selection_and_preedit_snap_share_line_geometry(){
    let f=FieldLayout::new("abcd",2,(1,3),true,28.,measure).unwrap();assert_eq!(f.lines,vec!["ab","cd"]);assert_eq!(f.caret,[23.,4.,1.,24.]);assert_eq!(f.selection,vec![[14.,4.,10.,24.],[4.,28.,10.,24.]]);
    let f=FieldLayout::new("ae\u{301}b",2,(2,2),false,28.,measure).unwrap();assert_eq!(f.lines,vec!["ae\u{301}","b"]);assert!(f.selection.is_empty());assert_eq!(f.caret,[4.,28.,1.,24.]);
    assert!(FieldLayout::new("ё",1,(0,0),false,28.,measure).is_err());assert!(FieldLayout::new("a",0,(0,0),false,8.,measure).is_err());
 }
 #[test] fn previous_viewport_stays_stable_until_caret_leaves_it(){
    let text="abcdefghij";let previous=FieldLayout::new(text,10,(10,10),false,28.,measure).unwrap();assert_eq!(previous.first_line,1);
    let inside=FieldLayout::with_scroll(text,2,(2,2),false,28.,previous.first_line,measure).unwrap();assert_eq!(inside.first_line,1);
    let above=FieldLayout::with_scroll(text,0,(0,0),false,28.,inside.first_line,measure).unwrap();assert_eq!(above.first_line,0);
    let below=FieldLayout::with_scroll(text,10,(10,10),false,28.,above.first_line,measure).unwrap();assert_eq!(below.first_line,1);
 }
 #[test] fn small_viewports_limit_rows_and_reveal_the_caret(){
    let f=FieldLayout::with_viewport("abcdefgh",8,(0,8),false,28.,0,2,measure).unwrap();assert_eq!(f.height,56.);assert_eq!(f.first_line,2);assert_eq!(f.lines,vec!["ef","gh"]);assert_eq!(f.caret[1],28.);assert_eq!(f.selection.len(),2);
    assert!(FieldLayout::with_viewport("a",0,(0,0),false,28.,0,0,measure).is_err());assert!(FieldLayout::with_viewport("a",0,(0,0),false,28.,0,5,measure).is_err());
 }
 #[test] fn short_text_keeps_original_field_height(){let f=FieldLayout::new("abc",1,(0,0),false,100.,measure).unwrap();assert_eq!(f.height,32.);assert_eq!(f.first_line,0);assert_eq!(f.lines,vec!["abc"]);}
}
