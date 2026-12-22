//! SDL2 window experiment. Optional wgpu surface; never the application.
use native_ui_core::{dock::{self,Axis}, pointer::{Input,Kind,Router}, Layout, Node, PointerBehavior, Rect};
use std::ffi::c_int;

#[repr(C)]
#[derive(Default)]
struct Event { kind:c_int, x:c_int, y:c_int, width:c_int, height:c_int }
unsafe extern "C" {
    fn host_open()->c_int; fn host_close(); fn host_size(w:*mut c_int,h:*mut c_int);
    fn host_event(event:*mut Event,timeout:c_int)->c_int; fn host_capture(enabled:c_int)->c_int;
    fn host_begin(w:c_int,h:c_int)->c_int; fn host_rect(x:f32,y:f32,w:f32,h:f32,r:u8,g:u8,b:u8)->c_int;
    fn host_present(); fn host_pixel(x:c_int,y:c_int,rgba:*mut u8)->c_int;
    fn host_test_mouse(kind:c_int,x:c_int,y:c_int)->c_int;
    fn host_test_focus_lost()->c_int; fn host_test_resize(width:c_int,height:c_int);
    #[cfg(surface)] fn host_gpu_draw(vertices:*const f32,count:u32)->c_int;
}
struct Host;
impl Drop for Host { fn drop(&mut self) { unsafe { host_close() } } }
fn rect(x:f32,y:f32,width:f32,height:f32)->Rect { Rect{x,y,width,height} }
fn node(id:u64,parent:Option<usize>,bounds:Rect,pointer:PointerBehavior)->Node {Node{id,parent,bounds,pointer}}
struct View { ratio:f32, router:Router, width:i32, height:i32,
    #[cfg(surface)] pose_x:f32,
}
impl View {
    fn new()->Self { Self{ratio:0.4,router:Router::default(),width:800,height:600,
        #[cfg(surface)] pose_x:0.,} }
    fn refresh_size(&mut self) { unsafe { host_size(&mut self.width,&mut self.height) } }
    fn layout(&self)->(Layout,Vec<Rect>) {
        let vp=rect(0.,0.,self.width.max(0) as f32,self.height.max(0) as f32);
        let nodes=vec![dock::Node{id:1,kind:dock::Kind::Split{axis:Axis::Horizontal,ratio:self.ratio,first:1,second:2}},
          dock::Node{id:2,kind:dock::Kind::Leaf},dock::Node{id:3,kind:dock::Kind::Leaf}];
        let bounds=dock::layout(vp,&nodes,0).unwrap();
        let divider=rect(bounds[1].width-4.,0.,8.,vp.height);
        let nodes=vec![node(1,None,vp,PointerBehavior::PassThrough),
          node(2,Some(0),bounds[1],PointerBehavior::Target),node(3,Some(0),bounds[2],PointerBehavior::Target),
          node(4,Some(0),divider,PointerBehavior::Target)];
        #[cfg(surface)]
        let nodes={let mut nodes=nodes;
            let right=bounds[2];
            let model=rect(right.x+right.width*0.5-20.+self.pose_x, right.height*0.5-20.,40.,40.);
            nodes.push(node(5,Some(2),model,PointerBehavior::PassThrough));nodes};
        let layout=Layout::new(vp,nodes).unwrap();
        (layout,vec![bounds[1],bounds[2],divider])
    }
    fn event(&mut self,e:&Event)->bool {
        if e.kind==6 { self.router.cancel_all(); unsafe {host_capture(0)}; return false; }
        if e.kind==2 {self.refresh_size();return true;}
        let input=match e.kind {
            3=>Input::Down{pointer:1,x:e.x as f32,y:e.y as f32},
            4=>Input::Move{pointer:1,x:e.x as f32,y:e.y as f32},
            5=>Input::Up{pointer:1,x:e.x as f32,y:e.y as f32}, _=>return false,
        };
        let (layout,_)=self.layout();
        if let Ok(Some(routed))=self.router.route(&layout,input) {
            if routed.kind==Kind::Down { unsafe {host_capture(1)}; }
            if routed.kind==Kind::Up { unsafe {host_capture(0)}; }
            if routed.target==4 && routed.kind==Kind::Move && self.width>0 {
                self.ratio=(e.x as f32/self.width as f32).clamp(0.,1.); return true;
            }
        }
        false
    }
    #[cfg(not(surface))]
    fn draw(&self)->Result<bool,String> {
        if self.width<=0 || self.height<=0 {return Ok(false);}
        let (layout,_)=self.layout();
        if unsafe {host_begin(self.width,self.height)}==0 {return Err("SDL clear failed".into());}
        for (i,color) in [(1,(115,55,60)),(2,(45,67,115)),(3,(180,180,180))] {
            if let Some(b)=layout.clip(i) {
                if unsafe {host_rect(b.x,b.y,b.width,b.height,color.0,color.1,color.2)}==0 {return Err("SDL rectangle failed".into());}
            }
        }
        Ok(true)
    }
    #[cfg(surface)]
    fn draw(&self)->Result<bool,String> {
        use native_ui_core::paint::{Rectangle,rectangles};
        if self.width<=0 || self.height<=0 {return Ok(false);}
        let (layout,_)=self.layout();
        let commands=[Rectangle{node:1,color:[115./255.,55./255.,60./255.,1.]},
            Rectangle{node:2,color:[45./255.,67./255.,115./255.,1.]},
            Rectangle{node:3,color:[180./255.,180./255.,180./255.,1.]},
            Rectangle{node:4,color:[0.9,0.7,0.2,1.]}];
        let vertices=rectangles(&layout,&commands).map_err(|e|format!("invalid UI geometry: {e:?}"))?;
        let count=u32::try_from(vertices.len()).map_err(|_|"too many vertices")?;
        match unsafe {host_gpu_draw(vertices.as_ptr().cast(),count)} {
            1=>Ok(true),0=>Ok(false),_=>Err("wgpu surface draw failed".into())
        }
    }
}
fn main()->Result<(),String> {
    if unsafe {host_open()}==0 {unsafe{host_close()};return Err("cannot open SDL window".into());}
    let _host=Host; let mut view=View::new();view.refresh_size();
    #[cfg(not(surface))]
    if std::env::args().any(|arg| arg=="--smoke") {return smoke(&mut view);}
    #[cfg(surface)]
    if std::env::args().any(|arg| arg=="--smoke") {return Err("software smoke not supported on surface".into());}
    #[cfg(surface)]
    let mut demo=native_window_rig_demo::Demo::new()?;
    #[cfg(surface)]
    let started=std::time::Instant::now();
    #[cfg(surface)]
    let mut next_tick=started;
    #[cfg(surface)]
    let mut minimized=false;
    let mut dirty=true;
    loop {
        #[cfg(surface)]
        if !minimized && std::time::Instant::now()>=next_tick {
            let now=std::time::Instant::now();
            view.pose_x=demo.tick(now.duration_since(started).as_secs_f64())?;
            dirty=true;
            // Drop missed frames instead of accumulating work after a stall.
            next_tick=now+std::time::Duration::from_nanos(16_666_667);
        }
        #[cfg(surface)]
        if minimized { dirty=false; }
        if dirty {
            let drawn=view.draw()?;
            #[cfg(not(surface))] if drawn {unsafe{host_present()};}
            dirty=!drawn;
        }
        let mut event=Event::default();
        #[cfg(not(surface))]
        let timeout=if dirty {100} else {1000};
        #[cfg(surface)]
        let timeout=if minimized {1000} else {let remaining=next_tick.saturating_duration_since(std::time::Instant::now());
            (remaining.as_millis().saturating_add(1).min(1000)) as i32};
        if unsafe{host_event(&mut event,timeout)}!=0 {
            if event.kind==1 {break;}
            #[cfg(surface)]
            if event.kind==7 && !minimized {demo.pause()?;minimized=true;view.router.cancel_all();unsafe{host_capture(0)};}
            #[cfg(surface)]
            if event.kind==8 && minimized {demo.play()?;minimized=false;next_tick=std::time::Instant::now();view.refresh_size();dirty=true;}
            dirty |= view.event(&event);
        }
    }
    view.router.cancel_all();unsafe{host_capture(0)};Ok(())
}
#[cfg(not(surface))]
fn smoke(view:&mut View)->Result<(),String> {
    if view.width!=800 || view.height!=600 {return Err("unexpected test window size".into());}
    view.draw()?;
    let mut pixel=[0u8;4];
    if unsafe{host_pixel(400,300,pixel.as_mut_ptr())}==0 || pixel!=[45,67,115,255] {return Err(format!("before drag: {pixel:?}"));}
    // Synthetic events go through SDL's real queue and the host's normal translation.
    for (kind,x) in [(3,320),(4,560),(5,560)] {if unsafe{host_test_mouse(kind,x,300)}==0 {return Err("SDL event injection failed".into());}}
    let mut processed=0;
    while processed<3 {
        let mut e=Event::default();if unsafe{host_event(&mut e,1000)}==0 {return Err("event timeout".into());}
        if (3..=5).contains(&e.kind) {processed+=1;} view.event(&e);
    }
    if (view.ratio-0.7).abs()>0.001 {return Err(format!("drag ratio {}",view.ratio));}
    view.draw()?;
    if unsafe{host_pixel(400,300,pixel.as_mut_ptr())}==0 || pixel!=[115,55,60,255] {return Err(format!("after drag: {pixel:?}"));}
    // Losing focus during another drag cancels capture; later motion must not move it.
    if unsafe{host_test_mouse(3,560,300)}==0 || unsafe{host_test_focus_lost()}==0
        || unsafe{host_test_mouse(4,200,300)}==0 { return Err("focus test injection failed".into()); }
    let mut saw_focus=false; let mut saw_move=false;
    while !saw_move {
        let mut e=Event::default(); if unsafe{host_event(&mut e,1000)}==0 {return Err("focus test timeout".into());}
        if e.kind==6 {saw_focus=true;} if e.kind==4 {saw_move=true;} view.event(&e);
    }
    if !saw_focus || (view.ratio-0.7).abs()>0.001 {return Err("focus loss did not cancel drag".into());}
    unsafe{host_test_resize(640,480)};
    let mut resized=false;
    for _ in 0..20 { let mut e=Event::default(); if unsafe{host_event(&mut e,100)}==0 {continue;}
        view.event(&e); if e.kind==2 && view.width==640 && view.height==480 {resized=true;break;} }
    if !resized {return Err("resize event missing".into());}
    view.draw()?; unsafe {host_present()};println!("SDL dummy window: event queue, split drag, focus cancellation, resize and software pixels passed; no real display or wgpu surface tested");Ok(())
}
