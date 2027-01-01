//! Limited static sprite/mesh-shape preview, not complete project playback.
//! Matches the original renderer's neutral base pose, never interprets scripts
//! except for its static layer/inherit ordering. Unsupported art is rejected.
use crate::{project_images::{self,Image},project_inspect::{self,Inspection},fixture_preview::{Point,FixtureGeometry}};
use std::{cmp::Ordering,collections::HashMap,rc::Rc};
#[repr(C)]
#[derive(Debug,Clone,Copy)] pub struct Draw {pub first:u32,pub count:u32,pub image:u32,pub mask:u32}
pub struct StaticProject {pub requires_window_masks:bool,pub requires_media:bool,pub geometry:FixtureGeometry,pub draws:Vec<Draw>,pub images:Vec<Rc<Image>>,pub draw_ids:Vec<String>,pub local_rects:Vec<Option<[f64;4]>>,pub mask_sources:HashMap<u32,Rc<Image>>,pub(crate) gif_assets:HashMap<String,Rc<crate::gif_media::GifMedia>>}
/// A base edit must not silently reload a changed sidecar image. Compare the
/// decoded sprite and shape inputs by object ID, independent of draw order.
/// Rasterized mask outputs are excluded because transforms may change them;
/// file-mask source images and drawable shape bounds must stay unchanged.
/// Shared textures are compared once, avoiding O(draws * image bytes).
pub(crate) fn ensure_same_sprite_images(before:&StaticProject,after:&StaticProject)->Result<(),String>{
    use std::collections::{HashMap,HashSet};
    if before.draw_ids.len()!=before.draws.len()||after.draw_ids.len()!=after.draws.len()||before.local_rects.len()!=before.draws.len()||after.local_rects.len()!=after.draws.len()||before.draws.len()!=after.draws.len(){return Err("sprite image layout changed".into());}
    let mut by_id=HashMap::with_capacity(before.draws.len());
    for (index,id) in before.draw_ids.iter().enumerate(){if by_id.insert(id.as_str(),index).is_some(){return Err("duplicate source sprite ID".into());}}
    let mut seen=HashSet::new();let mut compared=HashSet::new();let mut compared_masks=HashSet::new();
    for (index,id) in after.draw_ids.iter().enumerate(){
        if !seen.insert(id.as_str()){return Err("duplicate candidate sprite ID".into());}
        let source=*by_id.get(id.as_str()).ok_or("sprite image layout changed")?;
        if before.local_rects[source]!=after.local_rects[index]{return Err(format!("drawable surface bounds changed while preparing edit: {id}"));}
        let left=before.draws[source].image as usize;let right=after.draws[index].image as usize;
        let a=before.images.get(left).ok_or("invalid source sprite image")?;let b=after.images.get(right).ok_or("invalid candidate sprite image")?;
        if compared.insert((left,right))&&!Rc::ptr_eq(a,b)&&(a.width!=b.width||a.height!=b.height||a.rgba!=b.rgba){return Err(format!("sprite image changed while preparing edit: {id}"));}
        match (before.mask_sources.get(&before.draws[source].mask),after.mask_sources.get(&after.draws[index].mask)) {
            (None,None)=>{},(Some(a),Some(b))=>{
                let key=(Rc::as_ptr(a),Rc::as_ptr(b));
                if compared_masks.insert(key)&&!Rc::ptr_eq(a,b)&&(a.width!=b.width||a.height!=b.height||a.rgba!=b.rgba){return Err(format!("mask image changed while preparing edit: {id}"));}
            },
            _=>return Err(format!("mask image changed while preparing edit: {id}")),
        }
    }
    Ok(())
}
// Account for each retained full-canvas mask before constructing its pixels.
// The previous frame and temporary raster buffers are separate from this cap.
fn reserve_mask_surface(total:&mut usize,canvas:[f32;2],limit:usize)->Result<(),String>{
    let (width,height)=crate::static_masks::canvas_size(canvas)?;
    let bytes=(width as usize).checked_mul(height as usize).and_then(|n|n.checked_mul(4)).ok_or("masks exceed preview memory budget")?;
    *total=total.checked_add(bytes).filter(|n|*n<=limit).ok_or("masks exceed preview memory budget")?;Ok(())
}
// Match mask normalization before choosing the publication path.
fn mask_ready(mask:&serde_json::Value,has_file:bool,objects:&[serde_json::Value],ids:&HashMap<String,usize>)->Result<bool,String>{
    Ok(match mask.get("kind").and_then(|v|v.as_str()).unwrap_or("") {
        "points"=>crate::static_masks::normalized_points(mask.get("points"))?.len()>=3,
        "file"=>has_file,
        "shape"=>mask.get("shapeId").and_then(|v|v.as_str()).and_then(|id|ids.get(id)).is_some_and(|&i|objects[i]["kind"].as_str()==Some("shape")),
        _=>false,
    })
}
fn num(v:&serde_json::Value,key:&str)->Result<f64,String>{v.get(key).and_then(|x|x.as_f64()).filter(|x|x.is_finite()).ok_or_else(||format!("invalid {key}"))}
fn parent_index(v:&serde_json::Value,ids:&HashMap<String,usize>)->Result<Option<usize>,String>{
    match v.get("parentId") {None|Some(serde_json::Value::Null)=>Ok(None),Some(p)=>{let id=p.as_str().ok_or("invalid parent")?;Ok(Some(*ids.get(id).ok_or("missing parent")?))}}
}
fn path_for(i:usize,parents:&[Option<usize>],enabled:&[bool])->Result<(Vec<usize>,bool),String>{
    let mut path=Vec::new();let mut cursor=Some(i);let mut visible=true;
    while let Some(n)=cursor {if path.len()>=4096{return Err("hierarchy exceeds preview memory budget".into());}if path.contains(&n){return Err("cyclic object hierarchy".into());}if path.len()>=parents.len(){return Err("cyclic object hierarchy".into());}path.push(n);visible &= enabled[n];cursor=parents[n];}
    path.reverse();Ok((path,visible))
}
fn layer_for(mut i:usize,objects:&[serde_json::Value],parents:&[Option<usize>])->Result<f64,String>{
    for _ in 0..=objects.len() {
        let o=&objects[i];let base=num(&o["base"],"layer")?;
        if o.get("baseBindings").and_then(|v|v.get("layer")).is_some_and(|v|!v.is_null() && v!=false && v!="") {return Ok(base);}
        // Match resolveLayer's static behavior; formulas use base when no frame.
        let expression=o.get("script").and_then(|s|s.as_str()).and_then(crate::animated_order::layer_expression);
        if let Some(value)=expression.and_then(crate::animated_order::numeric_layer){return Ok(value);}
        if expression==Some("inherit") {if let Some(p)=parents[i] {i=p;continue;}}
        return Ok(base)
    }
    Err("cyclic layer inheritance".into())
}
fn frontness(a:&[usize],b:&[usize])->Ordering{
    for (x,y) in a.iter().zip(b) {if x!=y{return y.cmp(x);}}
    a.len().cmp(&b.len())
}
pub fn from_inspection(inspection:&Inspection)->Result<StaticProject,String>{from_inspection_at(inspection,None)}
pub fn from_inspection_at(inspection:&Inspection,project:Option<&std::path::Path>)->Result<StaticProject,String>{from_inspection_at_inner(inspection,project,false,false,false).map(|(scene,_)|scene)}
/// Experimental scene compilation only: feathered masks are placeholders
/// until the per-window playback path stages and publishes the matching frame.
/// Callers must never display this scene through the static/legacy GPU path.
pub fn from_inspection_at_with_window_masks(inspection:&Inspection,project:Option<&std::path::Path>)->Result<StaticProject,String>{from_inspection_at_inner(inspection,project,true,false,false).map(|(scene,_)|scene)}
/// Experimental CPU-only scene compilation. The returned first-frame scene is
/// intentionally crate-private and must never be given to any renderer before
/// every GIF texture and dependent mask can be published atomically.
pub(crate) fn from_inspection_at_with_gifs(inspection:&Inspection,project:Option<&std::path::Path>)->Result<(StaticProject,HashMap<String,Rc<crate::gif_media::GifMedia>>),String>{from_inspection_at_inner(inspection,project,true,true,false)}
/// CPU-only mesh-mask preparation. This internal entry point is not a preview
/// loader; any mesh source forces per-window placeholders and the ordinary
/// playback/cache constructors continue to reject the scene.
pub(crate) fn from_inspection_for_mesh_cpu(inspection:&Inspection,project:Option<&std::path::Path>)->Result<StaticProject,String>{from_inspection_at_inner(inspection,project,true,false,true).map(|(scene,_)|scene)}
/// Program-minimum refusals for the whole project, checked before any object
/// is drawn. Disabled objects are not exempt: a refused feature must never be
/// dropped silently, so the whole project is refused instead. Enabled Twitch
/// modules are refused by the playback constructor, not here, because the
/// Twitch tests build static projects with synthetic input.
fn reject_unsupported_in_native(raw:&serde_json::Value)->Result<(),String>{
    for (i,o) in raw["objects"].as_array().into_iter().flatten().enumerate() {
        if o["kind"].as_str()==Some("text") {return Err(format!("object {i}: object kind text not supported in the native preview (text is refused, not dropped)"));}
        if let Some(name)=o["script"].as_str().and_then(media_command) {return Err(format!("object {i}: media command {name}() is not supported in the native preview"));}
    }
    if let Some(name)=raw["globals"].as_str().and_then(media_command) {return Err(format!("globals: media command {name}() is not supported in the native preview"));}
    Ok(())
}

