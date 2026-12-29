//! Single-line text state for the window prototype. Glyph layout, clipboard,
//! accessibility and platform input method behavior are deliberately external.
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {pub text:String,pub start:i32,pub length:i32}
#[derive(Debug,Clone)]
struct Snapshot {text:String,caret:usize,anchor:usize,upstream:bool,upstream_width:Option<f32>}
#[derive(Debug, Clone, Default)]
pub struct TextField {
    text:String, caret:usize, anchor:usize, composition:Option<Composition>, focused:bool,
    undo:Vec<Snapshot>,redo:Vec<Snapshot>,upstream:bool,upstream_width:Option<f32>,preferred_x:Option<(f32,f32)>,
}
impl TextField {
    pub fn new(text:&str)->Self {let text=text.replace(['\r','\n','\0'],"");let end=text.len();Self{text,caret:end,anchor:end,composition:None,focused:false,undo:Vec::new(),redo:Vec::new(),upstream:false,upstream_width:None,preferred_x:None}}
    pub fn text(&self)->&str {&self.text}
    pub fn composition(&self)->Option<&Composition> {self.composition.as_ref()}
    pub fn caret(&self)->usize {self.caret}
    pub fn caret_upstream(&self)->bool {self.composition.is_none()&&self.upstream}
    /// Affinity belongs to the geometry at the width where it was set.
    pub fn caret_upstream_for(&self,width:f32)->bool {self.caret_upstream()&&self.upstream_width==Some(width)}
    /// Selected committed text only; composition belongs to the platform IME.
    pub fn selected_text(&self)->Option<&str>{if !self.focused||self.composition.is_some(){return None;}let (a,b)=self.selection();(a!=b).then(||&self.text[a..b])}
    pub fn focused(&self)->bool {self.focused}
    /// Display text, caret byte offset, and byte range to highlight. Preedit
    /// cursor positions supplied by SDL are treated as Unicode scalar indices;
    /// real IME behavior still needs platform verification.
    pub fn display_parts(&self)->(String,usize,(usize,usize)) {
        let (a,b)=self.selection();
        if let Some(preedit)=&self.composition {
            let preview=preedit.text.replace(['\r','\n','\0'],"");
            let offset=preview.char_indices().map(|(i,_)|i).chain(std::iter::once(preview.len()))
                .nth(preedit.start.max(0) as usize).unwrap_or(preview.len());
            (format!("{}{}{}",&self.text[..a],preview,&self.text[b..]),a+offset,(a,a+preview.len()))
        } else {(self.text.clone(),self.caret,(a,b))}
    }
    pub fn display(&self)->String {self.display_parts().0}
    pub fn focus(&mut self) {self.focused=true;}
    /// Cancel only the uncommitted IME preview, not the user's committed text.
    pub fn blur(&mut self) {self.focused=false;self.composition=None;self.upstream=false;self.upstream_width=None;self.preferred_x=None;}
    pub fn preedit(&mut self,text:&str,start:i32,length:i32) {
        if !self.focused{return;}
        self.upstream=false;self.upstream_width=None;self.preferred_x=None;self.composition=if text.is_empty(){None}else{Some(Composition{text:text.to_owned(),start,length})};
    }
    fn selection(&self)->(usize,usize) {(self.anchor.min(self.caret),self.anchor.max(self.caret))}
    fn normalize(&mut self) {
        let pos=self.caret;
        self.caret=self.text.grapheme_indices(true).map(|(i,_)|i).chain(std::iter::once(self.text.len())).find(|&i|i>=pos).unwrap_or(self.text.len());
        self.anchor=self.caret;
    }
    fn snapshot(&self)->Snapshot{Snapshot{text:self.text.clone(),caret:self.caret,anchor:self.anchor,upstream:self.upstream,upstream_width:self.upstream_width}}
    fn trim_history(history:&mut Vec<Snapshot>){
        let mut bytes=history.iter().fold(0usize,|n,s|n.saturating_add(s.text.len()));
        while history.len()>1 && (history.len()>100||bytes>4*1024*1024){bytes=bytes.saturating_sub(history.remove(0).text.len());}
    }
    fn replace_selection(&mut self,value:&str) {
        let previous=self.snapshot();self.upstream=false;self.upstream_width=None;self.preferred_x=None;let (a,b)=self.selection();if &self.text[a..b]==value {self.caret=a+value.len();self.normalize();return;}
        self.text.replace_range(a..b,value);self.caret=a+value.len();self.normalize();
        self.undo.push(previous);Self::trim_history(&mut self.undo);self.redo.clear();
    }
    /// Local text history only; does not affect the project history. IME owns
    /// preedit until it commits or cancels, so shortcuts cannot alter it.
    pub fn undo(&mut self)->bool{
        if !self.focused||self.composition.is_some(){return false;}let Some(previous)=self.undo.pop() else{return false};
        let current=self.snapshot();self.text=previous.text;self.caret=previous.caret;self.anchor=previous.anchor;self.upstream=previous.upstream;self.upstream_width=previous.upstream_width;self.preferred_x=None;self.redo.push(current);Self::trim_history(&mut self.redo);true
    }
    pub fn redo(&mut self)->bool{
        if !self.focused||self.composition.is_some(){return false;}let Some(next)=self.redo.pop() else{return false};
        let current=self.snapshot();self.text=next.text;self.caret=next.caret;self.anchor=next.anchor;self.upstream=next.upstream;self.upstream_width=next.upstream_width;self.preferred_x=None;self.undo.push(current);Self::trim_history(&mut self.undo);true
    }
    pub fn commit(&mut self,value:&str) {
        if !self.focused{return;}
        self.composition=None;
        let value=value.replace(['\r','\n','\0'],"");
        if !value.is_empty(){self.replace_selection(&value);}
    }
    /// Pick the nearest grapheme boundary from measured prefix widths. A
    /// platform shaper supplies widths; IME preedit is left to the IME.
    pub fn move_to_x(&mut self,x:f32,extend:bool,mut measure:impl FnMut(&str)->f32)->bool {
        if !self.focused || self.composition.is_some() || !x.is_finite(){return false;}
        let boundaries:Vec<usize>=self.text.grapheme_indices(true).map(|(i,_)|i).chain(std::iter::once(self.text.len())).collect();
        let mut lo=0usize;let mut hi=boundaries.len()-1;
        while lo<hi {let mid=lo+(hi-lo)/2;let w=measure(&self.text[..boundaries[mid]]);if !w.is_finite(){return false;}if w<x {lo=mid+1}else{hi=mid;}}
        let mut index=lo;
        if index>0 {let prev=measure(&self.text[..boundaries[index-1]]);let next=measure(&self.text[..boundaries[index]]);
            if !prev.is_finite()||!next.is_finite(){return false;}if x-prev<=next-x{index-=1;}}
        self.caret=boundaries[index];self.upstream=false;self.upstream_width=None;self.preferred_x=None;if !extend {self.anchor=self.caret;}true
    }
    /// Map a visual wrapped line/column to a committed grapheme boundary.
    /// The layout is rebuilt from the current value so edits cannot leave a
    /// stale hit map. IME keeps ownership of the caret during composition.
    pub fn move_to_wrapped(&mut self,line:usize,x:f32,extend:bool,width:f32,measure:impl FnMut(&str)->f32)->bool {
        if !self.focused||self.composition.is_some(){return false;}
        let Ok(layout)=crate::wrapped_text::WrappedText::new(&self.text,width,measure) else{return false;};
        let Some(offset)=layout.hit(line,x) else{return false;};self.caret=offset;self.upstream=layout.upstream_at(line,offset);self.upstream_width=self.upstream.then_some(width);self.preferred_x=None;if !extend{self.anchor=offset;}true
    }
    /// Move one visual line, preserving the preferred measured column across
    /// shorter lines until another edit, pointer move, or width change.
    pub fn move_wrapped_vertical(&mut self,down:bool,extend:bool,width:f32,measure:impl FnMut(&str)->f32)->bool {
        if !self.focused||self.composition.is_some(){return false;}
        let Ok(layout)=crate::wrapped_text::WrappedText::new(&self.text,width,measure) else{return false;};
        let Some((line,x))=layout.caret_affine(self.caret,self.caret_upstream_for(width)) else{return false;};
        let x=self.preferred_x.filter(|&(w,_)|w==width).map(|(_,x)|x).unwrap_or(x);
        let target=if down {line.checked_add(1)}else{line.checked_sub(1)};
        let Some((target,offset))=target.and_then(|i|layout.hit(i,x).map(|offset|(i,offset))) else{return false;};
        self.caret=offset;self.upstream=layout.upstream_at(target,offset);self.upstream_width=self.upstream.then_some(width);self.preferred_x=Some((width,x));if !extend{self.anchor=offset;}true
    }
    pub fn left(&mut self,select:bool) {
        if !self.focused || self.composition.is_some(){return;}
        self.upstream=false;self.upstream_width=None;self.preferred_x=None;let (a,b)=self.selection();
        self.caret=if !select && a!=b {a} else {self.text.grapheme_indices(true).map(|(i,_)|i).take_while(|&i|i<self.caret).last().unwrap_or(0)};
        if !select {self.anchor=self.caret;}
    }
    pub fn right(&mut self,select:bool) {
        if !self.focused || self.composition.is_some(){return;}
        self.upstream=false;self.upstream_width=None;self.preferred_x=None;let (a,b)=self.selection();
        self.caret=if !select && a!=b {b} else {self.text.grapheme_indices(true).map(|(i,_)|i).chain(std::iter::once(self.text.len())).find(|&i|i>self.caret).unwrap_or(self.text.len())};
        if !select {self.anchor=self.caret;}
    }
    /// Standard single-line navigation/selection; never acts on IME preedit.
    pub fn home(&mut self,select:bool){if !self.focused||self.composition.is_some(){return;}self.upstream=false;self.upstream_width=None;self.preferred_x=None;self.caret=0;if !select{self.anchor=self.caret;}}
    pub fn end(&mut self,select:bool){if !self.focused||self.composition.is_some(){return;}self.upstream=false;self.upstream_width=None;self.preferred_x=None;self.caret=self.text.len();if !select{self.anchor=self.caret;}}
    pub fn select_all(&mut self){if !self.focused||self.composition.is_some(){return;}self.upstream=false;self.upstream_width=None;self.preferred_x=None;self.anchor=0;self.caret=self.text.len();}
    pub fn backspace(&mut self) {
        if !self.focused || self.composition.is_some(){return;}
        let (a,b)=self.selection();if a==b {self.left(true);}
        self.replace_selection("");
    }
    pub fn delete(&mut self) {
        if !self.focused || self.composition.is_some(){return;}
        let (a,b)=self.selection();if a==b {self.right(true);}
        self.replace_selection("");
    }
    /// Remove the committed selection and return it. Callers copy the returned
    /// text to the clipboard first and only keep the removal if the copy worked.
    pub fn cut_selection(&mut self)->Option<String> {
        let value=self.selected_text()?.to_owned();self.replace_selection("");Some(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wrapped_pointer_and_vertical_moves_respect_graphemes_selection_and_ime(){
        let measure=|s:&str|s.graphemes(true).count() as f32;let mut t=TextField::new("ёж🙂ab");
        assert!(!t.move_to_wrapped(1,0.,false,2.,measure));t.focus();
        assert!(t.move_to_wrapped(0,1.,false,2.,measure));assert_eq!(t.caret(),"ё".len());
        assert!(t.move_wrapped_vertical(true,true,2.,measure));assert_eq!(t.selected_text(),Some("ж🙂"));
        assert!(t.move_wrapped_vertical(true,false,2.,measure));assert_eq!(t.caret(),t.text().len());
        assert!(!t.move_wrapped_vertical(true,false,2.,measure));
        t.preedit("語",0,0);let old=t.caret();assert!(!t.move_to_wrapped(0,0.,false,2.,measure));assert!(!t.move_wrapped_vertical(false,false,2.,measure));assert_eq!(t.caret(),old);
        t.preedit("",0,0);assert!(!t.move_to_wrapped(5,0.,false,2.,measure));assert_eq!(t.caret(),old);
    }
    #[test] fn wrapped_navigation_retains_column_and_soft_boundary_affinity(){
        let measure=|s:&str|s.chars().map(|c|if c=='W'{4.}else{1.}).sum::<f32>();let mut t=TextField::new("aaaaWWaaaa");t.focus();
        assert!(t.move_to_wrapped(0,3.,false,4.,measure));assert_eq!(t.caret(),3);
        assert!(t.move_wrapped_vertical(true,false,4.,measure));assert_eq!(t.caret(),5);assert!(t.caret_upstream());
        assert!(t.move_wrapped_vertical(true,false,4.,measure));assert_eq!(t.caret(),6);assert!(t.caret_upstream());
        assert!(t.move_wrapped_vertical(true,false,4.,measure));assert_eq!(t.caret(),9);assert!(!t.caret_upstream());
        assert!(t.move_wrapped_vertical(false,false,4.,measure));assert_eq!(t.caret(),6);assert!(t.caret_upstream());
        t.left(false);assert!(!t.caret_upstream());assert_eq!(t.caret(),5);
        assert!(t.move_to_wrapped(0,4.,false,4.,measure));assert_eq!(t.caret(),4);assert!(t.caret_upstream_for(4.));assert!(!t.caret_upstream_for(3.));t.commit("x");assert!(!t.caret_upstream());assert!(t.undo());assert!(t.caret_upstream());
    }
    #[test] fn local_history_preserves_unicode_selection_and_rejects_ime(){
        let mut t=TextField::new("ёж🙂");t.focus();t.left(true);t.commit("A");assert_eq!(t.text(),"ёжA");
        assert!(t.undo());assert_eq!(t.text(),"ёж🙂");assert_eq!(t.selected_text(),Some("🙂"));assert!(t.redo());assert_eq!(t.text(),"ёжA");
        t.preedit("я",0,0);assert!(!t.undo());assert_eq!(t.text(),"ёжA");t.preedit("",0,0);assert!(t.undo());t.commit("B");assert_eq!(t.text(),"ёжB");assert!(!t.redo());
        t.blur();assert!(!t.undo());t.focus();assert!(t.undo());assert_eq!(t.text(),"ёж🙂");
    }
    #[test] fn cyrillic_composition_does_not_corrupt_committed_text() {
        let mut t=TextField::new("Привет");t.focus();t.preedit("мир",1,0);
        assert_eq!(t.text(),"Привет");assert_eq!(t.display(),"Приветмир");t.backspace();assert_eq!(t.text(),"Привет");
        t.commit(" мир");assert_eq!(t.text(),"Привет мир");assert!(t.composition().is_none());
        t.preedit("ж",0,1);t.blur();t.commit("x");assert_eq!(t.text(),"Привет мир");assert!(t.composition().is_none());
    }
    #[test] fn home_end_and_select_all_respect_focus_selection_and_preedit(){
        let mut t=TextField::new("Привет🙂");t.select_all();assert_eq!(t.display_parts().2,(t.text().len(),t.text().len()));
        t.focus();t.home(false);assert_eq!(t.caret(),0);t.end(true);assert_eq!(t.display_parts().2,(0,t.text().len()));
        t.commit("mouse.x");assert_eq!(t.text(),"mouse.x");t.select_all();t.preedit("ж",0,1);t.home(false);t.end(false);t.select_all();assert_eq!(t.text(),"mouse.x");
        t.preedit("",0,0);t.commit("3");assert_eq!(t.text(),"3");t.home(false);t.end(false);assert_eq!(t.caret(),1);
    }
    #[test] fn edits_move_and_delete_whole_graphemes_and_selection() {
        let mut t=TextField::new("аe\u{301}👩‍💻б");t.focus();
        t.left(false);t.backspace();assert_eq!(t.text(),"аe\u{301}б");
        t.left(true);t.commit("X");assert_eq!(t.text(),"аXб");
        t.left(false);t.delete();assert_eq!(t.text(),"аб");
    }
    #[test] fn joining_graphemes_keeps_caret_on_boundary() {
        let mut t=TextField::new("👩💻");t.focus();t.left(false);t.commit("\u{200d}");
        assert_eq!(t.text(),"👩‍💻");assert_eq!(t.caret(),t.text().len());
        t.backspace();assert_eq!(t.text(),"");
    }
    #[test] fn display_composition_cursor_and_selection_use_utf8_boundaries() {
        let mut t=TextField::new("аб");t.focus();t.left(true);
        let (shown,cursor,selection)=t.display_parts();assert_eq!(shown,"аб");assert_eq!(cursor,2);assert_eq!(selection,(2,4));
        t.preedit("ёж",1,0);let (shown,cursor,selection)=t.display_parts();
        assert_eq!(shown,"аёж");assert_eq!(cursor,4);assert_eq!(selection,(2,6));
    }
    #[test] fn mouse_caret_and_drag_select_unicode_graphemes() {
        let mut t=TextField::new("аe\u{301}👩‍💻б");t.focus();
        let width=|s:&str|s.graphemes(true).count() as f32*10.;
        assert!(t.move_to_x(14.,false,width));assert_eq!(t.caret(),"а".len());
        assert!(t.move_to_x(32.,true,width));assert_eq!(t.selection(),("а".len(),"аe\u{301}👩‍💻".len()));
        t.commit("X");assert_eq!(t.text(),"аXб");t.preedit("ж",0,0);assert!(!t.move_to_x(0.,false,width));
    }
    #[test] fn cut_removes_only_the_committed_selection_and_is_undoable() {
        let mut t=TextField::new("ab🙂cd");assert_eq!(t.cut_selection(),None);
        t.focus();assert_eq!(t.cut_selection(),None);
        t.left(false);t.left(false);t.left(true);
        assert_eq!(t.selected_text(),Some("🙂"));
        assert_eq!(t.cut_selection(),Some("🙂".to_owned()));
        assert_eq!(t.text(),"abcd");assert_eq!(t.caret(),2);assert_eq!(t.selected_text(),None);
        assert!(t.undo());assert_eq!(t.text(),"ab🙂cd");
        t.preedit("ж",0,1);assert_eq!(t.cut_selection(),None);assert_eq!(t.text(),"ab🙂cd");
        t.preedit("",0,0);t.blur();assert_eq!(t.cut_selection(),None);assert_eq!(t.text(),"ab🙂cd");
    }
    #[test] fn filters_single_line_controls_and_ignores_unfocused_input() {
        let mut t=TextField::new("x\ny");t.commit("bad");assert_eq!(t.text(),"xy");
        t.focus();t.commit("\r\n\0ж");assert_eq!(t.text(),"xyж");
    }
}
