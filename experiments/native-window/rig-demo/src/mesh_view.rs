//! Read-only mesh wireframe for the selected object (stage 4 of the MVP plan).
//! Triangles come from the evaluated frame: a draw range indexes frame points
//! in world coordinates, the same space as the selection quad. Nothing here
//! edits, stores or uploads project data. Shared edges and vertices are drawn
//! once, so the overlay grows with the mesh's unique geometry, not with its
//! triangle count times three.
use crate::{fixture_preview::Point,project_inspect::Inspection,static_project::{Draw,StaticProject}};
use std::collections::HashSet;

const EDGE_HALF_WIDTH:f32=0.75;
const VERTEX_HALF_SIZE:f32=1.5;

#[derive(Debug,PartialEq)]
pub enum MeshViewError {NotTriangles}

fn triangles_in(points:&[Point],first:u32,count:u32)->Result<Vec<[[f32;2];3]>,MeshViewError> {
    if count%3!=0 {return Err(MeshViewError::NotTriangles);}
    let start=first as usize;
    let range=start.checked_add(count as usize).and_then(|end|points.get(start..end)).ok_or(MeshViewError::NotTriangles)?;
    Ok(range.chunks_exact(3).map(|t|[[t[0].x,t[0].y],[t[1].x,t[1].y],[t[2].x,t[2].y]]).collect())
}

/// Bit pattern of a screen point. `+0.0` turns -0.0 into 0.0 so equal points match.
fn key(p:[f32;2])->[u32;2] {[(p[0]+0.0).to_bits(),(p[1]+0.0).to_bits()]}

/// Screen-space quads with corners in order (0,1,2,3), drawn as triangles
/// 0-1-2 and 0-2-3: one thin quad per distinct edge, one small square per
/// distinct vertex. Degenerate and non-finite geometry is skipped.
pub fn screen_quads(triangles:&[[[f32;2];3]],map:impl Fn([f32;2])->[f32;2])->Vec<[[f32;2];4]> {
    let mut edges:HashSet<([u32;2],[u32;2])>=HashSet::new();
    let mut vertices:HashSet<[u32;2]>=HashSet::new();
    let mut out=Vec::new();
    for triangle in triangles {
        let p:[[f32;2];3]=[map(triangle[0]),map(triangle[1]),map(triangle[2])];
        for i in 0..3 {
            let a=p[i];let b=p[(i+1)%3];
            let dx=b[0]-a[0];let dy=b[1]-a[1];let len=dx.hypot(dy);
            if !(len.is_finite() && len>f32::EPSILON) {continue;}
            let (ka,kb)=(key(a),key(b));
            if !edges.insert(if ka<=kb {(ka,kb)} else {(kb,ka)}) {continue;}
            let nx=-dy/len*EDGE_HALF_WIDTH;let ny=dx/len*EDGE_HALF_WIDTH;
            out.push([[a[0]+nx,a[1]+ny],[b[0]+nx,b[1]+ny],[b[0]-nx,b[1]-ny],[a[0]-nx,a[1]-ny]]);
        }
        for v in p {
            if !v.iter().all(|c|c.is_finite()) || !vertices.insert(key(v)) {continue;}
            let h=VERTEX_HALF_SIZE;
            out.push([[v[0]-h,v[1]-h],[v[0]+h,v[1]-h],[v[0]+h,v[1]+h],[v[0]-h,v[1]+h]]);
        }
    }
    out
}

/// True only for an object that has an explicit, non-null art mesh.
pub fn has_mesh(inspection:&Inspection,id:&str)->bool {
    inspection.raw()["objects"].as_array().is_some_and(|objects|objects.iter().any(|o|o["id"].as_str()==Some(id)&&o.get("artMesh").is_some_and(|m|!m.is_null())))
}

