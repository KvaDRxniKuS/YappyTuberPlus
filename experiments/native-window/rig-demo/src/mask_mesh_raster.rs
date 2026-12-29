//! Bounded CPU prototype for rasterizing a mesh-backed alpha mask in one crop.
//! It is not connected to preview, cache invalidation, or GPU publication.
//! Four fixed subpixel samples approximate coverage; browser WebGL/Canvas
//! filtering and antialiasing vary, so this does not establish pixel parity.
use crate::{mask_mesh_geometry::MaskMeshGeometry,project_images::Image,static_masks::MaskRegion};
const MAX_PIXELS:usize=4*1024*1024;
const MAX_WORK:usize=40_000_000;
const MAX_SOURCE_BYTES:usize=64*1024*1024;

#[derive(Clone,Copy)]
struct Face {p:[[f64;2];3],uv:[[f64;2];3],bounds:[usize;4],area:f64}
fn edge(a:[f64;2],b:[f64;2],p:[f64;2])->f64{(b[0]-a[0])*(p[1]-a[1])-(b[1]-a[1])*(p[0]-a[0])}
fn top_left(a:[f64;2],b:[f64;2])->bool{let (dx,dy)=(b[0]-a[0],b[1]-a[1]);dy<0.||(dy==0.&&dx>0.)}
fn alpha(image:&Image,u:f64,v:f64)->f64{
    let (w,h)=(image.width as usize,image.height as usize);
    let px=u.clamp(0.,1.)*w as f64-0.5;let py=v.clamp(0.,1.)*h as f64-0.5;
    let (x,y)=(px.floor(),py.floor());let (fx,fy)=(px-x,py-y);
    let sample=|x:f64,y:f64|image.rgba[((y.clamp(0.,(h-1) as f64) as usize)*w+x.clamp(0.,(w-1) as f64) as usize)*4+3] as f64/255.;
    let top=sample(x,y)*(1.-fx)+sample(x+1.,y)*fx;let bottom=sample(x,y+1.)*(1.-fx)+sample(x+1.,y+1.)*fx;
    let cover=|q:f64,n:usize|(q*n as f64+0.5).clamp(0.,1.)*((1.-q)*n as f64+0.5).clamp(0.,1.);
    (top*(1.-fy)+bottom*fy)*cover(u,w)*cover(v,h)
}
/// Compute all bounds and work before allocating the output or rasterizing.
/// Source-over compositing is performed per sample for overlapping faces.
pub fn rasterize(source:&Image,mesh:&MaskMeshGeometry,region:MaskRegion)->Result<Image,String>{
    let source_pixels=(source.width as usize).checked_mul(source.height as usize).filter(|n|*n>0).ok_or("mesh mask raster: invalid source")?;
    let source_len=source_pixels.checked_mul(4).filter(|n|*n<=MAX_SOURCE_BYTES).ok_or("mesh mask raster: invalid source")?;
    if source.rgba.len()!=source_len{return Err("mesh mask raster: invalid source".into());}
    let [width,height]=region.dimensions();let (w,h)=(width as usize,height as usize);
    let pixels=w.checked_mul(h).filter(|n|*n<=MAX_PIXELS).ok_or("mesh mask raster: crop budget exceeded")?;
    if mesh.targets.len()!=mesh.uv.len()||mesh.targets.len()>65_535||mesh.triangles.len()>393_216||mesh.triangles.len()%3!=0{return Err("mesh mask raster: invalid geometry".into());}
    let mut points=Vec::new();points.try_reserve_exact(mesh.targets.len()).map_err(|_|"mesh mask raster: allocation failed")?;
    for (p,uv) in mesh.targets.iter().zip(&mesh.uv){let xy=region.scene_pixel([p.x,p.y])?;if xy.iter().any(|n|n.abs()>1e9)||!uv.x.is_finite()||!uv.y.is_finite()||uv.x.abs()>1e9||uv.y.abs()>1e9{return Err("mesh mask raster: invalid coordinate".into());}points.push(xy);}
    let mut faces=Vec::new();faces.try_reserve(mesh.triangles.len()/3).map_err(|_|"mesh mask raster: allocation failed")?;let mut work=0usize;
    for indices in mesh.triangles.chunks_exact(3){
        if indices.iter().any(|i|*i>=points.len()){return Err("mesh mask raster: invalid index".into());}
        let mut p=[points[indices[0]],points[indices[1]],points[indices[2]]];let mut uv=[indices[0],indices[1],indices[2]].map(|i|[mesh.uv[i].x,mesh.uv[i].y]);let mut area=edge(p[0],p[1],p[2]);
        if !area.is_finite(){return Err("mesh mask raster: invalid triangle".into());}if area==0.{continue;}if area<0.{p.swap(1,2);uv.swap(1,2);area=-area;}
        let left=p.iter().map(|p|p[0]).fold(f64::INFINITY,f64::min).floor().clamp(0.,w as f64) as usize;
        let top=p.iter().map(|p|p[1]).fold(f64::INFINITY,f64::min).floor().clamp(0.,h as f64) as usize;
        let right=p.iter().map(|p|p[0]).fold(f64::NEG_INFINITY,f64::max).ceil().clamp(0.,w as f64) as usize;
        let bottom=p.iter().map(|p|p[1]).fold(f64::NEG_INFINITY,f64::max).ceil().clamp(0.,h as f64) as usize;
        if right<=left||bottom<=top{continue;}
        let cost=(right-left).checked_mul(bottom-top).and_then(|n|n.checked_mul(4)).ok_or("mesh mask raster: work budget exceeded")?;
        work=work.checked_add(cost).filter(|n|*n<=MAX_WORK).ok_or("mesh mask raster: work budget exceeded")?;
        faces.push(Face{p,uv,bounds:[left,top,right,bottom],area});
    }
    let mut samples=Vec::<[f32;4]>::new();samples.try_reserve_exact(pixels).map_err(|_|"mesh mask raster: allocation failed")?;samples.resize(pixels,[0.;4]);
    for face in faces {
        let [left,top,right,bottom]=face.bounds;let [a,b,c]=face.p;
        for y in top..bottom{for x in left..right{for (i,(dx,dy)) in [(0.25,0.25),(0.75,0.25),(0.25,0.75),(0.75,0.75)].into_iter().enumerate(){
            let p=[x as f64+dx,y as f64+dy];let e=[edge(b,c,p),edge(c,a,p),edge(a,b,p)];let include=[top_left(b,c),top_left(c,a),top_left(a,b)];
            if !(0..3).all(|i|e[i]>0.||(e[i]==0.&&include[i])){continue;}
            let weights=e.map(|v|v/face.area);let u=(0..3).map(|i|weights[i]*face.uv[i][0]).sum();let v=(0..3).map(|i|weights[i]*face.uv[i][1]).sum();
            let value=alpha(source,u,v) as f32;let old=&mut samples[y*w+x][i];*old=value+*old*(1.-value);
        }}}
    }
    let len=pixels.checked_mul(4).ok_or("mesh mask raster: crop budget exceeded")?;let mut rgba=Vec::new();rgba.try_reserve_exact(len).map_err(|_|"mesh mask raster: allocation failed")?;
    for sample in samples{let a=(sample.iter().map(|v|*v as f64).sum::<f64>()*0.25*255.).round().clamp(0.,255.) as u8;rgba.extend_from_slice(&[a,a,a,a]);}
    Ok(Image{width,height,rgba})
}

