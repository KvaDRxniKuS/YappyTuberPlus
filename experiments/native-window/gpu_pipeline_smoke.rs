//! Synthetic event/layout test of the same GPU pipeline used by the surface.
use native_ui_core::{dock::{self,Axis},pointer::{Input,Router},paint::{rectangles,Rectangle,Vertex},Layout,Node,PointerBehavior,Rect};
unsafe extern "C" {fn pipeline_smoke(before:*const f32,after:*const f32,count:u32,pixels:*mut u8)->i32;}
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
fn main() {
    let (l,before)=layout(0.4);let mut router=Router::default();
    assert_eq!(router.route(&l,Input::Down{pointer:1,x:25.6,y:32.}).unwrap().unwrap().target,4);
    let m=router.route(&l,Input::Move{pointer:1,x:44.8,y:32.}).unwrap().unwrap();
    let (updated,after)=layout(m.position.unwrap().0/64.);assert_eq!(before.len(),after.len());
    assert_eq!(router.route(&updated,Input::Up{pointer:1,x:44.8,y:32.}).unwrap().unwrap().target,4);
    let mut pixels=vec![0u8;2*64*64*4];
    assert_eq!(unsafe{pipeline_smoke(before.as_ptr().cast(),after.as_ptr().cast(),before.len() as u32,pixels.as_mut_ptr())},1);
    let pixel=|frame:usize,x:usize,y:usize| &pixels[frame*64*64*4+(y*64+x)*4..frame*64*64*4+(y*64+x)*4+4];
    assert_eq!(pixel(0,30,32),[0,0,255,255]);assert_eq!(pixel(1,30,32),[255,0,0,255]);
    // White 50% divider over the blue background checks premultiplied blending.
    let p=pixel(0,26,32);assert!((p[0] as i32-128).abs()<=1 && (p[1] as i32-128).abs()<=1 && p[2]==255 && p[3]==255,"{p:?}");
    println!("wgpu surface pipeline: synthetic drag, offscreen pixels and blending passed; not a surface test");
}
