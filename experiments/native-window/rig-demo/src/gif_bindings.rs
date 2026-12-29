//! CPU-only mapping of decoded GIF timelines to scene textures and mask
//! sources. No GPU or playback integration is implied. In particular, mask
//! source changes require rerasterization in every affected window before the
//! batch can be committed with the frame and GPU resources.
use crate::{gif_media::{GifFrameBatch,GifFrameState,GifMedia},project_images::Image};
use std::{collections::{HashMap,HashSet},rc::Rc};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum GifTarget {Texture(u32),MaskSource(u32)}
struct Binding {targets:Vec<GifTarget>}
pub struct GifBindings {state:GifFrameState,bindings:Vec<Binding>,scene_images:Vec<Rc<Image>>,scene_masks:HashMap<u32,Rc<Image>>,scene_owner:Option<Rc<crate::static_project::StaticProject>>}
pub struct GifBindingUpdate {target:GifTarget,image:Rc<Image>}
impl GifBindingUpdate {pub fn target(&self)->GifTarget{self.target} pub fn image(&self)->&Rc<Image>{&self.image}}
pub struct GifBindingBatch {frames:GifFrameBatch,updates:Vec<GifBindingUpdate>,snapshot:Vec<GifBindingUpdate>}
impl GifBindingBatch {
 pub fn updates(&self)->&[GifBindingUpdate]{&self.updates}
 /// Complete source table for new windows or reconstructed GPU resources.
 /// Includes unchanged animations; never infer completeness from updates().
 pub fn snapshot(&self)->&[GifBindingUpdate]{&self.snapshot}
}
impl GifBindings {
 /// Texture slots and mask-source slots occupy separate namespaces. Resource
 /// identity is the exact first-frame Rc from the same image decode; equal
 /// pixels from another resource must not be aliased. Unused animations are
 /// rejected, but the caller must supply the complete scene texture and mask
 /// source tables; this function cannot discover omitted consumers.
 pub fn compile(animations:&HashMap<String,Rc<GifMedia>>,textures:&[Rc<Image>],mask_sources:&HashMap<u32,Rc<Image>>,origin_ms:f64)->Result<Self,String>{
  if animations.len()>256||textures.len()>4096||mask_sources.len()>4096{return Err("GIF bindings: resource budget exceeded".into());}
  if mask_sources.keys().any(|&index|index==0||index as usize>=textures.len()){return Err("GIF bindings: invalid mask slot".into());}
  let mut ordered:Vec<_>=animations.iter().collect();ordered.sort_by(|a,b|a.0.cmp(b.0));
  let mut seen=HashSet::new();let mut bindings=Vec::new();let mut sources=Vec::new();
  for (_,gif) in ordered {
   if gif.frames.len()<2{return Err("GIF bindings: expected animation".into());}
   let first=gif.frames.first().ok_or("GIF bindings: missing first frame")?;
   if !seen.insert(Rc::as_ptr(first)){return Err("GIF bindings: duplicate resource identity".into());}
   let mut targets=Vec::new();
   for (index,image) in textures.iter().enumerate(){if Rc::ptr_eq(first,image){if index==0{return Err("GIF bindings: reserved texture slot".into());}targets.push(GifTarget::Texture(u32::try_from(index).map_err(|_|"GIF bindings: invalid slot")?));}}
   let mut masks:Vec<_>=mask_sources.iter().filter(|(_,image)|Rc::ptr_eq(first,image)).map(|(index,_)|*index).collect();masks.sort_unstable();
   targets.extend(masks.into_iter().map(GifTarget::MaskSource));
   if targets.is_empty(){return Err("GIF bindings: animation has no consumer".into());}
   let id=u32::try_from(bindings.len()).map_err(|_|"GIF bindings: too many sources")?;bindings.push(Binding{targets});sources.push((id,gif.clone()));
  }
  Ok(Self{state:GifFrameState::new(sources,origin_ms)?,bindings,scene_images:textures.to_vec(),scene_masks:mask_sources.clone(),scene_owner:None})
 }
 /// Bind the table to its immutable scene identity for GPU publication.
 pub fn compile_for_scene(animations:&HashMap<String,Rc<GifMedia>>,scene:Rc<crate::static_project::StaticProject>,origin_ms:f64)->Result<Self,String>{
  if animations.len()!=scene.gif_assets.len()||animations.iter().any(|(name,media)|scene.gif_assets.get(name).is_none_or(|expected|!Rc::ptr_eq(expected,media)))||scene.requires_media != !animations.is_empty(){return Err("GIF bindings: incomplete or foreign media sources".into());}
  let mut bindings=Self::compile(animations,&scene.images,&scene.mask_sources,origin_ms)?;bindings.scene_owner=Some(scene);Ok(bindings)
 }
 /// Verify the exact scene tables used to compile all consumers, including
 /// non-GIF slots. This prevents attaching a valid batch to another scene.
 pub fn matches_scene(&self,scene:&Rc<crate::static_project::StaticProject>)->bool{
  self.scene_owner.as_ref().is_some_and(|owner|Rc::ptr_eq(owner,scene))&&self.scene_images.len()==scene.images.len()&&self.scene_images.iter().zip(&scene.images).all(|(a,b)|Rc::ptr_eq(a,b))&&self.scene_masks.len()==scene.mask_sources.len()&&self.scene_masks.iter().all(|(i,a)|scene.mask_sources.get(i).is_some_and(|b|Rc::ptr_eq(a,b)))
 }
 pub fn prepare(&self,now_ms:f64)->Result<GifBindingBatch,String>{
  let frames=self.state.prepare(now_ms)?;let mut updates=Vec::new();
  for frame in frames.updates(){let binding=self.bindings.get(frame.index as usize).ok_or("GIF bindings: unknown source")?;
   for target in &binding.targets{updates.push(GifBindingUpdate{target:*target,image:frame.image.clone()});}}
  let mut snapshot=Vec::new();for (id,image) in self.state.snapshot(now_ms)? {let binding=self.bindings.get(id as usize).ok_or("GIF bindings: unknown source")?;
   for target in &binding.targets{snapshot.push(GifBindingUpdate{target:*target,image:image.clone()});}}
  Ok(GifBindingBatch{frames,updates,snapshot})
 }
 pub fn validate(&self,batch:&GifBindingBatch)->Result<(),String>{self.state.validate(&batch.frames)}
 /// Call only after every texture and dependent mask, all windows and the GPU
 /// have been committed together. This function alone guarantees none of that.
 pub fn commit(&mut self,batch:GifBindingBatch)->Result<(),String>{self.state.commit(batch.frames)}
 /// Caller must validate immediately before this no-fail CPU transfer.
 pub(crate) fn commit_prevalidated(&mut self,batch:GifBindingBatch){self.state.commit_prevalidated(batch.frames)}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn shared_sprite_media_and_mask_track_one_timeline(){
  let gif=Rc::new(GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap());let other=Rc::new(Image{width:1,height:1,rgba:vec![255;4]});
  let textures=vec![other.clone(),gif.frames[0].clone(),gif.frames[0].clone(),other.clone(),other.clone(),other.clone(),other.clone(),other];let masks=HashMap::from([(7,gif.frames[0].clone()),(3,gif.frames[0].clone())]);let animations=HashMap::from([("asset:gif".to_owned(),gif.clone())]);
  let mut state=GifBindings::compile(&animations,&textures,&masks,10.).unwrap();let stale=state.prepare(10.).unwrap();let first=state.prepare(10.).unwrap();
  assert_eq!(first.updates().iter().map(|u|u.target()).collect::<Vec<_>>(),[GifTarget::Texture(1),GifTarget::Texture(2),GifTarget::MaskSource(3),GifTarget::MaskSource(7)]);
  for update in first.updates(){assert!(Rc::ptr_eq(update.image(),&gif.frames[0]));}assert!(state.validate(&first).is_ok());state.commit(first).unwrap();assert!(state.validate(&stale).is_err());assert!(state.commit(stale).is_err());
  let same=state.prepare(159.).unwrap();assert!(same.updates().is_empty());assert_eq!(same.snapshot().len(),4);for update in same.snapshot(){assert!(Rc::ptr_eq(update.image(),&gif.frames[0]));}state.commit(same).unwrap();let next=state.prepare(160.).unwrap();for update in next.updates(){assert!(Rc::ptr_eq(update.image(),&gif.frames[1]));}assert_eq!(next.updates().len(),4);assert_eq!(next.snapshot().len(),4);state.commit(next).unwrap();let restored=state.prepare(161.).unwrap();assert!(restored.updates().is_empty());for update in restored.snapshot(){assert!(Rc::ptr_eq(update.image(),&gif.frames[1]));}assert!(state.prepare(159.).is_err());
 }
 #[test] fn rejects_unmatched_reserved_and_foreign_batches(){
  let gif=Rc::new(GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap());let white=Rc::new(Image{width:1,height:1,rgba:vec![255;4]});let animations=HashMap::from([("gif".to_owned(),gif.clone())]);
  assert!(GifBindings::compile(&animations,&[white.clone()],&HashMap::new(),0.).is_err());assert!(GifBindings::compile(&animations,&[gif.frames[0].clone()],&HashMap::new(),0.).is_err());assert!(GifBindings::compile(&animations,&[white.clone()],&HashMap::from([(0,gif.frames[0].clone())]),0.).is_err());
  let masks=HashMap::from([(1,gif.frames[0].clone())]);let mut a=GifBindings::compile(&animations,&[white.clone(),white.clone()],&masks,0.).unwrap();let b=GifBindings::compile(&animations,&[white.clone(),white],&masks,0.).unwrap();let batch=b.prepare(0.).unwrap();assert!(a.validate(&batch).is_err());assert!(a.commit(batch).is_err());let batch=a.prepare(0.).unwrap();assert_eq!(batch.updates()[0].target(),GifTarget::MaskSource(1));a.commit(batch).unwrap();
 }
}
