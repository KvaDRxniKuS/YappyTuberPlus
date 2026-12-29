//! Isolated CPU-only project experiment for mesh-backed shape masks.
//! No preview, GPU payload, host window, media timeline, or picking is
//! exposed by this type. Ordinary scene/playback constructors remain closed.
use crate::{animated_meshes::AnimatedMeshes,animated_scene,project_inspect::Inspection,project_motion::ProjectMotion,static_masks::MaskRegion,static_project::StaticProject,window_masks::{WindowMaskFrame,WindowMaskLayout,WindowMasks,commit_window_frames,validate_window_frames},window_playback::{add_mask_regions,add_mask_work,preflight_window_counts,WindowViewSpec}};
use rig_core::{Frame,InputValues};
use std::{collections::{HashMap,HashSet},path::Path,rc::Rc};

pub(crate) struct MeshCpuScene {inspection:Rc<Inspection>,scene:StaticProject,meshes:AnimatedMeshes,motion:ProjectMotion,windows:Vec<(u32,WindowMaskLayout)>,token:Rc<()>,revision:u64}
pub(crate) struct MeshCpuCandidate {token:Rc<()>,revision:u64,frames:Vec<WindowMaskFrame>,evaluated:Frame,next_motion:ProjectMotion,projections:Option<Vec<(u32,i32,i32,[f32;4])>>}
pub(crate) struct MeshCpuView<'a> {pub id:u32,pub regions:&'a [(usize,MaskRegion)]}
impl MeshCpuCandidate {
 pub fn evaluated(&self)->&Frame{&self.evaluated}
 pub fn windows(&self)->&[WindowMaskFrame]{&self.frames}
}
impl MeshCpuScene {
 pub fn compile(inspection:Inspection,path:Option<&Path>,ids:&[u32])->Result<Self,String>{
    let inspection=Rc::new(inspection);let scene=crate::static_project::from_inspection_for_mesh_cpu(&inspection,path)?;
    let slots=scene.images.len().checked_add(scene.draws.iter().filter(|d|d.mask!=0).count()).ok_or("mesh CPU: slot overflow")?;
    preflight_window_counts(ids.len(),scene.draws.len(),slots,scene.geometry.triangles.len())?;
    let meshes=AnimatedMeshes::compile(&inspection)?;let motion=ProjectMotion::with_physics(&inspection)?;
    let mut seen=HashSet::new();let mut windows=Vec::new();windows.try_reserve_exact(ids.len()).map_err(|_|"mesh CPU: allocation failed")?;
    for &id in ids{if id==0||!seen.insert(id){return Err("mesh CPU: invalid window identity".into());}windows.push((id,WindowMasks::experimental_mesh_layout(&scene,inspection.clone())?));}
    Ok(Self{inspection,scene,meshes,motion,windows,token:Rc::new(()),revision:0})
 }
 /// Prepare from a fork of the committed rig. A rejected candidate, including
 /// any budget failure, cannot advance the committed timeline or mask caches.
 fn evaluate(&self,now:f64,inputs:InputValues,windows:usize)->Result<(ProjectMotion,Frame,Vec<crate::fixture_preview::Point>),String>{
    if windows!=self.windows.len(){return Err("mesh CPU: window count mismatch".into());}
    let slots=self.scene.images.len().checked_add(self.scene.draws.iter().filter(|d|d.mask!=0).count()).ok_or("mesh CPU: slot overflow")?;
    preflight_window_counts(windows,self.scene.draws.len(),slots,self.scene.geometry.triangles.len())?;
    let mut motion=self.motion.fork()?;let frame=motion.tick(now,inputs)?;let points=animated_scene::evaluate(&self.scene,&self.inspection,&self.meshes,&frame)?;Ok((motion,frame,points))
 }
 fn assemble(&self,next_motion:ProjectMotion,evaluated:Frame,points:&[crate::fixture_preview::Point],views:&[MeshCpuView<'_>])->Result<MeshCpuCandidate,String>{
    let mut bytes=0usize;let mut work=0usize;let replacements=HashMap::new();
    for ((id,layout),view) in self.windows.iter().zip(views){if *id!=view.id{return Err("mesh CPU: invalid window order".into());}add_mask_regions(&mut bytes,view.regions)?;add_mask_work(&mut work,layout.preflight_work(&evaluated,view.regions,&replacements)?)?;}
    let mut frames=Vec::new();frames.try_reserve_exact(views.len()).map_err(|_|"mesh CPU: allocation failed")?;
    for ((_,layout),view) in self.windows.iter().zip(views){frames.push(layout.stage(&evaluated,points,view.regions)?);}
    Ok(MeshCpuCandidate{token:self.token.clone(),revision:self.revision,frames,evaluated,next_motion,projections:None})
 }
 pub fn prepare(&self,now:f64,inputs:InputValues,views:&[MeshCpuView<'_>])->Result<MeshCpuCandidate,String>{
    let (motion,frame,points)=self.evaluate(now,inputs,views.len())?;self.assemble(motion,frame,&points,views)
 }
 /// Derive crops from the same evaluated geometry and f32 projection used by
 /// the window playback path. Still CPU-only: no host or GPU is published.
 pub fn prepare_for_views(&self,now:f64,inputs:InputValues,views:&[WindowViewSpec])->Result<MeshCpuCandidate,String>{
    let (motion,frame,points)=self.evaluate(now,inputs,views.len())?;let mut regions=Vec::new();regions.try_reserve_exact(views.len()).map_err(|_|"mesh CPU: allocation failed")?;
    let mut projections=Vec::new();projections.try_reserve_exact(views.len()).map_err(|_|"mesh CPU: allocation failed")?;
    for ((id,layout),view) in self.windows.iter().zip(views){if *id!=view.id{return Err("mesh CPU: invalid window order".into());}let (transform,scale,offset)=view.physical_projection()?;regions.push(layout.regions_for_view(&frame,&points,scale,offset,view.clip)?);projections.push((view.id,view.width,view.height,transform));}
    let requests:Vec<_>=views.iter().zip(&regions).map(|(view,regions)|MeshCpuView{id:view.id,regions}).collect();let mut candidate=self.assemble(motion,frame,&points,&requests)?;candidate.projections=Some(projections);Ok(candidate)
 }
 /// Construct owned GPU-shaped data for inspection only. This does not stage
 /// or publish GPU resources and cannot establish host/window epoch safety.
 /// Explicit-region candidates lack an authoritative camera and are refused.
 pub fn inspect_payload(&self,candidate:&MeshCpuCandidate)->Result<crate::window_gpu_payload::WindowGpuPayload,String>{
    self.validate(candidate)?;
    if self.scene.requires_media{return Err("mesh CPU: animated media is not supported by payload inspection".into());}
    let projections=candidate.projections.as_ref().ok_or("mesh CPU: missing view projections")?;
    if projections.len()!=self.windows.len(){return Err("mesh CPU: invalid projections".into());}
    let order=crate::animated_order::AnimatedOrder::compile(&self.scene,&self.inspection)?.order(&candidate.evaluated)?;
    let inputs:Vec<_>=self.windows.iter().zip(&candidate.frames).zip(projections).map(|(((_,layout),frame),&(projection_id,width,height,transform))|crate::window_gpu_payload::WindowFrameInput{id:projection_id,width,height,transform,layout,frame}).collect();
    crate::window_gpu_payload::WindowGpuPayload::build(&inputs,&order)
 }
 pub fn validate(&self,candidate:&MeshCpuCandidate)->Result<(),String>{
    if !Rc::ptr_eq(&self.token,&candidate.token)||self.revision!=candidate.revision||candidate.frames.len()!=self.windows.len(){return Err("mesh CPU: stale candidate".into());}
    self.revision.checked_add(1).ok_or("mesh CPU: revision exhausted")?;
    let pairs:Vec<_>=self.windows.iter().zip(&candidate.frames).map(|((_,layout),frame)|(layout,frame)).collect();validate_window_frames(&pairs)
 }
 /// Atomically commits only this isolated CPU rig and mask caches. Host/GPU
 /// state, asynchronous device errors and project edits are not covered.
 pub fn commit_cpu(&mut self,candidate:MeshCpuCandidate)->Result<(),String>{
    self.validate(&candidate)?;let MeshCpuCandidate{frames,next_motion,..}=candidate;
    let pairs=self.windows.iter_mut().zip(frames).map(|((_,layout),frame)|(layout,frame)).collect();commit_window_frames(pairs)?;
    self.motion=next_motion;self.revision+=1;Ok(())
 }
}

#[cfg(test)] mod tests {
 use super::*;
 use serde_json::{Value,json};
 #[test] fn actual_mesh_project_prepares_two_cpu_windows_and_rolls_back(){
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-raster-reference.json")).unwrap();let mut shape=cases.as_array().unwrap().iter().find(|c|c["name"]=="state-one"&&c["scale"]==1).unwrap()["shape"].clone();shape["script"]=format!("states_art_w0_0 = time\n{}",shape["script"].as_str().unwrap()).into();
    let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["parentId"]=Value::Null;a["script"]="".into();a["base"]["x"]=0.into();a["base"]["y"]=0.into();a["width"]=80.into();a["height"]=48.into();a["pivot"]=json!({"x":0,"y":0});a["mask"]=json!({"kind":"shape","shapeId":"shape","feather":0});let mut b=a.clone();b["id"]="b".into();b["mask"]["feather"]=2.into();raw["canvas"]=json!({"width":80,"height":48});raw["objects"]=json!([a,b,shape]);let inspect=||crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
    assert!(crate::static_project::from_inspection(&inspect()).is_err());assert!(crate::static_project::from_inspection_at_with_window_masks(&inspect(),None).is_err());let restricted=Rc::new(crate::static_project::from_inspection_for_mesh_cpu(&inspect(),None).unwrap());assert!(restricted.requires_window_masks);assert!(crate::project_playback::ProjectPlayback::new(restricted,inspect()).is_err());
    assert!(MeshCpuScene::compile(inspect(),None,&[]).is_err());assert!(MeshCpuScene::compile(inspect(),None,&[1,1]).is_err());let mut scene=MeshCpuScene::compile(inspect(),None,&[1,2]).unwrap();let other=MeshCpuScene::compile(inspect(),None,&[1,2]).unwrap();
    let r1=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[160,96]).unwrap();let a=[(0,r1),(1,r1)];let b=[(0,r2),(1,r2)];let views=[MeshCpuView{id:1,regions:&a},MeshCpuView{id:2,regions:&b}];let reversed=[MeshCpuView{id:2,regions:&b},MeshCpuView{id:1,regions:&a}];assert!(scene.prepare(0.,InputValues::default(),&reversed).is_err());assert_eq!(scene.revision,0);
    let physical=[WindowViewSpec{id:1,width:100,height:70,scale:[1.234567891,1.1],offset:[3.33,4.44],clip:[0.,0.,80.,60.]},WindowViewSpec{id:2,width:160,height:96,scale:[2.,2.],offset:[0.,0.],clip:[0.,0.,160.,96.]}];let derived=scene.prepare_for_views(0.,InputValues::default(),&physical).unwrap();let points=animated_scene::evaluate(&scene.scene,&scene.inspection,&scene.meshes,derived.evaluated()).unwrap();let mut expected_regions=Vec::new();for ((_,layout),view) in scene.windows.iter().zip(&physical){let (_,scale,offset)=view.physical_projection().unwrap();expected_regions.push(layout.regions_for_view(derived.evaluated(),&points,scale,offset,view.clip).unwrap());}assert_ne!(physical[0].physical_projection().unwrap().1[0],physical[0].scale[0]);let expected=[MeshCpuView{id:1,regions:&expected_regions[0]},MeshCpuView{id:2,regions:&expected_regions[1]}];let explicit=scene.prepare(0.,InputValues::default(),&expected).unwrap();for (a,b) in derived.windows().iter().zip(explicit.windows()){assert_eq!(a.points(),b.points());assert_eq!(a.updates().len(),b.updates().len());for (x,y) in a.updates().iter().zip(b.updates()){assert_eq!(x.index,y.index);assert_eq!(x.image.rgba,y.image.rgba);}}
    // The inspected payload is tied to the candidate's own projections,
    // order and complete per-window images; it is not GPU publication.
    assert!(scene.inspect_payload(&explicit).is_err());assert!(other.inspect_payload(&derived).is_err());
    let payload=scene.inspect_payload(&derived).unwrap();assert_eq!(payload.views().len(),2);
    assert_eq!(payload.order(),crate::animated_order::AnimatedOrder::compile(&scene.scene,&scene.inspection).unwrap().order(derived.evaluated()).unwrap());
    for (i,view) in payload.views().iter().enumerate(){assert_eq!(view.id,physical[i].id);assert_eq!(view.transform,physical[i].physical_projection().unwrap().0);assert_eq!(view.points,derived.windows()[i].points());assert_eq!(view.masks.len(),2);for mask in &view.masks{assert!(Rc::ptr_eq(&mask.image,&derived.windows()[i].images()[mask.index as usize]));}}
    let mut bad_view=physical;bad_view[0].scale[0]=0.;assert!(scene.prepare_for_views(0.,InputValues::default(),&bad_view).is_err());bad_view=physical;bad_view[0].clip[0]=0.5;assert!(scene.prepare_for_views(0.,InputValues::default(),&bad_view).is_err());assert!(scene.prepare_for_views(0.,InputValues::default(),&[physical[1],physical[0]]).is_err());assert_eq!(scene.revision,0);
    let first=scene.prepare(0.,InputValues::default(),&views).unwrap();assert_eq!(first.evaluated().vars["shape"]["states_art_w0_0"],0.);assert_eq!(first.windows().len(),2);assert_eq!(first.windows()[0].updates().len(),2);assert_eq!(first.windows()[1].updates().len(),2);assert!(other.validate(&first).is_err());let old=first.windows()[0].updates()[0].image.rgba.clone();let stale=scene.prepare(0.,InputValues::default(),&views).unwrap();scene.commit_cpu(first).unwrap();assert!(scene.inspect_payload(&derived).is_err());assert!(scene.commit_cpu(stale).is_err());assert_eq!(scene.revision,1);
    let bad=[MeshCpuView{id:1,regions:&a[..1]},MeshCpuView{id:2,regions:&b}];assert!(scene.prepare(1.,InputValues::default(),&bad).is_err());assert_eq!(scene.revision,1);let next=scene.prepare(1.,InputValues::default(),&views).unwrap();assert_eq!(next.evaluated().vars["shape"]["states_art_w0_0"],1.);assert_ne!(next.windows()[0].updates()[0].image.rgba,old);assert_eq!(scene.inspection.raw(),&raw);scene.commit_cpu(next).unwrap();assert_eq!(scene.revision,2);
    // Mesh dependencies do not yet have a proven cache identity: every
    // candidate rerasterizes, even if the projection and pose are unchanged.
    let populated=scene.prepare_for_views(1.,InputValues::default(),&physical).unwrap();
    let original:Vec<_>=populated.windows().iter().map(|frame|frame.updates().iter().map(|u|(u.index,u.region,u.image.rgba.clone())).collect::<Vec<_>>()).collect();
    scene.commit_cpu(populated).unwrap();
    let stable=scene.prepare_for_views(1.,InputValues::default(),&physical).unwrap();
    for (i,(window,frame)) in scene.windows.iter().zip(stable.windows()).enumerate(){
        assert_eq!(frame.updates().len(),2);
        for (j,update) in frame.updates().iter().enumerate(){assert_eq!(update.index,original[i][j].0);assert_eq!(update.region,original[i][j].1);assert_eq!(update.image.rgba,original[i][j].2);}
        let uploads=window.1.upload_masks(frame).unwrap();assert_eq!(uploads.len(),2);
        for (slot,image) in uploads{assert!(std::ptr::eq(image,frame.images()[slot as usize].as_ref()));}
    }
    let mut resized=physical;resized[1].scale=[1.5,1.5];
    let changed=scene.prepare_for_views(1.,InputValues::default(),&resized).unwrap();
    for (j,update) in changed.windows()[0].updates().iter().enumerate(){assert_eq!(update.region,original[0][j].1);assert_eq!(update.image.rgba,original[0][j].2);}
    assert!(changed.windows()[1].updates().iter().enumerate().any(|(j,u)|u.region!=original[1][j].1));
    // A failed second window must not commit the first window or the clock.
    let mut invalid=resized;invalid[1].clip[2]=0.;assert!(scene.prepare_for_views(2.,InputValues::default(),&invalid).is_err());assert_eq!(scene.revision,3);
    let again=scene.prepare_for_views(1.,InputValues::default(),&physical).unwrap();for (i,frame) in again.windows().iter().enumerate(){for (j,u) in frame.updates().iter().enumerate(){assert_eq!(u.region,original[i][j].1);assert_eq!(u.image.rgba,original[i][j].2);}}
    scene.commit_cpu(changed).unwrap();assert_eq!(scene.revision,4);assert!(scene.commit_cpu(stable).is_err());
    let after=scene.prepare_for_views(1.,InputValues::default(),&resized).unwrap();assert!(after.windows().iter().all(|frame|frame.updates().len()==2));
 }
 #[test] fn real_project_payload_matches_browser_mesh_interior_samples(){
    // Synthetic Chromium fixtures exclude boundaries. This does not test
    // GPU output, browser parity at edges, or feathering.
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-raster-reference.json")).unwrap();
    let template:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    for name in ["quad","state-one","parent-moved","state-parent"] {
        let fixture=cases.as_array().unwrap().iter().find(|c|c["name"]==name&&c["scale"]==1).unwrap();
        let mut shape=fixture["shape"].clone();
        if !fixture["vars"]["shape"].is_null(){shape["script"]=format!("states_art_w0_0 = 1\n{}",shape["script"].as_str().unwrap()).into();}
        let mut target=template["objects"][0].clone();target.as_object_mut().unwrap().remove("artMesh");target.as_object_mut().unwrap().remove("artPose");target["id"]="target".into();target["parentId"]=Value::Null;target["script"]="".into();target["base"]["x"]=0.into();target["base"]["y"]=0.into();target["width"]=80.into();target["height"]=48.into();target["pivot"]=json!({"x":0,"y":0});target["mask"]=json!({"kind":"shape","shapeId":"shape","feather":0});
        let mut objects=vec![target];if !fixture["parent"].is_null(){objects.push(fixture["parent"].clone());}objects.push(shape);
        let mut raw=template.clone();raw["canvas"]=json!({"width":80,"height":48});raw["objects"]=objects.into();
        let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
        let scene=MeshCpuScene::compile(inspection,None,&[1,2]).unwrap();
        let views=[WindowViewSpec{id:1,width:128,height:64,scale:[1.,1.],offset:[0.,0.],clip:[0.,0.,80.,48.]},WindowViewSpec{id:2,width:256,height:128,scale:[2.,2.],offset:[0.,0.],clip:[0.,0.,160.,96.]}];
        let candidate=scene.prepare_for_views(0.,InputValues::default(),&views).unwrap();let payload=scene.inspect_payload(&candidate).unwrap();
        for (i,view) in payload.views().iter().enumerate(){let scale=(i+1) as u32;let reference=cases.as_array().unwrap().iter().find(|c|c["name"]==name&&c["scale"]==scale).unwrap();assert_eq!(view.masks.len(),1);let image=&view.masks[0].image;assert_eq!((image.width,image.height),(80*scale,48*scale));let samples=reference["samples"].as_array().unwrap();assert!(samples.len()>=20);
            for sample in samples {let x=sample[0].as_u64().unwrap() as usize;let y=sample[1].as_u64().unwrap() as usize;let expected=sample[2].as_u64().unwrap() as i16;let actual=image.rgba[(y*image.width as usize+x)*4+3] as i16;assert!((actual-expected).abs()<=4,"{name} scale {scale} at {x},{y}: {actual} vs {expected}");}
        }
    }
 }

 #[test] fn offscreen_mesh_mask_stays_bounded_until_its_view_moves(){
    // Off-view masks keep a one-pixel binding; moving the window onto the
    // object must produce a real crop in the same CPU transaction model.
    let cases:Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-raster-reference.json")).unwrap();
    let shape=cases.as_array().unwrap().iter().find(|c|c["name"]=="quad"&&c["scale"]==1).unwrap()["shape"].clone();
    let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["parentId"]=Value::Null;a["script"]="".into();a["base"]["x"]=0.into();a["base"]["y"]=0.into();a["width"]=80.into();a["height"]=48.into();a["pivot"]=json!({"x":0,"y":0});a["mask"]=json!({"kind":"shape","shapeId":"shape","feather":0});
    let mut c=a.clone();c["id"]="c".into();c["base"]["x"]=1000.into();
    raw["canvas"]=json!({"width":80,"height":48});raw["objects"]=json!([a,c,shape]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
    let mut scene=MeshCpuScene::compile(inspection,None,&[1]).unwrap();
    let a_mask=scene.windows[0].1.draws()[scene.scene.draw_ids.iter().position(|id|id=="a").unwrap()].mask;
    let c_mask=scene.windows[0].1.draws()[scene.scene.draw_ids.iter().position(|id|id=="c").unwrap()].mask;
    assert!(a_mask!=0&&c_mask!=0&&a_mask!=c_mask);
    let visible=[WindowViewSpec{id:1,width:80,height:48,scale:[1.,1.],offset:[0.,0.],clip:[0.,0.,80.,48.]}];
    let first=scene.prepare_for_views(0.,InputValues::default(),&visible).unwrap();
    assert_eq!(first.windows()[0].updates().iter().find(|u|u.index==c_mask).unwrap().image.rgba.len(),4);
    assert!(first.windows()[0].updates().iter().find(|u|u.index==a_mask).unwrap().image.rgba.len()>4);
    assert!(scene.inspect_payload(&first).is_ok());
    scene.commit_cpu(first).unwrap();
    let moved=[WindowViewSpec{id:1,width:80,height:48,scale:[1.,1.],offset:[-1000.,0.],clip:[0.,0.,80.,48.]}];
    let next=scene.prepare_for_views(0.,InputValues::default(),&moved).unwrap();
    assert_eq!(next.windows()[0].updates().iter().find(|u|u.index==a_mask).unwrap().image.rgba.len(),4);
    assert!(next.windows()[0].updates().iter().find(|u|u.index==c_mask).unwrap().image.rgba.len()>4);
    assert!(scene.inspect_payload(&next).is_ok());
 }

}
