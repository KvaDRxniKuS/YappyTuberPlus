//! Experimental grapheme-safe soft wrapping. This module is not yet connected
//! to the inspector or SDL: the platform supplies measurements and painting.
//! Byte offsets always refer to the unchanged UTF-8 display string, including
//! any IME preedit inserted by its owner. No line break is written to the text.
use unicode_segmentation::UnicodeSegmentation;

const MAX_BYTES:usize=65536;
const MAX_GRAPHEMES:usize=8192;
const MAX_MEASURED_BYTES:usize=8*1024*1024;

#[derive(Debug,Clone,PartialEq)]
pub struct Line {
    /// Half-open text range excluding the hard newline, if present.
    pub start:usize,
    pub end:usize,
    /// First offset on the next line. Greater than end for a hard newline.
    pub next:usize,
    /// Grapheme boundaries with x positions measured from the line origin.
    pub stops:Vec<(usize,f32)>,
}
#[derive(Debug,Clone,PartialEq)]
pub struct WrappedText {pub lines:Vec<Line>,len:usize}

impl WrappedText {
    /// Greedy wrap at grapheme boundaries. The measure function must shape a
    /// complete line prefix, not sum glyph advances. Single oversized clusters
    /// occupy a line alone. CRLF is treated as one explicit break.
    pub fn new(text:&str,width:f32,mut measure:impl FnMut(&str)->f32)->Result<Self,&'static str>{
        if text.len()>MAX_BYTES || !width.is_finite() || width<=0. {return Err("invalid wrapped text bounds");}
        let clusters:Vec<(usize,&str)>=text.grapheme_indices(true).collect();
        if clusters.len()>MAX_GRAPHEMES{return Err("wrapped text too long");}
        let mut lines=Vec::new();let mut start=0usize;let mut stops=vec![(0,0.)];let mut measured=0usize;
        for (i,g) in clusters {
            let end=i+g.len();
            if g=="\n"||g=="\r"||g=="\r\n" {
                lines.push(Line{start,end:i,next:end,stops});start=end;stops=vec![(start,0.)];continue;
            }
            measured=measured.checked_add(end-start).ok_or("wrapped text measurement budget")?;
            if measured>MAX_MEASURED_BYTES{return Err("wrapped text measurement budget");}
            let mut x=measure(&text[start..end]);if !x.is_finite()||x<0. {return Err("invalid wrapped text measurement");}
            if x>width && i>start {
                lines.push(Line{start,end:i,next:i,stops});start=i;stops=vec![(start,0.)];
                measured=measured.checked_add(g.len()).ok_or("wrapped text measurement budget")?;
                if measured>MAX_MEASURED_BYTES{return Err("wrapped text measurement budget");}
                x=measure(g);if !x.is_finite()||x<0. {return Err("invalid wrapped text measurement");}
            }
            stops.push((end,x));
        }
        lines.push(Line{start,end:text.len(),next:text.len(),stops});
        Ok(Self{lines,len:text.len()})
    }
    /// A soft-wrap boundary belongs to the following visual line; an explicit
    /// newline is owned by the preceding line until its next byte boundary.
    pub fn caret(&self,offset:usize)->Option<(usize,f32)>{self.caret_affine(offset,false)}
    /// Soft wraps have two visual positions for the same byte offset. Preserve
    /// the chosen side for pointer and vertical navigation without inserting a
    /// character or changing the underlying text.
    pub fn caret_affine(&self,offset:usize,upstream:bool)->Option<(usize,f32)>{
        if offset>self.len{return None;}
        for (i,line) in self.lines.iter().enumerate(){
            if offset==line.end && line.next==line.end && i+1<self.lines.len()&&!upstream{continue;}
            if let Some(&(_,x))=line.stops.iter().find(|&&(at,_)|at==offset){return Some((i,x));}
        }None
    }
    pub fn upstream_at(&self,line:usize,offset:usize)->bool{
        self.lines.get(line).is_some_and(|row|line+1<self.lines.len()&&row.end==offset&&row.next==offset)
    }
    /// Snap a UTF-8 offset to a display grapheme boundary without changing
    /// the underlying text. Useful for an IME cursor inside a composed cluster.
    pub fn snap_before(&self,offset:usize)->Option<usize>{
        if offset>self.len{return None;}self.lines.iter().flat_map(|line|line.stops.iter().map(|&(at,_)|at)).filter(|&at|at<=offset).max()
    }
    pub fn snap_after(&self,offset:usize)->Option<usize>{
        if offset>self.len{return None;}self.lines.iter().flat_map(|line|line.stops.iter().map(|&(at,_)|at)).filter(|&at|at>=offset).min()
    }
    /// Closest grapheme stop on a visual line. Do not assume advances are
    /// monotonic: ligatures and complex-script shaping may move a prefix.
    pub fn hit(&self,line:usize,x:f32)->Option<usize>{
        if !x.is_finite(){return None;}let line=self.lines.get(line)?;
        line.stops.iter().min_by(|a,b|(a.1-x).abs().total_cmp(&(b.1-x).abs())).map(|&(offset,_)|offset)
    }
    /// Per-line x ranges for a committed or preedit selection. Hard newline
    /// markers have no glyph width; the renderer may add its own indicator.
    pub fn selection(&self,start:usize,end:usize)->Option<Vec<(usize,f32,f32)>>{
        if start>end||self.caret(start).is_none()||self.caret(end).is_none(){return None;}
        let mut result=Vec::new();
        for (i,line) in self.lines.iter().enumerate(){
            let a=start.max(line.start);let b=end.min(line.end);if a>=b{continue;}
            let x0=line.stops.iter().find(|&&(at,_)|at==a)?.1;
            let x1=line.stops.iter().find(|&&(at,_)|at==b)?.1;
            result.push((i,x0.min(x1),x0.max(x1)));
        }Some(result)
    }
}

