//! Standalone Rust scene data + native wgpu offscreen correctness probe.
//! Experimental: not an app renderer and not connected to WebView or OBS.
use std::ffi::{c_char,c_float,c_int,CStr};
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {x:f32,y:f32,r:f32,g:f32,b:f32,a:f32}
unsafe extern "C" {fn native_gpu_render(vertices:*const c_float,count:u32,out:*mut u8,width:u32,height:u32,name:*mut c_char,name_size:usize)->c_int;}
fn quad(left:f32,right:f32,color:[f32;4])->[Vertex;6]{
 let v=|x,y|Vertex{x,y,r:color[0],g:color[1],b:color[2],a:color[3]};
 [v(left,-0.5),v(right,-0.5),v(right,0.5),v(left,-0.5),v(right,0.5),v(left,0.5)]
}
/// Synthetic model only: 100 independently generated 10×10 point grids.
/// Triangles are expanded here to keep the first probe free of index buffers.
fn stress_meshes(shift:f32)->Vec<Vertex>{
 let mut out=Vec::with_capacity(100*9*9*6);
 for row in 0..10 {for col in 0..10 {
  let color=[col as f32/9.0,row as f32/9.0,0.25,1.0];
  let point=|x:usize,y:usize|Vertex{x:-1.0+col as f32*0.2+0.02+x as f32*(0.16/9.0)+shift,y:1.0-row as f32*0.2-0.02-y as f32*(0.16/9.0),r:color[0],g:color[1],b:color[2],a:color[3]};
  for y in 0..9 {for x in 0..9 {let a=point(x,y);let b=point(x+1,y);let c=point(x+1,y+1);let d=point(x,y+1);out.extend([a,b,c,a,c,d]);}}
 }}out
}
fn close(pixel:&[u8],expected:[u8;4]){for (a,b) in pixel.iter().zip(expected){assert!((*a as i32-b as i32).abs()<=2,"pixel {pixel:?} != {expected:?}");}}
fn render(vertices:&[Vertex])->(Vec<u8>,String){
 let mut pixels=vec![0u8;64*64*4];let mut name=[0 as c_char;512];
 let result=unsafe{native_gpu_render(vertices.as_ptr().cast(),vertices.len() as u32,pixels.as_mut_ptr(),64,64,name.as_mut_ptr(),name.len())};
 if result==0 {eprintln!("native wgpu adapter/render unavailable; no app fallback was changed");std::process::exit(2);}
 (pixels,unsafe{CStr::from_ptr(name.as_ptr())}.to_string_lossy().into_owned())
}
fn pixel(image:&[u8],x:usize,y:usize)->&[u8]{&image[(y*64+x)*4..(y*64+x+1)*4]}
fn main(){
 let red=quad(-0.75,0.25,[1.,0.,0.,0.5]);let blue=quad(-0.25,0.75,[0.,0.,1.,0.5]);
 let mut vertices=Vec::new();vertices.extend(red);vertices.extend(blue);let (pixels,adapter)=render(&vertices);
 close(pixel(&pixels,12,32),[128,0,0,128]);close(pixel(&pixels,32,32),[64,0,128,191]);close(pixel(&pixels,52,32),[0,0,128,128]);close(pixel(&pixels,0,0),[0,0,0,0]);
 vertices.clear();vertices.extend(blue);vertices.extend(red);let (reversed,_)=render(&vertices);close(pixel(&reversed,32,32),[128,0,64,191]);
 vertices.clear();vertices.extend(red);vertices.extend(quad(0.35,0.85,[0.,0.,1.,0.5]));let (moved,_)=render(&vertices);close(pixel(&moved,32,32),[128,0,0,128]);
 let mut output=[0xabu8;16];let mut name=[0 as c_char;8];let declined=unsafe{native_gpu_render(vertices.as_ptr().cast(),0,output.as_mut_ptr(),2,2,name.as_mut_ptr(),name.len())};assert_eq!(declined,0);assert_eq!(output,[0xab;16]);
 let stress=stress_meshes(0.0);assert_eq!(stress.len(),100*9*9*6);let (model,_)=render(&stress);
 for row in 0..10 {for col in 0..10 {
  let x=(col as f32*6.4+3.2) as usize;let y=(row as f32*6.4+3.2) as usize;
  close(pixel(&model,x,y),[(col as f32*255.0/9.0).round() as u8,(row as f32*255.0/9.0).round() as u8,64,255]);
 }}
 let (shifted,_)=render(&stress_meshes(0.03));assert_ne!(model,shifted,"moving vertices must update the rendered image");
 println!("Native wgpu offscreen OK: adapter={adapter}, one draw per scene; alpha, order, movement, rejection; 100 grids of 100 points checked");
}
