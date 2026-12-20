//! A narrow static stress-fixture experiment, not a project loader or viewport.
use rig_core::{mesh::{MeshInput,MeshOffsets},mesh_scene::NativeMeshScene,Vec2};
use serde_json::Value;
use std::{collections::HashMap,ffi::{c_char,c_float,c_int,c_void,CStr},path::Path,ptr::NonNull,time::Instant};

#[repr(C)] #[derive(Clone,Copy)]
struct Vertex{x:f32,y:f32,r:f32,g:f32,b:f32,a:f32,u:f32,v:f32}
#[repr(C)] struct Draw{first:u32,count:u32,texture:*mut c_void,mask:*mut c_void,invert:u32,strength:f32,feather:f32}
unsafe extern "C" {
 fn native_gpu_create(count:u32,width:u32,height:u32,texels:*const u8,tw:u32,th:u32,name:*mut c_char,name_size:usize)->*mut c_void;
 fn native_gpu_texture_create(ctx:*mut c_void,pixels:*const u8,length:usize,w:u32,h:u32)->*mut c_void;
 fn native_gpu_resize(ctx:*mut c_void,width:u32,height:u32)->c_int;
 fn native_gpu_texture_destroy(t:*mut c_void);
 fn native_gpu_frame_layers(ctx:*mut c_void,v:*const c_float,count:u32,draws:*const Draw,draw_count:usize,out:*mut u8)->c_int;
 fn native_gpu_destroy(ctx:*mut c_void);
}
struct Context{raw:NonNull<c_void>,textures:Vec<NonNull<c_void>>}
impl Drop for Context{fn drop(&mut self){unsafe{for t in self.textures.drain(..){native_gpu_texture_destroy(t.as_ptr());}native_gpu_destroy(self.raw.as_ptr());}}}
struct Placement{x:f64,y:f64,width:f64,height:f64,pivot_x:f64,pivot_y:f64,a:f64,b:f64,c:f64,d:f64,opacity:f64}
fn number(v:&Value,key:&str)->Result<f64,String>{v.get(key).and_then(Value::as_f64).filter(|n|n.is_finite()).ok_or_else(||format!("missing or invalid {key}"))}
fn take_u32(bytes:&[u8],p:&mut usize)->Result<u32,String>{let end=p.checked_add(4).ok_or("overflow")?;let n=u32::from_le_bytes(bytes.get(*p..end).ok_or("truncated texture data")?.try_into().unwrap());*p=end;Ok(n)}
fn take_bytes<'a>(bytes:&'a [u8],p:&mut usize,n:usize)->Result<&'a [u8],String>{let end=p.checked_add(n).ok_or("overflow")?;let result=bytes.get(*p..end).ok_or("truncated texture data")?;*p=end;Ok(result)}
fn textures<'a>(bytes:&'a [u8],expected:&[(String,String)])->Result<Vec<(u32,u32,&'a [u8])>,String>{
 if bytes.get(..4)!=Some(b"YTX2"){return Err("invalid texture header".into());}let mut pos=4;
 if take_u32(bytes,&mut pos)? as usize!=expected.len(){return Err("texture count mismatch".into());}
 let mut textures=Vec::with_capacity(expected.len());
 for (id,source) in expected{
  let id_len=take_u32(bytes,&mut pos)? as usize;if take_bytes(bytes,&mut pos,id_len)?!=id.as_bytes(){return Err("texture object mismatch".into());}
  let source_len=take_u32(bytes,&mut pos)? as usize;if take_bytes(bytes,&mut pos,source_len)?!=source.as_bytes(){return Err("texture source mismatch; regenerate texture data".into());}
  let w=take_u32(bytes,&mut pos)?;let h=take_u32(bytes,&mut pos)?;if w==0||h==0||w>2048||h>2048{return Err("unsupported fixture texture".into());}
  let n=(w as usize).checked_mul(h as usize).and_then(|v|v.checked_mul(4)).ok_or("overflow")?;textures.push((w,h,take_bytes(bytes,&mut pos,n)?));
 }if pos!=bytes.len(){return Err("trailing texture data".into());}Ok(textures)
}
fn env_u32(key:&str,default:u32)->Result<u32,String>{
 match std::env::var(key){Ok(s)=>s.parse::<u32>().map_err(|_|format!("invalid {key}")),Err(std::env::VarError::NotPresent)=>Ok(default),Err(_)=>Err(format!("invalid {key}"))}
}
fn run()->Result<(),String>{
 let total_start=Instant::now();
 let path=std::env::args().nth(1).unwrap_or_else(||"benchmarks/mesh-stress-100x100.yappy.json".into());
 let texture_path=std::env::args().nth(2).unwrap_or_else(||".cache/native-gpu-probe/stress-textures.bin".into());
 let project:Value=serde_json::from_slice(&std::fs::read(&path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 let canvas=&project["canvas"];let canvas_w=number(canvas,"width")?;let canvas_h=number(canvas,"height")?;if canvas_w<=0.||canvas_h<=0.{return Err("invalid canvas".into());}
 let objects=project["objects"].as_array().ok_or("objects missing")?;if objects.is_empty(){return Err("fixture has no objects".into());}
 let mut input=Vec::with_capacity(objects.len());let mut placements=Vec::with_capacity(objects.len());let mut texture_sources=Vec::with_capacity(objects.len());let mut base=HashMap::new();
 for object in objects {
  // This is intentionally not a general loader: no hierarchy, masks, runtime
  // scripts/states, dynamic transforms, clips, lighting, or non-sprite types.
  if object["kind"]!="sprite"||object["enabled"]!=true||!object["parentId"].is_null()||!object["mask"].is_null(){return Err("unsupported fixture object".into());}
  let id=object["id"].as_str().filter(|id|!id.is_empty()).ok_or("invalid id")?.to_owned();let b=&object["base"];
  let opacity=number(b,"opacity")?;if !(0.0..=1.0).contains(&opacity)||number(b,"visible")?!=1.||number(b,"layer")?!=0.{return Err("unsupported fixture opacity, visibility or layer".into());}
  let angle=number(b,"rotation")?.to_radians();let sx=number(b,"sizeX")?;let sy=number(b,"sizeY")?;
  let kx=number(b,"skewX")?.to_radians().tan();let ky=number(b,"skewY")?.to_radians().tan();let (sin,cos)=angle.sin_cos();
  let (a,b0,c,d)=(cos*sx,sin*sx,-sin*sy,cos*sy);
  let p=Placement{x:number(b,"x")?,y:number(b,"y")?,width:number(object,"width")?,height:number(object,"height")?,pivot_x:number(&object["pivot"],"x")?,pivot_y:number(&object["pivot"],"y")?,a:a+c*ky,b:b0+d*ky,c:a*kx+c,d:b0*kx+d,opacity};
  if [p.a,p.b,p.c,p.d].iter().any(|v|!v.is_finite()){return Err("unsupported fixture transform".into());}
  let mesh:MeshInput=serde_json::from_value(object["artMesh"].clone()).map_err(|e|e.to_string())?;
  let offsets:MeshOffsets=serde_json::from_value(object["artPose"].clone()).map_err(|e|e.to_string())?;
  let image=object["image"].as_str().ok_or("missing image")?.to_owned();texture_sources.push((id.clone(),image));
  base.insert(id.clone(),offsets);input.push((id,mesh));placements.push(p);
 }
 let scene=NativeMeshScene::new([3;16],1,&input)?;
 let raw=std::fs::read(Path::new(&texture_path)).map_err(|e|e.to_string())?;let images=textures(&raw,&texture_sources)?;
 let mut size=env_u32("NATIVE_GPU_SCENE_SIZE",128)?;if size==0||size>2048{return Err("probe size must be 1..2048".into());}
 let resize=env_u32("NATIVE_GPU_SCENE_RESIZE_SIZE",0)?;if resize>2048{return Err("probe resize size must be 0..2048".into());}
 let capacity=scene.manifest().iter().try_fold(0usize,|a,m|a.checked_add(m.triangles.len()).ok_or("vertex count overflow"))?;
 let cap=u32::try_from(capacity).map_err(|_|"too many vertices for probe")?;if cap==0{return Err("empty fixture geometry".into());}
 let load_and_prepare=total_start.elapsed();let mut name=[0 as c_char;512];let white=[255u8;4];let start=Instant::now();
 let rawctx=unsafe{native_gpu_create(cap,size,size,white.as_ptr(),1,1,name.as_mut_ptr(),name.len())};
 let mut ctx=Context{raw:NonNull::new(rawctx).ok_or("native GPU unavailable")?,textures:Vec::new()};
 for (w,h,pixels) in images{let t=unsafe{native_gpu_texture_create(ctx.raw.as_ptr(),pixels.as_ptr(),pixels.len(),w,h)};ctx.textures.push(NonNull::new(t).ok_or("cannot create texture")?);}
 let setup=start.elapsed();let adapter=unsafe{CStr::from_ptr(name.as_ptr())}.to_string_lossy();
 let mut live=HashMap::new();let mut first=Vec::new();
 let frame_count=env_u32("NATIVE_GPU_SCENE_FRAMES",3)?;if frame_count==0||frame_count>1000{return Err("probe frames must be 1..1000".into());}if resize!=0&&frame_count<4{return Err("resize requires at least 4 frames".into());}
 // The first three frames always read back for correctness checks; the final
 // frame also reads back after any no-readback submissions to exercise reuse.
 let no_readback=match std::env::var("NATIVE_GPU_SCENE_SKIP_INTERMEDIATE_READBACK"){Ok(v) if v=="1"=>true,Ok(v) if v=="0"=>false,Err(std::env::VarError::NotPresent)=>false,_=>return Err("NATIVE_GPU_SCENE_SKIP_INTERMEDIATE_READBACK must be 0 or 1".into())};
 let mut resize_time=std::time::Duration::ZERO;let mut live_build=std::time::Duration::ZERO;let mut evaluate=std::time::Duration::ZERO;let mut gpu_readback=std::time::Duration::ZERO;let mut gpu_no_readback=std::time::Duration::ZERO;let mut readbacks=0u32;let mut no_readbacks=0u32;
 for seq in 1..=frame_count{
  if seq==4&&resize!=0{let t=Instant::now();if unsafe{native_gpu_resize(ctx.raw.as_ptr(),resize,resize)}==0{return Err("GPU resize failed".into());}size=resize;resize_time=t.elapsed();}
  let pose_start=Instant::now();live.clear();
  if seq%3==0{for (id,mesh) in &input{let mut offsets=MeshOffsets::new();for (i,v) in mesh.vertices.iter().enumerate(){offsets.insert(v.id.clone(),Vec2{x:(i as f64%10.-4.5)*0.6,y:((i/10) as f64-4.5)*0.4});}live.insert(id.clone(),offsets);}}
  else if seq%3==2{for (id,_) in &input{let mut offsets=MeshOffsets::new();offsets.insert("v0".into(),Vec2{x:12.,y:7.});live.insert(id.clone(),offsets);}}
  live_build+=pose_start.elapsed();let begin=Instant::now();let frame=scene.evaluate(seq as u64,&base,&live)?;let mut vertices=Vec::with_capacity(capacity);let mut draws=Vec::with_capacity(frame.meshes.len());
  for (i,m) in frame.meshes.iter().enumerate(){let p=&placements[i];let first=u32::try_from(vertices.len()).map_err(|_|"vertex overflow")?;
   for &index in m.triangles{let point=m.targets.get(index).ok_or("invalid index")?;let uv=m.uv.get(index).ok_or("invalid UV")?;let lx=point.x-p.width*p.pivot_x;let ly=point.y-p.height*p.pivot_y;
    let x=(p.a*lx+p.c*ly+p.x)/canvas_w*2.-1.;let y=1.-(p.b*lx+p.d*ly+p.y)/canvas_h*2.;
    let vals=[x as f32,y as f32,uv.x as f32,uv.y as f32];if vals.iter().any(|v|!v.is_finite()){return Err("vertex outside GPU numeric range".into());}
    vertices.push(Vertex{x:vals[0],y:vals[1],r:1.,g:1.,b:1.,a:p.opacity as f32,u:vals[2],v:vals[3]});
   }
   draws.push(Draw{first,count:u32::try_from(m.triangles.len()).map_err(|_|"draw overflow")?,texture:ctx.textures[i].as_ptr(),mask:std::ptr::null_mut(),invert:0,strength:1.,feather:0.});
  }
  evaluate+=begin.elapsed();let readback=!no_readback||seq<=3||seq==frame_count||(seq<=6&&resize!=0);
  let mut pixels=if readback{vec![0u8;size as usize*size as usize*4]}else{Vec::new()};let start=Instant::now();
  let out=if readback{pixels.as_mut_ptr()}else{std::ptr::null_mut()};
  let ok=unsafe{native_gpu_frame_layers(ctx.raw.as_ptr(),vertices.as_ptr().cast(),cap,draws.as_ptr(),draws.len(),out)};
  if readback{gpu_readback+=start.elapsed();readbacks+=1;}else{gpu_no_readback+=start.elapsed();no_readbacks+=1;}if ok==0{return Err("GPU draw failed".into());}
  if readback&&seq>3&&seq%3==1&&pixels.len()==first.len()&&pixels!=first{return Err("rest frame changed after prior submissions".into());}
  if resize!=0&&seq>=4&&seq<=6 {
   let key=match seq{4=>"NATIVE_GPU_SCENE_RESIZED_OUTPUT",5=>"NATIVE_GPU_SCENE_RESIZED_MOVED_OUTPUT",_=>"NATIVE_GPU_SCENE_RESIZED_FULL_OUTPUT"};
   if let Ok(p)=std::env::var(key){std::fs::write(p,&pixels).map_err(|e|e.to_string())?;}
  }
  if seq==1 {if let Ok(p)=std::env::var("NATIVE_GPU_SCENE_OUTPUT"){std::fs::write(p,&pixels).map_err(|e|e.to_string())?;}first=pixels;}
  else if seq==2 {if pixels==first{return Err("changed vertex did not alter image".into());}if let Ok(p)=std::env::var("NATIVE_GPU_SCENE_MOVED_OUTPUT"){std::fs::write(p,&pixels).map_err(|e|e.to_string())?;}}
  else if seq==3 {if pixels==first{return Err("changed mesh pose did not alter image".into());}if let Ok(p)=std::env::var("NATIVE_GPU_SCENE_FULL_OUTPUT"){std::fs::write(p,&pixels).map_err(|e|e.to_string())?;}}
 }
 let teardown=Instant::now();drop(ctx);let teardown=teardown.elapsed();
 println!("NATIVE_FIXTURE_SCENE adapter={adapter} objects={} expanded_vertices={} final_target={}x{} frames={} load_validate_ms={:.3} setup_texture_queue_ms={:.3} resize_ms={:.3} live_offset_build_ms={:.3} evaluate_pack_ms={:.3} readbacks={} submit_wait_readback_ms={:.3} no_readbacks={} submit_wait_no_readback_ms={:.3} teardown_ms={:.3} total_ms={:.3} (rest, synthetic v0 and all-vertex movement; excludes separate PNG conversion; not app FPS)",input.len(),capacity,size,size,frame_count,load_and_prepare.as_secs_f64()*1000.,setup.as_secs_f64()*1000.,resize_time.as_secs_f64()*1000.,live_build.as_secs_f64()*1000.,evaluate.as_secs_f64()*1000.,readbacks,gpu_readback.as_secs_f64()*1000.,no_readbacks,gpu_no_readback.as_secs_f64()*1000.,teardown.as_secs_f64()*1000.,total_start.elapsed().as_secs_f64()*1000.);
 Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("native scene probe: {e}");std::process::exit(2);}}

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn texture_wire_checks_lengths_and_identity(){
  let expected=vec![("one".to_string(),"image".to_string())];let mut data=b"YTX2".to_vec();data.extend(1u32.to_le_bytes());
  data.extend(3u32.to_le_bytes());data.extend(b"one");data.extend(5u32.to_le_bytes());data.extend(b"image");
  data.extend(1u32.to_le_bytes());data.extend(1u32.to_le_bytes());data.extend([1,2,3,4]);
  let result=textures(&data,&expected).unwrap();assert_eq!(result[0],(1,1,&[1,2,3,4][..]));
  assert!(textures(&data,&[]).is_err());assert!(textures(&data[..data.len()-1],&expected).is_err());
  assert!(textures(&data,&[("other".into(),"image".into())]).is_err());assert!(textures(&data,&[("one".into(),"changed".into())]).is_err());
  let mut extra=data.clone();extra.push(0);assert!(textures(&extra,&expected).is_err());
  let mut bad=data.clone();let w=data.len()-12;bad[w..w+4].copy_from_slice(&0u32.to_le_bytes());assert!(textures(&bad,&expected).is_err());
  bad[w..w+4].copy_from_slice(&2049u32.to_le_bytes());assert!(textures(&bad,&expected).is_err());assert!(textures(b"bad",&expected).is_err());
 }
}
