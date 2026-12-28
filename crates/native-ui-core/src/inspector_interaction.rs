//! Bounded layout and pointer capture for the experimental inspector.
//! The host supplies the current field and filtered choice count each frame.
//! It must invalidate the generation on selection, draft, catalog, focus or
//! window changes; this module cannot observe any of those changes itself.
use crate::{inspector_grid::{BaseField,Grid},inspector_popup,Rect};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Target { Field(BaseField), Toggle(BaseField), Search, Category(usize), Choice(usize), PopupBackground, Outside }
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct ChoiceRow {pub index:usize,pub bounds:Rect,pub visible:Option<Rect>}
#[derive(Clone,Debug)]
pub struct Popup {
    pub bounds:Rect,pub search:Rect,pub tabs:[Rect;4],pub list:Rect,
    pub rows:Vec<ChoiceRow>,pub count:usize,pub scroll:usize,pub max_scroll:usize,
}
#[derive(Clone,Debug)]
pub struct InspectorLayout {pub grid:Grid,pub popup:Option<Popup>}

impl InspectorLayout {
    /// Geometry is window-local logical pixels. Popup is clipped to the window,
    /// not the inspector grid, and obscures underlying controls. A popup whose
    /// anchor is entirely clipped is omitted. Choice rows use integer scrolling
    /// and are bounded to visible rows even for a very large catalog.
    pub fn new(viewport:Rect,window:Rect,scroll:f32,label_height:f32,open:Option<(BaseField,usize,usize)>)->Option<Self>{
        Self::with_row_heights(viewport,window,scroll,label_height,open,[26.;3])
    }
    /// Expanded rows are opt-in. Popup anchoring and clipping use the same
    /// resulting grid as drawing and hit testing.
    pub fn with_row_heights(viewport:Rect,window:Rect,scroll:f32,label_height:f32,open:Option<(BaseField,usize,usize)>,input_heights:[f32;3])->Option<Self>{
        Self::with_text_heights(viewport,window,scroll,label_height,open,input_heights,26.)
    }
    /// Popup search can grow independently; it never overlaps category tabs.
    /// Short windows cap the expansion rather than place controls offscreen.
    pub fn with_text_heights(viewport:Rect,window:Rect,scroll:f32,label_height:f32,open:Option<(BaseField,usize,usize)>,input_heights:[f32;3],search_height:f32)->Option<Self>{
        if !window.valid() || window.width<=0. || window.height<=0. || !search_height.is_finite() || !(26. ..=128.).contains(&search_height) {return None;}
        let viewport=viewport.intersect(window)?;
        let grid=Grid::with_row_heights(viewport,scroll,label_height,input_heights)?;
        let popup=if let Some((field,count,requested_scroll))=open {
            let cell=grid.cells.iter().find(|cell|cell.field==field)?;
            if cell.visible_input.is_none(){None}else{
                let local=Rect{x:cell.input.x-window.x,y:cell.input.y-window.y,..cell.input};
                let p=inspector_popup::place(local,window.width,window.height)?;
                let bounds=Rect{x:window.x+p.left,y:window.y+p.top,width:p.width,height:p.max_height}.intersect(window)?;
                let height=search_height.min((bounds.height-64.).max(26.));
                let search=Rect{x:bounds.x+4.,y:bounds.y+4.,width:(bounds.width-8.).max(0.),height};
                let tabs_y=search.y+search.height+4.;let tab_width=(bounds.width-8.).max(0.)/4.;
                let tabs=std::array::from_fn(|i|Rect{x:bounds.x+4.+i as f32*tab_width,y:tabs_y,width:tab_width,height:24.});
                let list_y=tabs_y+28.;let list=Rect{x:bounds.x+4.,y:list_y,width:(bounds.width-8.).max(0.),height:(bounds.y+bounds.height-list_y-4.).max(0.)};
                let capacity=(list.height/26.).ceil() as usize;
                let full=(list.height/26.).floor() as usize;
                let max_scroll=count.saturating_sub(full.max(1));let scroll=requested_scroll.min(max_scroll);
                let end=scroll.saturating_add(capacity).min(count);
                let rows=(scroll..end).map(|index|{let bounds=Rect{x:list.x,y:list.y+(index-scroll) as f32*26.,width:list.width,height:26.};ChoiceRow{index,bounds,visible:list.intersect(bounds)}}).collect();
                Some(Popup{bounds,search,tabs,list,rows,count,scroll,max_scroll})
            }
        }else{None};
        Some(Self{grid,popup})
    }
    pub fn hit(&self,x:f32,y:f32)->Target {
        if let Some(p)=&self.popup {if p.bounds.contains(x,y){
            if p.search.intersect(p.bounds).is_some_and(|r|r.contains(x,y)){return Target::Search;}
            for (i,tab) in p.tabs.iter().enumerate(){if tab.intersect(p.bounds).is_some_and(|r|r.contains(x,y)){return Target::Category(i);}}
            for row in &p.rows{if row.visible.is_some_and(|r|r.contains(x,y)){return Target::Choice(row.index);}}
            return Target::PopupBackground;
        }}
        for cell in &self.grid.cells {if let Some(visible)=cell.visible_input {if visible.contains(x,y){
            let toggle=Rect{x:(cell.input.x+cell.input.width-24.).max(cell.input.x),y:cell.input.y,width:cell.input.width.min(24.),height:cell.input.height};
            return if toggle.contains(x,y){Target::Toggle(cell.field)}else{Target::Field(cell.field)};
        }}}
        Target::Outside
    }
}