/// Prepare one self-contained CPU candidate from one immutable project/frame.
/// This intentionally does not cache or publish; callers cannot use it as
/// evidence of transaction safety or WebView/GPU antialiasing parity.
pub fn prepare_candidate(inspection:&crate::project_inspect::Inspection,frame:&rig_core::Frame,shape_index:usize,region:MaskRegion,feather:f64)->Result<Image,String>{
    if !feather.is_finite()||!(0.0..=32.0).contains(&feather){return Err("mesh mask raster: invalid feather".into());}
    let pad=(3.*feather).ceil() as u32;let padded=region.padded(pad)?;let [width,height]=padded.dimensions();
    crate::mask_blur::estimated_work(width,height,feather)?;
    if (width as usize).checked_mul(height as usize).is_none_or(|n|n>MAX_PIXELS){return Err("mesh mask raster: crop budget exceeded".into());}
    let shape=inspection.raw()["objects"].as_array().and_then(|o|o.get(shape_index)).ok_or("mesh mask raster: missing shape")?;
    let geometry=crate::mask_mesh_geometry::prepare(inspection,frame,shape_index)?;
    let source=crate::static_masks::rasterize_mesh_mask_surface(shape)?;
    let raw=rasterize(&source,&geometry,padded)?;let blurred=crate::mask_blur::gaussian_alpha(&raw,feather)?;
    let [w,h]=region.dimensions();if pad==0{Ok(blurred)}else{crate::mask_blur::crop(&blurred,pad,pad,w,h)}
}

