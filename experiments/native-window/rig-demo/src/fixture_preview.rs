//! Opt-in geometry stress based only on the checked-in 100-object fixture.
//! No textures, project editing, scripts, hierarchy, poses or parity claim.
use crate::project_inspect::inspect_reader;
use rig_core::{mesh::MeshInput,mesh_scene::NativeMeshScene};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Point {pub x:f32,pub y:f32,pub color:[f32;4]}
pub struct FixtureGeometry {pub canvas:[f32;2],pub triangles:Vec<Point>,pub meshes:usize}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Panel {pub x:f32,pub y:f32,pub width:f32,pub height:f32}
fn number(value:&Value,key:&str)->Result<f64,String> {
    value.get(key).and_then(Value::as_f64).filter(|x|x.is_finite()).ok_or_else(||format!("fixture: invalid {key}"))
}
fn must_be(value:&Value,key:&str,expected:f64)->Result<(),String> {
    if number(value,key)?!=expected {return Err(format!("fixture: unsupported {key}"));}Ok(())
}
/// Only the trusted checked-in fixture is exposed by the UI. The reader helper
/// validates the deliberately narrow subset and publishes nothing on failure.
pub fn bundled()->Result<FixtureGeometry,String> {
    parse(&include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")[..])
}
fn parse(bytes:&[u8])->Result<FixtureGeometry,String> {
    from_inspection(inspect_reader(bytes).map_err(|e|format!("fixture inspection: {e:?}"))?)
}
/// Restricted rest-geometry preview. Does not read assets or evaluate poses,
/// scripts, states or modules. Projects requiring unsupported object transforms
/// are rejected rather than guessed; a successful preview is not visual parity.
pub fn from_file(path:&std::path::Path)->Result<FixtureGeometry,String> {
    let inspection=crate::project_inspect::inspect_file(path).map_err(|e|format!("project inspection: {e:?}"))?;
    from_inspection(inspection)
}
fn from_inspection(inspection:crate::project_inspect::Inspection)->Result<FixtureGeometry,String> {
    if inspection.summary().version!=Some(9) {return Err("preview supports only project format 9".into());}
    let raw=inspection.raw();let canvas=&raw["canvas"];
    let cw=number(canvas,"width")?;let ch=number(canvas,"height")?;
    if cw<=0. || ch<=0. || cw>f32::MAX as f64 || ch>f32::MAX as f64{return Err("fixture: invalid canvas".into());}
    let objects=raw["objects"].as_array().ok_or("fixture: missing objects")?;
    let mut inputs=Vec::with_capacity(objects.len());let mut positions=Vec::with_capacity(objects.len());
    let mut indices=0usize;
    for o in objects {
        if o.get("enabled").and_then(Value::as_bool)!=Some(true) || o.get("kind").and_then(Value::as_str)!=Some("sprite") || !o["parentId"].is_null() {
            return Err("fixture: unsupported object".into());
        }
        if o.get("artPose").and_then(Value::as_object).is_none_or(|o|!o.is_empty()) {return Err("fixture: unsupported pose".into());}
        let id=o.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("fixture: missing id")?;
        let m=&o["artMesh"];if m.get("schema").and_then(Value::as_u64)!=Some(1){return Err("fixture: unsupported mesh".into());}
        let mesh:MeshInput=serde_json::from_value(m.clone()).map_err(|_|"fixture: malformed mesh")?;
        indices=indices.checked_add(mesh.triangles.len().checked_mul(3).ok_or("preview geometry too large")?).ok_or("preview geometry too large")?;
        if indices>3_000_000 {return Err("preview exceeds geometry memory budget".into());}
        let base=&o["base"];
        for (key,value) in [("rotation",0.),("sizeX",1.),("sizeY",1.),("skewX",0.),("skewY",0.),("opacity",1.),("visible",1.),("layer",0.)] {must_be(base,key,value)?;}
        let w=number(o,"width")?;let h=number(o,"height")?;
        if w<=0. || h<=0. {return Err("fixture: invalid object size".into());}
        let pivot=&o["pivot"];let x=number(base,"x")?-number(pivot,"x")?*w;let y=number(base,"y")?-number(pivot,"y")?*h;
        if !x.is_finite() || !y.is_finite(){return Err("fixture: invalid transform".into());}
        positions.push((x,y));inputs.push((id.to_owned(),mesh));
    }
    let scene=NativeMeshScene::new([0;16],1,&inputs).map_err(|e|format!("fixture mesh: {e}"))?;
    let frame=scene.evaluate(1,&HashMap::new(),&HashMap::new()).map_err(|e|format!("fixture frame: {e}"))?;
    let mut triangles=Vec::new();
    for (index,mesh) in frame.meshes.iter().enumerate() {
        // Budget expanded preview vertices, not project objects; input stays untouched.
        if triangles.len().checked_add(mesh.triangles.len()).is_none_or(|n|n>3_000_000) {return Err("preview exceeds geometry memory budget".into());}
        triangles.try_reserve(mesh.triangles.len()).map_err(|_|"fixture allocation failed")?;
        let color=[0.45+(index%5) as f32*0.1,0.55+(index%3) as f32*0.1,0.8,1.];
        let (ox,oy)=positions[index];
        for &i in mesh.triangles {
            let p=mesh.targets.get(i).ok_or("fixture: invalid index")?;let x=p.x+ox;let y=p.y+oy;
            if !x.is_finite() || !y.is_finite() || !(0.0..=cw).contains(&x) || !(0.0..=ch).contains(&y) {return Err("fixture: point outside canvas".into());}
            triangles.push(Point{x:x as f32,y:y as f32,color});
        }
    }
    Ok(FixtureGeometry{canvas:[cw as f32,ch as f32],triangles,meshes:frame.meshes.len()})
}
/// Initial camera zoom for a newly opened preview, in logical pixels per
/// project unit. The caller retains it across viewport/panel resizing.
pub fn initial_scale(scene:&FixtureGeometry,panel:Panel)->Option<f64> {
    let values=[panel.width,panel.height,scene.canvas[0],scene.canvas[1]];
    if values.iter().any(|v|!v.is_finite()) || panel.width<=40. || panel.height<=0. || scene.canvas[0]<=0. || scene.canvas[1]<=0. {return None;}
    Some(((panel.width as f64-40.)/scene.canvas[0] as f64).min(panel.height as f64/scene.canvas[1] as f64))
}
/// Convenience fit for one-off checks; interactive views retain their scale.
pub fn project(scene:&FixtureGeometry,viewport:[f32;2],panel:Panel)->Result<Vec<Point>,String> {
    project_at_scale(scene,viewport,panel,initial_scale(scene,panel).unwrap_or(1.))
}
#[derive(Clone,Copy,Default)]
struct ClipPoint {x:f64,y:f64,color:[f64;4]}
fn intersect(a:ClipPoint,b:ClipPoint,axis:usize,edge:f64)->ClipPoint {
    let av=if axis==0 {a.x}else{a.y};let bv=if axis==0 {b.x}else{b.y};
    let t=((edge-av)/(bv-av)).clamp(0.,1.);
    let mut p=ClipPoint{x:a.x+(b.x-a.x)*t,y:a.y+(b.y-a.y)*t,color:[0.;4]};
    for i in 0..4 {p.color[i]=a.color[i]+(b.color[i]-a.color[i])*t;}
    p
}
fn clip(input:&[ClipPoint],output:&mut [ClipPoint;8],axis:usize,edge:f64,greater:bool)->usize {
    if input.is_empty(){return 0;}
    let inside=|p:ClipPoint|if greater {if axis==0 {p.x>=edge}else{p.y>=edge}} else if axis==0 {p.x<=edge}else{p.y<=edge};
    let mut n=0;let mut prev=*input.last().unwrap();let mut prev_in=inside(prev);
    for &cur in input {
        let cur_in=inside(cur);
        if cur_in!=prev_in {output[n]=intersect(prev,cur,axis,edge);n+=1;}
        if cur_in {output[n]=cur;n+=1;}
        prev=cur;prev_in=cur_in;
    }
    n
}
/// Keep zoom fixed while centering the scene in the panel. Clip triangles to an
/// inner horizontal margin so the synthetic +/-20px motion stays inside even
/// when the panel becomes smaller than the scene. Clipping is in logical pixels.
pub fn project_at_scale(scene:&FixtureGeometry,viewport:[f32;2],panel:Panel,scale:f64)->Result<Vec<Point>,String> {
    let all=[viewport[0],viewport[1],panel.x,panel.y,panel.width,panel.height,scene.canvas[0],scene.canvas[1]];
    if all.iter().any(|x|!x.is_finite()) || viewport[0]<=0. || viewport[1]<=0. || panel.width<0. || panel.height<0. || scene.canvas[0]<=0. || scene.canvas[1]<=0. || panel.x<0. || panel.y<0. || panel.x+panel.width>viewport[0] || panel.y+panel.height>viewport[1] || !scale.is_finite() || scale<=0. {return Err("invalid fixture viewport".into());}
    if panel.width<=40. || panel.height<=0. {return Ok(Vec::new());}
    if scene.triangles.len()%3!=0 {return Err("invalid fixture triangles".into());}
    let (cw,ch)=(scene.canvas[0] as f64,scene.canvas[1] as f64);
    let x=panel.x as f64+(panel.width as f64-cw*scale)*0.5;
    let y=panel.y as f64+(panel.height as f64-ch*scale)*0.5;
    if !x.is_finite() || !y.is_finite() {return Err("invalid fixture projection".into());}
    let left=panel.x as f64+20.;let right=(panel.x+panel.width) as f64-20.;
    let top=panel.y as f64;let bottom=(panel.y+panel.height) as f64;
    let mut out=Vec::new();out.try_reserve(scene.triangles.len()).map_err(|_|"fixture allocation failed")?;
    for triangle in scene.triangles.chunks_exact(3) {
        let mut a=[ClipPoint::default();8];let mut b=[ClipPoint::default();8];
        for (dst,p) in a.iter_mut().zip(triangle) {
            if !p.x.is_finite() || !p.y.is_finite() || p.x<0. || p.y<0. || p.x>scene.canvas[0] || p.y>scene.canvas[1] || p.color.iter().any(|v|!v.is_finite() || !(0.0..=1.0).contains(v)) {return Err("invalid fixture point".into());}
            *dst=ClipPoint{x:x+p.x as f64*scale,y:y+p.y as f64*scale,color:p.color.map(|v|v as f64)};
        }
        let n=if a[..3].iter().all(|p|p.x>=left && p.x<=right && p.y>=top && p.y<=bottom) {3} else {
            let n=clip(&a[..3],&mut b,0,left,true);
            let n=clip(&b[..n],&mut a,0,right,false);
            let n=clip(&a[..n],&mut b,1,top,true);
            clip(&b[..n],&mut a,1,bottom,false)
        };
        if n<3 {continue;}
        let added=(n-2)*3;
        if out.len().checked_add(added).is_none_or(|n|n>6_000_000) {return Err("preview clipped geometry exceeds memory budget".into());}
        out.try_reserve(added).map_err(|_|"fixture allocation failed")?;
        for i in 1..n-1 {for p in [a[0],a[i],a[i+1]] {
            let px=(p.x/viewport[0] as f64*2.-1.) as f32;
            let py=(1.-p.y/viewport[1] as f64*2.) as f32;
            if !px.is_finite() || !py.is_finite(){return Err("invalid fixture projection".into());}
            out.push(Point{x:px,y:py,color:p.color.map(|v|v as f32)});
        }}
    }
    Ok(out)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn bundled_fixture_is_full_validated_mesh_not_placeholder_rectangles() {
        let f=bundled().unwrap();assert_eq!(f.canvas,[1000.,1000.]);assert_eq!(f.meshes,100);assert_eq!(f.triangles.len(),16200*3);
        assert_eq!((f.triangles[0].x,f.triangles[0].y),(10.,10.));
        let p=project(&f,[800.,600.],Panel{x:320.,y:0.,width:480.,height:600.}).unwrap();assert_eq!(p.len(),f.triangles.len());
        for v in &p {let x=(v.x+1.)*400.;let y=(1.-v.y)*300.;assert!(x>=340.-0.001 && x<=780.+0.001 && y>=-0.001 && y<=600.001);}
        assert!(project(&f,[800.,600.],Panel{x:320.,y:0.,width:40.,height:600.}).unwrap().is_empty());
        assert!(project(&f,[0.,600.],Panel{x:0.,y:0.,width:0.,height:600.}).is_err());
        assert!(project(&f,[800.,600.],Panel{x:320.,y:0.,width:f32::INFINITY,height:600.}).is_err());
        let bad=FixtureGeometry{canvas:[1.,1.],triangles:vec![Point{x:f32::NAN,y:0.,color:[1.;4]}],meshes:1};
        assert!(project(&bad,[800.,600.],Panel{x:320.,y:0.,width:480.,height:600.}).is_err());
    }
    #[test] fn retained_zoom_keeps_geometry_size_and_clips_on_resize() {
        let f=bundled().unwrap();
        let first=Panel{x:320.,y:0.,width:480.,height:600.};
        let scale=initial_scale(&f,first).unwrap();
        let a=project_at_scale(&f,[800.,600.],first,scale).unwrap();
        let larger=Panel{x:320.,y:0.,width:780.,height:900.};
        let b=project_at_scale(&f,[1100.,900.],larger,scale).unwrap();
        assert_eq!(a.len(),b.len());
        let distance=|v:&[Point],size:[f32;2]| ((v[1].x-v[0].x)*size[0]/2.,(v[1].y-v[0].y)*size[1]/2.);
        let d1=distance(&a,[800.,600.]);let d2=distance(&b,[1100.,900.]);
        assert!((d1.0-d2.0).abs()<0.0001 && (d1.1-d2.1).abs()<0.0001);
        let small=Panel{x:320.,y:10.,width:180.,height:120.};
        let clipped=project_at_scale(&f,[800.,600.],small,scale).unwrap();
        assert!(!clipped.is_empty());assert_eq!(clipped.len()%3,0);
        for p in clipped {let x=(p.x+1.)*400.;let y=(1.-p.y)*300.;
            assert!((340.-0.001..=480.+0.001).contains(&x));assert!((10.-0.001..=130.+0.001).contains(&y));}
        assert!(initial_scale(&f,Panel{x:0.,y:0.,width:40.,height:10.}).is_none());
        assert!(project_at_scale(&f,[800.,600.],small,f64::NAN).is_err());
    }
    #[test] fn read_only_file_preview_matches_fixture_and_rejects_unsupported_transforms() {
        use std::{fs,time::{SystemTime,UNIX_EPOCH}};
        let path=std::env::temp_dir().join(format!("yappy-preview-{}-{}.json",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let original=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        fs::write(&path,original).unwrap();
        let result=from_file(&path).unwrap();let embedded=bundled().unwrap();
        assert_eq!(result.triangles,embedded.triangles);assert_eq!(fs::read(&path).unwrap(),original);
        let mut raw:serde_json::Value=serde_json::from_slice(original).unwrap();
        raw["objects"][0]["base"]["rotation"]=serde_json::json!(1);
        let altered=serde_json::to_vec(&raw).unwrap();fs::write(&path,&altered).unwrap();
        assert!(from_file(&path).is_err());assert_eq!(fs::read(&path).unwrap(),altered);
        fs::remove_file(path).unwrap();
    }
    #[test] fn rejects_other_inputs_without_partial_geometry() {
        assert!(parse(br#"{"objects":[],"canvas":{"width":0,"height":1}}"#).is_err());
        assert!(parse(br#"{"objects":[{"enabled":true,"kind":"sprite","parentId":"parent"}],"canvas":{"width":1,"height":1}}"#).is_err());
        assert!(parse(b"{").is_err());
    }
}