/// Quads for the selected object's current triangles. Objects without a mesh
/// or without a draw range give an empty list. Oversized meshes are an error,
/// which the caller treats as "not drawn".
pub fn selected_quads(scene:&StaticProject,inspection:&Inspection,points:&[Point],selected:&str,map:impl Fn([f32;2])->[f32;2])->Result<Vec<[[f32;2];4]>,MeshViewError> {
    let Some(index)=scene.draw_ids.iter().position(|id|id==selected) else {return Ok(Vec::new());};
    let Some(draw)=scene.draws.get(index).copied() else {return Ok(Vec::new());};
    if !has_mesh(inspection,selected) {return Ok(Vec::new());}
    let Draw{first,count,..}=draw;
    let triangles=triangles_in(points,first,count)?;
    Ok(screen_quads(&triangles,map))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    fn p(x:f32,y:f32)->Point {Point{x,y,color:[1.;4],uv:[0.;2]}}
    fn centre(q:&[[f32;2];4])->[f32;2] {[q.iter().map(|c|c[0]).sum::<f32>()/4.,q.iter().map(|c|c[1]).sum::<f32>()/4.]}
    fn near(a:[f32;2],b:[f32;2])->bool {(a[0]-b[0]).abs()<1e-4&&(a[1]-b[1]).abs()<1e-4}
    #[test] fn triangles_follow_the_draw_range(){
        let points=vec![p(9.,9.),p(0.,0.),p(4.,0.),p(0.,3.),p(7.,7.),p(7.,7.),p(7.,7.)];
        assert_eq!(triangles_in(&points,1,3).unwrap(),vec![[[0.,0.],[4.,0.],[0.,3.]]]);
        assert_eq!(triangles_in(&points,1,4),Err(MeshViewError::NotTriangles));
        assert_eq!(triangles_in(&points,6,3),Err(MeshViewError::NotTriangles));
        assert!(triangles_in(&points,0,0).unwrap().is_empty());
    }
    #[test] fn large_meshes_are_not_refused(){
        let points=vec![p(0.,0.);3*5_000];
        assert_eq!(triangles_in(&points,0,15_000).unwrap().len(),5_000);
    }
    #[test] fn edges_and_vertices_match_the_triangle(){
        let tri=[[[0.,0.],[4.,0.],[0.,3.]]];
        let quads=screen_quads(&tri,|v|v);
        assert_eq!(quads.len(),6);
        // Edge quads come first: their centres are the edge midpoints.
        assert!(near(centre(&quads[0]),[2.,0.]));
        assert!(near(centre(&quads[1]),[2.,1.5]));
        assert!(near(centre(&quads[2]),[0.,1.5]));
        // Vertex squares are centred on the vertices.
        for (quad,v) in quads[3..].iter().zip(tri[0]) {assert!(near(centre(quad),v));}
        // Shared edges and vertices are drawn once: two triangles on one edge.
        let shared=[[[0.,0.],[4.,0.],[0.,3.]],[[4.,0.],[0.,3.],[4.,3.]]];
        let shared_quads=screen_quads(&shared,|v|v);
        assert_eq!(shared_quads.len(),5+4,"5 distinct edges and 4 distinct vertices");
        // The map is applied to every point, so screen scaling moves them together.
        let scaled=screen_quads(&tri,|v|[v[0]*2.,v[1]*2.]);
        assert!(near(centre(&scaled[3]),[0.,0.]));
        assert!(near(centre(&scaled[4]),[8.,0.]));
    }
    #[test] fn degenerate_and_non_finite_points_are_skipped(){
        let tri=[[[1.,1.],[1.,1.],[f32::NAN,0.]]];
        let quads=screen_quads(&tri,|v|v);
        // Repeated vertices give no edge quads and one square; the NaN vertex and its edges are skipped.
        assert_eq!(quads.len(),1);
        assert!(near(centre(&quads[0]),[1.,1.]));
    }
    #[test] fn benchmark_mesh_draws_each_vertex_and_edge_once(){
        // mesh-stress-100x100 has 100 objects; each object is a 10x10 grid of 100 vertices and 162 triangles.
        let raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let inspection=crate::project_inspect::inspect_value(raw).unwrap();
        let object=inspection.raw()["objects"].as_array().unwrap().iter().find(|o|o.get("artMesh").is_some_and(|m|!m.is_null())).unwrap();
        let id=object["id"].as_str().unwrap().to_owned();
        let triangles=object["artMesh"]["triangles"].as_array().unwrap().len();
        let vertices=object["artMesh"]["vertices"].as_array().unwrap().len();
        assert_eq!(triangles,162);
        assert!(has_mesh(&inspection,&id));
        let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
        let frame=crate::project_playback::ProjectPlayback::new(scene.clone(),inspection.clone()).unwrap().prepare(0.,Default::default()).unwrap();
        let quads=selected_quads(&scene,&inspection,&frame.points,&id,|v|v).unwrap();
        // At least one square per vertex; fewer than the 6 quads per triangle drawn without sharing.
        assert!(quads.len()>=vertices && quads.len()<6*triangles,"{}",quads.len());
    }
}
