//! Synthetic event/layout test of the same GPU pipeline used by the surface.
use native_ui_core::{dock::{self,Axis},pointer::{Input,Router},paint::{rectangles,Rectangle,Vertex},Layout,Node,PointerBehavior,Rect};
unsafe extern "C" {
    fn pipeline_smoke(before:*const f32,after:*const f32,count:u32,pixels:*mut u8,text:*const u8,w:u32,h:u32,clip_w:i32,clip_h:i32)->i32;
    fn pipeline_raster_text(text:*const i8,w:*mut u32,h:*mut u32)->*mut u8;
    fn pipeline_free_text(text:*mut u8);
}
fn layout(ratio:f32)->(Layout,Vec<Vertex>) {
    let vp=Rect{x:0.,y:0.,width:64.,height:64.};
    let n=vec![dock::Node{id:1,kind:dock::Kind::Split{axis:Axis::Horizontal,ratio,first:1,second:2}},
        dock::Node{id:2,kind:dock::Kind::Leaf},dock::Node{id:3,kind:dock::Kind::Leaf}];
    let b=dock::layout(vp,&n,0).unwrap();
    let node=|id,parent,bounds,pointer| Node{id,parent,bounds,pointer};
    let l=Layout::new(vp,vec![node(1,None,vp,PointerBehavior::PassThrough),
        node(2,Some(0),b[1],PointerBehavior::Target),node(3,Some(0),b[2],PointerBehavior::Target),
        node(4,Some(0),Rect{x:b[1].width-2.,y:0.,width:4.,height:64.},PointerBehavior::Target)]).unwrap();
    let v=rectangles(&l,&[Rectangle{node:1,color:[1.,0.,0.,1.]},Rectangle{node:2,color:[0.,0.,1.,1.]},
        Rectangle{node:3,color:[1.,1.,1.,0.5]}]).unwrap();(l,v)
}
fn model_layout(pose_x:f32)->Vec<Vertex> {
    let vp=Rect{x:0.,y:0.,width:64.,height:64.};
    let split=25.6;
    let right=Rect{x:split,y:0.,width:64.-split,height:64.};
    let node=|id,parent,bounds,pointer| Node{id,parent,bounds,pointer};
    let model=Rect{x:right.x+right.width*0.5-20.+pose_x,y:12.,width:40.,height:40.};
    let l=Layout::new(vp,vec![node(1,None,vp,PointerBehavior::PassThrough),
        node(2,Some(0),Rect{x:0.,y:0.,width:split,height:64.},PointerBehavior::Target),
        node(3,Some(0),right,PointerBehavior::Target),
        node(4,Some(0),Rect{x:split-4.,y:0.,width:8.,height:64.},PointerBehavior::Target),
        node(5,Some(2),model,PointerBehavior::PassThrough)]).unwrap();
    rectangles(&l,&[Rectangle{node:1,color:[1.,0.,0.,1.]},Rectangle{node:2,color:[0.,0.,1.,1.]},
        Rectangle{node:3,color:[0.5,0.5,0.5,1.]},Rectangle{node:4,color:[0.9,0.7,0.2,1.]}]).unwrap()
}
fn main() {
    let (l,before)=layout(0.4);let mut router=Router::default();
    assert_eq!(router.route(&l,Input::Down{pointer:1,x:25.6,y:32.}).unwrap().unwrap().target,4);
    let m=router.route(&l,Input::Move{pointer:1,x:44.8,y:32.}).unwrap().unwrap();
    let (updated,after)=layout(m.position.unwrap().0/64.);assert_eq!(before.len(),after.len());
    assert_eq!(router.route(&updated,Input::Up{pointer:1,x:44.8,y:32.}).unwrap().unwrap().target,4);
    let mut pixels=vec![0u8;2*64*64*4];let white=[255u8;16];
    assert_eq!(unsafe{pipeline_smoke(before.as_ptr().cast(),after.as_ptr().cast(),before.len() as u32,pixels.as_mut_ptr(),white.as_ptr(),2,2,5,5)},1);
    let pixel=|frame:usize,x:usize,y:usize| &pixels[frame*64*64*4+(y*64+x)*4..frame*64*64*4+(y*64+x)*4+4];
    assert_eq!(pixel(0,30,32),[0,0,255,255]);assert_eq!(pixel(1,30,32),[255,0,0,255]);
    assert_eq!(pixel(1,5,5),[255,255,255,255]);assert_eq!(pixel(1,6,5),[255,0,0,255]);
    // White 50% divider over the blue background checks premultiplied blending.
    let p=pixel(0,26,32);assert!((p[0] as i32-128).abs()<=1 && (p[1] as i32-128).abs()<=1 && p[2]==255 && p[3]==255,"{p:?}");
    let mut rig=native_window_rig_demo::Demo::new().unwrap();
    let a=model_layout(rig.tick(0.).unwrap());
    let b=model_layout(rig.tick(std::f64::consts::FRAC_PI_4).unwrap());
    assert_eq!(a.len(),b.len());
    assert_eq!(unsafe{pipeline_smoke(a.as_ptr().cast(),b.as_ptr().cast(),a.len() as u32,pixels.as_mut_ptr(),white.as_ptr(),2,2,5,5)},1);
    let pixel=|frame:usize,x:usize,y:usize| &pixels[frame*64*64*4+(y*64+x)*4..frame*64*64*4+(y*64+x)*4+4];
    let before=pixel(0,35,32);assert!((before[0] as i32-230).abs()<=1 && (before[1] as i32-179).abs()<=1 && (before[2] as i32-51).abs()<=1,"{before:?}");
    assert_eq!(pixel(1,35,32),[0,0,255,255]);
    let text=std::ffi::CString::new("Привет").unwrap();let(mut w,mut h)=(0u32,0u32);
    let image=unsafe{pipeline_raster_text(text.as_ptr(),&mut w,&mut h)};assert!(!image.is_null() && w>0 && h>0);
    let result=unsafe{pipeline_smoke(a.as_ptr().cast(),a.as_ptr().cast(),a.len() as u32,pixels.as_mut_ptr(),image,w,h,62,30)};
    unsafe{pipeline_free_text(image)};assert_eq!(result,1);
    let mut changed=0;
    for y in 0..64 {for x in 0..64 {let i=(y*64+x)*4;let j=64*64*4+i;
        if pixels[i..i+4]!=pixels[j..j+4] {assert!(x<63 && y<31,"text outside clip {x},{y}");changed+=1;}
    }}
    assert!(changed>20,"Cyrillic raster produced too few pixels: {changed}");
    println!("wgpu pipeline: drag, rig animation, Cyrillic text, clipping and blending passed; not a surface test");
}
