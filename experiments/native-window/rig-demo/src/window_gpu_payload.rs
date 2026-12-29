//! Owned CPU data for experimental per-window GPU staging. This is not yet
//! wired into playback. A successful GPU commit borrows `draws` and `order`,
//! so the caller must retain this entire payload until all surfaces forget it.
use crate::{fixture_preview::Point,project_images::Image,static_project::Draw,window_masks::{WindowMaskFrame,WindowMaskLayout,validate_window_frames}};
use std::{collections::HashSet,rc::Rc};

pub struct WindowFrameInput<'a>{pub id:u32,pub width:i32,pub height:i32,pub transform:[f32;4],pub layout:&'a WindowMaskLayout,pub frame:&'a WindowMaskFrame}
pub struct WindowMaskImage{pub index:u32,pub image:Rc<Image>}
pub struct WindowGpuView{pub id:u32,pub width:i32,pub height:i32,pub transform:[f32;4],pub points:Vec<Point>,pub masks:Vec<WindowMaskImage>}
pub struct WindowGpuPayload{images:Vec<Rc<Image>>,draws:Vec<Draw>,order:Vec<u32>,views:Vec<WindowGpuView>,pick_modes:Option<Vec<crate::preview_hit::PickMode>>}
impl WindowGpuPayload {
 /// All frames must be built from the same scene and evaluation. Validation
 /// cannot detect a later CPU/cache/camera change: revalidate before commit.
 pub fn build(inputs:&[WindowFrameInput<'_>],order:&[u32])->Result<Self,String>{
    if inputs.is_empty()||inputs.len()>64{return Err("window GPU: invalid window count".into());}
    let refs:Vec<_>=inputs.iter().map(|v|(v.layout,v.frame)).collect();validate_window_frames(&refs)?;
    let first=&inputs[0];let draws=first.layout.draws();let points=first.frame.points();let images=first.frame.images();
    if draws.is_empty()||points.is_empty()||points.len()%3!=0||order.len()!=draws.len()||u32::try_from(points.len()).is_err()||u32::try_from(draws.len()).is_err()||u32::try_from(images.len()).is_err(){return Err("window GPU: invalid counts".into());}
    if points.len().checked_mul(32).and_then(|n|n.checked_mul(inputs.len())).is_none_or(|n|n>512*1024*1024){return Err("window GPU: vertex budget exceeded".into());}
    let mut seen=vec![false;draws.len()];for &index in order{let flag=seen.get_mut(index as usize).ok_or("window GPU: invalid order")?;if *flag{return Err("window GPU: duplicate order".into());}*flag=true;}
    let mut slots=HashSet::new();for d in draws{if d.first%3!=0||d.count%3!=0||(d.first as usize).checked_add(d.count as usize).is_none_or(|end|end>points.len())||d.image as usize>=images.len()||d.mask as usize>=images.len(){return Err("window GPU: invalid draw".into());}if d.mask!=0{slots.insert(d.mask);}}
    if draws.iter().any(|d|slots.contains(&d.image)){return Err("window GPU: mask slot used as image".into());}
    let mut ids=HashSet::new();let mut views=Vec::new();views.try_reserve_exact(inputs.len()).map_err(|_|"window GPU: allocation failed")?;
    for view in inputs {
        if view.id==0||view.width<=0||view.height<=0||view.transform.iter().any(|v|!v.is_finite())||!ids.insert(view.id){return Err("window GPU: invalid window identity or size".into());}
        let other=view.layout.draws();let p=view.frame.points();let im=view.frame.images();
        if other.len()!=draws.len()||p.len()!=points.len()||im.len()!=images.len()||other.iter().zip(draws).any(|(a,b)|a.first!=b.first||a.count!=b.count||a.image!=b.image||a.mask!=b.mask){return Err("window GPU: incompatible scene layouts".into());}
        for (index,(a,b)) in im.iter().zip(images).enumerate(){if !slots.contains(&(index as u32))&&!Rc::ptr_eq(a,b){return Err("window GPU: incompatible shared image".into());}}
        for (a,b) in p.iter().zip(points){if [a.x,a.y,a.color[0],a.color[1],a.color[2],a.color[3],a.uv[0],a.uv[1]].iter().any(|v|!v.is_finite())||a.x!=b.x||a.y!=b.y||a.color[2..]!=b.color[2..]||a.uv!=b.uv{return Err("window GPU: incompatible frame geometry".into());}}
        let uploads=view.layout.upload_masks(view.frame)?;if uploads.len()!=slots.len()||uploads.iter().any(|(index,_)|!slots.contains(index)){return Err("window GPU: incomplete mask uploads".into());}
        let mut masks=Vec::new();masks.try_reserve_exact(uploads.len()).map_err(|_|"window GPU: allocation failed")?;for (index,_) in uploads{masks.push(WindowMaskImage{index,image:im[index as usize].clone()});}
        let mut vertices=Vec::new();vertices.try_reserve_exact(p.len()).map_err(|_|"window GPU: allocation failed")?;vertices.extend_from_slice(p);
        views.push(WindowGpuView{id:view.id,width:view.width,height:view.height,transform:view.transform,points:vertices,masks});
    }
    Ok(Self{images:images.to_vec(),draws:draws.to_vec(),order:order.to_vec(),views,pick_modes:None})
 }
 /// CPU-only preparation for media experiments. The caller must separately
 /// guard timeline identity and coordinate publication of every consumer.
 pub(crate) fn replace_shared_images(&mut self,replacements:&std::collections::HashMap<u32,Rc<Image>>)->Result<(),String>{
    let mut assigned=std::collections::HashSet::new();for draw in &self.draws {if draw.mask!=0 {assigned.insert(draw.mask);}}
    for (&index,image) in replacements {
        if index==0||assigned.contains(&index)||!self.draws.iter().any(|draw|draw.image==index){return Err("window GPU: invalid media texture slot".into());}
        let original=self.images.get(index as usize).ok_or("window GPU: missing media texture")?;
        let len=(image.width as usize).checked_mul(image.height as usize).and_then(|n|n.checked_mul(4)).ok_or("window GPU: invalid media image")?;
        if image.width==0||image.height==0||image.width!=original.width||image.height!=original.height||image.rgba.len()!=len{return Err("window GPU: invalid media image".into());}
    }
    for (&index,image) in replacements {self.images[index as usize]=image.clone();}Ok(())
 }
 pub fn images(&self)->&[Rc<Image>]{&self.images}
 pub fn draws(&self)->&[Draw]{&self.draws}
 pub fn order(&self)->&[u32]{&self.order}
 pub fn views(&self)->&[WindowGpuView]{&self.views}
 /// Capture pick policies from the same frame as the staged GPU data.
 pub(crate) fn set_pick_modes(&mut self,modes:&[crate::preview_hit::PickMode])->Result<(),String>{
    if modes.len()!=self.draws.len(){return Err("window GPU: invalid pick policies".into());}self.pick_modes=Some(modes.to_vec());Ok(())
 }
 pub(crate) fn pick_modes(&self)->Option<&[crate::preview_hit::PickMode]>{self.pick_modes.as_deref()}
 /// Pick the published frame rather than a more recent, unpublished CPU frame.
 pub fn hit_published_editor(&self,id:u32,x:f64,y:f64)->Result<Option<usize>,String>{
    let modes=self.pick_modes().ok_or("window GPU: missing published pick policies")?;self.hit_editor(id,modes,x,y)
 }
 /// Editor hit test against exactly the vertices, masks and order published
 /// for this window. This retains the renderer's current CPU approximation;
 /// it is not a GPU pixel-readback or a WebView parity guarantee.
 pub fn hit_editor(&self,id:u32,modes:&[crate::preview_hit::PickMode],x:f64,y:f64)->Result<Option<usize>,String>{
    let view=self.views.iter().find(|v|v.id==id).ok_or("window GPU: unknown pick window")?;
    crate::preview_hit::hit_editor(&self.draws,&self.images,&self.order,&view.points,modes,x,y,|index|view.masks.binary_search_by_key(&index,|m|m.index).ok().map(|i|view.masks[i].image.as_ref()))
 }
}