/// First bare play/seek/pause/stop call in a script. `replay(` or `stopped(`
/// do not match; `play (` with spaces does. Errs on the side of refusing.
fn media_command(script:&str)->Option<&'static str> {
    const NAMES:[&str;4]=["play","seek","pause","stop"];
    let bytes=script.as_bytes();
    for name in NAMES {
        let mut from=0;
        while let Some(pos)=script[from..].find(name) {
            let start=from+pos;let end=start+name.len();
            let word_start=start==0||!(bytes[start-1].is_ascii_alphanumeric()||bytes[start-1]==b'_');
            let mut j=end;while j<bytes.len()&&bytes[j]==b' '{j+=1;}
            if word_start&&j<bytes.len()&&bytes[j]==b'('{return Some(name);}
            from=end;
        }
    }
    None
}
fn from_inspection_at_inner(inspection:&Inspection,project:Option<&std::path::Path>,allow_window_masks:bool,allow_gif:bool,allow_mesh_cpu:bool)->Result<(StaticProject,HashMap<String,Rc<crate::gif_media::GifMedia>>),String>{
    let mut requires_window_masks=false;
    let schema=if inspection.summary().version==Some(crate::draft_export::NATIVE_COPY_VERSION){
        crate::draft_export::validate_native_discriminator(inspection.raw())?
    }else{inspection.summary().version};
    if !matches!(schema,Some(6|9|10)){return Err("static preview supports project format 6, 9 or 10".into());}
    reject_unsupported_in_native(inspection.raw())?;
    let raw=inspection.raw();let cw=num(&raw["canvas"],"width")?;let ch=num(&raw["canvas"],"height")?;
    if cw<=0.||ch<=0.||cw>f32::MAX as f64||ch>f32::MAX as f64{return Err("invalid canvas".into());}
    let objects=raw["objects"].as_array().ok_or("missing objects")?;
    let mut ids=HashMap::new();let mut enabled=Vec::new();
    for (i,o) in objects.iter().enumerate(){let id=o["id"].as_str().filter(|s|!s.is_empty()).ok_or("invalid object id")?;if ids.insert(id.to_string(),i).is_some(){return Err("duplicate object id".into());}enabled.push(o["enabled"].as_bool().ok_or("invalid enabled flag")?);}
    let parents=objects.iter().map(|o|parent_index(o,&ids)).collect::<Result<Vec<_>,_>>()?;
    let mut paths=Vec::with_capacity(objects.len());let mut path_entries=0usize;
    for i in 0..objects.len() {let path=path_for(i,&parents,&enabled)?;path_entries=path_entries.checked_add(path.0.len()).filter(|n|*n<=4_000_000).ok_or("hierarchy exceeds preview memory budget")?;paths.push(path);}
    // A disabled hierarchy cannot draw. Do not decode stale references on
    // groups, shapes or disabled objects; enabled drawables still fail closed
    // if their actual image or file mask is unavailable. Only still image
    // media can use this path: animated files are rejected by the decoder.
    let drawable:Vec<_>=objects.iter().enumerate().map(|(i,o)|paths[i].1 && (o["kind"].as_str()==Some("sprite") || (o["kind"].as_str()==Some("media") && !matches!(o["media"]["type"].as_str(),Some("video"|"audio"))))).collect();
    let images=if allow_gif {project_images::experimental_drawable_images_with_gifs(inspection,project,&drawable)}else{project_images::drawable_images(inspection,project,&drawable)}.map_err(|e|format!("image object {}: {}",e.object,e.reason))?;
    let mut items=Vec::new();let mut shape_images:Vec<Option<Rc<Image>>>=vec![None;objects.len()];let mut shape_rects:Vec<Option<[f64;4]>>=vec![None;objects.len()];let mut shape_bytes=0usize;
    for (i,o) in objects.iter().enumerate(){
        let kind=o["kind"].as_str().ok_or("invalid object kind")?;
        // Disabled objects and their descendants never draw. Check this before
        // rejecting a kind whose rendering we do not support yet.
        if !paths[i].1 {continue;}
        if kind=="group" || (kind=="shape" && o.get("shape").and_then(|s|s.get("draw")).and_then(|v|v.as_bool())==Some(false)){continue;}
        if kind=="media" && matches!(o["media"]["type"].as_str(),Some("video"|"audio")){return Err(format!("object {i}: only static image media supported"));}
        if kind!="sprite" && kind!="shape" && kind!="media"{return Err(format!("object {i}: object kind {kind} not supported"));}
        // Keep base-hidden drawables: live scripts may reveal them.
        let _=num(&o["base"],"visible")?;
        if o.get("artMesh").is_none_or(|m|m.is_null()) && o.get("artPose").and_then(|v|v.as_object()).is_some_and(|p|!p.is_empty()) {return Err(format!("object {i}: pose without mesh"));}
        for key in ["material","normal","colors","effects"] {
            if o.get(key).is_some_and(|v|!v.is_null() && v!=false && !v.as_array().is_some_and(|a|a.is_empty()) && !v.as_object().is_some_and(|o|o.is_empty())) {return Err(format!("object {i}: {key} not supported"));}
        }
        if kind=="shape" {
            let remaining=(128usize*1024*1024).checked_sub(shape_bytes).ok_or("shape surfaces exceed preview memory budget")?;let image=if o.get("artMesh").is_some_and(|v|!v.is_null()){crate::shape_content::rasterize_with_budget(o,remaining)?}else{let (image,rect)=crate::shape_content::rasterize_expanded_with_budget(o,remaining)?;shape_rects[i]=Some(rect);image};let image=Rc::new(image);shape_bytes=shape_bytes.checked_add(image.rgba.len()).filter(|n|*n<=128*1024*1024).ok_or("shape surfaces exceed preview memory budget")?;shape_images[i]=Some(image);
        }else if images.images[i].is_none(){return Err(format!("object {i}: image missing"));}
        items.push((i,layer_for(i,objects,&parents)?));
    }
    items.sort_by(|(a,la),(b,lb)|la.total_cmp(lb).then_with(||frontness(&paths[*a].0,&paths[*b].0)));
    // A later drawable may be the first one requiring screen-space feather.
    // Choose the publication path before allocating any full-canvas mask.
    for (i,_) in &items {
        let o=&objects[*i];if o["kind"].as_str()==Some("shape"){continue;}
        let Some(mask)=o.get("mask").filter(|m|!m.is_null()) else{continue};
        if !mask_ready(mask,images.masks[*i].is_some(),objects,&ids)?{continue;}
        // Deferred window/GIF textures are placeholders. Validate their shape
        // source now too: otherwise mesh-backed masks appear to load but only
        // fail on the first frame, after a host may have allocated resources.
        if mask["kind"].as_str()==Some("shape") {let shape=mask["shapeId"].as_str().and_then(|id|ids.get(id)).and_then(|&index|objects.get(index)).ok_or("missing mask shape")?;if shape.get("artMesh").is_some_and(|v|!v.is_null())&&allow_mesh_cpu{requires_window_masks=true;}else{crate::static_masks::reject_meshed_shape(shape)?;}}
        let feather=match mask.get("feather"){None=>0.,Some(v)=>crate::static_masks::smoothing_number(v)?.unwrap_or(0.)};
        if feather>0. {
            if !allow_window_masks{return Err(format!("object {i}: feathered mask not supported"));}
            if feather>32. {return Err(format!("object {i}: mask feather exceeds experimental budget"));}
            requires_window_masks=true;
        }
    }
    // Such scenes must be hidden until all per-window crops are staged. Keep
    // logical texture indices while sharing one tiny transparent placeholder.
    let window_only=requires_window_masks||!images.animations.is_empty();
    let placeholder=Rc::new(Image{width:1,height:1,rgba:vec![0,0,0,0]});
    let mut triangles=Vec::new();let mut draws=Vec::new();let mut draw_ids=Vec::new();let mut local_rects=Vec::new();
    // A harmless dummy binding is used for draws without a mask.
    let mut unique=vec![Rc::new(Image{width:1,height:1,rgba:vec![255,255,255,255]})];
    let mut mask_cache=HashMap::<usize,usize>::new();let mut mask_sources=HashMap::new();let mut mask_bytes=0usize;
    // Compile source meshes once; each inherited target uses the same neutral
    // frame and is completely prepared before this scene is returned.
    let inherited=if items.iter().any(|(i,_)|objects[*i].get("deformParent").and_then(|v|v.as_bool())==Some(true) && objects[*i].get("artMesh").is_some_and(|m|!m.is_null())){Some(crate::animated_meshes::AnimatedMeshes::compile(inspection)?)}else{None};
    let neutral=rig_core::Frame::default();
    for (i,_) in items {
        let o=&objects[i];let base=&o["base"];let pivot=&o["pivot"];let w=num(o,"width")?;let h=num(o,"height")?;
        if w<=0.||h<=0.{return Err(format!("object {i}: invalid dimensions"));}
        let angle=num(base,"rotation")?.to_radians();let(skx,sky)=(num(base,"skewX")?.to_radians().tan(),num(base,"skewY")?.to_radians().tan());
        let (sx,sy)=(num(base,"sizeX")?,num(base,"sizeY")?);let (co,si)=(angle.cos(),angle.sin());
        let(a,b,c,d)=(co*sx-si*sy*sky,si*sx+co*sy*sky,co*sx*skx-si*sy,si*sx*skx+co*sy);
        let(x,y)=(num(base,"x")?,num(base,"y")?);let(left,top)=(-num(pivot,"x")?*w,-num(pivot,"y")?*h);let opacity=num(base,"opacity")?.clamp(0.,1.) as f32;let alpha=if num(base,"visible")?==0. {0.}else{opacity};
        let image=if o["kind"].as_str()==Some("shape"){shape_images[i].as_ref()}else{images.images[i].as_ref()}.ok_or("drawable image missing")?;let image_index=if let Some(j)=unique.iter().position(|im|Rc::ptr_eq(im,image)){j}else{unique.push(image.clone());unique.len()-1};
        // WebView never applies an object's own mask to a shape or group.
        let (mask_index,mode)=if let Some(mask)=o.get("mask").filter(|m|!m.is_null() && o["kind"].as_str()!=Some("shape")) {
            // normalizeMask discards unrecognized kinds before rendering.
            let kind=mask.get("kind").and_then(|v|v.as_str()).unwrap_or("");
            if !mask_ready(mask,images.masks[i].is_some(),objects,&ids)? {(0,-1.)} else {
                let inverted=mask.get("invert").and_then(|v|v.as_bool())==Some(true);
                let index=match kind {
                    "shape"=>{
                        let shape_id=mask.get("shapeId").and_then(|v|v.as_str()).filter(|v|!v.is_empty()).ok_or_else(||format!("object {i}: missing mask shape"))?;
                        let shape_index=*ids.get(shape_id).ok_or_else(||format!("object {i}: missing mask shape"))?;
                        if objects[shape_index]["kind"].as_str()!=Some("shape"){return Err(format!("object {i}: mask source is not a shape"));}
                        if let Some(&index)=mask_cache.get(&shape_index){index}else{
                            let image=if window_only {placeholder.clone()}else{
                                reserve_mask_surface(&mut mask_bytes,[cw as f32,ch as f32],128*1024*1024)?;
                                Rc::new(crate::static_masks::rasterize_shape(&objects[shape_index],[cw as f32,ch as f32])?)
                            };
                            let index=unique.len();unique.push(image);mask_cache.insert(shape_index,index);index
                        }
                    },
                    "points"=>{
                        let image=if window_only {placeholder.clone()}else{
                            reserve_mask_surface(&mut mask_bytes,[cw as f32,ch as f32],128*1024*1024)?;
                            Rc::new(crate::static_masks::rasterize_points(o,[cw as f32,ch as f32],&Default::default())?)
                        };
                        let index=unique.len();unique.push(image);index
                    },
                    "file"=>{
                        let source=images.masks[i].as_ref().ok_or_else(||format!("object {i}: mask image missing"))?;
                        let image=if window_only {placeholder.clone()}else{
                            reserve_mask_surface(&mut mask_bytes,[cw as f32,ch as f32],128*1024*1024)?;
                            Rc::new(crate::static_masks::rasterize_file(o,source,[cw as f32,ch as f32],&Default::default())?)
                        };
                        let index=unique.len();unique.push(image);mask_sources.insert(u32::try_from(index).map_err(|_|"too many masks")?,source.clone());index
                    },
                    _=>return Err(format!("object {i}: mask kind {kind} not supported")),
                };
                (index,if inverted{1.}else{0.})
            }
        } else {(0,-1.)};
        let first=u32::try_from(triangles.len()).map_err(|_|"too many preview vertices")?;
        let mut local=Vec::<(f64,f64,f64,f64)>::new();let mut deformed_world:Option<Vec<rig_core::Vec2>>=None;
        if let Some(mesh)=o.get("artMesh").filter(|m|!m.is_null()) {
            if mesh.get("schema").and_then(|v|v.as_u64())!=Some(1){return Err(format!("object {i}: unsupported art mesh schema"));}
            let next=mesh.get("nextId").and_then(|v|v.as_u64()).ok_or_else(||format!("object {i}: invalid mesh nextId"))?;
            let input:rig_core::mesh::MeshInput=serde_json::from_value(mesh.clone()).map_err(|_|format!("object {i}: invalid art mesh"))?;
            if input.vertices.len()>65535||input.triangles.len()>131072{return Err(format!("object {i}: mesh exceeds source format budget"));}
            for v in &input.vertices {
                let digits=v.id.strip_prefix('v').filter(|s|!s.is_empty()).ok_or_else(||format!("object {i}: invalid vertex id"))?;
                if (digits.len()>1 && digits.starts_with('0')) || !digits.bytes().all(|c|c.is_ascii_digit()) || digits.parse::<u64>().ok().is_none_or(|n|n>=next||n>9_007_199_254_740_991) {return Err(format!("object {i}: invalid vertex id"));}
            }
            let compiled=rig_core::mesh::CompiledMesh::compile(&input).map_err(|e|format!("object {i}: invalid art mesh: {e}"))?;
            let mut offsets=rig_core::mesh::MeshOffsets::new();
            if let Some(pose)=o.get("artPose").filter(|p|!p.is_null()) {
                let pose=pose.as_object().ok_or_else(||format!("object {i}: invalid art pose"))?;
                let ids:std::collections::HashSet<_>=input.vertices.iter().map(|v|v.id.as_str()).collect();
                for (id,p) in pose {if !ids.contains(id.as_str()){return Err(format!("object {i}: pose references missing vertex"));}offsets.insert(id.clone(),rig_core::Vec2{x:num(p,"x")?,y:num(p,"y")?});}
            }
            let evaluated=compiled.evaluate(&offsets,&rig_core::mesh::MeshOffsets::new());
            if o.get("deformParent").and_then(|v|v.as_bool())==Some(true) {
                let mesh=inherited.as_ref().ok_or("missing inherited mesh stage")?;
                let inputs=if evaluated.triangles.is_empty(){vec![rig_core::Vec2{x:0.,y:0.},rig_core::Vec2{x:w,y:0.},rig_core::Vec2{x:w,y:h},rig_core::Vec2{x:0.,y:h}]}else{evaluated.targets.clone()};
                let mut world=Vec::with_capacity(inputs.len());for p in inputs {let(px,py)=(left+p.x,top+p.y);world.push(rig_core::Vec2{x:a*px+c*py+x,y:b*px+d*py+y});}
                let positions=mesh.inherited_world(inspection,&neutral,i,&world)?;
                let indices:Vec<usize>=if evaluated.triangles.is_empty(){vec![0,1,2,0,2,3]}else{evaluated.triangles.to_vec()};
                let mut expanded=Vec::new();expanded.try_reserve(indices.len()).map_err(|_|"inherited geometry allocation failed")?;for index in indices {expanded.push(*positions.get(index).ok_or("invalid inherited mesh index")?);}deformed_world=Some(expanded);
            }
            local.try_reserve(evaluated.triangles.len()).map_err(|_|"preview vertex allocation failed")?;
            for &j in evaluated.triangles {let p=evaluated.targets[j];let uv=evaluated.uv[j];local.push((p.x,p.y,uv.x,uv.y));}
            // Loose editor points without faces do not clip the image.
            if evaluated.triangles.is_empty(){local.extend([(0.,0.,0.,0.),(w,0.,1.,0.),(w,h,1.,1.),(0.,0.,0.,0.),(w,h,1.,1.),(0.,h,0.,1.)]);}
        }else{let [x0,y0,x1,y1]=shape_rects[i].unwrap_or([0.,0.,w,h]);local.extend([(x0,y0,0.,0.),(x1,y0,1.,0.),(x1,y1,1.,1.),(x0,y0,0.,0.),(x1,y1,1.,1.),(x0,y1,0.,1.)]);}
        triangles.try_reserve(local.len()).map_err(|_|"preview vertex allocation failed")?;
        for (vertex,(u,v,tx,ty)) in local.into_iter().enumerate() {
            let(px,py)=(left+u,top+v);let world=if let Some(points)=&deformed_world {*points.get(vertex).ok_or("invalid inherited geometry")?}else{rig_core::Vec2{x:a*px+c*py+x,y:b*px+d*py+y}};let point=Point{x:world.x as f32,y:world.y as f32,color:[0.,0.,mode,alpha],uv:[tx as f32,ty as f32]};
            if !point.x.is_finite()||!point.y.is_finite()||!point.uv[0].is_finite()||!point.uv[1].is_finite(){return Err(format!("object {i}: nonfinite transform or UV"));}triangles.push(point);
        }
        let count=u32::try_from(triangles.len()).map_err(|_|"too many preview vertices")?.checked_sub(first).ok_or("invalid preview draw")?;
        draw_ids.push(o["id"].as_str().ok_or("invalid object id")?.to_owned());local_rects.push(shape_rects[i]);
        draws.push(Draw{first,count,image:u32::try_from(image_index).map_err(|_|"too many images")?,mask:u32::try_from(mask_index).map_err(|_|"too many masks")?});
    }
    let scene=StaticProject{requires_window_masks,requires_media:!images.animations.is_empty(),geometry:FixtureGeometry{canvas:[cw as f32,ch as f32],triangles,meshes:draws.len()},draws,images:unique,draw_ids,local_rects,mask_sources,gif_assets:images.animations.clone()};
    Ok((scene,images.animations))
}
pub fn project(scene:&StaticProject,viewport:[f32;2],panel:crate::fixture_preview::Panel,scale:f64)->Result<Vec<Point>,String>{
    if scene.requires_window_masks||scene.requires_media{return Err("scene requires per-window mask publication".into());}
    let t=crate::fixture_preview::clip_transform(&scene.geometry,viewport,panel,scale)?;
    let mut out=Vec::new();out.try_reserve_exact(scene.geometry.triangles.len()).map_err(|_|"preview allocation failed")?;
    for p in &scene.geometry.triangles {let mut p=*p;p.color[0]=p.x/scene.geometry.canvas[0].ceil();p.color[1]=p.y/scene.geometry.canvas[1].ceil();p.x=p.x*t[0]+t[2];p.y=p.y*t[1]+t[3];if !p.x.is_finite()||!p.y.is_finite(){return Err("invalid projection".into());}out.push(p);}
    Ok(out)
}
pub fn from_bytes(bytes:&[u8])->Result<StaticProject,String>{from_bytes_at(bytes,None)}
pub fn from_bytes_at(bytes:&[u8],path:Option<&std::path::Path>)->Result<StaticProject,String>{let inspection=project_inspect::inspect_reader(bytes).map_err(|e|format!("project inspection: {e:?}"))?;from_inspection_at(&inspection,path)}
/// Opt-in decoder; feathered projects require per-window GPU publication.
pub fn from_bytes_at_with_window_masks(bytes:&[u8],path:Option<&std::path::Path>)->Result<StaticProject,String>{let inspection=project_inspect::inspect_reader(bytes).map_err(|e|format!("project inspection: {e:?}"))?;from_inspection_at_with_window_masks(&inspection,path)}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn window_only_scene_defers_all_mask_surfaces_even_when_feather_is_last(){
    use crate::window_playback::{WindowPlaybackMasks,WindowViewSpec};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="polygon".into();a["script"]="".into();a["base"]["x"]=10.into();a["base"]["y"]=10.into();a["width"]=20.into();a["height"]=20.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});
    let mut b=a.clone();b["id"]="file".into();b["mask"]=serde_json::json!({"kind":"file","file":a["image"].clone(),"feather":0});
    let mut c=a.clone();c["id"]="feather".into();c["mask"]["feather"]=2.into();
    raw["canvas"]=serde_json::json!({"width":20000,"height":100});raw["objects"]=serde_json::json!([a,b,c]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    assert!(from_inspection(&inspection).is_err());let scene=Rc::new(from_inspection_at_with_window_masks(&inspection,None).unwrap());assert!(scene.requires_window_masks);assert_eq!(scene.draws.len(),3);
    let mut indices=std::collections::HashSet::new();for draw in &scene.draws {assert_ne!(draw.mask,0);assert!(indices.insert(draw.mask));let image=&scene.images[draw.mask as usize];assert_eq!((image.width,image.height),(1,1));assert_eq!(image.rgba,[0,0,0,0]);}
    let file=scene.draw_ids.iter().position(|id|id=="file").unwrap();assert!(scene.mask_sources.contains_key(&scene.draws[file].mask));
    assert!(project(&scene,[100.,100.],crate::fixture_preview::Panel{x:0.,y:0.,width:100.,height:100.},1.).is_err());
    let mut playback=crate::project_playback::ProjectPlayback::new(scene,inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();assert!(frame.masks.is_empty());
    let windows=WindowPlaybackMasks::new(&playback,&[1,2]).unwrap();let view=|id,scale|WindowViewSpec{id,width:100,height:100,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let candidate=windows.stage(&playback,&frame,&[view(1,1.),view(2,2.)]).unwrap();for view in candidate.payload().views(){assert_eq!(view.masks.len(),3);assert!(view.masks.iter().any(|m|m.image.rgba.len()>4));}
    // Disabling the only feathered mask must retain the legacy full-canvas
    // safety limit, rather than accidentally exposing placeholder textures.
    raw["objects"][2]["enabled"]=false.into();let ordinary=project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();assert!(from_inspection_at_with_window_masks(&ordinary,None).is_err());
 }
 #[test] fn mandatory_window_scene_preserves_shared_shape_identity_and_normalization(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="a".into();a["script"]="".into();a["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":3});let mut b=a.clone();b["id"]="b".into();b["mask"]["feather"]=0.into();
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":"parent","deformParent":true,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});let mut parent=raw["objects"][0].clone();parent["id"]="parent".into();parent["enabled"]=false.into();
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([a,b,shape,parent]);let inspection=project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=from_inspection_at_with_window_masks(&inspection,None).unwrap();assert!(scene.requires_window_masks);assert_eq!(scene.draws.len(),2);assert_eq!(scene.draws[0].mask,scene.draws[1].mask);let placeholder=&scene.images[scene.draws[0].mask as usize];assert_eq!(placeholder.rgba.len(),4);let layout=crate::window_masks::WindowMasks::independent_layout(&scene,&inspection).unwrap();assert_ne!(layout.draws()[0].mask,layout.draws()[1].mask);assert!(crate::animated_masks::AnimatedMasks::compile(&scene,&inspection).is_ok());let mut frame=rig_core::Frame::default();frame.objects.insert("cut".into(),Default::default());let region=crate::static_masks::MaskRegion::new([0.,0.],[1.,1.],[100,100]).unwrap();let staged=layout.stage(&frame,&scene.geometry.triangles,&[(0,region),(1,region)]).unwrap();assert_eq!(staged.updates().len(),2);for update in staged.updates(){assert!(update.image.rgba[(10*100+10)*4+3]>240);assert_eq!(update.image.rgba[(80*100+80)*4+3],0);}
    raw["objects"][0]["mask"]["shapeId"]="missing".into();let inspection=project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=from_inspection_at_with_window_masks(&inspection,None).unwrap();assert!(!scene.requires_window_masks);let draw=scene.draw_ids.iter().position(|id|id=="a").unwrap();assert_eq!(scene.draws[draw].mask,0);let draw=scene.draw_ids.iter().position(|id|id=="b").unwrap();let mask=&scene.images[scene.draws[draw].mask as usize];assert_eq!((mask.width,mask.height),(100,100));
 }
 #[test] fn deferred_scenes_reject_mesh_shape_sources_before_allocating_placeholders(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mesh=raw["objects"][0]["artMesh"].clone();let mut masked=raw["objects"][0].clone();masked.as_object_mut().unwrap().remove("artMesh");masked["id"]="masked".into();masked["parentId"]=serde_json::Value::Null;masked["script"]="".into();masked["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":2});let mut ordinary=masked.clone();ordinary["id"]="ordinary".into();ordinary["mask"]=serde_json::Value::Null;
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":false,"parentId":null,"script":"","width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([masked,ordinary,shape]);let inspect=|v:&serde_json::Value|project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let initial=inspect(&raw);let scene=from_inspection_at_with_window_masks(&initial,None).unwrap();assert!(scene.requires_window_masks);assert!(crate::window_masks::WindowMasks::independent_layout(&scene,&initial).is_ok());assert!(crate::animated_masks::AnimatedMasks::compile(&scene,&initial).is_ok());
    raw["objects"][2]["artMesh"]=mesh;let meshed=inspect(&raw);for message in [from_inspection(&meshed).err().unwrap(),from_inspection_at_with_window_masks(&meshed,None).err().unwrap(),from_inspection_at_with_gifs(&meshed,None).err().unwrap()]{assert!(message.contains("deformed shape not supported"),"{message}");}assert!(crate::window_masks::WindowMasks::independent_layout(&scene,&meshed).err().unwrap().contains("deformed shape not supported"));assert!(crate::animated_masks::AnimatedMasks::compile(&scene,&meshed).err().unwrap().contains("deformed shape not supported"));
    // Unreferenced or disabled masks must not make an otherwise valid scene fail.
    raw["objects"][0]["enabled"]=false.into();let disabled=inspect(&raw);assert!(from_inspection_at_with_window_masks(&disabled,None).is_ok());raw["objects"][0]["enabled"]=true.into();raw["objects"][0]["mask"]["shapeId"]="missing".into();let missing=inspect(&raw);assert!(from_inspection_at_with_window_masks(&missing,None).is_ok());
 }
 #[test] fn static_mask_surface_budget_is_checked_before_rasterization(){
    let mut used=0;reserve_mask_surface(&mut used,[10.1,20.],1760).unwrap();assert_eq!(used,880);reserve_mask_surface(&mut used,[10.1,20.],1760).unwrap();assert_eq!(used,1760);assert!(reserve_mask_surface(&mut used,[1.,1.],1760).is_err());assert_eq!(used,1760);assert!(reserve_mask_surface(&mut used,[f32::NAN,1.],usize::MAX).is_err());assert_eq!(used,1760);
 }
 #[test] fn feathered_scenes_require_explicit_window_publication_and_bounded_radius(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="masked".into();sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":3});p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([sprite]);let bytes=serde_json::to_vec(&p).unwrap();
    assert!(from_bytes(&bytes).err().unwrap().contains("feathered mask"));let scene=from_bytes_at_with_window_masks(&bytes,None).unwrap();assert!(scene.requires_window_masks);assert_ne!(scene.draws[0].mask,0);
    let inspect=project_inspect::inspect_reader(bytes.as_slice()).unwrap();let playback=crate::project_playback::ProjectPlayback::new(Rc::new(scene),inspect).unwrap();assert!(crate::window_playback::WindowPlaybackMasks::new(&playback,&[1,2]).is_ok());
    p["objects"][0]["mask"]["feather"]=33.into();assert!(from_bytes_at_with_window_masks(&serde_json::to_vec(&p).unwrap(),None).is_err());
    p["objects"][0]["mask"]["feather"]=0.into();assert!(!from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap().requires_window_masks);
 }
 #[test] fn image_mask_sources_cannot_change_during_staged_edit(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut o=p["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");o["mask"]=serde_json::json!({"kind":"file","file":o["image"].clone(),"feather":0});p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([o]);let inspection=project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let before=from_inspection(&inspection).unwrap();let mut after=from_inspection(&inspection).unwrap();assert!(ensure_same_sprite_images(&before,&after).is_ok());
    let index=after.draws[0].mask;let original=after.mask_sources.get(&index).unwrap();let (width,height)=(original.width,original.height);let mut rgba=original.rgba.clone();rgba[0]^=1;after.mask_sources.insert(index,Rc::new(Image{width,height,rgba}));assert!(ensure_same_sprite_images(&before,&after).unwrap_err().contains("mask image changed"));
 }
 #[test] fn polygon_uses_normalized_points_before_mask_readiness(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":10,"y":0},{"x":"bad","y":10}],"feather":5});p["objects"]=serde_json::json!([sprite]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws[0].mask,0);p["objects"][0]["mask"]["points"]="0,0; 10,0; 0,10".into();p["objects"][0]["mask"]["feather"]=0.into();let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_ne!(scene.draws[0].mask,0);
 }
 #[test] fn still_gif_alpha_and_file_masks_reach_live_scene_selection(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["id"]="gif".into();a["width"]=20.into();a["height"]=20.into();a["base"]["x"]=0.into();a["base"]["y"]=0.into();a["pivot"]=serde_json::json!({"x":0,"y":0});a["script"]="".into();let gif=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-static.gif")));a["image"]=gif.clone().into();p["canvas"]=serde_json::json!({"width":20,"height":20});p["objects"]=serde_json::json!([a]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();let pick=|scene:&StaticProject,x,y|crate::preview_hit::hit(&scene.draws,&scene.images,&[0],&scene.geometry.triangles,x,y,|_|None).unwrap();assert_eq!(pick(&scene,5.,5.),Some(0));assert_eq!(pick(&scene,5.,15.),None);assert_eq!(pick(&scene,15.,15.),Some(0));
    let bmp=format!("data:image/bmp;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-basic.bmp")));p["objects"][0]["image"]=bmp.into();p["objects"][0]["mask"]=serde_json::json!({"kind":"file","file":gif,"feather":0,"invert":false});let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let masked=std::rc::Rc::new(from_inspection(&data).unwrap());let mut foreign=crate::project_playback::ProjectPlayback::new(masked.clone(),data.clone()).unwrap();let mut playback=crate::project_playback::ProjectPlayback::new(masked.clone(),data).unwrap();let foreign_frame=foreign.prepare(0.,Default::default()).unwrap();let mut frame=playback.prepare(0.,Default::default()).unwrap();assert!(playback.validate_frame_masks(&foreign_frame).is_err());assert!(foreign.validate_frame_masks(&frame).is_err());let pick_frame=|x,y|crate::preview_hit::hit(&masked.draws,&masked.images,&frame.order,&frame.points,x,y,|index|frame.masks.iter().find(|update|update.index==index).map(|update|update.image.as_ref())).unwrap();assert_eq!(pick_frame(5.,5.),Some(0));assert_eq!(pick_frame(2.,18.),None);assert_eq!(pick_frame(15.,15.),Some(0));assert!(playback.validate_frame_masks(&frame).is_ok());let saved=std::mem::take(&mut frame.masks);assert!(playback.validate_frame_masks(&frame).is_err());frame.masks=saved;playback.commit_frame_masks(&mut frame).unwrap();assert!(playback.validate_frame_masks(&frame).is_ok());assert!(playback.mask_image(masked.draws[0].mask).is_some());
 }
 #[test] fn still_gif_sprites_and_image_media_load_but_animation_fails_closed(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");let src=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-static.gif")));a["id"]="gif-sprite".into();a["image"]=src.clone().into();a["mask"]=serde_json::json!({"kind":"file","file":src,"feather":0});let mut b=a.clone();b["id"]="gif-media".into();b["kind"]="media".into();b["media"]=serde_json::json!({"type":"image","src":src});p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws.len(),2);for draw in &scene.draws{assert_ne!(draw.mask,0);let image=&scene.images[draw.image as usize];assert_eq!((image.width,image.height),(2,2));assert_eq!(image.rgba[11],0);}
    let animated=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-loop.gif")));p["objects"][1]["media"]["src"]=animated.into();let error=match from_bytes(&serde_json::to_vec(&p).unwrap()){Ok(_)=>panic!("animated GIF accepted"),Err(e)=>e};assert!(error.contains("animated GIF"));
 }
 #[test] fn missing_mask_file_and_legacy_media_type_follow_loader_defaults(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut o=p["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");let image=o["image"].clone();o["kind"]="media".into();o["media"]=serde_json::json!({"type":"unknown","src":image});o["mask"]=serde_json::json!({"kind":"file","file":123,"feather":5,"invert":true});p["objects"]=serde_json::json!([o]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws.len(),1);assert_eq!(scene.draws[0].mask,0);assert_eq!(scene.geometry.triangles[0].color[2],-1.);p["objects"][0]["media"]["type"]=serde_json::Value::Null;assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_ok());p["objects"][0]["media"]["type"]="audio".into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn static_image_media_supports_animated_point_mask_and_hit_testing(){
    use base64::Engine as _;let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut o=p["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");o["kind"]="media".into();o["image"]=serde_json::Value::Null;o["width"]=20.into();o["height"]=20.into();o["pivot"]=serde_json::json!({"x":0,"y":0});o["base"]["x"]=0.into();o["base"]["y"]=0.into();o["script"]="x = time * 2".into();o["media"]=serde_json::json!({"type":"image","src":format!("data:image/bmp;base64,{}",base64::engine::general_purpose::STANDARD.encode(include_bytes!("../tests/fixtures/scene-basic.bmp")))});o["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":20},{"x":0,"y":20}]});p["objects"]=serde_json::json!([o]);
    let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=std::rc::Rc::new(from_inspection(&data).unwrap());let mut playback=crate::project_playback::ProjectPlayback::new(scene.clone(),data).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();assert_eq!(frame.masks.len(),1);let hit=|x|crate::preview_hit::hit(&scene.draws,&scene.images,&frame.order,&frame.points,x,5.,|index|frame.masks.iter().find(|m|m.index==index).map(|m|m.image.as_ref())).unwrap();assert_eq!(hit(5.),Some(0));assert_eq!(hit(15.),None);playback.commit_masks(frame.masks).unwrap();let next=playback.prepare(1.,Default::default()).unwrap();assert_eq!(next.masks.len(),1);assert!((next.points[0].x-2.).abs()<1e-5);
 }
 #[test] fn static_image_media_loads_sidecar_read_only(){
    use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);let root=std::env::temp_dir().join(format!("yappy-static-media-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&root).unwrap();let path=root.join("model.yappy.json");let dir=root.join("model.assets");std::fs::create_dir(&dir).unwrap();let bmp=include_bytes!("../tests/fixtures/scene-basic.bmp");std::fs::write(dir.join("still.bmp"),bmp).unwrap();let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"still","file":"still.bmp","mime":"image/bmp","size":bmp.len()}]})).unwrap();std::fs::write(dir.join("index.json"),&index).unwrap();
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut o=p["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");o["kind"]="media".into();o["image"]=serde_json::Value::Null;o["media"]=serde_json::json!({"type":"image","src":"asset:still"});o["script"]="".into();p["objects"]=serde_json::json!([o]);let bytes=serde_json::to_vec(&p).unwrap();std::fs::write(&path,&bytes).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=from_inspection_at(&inspection,Some(&path)).unwrap();let im=&scene.images[scene.draws[0].image as usize];assert_eq!((im.width,im.height),(2,2));assert_eq!(&im.rgba[..4],&[255,0,0,255]);assert_eq!(std::fs::read(&path).unwrap(),bytes);assert_eq!(std::fs::read(dir.join("index.json")).unwrap(),index);assert_eq!(std::fs::read(dir.join("still.bmp")).unwrap(),bmp);std::fs::remove_dir_all(root).unwrap();
 }
 #[test] fn static_image_media_uses_media_source_and_rejects_video_or_animation(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut o=p["objects"][0].clone();o.as_object_mut().unwrap().remove("artMesh");let image=o["image"].clone();o["kind"]="media".into();o["image"]="asset:unused".into();o["media"]=serde_json::json!({"type":"image","src":image,"autoplay":false});o["script"]="play = 0\nx = time * 2".into();p["objects"]=serde_json::json!([o]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=from_inspection(&inspection).unwrap();assert_eq!(scene.draws.len(),1);assert_eq!(scene.images[scene.draws[0].image as usize].width,64);assert_eq!(inspection.raw(),&p);
    let mut playback=crate::project_playback::ProjectPlayback::new(std::rc::Rc::new(scene),inspection).unwrap();let first=playback.prepare(0.,Default::default()).unwrap();let next=playback.prepare(1.,Default::default()).unwrap();assert!((next.points[0].x-first.points[0].x-2.).abs()<1e-5);assert!(next.points[0].color[3]>0.);
    p["objects"][0]["media"]["type"]="video".into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).err().unwrap().contains("only static image media"));p["objects"][0]["media"]["type"]="image".into();p["objects"][0]["media"]["src"]="data:image/webp;base64,AAAA".into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn hierarchy_visibility_matches_webview_reference(){
    let cases:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/hierarchy_visibility_reference.json")).unwrap();assert_eq!(cases.as_array().unwrap().len(),48);
    for case in cases.as_array().unwrap(){let parents:Vec<Option<usize>>=case["parents"].as_array().unwrap().iter().map(|p|p.as_u64().map(|n|n as usize)).collect();let enabled:Vec<bool>=case["enabled"].as_array().unwrap().iter().map(|v|v.as_bool().unwrap()).collect();let expected=case["visible"].as_array().unwrap();for i in 0..parents.len(){assert_eq!(path_for(i,&parents,&enabled).unwrap().1,expected[i].as_bool().unwrap(),"{case}");}}
 }
 #[test] fn inactive_images_do_not_block_enabled_sprite_but_enabled_files_still_fail(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="live".into();
    let mut inactive=sprite.clone();inactive["id"]="inactive".into();inactive["enabled"]=false.into();inactive["image"]="asset:missing".into();inactive["mask"]=serde_json::json!({"kind":"file","file":"asset:missing-mask"});
    let mut group=inactive.clone();group["id"]="group".into();group["kind"]="group".into();group["enabled"]=true.into();let mut child=inactive.clone();child["id"]="child".into();child["enabled"]=true.into();child["parentId"]="inactive".into();
    p["objects"]=serde_json::json!([sprite,inactive,group,child]);let data=serde_json::to_vec(&p).unwrap();let scene=from_bytes(&data).unwrap();assert_eq!(scene.draw_ids,vec!["live"]);
    p["objects"][1]["enabled"]=true.into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn mask_loader_normalizes_scalar_values_and_unknown_kinds(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":10,"y":0},{"x":0,"y":10}],"feather":"bad","invert":"true"});p["objects"]=serde_json::json!([sprite]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_ne!(scene.draws[0].mask,0);assert_eq!(scene.geometry.triangles[0].color[2],0.);p["objects"][0]["mask"]["feather"]="1".into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());p["objects"][0]["mask"]["kind"]="unknown".into();let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws[0].mask,0);assert_eq!(scene.geometry.triangles[0].color[2],-1.);
 }
 #[test] fn negative_feather_is_clamped_like_legacy_loader(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":10,"y":0},{"x":0,"y":10}],"feather":-1});p["objects"]=serde_json::json!([sprite]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_ne!(scene.draws[0].mask,0);p["objects"][0]["mask"]["feather"]=1.into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn unavailable_shape_mask_leaves_sprite_unmasked(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"missing","feather":5,"invert":true});p["objects"]=serde_json::json!([sprite]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws[0].mask,0);assert_eq!(scene.geometry.triangles[0].color[2],-1.);
 }
 #[test] fn shape_masks_share_canvas_texture_and_keep_inversion(){
    assert_eq!(std::mem::size_of::<Draw>(),16);
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0,"invert":false});
    let mut b=a.clone();b["id"]="second".into();b["mask"]["invert"]=true.into();
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([a,b,shape]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(scene.draws.len(),2);assert_eq!(scene.draws[0].mask,scene.draws[1].mask);
    assert_eq!(scene.images.len(),3);let m=&scene.images[scene.draws[0].mask as usize];assert_eq!(m.rgba[(10*100+10)*4+3],255);assert_eq!(m.rgba[(90*100+90)*4+3],0);
    let modes:Vec<_>=scene.draws.iter().map(|d|scene.geometry.triangles[d.first as usize].color[2] as i32).collect();assert!(modes.contains(&0)&&modes.contains(&1));
    let projected=project(&scene,[200.,200.],crate::fixture_preview::Panel{x:0.,y:0.,width:200.,height:200.},1.).unwrap();let i=scene.draws[0].first as usize;
    assert!((projected[i].color[0]-scene.geometry.triangles[i].x/100.).abs()<1e-6);
    p["objects"][0]["mask"]["feather"]=2.into();assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn mesh_without_faces_keeps_full_image(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    p["objects"]=serde_json::json!([p["objects"][0].clone()]);p["objects"][0]["artMesh"]["triangles"]=serde_json::json!([]);
    let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();assert_eq!(scene.draws[0].count,6);assert_eq!(scene.geometry.triangles[2].uv,[1.,1.]);
 }
 #[test] fn mesh_uses_authored_pose_and_uv_with_stable_topology(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=p["objects"][0].clone();object["artPose"]=serde_json::json!({"v0":{"x":2,"y":3}});
    let first=object["artMesh"]["triangles"][0][0].as_str().unwrap().to_string();assert_eq!(first,"v0");
    let rest=object["artMesh"]["vertices"].as_array().unwrap().iter().find(|v|v["id"]=="v0").unwrap()["rest"].clone();
    p["objects"]=serde_json::json!([object]);let scene=from_bytes(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(scene.draws[0].count,486);let point=scene.geometry.triangles[0];
    assert!((point.x-(10.+rest["x"].as_f64().unwrap()+2.) as f32).abs()<1e-4);
    assert!((point.y-(10.+rest["y"].as_f64().unwrap()+3.) as f32).abs()<1e-4);
    p["objects"][0]["artPose"]["v9999"]=serde_json::json!({"x":1,"y":1});assert!(from_bytes(&serde_json::to_vec(&p).unwrap()).is_err());
 }
 #[test] fn static_layer_matches_actual_webview_reference_fixture(){
    let cases:Vec<serde_json::Value>=serde_json::from_str(include_str!("../tests/fixtures/scene_layer_reference.json")).unwrap();
    for case in cases {let mut child=serde_json::json!({"base":{"layer":case["base"]},"script":case["script"]});if !case["binding"].is_null(){child["baseBindings"]=serde_json::json!({"layer":case["binding"]});}
        let mut objects=vec![child];let parents=if let Some(script)=case["parentScript"].as_str(){objects.push(serde_json::json!({"base":{"layer":11},"script":script}));vec![Some(1),None]}else{vec![None]};
        assert_eq!(layer_for(0,&objects,&parents).unwrap(),case["expected"].as_f64().unwrap(),"{}",case["name"]);
    }
 }
 #[test] fn static_layer_literals_bindings_and_inheritance_match_webview(){
    let base=|n|serde_json::json!({"base":{"layer":n},"script":""});let mut objects=vec![base(20),base(5),base(8),base(9),base(7)];
    objects[0]["script"]="layer = -2.5".into();objects[1]["script"]="layer = inherit".into();objects[2]["script"]="layer = 0x10".into();objects[3]["script"]="layer =  ".into();objects[4]["script"]="layer = 3".into();objects[4]["baseBindings"]=serde_json::json!({"layer":"source.value"});
    let parents=vec![None,Some(0),None,None,None];assert_eq!(layer_for(0,&objects,&parents).unwrap(),-2.5);assert_eq!(layer_for(1,&objects,&parents).unwrap(),-2.5);assert_eq!(layer_for(2,&objects,&parents).unwrap(),16.);assert_eq!(layer_for(3,&objects,&parents).unwrap(),9.);assert_eq!(layer_for(4,&objects,&parents).unwrap(),7.);
    objects[4]["baseBindings"]["layer"]="".into();assert_eq!(layer_for(4,&objects,&parents).unwrap(),3.);
 }
 #[test] fn neutral_sprite_transform_order_and_disabled_parent(){
    let p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let src=p["objects"][0]["image"].clone();
    let base=|x,y,layer|serde_json::json!({"x":x,"y":y,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":layer});
    let sprite=|id,parent,x,layer|serde_json::json!({"id":id,"kind":"sprite","enabled":true,"parentId":parent,"image":src,"width":10,"height":20,"pivot":{"x":0.5,"y":0.5},"base":base(x,20,layer),"script":""});
    let objs=vec![sprite("top",serde_json::Value::Null,10,1),sprite("bottom",serde_json::Value::Null,50,1),serde_json::json!({"id":"hidden","kind":"group","enabled":false,"parentId":null,"base":base(0,0,0)}),sprite("child",serde_json::json!("hidden"),30,2)];
    let input=serde_json::to_vec(&serde_json::json!({"version":6,"canvas":{"width":100,"height":100},"objects":objs})).unwrap();let scene=from_bytes(&input).unwrap();
    assert_eq!(scene.draws.len(),2);assert_eq!(scene.images.len(),2);assert_eq!(scene.geometry.triangles[0].x,45.);assert_eq!(scene.geometry.triangles[6].x,5.);
    assert_eq!(scene.geometry.triangles[6].y,10.);assert_eq!(scene.geometry.triangles[6].uv,[0.,0.]);
    let projected=project(&scene,[100.,100.],crate::fixture_preview::Panel{x:0.,y:0.,width:100.,height:100.},1.).unwrap();
    assert!((projected[6].x+0.9).abs()<1e-5 && (projected[6].y-0.8).abs()<1e-5);
    let mut bad:serde_json::Value=serde_json::from_slice(&input).unwrap();bad["objects"][0]["kind"]="light".into();
    assert!(from_bytes(&serde_json::to_vec(&bad).unwrap()).err().unwrap().contains("object kind light not supported"));
    let mut disabled:serde_json::Value=serde_json::from_slice(&input).unwrap();disabled["objects"][3]["kind"]="light".into();assert_eq!(from_bytes(&serde_json::to_vec(&disabled).unwrap()).unwrap().draws.len(),2);disabled["objects"][2]["enabled"]=true.into();assert!(from_bytes(&serde_json::to_vec(&disabled).unwrap()).err().unwrap().contains("object kind light not supported"));
 }
 #[test] fn webview_kinds_outside_native_contract_fail_closed(){
    // Inventory: docs/NATIVE_CONTRACT_INVENTORY.md. Each kind WebView draws
    // but the native loader cannot render must be refused, not dropped.
    let base:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=base["objects"][0].clone();object["enabled"]=true.into();
    let project=|object:serde_json::Value|{let mut raw=base.clone();raw["objects"]=serde_json::json!([object]);serde_json::to_vec(&raw).unwrap()};
    assert!(from_bytes(&project(object.clone())).is_ok());
    for kind in ["text","light"] {let mut o=object.clone();o["kind"]=kind.into();assert!(from_bytes(&project(o)).err().unwrap().contains(&format!("object kind {kind} not supported")));}
    for media in ["video","audio"] {let mut o=object.clone();o["kind"]="media".into();o["media"]=serde_json::json!({"type":media});assert!(from_bytes(&project(o)).err().unwrap().contains("only static image media supported"));}
 }

 #[test] fn unsupported_fields_are_refused_only_when_non_empty(){
    // Inventory: docs/NATIVE_CONTRACT_INVENTORY.md "Поля RigObject". Empty values are
    // ignored like WebView; a populated value must be refused, not drawn without it.
    let base:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=base["objects"][0].clone();object["enabled"]=true.into();
    let project=|object:serde_json::Value|{let mut raw=base.clone();raw["objects"]=serde_json::json!([object]);serde_json::to_vec(&raw).unwrap()};
    for key in ["material","normal","colors","effects"] {
        for empty in [serde_json::Value::Null,false.into(),serde_json::json!([]),serde_json::json!({})]{
            let mut o=object.clone();o[key]=empty;assert!(from_bytes(&project(o)).is_ok(),"empty {key} must be ignored");
        }
        let mut o=object.clone();o[key]=serde_json::json!({"value":1});
        let error=from_bytes(&project(o)).err().unwrap();assert!(error.contains(&format!("{key} not supported")),"{key}: {error}");
    }
 }

}

