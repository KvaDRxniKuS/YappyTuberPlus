//! Offscreen-only UI geometry smoke test. Not a native window or application.
use native_ui_core::{Layout, Node, PointerBehavior, Rect, Hit, paint::{Rectangle, rectangles, Vertex}, pointer::{Router,Input,Kind}};
use std::ffi::{c_char, c_float, c_int, CStr};

unsafe extern "C" {
    fn native_gpu_render(vertices:*const c_float,count:u32,frames:u32,out:*mut u8,width:u32,height:u32,texels:*const u8,tex_width:u32,tex_height:u32,name:*mut c_char,name_size:usize)->c_int;
}
fn node(id:u64,parent:Option<usize>,bounds:Rect,pointer:PointerBehavior)->Node { Node{id,parent,bounds,pointer} }
fn rect(x:f32,y:f32,width:f32,height:f32)->Rect {Rect{x,y,width,height}}
fn pixel(data:&[u8],x:usize,y:usize)->&[u8] { &data[(y*64+x)*4..(y*64+x+1)*4] }
fn near(actual:&[u8],expected:[u8;4]) {
    for (&a,b) in actual.iter().zip(expected) {assert!((a as i32-b as i32).abs()<=3,"{actual:?} != {expected:?}");}
}
fn main() {
    let vp=rect(0.,0.,64.,64.);
    let l=Layout::new(vp,vec![
        node(1,None,vp,PointerBehavior::Target),
        node(2,Some(0),rect(0.,0.,24.,64.),PointerBehavior::Target),
        node(3,Some(1),rect(16.,16.,16.,16.),PointerBehavior::Target),
        node(4,Some(0),rect(24.,0.,40.,64.),PointerBehavior::Target),
        node(5,Some(3),rect(32.,20.,20.,20.),PointerBehavior::Block),
    ]).unwrap();
    let cmds=[
        Rectangle{node:0,color:[0.1,0.1,0.1,1.]},
        Rectangle{node:1,color:[1.,0.,0.,1.]},
        Rectangle{node:2,color:[0.,1.,0.,1.]},
        Rectangle{node:3,color:[0.,0.,1.,1.]},
        Rectangle{node:4,color:[1.,1.,1.,0.5]},
    ];
    let vertices:Vec<Vertex>=rectangles(&l,&cmds).unwrap();
    assert_eq!(l.hit_test(20.,20.),Some(Hit::Target(3)));
    assert_eq!(l.hit_test(27.,20.),Some(Hit::Target(4)));
    assert_eq!(l.hit_test(40.,30.),Some(Hit::Blocked(5)));
    let mut router=Router::default();
    assert_eq!(router.route(&l,Input::Down{pointer:1,x:20.,y:20.}).unwrap().unwrap().target,3);
    assert_eq!(router.route(&l,Input::Move{pointer:1,x:50.,y:40.}).unwrap().unwrap().kind,Kind::Move);
    assert_eq!(router.route(&l,Input::Up{pointer:1,x:50.,y:40.}).unwrap().unwrap().target,3);
    assert_eq!(router.route(&l,Input::Down{pointer:1,x:40.,y:30.}).unwrap(),None);
    let mut data=vec![0u8;64*64*4];let white=[255u8;4];let mut name=[0 as c_char;512];
    let ok=unsafe{native_gpu_render(vertices.as_ptr().cast(),vertices.len().try_into().unwrap(),1,data.as_mut_ptr(),64,64,white.as_ptr(),1,1,name.as_mut_ptr(),name.len())};
    if ok==0 {eprintln!("offscreen wgpu adapter unavailable; no native window was created");std::process::exit(2);}
    near(pixel(&data,5,5),[255,0,0,255]);
    near(pixel(&data,20,20),[0,255,0,255]);
    near(pixel(&data,27,20),[0,0,255,255]);
    near(pixel(&data,40,30),[128,128,255,255]);
    let adapter=unsafe{CStr::from_ptr(name.as_ptr())}.to_string_lossy();
    println!("native UI offscreen: clipping, paint order, alpha and hit test passed; adapter={adapter}; not a window/performance test");
}