#[cfg(test)] mod tests {
 use super::*;
 fn count(s:&str)->f32{s.graphemes(true).count() as f32}
 #[test] fn wraps_unicode_without_mutating_or_splitting_clusters(){
    let s="ёж👩‍👩‍👧‍👦e\u{301}Z";let w=WrappedText::new(s,2.,count).unwrap();
    assert_eq!(w.lines.iter().map(|l|&s[l.start..l.end]).collect::<Vec<_>>(),vec!["ёж","👩‍👩‍👧‍👦e\u{301}","Z"]);
    assert_eq!(w.caret("ёж".len()),Some((1,0.)));assert_eq!(w.hit(1,0.7),Some("ёж👩‍👩‍👧‍👦".len()));assert_eq!(w.caret(1),None);
 }
 #[test] fn soft_boundary_has_two_visual_caret_positions_but_no_extra_byte(){
    let w=WrappedText::new("abcd",2.,count).unwrap();assert_eq!(w.caret(2),Some((1,0.)));assert_eq!(w.caret_affine(2,true),Some((0,2.)));assert!(w.upstream_at(0,2));assert!(!w.upstream_at(1,2));
    let hard=WrappedText::new("ab\ncd",2.,count).unwrap();assert!(!hard.upstream_at(0,2));assert_eq!(hard.caret_affine(2,false),Some((0,2.)));
 }
 #[test] fn preserves_explicit_newlines_empty_lines_and_crlf(){
    let s="a\r\n\nб\n";let w=WrappedText::new(s,10.,count).unwrap();
    assert_eq!(w.lines.iter().map(|l|&s[l.start..l.end]).collect::<Vec<_>>(),vec!["a","","б",""]);
    assert_eq!(w.caret(1),Some((0,1.)));assert_eq!(w.caret(2),None);assert_eq!(w.caret(3),Some((1,0.)));assert_eq!(w.caret(s.len()),Some((3,0.)));
 }
 #[test] fn selection_crosses_soft_and_hard_lines(){
    let s="abcd\nef";let w=WrappedText::new(s,2.,count).unwrap();assert_eq!(w.selection(1,7),Some(vec![(0,1.,2.),(1,0.,2.),(2,0.,2.)]));assert!(w.selection(7,1).is_none());
 }
 #[test] fn bounds_measurements_and_oversized_grapheme_are_safe(){
    assert!(WrappedText::new("x",0.,count).is_err());assert!(WrappedText::new("x",1.,|_|f32::NAN).is_err());assert!(WrappedText::new(&"x".repeat(MAX_BYTES+1),1.,count).is_err());
    let w=WrappedText::new("ab",0.5,count).unwrap();assert_eq!(w.lines.len(),2);assert_eq!(w.hit(9,0.),None);assert_eq!(w.hit(0,f32::INFINITY),None);
 }
 #[test] fn preedit_boundaries_can_be_snapped_without_splitting_clusters(){
    let s="ae\u{301}🙂";let w=WrappedText::new(s,1.,count).unwrap();let middle="ae".len();
    assert_eq!(w.caret(middle),None);assert_eq!(w.snap_before(middle),Some(1));assert_eq!(w.snap_after(middle),Some("ae\u{301}".len()));assert_eq!(w.snap_after(s.len()+1),None);
 }
 #[test] fn nonmonotonic_measures_use_nearest_stop(){
    let w=WrappedText::new("ab",10.,|s|if s=="a"{3.}else{2.}).unwrap();assert_eq!(w.hit(0,2.1),Some(2));
 }
}