#[cfg(test)] mod tests {
 use super::*;use rig_core::Vec2;
 fn quad()->MaskMeshGeometry{MaskMeshGeometry{targets:vec![Vec2{x:10.,y:4.},Vec2{x:50.,y:4.},Vec2{x:50.,y:36.},Vec2{x:10.,y:36.}],uv:vec![Vec2{x:0.,y:0.},Vec2{x:1.,y:0.},Vec2{x:1.,y:1.},Vec2{x:0.,y:1.}],triangles:vec![0,1,2,0,2,3]}}
 #[test] fn crop_raster_matches_browser_interior_and_hole_samples(){
    let shape=serde_json::json!({"width":40,"height":32,"artMesh":{},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":32},{"kind":"rect","x":10,"y":8,"width":10,"height":10}]}});let source=crate::static_masks::rasterize_mesh_mask_surface(&shape).unwrap();let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let result=rasterize(&source,&quad(),region).unwrap();let a=|x:usize,y:usize|result.rgba[(y*80+x)*4+3];assert_eq!([a(15,8),a(24,16),a(45,8),a(55,8)],[255,0,255,0]);assert_eq!(a(12,6),255);assert_eq!(a(33,20),255);
    let crop=MaskRegion::new([10.,4.],[2.,2.],[80,64]).unwrap();let zoom=rasterize(&source,&quad(),crop).unwrap();assert_eq!(zoom.rgba[(24*80+28)*4+3],0);assert_eq!(zoom.rgba[(8*80+10)*4+3],255);
 }
 #[test] fn rejects_invalid_data_and_work_without_mutating_inputs(){
    let source=Image{width:1,height:1,rgba:vec![255;4]};let mut mesh=quad();let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();mesh.triangles[0]=99;assert!(rasterize(&source,&mesh,region).is_err());mesh=quad();mesh.uv[0].x=f64::NAN;assert!(rasterize(&source,&mesh,region).is_err());mesh=quad();mesh.targets[0].x=f64::INFINITY;assert!(rasterize(&source,&mesh,region).is_err());assert!(rasterize(&Image{width:1,height:1,rgba:vec![]},&quad(),region).is_err());
    let huge=MaskRegion::new([0.,0.],[1.,1.],[4096,4096]).unwrap();assert!(rasterize(&source,&quad(),huge).is_err());let mut many=quad();many.triangles=vec![0,1,2].into_iter().cycle().take(3*10000).collect();let big=MaskRegion::new([10.,4.],[100.,100.],[1000,1000]).unwrap();assert!(rasterize(&source,&many,big).is_err());assert_eq!(source.rgba,vec![255;4]);
 }
 #[test] fn cpu_candidate_uses_one_frame_and_padded_blur_without_mutation(){
    let shape=serde_json::json!({"id":"shape","kind":"shape","width":40,"height":32,"pivot":{"x":0,"y":0},"base":{"x":10,"y":4,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1},"script":"","artMesh":{"schema":1,"nextId":4,"vertices":[{"id":"v0","rest":{"x":0,"y":0},"uv":{"x":0,"y":0}},{"id":"v1","rest":{"x":40,"y":0},"uv":{"x":1,"y":0}},{"id":"v2","rest":{"x":40,"y":32},"uv":{"x":1,"y":1}},{"id":"v3","rest":{"x":0,"y":32},"uv":{"x":0,"y":1}}],"triangles":[["v0","v1","v2"],["v0","v2","v3"]]},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":32},{"kind":"rect","x":10,"y":8,"width":10,"height":10}]}});let raw=serde_json::json!({"objects":[shape]});let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let mut frame=rig_core::Frame::default();frame.objects.insert("shape".into(),Default::default());let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let before=prepare_candidate(&data,&frame,0,region,0.).unwrap();frame.objects.get_mut("shape").unwrap().insert("x".into(),5.);let after=prepare_candidate(&data,&frame,0,region,0.).unwrap();let soft=prepare_candidate(&data,&frame,0,region,2.).unwrap();let a=|im:&Image,x:usize|im.rgba[(16*80+x)*4+3];assert_eq!([a(&before,22),a(&before,32)],[0,255]);assert_eq!([a(&after,22),a(&after,32)],[255,0]);assert!(a(&soft,25)>0&&a(&soft,25)<255);assert_eq!(data.raw(),&raw);assert!(prepare_candidate(&data,&frame,0,region,-1.).is_err());assert!(prepare_candidate(&data,&frame,0,region,f64::NAN).is_err());assert!(prepare_candidate(&data,&frame,1,region,0.).is_err());
 }
 #[test] fn bilinear_sampling_and_transparent_border_follow_shader_contract(){
    let source=Image{width:2,height:2,rgba:vec![0,0,0,0,255,255,255,255,0,0,0,0,255,255,255,255]};assert_eq!(alpha(&source,0.25,0.5),0.);assert_eq!(alpha(&source,0.75,0.5),1.);assert!((alpha(&source,0.5,0.5)-0.5).abs()<1e-12);assert!((alpha(&source,1.,0.5)-0.5).abs()<1e-12);assert_eq!(alpha(&source,1.25,0.5),0.);
 }
 #[test] fn shared_edges_winding_and_empty_geometry_are_stable(){
    let source=Image{width:40,height:32,rgba:vec![255;40*32*4]};let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let mesh=quad();let baseline=rasterize(&source,&mesh,region).unwrap();for (x,y) in [(15,8),(20,12),(30,20),(40,28)]{assert_eq!(baseline.rgba[(y*80+x)*4+3],255);}
    let mut reverse=quad();for face in reverse.triangles.chunks_exact_mut(3){face.swap(1,2);}assert_eq!(rasterize(&source,&reverse,region).unwrap().rgba,baseline.rgba);reverse.triangles.clear();assert!(rasterize(&source,&reverse,region).unwrap().rgba.iter().all(|a|*a==0));
 }
 #[test] fn overlapping_faces_blend_per_sample_and_degenerate_faces_do_not_draw(){
    let source=Image{width:40,height:32,rgba:vec![128;40*32*4]};let mut mesh=quad();mesh.triangles.extend([0,1,2]);mesh.triangles.extend([0,0,0]);let region=MaskRegion::new([0.,0.],[1.,1.],[80,48]).unwrap();let image=rasterize(&source,&mesh,region).unwrap();let alpha=|x:usize,y:usize|image.rgba[(y*80+x)*4+3];assert!((alpha(40,10) as i32-192).abs()<=1);assert!((alpha(15,30) as i32-128).abs()<=1);assert_eq!(alpha(5,5),0);
 }
}
