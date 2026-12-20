//! Standalone Rust scene data + native wgpu offscreen correctness probe.
//! Experimental: not an app renderer and not connected to WebView or OBS.
use std::ffi::{c_char,c_float,c_int,c_void,CStr};
use std::ptr::NonNull;
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {x:f32,y:f32,r:f32,g:f32,b:f32,a:f32,u:f32,v:f32}
unsafe extern "C" {
fn native_gpu_create(count:u32,width:u32,height:u32,texels:*const u8,tw:u32,th:u32,name:*mut c_char,name_size:usize)->*mut c_void;
fn native_gpu_texture_create(context:*mut c_void,pixels:*const u8,length:usize,width:u32,height:u32)->*mut c_void;
fn native_gpu_texture_destroy(texture:*mut c_void);
fn native_gpu_texture_update(context:*mut c_void,texture:*mut c_void,pixels:*const u8,length:usize,width:u32,height:u32)->c_int;
fn native_gpu_frame_layers(context:*mut c_void,vertices:*const c_float,count:u32,draws:*const Draw,draw_count:usize,out:*mut u8)->c_int;
fn native_gpu_resize(context:*mut c_void,width:u32,height:u32)->c_int;
fn native_gpu_update_texture(context:*mut c_void,texels:*const u8,length:usize,width:u32,height:u32)->c_int;
fn native_gpu_frame(context:*mut c_void,vertices:*const c_float,count:u32,out:*mut u8)->c_int;
fn native_gpu_destroy(context:*mut c_void);
fn native_gpu_render(vertices:*const c_float,count:u32,frames:u32,out:*mut u8,width:u32,height:u32,texels:*const u8,tex_width:u32,tex_height:u32,name:*mut c_char,name_size:usize)->c_int;}
#[repr(C)]
struct Draw {first:u32,count:u32,texture:*mut c_void,mask:*mut c_void,invert:u32,strength:f32,feather:f32}
// Owns one experimental offscreen device; do not send it across threads.
struct Context { raw:NonNull<c_void>, capacity:usize, width:u32, height:u32, textures:Vec<NonNull<c_void>>, _single_thread:std::marker::PhantomData<std::rc::Rc<()>> }
impl Context {
 fn new(capacity:usize)->Option<Self>{Self::with_texture(capacity,&[255u8;4],1,1)}
 fn with_texture(capacity:usize,tex:&[u8],width:u32,height:u32)->Option<Self>{
  let bytes=(width as usize).checked_mul(height as usize)?.checked_mul(4)?;
  if tex.len()!=bytes{return None;}
  let capacity_u32=u32::try_from(capacity).ok()?;let mut name=[0 as c_char;512];
  let raw=unsafe{native_gpu_create(capacity_u32,64,64,tex.as_ptr(),width,height,name.as_mut_ptr(),name.len())};
  Some(Self{raw:NonNull::new(raw)?,capacity,width:64,height:64,textures:Vec::new(),_single_thread:std::marker::PhantomData})
 }
 fn add_texture(&mut self,tex:&[u8],width:u32,height:u32)->Option<usize>{
  let t=unsafe{native_gpu_texture_create(self.raw.as_ptr(),tex.as_ptr(),tex.len(),width,height)};
  let t=NonNull::new(t)?;let index=self.textures.len();self.textures.push(t);Some(index)
 }
 fn update_texture(&mut self,index:usize,tex:&[u8],width:u32,height:u32)->bool {
  let Some(t)=self.textures.get(index) else{return false;};
  unsafe{native_gpu_texture_update(self.raw.as_ptr(),t.as_ptr(),tex.as_ptr(),tex.len(),width,height)!=0}
 }
 fn layers(&mut self,vertices:&[Vertex],layers:&[(u32,u32,usize)],out:&mut [u8])->bool {
  if vertices.is_empty()||vertices.len()>self.capacity||vertices.len()%3!=0||out.len()!=self.width as usize*self.height as usize*4||layers.is_empty(){return false;}
  let mut draws=Vec::with_capacity(layers.len());
  for &(first,count,index) in layers {let Some(texture)=self.textures.get(index) else{return false;};draws.push(Draw{first,count,texture:texture.as_ptr(),mask:std::ptr::null_mut(),invert:0,strength:1.0,feather:0.0});}
  unsafe{native_gpu_frame_layers(self.raw.as_ptr(),vertices.as_ptr().cast(),vertices.len() as u32,draws.as_ptr(),draws.len(),out.as_mut_ptr())!=0}
 }
 fn resize(&mut self,width:u32,height:u32)->bool {
  if unsafe{native_gpu_resize(self.raw.as_ptr(),width,height)}==0{return false;}
  self.width=width;self.height=height;true
 }
 fn texture(&mut self,tex:&[u8],width:u32,height:u32)->bool {
  unsafe{native_gpu_update_texture(self.raw.as_ptr(),tex.as_ptr(),tex.len(),width,height)!=0}
 }
 fn frame(&mut self,vertices:&[Vertex],out:Option<&mut [u8]>)->bool {
  if vertices.is_empty()||vertices.len()>self.capacity||vertices.len()%3!=0{return false;}
  let out_ptr=match out {Some(bytes) if bytes.len()==self.width as usize*self.height as usize*4=>bytes.as_mut_ptr(),Some(_)=>return false,None=>std::ptr::null_mut()};
  unsafe{native_gpu_frame(self.raw.as_ptr(),vertices.as_ptr().cast(),vertices.len() as u32,out_ptr)!=0}
 }
}
impl Drop for Context {fn drop(&mut self){unsafe{for t in self.textures.drain(..){native_gpu_texture_destroy(t.as_ptr());}native_gpu_destroy(self.raw.as_ptr());}}}
fn quad(left:f32,right:f32,color:[f32;4])->[Vertex;6]{
 let v=|x,y|Vertex{x,y,r:color[0],g:color[1],b:color[2],a:color[3],u:0.5,v:0.5};
 [v(left,-0.5),v(right,-0.5),v(right,0.5),v(left,-0.5),v(right,0.5),v(left,0.5)]
}
/// Synthetic model only: 100 independently generated 10×10 point grids.
/// Triangles are expanded here to keep the first probe free of index buffers.
fn stress_meshes(shift:f32)->Vec<Vertex>{
 let mut out=Vec::with_capacity(100*9*9*6);
 for row in 0..10 {for col in 0..10 {
  let color=[col as f32/9.0,row as f32/9.0,0.25,1.0];
  let point=|x:usize,y:usize|Vertex{x:-1.0+col as f32*0.2+0.02+x as f32*(0.16/9.0)+shift,y:1.0-row as f32*0.2-0.02-y as f32*(0.16/9.0),r:color[0],g:color[1],b:color[2],a:color[3],u:0.5,v:0.5};
  for y in 0..9 {for x in 0..9 {let a=point(x,y);let b=point(x+1,y);let c=point(x+1,y+1);let d=point(x,y+1);out.extend([a,b,c,a,c,d]);}}
 }}out
}
fn close(pixel:&[u8],expected:[u8;4]){for (a,b) in pixel.iter().zip(expected){assert!((*a as i32-b as i32).abs()<=2,"pixel {pixel:?} != {expected:?}");}}
fn render_frames(vertices:&[Vertex],count:usize,texture:&[u8],tw:u32,th:u32)->(Vec<u8>,String){
 assert_eq!(texture.len(),tw as usize*th as usize*4);
 assert!(count>0 && vertices.len()%count==0);
 let frames=u32::try_from(vertices.len()/count).unwrap();let count=u32::try_from(count).unwrap();
 let mut pixels=vec![0u8;64*64*4];let mut name=[0 as c_char;512];
 let result=unsafe{native_gpu_render(vertices.as_ptr().cast(),count,frames,pixels.as_mut_ptr(),64,64,texture.as_ptr(),tw,th,name.as_mut_ptr(),name.len())};
 if result==0 {eprintln!("native wgpu adapter/render unavailable; no app fallback was changed");std::process::exit(2);}
 (pixels,unsafe{CStr::from_ptr(name.as_ptr())}.to_string_lossy().into_owned())
}
fn render_texture(vertices:&[Vertex],texture:&[u8],tw:u32,th:u32)->(Vec<u8>,String){render_frames(vertices,vertices.len(),texture,tw,th)}
fn render(vertices:&[Vertex])->(Vec<u8>,String){render_texture(vertices,&[255,255,255,255],1,1)}
fn pixel(image:&[u8],x:usize,y:usize)->&[u8]{&image[(y*64+x)*4..(y*64+x+1)*4]}
fn main(){
 let red=quad(-0.75,0.25,[1.,0.,0.,0.5]);let blue=quad(-0.25,0.75,[0.,0.,1.,0.5]);
 let mut vertices=Vec::new();vertices.extend(red);vertices.extend(blue);let (pixels,adapter)=render(&vertices);
 close(pixel(&pixels,12,32),[128,0,0,128]);close(pixel(&pixels,32,32),[64,0,128,191]);close(pixel(&pixels,52,32),[0,0,128,128]);close(pixel(&pixels,0,0),[0,0,0,0]);
 vertices.clear();vertices.extend(blue);vertices.extend(red);let (reversed,_)=render(&vertices);close(pixel(&reversed,32,32),[128,0,64,191]);
 vertices.clear();vertices.extend(red);vertices.extend(quad(0.35,0.85,[0.,0.,1.,0.5]));let (moved,_)=render(&vertices);close(pixel(&moved,32,32),[128,0,0,128]);
 let mut output=[0xabu8;16];let mut name=[0 as c_char;8];let declined=unsafe{native_gpu_render(vertices.as_ptr().cast(),0,1,output.as_mut_ptr(),2,2,[255u8;4].as_ptr(),1,1,name.as_mut_ptr(),name.len())};assert_eq!(declined,0);assert_eq!(output,[0xab;16]);
 let declined=unsafe{native_gpu_render(vertices.as_ptr().cast(),vertices.len() as u32,0,output.as_mut_ptr(),2,2,[255u8;4].as_ptr(),1,1,name.as_mut_ptr(),name.len())};assert_eq!(declined,0);assert_eq!(output,[0xab;16]);
 // A 2x2 premultiplied texture exercises UV orientation, clamping and
 // filtering of transparent texels, rather than only a white texture.
 let tex=[255,0,0,255, 0,128,0,128, 0,0,255,255, 0,0,0,0];
 let v=|x,y,u,v|Vertex{x,y,r:1.0,g:1.0,b:1.0,a:1.0,u,v};
 let a=v(-1.0,1.0,0.0,0.0);let b=v(1.0,1.0,1.0,0.0);
 let c=v(1.0,-1.0,1.0,1.0);let d=v(-1.0,-1.0,0.0,1.0);
 let (textured,_)=render_texture(&[a,b,c,a,c,d],&tex,2,2);
 if let Ok(path)=std::env::var("NATIVE_GPU_TEXTURE_OUTPUT"){std::fs::write(path,&textured).expect("write RGBA output");}
 if let Ok(path)=std::env::var("NATIVE_GPU_ROTATED_OUTPUT"){
  // Match the transform and UVs in the corresponding browser test.
  let point=|x:f32,y:f32,u:f32,v:f32|{
   let px=0.91*x-0.26*y+12.3;let py=0.26*x+0.91*y+9.7;
   Vertex{x:px/32.0-1.0,y:1.0-py/32.0,r:1.0,g:1.0,b:1.0,a:0.75,u,v}
  };
  let a=point(0.0,0.0,-0.2,0.0);let b=point(32.0,0.0,1.15,0.0);
  let c=point(32.0,32.0,1.15,1.0);let d=point(0.0,32.0,-0.2,1.0);
  let (rotated,_)=render_texture(&[a,b,c,a,c,d],&tex,2,2);std::fs::write(path,rotated).expect("write rotated RGBA output");
 }
 close(pixel(&textured,8,8),[149,0,0,149]);
 close(pixel(&textured,55,8),[0,75,0,75]);
 close(pixel(&textured,8,55),[0,0,149,149]);
 close(pixel(&textured,55,55),[0,0,0,0]);
 close(pixel(&textured,32,32),[60,32,64,156]);
 // Texture changes persist across frame calls; rejected updates leave it intact.
 let mut texture_context=Context::with_texture(6,&tex,2,2).expect("textured context");
 let rect=[a,b,c,a,c,d];let mut updated=vec![0u8;64*64*4];
 assert!(texture_context.frame(&rect,Some(&mut updated)));assert_eq!(updated,textured);
 let new_tex=[0,0,255,255, 255,0,0,255, 0,128,0,128, 0,0,0,0];
 assert!(texture_context.texture(&new_tex,2,2));assert!(texture_context.frame(&rect,Some(&mut updated)));
 close(pixel(&updated,8,8),[0,0,149,149]);close(pixel(&updated,55,8),[149,0,0,149]);
 let prev=updated.clone();assert!(!texture_context.texture(&new_tex[..4],2,2));assert!(!texture_context.texture(&new_tex,1,4));
 assert!(texture_context.frame(&rect,Some(&mut updated)));assert_eq!(updated,prev);
 assert!(texture_context.texture(&tex,2,2));assert!(texture_context.frame(&rect,Some(&mut updated)));assert_eq!(updated,textured);
 let stress=stress_meshes(0.0);assert_eq!(stress.len(),100*9*9*6);let (model,_)=render(&stress);
 for row in 0..10 {for col in 0..10 {
  let x=(col as f32*6.4+3.2) as usize;let y=(row as f32*6.4+3.2) as usize;
  close(pixel(&model,x,y),[(col as f32*255.0/9.0).round() as u8,(row as f32*255.0/9.0).round() as u8,64,255]);
 }}
 let changed=stress_meshes(0.03);let (shifted,_)=render(&changed);assert_ne!(model,shifted,"moving vertices must update the rendered image");
 let mut frames=Vec::new();frames.extend_from_slice(&stress);frames.extend_from_slice(&changed);frames.extend_from_slice(&stress);frames.extend_from_slice(&changed);
 let (reused,_)=render_frames(&frames,stress.len(),&[255,255,255,255],1,1);
 assert_eq!(reused,shifted,"reused resources must show the final updated frame without stale pixels");
 frames.truncate(stress.len()*3);let (restored,_)=render_frames(&frames,stress.len(),&[255,255,255,255],1,1);assert_eq!(restored,model,"moving back must clear the prior frame");
 // Different retained textures in one ordered render pass.
 let mut layer_context=Context::new(12).expect("layer context");
 let red_tex=layer_context.add_texture(&[128,0,0,128],1,1).unwrap();
 let blue_tex=layer_context.add_texture(&[0,0,128,128],1,1).unwrap();
 let mut layer_vertices=Vec::new();layer_vertices.extend(quad(-0.75,0.25,[1.,1.,1.,1.]));layer_vertices.extend(quad(-0.25,0.75,[1.,1.,1.,1.]));
 let mut layer_pixels=vec![0u8;64*64*4];
 assert!(layer_context.layers(&layer_vertices,&[(0,6,red_tex),(6,6,blue_tex)],&mut layer_pixels));
 close(pixel(&layer_pixels,12,32),[128,0,0,128]);close(pixel(&layer_pixels,32,32),[64,0,128,191]);
 if let Ok(path)=std::env::var("NATIVE_GPU_LAYERS_OUTPUT"){std::fs::write(path,&layer_pixels).expect("write layers RGBA output");}
 assert!(layer_context.update_texture(red_tex,&[0,128,0,128],1,1));
 assert!(layer_context.layers(&layer_vertices,&[(0,6,red_tex),(6,6,blue_tex)],&mut layer_pixels));close(pixel(&layer_pixels,32,32),[0,64,128,191]);
 assert!(!layer_context.update_texture(red_tex,&[0;3],1,1));assert!(!layer_context.update_texture(999,&[0;4],1,1));
 assert!(layer_context.update_texture(red_tex,&[128,0,0,128],1,1));
 if let Ok(path)=std::env::var("NATIVE_GPU_ROTATED_LAYERS_OUTPUT"){
  let make=|tx:f32,ty:f32|{
   let v=|x:f32,y:f32|Vertex{x:(0.91*x-0.26*y+tx)/32.0-1.0,y:1.0-(0.26*x+0.91*y+ty)/32.0,r:1.,g:1.,b:1.,a:0.75,u:0.5,v:0.5};
   let a=v(0.,0.);let b=v(32.,0.);let c=v(32.,32.);let d=v(0.,32.);[a,b,c,a,c,d]
  };
  let mut rotated=Vec::new();rotated.extend(make(12.3,9.7));rotated.extend(make(20.3,14.7));
  assert!(layer_context.layers(&rotated,&[(0,6,red_tex),(6,6,blue_tex)],&mut layer_pixels));std::fs::write(path,&layer_pixels).expect("write rotated layers");
 }
 if let Ok(path)=std::env::var("NATIVE_GPU_COINCIDENT_LAYERS_OUTPUT"){
  let make=||{let v=|x:f32,y:f32|Vertex{x:(0.91*x-0.26*y+12.3)/32.0-1.0,y:1.0-(0.26*x+0.91*y+9.7)/32.0,r:1.,g:1.,b:1.,a:0.75,u:0.5,v:0.5};let a=v(0.,0.);let b=v(32.,0.);let c=v(32.,32.);let d=v(0.,32.);[a,b,c,a,c,d]};
  let mut rotated=Vec::new();rotated.extend(make());rotated.extend(make());
  assert!(layer_context.layers(&rotated,&[(0,6,red_tex),(6,6,blue_tex)],&mut layer_pixels));std::fs::write(path,&layer_pixels).expect("write coincident layers");
 }
 assert!(layer_context.layers(&layer_vertices,&[(6,6,blue_tex),(0,6,red_tex)],&mut layer_pixels));close(pixel(&layer_pixels,32,32),[128,0,64,191]);
 // Raster alpha masks are screen-aligned, not generated from application
 // masks; exercise destination-in and destination-out including fractional alpha.
 let mut mask=vec![0u8;64*64*4];for y in 0..64 {for x in 0..64 {mask[(y*64+x)*4+3]=if y<24 {0} else if (16..32).contains(&x) {128} else if (32..48).contains(&x) {255} else {0};}}
 let mask_index=layer_context.add_texture(&mask,64,64).expect("mask texture");
 let mut draw=Draw{first:0,count:6,texture:layer_context.textures[red_tex].as_ptr(),mask:layer_context.textures[mask_index].as_ptr(),invert:0,strength:1.0,feather:0.0};
 let render_mask=|ctx:&mut Context,draw:&Draw,out:&mut [u8]|unsafe{native_gpu_frame_layers(ctx.raw.as_ptr(),layer_vertices.as_ptr().cast(),12,draw,1,out.as_mut_ptr())};
 assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);
 close(pixel(&layer_pixels,24,20),[0,0,0,0]);close(pixel(&layer_pixels,12,32),[0,0,0,0]);close(pixel(&layer_pixels,24,32),[64,0,0,64]);close(pixel(&layer_pixels,36,32),[128,0,0,128]);
 if let Ok(path)=std::env::var("NATIVE_GPU_MASK_OUTPUT"){std::fs::write(path,&layer_pixels).expect("write mask output");}
 draw.invert=1;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);
 close(pixel(&layer_pixels,24,20),[128,0,0,128]);close(pixel(&layer_pixels,12,32),[128,0,0,128]);close(pixel(&layer_pixels,24,32),[64,0,0,64]);close(pixel(&layer_pixels,36,32),[0,0,0,0]);
 if let Ok(path)=std::env::var("NATIVE_GPU_MASK_INVERSE_OUTPUT"){std::fs::write(path,&layer_pixels).expect("write inverse mask output");}
 let untouched=layer_pixels.clone();draw.mask=layer_context.textures[red_tex].as_ptr();assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),0);assert_eq!(untouched,layer_pixels);
 draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=0;draw.strength=0.5;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);
 if let Ok(path)=std::env::var("NATIVE_GPU_MASK_HALF_OUTPUT"){std::fs::write(path,&layer_pixels).expect("write half mask output");}
 draw.invert=1;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);
 if let Ok(path)=std::env::var("NATIVE_GPU_MASK_HALF_INVERSE_OUTPUT"){std::fs::write(path,&layer_pixels).expect("write inverse half mask output");}
 let before=layer_pixels.clone();for invalid in [f32::NAN,-0.1,1.1]{draw.strength=invalid;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),0);assert_eq!(before,layer_pixels);}
 draw.strength=0.;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);close(pixel(&layer_pixels,12,32),[128,0,0,128]);close(pixel(&layer_pixels,24,32),[128,0,0,128]);
 draw.strength=1.0;
 draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=2;let untouched=layer_pixels.clone();assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),0);assert_eq!(untouched,layer_pixels);
 // Animate a retained mask in place, reject bad updates, and restore it.
 draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=0;draw.strength=1.;
 let mut opaque=vec![0u8;64*64*4];for pixel in opaque.chunks_exact_mut(4){pixel[3]=255;}
 assert!(layer_context.update_texture(mask_index,&opaque,64,64));assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);
 close(pixel(&layer_pixels,12,32),[128,0,0,128]);close(pixel(&layer_pixels,24,20),[128,0,0,128]);
 assert!(!layer_context.update_texture(mask_index,&opaque[..4],64,64));assert!(!layer_context.update_texture(mask_index,&opaque,32,128));
 assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);close(pixel(&layer_pixels,12,32),[128,0,0,128]);
 assert!(layer_context.update_texture(mask_index,&mask,64,64));assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);close(pixel(&layer_pixels,12,32),[0,0,0,0]);
 for (key,feather,invert,strength) in [
  ("NATIVE_GPU_MASK_BLUR_05_OUTPUT",0.5,0,1.),("NATIVE_GPU_MASK_BLUR_1_OUTPUT",1.,0,1.),
  ("NATIVE_GPU_MASK_BLUR_OUTPUT",2.,0,1.),("NATIVE_GPU_MASK_BLUR_4_OUTPUT",4.,0,1.),
  ("NATIVE_GPU_MASK_BLUR_8_OUTPUT",8.,0,1.),("NATIVE_GPU_MASK_BLUR_INVERSE_OUTPUT",2.,1,0.5),
 ] {if let Ok(path)=std::env::var(key){
  draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=invert;draw.strength=strength;draw.feather=feather;
  assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);std::fs::write(path,&layer_pixels).expect("write blur mask output");
 }}
 draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=0;draw.strength=1.;
 let before=layer_pixels.clone();for bad in [f32::NAN,-1.,8.01]{draw.feather=bad;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),0);assert_eq!(before,layer_pixels);}draw.feather=0.;
 if std::env::var_os("NATIVE_GPU_BENCH").is_some(){
  for feather in [0.,8.] {draw.mask=layer_context.textures[mask_index].as_ptr();draw.invert=0;draw.strength=1.;draw.feather=feather;
   let start=std::time::Instant::now();for _ in 0..10 {assert_eq!(unsafe{native_gpu_frame_layers(layer_context.raw.as_ptr(),layer_vertices.as_ptr().cast(),12,&draw,1,std::ptr::null_mut())},1);}
   println!("NATIVE_MASK_TIMING feather={feather} frames=10 submit_wait_ms={:.3} (64x64, no readback, not app FPS)",start.elapsed().as_secs_f64()*1000.);
  }draw.feather=0.;
 }
 // Resizing invalidates the old screen-sized mask; a new correctly sized
 // mask works, and returning to the old target can reuse the original.
 draw.feather=2.;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);let before_resize_blur=layer_pixels.clone();
 assert!(layer_context.resize(96,48));let mut resized_mask_out=vec![0xabu8;96*48*4];
 assert_eq!(unsafe{native_gpu_frame_layers(layer_context.raw.as_ptr(),layer_vertices.as_ptr().cast(),12,&draw,1,resized_mask_out.as_mut_ptr())},0);
 assert!(resized_mask_out.iter().all(|&v|v==0xab));
 let mut new_mask=vec![0u8;96*48*4];for px in new_mask.chunks_exact_mut(4){px[3]=255;}
 let new_mask_index=layer_context.add_texture(&new_mask,96,48).unwrap();draw.mask=layer_context.textures[new_mask_index].as_ptr();draw.invert=0;draw.strength=1.;
 assert_eq!(unsafe{native_gpu_frame_layers(layer_context.raw.as_ptr(),layer_vertices.as_ptr().cast(),12,&draw,1,resized_mask_out.as_mut_ptr())},1);
 close(&resized_mask_out[(24*96+18)*4..(24*96+18)*4+4],[128,0,0,128]);
 assert!(layer_context.resize(64,64));draw.mask=layer_context.textures[mask_index].as_ptr();assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);assert_eq!(layer_pixels,before_resize_blur);
 draw.feather=0.;assert_eq!(render_mask(&mut layer_context,&draw,&mut layer_pixels),1);close(pixel(&layer_pixels,12,32),[0,0,0,0]);
 if let Ok(path)=std::env::var("NATIVE_GPU_MASK_ROTATED_OUTPUT"){
  let v=|x:f32,y:f32|Vertex{x:(0.91*x-0.26*y+12.3)/32.0-1.0,y:1.0-(0.26*x+0.91*y+9.7)/32.0,r:1.,g:1.,b:1.,a:0.75,u:0.5,v:0.5};
  let a=v(0.,0.);let b=v(32.,0.);let c=v(32.,32.);let d=v(0.,32.);
  let mut verts=Vec::new();verts.extend(quad(-0.25,0.75,[1.,1.,1.,1.]));verts.extend([a,b,c,a,c,d]);
  let draws=[Draw{first:0,count:6,texture:layer_context.textures[blue_tex].as_ptr(),mask:std::ptr::null_mut(),invert:0,strength:1.,feather:0.},Draw{first:6,count:6,texture:layer_context.textures[red_tex].as_ptr(),mask:layer_context.textures[mask_index].as_ptr(),invert:0,strength:0.5,feather:0.}];
  assert_eq!(unsafe{native_gpu_frame_layers(layer_context.raw.as_ptr(),verts.as_ptr().cast(),12,draws.as_ptr(),2,layer_pixels.as_mut_ptr())},1);
  std::fs::write(path,&layer_pixels).expect("write rotated masked layers");
 }
 let saved=layer_pixels.clone();

 let foreign=Draw{first:0,count:6,texture:layer_context.textures[red_tex].as_ptr(),mask:std::ptr::null_mut(),invert:0,strength:1.0,feather:0.0};
 let rejected=unsafe{native_gpu_frame_layers(texture_context.raw.as_ptr(),layer_vertices.as_ptr().cast(),6,&foreign,1,layer_pixels.as_mut_ptr())};assert_eq!(rejected,0);assert_eq!(saved,layer_pixels);
 assert!(!layer_context.layers(&layer_vertices,&[(9,6,red_tex)],&mut layer_pixels));assert_eq!(saved,layer_pixels);
 assert!(!layer_context.layers(&layer_vertices,&[(0,6,99)],&mut layer_pixels));assert_eq!(saved,layer_pixels);
 assert!(layer_context.layers(&layer_vertices,&[(0,6,red_tex)],&mut layer_pixels));close(pixel(&layer_pixels,52,32),[0,0,0,0]);
 // Resources survive distinct calls; count may change within capacity.
 let mut context=Context::new(stress.len()).expect("offscreen context");let mut out=vec![0;64*64*4];
 assert!(context.frame(&stress,Some(&mut out)));assert_eq!(out,model);
 assert!(context.frame(&changed,None)); // Waits for completion without CPU readback.
 assert!(context.frame(&changed,Some(&mut out)));assert_eq!(out,shifted);
 let only_red=quad(-0.75,0.25,[1.,0.,0.,0.5]);
 assert!(context.frame(&only_red,Some(&mut out)));close(pixel(&out,12,32),[128,0,0,128]);close(pixel(&out,52,32),[0,0,0,0]);
 let mut oversized=stress.clone();oversized.extend_from_slice(&stress[..3]);
 let before=out.clone();assert!(!context.frame(&oversized,Some(&mut out)));assert!(!context.frame(&[],Some(&mut out)));assert!(!context.frame(&stress[..2],Some(&mut out)));assert_eq!(out,before);
 assert!(!context.frame(&stress,Some(&mut [0u8;2])));
 assert!(context.frame(&stress,Some(&mut out)));assert_eq!(out,model);
 assert!(!context.resize(0,48));assert!(!context.resize(2049,48));
 assert!(context.frame(&stress,Some(&mut out)));assert_eq!(out,model);
 assert!(context.resize(96,48));assert!(!context.frame(&stress,Some(&mut out)));
 let mut resized=vec![0;96*48*4];assert!(context.frame(&only_red,Some(&mut resized)));
 let px=|x:usize,y:usize|&resized[(y*96+x)*4..(y*96+x+1)*4];close(px(18,24),[128,0,0,128]);close(px(78,24),[0,0,0,0]);
 assert!(context.resize(64,64));assert!(context.frame(&stress,Some(&mut out)));assert_eq!(out,model);
 if std::env::var_os("NATIVE_GPU_BENCH").is_some(){
  let tex=context.add_texture(&[255,255,255,255],1,1).expect("benchmark texture");
  let layers:Vec<Draw>=(0..100).map(|i|Draw{first:i*486,count:486,texture:context.textures[tex].as_ptr(),mask:std::ptr::null_mut(),invert:0,strength:1.0,feather:0.0}).collect();
  let started=std::time::Instant::now();for _ in 0..10 {
   assert_eq!(unsafe{native_gpu_frame_layers(context.raw.as_ptr(),stress.as_ptr().cast(),stress.len() as u32,layers.as_ptr(),layers.len(),std::ptr::null_mut())},1);
  }
  println!("NATIVE_GPU_LAYER_TIMING frames=10 layers/frame=100 per_layer_resolve_and_composite_ms={:.3} (no readback or presentation)",started.elapsed().as_secs_f64()*1000.);
  let no_readback=std::time::Instant::now();
  for i in 0..30 {assert!(context.frame(if i%2==0{&stress}else{&changed},None));}
  println!("NATIVE_GPU_NO_READBACK_TIMING frames=30 upload_draw_wait_ms={:.3} (device already created; no presentation)",no_readback.elapsed().as_secs_f64()*1000.);
  let mut workload=Vec::new();let build=std::time::Instant::now();
  for i in 0..30 {workload.extend(stress_meshes((i%2) as f32*0.03));}
  let build_time=build.elapsed();let started=std::time::Instant::now();
  let (last,_)=render_frames(&workload,stress.len(),&[255,255,255,255],1,1);let elapsed=started.elapsed();
  assert_eq!(last,shifted);
  println!("NATIVE_GPU_PROBE_TIMING frames=30 vertices/frame={} scene_build_ms={:.3} device_setup_and_30_readback_frames_ms={:.3} (synthetic, not app FPS)",stress.len(),build_time.as_secs_f64()*1000.,elapsed.as_secs_f64()*1000.);
 }
 println!("Native wgpu offscreen OK: adapter={adapter}, reused resources across frames; texture UV and alpha, order, movement, rejection; 100 grids of 100 points checked");
}
