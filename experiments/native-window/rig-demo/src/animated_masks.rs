//! CPU cache for evaluated shape masks, before GPU upload.
//! New masks are prepared as a group; an error keeps the previous cache intact.
use crate::{frame_transform::Transform,project_images::Image,project_inspect::Inspection,static_masks,static_project::StaticProject};
use rig_core::Frame;
use serde_json::Value;
use std::{collections::{BTreeMap,HashMap},rc::Rc};

struct Entry {shape:Value,polygon:bool,source:Option<Rc<Image>>,index:u32,matrix:Option<[f64;6]>,image:Option<Rc<Image>>}
pub struct AnimatedMasks {canvas:[f32;2],entries:Vec<Entry>}
#[derive(Clone)]
pub struct MaskUpdate {pub index:u32,pub image:Rc<Image>,entry:usize,before:Option<[f64;6]>,after:[f64;6]}
impl AnimatedMasks {
    pub fn compile(scene:&StaticProject,inspection:&Inspection)->Result<Self,String>{
        let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;
        let by_id:HashMap<&str,&Value>=objects.iter().filter_map(|v|v["id"].as_str().map(|id|(id,v))).collect();
        let mut masks:BTreeMap<u32,(&Value,bool)>=BTreeMap::new();
        for (id,draw) in scene.draw_ids.iter().zip(&scene.draws) {
            if draw.mask==0 {continue;}
            let object=by_id.get(id.as_str()).ok_or("missing draw object")?;
            let polygon=object["mask"]["kind"].as_str()==Some("points");
            let local=polygon || object["mask"]["kind"].as_str()==Some("file");
            let shape=if local {*object}else{let shape_id=object["mask"]["shapeId"].as_str().ok_or("missing mask shape id")?;*by_id.get(shape_id).ok_or("missing mask shape")?};
            if let Some((previous,old_polygon))=masks.insert(draw.mask,(shape,polygon)) {if previous["id"]!=shape["id"] || old_polygon!=polygon {return Err("conflicting mask index".into());}}
        }
        Ok(Self{canvas:scene.geometry.canvas,entries:masks.into_iter().map(|(index,(shape,polygon))|Entry{shape:shape.clone(),polygon,source:scene.mask_sources.get(&index).cloned(),index,matrix:None,image:None}).collect()})
    }
    pub fn image(&self,index:u32)->Option<&Image> {self.entries.iter().find(|e|e.index==index).and_then(|e|e.image.as_deref())}
    /// Returns only changed masks, in texture-index order. No GPU state changed.
    pub fn prepare(&self,frame:&Frame)->Result<Vec<MaskUpdate>,String>{
        let mut changes=Vec::new();let mut bytes=0usize;
        for (i,entry) in self.entries.iter().enumerate() {
            let id=entry.shape["id"].as_str().ok_or("invalid mask id")?;
            let values=frame.objects.get(id).ok_or_else(||format!("mask {id}: missing frame"))?;
            let matrix=Transform::from_frame(&entry.shape,values)?.matrix();
            if entry.matrix==Some(matrix) {continue;}
            let image=Rc::new(if let Some(source)=&entry.source {static_masks::rasterize_file(&entry.shape,source,self.canvas,values)?}else if entry.polygon {static_masks::rasterize_points(&entry.shape,self.canvas,values)?}else{static_masks::rasterize_frame(&entry.shape,self.canvas,values)?});
            bytes=bytes.checked_add(image.rgba.len()).filter(|n|*n<=128*1024*1024).ok_or("animated masks exceed update budget")?;
            changes.push(MaskUpdate{entry:i,index:entry.index,before:entry.matrix,after:matrix,image});
        }
        Ok(changes)
    }
    /// Commit only after all GPU uploads succeed. Reject stale batches.
    pub fn commit(&mut self,updates:Vec<MaskUpdate>)->Result<(),String>{
        for update in &updates {
            let entry=self.entries.get(update.entry).ok_or("mask update entry missing")?;
            if entry.index!=update.index || entry.matrix!=update.before {return Err("stale mask update".into());}
        }
        for update in updates {let entry=&mut self.entries[update.entry];entry.matrix=Some(update.after);entry.image=Some(update.image);}
        Ok(())
    }
}
#[cfg(test)] mod tests {
    use super::*;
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