/// Capture a pointer-down only once and accept release only on the same target
/// and generation. Outside/background are reported so the host can apply its
/// explicit focus/blur policy; this type never commits a field itself.
#[derive(Default)]
pub struct PointerCapture {pressed:Option<(u64,Target)>}
impl PointerCapture {
    pub fn down(&mut self,generation:u64,layout:&InspectorLayout,x:f32,y:f32)->Target {let hit=layout.hit(x,y);self.pressed=Some((generation,hit));hit}
    pub fn up(&mut self,generation:u64,layout:&InspectorLayout,x:f32,y:f32)->Option<Target> {let (old,target)=self.pressed.take()?;if old==generation && target==layout.hit(x,y){Some(target)}else{None}}
    pub fn cancel(&mut self){self.pressed=None;}
}

#[cfg(test)] mod tests {
    use super::*;
    fn r(x:f32,y:f32,width:f32,height:f32)->Rect{Rect{x,y,width,height}}
    #[test] fn popup_overlaps_grid_and_precedes_underlying_input(){
        let l=InspectorLayout::new(r(0.,0.,300.,180.),r(0.,0.,800.,600.),0.,12.,Some((BaseField::X,100,0))).unwrap();
        let p=l.popup.as_ref().unwrap();assert_eq!(p.bounds,r(8.,46.,320.,320.));
        assert_eq!(l.hit(p.search.x+1.,p.search.y+1.),Target::Search);
        assert_eq!(l.hit(p.tabs[2].x+1.,p.tabs[2].y+1.),Target::Category(2));
        assert_eq!(l.hit(p.rows[0].bounds.x+1.,p.rows[0].bounds.y+1.),Target::Choice(0));
        assert_eq!(l.hit(1.,85.),Target::Field(BaseField::SizeX));
        assert_eq!(l.hit(90.,40.),Target::Toggle(BaseField::X));
    }
    #[test] fn scrolling_is_bounded_clipped_and_hidden_anchor_closes(){
        let l=InspectorLayout::new(r(0.,0.,300.,70.),r(0.,0.,360.,120.),0.,12.,Some((BaseField::X,usize::MAX,usize::MAX))).unwrap();
        let p=l.popup.as_ref().unwrap();assert!(p.rows.len()<=12);assert_eq!(p.scroll,p.max_scroll);assert!(p.rows.iter().all(|r|r.visible.is_some()));
        if let Some(row)=p.rows.last(){let v=row.visible.unwrap();assert_eq!(l.hit(v.x+1.,v.y+1.),Target::Choice(row.index));assert_ne!(l.hit(v.x+1.,p.list.y+p.list.height),Target::Choice(row.index));}
        let l=InspectorLayout::new(r(0.,0.,300.,30.),r(0.,0.,360.,120.),1000.,12.,Some((BaseField::X,2,0))).unwrap();assert!(l.popup.is_none());
        assert!(InspectorLayout::new(r(0.,0.,300.,30.),r(0.,0.,f32::NAN,120.),0.,12.,None).is_none());
    }
    #[test] fn expanded_row_anchors_popup_and_hit_tests_at_new_positions(){
        let viewport=r(0.,0.,300.,250.);let window=r(0.,0.,800.,600.);let l=InspectorLayout::with_row_heights(viewport,window,0.,12.,Some((BaseField::X,0,0)),[62.,26.,26.]).unwrap();
        let p=l.popup.as_ref().unwrap();assert!(p.bounds.y>=l.grid.cells[0].input.y+l.grid.cells[0].input.height);assert_eq!(l.hit(10.,100.),Target::PopupBackground);
        let l=InspectorLayout::with_row_heights(viewport,window,0.,12.,None,[62.,26.,26.]).unwrap();assert_eq!(l.hit(10.,70.),Target::Field(BaseField::X));assert_eq!(l.hit(10.,101.),Target::Field(BaseField::SizeX));
        assert!(InspectorLayout::with_row_heights(viewport,window,0.,12.,None,[26.,-1.,26.]).is_none());
    }
    #[test] fn expanded_popup_search_keeps_tabs_and_choices_below_it(){
        let viewport=r(0.,0.,300.,250.);let window=r(0.,0.,800.,600.);
        let layout=InspectorLayout::with_text_heights(viewport,window,0.,12.,Some((BaseField::X,20,0)),[26.;3],80.).unwrap();let popup=layout.popup.unwrap();
        assert_eq!(popup.search.height,80.);assert_eq!(popup.tabs[0].y,popup.search.y+84.);assert_eq!(popup.list.y,popup.tabs[0].y+28.);assert!(popup.rows.iter().all(|r|r.bounds.y>=popup.list.y));
        let small=InspectorLayout::with_text_heights(viewport,r(0.,0.,400.,120.),0.,12.,Some((BaseField::X,20,0)),[26.;3],128.).unwrap().popup.unwrap();assert!(small.search.height<=small.bounds.height-4.);assert!(InspectorLayout::with_text_heights(viewport,window,0.,12.,None,[26.;3],129.).is_none());
    }
    #[test] fn capture_cannot_activate_stale_or_moved_targets(){
        let l=InspectorLayout::new(r(0.,0.,300.,180.),r(0.,0.,800.,600.),0.,12.,None).unwrap();let mut p=PointerCapture::default();
        assert_eq!(p.down(1,&l,10.,40.),Target::Field(BaseField::X));assert_eq!(p.up(2,&l,10.,40.),None);assert_eq!(p.up(1,&l,10.,40.),None);
        p.down(3,&l,10.,40.);assert_eq!(p.up(3,&l,150.,40.),None);
        p.down(4,&l,10.,40.);p.cancel();assert_eq!(p.up(4,&l,10.,40.),None);
        p.down(5,&l,10.,40.);assert_eq!(p.up(5,&l,10.,40.),Some(Target::Field(BaseField::X)));
    }
}
