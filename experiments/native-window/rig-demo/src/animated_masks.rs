//! CPU cache for evaluated shape masks, before GPU upload.
//! New masks are prepared as a group; an error keeps the previous cache intact.
use crate::{frame_transform::Transform,project_images::Image,project_inspect::Inspection,static_masks,static_project::StaticProject};
use rig_core::Frame;
use serde_json::Value;
use std::{collections::{BTreeMap,HashMap},rc::Rc};

#[derive(Clone)]
struct Entry {shape:Value,polygon:bool,source:Option<Rc<Image>>,index:u32,matrix:Option<[f64;6]>,image:Option<Rc<Image>>}
pub struct AnimatedMasks {canvas:[f32;2],entries:Vec<Entry>,token:Rc<()>,revision:u64}
#[derive(Clone)]
pub struct MaskUpdate {pub index:u32,pub image:Rc<Image>,entry:usize,before:Option<[f64;6]>,after:[f64;6],token:Rc<()>,revision:u64,original_image:Rc<Image>,batch:Rc<()>,batch_len:usize}
impl AnimatedMasks {
    pub fn compile(scene:&StaticProject,inspection:&Inspection)->Result<Self,String>{
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        if scene.draw_ids.len()!=scene.draws.len(){return Err("mask draw metadata mismatch".into());}
        let mut by_id:HashMap<&str,&Value>=HashMap::new();
        for object in objects {let id=object["id"].as_str().filter(|id|!id.is_empty()).ok_or("missing mask object id")?;if by_id.insert(id,object).is_some(){return Err("duplicate mask object id".into());}}
        let mut masks:BTreeMap<u32,(&Value,bool)>=BTreeMap::new();
        for (id,draw) in scene.draw_ids.iter().zip(&scene.draws) {
            if draw.mask==0 {continue;}if draw.mask as usize>=scene.images.len(){return Err("invalid mask image index".into());}
            let object=by_id.get(id.as_str()).ok_or("missing draw object")?;
            let kind=object["mask"]["kind"].as_str().ok_or("missing mask kind")?;
            let polygon=kind=="points";
            let shape=match kind {
                "points"=>{if scene.mask_sources.contains_key(&draw.mask){return Err("conflicting mask source".into());}*object},
                "file"=>{if !scene.mask_sources.contains_key(&draw.mask){return Err("missing file mask source".into());}*object},
                "shape"=>{if scene.mask_sources.contains_key(&draw.mask){return Err("conflicting mask source".into());}let shape_id=object["mask"]["shapeId"].as_str().ok_or("missing mask shape id")?;let shape=*by_id.get(shape_id).ok_or("missing mask shape")?;if shape["kind"].as_str()!=Some("shape"){return Err("invalid mask shape source".into());}static_masks::reject_meshed_shape(shape)?;shape},
                _=>return Err("invalid mask kind".into()),
            };
            if let Some((previous,old_polygon))=masks.insert(draw.mask,(shape,polygon)) {if previous["id"]!=shape["id"] || old_polygon!=polygon {return Err("conflicting mask index".into());}}
        }
        Ok(Self{canvas:scene.geometry.canvas,entries:masks.into_iter().map(|(index,(shape,polygon))|Entry{shape:shape.clone(),polygon,source:scene.mask_sources.get(&index).cloned(),index,matrix:None,image:None}).collect(),token:Rc::new(()),revision:0})
    }
    /// Reconstruct the exact uncommitted staging cache for its guarded GPU
    /// candidate. Ordinary caches never share tokens across project loads.
    pub(crate) fn fork_initial(&self)->Result<Self,String>{
        if self.revision!=0||self.entries.iter().any(|entry|entry.matrix.is_some()||entry.image.is_some()){return Err("mask cache is not initial".into());}
        Ok(Self{canvas:self.canvas,entries:self.entries.clone(),token:self.token.clone(),revision:0})
    }
    pub fn image(&self,index:u32)->Option<&Image> {self.entries.iter().find(|e|e.index==index).and_then(|e|e.image.as_deref())}
    /// Returns only changed masks, in texture-index order. No GPU state changed.
    pub fn prepare(&self,frame:&Frame)->Result<Vec<MaskUpdate>,String>{
        self.prepare_with_budget(frame,128*1024*1024)
    }
    // Plan the complete update before allocating any raster. The limit covers
    // retained RGBA outputs, not the previous frame or codec scratch memory.
    fn prepare_with_budget(&self,frame:&Frame,budget:usize)->Result<Vec<MaskUpdate>,String>{
        let mut plan=Vec::new();let mut bytes=0usize;
        for (i,entry) in self.entries.iter().enumerate() {
            let id=entry.shape["id"].as_str().ok_or("invalid mask id")?;
            let values=frame.objects.get(id).ok_or_else(||format!("mask {id}: missing frame"))?;
            let matrix=Transform::from_frame(&entry.shape,values)?.matrix();
            if entry.matrix==Some(matrix) {continue;}
            let (width,height)=static_masks::canvas_size(self.canvas)?;
            let len=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)).ok_or("animated masks exceed update budget")?;
            bytes=bytes.checked_add(len).filter(|n|*n<=budget).ok_or("animated masks exceed update budget")?;
            plan.try_reserve(1).map_err(|_|"animated masks: allocation failed")?;
            plan.push((i,matrix));
        }
        let mut changes=Vec::new();changes.try_reserve_exact(plan.len()).map_err(|_|"animated masks: allocation failed")?;let batch=Rc::new(());
        for (i,matrix) in plan {
            let entry=&self.entries[i];let id=entry.shape["id"].as_str().ok_or("invalid mask id")?;
            let values=frame.objects.get(id).ok_or_else(||format!("mask {id}: missing frame"))?;
            let image=Rc::new(if let Some(source)=&entry.source {static_masks::rasterize_file(&entry.shape,source,self.canvas,values)?}else if entry.polygon {static_masks::rasterize_points(&entry.shape,self.canvas,values)?}else{static_masks::rasterize_frame(&entry.shape,self.canvas,values)?});
            changes.push(MaskUpdate{entry:i,index:entry.index,before:entry.matrix,after:matrix,original_image:image.clone(),image,token:self.token.clone(),revision:self.revision,batch:batch.clone(),batch_len:0});
        }
        let len=changes.len();for update in &mut changes{update.batch_len=len;}
        Ok(changes)
    }
    /// Validate immediately before any GPU upload. This catches synchronous
    /// stale/cross-project failures early; GPU submission remains non-atomic.
    pub fn validate(&self,updates:&[MaskUpdate])->Result<(),String>{
        if updates.is_empty(){return Ok(());}
        self.revision.checked_add(1).ok_or("mask revision exhausted")?;
        let mut previous=None;let batch=&updates[0].batch;
        for update in updates {
            let entry=self.entries.get(update.entry).ok_or("mask update entry missing")?;
            if !Rc::ptr_eq(&self.token,&update.token)||update.revision!=self.revision || !Rc::ptr_eq(&update.batch,batch) || update.batch_len!=updates.len() || !Rc::ptr_eq(&update.image,&update.original_image) || previous.is_some_and(|i|i>=update.entry) || entry.index!=update.index || entry.matrix!=update.before {return Err("stale or invalid mask update".into());}
            previous=Some(update.entry);
        }
        Ok(())
    }
    /// Commit only after all GPU uploads succeed. Reject stale batches again
    /// because validation does not protect against re-entry or device loss.
    pub fn commit(&mut self,updates:Vec<MaskUpdate>)->Result<(),String>{
        self.validate(&updates)?;if updates.is_empty(){return Ok(());}
        let next=self.revision.checked_add(1).ok_or("mask revision exhausted")?;
        for update in updates {let entry=&mut self.entries[update.entry];entry.matrix=Some(update.after);entry.image=Some(update.image);}
        self.revision=next;Ok(())
    }
}
/// Compute the screen-space crop for one evaluated drawable. This mirrors the
/// WebView content-box padding rule, but uses the evaluated triangle bounds;
/// the caller supplies a physical-pixel clip and camera projection. It is a
/// preparation primitive, not GPU or selection integration.
pub fn window_mask_region(points:&[crate::fixture_preview::Point],draw:&crate::static_project::Draw,scale:[f64;2],offset:[f64;2],clip:[f64;4],object_matrix:[f64;6],feather:f64)->Result<Option<static_masks::MaskRegion>,String>{
    if draw.mask==0||draw.first%3!=0||draw.count==0||draw.count%3!=0||scale.iter().any(|n|!n.is_finite()||*n<=0.)||offset.iter().chain(&clip).chain(&object_matrix).any(|n|!n.is_finite())||!feather.is_finite()||feather<0.||clip[2]<=0.||clip[3]<=0.{return Err("window mask: invalid crop parameters".into());}
    let start=draw.first as usize;let end=start.checked_add(draw.count as usize).filter(|n|*n<=points.len()).ok_or("window mask: invalid range")?;
    let mut min=[f64::INFINITY;2];let mut max=[f64::NEG_INFINITY;2];for p in &points[start..end]{let xy=[p.x as f64*scale[0]+offset[0],p.y as f64*scale[1]+offset[1]];if xy.iter().any(|n|!n.is_finite()){return Err("window mask: invalid position".into());}for j in 0..2{min[j]=min[j].min(xy[j]);max[j]=max[j].max(xy[j]);}}
    let object_scale=(object_matrix[0]*scale[0]).hypot(object_matrix[1]*scale[1]).max((object_matrix[2]*scale[0]).hypot(object_matrix[3]*scale[1])).max(0.0001);
    let pad=((feather*3.+2.)*object_scale).ceil()+2.;if !pad.is_finite(){return Err("window mask: invalid padding".into());}
    let left=(min[0]-pad).floor().max(clip[0]);let top=(min[1]-pad).floor().max(clip[1]);let right=(max[0]+pad).ceil().min(clip[0]+clip[2]);let bottom=(max[1]+pad).ceil().min(clip[1]+clip[3]);
    if ![left,top,right,bottom].iter().all(|n|n.is_finite()){return Err("window mask: invalid bounds".into());}let width=right-left;let height=bottom-top;if width<1.||height<1.{return Ok(None);}if width>8192.||height>8192.||width.fract()!=0.||height.fract()!=0.{return Err("window mask: invalid crop size".into());}
    let region=static_masks::MaskRegion::new([(left-offset[0])/scale[0],(top-offset[1])/scale[1]],scale,[width as u32,height as u32])?;Ok(Some(region))
}
/// Stage mask UVs for one window's screen-space crop. The shared animation
/// frame remains untouched; callers must publish these vertices together with
/// the corresponding per-window texture. No GPU publication occurs here.
pub fn window_mask_coordinates(points:&[crate::fixture_preview::Point],draw:&crate::static_project::Draw,region:static_masks::MaskRegion)->Result<Vec<crate::fixture_preview::Point>,String>{
    if draw.mask==0 || draw.first%3!=0 || draw.count==0 || draw.count%3!=0{return Err("window mask: invalid draw".into());}
    let start=draw.first as usize;let end=start.checked_add(draw.count as usize).filter(|n|*n<=points.len()).ok_or("window mask: invalid range")?;
    let mut mapped=Vec::new();mapped.try_reserve_exact(points.len()).map_err(|_|"window mask: allocation failed")?;mapped.extend_from_slice(points);
    for p in &mut mapped[start..end] {let uv=region.scene_uv([p.x,p.y])?;p.color[0]=uv[0];p.color[1]=uv[1];}
    Ok(mapped)
}
/// Stage all cropped UVs in one independent window frame. Every listed draw
/// must have its own texture/crop index: the current GPU binding model cannot
/// safely share one texture index across different screen-space crops. Overlap
/// between draw ranges is rejected so one mapping cannot overwrite another.
pub fn window_mask_coordinates_many(points:&[crate::fixture_preview::Point],draws:&[crate::static_project::Draw],regions:&[(usize,static_masks::MaskRegion)])->Result<Vec<crate::fixture_preview::Point>,String>{
    let mut ranges=Vec::new();ranges.try_reserve_exact(regions.len()).map_err(|_|"window mask: allocation failed")?;
    let mut used=std::collections::BTreeSet::new();let mut previous=None;
    for &(index,region) in regions {
        if previous.is_some_and(|p|p>=index){return Err("window mask: invalid draw order".into());}previous=Some(index);
        let draw=draws.get(index).ok_or("window mask: unknown draw")?;
        if draw.mask==0||draw.first%3!=0||draw.count==0||draw.count%3!=0||!used.insert(draw.mask){return Err("window mask: invalid or shared mask index".into());}
        let start=draw.first as usize;let end=start.checked_add(draw.count as usize).filter(|n|*n<=points.len()).ok_or("window mask: invalid range")?;
        ranges.push((start,end,region));
    }
    let mut sorted=ranges.iter().map(|&(start,end,_)|(start,end)).collect::<Vec<_>>();sorted.sort_unstable();if sorted.windows(2).any(|w|w[0].1>w[1].0){return Err("window mask: overlapping draw ranges".into());}
    let mut mapped=Vec::new();mapped.try_reserve_exact(points.len()).map_err(|_|"window mask: allocation failed")?;mapped.extend_from_slice(points);
    for (start,end,region) in ranges {for p in &mut mapped[start..end] {let uv=region.scene_uv([p.x,p.y])?;p.color[0]=uv[0];p.color[1]=uv[1];}}
    Ok(mapped)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn per_window_crop_pads_clips_and_tracks_zoom(){
        use crate::{fixture_preview::Point,static_project::Draw};let point=|x,y|Point{x,y,color:[0.,0.,3.,1.],uv:[0.,0.]};let pts=vec![point(10.,10.),point(30.,10.),point(10.,20.)];let draw=Draw{first:0,count:3,image:0,mask:1};let identity=[1.,0.,0.,1.,0.,0.];let region=window_mask_region(&pts,&draw,[1.,1.],[0.,0.],[0.,0.,80.,40.],identity,0.).unwrap().unwrap();assert_eq!(region.pixel_bytes(),28*18*4);let uv=region.scene_uv([10.,10.]).unwrap();assert!((uv[0]-4./28.).abs()<1e-6);assert!((uv[1]-4./18.).abs()<1e-6);
        let clipped=window_mask_region(&pts,&draw,[1.,1.],[0.,0.],[10.,10.,10.,10.],identity,3.).unwrap().unwrap();assert_eq!(clipped.pixel_bytes(),10*10*4);assert_eq!(clipped.scene_uv([10.,10.]).unwrap(),[0.,0.]);let zoomed=window_mask_region(&pts,&draw,[2.,2.],[0.,0.],[0.,0.,160.,80.],identity,3.).unwrap().unwrap();assert!(zoomed.pixel_bytes()>region.pixel_bytes());assert!(window_mask_region(&pts,&draw,[1.,1.],[0.,0.],[100.,100.,10.,10.],identity,0.).unwrap().is_none());assert!(window_mask_region(&pts,&draw,[0.,1.],[0.,0.],[0.,0.,80.,40.],identity,0.).is_err());
    }
    #[test] fn per_window_uv_staging_does_not_change_shared_frame(){
        use crate::{fixture_preview::Point,static_project::Draw};let point=|x,y|Point{x,y,color:[0.,0.,3.,1.],uv:[0.,0.]};let points=vec![point(0.,0.),point(10.,0.),point(0.,10.),point(30.,30.),point(40.,30.),point(30.,40.)];let draw=Draw{first:0,count:3,image:0,mask:1};let a=static_masks::MaskRegion::new([-10.,-10.],[1.,1.],[40,40]).unwrap();let b=static_masks::MaskRegion::new([0.,0.],[2.,2.],[40,40]).unwrap();let left=window_mask_coordinates(&points,&draw,a).unwrap();let right=window_mask_coordinates(&points,&draw,b).unwrap();assert_eq!(&left[0].color[..2],&[0.25,0.25]);assert_eq!(&right[0].color[..2],&[0.,0.]);assert_eq!(&points[0].color[..2],&[0.,0.]);assert_eq!(&left[3].color[..2],&[0.,0.]);assert!(window_mask_coordinates(&points,&Draw{first:5,count:3,..draw},a).is_err());assert!(window_mask_coordinates(&points,&Draw{mask:0,..draw},a).is_err());assert!(window_mask_coordinates(&points,&Draw{first:1,..draw},a).is_err());assert!(window_mask_coordinates(&points,&Draw{count:0,..draw},a).is_err());assert!(window_mask_region(&points,&Draw{first:1,..draw},[1.,1.],[0.,0.],[0.,0.,100.,100.],[1.,0.,0.,1.,0.,0.],0.).is_err());
    }
    #[test] fn several_window_crops_stage_together_and_reject_aliasing(){
        use crate::{fixture_preview::Point,static_project::Draw};let p=|x,y|Point{x,y,color:[0.,0.,3.,1.],uv:[0.,0.]};let points=vec![p(0.,0.),p(10.,0.),p(0.,10.),p(30.,30.),p(40.,30.),p(30.,40.)];let draws=[Draw{first:0,count:3,image:0,mask:1},Draw{first:3,count:3,image:0,mask:2}];let a=static_masks::MaskRegion::new([-10.,-10.],[1.,1.],[40,40]).unwrap();let b=static_masks::MaskRegion::new([30.,30.],[2.,2.],[40,40]).unwrap();let mapped=window_mask_coordinates_many(&points,&draws,&[(0,a),(1,b)]).unwrap();assert_eq!(&mapped[0].color[..2],&[0.25,0.25]);assert_eq!(&mapped[3].color[..2],&[0.,0.]);assert_eq!(&mapped[4].color[..2],&[0.5,0.]);assert_eq!(&points[0].color[..2],&[0.,0.]);assert!(window_mask_coordinates_many(&points,&draws,&[(1,b),(0,a)]).is_err());assert!(window_mask_coordinates_many(&points,&draws,&[(2,a)]).is_err());let shared=[draws[0],Draw{mask:1,..draws[1]}];assert!(window_mask_coordinates_many(&points,&shared,&[(0,a),(1,b)]).is_err());let overlap=[draws[0],Draw{first:0,..draws[1]}];assert!(window_mask_coordinates_many(&points,&overlap,&[(0,a),(1,b)]).is_err());let unaligned=[draws[0],Draw{first:2,..draws[1]}];assert!(window_mask_coordinates_many(&points,&unaligned,&[(0,a),(1,b)]).is_err());
    }
    #[test] fn mask_compilation_rejects_missing_source_and_misaligned_metadata(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["mask"]=serde_json::json!({"kind":"file","file":a["image"].clone(),"feather":0});p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let mut scene=crate::static_project::from_inspection(&data).unwrap();assert!(AnimatedMasks::compile(&scene,&data).is_ok());let index=scene.draws[0].mask;let source=scene.mask_sources.remove(&index).unwrap();assert!(AnimatedMasks::compile(&scene,&data).is_err());scene.mask_sources.insert(index,source);let saved=scene.draw_ids.pop().unwrap();assert!(AnimatedMasks::compile(&scene,&data).is_err());scene.draw_ids.push(saved);scene.draws[0].mask=u32::MAX;assert!(AnimatedMasks::compile(&scene,&data).is_err());
    }
    #[test] fn live_mask_commits_require_one_complete_prepared_batch(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});let mut b=a.clone();b["id"]="b".into();p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();let mut cache=AnimatedMasks::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert("a".into(),BTreeMap::new());f.objects.insert("b".into(),BTreeMap::new());assert!(cache.prepare_with_budget(&f,79_999).is_err());assert!(cache.entries.iter().all(|entry|entry.image.is_none()));let first=cache.prepare_with_budget(&f,80_000).unwrap();let other=cache.prepare(&f).unwrap();assert_eq!(first.len(),2);assert!(cache.validate(&first).is_ok());assert!(cache.validate(&first[..1]).is_err());assert!(cache.commit(vec![first[0].clone()]).is_err());assert!(cache.commit(vec![first[0].clone(),other[1].clone()]).is_err());assert!(cache.image(first[0].index).is_none());assert!(cache.image(first[1].index).is_none());cache.commit(first).unwrap();assert!(cache.commit(other).is_err());assert!(cache.prepare_with_budget(&f,0).unwrap().is_empty());f.objects.get_mut("a").unwrap().insert("x".into(),1.);assert!(cache.prepare_with_budget(&f,39_999).is_err());assert_eq!(cache.prepare_with_budget(&f,40_000).unwrap().len(),1);
    }
    #[test] fn live_mask_batches_reject_cross_scene_aba_duplicates_and_image_replacement(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=p["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["id"]="masked".into();object["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([object]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();let mut a=AnimatedMasks::compile(&scene,&data).unwrap();let mut other=AnimatedMasks::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert("masked".into(),BTreeMap::new());let first=a.prepare(&f).unwrap();let index=first[0].index;assert!(other.commit(first.clone()).is_err());assert!(other.image(index).is_none());let mut staged=a.fork_initial().unwrap();staged.commit(first.clone()).unwrap();assert!(staged.fork_initial().is_err());let mut duplicate=first.clone();duplicate.push(first[0].clone());assert!(a.commit(duplicate).is_err());assert!(a.image(index).is_none());let mut replaced=first.clone();replaced[0].image=Rc::new(Image{width:1,height:1,rgba:vec![0;4]});assert!(a.commit(replaced).is_err());assert!(a.image(index).is_none());a.commit(first).unwrap();
        f.objects.get_mut("masked").unwrap().insert("x".into(),10.);let stale=a.prepare(&f).unwrap();a.commit(stale.clone()).unwrap();f.objects.get_mut("masked").unwrap().insert("x".into(),0.);let return_to_origin=a.prepare(&f).unwrap();a.commit(return_to_origin).unwrap();let current=a.image(index).unwrap() as *const Image;assert!(a.commit(stale).is_err());assert_eq!(a.image(index).unwrap() as *const Image,current);assert!(a.commit(vec![]).is_ok());
    }
    #[test] fn sprite_polygon_mask_tracks_frame_and_preserves_cache_on_failure(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":20,"y":20},{"x":0,"y":20}],"feather":0,"invert":true});
        p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();assert_ne!(scene.draws[0].mask,0);assert_eq!(scene.geometry.triangles[0].color[2],1.);
        let id=p["objects"][0]["id"].as_str().unwrap();let mut masks=AnimatedMasks::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert(id.into(),BTreeMap::new());let first=masks.prepare(&f).unwrap();let first_image=first[0].image.clone();let index=first[0].index;masks.commit(first).unwrap();assert!(masks.prepare(&f).unwrap().is_empty());
        f.objects.get_mut(id).unwrap().insert("x".into(),10.);let changed=masks.prepare(&f).unwrap();assert_eq!(changed.len(),1);let alpha=|im:&Image,x:usize|im.rgba[(15*100+x)*4+3];assert_eq!(alpha(&first_image,15),255);assert_eq!(alpha(&changed[0].image,15),0);assert_eq!(alpha(&changed[0].image,25),255);assert!(std::ptr::eq(masks.image(index).unwrap(),first_image.as_ref()));
        f.objects.get_mut(id).unwrap().insert("x".into(),f64::NAN);assert!(masks.prepare(&f).is_err());assert!(std::ptr::eq(masks.image(index).unwrap(),first_image.as_ref()));
    }
    #[test] fn file_mask_moves_and_reuses_decoded_source(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"file","file":a["image"].clone(),"feather":0,"invert":true});
        p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();let draw=scene.draws[0];assert_ne!(draw.mask,0);assert!(Rc::ptr_eq(scene.mask_sources.get(&draw.mask).unwrap(),&scene.images[draw.image as usize]));
        let id=p["objects"][0]["id"].as_str().unwrap();let mut masks=AnimatedMasks::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert(id.into(),BTreeMap::new());let first=masks.prepare(&f).unwrap();let original=first[0].image.clone();masks.commit(first).unwrap();assert!(masks.prepare(&f).unwrap().is_empty());f.objects.get_mut(id).unwrap().insert("x".into(),5.);let changed=masks.prepare(&f).unwrap();assert_eq!(changed.len(),1);assert_ne!(original.rgba,changed[0].image.rgba);f.objects.get_mut(id).unwrap().insert("x".into(),f64::NAN);assert!(masks.prepare(&f).is_err());assert!(std::ptr::eq(masks.image(draw.mask).unwrap(),original.as_ref()));
    }
    #[test] fn shared_mask_updates_once_and_error_keeps_previous_frame(){
        let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
        let mut b=a.clone();b["id"]="second".into();
        let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
        p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b,shape]);
        let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();
        let mut masks=AnimatedMasks::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert("cut".into(),BTreeMap::new());
        let first=masks.prepare(&f).unwrap();assert_eq!(first.len(),1);let index=first[0].index;assert!(masks.image(index).is_none());let first_image=first[0].image.clone();masks.commit(first).unwrap();assert!(std::ptr::eq(masks.image(index).unwrap(),first_image.as_ref()));assert!(masks.prepare(&f).unwrap().is_empty());
        f.objects.get_mut("cut").unwrap().insert("x".into(),f64::NAN);assert!(masks.prepare(&f).is_err());
        f.objects.get_mut("cut").unwrap().insert("x".into(),0.);assert!(masks.prepare(&f).unwrap().is_empty());
        f.objects.get_mut("cut").unwrap().insert("x".into(),10.);let changed=masks.prepare(&f).unwrap();assert_eq!(changed.len(),1);assert!(std::ptr::eq(masks.image(index).unwrap(),first_image.as_ref()));
        let alpha=|im:&Image,x:usize|im.rgba[(10*100+x)*4+3];assert_eq!(alpha(&first_image,5),255);assert_eq!(alpha(&changed[0].image,5),0);
    }
}
