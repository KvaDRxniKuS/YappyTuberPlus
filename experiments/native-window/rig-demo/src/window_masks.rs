//! Transactional per-window CPU preparation of feathered mask textures.
//! This stage is not yet connected to the GPU preview. Each crop must include
//! the renderer's required padding. Device publication, vertex staging,
//! picking, scene/window lifetime and WebView visual parity remain separate.
use crate::{frame_transform::Transform,mask_blur,project_images::Image,static_masks::{self,MaskRegion}};
use rig_core::Frame;
use serde_json::Value;
use std::{collections::HashMap,rc::Rc};
const MAX_UPDATES:usize=128*1024*1024;
pub(crate) const MAX_BATCH_WORK:usize=120_000_000;
// File-mask rasterization converts every source pixel to alpha-only RGBA on
// each changed mask/window, even when the output crop is only one pixel.
fn file_source_work(image:&Image)->Result<usize,String>{
    let pixels=(image.width as usize).checked_mul(image.height as usize).filter(|n|*n>0).ok_or("window masks: invalid file source")?;
    let bytes=pixels.checked_mul(4).filter(|n|*n<=64*1024*1024).ok_or("window masks: invalid file source")?;
    if image.rgba.len()!=bytes{return Err("window masks: invalid file source".into());}Ok(pixels)
}
fn charge_work(total:&mut usize,additional:usize,limit:usize)->Result<(),String>{
    *total=total.checked_add(additional).filter(|n|*n<=limit).ok_or("window masks: batch work budget exceeded")?;Ok(())
}

