//! Geometry and hit-testing for the single-object «Базовая поза» grid.
//! Field order, labels and CSS dimensions follow Inspector.tsx and styles.css;
//! label height is supplied by the actual font layout. This is not a complete
//! inspector, and does not draw, handle keyboard input, or publish changes.
use crate::Rect;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BaseField {X,Y,Rotation,SizeX,SizeY,Layer,SkewX,SkewY,Opacity}
impl BaseField {
    pub const ALL:[Self;9]=[Self::X,Self::Y,Self::Rotation,Self::SizeX,Self::SizeY,Self::Layer,Self::SkewX,Self::SkewY,Self::Opacity];
    pub fn key(self)->&'static str {match self {Self::X=>"x",Self::Y=>"y",Self::Rotation=>"rotation",Self::SizeX=>"sizeX",Self::SizeY=>"sizeY",Self::Layer=>"layer",Self::SkewX=>"skewX",Self::SkewY=>"skewY",Self::Opacity=>"opacity"}}
    pub fn label(self)->&'static str {match self {Self::X=>"Позиция X",Self::Y=>"Позиция Y",Self::Rotation=>"Поворот",Self::SizeX=>"Масштаб X",Self::SizeY=>"Масштаб Y",Self::Layer=>"Слой",Self::SkewX=>"Наклон X",Self::SkewY=>"Наклон Y",Self::Opacity=>"Непрозрачность"}}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Cell {pub field:BaseField,pub label:Rect,pub input:Rect,pub visible_label:Option<Rect>,pub visible_input:Option<Rect>}
#[derive(Clone,Debug)]
pub struct Grid {pub cells:[Cell;9],pub scroll:f32,pub max_scroll:f32,pub content_width:f32,pub content_height:f32}
impl Grid {
    /// The viewport clips both drawing and input; a partially visible control
    /// is interactive only in its visible portion. `scroll` is in logical px.
    pub fn new(viewport:Rect,scroll:f32,label_height:f32)->Option<Self>{
        Self::with_row_heights(viewport,scroll,label_height,[26.;3])
    }
    /// Each grid row grows as a unit, keeping labels and subsequent controls
    /// aligned. Caller must choose bounded heights from its text layout; plain
    /// numeric rows retain the original 26-pixel height.
    pub fn with_row_heights(viewport:Rect,scroll:f32,label_height:f32,input_heights:[f32;3])->Option<Self>{
        if !viewport.valid() || !scroll.is_finite() || !label_height.is_finite() || !(0. ..=128.).contains(&label_height) || input_heights.iter().any(|h|!h.is_finite()||!(26. ..=512.).contains(h)){return None;}
        let content_width=viewport.width.max(3.*94.+2.*9.);let width=(content_width-2.*9.)/3.;
        let row_heights=input_heights.map(|h|label_height+4.+h);let content_height=row_heights.iter().sum::<f32>()+2.*7.;
        let max_scroll=(content_height-viewport.height).max(0.);let scroll=scroll.clamp(0.,max_scroll);
        let cells=std::array::from_fn(|i|{
            let row=i/3;let x=viewport.x+(i%3) as f32*(width+9.);let y=viewport.y+row_heights[..row].iter().sum::<f32>()+row as f32*7.-scroll;
            let label=Rect{x,y,width,height:label_height};let input=Rect{x,y:y+label_height+4.,width,height:input_heights[row]};
            Cell{field:BaseField::ALL[i],label,input,visible_label:viewport.intersect(label),visible_input:viewport.intersect(input)}
        });
        if cells.iter().any(|c|!c.label.valid()||!c.input.valid()){return None;}
        Some(Self{cells,scroll,max_scroll,content_width,content_height})
    }
    pub fn hit_input(&self,x:f32,y:f32)->Option<BaseField>{self.cells.iter().find(|c|c.visible_input.is_some_and(|r|r.contains(x,y))).map(|c|c.field)}
}
#[cfg(test)] mod tests {
    use super::*;
    fn r(x:f32,y:f32,width:f32,height:f32)->Rect{Rect{x,y,width,height}}
    #[test] fn original_order_labels_and_css_grid(){
        let g=Grid::new(r(10.,20.,318.,150.),0.,12.).unwrap();
        let native:String=g.cells.iter().map(|c|format!("{}\t{}\n",c.field.key(),c.field.label())).collect();
        assert_eq!(native,include_str!("../tests/fixtures/inspector_grid_reference.tsv").replace("\r\n","\n"));
        assert_eq!(g.cells[0].input,r(10.,36.,100.,26.));assert_eq!(g.cells[1].input,r(119.,36.,100.,26.));assert_eq!(g.cells[3].input,r(10.,85.,100.,26.));
        assert_eq!(g.content_height,140.);assert_eq!(g.hit_input(10.,36.),Some(BaseField::X));assert_eq!(g.hit_input(110.,36.),None);assert_eq!(g.hit_input(119.,35.),None);
    }
    #[test] fn expanded_row_shifts_following_controls_and_bounds_scroll(){
        let viewport=r(10.,20.,318.,100.);let g=Grid::with_row_heights(viewport,0.,12.,[62.,26.,44.]).unwrap();
        assert_eq!(g.cells[0].input,r(10.,36.,100.,62.));assert_eq!(g.cells[2].input.height,62.);assert_eq!(g.cells[3].input.y,121.);assert_eq!(g.content_height,194.);assert_eq!(g.max_scroll,94.);
        assert_eq!(g.hit_input(15.,90.),Some(BaseField::X));assert_eq!(g.hit_input(15.,121.),None);
        let scrolled=Grid::with_row_heights(viewport,1000.,12.,[62.,26.,44.]).unwrap();assert_eq!(scrolled.scroll,94.);assert_eq!(scrolled.cells[6].input.height,44.);
        assert!(Grid::with_row_heights(viewport,0.,12.,[25.,26.,26.]).is_none());assert!(Grid::with_row_heights(viewport,0.,12.,[26.,f32::NAN,26.]).is_none());assert!(Grid::with_row_heights(viewport,0.,12.,[26.,26.,513.]).is_none());
    }
    #[test] fn clipped_scroll_and_small_windows_never_hit_hidden_controls(){
        let g=Grid::new(r(20.,10.,100.,30.),1000.,12.).unwrap();assert_eq!(g.content_width,300.);assert_eq!(g.max_scroll,110.);assert_eq!(g.scroll,110.);
        assert_eq!(g.hit_input(25.,15.),Some(BaseField::SkewX));assert_eq!(g.hit_input(19.,15.),None);assert_eq!(g.hit_input(120.,15.),None);assert_eq!(g.hit_input(25.,40.),None);
        assert_eq!(g.cells[7].visible_input,None);assert_eq!(g.cells[8].visible_input,None);
        assert!(Grid::new(r(0.,0.,-1.,2.),0.,12.).is_none());assert!(Grid::new(r(0.,0.,1.,2.),f32::NAN,12.).is_none());assert!(Grid::new(r(0.,0.,1.,2.),0.,f32::INFINITY).is_none());
    }
}
