//! Bounded CPU primitives for inherited mesh deformation.
//! Sources are applied in order to the already displaced world-space points;
//! missing triangle coverage leaves each point unchanged.
use rig_core::{mesh::{CompiledMesh, EvaluatedMesh},Vec2};

const MAX_POINT_FACE_TESTS:usize=8_000_000;

/// Resolve WebView's nearest-first ancestor chain or explicitly selected sources.
/// Explicit sources are ordered by hierarchy depth descending, then source order.
pub fn source_indices(objects:&[serde_json::Value],target:usize)->Result<Vec<usize>,String>{
    use std::collections::{HashMap,HashSet};
    let mut ids=HashMap::new();for(i,o) in objects.iter().enumerate(){let id=o.get("id").and_then(serde_json::Value::as_str).ok_or("invalid deformation object id")?;if ids.insert(id,i).is_some(){return Err("duplicate deformation object id".into());}}
    let object=objects.get(target).ok_or("invalid deformation target")?;
    if object.get("deformParent").and_then(serde_json::Value::as_bool)!=Some(true) || object.get("artMesh").is_none_or(serde_json::Value::is_null){return Ok(Vec::new());}
    let parent=|n:usize|objects[n].get("parentId").and_then(serde_json::Value::as_str).and_then(|id|ids.get(id).copied());
    let mut seen=HashSet::from([target]);let mut sources=Vec::new();
    if let Some(explicit)=object.get("deformSources").filter(|v|!v.is_null()) {
        let explicit=explicit.as_array().ok_or("invalid deformation sources")?;for v in explicit {let id=v.as_str().ok_or("invalid deformation source id")?;if let Some(&i)=ids.get(id){if seen.insert(i){sources.push(i);}}}
        let mut ranked=Vec::with_capacity(sources.len());let mut work=0usize;
        for &source in &sources {let mut index=source;let mut depth=0usize;let mut visited=HashSet::from([index]);while let Some(p)=parent(index){if !visited.insert(p){break;}work=work.checked_add(1).filter(|n|*n<=4_000_000).ok_or("deformation hierarchy work budget exceeded")?;depth+=1;index=p;}ranked.push((source,depth));}
        ranked.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(&b.0)));sources=ranked.into_iter().map(|(i,_)|i).collect();
    } else {
        let mut current=parent(target);for _ in 0..32 {let Some(i)=current else{break};if !seen.insert(i){break;}sources.push(i);current=parent(i);}
    }
    sources.retain(|&i|objects[i].get("artMesh").is_some_and(|m|!m.is_null()));Ok(sources)
}

