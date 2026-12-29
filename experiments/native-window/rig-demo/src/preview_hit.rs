//! Preview-only hit testing of the evaluated triangles, texture alpha and shape
//! masks. This approximates the current project shader on the CPU; sampling,
//! edge coverage and display pixels can still differ from GPU rasterization.
use crate::{fixture_preview::Point,project_images::Image,static_project::Draw};
use std::rc::Rc;

/// Editor picking selects what is visibly drawn. `Alpha` uses texture alpha,
/// shape masks and opacity, as the preview does. `Geometry` ignores them and is
/// kept only as an explicit policy for tests and diagnostics; the native editor
/// no longer uses it for sprites or media. This deliberately differs from the
/// WebView hit test, which selects sprites and media by geometry.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PickMode {Hidden,Geometry,Alpha}

/// Build policies for the evaluated frame, not the current UI state after it.
/// Disabled descendants are already excluded by StaticProject; preview hides
/// are applied separately. Shape selection remains alpha-aware until its
/// WebView bounds and selected-shape handle are implemented.
pub fn editor_modes(scene:&crate::static_project::StaticProject,inspection:&crate::project_inspect::Inspection,frame:&rig_core::Frame,visibility:&crate::preview_visibility::PreviewVisibility)->Result<Vec<PickMode>,String>{
    use std::collections::HashMap;
    if scene.draws.len()!=scene.draw_ids.len() || visibility.len()!=scene.draws.len(){return Err("pick metadata mismatch".into());}
    let objects=inspection.raw()["objects"].as_array().ok_or("missing pick objects")?;
    let mut by_id=HashMap::new();for object in objects {let id=object["id"].as_str().ok_or("missing pick object id")?;if by_id.insert(id,object).is_some(){return Err("duplicate pick object id".into());}}
    let mut result=Vec::with_capacity(scene.draws.len());
    for (i,id) in scene.draw_ids.iter().enumerate(){
        let object=by_id.get(id.as_str()).ok_or("pick object missing")?;let values=frame.objects.get(id).ok_or("pick frame missing object")?;
        let visible=values.get("visible").copied().unwrap_or(1.);if !visible.is_finite(){return Err("invalid pick visibility".into());}
        if visibility.item(i).ok_or("pick visibility mismatch")?.1 || visible==0. {result.push(PickMode::Hidden);continue;}
        let mode=match object["kind"].as_str(){
            Some("sprite"|"media")=>{
                let empty_mesh=object.get("artMesh").filter(|m|!m.is_null()).is_some_and(|m|m["triangles"].as_array().is_none_or(|t|t.is_empty()));
                if empty_mesh{PickMode::Hidden}else{PickMode::Alpha}
            },
            Some("shape")=>PickMode::Alpha,
            _=>return Err("unsupported pick object".into()),
        };result.push(mode);
    }Ok(result)
}

const HIT_ALPHA:f64=1.0/255.0;
/// WebView draws the masked copy first, then the plain copy source-over it.
/// Both samples have the same RGB, so their combined alpha can be tested here.
fn masked_alpha(base:f64,mut mask:f64,mode:f64)->f64{
    if mode<0. {return base;}
    if mode>=2. {let strength=if mode>=4. {mask=1.-mask;mode-4.}else{mode-2.};let strength=strength.clamp(0.,1.);let plain=base*(1.-strength);let masked=base*strength*mask;plain+masked*(1.-plain)}
    else {if mode>0.5 {mask=1.-mask;}base*mask}
}
/// Linear filtering with clamped edges, corresponding to the preview sampler.
fn alpha(image:&Image,u:f64,v:f64)->Result<f64,String> {
    let (w,h)=(image.width as usize,image.height as usize);
    if w==0 || h==0 || w.checked_mul(h).and_then(|n|n.checked_mul(4))!=Some(image.rgba.len()) || !u.is_finite() || !v.is_finite(){return Err("invalid pick image".into());}
    let px=u.clamp(0.,1.)*w as f64-0.5;let py=v.clamp(0.,1.)*h as f64-0.5;
    let (x0,y0)=(px.floor(),py.floor());let (fx,fy)=(px-x0,py-y0);
    let value=|x:f64,y:f64|image.rgba[((y.clamp(0.,(h-1) as f64) as usize)*w+x.clamp(0.,(w-1) as f64) as usize)*4+3] as f64/255.;
    let top=value(x0,y0)*(1.-fx)+value(x0+1.,y0)*fx;
    let bottom=value(x0,y0+1.)*(1.-fx)+value(x0+1.,y0+1.)*fx;
    Ok(top*(1.-fy)+bottom*fy)
}