#[cfg(test)]
mod version10_tests {
    use super::*;
    fn base(x:f64,y:f64)->serde_json::Value{serde_json::json!({"x":x,"y":y,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":1})}
    fn sprite(id:&str,script:&str)->serde_json::Value {
        let p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        serde_json::json!({"id":id,"kind":"sprite","enabled":true,"parentId":null,"image":p["objects"][0]["image"].clone(),"width":10,"height":20,"pivot":{"x":0.5,"y":0.5},"base":base(10.,20.),"script":script})
    }
    fn bytes(version:u64,objects:serde_json::Value,modules:serde_json::Value,globals:Option<&str>)->Vec<u8> {
        let mut raw=serde_json::json!({"version":version,"canvas":{"width":100,"height":100},"objects":objects,"modules":modules});
        if let Some(g)=globals {raw["globals"]=g.into();}
        serde_json::to_vec(&raw).unwrap()
    }
    fn refusal(input:&[u8])->String {
        from_bytes(input).err().expect("project must be refused")
    }
    /// Synthetic twitch module with the same shape as a real project's (names,
    /// ids and channel are placeholders). Pins what the native path accepts.
    fn twitch_module()->serde_json::Value {
        serde_json::json!({"type":"twitch","name":"twitch","enabled":true,"source":"manual","config":{"source":{"transport":"twitch","url":"","intervalMs":1000,"reconnect":true,"clientId":"example-client-id","channel":"example_channel","text":{"path":"$.payload.event.message.text","authorPath":"$.payload.event.chatter_user_name","input":"chat","history":12,"retainSeconds":300,"showAuthor":true},"mapping":[{"input":"redeem_example","path":"$.payload.event.reward.title","label":"Example","kind":"flag","min":0,"max":1,"holdMs":300000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Example"},"fallback":1}],"host":"","trackerStaleMs":3000}}})
    }
    #[test]
    fn twitch_module_opens_only_through_the_twitch_constructor() {
        let data=bytes(10,serde_json::json!([sprite("a","")]),serde_json::json!([twitch_module()]),None);
        let inspect=||crate::project_inspect::inspect_reader(data.as_slice()).unwrap();
        let scene=std::rc::Rc::new(from_inspection(&inspect()).expect("static loader accepts the module"));
        let refused=crate::project_playback::ProjectPlayback::new(scene.clone(),inspect()).err().expect("plain constructor refuses");
        assert!(refused.contains("twitch"));
        assert!(crate::project_playback::ProjectPlayback::new_with_twitch(scene,inspect()).is_ok());
    }
    #[test]
    fn twitch_plan_subscribes_only_to_selected_events() {
        let module=twitch_module();
        let plan=crate::twitch_plan::TwitchPlan::compile(&module).unwrap();
        assert_eq!(plan.len(),1);
        assert_eq!(plan.scopes(),vec!["channel:read:redemptions"]);
        // Chat text is only fed when a mapping selects channel.chat.message.
        assert!(!plan.scopes().contains(&"user:read:chat"));
        let mut events=crate::twitch_events::TwitchEvents::compile(&module).unwrap();
        assert!(events.provides_numeric_input("twitch.redeem_example"));
        assert!(!events.provides_numeric_input("twitch.redeem_missing"));
        assert!(events.ingest(&serde_json::json!({"payload":{"event":{"reward":{"title":"Example"}}}}),1.).is_ok());
    }
    #[test]
    fn version_10_sprite_project_opens() {
        assert!(from_bytes(&bytes(10,serde_json::json!([sprite("a","")]),serde_json::json!([]),None)).is_ok());
        assert!(from_bytes(&bytes(9,serde_json::json!([sprite("a","")]),serde_json::json!([]),None)).is_ok());
    }
    #[test]
    fn unknown_versions_stay_refused() {
        assert!(refusal(&bytes(11,serde_json::json!([sprite("a","")]),serde_json::json!([]),None)).contains("6, 9 or 10"));
        assert!(refusal(&bytes(7,serde_json::json!([sprite("a","")]),serde_json::json!([]),None)).contains("6, 9 or 10"));
    }
    #[test]
    fn text_objects_refuse_the_whole_project() {
        let mut text=sprite("t","");text["kind"]="text".into();text["enabled"]=false.into();
        assert!(refusal(&bytes(10,serde_json::json!([sprite("a",""),text]),serde_json::json!([]),None)).contains("object kind text not supported"));
    }
    #[test]
    fn media_commands_refuse_in_scripts_and_globals() {
        for cmd in ["play(1)","seek (0)","pause()","stop()","x = 1 stop()"] {
            assert!(refusal(&bytes(10,serde_json::json!([sprite("a",cmd)]),serde_json::json!([]),None)).contains("media command"), "{cmd}");
        }
        assert!(refusal(&bytes(10,serde_json::json!([sprite("a","")]),serde_json::json!([]),Some("play(0)"))).contains("globals"));
        // Names that only contain a command word are ordinary identifiers.
        assert!(from_bytes(&bytes(10,serde_json::json!([sprite("a","replay(1)+stopped(2)+player = seek_time")]),serde_json::json!([]),None)).is_ok());
    }
}