pub enum WindowMaskGeometry {Shape(Value),Points(Value),File(Value,Rc<Image>),
    /// CPU-only experimental source; the application loader never constructs
    /// this variant until mesh-mask GPU publication is explicitly integrated.
    MeshShape(Rc<crate::project_inspect::Inspection>,usize),
}
pub struct WindowMaskSource {pub index:u32,pub object_id:String,pub geometry:WindowMaskGeometry,pub feather:f64}
#[derive(Clone,Copy,PartialEq)] struct Key {matrix:[f64;6],region:MaskRegion}
struct Entry {source:WindowMaskSource,key:Option<Key>,image:Option<Rc<Image>>}
type MaskPlan<'a>=(&'a Entry,u32,MaskRegion,Key,MaskRegion,u32,&'a std::collections::BTreeMap<String,f64>,Option<Rc<Image>>,Option<Rc<Image>>,Option<crate::mask_mesh_raster::CandidatePlan<'a>>);
pub struct WindowMasks {entries:Vec<Entry>,revision:u64,token:Rc<()>}
pub struct WindowMaskBatch {revision:u64,token:Rc<()>,updates:Vec<WindowMaskUpdate>}
pub struct WindowMaskUpdate {pub index:u32,pub region:MaskRegion,pub image:Rc<Image>,before:Option<Key>,after:Key,before_source:Option<Rc<Image>>,after_source:Option<Rc<Image>>}
/// An isolated CPU layout; appended image slots are placeholders only until
/// replaced with the matching prepared per-window masks before publication.
pub struct WindowMaskLayout {draws:Vec<crate::static_project::Draw>,images:Vec<Rc<Image>>,masks:WindowMasks,targets:Vec<WindowMaskTarget>}
struct WindowMaskTarget {draw_index:usize,draw:crate::static_project::Draw,source_mask:u32,object:Value,feather:f64}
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
 // Test-only seam for exercising the existing transactional pipeline without
 // enabling mesh-mask loading or publication in the actual application.
 #[cfg(test)]
 pub(crate) fn inject_mesh_source(&mut self,inspection:Rc<crate::project_inspect::Inspection>,index:usize)->Result<(),String>{
    if self.masks.revision!=0||self.masks.entries.len()!=1{return Err("window masks: invalid test layout".into());}
    let object=inspection.raw()["objects"].as_array().and_then(|v|v.get(index)).ok_or("window masks: missing test mesh")?;let id=object["id"].as_str().ok_or("window masks: missing test mesh id")?.to_owned();let entry=&self.masks.entries[0];let source=WindowMaskSource{index:entry.source.index,object_id:id,geometry:WindowMaskGeometry::MeshShape(inspection,index),feather:entry.source.feather};self.masks=WindowMasks::new(vec![source])?;Ok(())
 }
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
 pub fn stage_for_view_with_sources(&self,frame:&Frame,points:&[crate::fixture_preview::Point],scale:[f64;2],offset:[f64;2],clip:[f64;4],sources:&HashMap<u32,Rc<Image>>)->Result<WindowMaskFrame,String>{
    let regions=self.regions_for_view(frame,points,scale,offset,clip)?;self.stage_with_sources(frame,points,&regions,sources)
 }
 pub fn stage(&self,frame:&Frame,points:&[crate::fixture_preview::Point],regions:&[(usize,MaskRegion)])->Result<WindowMaskFrame,String>{self.stage_with_sources(frame,points,regions,&HashMap::new())}
 /// File-source replacements are keyed by the original scene mask slot, not
 /// the independently allocated per-window texture slot. They are expanded to
 /// every corresponding draw and committed only with this window candidate.
 fn remap_sources_and_regions(&self,regions:&[(usize,MaskRegion)],sources:&HashMap<u32,Rc<Image>>)->Result<(Vec<(u32,MaskRegion)>,HashMap<u32,Rc<Image>>),String>{
    self.validate_layout()?;let mut remapped=HashMap::new();let mut matched=std::collections::HashSet::new();
    for target in &self.targets{if let Some(image)=sources.get(&target.source_mask){matched.insert(target.source_mask);if remapped.insert(target.draw.mask,image.clone()).is_some(){return Err("window masks: duplicate replacement target".into());}}}
    if matched.len()!=sources.len(){return Err("window masks: unknown scene mask source".into());}let expected=self.draws.iter().filter(|draw|draw.mask!=0).count();if regions.len()!=expected{return Err("window masks: incomplete draw regions".into());}
    let mut by_texture=Vec::new();by_texture.try_reserve_exact(regions.len()).map_err(|_|"window masks: allocation failed")?;
    for &(index,region) in regions {let draw=self.draws.get(index).ok_or("window masks: unknown draw")?;if draw.mask==0{return Err("window masks: unmasked draw region".into());}by_texture.push((draw.mask,region));}
    by_texture.sort_by_key(|pair|pair.0);Ok((by_texture,remapped))
 }
 /// Estimate changed-mask work without rasterizing, using exactly the same
 /// validation and source-identity decisions as the later preparation.
 pub(crate) fn preflight_work(&self,frame:&Frame,regions:&[(usize,MaskRegion)],sources:&HashMap<u32,Rc<Image>>)->Result<usize,String>{
    let (by_texture,remapped)=self.remap_sources_and_regions(regions,sources)?;let (_,work)=self.masks.plans(frame,&by_texture,&remapped)?;Ok(work)
 }
 pub fn stage_with_sources(&self,frame:&Frame,points:&[crate::fixture_preview::Point],regions:&[(usize,MaskRegion)],sources:&HashMap<u32,Rc<Image>>)->Result<WindowMaskFrame,String>{
    let (by_texture,remapped)=self.remap_sources_and_regions(regions,sources)?;
    let points=crate::animated_masks::window_mask_coordinates_many(points,&self.draws,regions)?;
    let batch=self.masks.prepare_with_sources(frame,&by_texture,&remapped)?;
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
    let indices=scene.draws.iter().map(|draw|draw.mask).collect::<Vec<_>>();Self::compile_indices(scene,inspection,&indices,None)
 }
 /// Allocate distinct logical mask slots for every drawable. No scene or GPU
 /// resource is changed, and placeholder images must never be displayed as a
 /// completed feathered result. The caller must stage and upload every slot.
 pub fn independent_layout(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection)->Result<WindowMaskLayout,String>{Self::independent_layout_inner(scene,inspection,None)}
 /// CPU-only experimental construction of real shape-source links. The
 /// inspection owner is retained by each mesh source for the entire layout
 /// lifetime. This does not enable scene loading, GPU publication or preview.
 pub(crate) fn experimental_mesh_layout(scene:&crate::static_project::StaticProject,inspection:Rc<crate::project_inspect::Inspection>)->Result<WindowMaskLayout,String>{
    Self::independent_layout_inner(scene,&inspection,Some(inspection.clone()))
 }
 fn independent_layout_inner(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection,mesh_owner:Option<Rc<crate::project_inspect::Inspection>>)->Result<WindowMaskLayout,String>{
    if scene.draws.len()>4096{return Err("window masks: too many draws".into());}
    let count=scene.draws.iter().filter(|draw|draw.mask!=0).count();let len=scene.images.len().checked_add(count).filter(|n|*n<=u32::MAX as usize).ok_or("window masks: too many images")?;
    let mut images=Vec::new();images.try_reserve_exact(len).map_err(|_|"window masks: allocation failed")?;images.extend(scene.images.iter().cloned());
    let mut draws=scene.draws.clone();let mut indices=Vec::new();indices.try_reserve_exact(draws.len()).map_err(|_|"window masks: allocation failed")?;
    for draw in &mut draws {if draw.mask!=0 {let source=scene.images.get(draw.mask as usize).ok_or("window masks: invalid mask index")?;draw.mask=u32::try_from(images.len()).map_err(|_|"window masks: too many images")?;images.push(source.clone());}indices.push(draw.mask);}
    let masks=Self::compile_indices(scene,inspection,&indices,mesh_owner)?;
    let objects=inspection.raw()["objects"].as_array().ok_or("window masks: missing objects")?;
    let by_id:std::collections::HashMap<&str,&Value>=objects.iter().filter_map(|o|o["id"].as_str().map(|id|(id,o))).collect();
    let mut targets=Vec::new();targets.try_reserve_exact(count).map_err(|_|"window masks: allocation failed")?;
    for (i,draw) in draws.iter().enumerate(){if draw.mask==0{continue;}let id=scene.draw_ids.get(i).ok_or("window masks: invalid draw metadata")?;let object=*by_id.get(id.as_str()).ok_or("window masks: missing target")?;
        let feather=match object["mask"].get("feather"){None=>0.,Some(v)=>static_masks::smoothing_number(v)?.unwrap_or(0.).max(0.)};
        let source_mask=scene.draws.get(i).ok_or("window masks: missing source draw")?.mask;
        targets.push(WindowMaskTarget{draw_index:i,draw:*draw,source_mask,object:object.clone(),feather});
    }
    Ok(WindowMaskLayout{draws,images,masks,targets})
 }
 fn compile_indices(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection,indices:&[u32],mesh_owner:Option<Rc<crate::project_inspect::Inspection>>)->Result<Self,String>{
    use std::collections::{HashMap,HashSet};
    if scene.draw_ids.len()!=scene.draws.len()||indices.len()!=scene.draws.len(){return Err("window masks: invalid scene layout".into());}
    let objects=inspection.raw()["objects"].as_array().ok_or("window masks: missing objects")?;
    let mut by_id=HashMap::new();let mut object_indices=HashMap::new();for (index,object) in objects.iter().enumerate() {let id=object["id"].as_str().filter(|id|!id.is_empty()).ok_or("window masks: invalid object id")?;if by_id.insert(id,object).is_some(){return Err("window masks: duplicate object id".into());}object_indices.insert(id,index);}
    let mut used=HashSet::new();let mut sources=Vec::new();
    for ((id,draw),&target) in scene.draw_ids.iter().zip(&scene.draws).zip(indices){
        if draw.mask==0{if target!=0{return Err("window masks: invalid remap".into());}continue;}if target==0||!used.insert(target){return Err("window masks: shared mask index requires separate textures".into());}
        if draw.mask as usize>=scene.images.len(){return Err("window masks: invalid mask index".into());}
        let object=*by_id.get(id.as_str()).ok_or("window masks: missing drawable")?;let mask=&object["mask"];
        let feather=match mask.get("feather"){None=>0.,Some(v)=>static_masks::smoothing_number(v)?.unwrap_or(0.).max(0.)};
        let (source_id,geometry)=match mask["kind"].as_str(){
            Some("points")=>(id.clone(),WindowMaskGeometry::Points(object.clone())),
            Some("file")=>{let image=scene.mask_sources.get(&draw.mask).ok_or("window masks: missing file source")?;(id.clone(),WindowMaskGeometry::File(object.clone(),image.clone()))},
            Some("shape")=>{let shape_id=mask["shapeId"].as_str().ok_or("window masks: missing shape id")?;let shape=*by_id.get(shape_id).ok_or("window masks: missing shape source")?;if shape["kind"].as_str()!=Some("shape"){return Err("window masks: invalid shape source".into());}let geometry=if shape.get("artMesh").is_some_and(|m|!m.is_null()) {let owner=mesh_owner.as_ref().ok_or("mask: deformed shape not supported")?;let index=*object_indices.get(shape_id).ok_or("window masks: missing mesh source")?;WindowMaskGeometry::MeshShape(owner.clone(),index)}else{WindowMaskGeometry::Shape(shape.clone())};(shape_id.to_owned(),geometry)},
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
    for source in &sources {if let WindowMaskGeometry::MeshShape(inspection,index)=&source.geometry {
        let object=inspection.raw()["objects"].as_array().and_then(|objects|objects.get(*index)).ok_or("window masks: missing mesh shape")?;
        if object["id"].as_str()!=Some(source.object_id.as_str())||object["kind"].as_str()!=Some("shape")||object.get("artMesh").is_none_or(|v|v.is_null()){return Err("window masks: invalid mesh shape source".into());}
    }}
    Ok(Self{entries:sources.into_iter().map(|source|Entry{source,key:None,image:None}).collect(),revision:0,token:Rc::new(())})
 }
 pub fn image(&self,index:u32)->Option<(&Image,MaskRegion)>{let i=self.entries.binary_search_by_key(&index,|e|e.source.index).ok()?;let entry=&self.entries[i];Some((entry.image.as_deref()?,entry.key?.region))}
 fn image_shared(&self,index:u32)->Option<(Rc<Image>,MaskRegion)>{let i=self.entries.binary_search_by_key(&index,|e|e.source.index).ok()?;let entry=&self.entries[i];Some((entry.image.as_ref()?.clone(),entry.key?.region))}
 /// `regions` must list every source once, sorted by texture index. Frame,
 /// crop and source remain untouched if any rasterization or budget check fails.
 pub fn prepare(&self,frame:&Frame,regions:&[(u32,MaskRegion)])->Result<WindowMaskBatch,String>{self.prepare_with_sources(frame,regions,&HashMap::new())}
 /// Prepare updated file-mask sources together with rasterized masks. The
 /// source is not installed until the corresponding batch commits. This is
 /// a CPU primitive, not coordinated GIF/playback/GPU publication.
 fn plans<'a>(&'a self,frame:&'a Frame,regions:&[(u32,MaskRegion)],replacements:&HashMap<u32,Rc<Image>>)->Result<(Vec<MaskPlan<'a>>,usize),String>{
    for (&index,replacement) in replacements {
        let entry=self.entries.binary_search_by_key(&index,|e|e.source.index).ok().and_then(|i|self.entries.get(i)).ok_or("window masks: unknown replacement source")?;
        let WindowMaskGeometry::File(_,original)=&entry.source.geometry else{return Err("window masks: replacement is not a file source".into());};
        let len=(replacement.width as usize).checked_mul(replacement.height as usize).and_then(|n|n.checked_mul(4)).ok_or("window masks: invalid replacement image")?;
        if replacement.width==0||replacement.height==0||replacement.width!=original.width||replacement.height!=original.height||replacement.rgba.len()!=len{return Err("window masks: invalid replacement image".into());}
    }
    if regions.len()!=self.entries.len(){return Err("window masks: region count mismatch".into());}
    // Bound the whole retained cache, not just this batch of changed images.
    let mut total=0usize;for (entry,(index,region)) in self.entries.iter().zip(regions){if entry.source.index!=*index{return Err("window masks: region order mismatch".into());}total=total.checked_add(region.pixel_bytes()).filter(|n|*n<=MAX_UPDATES).ok_or("window masks: cache budget exceeded")?;}
    // Preflight every changed entry, including all temporary padded images,
    // before doing any expensive work. A bounded per-image blur alone does
    // not bound a batch containing thousands of masks.
    let mut plans=Vec::new();plans.try_reserve_exact(self.entries.len()).map_err(|_|"window masks: allocation failed")?;let mut work=0usize;let mut mesh_plan_bytes=0usize;
    for (entry,(index,region)) in self.entries.iter().zip(regions){
        let values=frame.objects.get(&entry.source.object_id).ok_or("window masks: missing frame object")?;
        let object=match &entry.source.geometry {WindowMaskGeometry::Shape(v)|WindowMaskGeometry::Points(v)|WindowMaskGeometry::File(v,_)=>v,WindowMaskGeometry::MeshShape(inspection,index)=>inspection.raw()["objects"].as_array().and_then(|o|o.get(*index)).ok_or("window masks: missing mesh shape")?};
        let matrix=Transform::from_frame(object,values)?.matrix();let key=Key{matrix,region:*region};
        let before_source=match &entry.source.geometry {WindowMaskGeometry::File(_,image)=>Some(image.clone()),_=>None};
        let after_source=replacements.get(index).cloned().or_else(||before_source.clone());
        let source_changed=match (&before_source,&after_source){(Some(a),Some(b))=>!Rc::ptr_eq(a,b),(None,None)=>false,_=>return Err("window masks: invalid replacement source".into())};
        // Until mesh state/parent dependencies have a proven cache identity,
        // rerasterize this variant even when its affine transform is unchanged.
        let is_mesh=matches!(&entry.source.geometry,WindowMaskGeometry::MeshShape(..));
        if entry.key==Some(key)&&!source_changed&&!is_mesh{continue;}
        let pad=(3.*entry.source.feather).ceil() as u32;let padded=region.padded(pad)?;let [width,height]=padded.dimensions();
        let mesh_plan=if let WindowMaskGeometry::MeshShape(inspection,shape_index)=&entry.source.geometry {
            // Reject cumulative geometry cost before compiling this mesh.
            let geometry_work=crate::mask_mesh_geometry::estimated_work(inspection,*shape_index)?;charge_work(&mut work,geometry_work,MAX_BATCH_WORK)?;
            let plan=crate::mask_mesh_raster::CandidatePlan::new(inspection,frame,*shape_index,*region,entry.source.feather)?;charge_work(&mut work,plan.work().checked_sub(geometry_work).ok_or("window masks: invalid mesh work estimate")?,MAX_BATCH_WORK)?;mesh_plan_bytes=mesh_plan_bytes.checked_add(plan.plan_bytes()).filter(|n|*n<=crate::mask_mesh_raster::MAX_BATCH_PLAN_BYTES).ok_or("window masks: mesh plan budget exceeded")?;Some(plan)
        }else{
            charge_work(&mut work,mask_blur::estimated_work(width,height,entry.source.feather)?,MAX_BATCH_WORK)?;
            if let Some(image)=after_source.as_deref(){charge_work(&mut work,file_source_work(image)?,MAX_BATCH_WORK)?;}None
        };
        plans.push((entry,*index,*region,key,padded,pad,values,before_source,after_source,mesh_plan));
    }
    Ok((plans,work))
 }
 pub fn prepare_with_sources(&self,frame:&Frame,regions:&[(u32,MaskRegion)],replacements:&HashMap<u32,Rc<Image>>)->Result<WindowMaskBatch,String>{
    let (plans,_)=self.plans(frame,regions,replacements)?;
    let mut updates=Vec::new();updates.try_reserve_exact(plans.len()).map_err(|_|"window masks: allocation failed")?;
    for (entry,index,region,key,padded,pad,values,before_source,after_source,mesh_plan) in plans {
        // A viewport-clipped crop alone loses mask geometry just outside the
        // viewport. Rasterize an additional full kernel radius, blur, then
        // crop so every visible sample receives its off-screen contribution.
        let image=if let Some(plan)=mesh_plan {Rc::new(plan.render()?)}else{
            let raw=match &entry.source.geometry {WindowMaskGeometry::Shape(v)=>static_masks::rasterize_shape_region(v,padded,values)?,WindowMaskGeometry::Points(v)=>static_masks::rasterize_points_region(v,padded,values)?,WindowMaskGeometry::File(v,_)=>static_masks::rasterize_file_region(v,after_source.as_deref().ok_or("window masks: missing replacement source")?,padded,values)?,WindowMaskGeometry::MeshShape(..)=>return Err("window masks: missing mesh plan".into())};
            let blurred=mask_blur::gaussian_alpha(&raw,entry.source.feather)?;
            let [width,height]=region.dimensions();Rc::new(if pad==0 {blurred}else{mask_blur::crop(&blurred,pad,pad,width,height)?})
        };
        updates.push(WindowMaskUpdate{index,region,image,before:entry.key,after:key,before_source,after_source});
    }
    Ok(WindowMaskBatch{revision:self.revision,token:self.token.clone(),updates})
 }
 /// Commit only after all external uploads succeed. Batches cannot be applied
 /// to another window, an older state, or an already committed state.
 pub fn validate(&self,batch:&WindowMaskBatch)->Result<(),String>{
    if !Rc::ptr_eq(&self.token,&batch.token)||self.revision!=batch.revision{return Err("window masks: stale batch".into());}
    self.revision.checked_add(1).ok_or("window masks: revision exhausted")?;let mut previous=None;
    for update in &batch.updates {let i=self.entries.binary_search_by_key(&update.index,|e|e.source.index).map_err(|_|"window masks: source missing")?;let current=match &self.entries[i].source.geometry{WindowMaskGeometry::File(_,image)=>Some(image),_=>None};let same_source=match (current,update.before_source.as_ref(),update.after_source.as_ref()){(Some(a),Some(b),Some(_))=>Rc::ptr_eq(a,b),(None,None,None)=>true,_=>false};if !same_source||self.entries[i].key!=update.before||previous.is_some_and(|p|p>=update.index)||update.after.region!=update.region{return Err("window masks: stale update".into());}previous=Some(update.index);}
    Ok(())
 }
 pub fn commit(&mut self,batch:WindowMaskBatch)->Result<(),String>{
    self.validate(&batch)?;self.commit_prevalidated(batch);Ok(())
 }
 fn commit_prevalidated(&mut self,batch:WindowMaskBatch){
    for update in batch.updates {let i=self.entries.binary_search_by_key(&update.index,|e|e.source.index).expect("validated mask source");let e=&mut self.entries[i];if let (WindowMaskGeometry::File(_,source),Some(next))=(&mut e.source.geometry,update.after_source){*source=next;}e.key=Some(update.after);e.image=Some(update.image);}
    self.revision+=1;
 }
}
#[cfg(test)] mod tests {
 use super::*;
 fn object()->Value{serde_json::json!({"id":"mask","width":40,"height":32,"pivot":{"x":0,"y":0},"base":{"x":10,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"mask":{"points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":32},{"x":0,"y":32}]}})}
 fn source()->WindowMaskSource{WindowMaskSource{index:3,object_id:"mask".into(),geometry:WindowMaskGeometry::Points(object()),feather:3.}}
 fn frame(x:f64)->Frame{let mut f=Frame::default();f.objects.insert("mask".into(),std::collections::BTreeMap::from([("x".into(),x)]));f}
 #[test] fn experimental_mesh_sources_refresh_on_state_and_guard_cpu_batches(){
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-geometry.json")).unwrap();let raw=serde_json::json!({"objects":cases[12]["objects"].clone()});let inspection=Rc::new(crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap());
    let make=||WindowMaskSource{index:3,object_id:"shape".into(),geometry:WindowMaskGeometry::MeshShape(inspection.clone(),1),feather:0.};let mut a=WindowMasks::new(vec![make()]).unwrap();let mut b=WindowMasks::new(vec![make()]).unwrap();
    assert!(WindowMasks::new(vec![WindowMaskSource{index:3,object_id:"wrong".into(),geometry:WindowMaskGeometry::MeshShape(inspection.clone(),1),feather:0.}]).is_err());assert!(WindowMasks::new(vec![WindowMaskSource{index:3,object_id:"shape".into(),geometry:WindowMaskGeometry::MeshShape(inspection.clone(),0),feather:0.}]).is_err());
    let r1=MaskRegion::new([-10.,-10.],[1.,1.],[64,64]).unwrap();let r2=MaskRegion::new([-10.,-10.],[2.,2.],[128,128]).unwrap();let mut f=Frame::default();f.objects.insert("shape".into(),Default::default());f.vars.insert("shape".into(),[("states_art_w0_0".into(),0.)].into());
    let first=a.prepare(&f,&[(3,r1)]).unwrap();let first_b=b.prepare(&f,&[(3,r2)]).unwrap();assert!(b.validate(&first).is_err());let initial=first.updates()[0].image.clone();a.commit(first).unwrap();b.commit(first_b).unwrap();let unchanged=a.prepare(&f,&[(3,r1)]).unwrap();assert_eq!(unchanged.updates().len(),1);let stale=a.prepare(&f,&[(3,r1)]).unwrap();a.commit(unchanged).unwrap();assert!(a.commit(stale).is_err());
    f.vars.get_mut("shape").unwrap().insert("states_art_w0_0".into(),1.);let (_,work)=a.plans(&f,&[(3,r1)],&HashMap::new()).unwrap();assert!(work>0);let moved=a.prepare(&f,&[(3,r1)]).unwrap();let moved_b=b.prepare(&f,&[(3,r2)]).unwrap();assert_ne!(initial.rgba,moved.updates()[0].image.rgba);assert!(!std::ptr::eq(a.image(3).unwrap().0,initial.as_ref()));let old=a.image(3).unwrap().0 as *const Image;assert!(b.validate(&moved).is_err());assert_eq!(a.image(3).unwrap().0 as *const Image,old);a.commit(moved).unwrap();b.commit(moved_b).unwrap();assert_eq!(a.image(3).unwrap().0.width,64);assert_eq!(b.image(3).unwrap().0.width,128);assert_eq!(inspection.raw(),&raw);
 }
 #[test] fn file_source_conversion_is_counted_for_each_changed_mask(){
    let image=Rc::new(Image{width:2,height:2,rgba:vec![255;16]});let make=|index|WindowMaskSource{index,object_id:"mask".into(),geometry:WindowMaskGeometry::File(object(),image.clone()),feather:0.};let mut cache=WindowMasks::new(vec![make(1),make(2)]).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[3,4]).unwrap();let regions=[(1,region),(2,region)];let f=frame(0.);let (_,work)=cache.plans(&f,&regions,&HashMap::new()).unwrap();assert_eq!(work,2*(3*4+2*2));let mut total=0;charge_work(&mut total,work,work).unwrap();assert!(charge_work(&mut total,1,work).is_err());assert_eq!(total,work);let batch=cache.prepare(&f,&regions).unwrap();cache.commit(batch).unwrap();assert_eq!(cache.plans(&f,&regions,&HashMap::new()).unwrap().1,0);assert_eq!(cache.plans(&frame(1.),&regions,&HashMap::new()).unwrap().1,work);
    let bad=Image{width:2,height:2,rgba:vec![0;15]};assert!(file_source_work(&bad).is_err());assert!(file_source_work(&Image{width:0,height:2,rgba:vec![]}).is_err());assert!(file_source_work(&Image{width:u32::MAX,height:u32::MAX,rgba:vec![]}).is_err());
 }
 #[test] fn work_preflight_tracks_only_changed_masks_without_mutation(){
    let mut cache=WindowMasks::new(vec![source()]).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[20,20]).unwrap();let regions=[(3,region)];let initial=frame(0.);let replacements=HashMap::new();let (_,first)=cache.plans(&initial,&regions,&replacements).unwrap();assert!(first>0);let batch=cache.prepare(&initial,&regions).unwrap();assert!(cache.image(3).is_none());cache.commit(batch).unwrap();assert_eq!(cache.plans(&initial,&regions,&replacements).unwrap().1,0);assert!(cache.plans(&frame(2.),&regions,&replacements).unwrap().1>0);assert!(cache.plans(&initial,&[],&replacements).is_err());assert_eq!(cache.plans(&initial,&regions,&replacements).unwrap().1,0);
 }
 #[test] fn scene_file_sources_are_remapped_and_committed_per_window(){
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["mask"]=serde_json::json!({"kind":"file","file":a["image"].clone(),"feather":0});let mut b=a.clone();b["id"]="b".into();p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&inspection).unwrap();let mut left=WindowMasks::independent_layout(&scene,&inspection).unwrap();let mut right=WindowMasks::independent_layout(&scene,&inspection).unwrap();let mut frame=Frame::default();for id in &scene.draw_ids{frame.objects.insert(id.clone(),Default::default());}
    let r1=MaskRegion::new([0.,0.],[1.,1.],[100,100]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[200,200]).unwrap();let v1=[(0,r1),(1,r1)];let v2=[(0,r2),(1,r2)];let before1=left.stage(&frame,&scene.geometry.triangles,&v1).unwrap();let before2=right.stage(&frame,&scene.geometry.triangles,&v2).unwrap();commit_window_frames(vec![(&mut left,before1),(&mut right,before2)]).unwrap();
    let original=scene.mask_sources.get(&scene.draws[0].mask).unwrap();let replacement=Rc::new(Image{width:original.width,height:original.height,rgba:vec![0;original.rgba.len()]});let changes=scene.draws.iter().map(|draw|(draw.mask,replacement.clone())).collect::<HashMap<_,_>>();assert_eq!(changes.len(),2);
    assert_eq!(left.preflight_work(&frame,&v1,&HashMap::new()).unwrap(),0);let changed_work=left.preflight_work(&frame,&v1,&changes).unwrap();assert!(changed_work>0);assert!(right.preflight_work(&frame,&v2,&changes).unwrap()>changed_work);
    let a=left.stage_with_sources(&frame,&scene.geometry.triangles,&v1,&changes).unwrap();let b=right.stage_with_sources(&frame,&scene.geometry.triangles,&v2,&changes).unwrap();assert_eq!(a.updates().len(),2);assert_eq!(b.updates().len(),2);for update in a.updates().iter().chain(b.updates()){assert!(update.image.rgba.iter().all(|v|*v==0));assert!(left.draws().iter().any(|draw|draw.mask==update.index));assert!(!changes.contains_key(&update.index));}
    let stale=left.stage_with_sources(&frame,&scene.geometry.triangles,&v1,&changes).unwrap();assert!(validate_window_frames(&[(&left,&a),(&right,&b)]).is_ok());commit_window_frames(vec![(&mut left,a),(&mut right,b)]).unwrap();assert!(left.validate(&stale).is_err());assert!(left.stage_with_sources(&frame,&scene.geometry.triangles,&v1,&changes).unwrap().updates().is_empty());assert_eq!(left.preflight_work(&frame,&v1,&changes).unwrap(),0);
    let invalid=HashMap::from([(u32::MAX,replacement)]);assert!(left.preflight_work(&frame,&v1,&invalid).is_err());assert!(left.stage_with_sources(&frame,&scene.geometry.triangles,&v1,&invalid).is_err());assert!(Rc::ptr_eq(original,scene.mask_sources.get(&scene.draws[0].mask).unwrap()));
 }
 #[test] fn file_source_replacements_are_transactional_and_invalidate_cached_pixels(){
    let white=Rc::new(Image{width:2,height:2,rgba:vec![255;16]});let clear=Rc::new(Image{width:2,height:2,rgba:vec![0;16]});
    let file=||WindowMaskSource{index:3,object_id:"mask".into(),geometry:WindowMaskGeometry::File(object(),white.clone()),feather:3.};
    let mut a=WindowMasks::new(vec![file()]).unwrap();let mut b=WindowMasks::new(vec![file()]).unwrap();let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[160,96]).unwrap();
    let first=a.prepare(&frame(0.),&[(3,r1)]).unwrap();let other=b.prepare(&frame(0.),&[(3,r2)]).unwrap();a.commit(first).unwrap();b.commit(other).unwrap();let old=a.image(3).unwrap().0.rgba.clone();assert!(old.iter().any(|a|*a!=0));
    let replacements=HashMap::from([(3,clear.clone())]);let next=a.prepare_with_sources(&frame(0.),&[(3,r1)],&replacements).unwrap();let stale=a.prepare_with_sources(&frame(0.),&[(3,r1)],&replacements).unwrap();let next_b=b.prepare_with_sources(&frame(0.),&[(3,r2)],&replacements).unwrap();assert_eq!(next.updates().len(),1);assert_eq!(next_b.updates().len(),1);assert!(next.updates()[0].image.rgba.iter().all(|v|*v==0));assert_eq!(a.image(3).unwrap().0.rgba,old);assert!(b.validate(&next).is_err());
    a.commit(next).unwrap();assert!(a.commit(stale).is_err());assert!(a.image(3).unwrap().0.rgba.iter().all(|v|*v==0));assert!(!b.image(3).unwrap().0.rgba.iter().all(|v|*v==0));b.commit(next_b).unwrap();assert!(b.image(3).unwrap().0.rgba.iter().all(|v|*v==0));
    assert!(a.prepare_with_sources(&frame(0.),&[(3,r1)],&replacements).unwrap().updates().is_empty());assert!(a.prepare(&frame(0.),&[(3,r1)]).unwrap().updates().is_empty());
    let back=a.prepare_with_sources(&frame(0.),&[(3,r1)],&HashMap::from([(3,white.clone())])).unwrap();assert_eq!(back.updates().len(),1);a.commit(back).unwrap();assert_eq!(a.image(3).unwrap().0.rgba,old);
    let bad=Rc::new(Image{width:1,height:1,rgba:vec![255;4]});assert!(a.prepare_with_sources(&frame(0.),&[(3,r1)],&HashMap::from([(3,bad)])).is_err());assert!(a.prepare_with_sources(&frame(0.),&[(3,r1)],&HashMap::from([(99,clear.clone())])).is_err());let points=WindowMasks::new(vec![source()]).unwrap();assert!(points.prepare_with_sources(&frame(0.),&[(3,r1)],&replacements).is_err());assert_eq!(a.image(3).unwrap().0.rgba,old);
 }
 #[test] fn per_window_mask_blur_samples_follow_browser_drawrig_reference(){
    // Only CPU mask texture alpha is compared here. Shader sampling, GPU
    // composition and the exact browser blur algorithm remain separate.
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/window-mask-blur-reference.json")).unwrap();assert_eq!(cases.as_array().unwrap().len(),14);
    for case in cases.as_array().unwrap(){let feather=case["feather"].as_f64().unwrap();let scale=case["scale"].as_u64().unwrap() as u32;let state=WindowMasks::new(vec![WindowMaskSource{index:3,object_id:"mask".into(),geometry:WindowMaskGeometry::Points(object()),feather}]).unwrap();let region=MaskRegion::new([0.,0.],[scale as f64,scale as f64],[80*scale,48*scale]).unwrap();let batch=state.prepare(&frame(0.),&[(3,region)]).unwrap();let image=&batch.updates()[0].image;let expected=case["alpha"].as_array().unwrap();
        for (dx,want) in [-8i32,-4,-1,0,3,7].into_iter().zip(expected){let x=(30*scale) as i32+dx;let y=20*scale;let alpha=image.rgba[((y*image.width+x as u32)*4+3) as usize] as i16;let want=want.as_u64().unwrap() as i16;let tolerance=if feather<=1. {2}else{12};assert!((alpha-want).abs()<=tolerance,"feather {feather}, scale {scale}, offset {dx}: {alpha} vs {want}");}
    }
 }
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
 #[test] fn experimental_layout_resolves_shared_mesh_links_without_loader_integration(){
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-raster-reference.json")).unwrap();let shape=cases.as_array().unwrap().iter().find(|c|c["name"]=="state-one"&&c["scale"]==1).unwrap()["shape"].clone();
    let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["parentId"]=Value::Null;a["script"]="".into();a["base"]["x"]=0.into();a["base"]["y"]=0.into();a["width"]=80.into();a["height"]=48.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"shape","shapeId":"shape","feather":0});let mut b=a.clone();b["id"]="b".into();b["mask"]["feather"]=0.into();raw["canvas"]=serde_json::json!({"width":80,"height":48});raw["objects"]=serde_json::json!([a,b,shape]);
    let inspect=|v:&Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=Rc::new(inspect(&raw));assert!(crate::static_project::from_inspection_at_with_window_masks(&original,None).is_err());assert!(crate::static_project::from_inspection_at_with_gifs(&original,None).is_err());let scene=crate::static_project::from_inspection_for_mesh_cpu(&original,None).unwrap();assert!(scene.requires_window_masks);assert!(crate::project_playback::ProjectPlayback::new(Rc::new(crate::static_project::from_inspection_for_mesh_cpu(&original,None).unwrap()),(*original).clone()).is_err());assert_eq!(scene.draws.len(),2);assert_eq!(scene.draws[0].mask,scene.draws[1].mask);assert!(WindowMasks::independent_layout(&scene,&original).is_err());
    let weak=Rc::downgrade(&original);let mut left=WindowMasks::experimental_mesh_layout(&scene,original.clone()).unwrap();let mut right=WindowMasks::experimental_mesh_layout(&scene,original.clone()).unwrap();assert_ne!(left.draws()[0].mask,left.draws()[1].mask);for entry in &left.masks.entries{match &entry.source.geometry{WindowMaskGeometry::MeshShape(owner,index)=>{assert!(Rc::ptr_eq(owner,&original));assert_eq!(*index,2);},_=>panic!("mesh source not linked")}}drop(original);assert!(weak.upgrade().is_some());
    let mut frame=Frame::default();for id in ["a","b","shape"]{frame.objects.insert(id.into(),Default::default());}frame.vars.insert("shape".into(),[("states_art_w0_0".into(),0.)].into());let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[160,96]).unwrap();let regions1=[(0,r1),(1,r1)];let regions2=[(0,r2),(1,r2)];let work=left.preflight_work(&frame,&regions1,&HashMap::new()).unwrap();assert!(work>0);let first=left.stage(&frame,&scene.geometry.triangles,&regions1).unwrap();let other=right.stage(&frame,&scene.geometry.triangles,&regions2).unwrap();assert_eq!(first.updates().len(),2);commit_window_frames(vec![(&mut left,first),(&mut right,other)]).unwrap();let old=left.masks.image(left.draws()[0].mask).unwrap().0.rgba.clone();
    frame.vars.get_mut("shape").unwrap().insert("states_art_w0_0".into(),1.);let next=left.stage(&frame,&scene.geometry.triangles,&regions1).unwrap();let later=right.stage(&frame,&scene.geometry.triangles,&regions2).unwrap();assert_ne!(next.images()[left.draws()[0].mask as usize].rgba,old);let stale=left.stage(&frame,&scene.geometry.triangles,&regions1).unwrap();commit_window_frames(vec![(&mut left,next),(&mut right,later)]).unwrap();assert!(left.validate(&stale).is_err());
    let mut invalid=raw.clone();invalid["objects"][2]["id"]="different".into();assert!(WindowMasks::experimental_mesh_layout(&scene,Rc::new(inspect(&invalid))).is_err());assert_eq!(weak.upgrade().unwrap().raw(),&raw);
 }
 #[test] fn synthetic_mesh_source_survives_multiwindow_payload_and_atomic_cpu_commit(){
    use crate::window_gpu_payload::{WindowFrameInput,WindowGpuPayload};
    // Deliberately inject the experimental source into otherwise ordinary
    // layouts. This does not enable mesh masks in the application loader.
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="sprite".into();sprite["script"]="".into();sprite["base"]["x"]=10.into();sprite["base"]["y"]=4.into();sprite["width"]=40.into();sprite["height"]=32.into();sprite["pivot"]=serde_json::json!({"x":0,"y":0});sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":40,"y":0},{"x":40,"y":32},{"x":0,"y":32}],"feather":0});p["canvas"]=serde_json::json!({"width":80,"height":48});p["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&inspection).unwrap();let mut left=WindowMasks::independent_layout(&scene,&inspection).unwrap();let mut right=WindowMasks::independent_layout(&scene,&inspection).unwrap();
    let shape=serde_json::json!({"id":"shape","kind":"shape","width":40,"height":32,"pivot":{"x":0,"y":0},"base":{"x":10,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"script":"","artMesh":{"schema":1,"nextId":4,"vertices":[{"id":"v0","rest":{"x":0,"y":0},"uv":{"x":0,"y":0}},{"id":"v1","rest":{"x":40,"y":0},"uv":{"x":1,"y":0}},{"id":"v2","rest":{"x":40,"y":32},"uv":{"x":1,"y":1}},{"id":"v3","rest":{"x":0,"y":32},"uv":{"x":0,"y":1}}],"triangles":[["v0","v1","v2"],["v0","v2","v3"]]},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":32},{"kind":"rect","x":10,"y":8,"width":10,"height":10}]}});
    let raw=serde_json::json!({"objects":[shape]});let data=Rc::new(crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap());for layout in [&mut left,&mut right]{let slot=layout.draws[0].mask;layout.masks=WindowMasks::new(vec![WindowMaskSource{index:slot,object_id:"shape".into(),geometry:WindowMaskGeometry::MeshShape(data.clone(),0),feather:0.}]).unwrap();}
    let mut frame=Frame::default();frame.objects.insert("sprite".into(),Default::default());frame.objects.insert("shape".into(),Default::default());let points=&scene.geometry.triangles;let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([5.,0.],[2.,2.],[160,96]).unwrap();
    let a=left.stage(&frame,points,&[(0,r1)]).unwrap();let b=right.stage(&frame,points,&[(0,r2)]).unwrap();let inputs=[WindowFrameInput{id:1,width:80,height:48,transform:[1.,1.,0.,0.],layout:&left,frame:&a},WindowFrameInput{id:2,width:160,height:96,transform:[1.,1.,0.,0.],layout:&right,frame:&b}];let payload=WindowGpuPayload::build(&inputs,&[0]).unwrap();assert_eq!(payload.views().len(),2);
    let first=&payload.views()[0].masks[0].image;let second=&payload.views()[1].masks[0].image;let alpha=|im:&Image,x:usize,y:usize|im.rgba[(y*im.width as usize+x)*4+3];assert_eq!([alpha(first,15,8),alpha(first,24,16),alpha(first,45,8)],[255,0,255]);assert_eq!([alpha(second,20,16),alpha(second,38,32),alpha(second,80,16)],[255,0,255]);assert_ne!(payload.views()[0].points[0].color[..2],payload.views()[1].points[0].color[..2]);
    commit_window_frames(vec![(&mut left,a),(&mut right,b)]).unwrap();let stale=left.stage(&frame,points,&[(0,r1)]).unwrap();let pending=right.stage(&frame,points,&[(0,r2)]).unwrap();frame.objects.get_mut("shape").unwrap().insert("x".into(),5.);let current=left.stage(&frame,points,&[(0,r1)]).unwrap();assert_ne!(current.images[left.draws[0].mask as usize].rgba,first.rgba);left.commit(current).unwrap();let old=right.masks.image(right.draws[0].mask).unwrap().0 as *const Image;assert!(commit_window_frames(vec![(&mut right,pending),(&mut left,stale)]).is_err());assert_eq!(right.masks.image(right.draws[0].mask).unwrap().0 as *const Image,old);assert_eq!(alpha(first,24,16),0);assert_eq!(data.raw(),&raw);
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