/// `current_mask` resolves staged or committed animated masks, falling back to
/// the original scene image when no animated update exists. Selection never
/// mutates the project or a mask and uses actual frame draw order.
pub fn hit<'a>(draws:&[Draw],images:&'a [Rc<Image>],order:&[u32],points:&[Point],x:f64,y:f64,current_mask:impl Fn(u32)->Option<&'a Image>)->Result<Option<usize>,String>{
    hit_impl(draws,images,order,points,x,y,None,current_mask)
}
/// Editor picking with one explicit policy per draw. Callers supply visibility
/// policy themselves. Shape bounds and ghost selection are not yet implemented.
pub fn hit_editor<'a>(draws:&[Draw],images:&'a [Rc<Image>],order:&[u32],points:&[Point],modes:&[PickMode],x:f64,y:f64,current_mask:impl Fn(u32)->Option<&'a Image>)->Result<Option<usize>,String>{
    if modes.len()!=draws.len(){return Err("invalid pick modes".into());}hit_impl(draws,images,order,points,x,y,Some(modes),current_mask)
}
fn hit_impl<'a>(draws:&[Draw],images:&'a [Rc<Image>],order:&[u32],points:&[Point],x:f64,y:f64,modes:Option<&[PickMode]>,current_mask:impl Fn(u32)->Option<&'a Image>)->Result<Option<usize>,String>{
    if !x.is_finite() || !y.is_finite(){return Err("invalid pick position".into());}
    if order.len()!=draws.len(){return Err("invalid pick order".into());}
    // Match the GPU's full-permutation contract. A repeated draw index can
    // otherwise hide an omitted object during selection even though that order
    // is rejected by the renderer. Validate before inspecting any triangles.
    let mut seen=vec![false;draws.len()];
    for &i in order {
        let d=draws.get(i as usize).ok_or("invalid pick draw")?;
        let slot=&mut seen[i as usize];if *slot{return Err("duplicate pick draw".into());}*slot=true;
        let end=(d.first as usize).checked_add(d.count as usize).ok_or("invalid pick range")?;
        if d.first%3!=0 || d.count%3!=0 || end>points.len() || images.get(d.image as usize).is_none() || images.get(d.mask as usize).is_none(){return Err("invalid pick range or image".into());}
    }
    for &i in order.iter().rev() {
        let mode=modes.map_or(PickMode::Alpha,|m|m[i as usize]);if mode==PickMode::Hidden{continue;}
        let d=&draws[i as usize];let begin=d.first as usize;let end=begin+d.count as usize;
        for tri in points[begin..end].chunks_exact(3) {
            if (mode==PickMode::Alpha && tri.iter().all(|p|!p.color[3].is_finite() || p.color[3]<=0.)) || tri.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()){continue;}
            let cross=|a:&Point,b:&Point|((b.x as f64-a.x as f64)*(y-a.y as f64))-((b.y as f64-a.y as f64)*(x-a.x as f64));
            let (a,b,c)=(cross(&tri[0],&tri[1]),cross(&tri[1],&tri[2]),cross(&tri[2],&tri[0]));
            let area=(tri[1].x as f64-tri[0].x as f64)*(tri[2].y as f64-tri[0].y as f64)-(tri[1].y as f64-tri[0].y as f64)*(tri[2].x as f64-tri[0].x as f64);
            if area==0. || !((a>=0.&&b>=0.&&c>=0.)||(a<=0.&&b<=0.&&c<=0.)){continue;}
            if mode==PickMode::Geometry{return Ok(Some(i as usize));}
            let weights=[b/area,c/area,a/area];
            let interp=|f:fn(&Point)->f32|->f64{tri.iter().zip(weights).map(|(p,w)|f(p) as f64*w).sum()};
            let (u,v)=(interp(|p|p.uv[0]),interp(|p|p.uv[1]));let opacity=interp(|p|p.color[3]);
            let image=&images[d.image as usize];let mut result=alpha(image,u,v)?*opacity;
            let coverage=|uv:f64,n:u32| (uv*n as f64+0.5).clamp(0.,1.)*((1.-uv)*n as f64+0.5).clamp(0.,1.);
            result*=coverage(u,image.width)*coverage(v,image.height);
            let mode=tri[0].color[2] as f64;
            if !mode.is_finite() || !result.is_finite(){return Err("invalid pick attributes".into());}
            if mode>=0. {
                let (mu,mv)=(interp(|p|p.color[0]),interp(|p|p.color[1]));
                if !mu.is_finite()||!mv.is_finite(){return Err("invalid pick mask coordinates".into());}
                let mask=current_mask(d.mask).unwrap_or(images[d.mask as usize].as_ref());
                let m=if (0.0..1.0).contains(&mu) && (0.0..1.0).contains(&mv){alpha(mask,mu,mv)?}else{0.};
                result=masked_alpha(result,m,mode);
            }
            if result>HIT_ALPHA{return Ok(Some(i as usize));}
        }
    }
    Ok(None)
}
#[cfg(test)] mod tests {
 use super::*;
 fn point(x:f32,y:f32,a:f32)->Point {Point{x,y,color:[0.25,0.5,-1.,a],uv:[0.25,0.5]}}
 fn image(a:&[u8])->Rc<Image>{let mut rgba=Vec::new();for &a in a{rgba.extend([255,255,255,a]);}Rc::new(Image{width:a.len() as u32,height:1,rgba})}
 #[test] fn partial_mask_alpha_matches_two_source_over_passes(){
    let cases:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/mask_alpha_reference.json")).unwrap();for c in cases.as_array().unwrap(){let base=c["base"].as_f64().unwrap();let m=c["mask"].as_f64().unwrap();let s=c["strength"].as_f64().unwrap();let mode=if c["invert"].as_bool().unwrap(){4.+s}else{2.+s};let expected=c["expected"].as_f64().unwrap();assert!((masked_alpha(base,m,mode)-expected).abs()<1e-12,"{c}");}assert_eq!(masked_alpha(0.4,0.,-1.),0.4);assert!((masked_alpha(1.,1.,2.5)-0.75).abs()<1e-12);
 }
 #[test] fn picks_topmost_visible_deformed_triangle_with_dynamic_order(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:0,mask:0}];let images=[image(&[255])];
    let mut pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    let pick=|order:&[u32],pts:&[Point],x|hit(&draws,&images,order,pts,x,1.,|_|None).unwrap();
    assert_eq!(pick(&[0,1],&pts,1.),Some(1));assert_eq!(pick(&[1,0],&pts,1.),Some(0));
    for p in &mut pts[3..]{p.color[3]=0.;}assert_eq!(pick(&[0,1],&pts,1.),Some(0));
    for p in &mut pts[0..3]{p.x+=20.;}assert_eq!(pick(&[0,1],&pts,1.),None);assert_eq!(pick(&[0,1],&pts,21.),Some(0));
 }
 #[test] fn transparent_pixels_masks_inversion_and_live_mask_are_considered(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:1,mask:2}];let images=[image(&[255]),image(&[0,255]),image(&[0])];
    let mut pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    let pick=|pts:&[Point],live:Option<&Image>|hit(&draws,&images,&[0,1],pts,1.,1.,|i|if i==2 {live}else{None}).unwrap();
    assert_eq!(pick(&pts,None),Some(0)); // top UV samples transparent texel
    for p in &mut pts[3..]{p.uv[0]=0.75;p.color[2]=3.;} // normal mask at full strength
    assert_eq!(pick(&pts,None),Some(0));
    let live=image(&[255]);assert_eq!(pick(&pts,Some(&live)),Some(1));
    for p in &mut pts[3..]{p.color[2]=5.;} // inverted mask
    assert_eq!(pick(&pts,Some(&live)),Some(0));assert_eq!(pick(&pts,None),Some(1));
    for p in &mut pts[3..]{p.color[2]=2.;} // zero mask strength
    assert_eq!(pick(&pts,None),Some(1));
    for p in &mut pts[3..]{p.uv[0]=-2.;}assert_eq!(pick(&pts,None),Some(0));
 }
 #[test] fn editor_geometry_mode_ignores_texture_mask_and_opacity_but_respects_hidden_and_order(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:1,mask:2}];
    let images=[image(&[255]),image(&[0]),image(&[0])];
    let mut points=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,0.),point(10.,0.,0.),point(0.,10.,0.)];
    for p in &mut points[3..]{p.color[2]=3.;}
    assert_eq!(hit(&draws,&images,&[0,1],&points,1.,1.,|_|None).unwrap(),Some(0));
    let modes=[PickMode::Alpha,PickMode::Geometry];
    assert_eq!(hit_editor(&draws,&images,&[0,1],&points,&modes,1.,1.,|_|None).unwrap(),Some(1));
    assert_eq!(hit_editor(&draws,&images,&[1,0],&points,&modes,1.,1.,|_|None).unwrap(),Some(0));
    assert_eq!(hit_editor(&draws,&images,&[0,1],&points,&[PickMode::Alpha,PickMode::Hidden],1.,1.,|_|None).unwrap(),Some(0));
    assert!(hit_editor(&draws,&images,&[0,1],&points,&modes[..1],1.,1.,|_|None).is_err());
    for p in &mut points[3..]{p.x+=20.;}
    assert_eq!(hit_editor(&draws,&images,&[0,1],&points,&modes,1.,1.,|_|None).unwrap(),Some(0));
    assert_eq!(hit_editor(&draws,&images,&[0,1],&points,&modes,21.,1.,|_|None).unwrap(),Some(1));
 }
 #[test] fn editor_alpha_mode_selects_visible_pixels_under_masks_and_opacity(){
    let mut points=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];
    // Top sprite is masked out (transparent mask at the sampled point): the bottom sprite is visible there.
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:1,mask:2}];
    let masked=[image(&[255]),image(&[255]),image(&[0])];
    for p in &mut points[3..]{p.color[2]=3.;} // mask at full strength
    assert_eq!(hit_editor(&draws,&masked,&[0,1],&points,&[PickMode::Alpha,PickMode::Alpha],1.,1.,|_|None).unwrap(),Some(0));
    assert_eq!(hit_editor(&draws,&masked,&[0,1],&points,&[PickMode::Alpha,PickMode::Geometry],1.,1.,|_|None).unwrap(),Some(1)); // explicit legacy policy
    // A transparent texture without a mask is skipped as well.
    let transparent=[image(&[255]),image(&[0]),image(&[255])];
    for p in &mut points[3..]{p.color[2]=-1.;}
    assert_eq!(hit_editor(&draws,&transparent,&[0,1],&points,&[PickMode::Alpha,PickMode::Alpha],1.,1.,|_|None).unwrap(),Some(0));
    // Zero opacity is invisible, so nothing is selected there.
    for p in &mut points {p.color[3]=0.;}
    assert_eq!(hit_editor(&draws,&transparent,&[0,1],&points,&[PickMode::Alpha,PickMode::Alpha],1.,1.,|_|None).unwrap(),None);
 }
 #[test] fn evaluated_pick_policy_distinguishes_hidden_and_transparent_sprites(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["opacity"]=0.into();sprite["base"]["visible"]=0.into();sprite["script"]="".into();raw["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&inspection).unwrap();let id=scene.draw_ids[0].clone();let mut visibility=crate::preview_visibility::PreviewVisibility::new(&scene,&inspection).unwrap();let mut frame=rig_core::Frame::default();
    assert!(editor_modes(&scene,&inspection,&frame,&visibility).is_err());
    frame.objects.insert(id.clone(),std::collections::BTreeMap::from([("visible".into(),0.)]));assert_eq!(editor_modes(&scene,&inspection,&frame,&visibility).unwrap(),vec![PickMode::Hidden]);
    frame.objects.get_mut(&id).unwrap().insert("visible".into(),1.);assert_eq!(editor_modes(&scene,&inspection,&frame,&visibility).unwrap(),vec![PickMode::Alpha]);
    visibility.toggle_index(0);assert_eq!(editor_modes(&scene,&inspection,&frame,&visibility).unwrap(),vec![PickMode::Hidden]);
    frame.objects.get_mut(&id).unwrap().insert("visible".into(),f64::NAN);assert!(editor_modes(&scene,&inspection,&frame,&visibility).is_err());
 }
 #[test] fn invalid_draw_permutations_and_unaligned_ranges_fail_closed(){
    let draws=[Draw{first:0,count:3,image:0,mask:0},Draw{first:3,count:3,image:0,mask:0}];let pts=vec![point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.),point(0.,0.,1.),point(10.,0.,1.),point(0.,10.,1.)];let imgs=[image(&[255])];assert!(hit(&draws,&imgs,&[0,0],&pts,1.,1.,|_|None).is_err());assert!(hit(&draws,&imgs,&[1,1],&pts,1.,1.,|_|None).is_err());assert!(hit(&draws,&imgs,&[0],&pts,1.,1.,|_|None).is_err());assert_eq!(hit(&draws,&imgs,&[1,0],&pts,1.,1.,|_|None).unwrap(),Some(0));let unaligned=[Draw{first:1,count:3,image:0,mask:0}];assert!(hit(&unaligned,&imgs,&[0],&pts,1.,1.,|_|None).is_err());
 }
 #[test] fn rejects_invalid_and_ignores_degenerate_triangles(){
    let mut draws=[Draw{first:0,count:3,image:0,mask:0}];let pts=vec![point(0.,0.,1.),point(1.,0.,1.),point(2.,0.,1.)];let imgs=[image(&[255])];
    assert_eq!(hit(&draws,&imgs,&[0],&pts,1.,0.,|_|None).unwrap(),None);assert!(hit(&draws,&imgs,&[1],&pts,0.,0.,|_|None).is_err());
    draws[0].first=u32::MAX;assert!(hit(&draws,&imgs,&[0],&pts,0.,0.,|_|None).is_err());assert!(hit(&draws,&imgs,&[0],&pts,f64::NAN,0.,|_|None).is_err());
 }
}
