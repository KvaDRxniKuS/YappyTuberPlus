//! Transactional per-window CPU preparation of feathered mask textures.
//! This stage is not yet connected to the GPU preview. Each crop must include
//! the renderer's required padding. Device publication, vertex staging,
//! picking, scene/window lifetime and WebView visual parity remain separate.
use crate::{frame_transform::Transform,mask_blur,project_images::Image,static_masks::{self,MaskRegion}};
use rig_core::Frame;
use serde_json::Value;
use std::rc::Rc;
const MAX_UPDATES:usize=128*1024*1024;
const MAX_BATCH_WORK:usize=120_000_000;

pub enum WindowMaskGeometry {Shape(Value),Points(Value),File(Value,Rc<Image>)}
pub struct WindowMaskSource {pub index:u32,pub object_id:String,pub geometry:WindowMaskGeometry,pub feather:f64}
#[derive(Clone,Copy,PartialEq)] struct Key {matrix:[f64;6],region:MaskRegion}
struct Entry {source:WindowMaskSource,key:Option<Key>,image:Option<Rc<Image>>}
pub struct WindowMasks {entries:Vec<Entry>,revision:u64,token:Rc<()>}
pub struct WindowMaskBatch {revision:u64,token:Rc<()>,updates:Vec<WindowMaskUpdate>}
pub struct WindowMaskUpdate {pub index:u32,pub region:MaskRegion,pub image:Rc<Image>,before:Option<Key>,after:Key}
/// An isolated CPU layout; appended image slots are placeholders only until
/// replaced with the matching prepared per-window masks before publication.
pub struct WindowMaskLayout {draws:Vec<crate::static_project::Draw>,images:Vec<Rc<Image>>,masks:WindowMasks,targets:Vec<WindowMaskTarget>}
struct WindowMaskTarget {draw_index:usize,draw:crate::static_project::Draw,object:Value,feather:f64}
/// Complete CPU candidate for one window. Callers may inspect/upload it, then
/// commit its batch only after all synchronous publication steps succeed.
pub struct WindowMaskFrame {points:Vec<crate::fixture_preview::Point>,images:Vec<Rc<Image>>,batch:WindowMaskBatch}
impl WindowMaskFrame {
 pub fn points(&self)->&[crate::fixture_preview::Point]{&self.points}
 pub fn images(&self)->&[Rc<Image>]{&self.images}
 pub fn updates(&self)->&[WindowMaskUpdate]{self.batch.updates()}
}
impl WindowMaskLayout {
 pub fn draws(&self)->&[crate::static_project::Draw]{&self.draws}
 pub fn masks(&self)->&WindowMasks{&self.masks}
 /// Check that the prepared candidate is still bound to this exact cache.
 /// The host must also guard window/device/project lifetimes and asynchronous
 /// GPU failures; this check alone does not publish anything.
 pub fn validate(&self,frame:&WindowMaskFrame)->Result<(),String>{self.validate_layout()?;self.masks.validate(&frame.batch)}
 fn validate_layout(&self)->Result<(),String>{
    if self.draws.iter().filter(|d|d.mask!=0).count()!=self.targets.len(){return Err("window masks: draw layout changed".into());}
    for target in &self.targets {let d=self.draws.get(target.draw_index).ok_or("window masks: draw layout changed")?;let old=&target.draw;
        if d.first!=old.first||d.count!=old.count||d.image!=old.image||d.mask!=old.mask||self.images.get(d.image as usize).is_none()||self.images.get(d.mask as usize).is_none(){return Err("window masks: draw layout changed".into());}}
    Ok(())
 }
 /// Build the complete, sorted per-window mask upload list, including cached
 /// masks absent from `updates()`. GPU staging creates new textures, so sending
 /// changed entries alone would silently substitute placeholder images.
 /// References remain valid only while the immutable candidate is alive.
 pub fn upload_masks<'a>(&self,frame:&'a WindowMaskFrame)->Result<Vec<(u32,&'a Image)>,String>{
    self.validate(frame)?;let mut masks=Vec::new();masks.try_reserve_exact(self.targets.len()).map_err(|_|"window masks: allocation failed")?;
    for target in &self.targets {let index=target.draw.mask;let image=frame.images.get(index as usize).ok_or("window masks: missing candidate image")?;
        let expected=(image.width as usize).checked_mul(image.height as usize).and_then(|n|n.checked_mul(4)).ok_or("window masks: invalid image dimensions")?;
        if image.width==0||image.height==0||image.rgba.len()!=expected{return Err("window masks: invalid image bytes".into());}masks.push((index,image.as_ref()));}
    masks.sort_unstable_by_key(|pair|pair.0);if masks.windows(2).any(|pair|pair[0].0==pair[1].0){return Err("window masks: duplicate upload slot".into());}Ok(masks)
 }
 /// Derive every crop from one evaluated frame and a physical-pixel view.
 /// An entirely offscreen draw still receives a bounded one-pixel binding:
 /// it cannot cover this clip, but keeping the slot avoids publishing an
 /// incomplete image table. This is CPU preparation, not GPU publication.
 pub fn regions_for_view(&self,frame:&Frame,points:&[crate::fixture_preview::Point],scale:[f64;2],offset:[f64;2],clip:[f64;4])->Result<Vec<(usize,MaskRegion)>,String>{
    if scale.iter().any(|v|!v.is_finite()||*v<=0.)||offset.iter().any(|v|!v.is_finite())||clip.iter().any(|v|!v.is_finite()||v.fract()!=0.)||clip[2]<1.||clip[3]<1.||clip[2]>8192.||clip[3]>8192.{return Err("window masks: invalid physical view".into());}
    self.validate_layout()?;
    let fallback=MaskRegion::new([(clip[0]-offset[0])/scale[0],(clip[1]-offset[1])/scale[1]],scale,[1,1])?;
    let mut regions=Vec::new();regions.try_reserve_exact(self.targets.len()).map_err(|_|"window masks: allocation failed")?;
    for target in &self.targets {
        let draw=self.draws.get(target.draw_index).ok_or("window masks: draw layout changed")?;
        if draw.first!=target.draw.first||draw.count!=target.draw.count||draw.image!=target.draw.image||draw.mask!=target.draw.mask{return Err("window masks: draw layout changed".into());}
        let id=target.object["id"].as_str().ok_or("window masks: missing target id")?;
        let values=frame.objects.get(id).ok_or("window masks: missing target frame")?;
        let matrix=Transform::from_frame(&target.object,values)?.matrix();
        let region=crate::animated_masks::window_mask_region(points,draw,scale,offset,clip,matrix,target.feather)?.unwrap_or(fallback);
        regions.push((target.draw_index,region));
    }
    Ok(regions)
 }
 /// Prepare a matching set of UVs, images and mask-cache transaction for one
 /// view. Commit only after the exact candidate has been published safely.
 pub fn stage_for_view(&self,frame:&Frame,points:&[crate::fixture_preview::Point],scale:[f64;2],offset:[f64;2],clip:[f64;4])->Result<WindowMaskFrame,String>{
    let regions=self.regions_for_view(frame,points,scale,offset,clip)?;self.stage(frame,points,&regions)
 }
 pub fn stage(&self,frame:&Frame,points:&[crate::fixture_preview::Point],regions:&[(usize,MaskRegion)])->Result<WindowMaskFrame,String>{
    self.validate_layout()?;let expected=self.draws.iter().filter(|draw|draw.mask!=0).count();if regions.len()!=expected{return Err("window masks: incomplete draw regions".into());}
    let mut by_texture=Vec::new();by_texture.try_reserve_exact(regions.len()).map_err(|_|"window masks: allocation failed")?;
    for &(index,region) in regions {let draw=self.draws.get(index).ok_or("window masks: unknown draw")?;if draw.mask==0{return Err("window masks: unmasked draw region".into());}by_texture.push((draw.mask,region));}
    let points=crate::animated_masks::window_mask_coordinates_many(points,&self.draws,regions)?;
    by_texture.sort_by_key(|pair|pair.0);
    let batch=self.masks.prepare(frame,&by_texture)?;
    let mut images=Vec::new();images.try_reserve_exact(self.images.len()).map_err(|_|"window masks: allocation failed")?;images.extend(self.images.iter().cloned());
    for &(index,region) in &by_texture {
        let replacement=if let Ok(i)=batch.updates.binary_search_by_key(&index,|update|update.index){batch.updates[i].image.clone()}else{let (image,committed)=self.masks.image_shared(index).ok_or("window masks: missing committed image")?;if committed!=region{return Err("window masks: stale region".into());}image};
        let slot=images.get_mut(index as usize).ok_or("window masks: invalid target image")?;*slot=replacement;
    }
    Ok(WindowMaskFrame{points,images,batch})
 }
 pub fn commit(&mut self,frame:WindowMaskFrame)->Result<(),String>{self.validate(&frame)?;self.masks.commit(frame.batch)}
 /// Internal no-fail transfer after validating all window batches. Caller
 /// guarantees that no cache or candidate changes before this operation.
 pub(crate) fn commit_prevalidated(&mut self,frame:WindowMaskFrame){self.masks.commit_prevalidated(frame.batch)}
}
/// Preflight a whole set of independent window candidates before asking the
/// GPU to publish. Duplicate windows and cross-cache/stale frames fail closed.
/// This covers CPU mask caches only, not device loss or GPU atomicity.
pub fn validate_window_frames(frames:&[(&WindowMaskLayout,&WindowMaskFrame)])->Result<(),String>{
 if frames.is_empty()||frames.len()>64{return Err("window masks: invalid window count".into());}
 let mut seen=std::collections::HashSet::new();
 for (layout,frame) in frames {if !seen.insert(Rc::as_ptr(&layout.masks.token)){return Err("window masks: duplicate window".into());}layout.validate(frame)?;}Ok(())
}
/// Revalidate every CPU candidate before changing any cache. There are no
/// callbacks, allocations or fallible operations after this validation pass.
/// The caller still has to coordinate actual GPU publication and window epochs.
pub fn commit_window_frames(frames:Vec<(&mut WindowMaskLayout,WindowMaskFrame)>)->Result<(),String>{
 if frames.is_empty()||frames.len()>64{return Err("window masks: invalid window count".into());}
 let mut seen=std::collections::HashSet::new();
 for (layout,frame) in &frames {if !seen.insert(Rc::as_ptr(&layout.masks.token)){return Err("window masks: duplicate window".into());}layout.validate(frame)?;}
 for (layout,frame) in frames {layout.masks.commit_prevalidated(frame.batch);}Ok(())
}
impl WindowMaskBatch {pub fn updates(&self)->&[WindowMaskUpdate]{&self.updates}}
impl WindowMasks {
 /// Construct independent per-window CPU sources from a scene and the same
 /// inspection that produced it. Shared texture indices are rejected: two
 /// drawables can need different crops even when they share a shape source.
 /// This is preparation only; the normal preview still rejects feathered
 /// scenes until per-window GPU publication and picking are connected.
 pub fn compile(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection)->Result<Self,String>{
    let indices=scene.draws.iter().map(|draw|draw.mask).collect::<Vec<_>>();Self::compile_indices(scene,inspection,&indices)
 }
 /// Allocate distinct logical mask slots for every drawable. No scene or GPU
 /// resource is changed, and placeholder images must never be displayed as a
 /// completed feathered result. The caller must stage and upload every slot.
 pub fn independent_layout(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection)->Result<WindowMaskLayout,String>{
    if scene.draws.len()>4096{return Err("window masks: too many draws".into());}
    let count=scene.draws.iter().filter(|draw|draw.mask!=0).count();let len=scene.images.len().checked_add(count).filter(|n|*n<=u32::MAX as usize).ok_or("window masks: too many images")?;
    let mut images=Vec::new();images.try_reserve_exact(len).map_err(|_|"window masks: allocation failed")?;images.extend(scene.images.iter().cloned());
    let mut draws=scene.draws.clone();let mut indices=Vec::new();indices.try_reserve_exact(draws.len()).map_err(|_|"window masks: allocation failed")?;
    for draw in &mut draws {if draw.mask!=0 {let source=scene.images.get(draw.mask as usize).ok_or("window masks: invalid mask index")?;draw.mask=u32::try_from(images.len()).map_err(|_|"window masks: too many images")?;images.push(source.clone());}indices.push(draw.mask);}
    let masks=Self::compile_indices(scene,inspection,&indices)?;
    let objects=inspection.raw()["objects"].as_array().ok_or("window masks: missing objects")?;
    let by_id:std::collections::HashMap<&str,&Value>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o))).collect();
    let mut targets=Vec::new();targets.try_reserve_exact(count).map_err(|_|"window masks: allocation failed")?;
    for (i,draw) in draws.iter().enumerate(){if draw.mask==0{continue;}let id=scene.draw_ids.get(i).ok_or("window masks: invalid draw metadata")?;let object=*by_id.get(id.as_str()).ok_or("window masks: missing target")?;
        let feather=match object["mask"].get("feather"){None=>0.,Some(v)=>static_masks::smoothing_number(v)?.unwrap_or(0.).max(0.)};
        targets.push(WindowMaskTarget{draw_index:i,draw:*draw,object:object.clone(),feather});
    }
    Ok(WindowMaskLayout{draws,images,masks,targets})
 }
 fn compile_indices(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection,indices:&[u32])->Result<Self,String>{
    use std::collections::{HashMap,HashSet};
    if scene.draw_ids.len()!=scene.draws.len()||indices.len()!=scene.draws.len(){return Err("window masks: invalid scene layout".into());}
    let objects=inspection.raw()["objects"].as_array().ok_or("window masks: missing objects")?;
    let mut by_id=HashMap::new();for object in objects {let id=object["id"].as_str().filter(|id|!id.is_empty()).ok_or("window masks: invalid object id")?;if by_id.insert(id,object).is_some(){return Err("window masks: duplicate object id".into());}}
    let mut used=HashSet::new();let mut sources=Vec::new();
    for ((id,draw),&target) in scene.draw_ids.iter().zip(&scene.draws).zip(indices){
        if draw.mask==0{if target!=0{return Err("window masks: invalid remap".into());}continue;}if target==0||!used.insert(target){return Err("window masks: shared mask index requires separate textures".into());}
        if draw.mask as usize>=scene.images.len(){return Err("window masks: invalid mask index".into());}
        let object=*by_id.get(id.as_str()).ok_or("window masks: missing drawable")?;let mask=&object["mask"];
        let feather=match mask.get("feather"){None=>0.,Some(v)=>static_masks::smoothing_number(v)?.unwrap_or(0.).max(0.)};
        let (source_id,geometry)=match mask["kind"].as_str(){
            Some("points")=>(id.clone(),WindowMaskGeometry::Points(object.clone())),
            Some("file")=>{let image=scene.mask_sources.get(&draw.mask).ok_or("window masks: missing file source")?;(id.clone(),WindowMaskGeometry::File(object.clone(),image.clone()))},
            Some("shape")=>{let shape_id=mask["shapeId"].as_str().ok_or("window masks: missing shape id")?;let shape=*by_id.get(shape_id).ok_or("window masks: missing shape source")?;if shape["kind"].as_str()!=Some("shape"){return Err("window masks: invalid shape source".into());}(shape_id.to_owned(),WindowMaskGeometry::Shape(shape.clone()))},
            _=>return Err("window masks: invalid mask kind".into()),
        };
        sources.push(WindowMaskSource{index:target,object_id:source_id,geometry,feather});
    }
    Self::new(sources)
 }
 pub fn new(mut sources:Vec<WindowMaskSource>)->Result<Self,String>{
    if sources.len()>4096{return Err("window masks: too many sources".into());}
    sources.sort_by_key(|s|s.index);
    if sources.windows(2).any(|w|w[0].index==w[1].index)||sources.iter().any(|s|s.index==0||s.object_id.is_empty()||!s.feather.is_finite()||!(0.0..=32.0).contains(&s.feather)){return Err("window masks: invalid source".into());}
    Ok(Self{entries:sources.into_iter().map(|source|Entry{source,key:None,image:None}).collect(),revision:0,token:Rc::new(())})
 }
 pub fn image(&self,index:u32)->Option<(&Image,MaskRegion)>{let i=self.entries.binary_search_by_key(&index,|e|e.source.index).ok()?;let entry=&self.entries[i];Some((entry.image.as_deref()?,entry.key?.region))}
 fn image_shared(&self,index:u32)->Option<(Rc<Image>,MaskRegion)>{let i=self.entries.binary_search_by_key(&index,|e|e.source.index).ok()?;let entry=&self.entries[i];Some((entry.image.as_ref()?.clone(),entry.key?.region))}
 /// `regions` must list every source once, sorted by texture index. Frame,
 /// crop and source remain untouched if any rasterization or budget check fails.
 pub fn prepare(&self,frame:&Frame,regions:&[(u32,MaskRegion)])->Result<WindowMaskBatch,String>{
    if regions.len()!=self.entries.len(){return Err("window masks: region count mismatch".into());}
    // Bound the whole retained cache, not just this batch of changed images.
    let mut total=0usize;for (entry,(index,region)) in self.entries.iter().zip(regions){if entry.source.index!=*index{return Err("window masks: region order mismatch".into());}total=total.checked_add(region.pixel_bytes()).filter(|n|*n<=MAX_UPDATES).ok_or("window masks: cache budget exceeded")?;}
    // Preflight every changed entry, including all temporary padded images,
    // before doing any expensive work. A bounded per-image blur alone does
    // not bound a batch containing thousands of masks.
    let mut plans=Vec::new();plans.try_reserve_exact(self.entries.len()).map_err(|_|"window masks: allocation failed")?;let mut work=0usize;
    for (entry,(index,region)) in self.entries.iter().zip(regions){
        let values=frame.objects.get(&entry.source.object_id).ok_or("window masks: missing frame object")?;
        let object=match &entry.source.geometry {WindowMaskGeometry::Shape(v)|WindowMaskGeometry::Points(v)|WindowMaskGeometry::File(v,_)=>v};
        let matrix=Transform::from_frame(object,values)?.matrix();let key=Key{matrix,region:*region};if entry.key==Some(key){continue;}
        let pad=(3.*entry.source.feather).ceil() as u32;let padded=region.padded(pad)?;let [width,height]=padded.dimensions();
        work=work.checked_add(mask_blur::estimated_work(width,height,entry.source.feather)?).filter(|n|*n<=MAX_BATCH_WORK).ok_or("window masks: batch work budget exceeded")?;
        plans.push((entry,*index,*region,key,padded,pad,values));
    }
    let mut updates=Vec::new();updates.try_reserve_exact(plans.len()).map_err(|_|"window masks: allocation failed")?;
    for (entry,index,region,key,padded,pad,values) in plans {
        // A viewport-clipped crop alone loses mask geometry just outside the
        // viewport. Rasterize an additional full kernel radius, blur, then
        // crop so every visible sample receives its off-screen contribution.
        let raw=match &entry.source.geometry {WindowMaskGeometry::Shape(v)=>static_masks::rasterize_shape_region(v,padded,values)?,WindowMaskGeometry::Points(v)=>static_masks::rasterize_points_region(v,padded,values)?,WindowMaskGeometry::File(v,image)=>static_masks::rasterize_file_region(v,image,padded,values)?};
        let blurred=mask_blur::gaussian_alpha(&raw,entry.source.feather)?;
        let [width,height]=region.dimensions();
        let image=Rc::new(if pad==0 {blurred}else{mask_blur::crop(&blurred,pad,pad,width,height)?});
        updates.push(WindowMaskUpdate{index,region,image,before:entry.key,after:key});
    }
    Ok(WindowMaskBatch{revision:self.revision,token:self.token.clone(),updates})
 }
 /// Commit only after all external uploads succeed. Batches cannot be applied
 /// to another window, an older state, or an already committed state.
 pub fn validate(&self,batch:&WindowMaskBatch)->Result<(),String>{
    if !Rc::ptr_eq(&self.token,&batch.token)||self.revision!=batch.revision{return Err("window masks: stale batch".into());}
    self.revision.checked_add(1).ok_or("window masks: revision exhausted")?;let mut previous=None;
    for update in &batch.updates {let i=self.entries.binary_search_by_key(&update.index,|e|e.source.index).map_err(|_|"window masks: source missing")?;if self.entries[i].key!=update.before||previous.is_some_and(|p|p>=update.index)||update.after.region!=update.region{return Err("window masks: stale update".into());}previous=Some(update.index);}
    Ok(())
 }
 pub fn commit(&mut self,batch:WindowMaskBatch)->Result<(),String>{
    self.validate(&batch)?;self.commit_prevalidated(batch);Ok(())
 }
 fn commit_prevalidated(&mut self,batch:WindowMaskBatch){
    for update in batch.updates {let i=self.entries.binary_search_by_key(&update.index,|e|e.source.index).expect("validated mask source");let e=&mut self.entries[i];e.key=Some(update.after);e.image=Some(update.image);}
    self.revision+=1;
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn object()->Value{serde_json::json!({"id":"mask","width":40,"height":32,"pivot":{"x":0,"y":0},"base":{"x":10,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"mask":{"points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":32},{"x":0,"y":32}]}})}
 fn source()->WindowMaskSource{WindowMaskSource{index:3,object_id:"mask".into(),geometry:WindowMaskGeometry::Points(object()),feather:3.}}
 fn frame(x:f64)->Frame{let mut f=Frame::default();f.objects.insert("mask".into(),std::collections::BTreeMap::from([("x".into(),x)]));f}
 #[test] fn distinct_windows_prepare_independent_screen_pixel_blur(){
    let mut a=WindowMasks::new(vec![source()]).unwrap();let mut b=WindowMasks::new(vec![source()]).unwrap();let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[160,96]).unwrap();let p1=a.prepare(&frame(0.),&[(3,r1)]).unwrap();let p2=b.prepare(&frame(0.),&[(3,r2)]).unwrap();
    let samples=|image:&Image,zoom:u32|[-8i32,-4,-1,0,3,7].map(|dx|{let x=(30*zoom) as i32+dx;image.rgba[(((20*zoom)*image.width+x as u32)*4+3) as usize]});let left=samples(&p1.updates()[0].image,1);let right=samples(&p2.updates()[0].image,2);assert_eq!(left,right);for(a,b)in left.into_iter().zip([254i16,220,143,112,35,1]){assert!((a as i16-b).abs()<=7);}
    assert!(a.commit(b.prepare(&frame(0.),&[(3,r2)]).unwrap()).is_err());a.commit(p1).unwrap();b.commit(p2).unwrap();assert!(a.prepare(&frame(0.),&[(3,r1)]).unwrap().updates().is_empty());assert!(b.prepare(&frame(2.),&[(3,r2)]).unwrap().updates().len()==1);
 }
 #[test] fn compiles_point_and_file_sources_from_the_matching_scene(){
    let mut project:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=project["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="point-mask".into();a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});let mut b=a.clone();b["id"]="file-mask".into();b["mask"]=serde_json::json!({"kind":"file","file":b["image"].clone(),"feather":0});project["canvas"]=serde_json::json!({"width":100,"height":100});project["objects"]=serde_json::json!([a,b]);let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&project).unwrap().as_slice()).unwrap();let mut scene=crate::static_project::from_inspection(&inspection).unwrap();let state=WindowMasks::compile(&scene,&inspection).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[100,100]).unwrap();let mut regions=scene.draws.iter().map(|d|(d.mask,region)).collect::<Vec<_>>();regions.sort_by_key(|r|r.0);let mut frame=Frame::default();for id in &scene.draw_ids{frame.objects.insert(id.clone(),Default::default());}let batch=state.prepare(&frame,&regions).unwrap();assert_eq!(batch.updates().len(),2);assert_ne!(batch.updates()[0].index,batch.updates()[1].index);
    let mut ready=WindowMasks::independent_layout(&scene,&inspection).unwrap();let draw_regions=[(0,region),(1,region)];assert!(ready.stage(&frame,&scene.geometry.triangles,&draw_regions[..1]).is_err());let first=ready.stage(&frame,&scene.geometry.triangles,&draw_regions).unwrap();let stale=ready.stage(&frame,&scene.geometry.triangles,&draw_regions).unwrap();for draw in &ready.draws{assert!(!Rc::ptr_eq(&first.images[draw.mask as usize],&ready.images[draw.mask as usize]));}ready.commit(first).unwrap();assert!(ready.commit(stale).is_err());let unchanged=ready.stage(&frame,&scene.geometry.triangles,&draw_regions).unwrap();for draw in &ready.draws{assert!(std::ptr::eq(unchanged.images[draw.mask as usize].as_ref(),ready.masks.image(draw.mask).unwrap().0));}ready.commit(unchanged).unwrap();
    scene.draws.push(scene.draws[0]);scene.draw_ids.push(scene.draw_ids[0].clone());assert!(WindowMasks::compile(&scene,&inspection).is_err());let original=scene.draws.iter().map(|d|d.mask).collect::<Vec<_>>();let mut layout=WindowMasks::independent_layout(&scene,&inspection).unwrap();assert_eq!(scene.draws.iter().map(|d|d.mask).collect::<Vec<_>>(),original);assert_eq!(layout.images.len(),scene.images.len()+3);let mut assigned=layout.draws.iter().map(|d|d.mask).collect::<Vec<_>>();assigned.sort_unstable();assigned.dedup();assert_eq!(assigned.len(),3);let regions=assigned.iter().map(|&i|(i,region)).collect::<Vec<_>>();let updates=layout.masks.prepare(&frame,&regions).unwrap();assert_eq!(updates.updates().len(),3);layout.masks.commit(updates).unwrap();for index in assigned{assert!(layout.masks.image(index).is_some());}
 }
 #[test] fn view_derived_crops_cover_visible_draws_and_keep_offscreen_slots(){
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="visible".into();a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["width"]=20.into();a["height"]=20.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});let mut b=a.clone();b["id"]="outside".into();b["base"]["x"]=1000.into();p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&inspection).unwrap();let mut state=WindowMasks::independent_layout(&scene,&inspection).unwrap();let mut frame=Frame::default();for id in &scene.draw_ids{frame.objects.insert(id.clone(),Default::default());}
    let visible=scene.draw_ids.iter().position(|id|id=="visible").unwrap();let outside=scene.draw_ids.iter().position(|id|id=="outside").unwrap();let points=&scene.geometry.triangles;
    let regions=state.regions_for_view(&frame,points,[1.,1.],[0.,0.],[0.,0.,100.,100.]).unwrap();assert_eq!(regions.len(),2);assert!(regions.iter().find(|p|p.0==visible).unwrap().1.pixel_bytes()>4);assert_eq!(regions.iter().find(|p|p.0==outside).unwrap().1.pixel_bytes(),4);
    let first=state.stage_for_view(&frame,points,[1.,1.],[0.,0.],[0.,0.,100.,100.]).unwrap();let stale=state.stage_for_view(&frame,points,[1.,1.],[0.,0.],[0.,0.,100.,100.]).unwrap();assert!(state.validate(&first).is_ok());assert_eq!(first.points().len(),points.len());assert_eq!(first.images().len(),state.images.len());assert_eq!(first.updates().len(),2);assert_eq!(first.images[state.draws[outside].mask as usize].rgba.len(),4);assert_eq!(points[0].color,scene.geometry.triangles[0].color);state.commit(first).unwrap();assert!(state.validate(&stale).is_err());assert!(state.commit(stale).is_err());
    let zoomed=state.stage_for_view(&frame,points,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();assert!(zoomed.images[state.draws[visible].mask as usize].rgba.len()>4);
    let mut other=WindowMasks::independent_layout(&scene,&inspection).unwrap();let foreign=state.stage_for_view(&frame,points,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();assert!(state.validate(&foreign).is_ok());assert!(other.validate(&foreign).is_err());let candidate=other.stage_for_view(&frame,points,[1.,1.],[-1000.,0.],[0.,0.,100.,100.]).unwrap();assert_eq!(candidate.images[other.draws[visible].mask as usize].rgba.len(),4);assert!(candidate.images[other.draws[outside].mask as usize].rgba.len()>4);
    use crate::window_gpu_payload::{WindowFrameInput,WindowGpuPayload};
    let make=|id_a,id_b|[WindowFrameInput{id:id_a,width:800,height:600,transform:[1.,1.,0.,0.],layout:&state,frame:&zoomed},WindowFrameInput{id:id_b,width:640,height:480,transform:[1.,1.,0.,0.],layout:&other,frame:&candidate}];
    let order=(0..state.draws.len() as u32).collect::<Vec<_>>();let payload=WindowGpuPayload::build(&make(11,22),&order).unwrap();assert_eq!(payload.views().len(),2);assert_eq!(payload.views()[0].masks.len(),2);assert_eq!(payload.views()[1].id,22);assert_eq!(payload.draws().len(),state.draws.len());
    assert!(WindowGpuPayload::build(&make(11,11),&order).is_err());let mut invalid_order=order.clone();invalid_order[0]=u32::MAX;assert!(WindowGpuPayload::build(&make(11,22),&invalid_order).is_err());
    assert!(validate_window_frames(&[(&state,&zoomed),(&other,&candidate)]).is_ok());assert!(validate_window_frames(&[(&state,&zoomed),(&state,&foreign)]).is_err());assert!(validate_window_frames(&[]).is_err());commit_window_frames(vec![(&mut state,zoomed),(&mut other,candidate)]).unwrap();assert!(!std::ptr::eq(state.masks.image(state.draws[visible].mask).unwrap().0,other.masks.image(other.draws[visible].mask).unwrap().0));
    let unchanged=state.stage_for_view(&frame,points,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();assert!(unchanged.updates().is_empty());let uploads=state.upload_masks(&unchanged).unwrap();assert_eq!(uploads.len(),2);assert!(uploads.windows(2).all(|p|p[0].0<p[1].0));for (index,image) in uploads{assert!(std::ptr::eq(image,unchanged.images()[index as usize].as_ref()));}assert!(other.upload_masks(&unchanged).is_err());
    let stale=state.stage_for_view(&frame,points,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();let pending=other.stage_for_view(&frame,points,[1.,1.],[-1000.,0.],[0.,0.,100.,100.]).unwrap();let current=state.stage_for_view(&frame,points,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();state.commit(current).unwrap();let before=other.masks.image(other.draws[outside].mask).unwrap().0 as *const Image;assert!(commit_window_frames(vec![(&mut other,pending),(&mut state,stale)]).is_err());assert_eq!(other.masks.image(other.draws[outside].mask).unwrap().0 as *const Image,before);
    assert!(state.regions_for_view(&frame,points,[1.,1.],[0.,0.],[0.5,0.,100.,100.]).is_err());assert!(state.regions_for_view(&frame,points,[0.,1.],[0.,0.],[0.,0.,100.,100.]).is_err());let old=state.draws[visible].mask;state.draws[visible].mask=0;assert!(state.regions_for_view(&frame,points,[1.,1.],[0.,0.],[0.,0.,100.,100.]).is_err());state.draws[visible].mask=old;
    frame.objects.remove("visible");assert!(state.stage_for_view(&frame,points,[1.,1.],[0.,0.],[0.,0.,100.,100.]).is_err());
 }
 #[test] fn staged_window_coordinates_and_masks_feed_existing_hit_tester(){
    use crate::{animated_masks::window_mask_coordinates_many,fixture_preview::Point,preview_hit,static_project::Draw};
    let p=|x,y|Point{x,y,color:[0.,0.,3.,1.],uv:[0.5,0.5]};let points=vec![p(0.,0.),p(50.,0.),p(0.,40.),p(50.,0.),p(50.,40.),p(0.,40.)];let draws=[Draw{first:0,count:6,image:0,mask:3}];let opaque=Rc::new(Image{width:1,height:1,rgba:vec![255;4]});let images=vec![opaque.clone(),opaque.clone(),opaque.clone(),opaque];
    let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[160,96]).unwrap();let mut a=WindowMasks::new(vec![source()]).unwrap();let mut b=WindowMasks::new(vec![source()]).unwrap();let ba=a.prepare(&frame(0.),&[(3,r1)]).unwrap();let bb=b.prepare(&frame(0.),&[(3,r2)]).unwrap();a.commit(ba).unwrap();b.commit(bb).unwrap();let pa=window_mask_coordinates_many(&points,&draws,&[(0,r1)]).unwrap();let pb=window_mask_coordinates_many(&points,&draws,&[(0,r2)]).unwrap();
    let hit=|vertices:&[Point],cache:&WindowMasks,x|preview_hit::hit(&draws,&images,&[0],vertices,x,20.,|index|cache.image(index).map(|pair|pair.0)).unwrap();
    assert_eq!(hit(&pa,&a,20.),Some(0));assert_eq!(hit(&pb,&b,20.),Some(0));assert_eq!(hit(&pa,&a,35.),Some(0));assert_eq!(hit(&pb,&b,35.),None);assert_eq!(hit(&pa,&a,45.),None);assert_eq!(&points[0].color[..2],&[0.,0.]);
 }
 #[test] fn shape_and_file_sources_prepare_matching_screen_masks(){
    let mut shape=object();shape["shape"]=serde_json::json!({"items":[{"kind":"rect","x":0,"y":0,"width":20,"height":32}]});let mut rgba=vec![0;40*32*4];for y in 0..32{for x in 0..20{rgba[(y*40+x)*4..(y*40+x)*4+4].fill(255);}}let file=Rc::new(Image{width:40,height:32,rgba});let sources=vec![WindowMaskSource{index:1,object_id:"mask".into(),geometry:WindowMaskGeometry::Shape(shape),feather:3.},WindowMaskSource{index:2,object_id:"mask".into(),geometry:WindowMaskGeometry::File(object(),file),feather:3.}];let state=WindowMasks::new(sources).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let batch=state.prepare(&frame(0.),&[(1,region),(2,region)]).unwrap();let a=&batch.updates()[0].image;let b=&batch.updates()[1].image;for x in [22,26,29,30,33,37]{let i=(20*80+x)*4+3;assert!((a.rgba[i] as i16-b.rgba[i] as i16).abs()<=4);}
 }
 #[test] fn clipped_window_retains_blur_from_mask_outside_view(){
    let state=WindowMasks::new(vec![source()]).unwrap();
    let full=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();
    // Right half begins exactly at the mask's edge; the source rectangle lies
    // outside this viewport but must still contribute blurred alpha inside it.
    let clipped=MaskRegion::new([30.,0.],[1.,1.],[20,48]).unwrap();
    let a=state.prepare(&frame(0.),&[(3,full)]).unwrap();let b=state.prepare(&frame(0.),&[(3,clipped)]).unwrap();let full=&a.updates()[0].image;let cropped=&b.updates()[0].image;
    for y in 0..48usize{for x in 0..20usize{let actual=cropped.rgba[(y*20+x)*4+3];let expected=full.rgba[(y*80+x+30)*4+3];assert_eq!(actual,expected,"at {x},{y}");}}
    assert!(cropped.rgba[(20*20)*4+3]>100);
 }
 #[test] fn aggregate_blur_work_is_checked_before_allocating_masks(){
    let mut a=source();let mut b=source();a.index=1;b.index=2;a.feather=8.;b.feather=8.;let state=WindowMasks::new(vec![a,b]).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[1000,1000]).unwrap();let err=match state.prepare(&frame(0.),&[(1,region),(2,region)]){Ok(_)=>panic!("oversized batch accepted"),Err(e)=>e};assert!(err.contains("batch work budget"),"{err}");assert!(state.image(1).is_none());assert!(state.image(2).is_none());
 }
 #[test] fn retained_cache_budget_is_checked_before_rasterization(){
    let mut a=source();let mut b=source();let mut c=source();a.index=1;b.index=2;c.index=3;let state=WindowMasks::new(vec![a,b,c]).unwrap();let huge=MaskRegion::new([0.,0.],[1.,1.],[4096,4096]).unwrap();assert!(state.prepare(&frame(0.),&[(1,huge),(2,huge),(3,huge)]).is_err());assert!(state.image(1).is_none());let mut bad=source();bad.feather=33.;assert!(WindowMasks::new(vec![bad]).is_err());
 }
 #[test] fn failed_or_stale_batches_do_not_change_committed_images(){
    let mut state=WindowMasks::new(vec![source()]).unwrap();let r=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let first=state.prepare(&frame(0.),&[(3,r)]).unwrap();let stale=state.prepare(&frame(1.),&[(3,r)]).unwrap();let expected=first.updates()[0].image.clone();state.commit(first).unwrap();assert!(state.commit(stale).is_err());assert!(std::ptr::eq(state.image(3).unwrap().0,expected.as_ref()));assert!(state.prepare(&Frame::default(),&[(3,r)]).is_err());assert!(state.prepare(&frame(0.),&[]).is_err());assert!(state.prepare(&frame(0.),&[(4,r)]).is_err());assert!(std::ptr::eq(state.image(3).unwrap().0,expected.as_ref()));
 }
}
