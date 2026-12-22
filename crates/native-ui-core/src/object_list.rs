//! Geometry and hit testing for the temporary read-only sprite list.
//! State and project ownership remain outside the widget.
use crate::Rect;
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Hit { Select(usize),Toggle(usize),Expand(usize) }
#[derive(Clone,Copy,Debug)] pub struct Row {pub index:usize,pub bounds:Rect,pub toggle:Rect,pub expand:Rect}
pub struct List {pub rows:Vec<Row>,pub offset:usize,pub capacity:usize}
impl List {
    pub fn new(panel:Rect,count:usize,offset:usize,row_height:f32)->Self {
        if !panel.x.is_finite() || !panel.y.is_finite() || !panel.width.is_finite() || !panel.height.is_finite() || !row_height.is_finite() || panel.width<=0. || panel.height<=row_height || row_height<=0. {
            return Self{rows:Vec::new(),offset:0,capacity:0};
        }
        let capacity=(((panel.height-row_height)/row_height).floor() as usize).min(256);
        let offset=offset.min(count.saturating_sub(capacity));
        let mut rows=Vec::with_capacity(capacity.min(count));
        for i in 0..capacity.min(count.saturating_sub(offset)) {
            let bounds=Rect{x:panel.x,y:panel.y+row_height*(i+1) as f32,width:panel.width,height:row_height};
            let toggle=Rect{x:panel.x,y:bounds.y,width:28.0_f32.min(panel.width),height:row_height};
            let expand=Rect{x:panel.x+toggle.width,y:bounds.y,width:(panel.width-toggle.width).min(22.).max(0.),height:row_height};
            rows.push(Row{index:offset+i,bounds,toggle,expand});
        }
        Self{rows,offset,capacity}
    }
    pub fn hit(&self,x:f32,y:f32)->Option<Hit>{
        self.rows.iter().find_map(|row|if row.toggle.contains(x,y){Some(Hit::Toggle(row.index))}else if row.expand.contains(x,y){Some(Hit::Expand(row.index))}else if row.bounds.contains(x,y){Some(Hit::Select(row.index))}else{None})
    }
    pub fn reveal(&self,index:usize,count:usize)->usize {
        if index>=count || self.capacity==0 {return self.offset;}
        if index<self.offset {index} else if index>=self.offset.saturating_add(self.capacity) {index+1-self.capacity} else {self.offset}
    }
    pub fn scroll(&self,delta:i32,count:usize)->usize {
        if delta>=0 {self.offset.saturating_sub(delta as usize).min(count.saturating_sub(self.capacity))}
        else {self.offset.saturating_add(delta.unsigned_abs() as usize).min(count.saturating_sub(self.capacity))}
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn clips_and_maps_rows_and_scroll(){
        let panel=Rect{x:10.,y:20.,width:100.,height:110.};let l=List::new(panel,12,0,20.);
        assert_eq!(l.capacity,4);assert_eq!(l.hit(12.,40.),Some(Hit::Toggle(0)));assert_eq!(l.hit(40.,40.),Some(Hit::Expand(0)));assert_eq!(l.hit(70.,40.),Some(Hit::Select(0)));
        assert_eq!(l.hit(40.,120.),None);assert_eq!(l.scroll(-3,12),3);assert_eq!(l.scroll(i32::MIN,12),8);
        let last=List::new(panel,12,100,20.);assert_eq!(last.offset,8);assert_eq!(last.hit(70.,40.),Some(Hit::Select(8)));
        assert_eq!(last.scroll(99,12),0);assert_eq!(last.reveal(2,12),2);assert_eq!(l.reveal(10,12),7);assert_eq!(l.reveal(99,12),0);
    }
    #[test] fn zero_space_and_small_lists_are_safe(){
        let panel=Rect{x:0.,y:0.,width:100.,height:15.};let l=List::new(panel,10,9,20.);assert!(l.rows.is_empty());assert!(l.hit(1.,1.).is_none());
        let l=List::new(Rect{height:100.,..panel},2,9,20.);assert_eq!(l.offset,0);assert_eq!(l.rows.len(),2);
    }
}