/// Applies one source without mutating its controls or the input slice. `matrix`
/// maps source content coordinates (including its pivot) to world coordinates.
/// Singular sources fail closed rather than claiming parity with Canvas.
pub fn apply_source(points:&[Vec2],mesh:&CompiledMesh,evaluated:&EvaluatedMesh<'_>,matrix:[f64;6])->Result<Vec<Vec2>,String>{
    if matrix.iter().any(|x|!x.is_finite()) || points.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()) {return Err("nonfinite inherited deformation input".into());}
    if points.len()>65_535 || points.len().checked_mul(evaluated.triangles.len()/3).is_none_or(|n|n>MAX_POINT_FACE_TESTS) {return Err("inherited deformation work budget exceeded".into());}
    let [a,b,c,d,e,f]=matrix;let det=a*d-b*c;
    if !det.is_finite()||det==0. {return Err("singular inherited deformation source".into());}
    let mut local=Vec::new();local.try_reserve_exact(points.len()).map_err(|_|"inherited deformation allocation failed")?;
    for p in points {let (x,y)=(p.x-e,p.y-f);let q=Vec2{x:(d*x-c*y)/det,y:(-b*x+a*y)/det};if !q.x.is_finite()||!q.y.is_finite(){return Err("nonfinite inherited local position".into());}local.push(q);}
    let targets=mesh.bind_points(&local).apply_evaluated(&local,evaluated)?;
    let mut output=Vec::new();output.try_reserve_exact(points.len()).map_err(|_|"inherited deformation allocation failed")?;
    for ((point,old),new) in points.iter().zip(&local).zip(&targets) {
        let (dx,dy)=(new.x-old.x,new.y-old.y);let q=Vec2{x:point.x+a*dx+c*dy,y:point.y+b*dx+d*dy};
        if !q.x.is_finite()||!q.y.is_finite(){return Err("nonfinite inherited result".into());}output.push(q);
    }
    Ok(output)
}
#[cfg(test)] mod tests {
    use super::*;
    use rig_core::mesh::{MeshInput,MeshOffsets};
    fn source()->CompiledMesh {
        let input:MeshInput=serde_json::from_value(serde_json::json!({"vertices":[{"id":"v0","rest":{"x":0,"y":0},"uv":{"x":0,"y":0}},{"id":"v1","rest":{"x":10,"y":0},"uv":{"x":1,"y":0}},{"id":"v2","rest":{"x":0,"y":10},"uv":{"x":0,"y":1}}],"triangles":[["v0","v1","v2"]]})).unwrap();CompiledMesh::compile(&input).unwrap()
    }
    #[test] fn affine_deformations_match_webview_reference(){
        let mesh=source();let offsets=MeshOffsets::from([("v0".into(),Vec2{x:0.,y:0.}),("v1".into(),Vec2{x:2.,y:0.}),("v2".into(),Vec2{x:0.,y:3.})]);let empty=MeshOffsets::new();let evaluated=mesh.evaluate(&offsets,&empty);
        let cases:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/inherited_matrix_reference.json")).unwrap();assert_eq!(cases.as_array().unwrap().len(),36);
        for c in cases.as_array().unwrap(){let a=c["matrix"].as_array().unwrap();let matrix=std::array::from_fn(|i|a[i].as_f64().unwrap());let p=Vec2{x:c["point"][0].as_f64().unwrap(),y:c["point"][1].as_f64().unwrap()};let out=apply_source(&[p],&mesh,&evaluated,matrix).unwrap();let expected=&c["expected"];assert!((out[0].x-expected[0].as_f64().unwrap()).abs()<1e-7,"{c}");assert!((out[0].y-expected[1].as_f64().unwrap()).abs()<1e-7,"{c}");}
    }
    #[test] fn source_chains_follow_hierarchy_and_explicit_order(){
        let mut objects=vec![serde_json::json!({"id":"root","artMesh":{}}),serde_json::json!({"id":"mid","parentId":"root","artMesh":{}}),serde_json::json!({"id":"target","parentId":"mid","artMesh":{},"deformParent":true}),serde_json::json!({"id":"other","artMesh":{}})];
        assert_eq!(source_indices(&objects,2).unwrap(),vec![1,0]);objects[2]["deformSources"]=serde_json::json!(["root","mid","other","mid","missing","target"]);assert_eq!(source_indices(&objects,2).unwrap(),vec![1,0,3]);objects[2]["deformSources"]=serde_json::json!([]);assert!(source_indices(&objects,2).unwrap().is_empty());objects[2]["deformParent"]=false.into();assert!(source_indices(&objects,2).unwrap().is_empty());
    }
    #[test] fn maps_pivoted_world_space_and_preserves_holes(){
        let mesh=source();let offsets=MeshOffsets::from([("v0".into(),Vec2{x:2.,y:0.}),("v1".into(),Vec2{x:2.,y:0.}),("v2".into(),Vec2{x:2.,y:0.})]);let empty=MeshOffsets::new();let evaluated=mesh.evaluate(&offsets,&empty);
        let input=[Vec2{x:8.,y:22.},Vec2{x:40.,y:40.}];let out=apply_source(&input,&mesh,&evaluated,[0.,1.,-1.,0.,10.,20.]).unwrap();assert!((out[0].x-8.).abs()<1e-8);assert!((out[0].y-24.).abs()<1e-8);assert_eq!(out[1].x,40.);assert_eq!(out[1].y,40.);assert_eq!(input[0].y,22.);
        assert!(apply_source(&input,&mesh,&evaluated,[0.,0.,0.,0.,0.,0.]).is_err());assert!(apply_source(&input,&mesh,&evaluated,[f64::NAN,0.,0.,1.,0.,0.]).is_err());
    }
    #[test] fn chaining_samples_new_position_not_original(){
        let mesh=source();let offsets=MeshOffsets::from([("v0".into(),Vec2{x:2.,y:0.}),("v1".into(),Vec2{x:2.,y:0.}),("v2".into(),Vec2{x:2.,y:0.})]);let empty=MeshOffsets::new();let e=mesh.evaluate(&offsets,&empty);let identity=[1.,0.,0.,1.,0.,0.];
        let first=apply_source(&[Vec2{x:1.,y:1.}],&mesh,&e,identity).unwrap();let second=apply_source(&first,&mesh,&e,identity).unwrap();assert!((second[0].x-5.).abs()<1e-8);
        let other=source();let bad=other.evaluate(&offsets,&empty);assert!(apply_source(&first,&mesh,&bad,identity).is_err());
    }
}
