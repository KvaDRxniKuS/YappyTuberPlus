//! Native mesh preparation primitives. This module does not itself add IPC or
//! alter the current renderer. Static topology can be compiled once per revision.
use crate::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Deserialize)]
pub struct MeshVertex {
    pub id: String,
    pub rest: Vec2,
    pub uv: Vec2,
}
#[derive(Debug, Clone, Deserialize)]
pub struct MeshInput {
    pub vertices: Vec<MeshVertex>,
    pub triangles: Vec<[String; 3]>,
}
#[derive(Debug)]
pub struct CompiledMesh {
    ids: Vec<String>,
    rest: Vec<Vec2>,
    uv: Vec<Vec2>,
    triangles: Vec<usize>,
}
#[derive(Debug, Serialize)]
pub struct EvaluatedMesh<'a> {
    pub targets: Vec<Vec2>,
    pub uv: &'a [Vec2],
    pub triangles: &'a [usize],
}
pub type MeshOffsets = HashMap<String, Vec2>;

/// Bindings borrow the compiled parent, so a topology revision cannot silently
/// reuse indices belonging to a different mesh.
pub struct MeshBindings<'a> {
    parent: &'a CompiledMesh,
    bindings: Vec<Option<Binding>>,
}
#[derive(Debug, Clone, Copy)]
struct Binding { indices: [usize; 3], weights: [f64; 3] }


impl CompiledMesh {
    pub fn topology(&self)->(&[Vec2], &[usize]) {(&self.uv,&self.triangles)}

    /// Index validated topology once. Does not mutate source project data.
    /// Full project/schema validation remains the responsibility of the loader.
    pub fn compile(input: &MeshInput) -> Result<Self, String> {
        let mut index = HashMap::with_capacity(input.vertices.len());
        for (i, v) in input.vertices.iter().enumerate() {
            if !v.rest.x.is_finite() || !v.rest.y.is_finite() || !v.uv.x.is_finite() || !v.uv.y.is_finite() {
                return Err("non-finite mesh vertex".into());
            }
            if index.insert(v.id.as_str(), i).is_some() {
                return Err("duplicate vertex id".into());
            }
        }
        let mut triangles = Vec::with_capacity(input.triangles.len().saturating_mul(3));
        let mut faces = HashSet::with_capacity(input.triangles.len());
        for face in &input.triangles {
            let mut indices = [0usize; 3];
            for (i, id) in face.iter().enumerate() {
                indices[i] = *index.get(id.as_str()).ok_or("unknown triangle vertex")?;
            }
            if indices[0] == indices[1] || indices[1] == indices[2] || indices[0] == indices[2] {
                return Err("degenerate triangle indices".into());
            }
            let mut canonical = indices;
            canonical.sort_unstable();
            if !faces.insert(canonical) { return Err("duplicate triangle".into()); }
            triangles.extend_from_slice(&indices);
        }
        Ok(Self {
            ids: input.vertices.iter().map(|v| v.id.clone()).collect(),
            rest: input.vertices.iter().map(|v| v.rest).collect(),
            uv: input.vertices.iter().map(|v| v.uv).collect(),
            triangles,
        })
    }

    /// First covering triangle wins, matching bindArtVertices. Points outside
    /// the authored surface (including holes) remain unbound.
    pub fn bind_points<'a>(&'a self, points: &[Vec2]) -> MeshBindings<'a> {
        let bindings=points.iter().map(|point| {
            for face in self.triangles.chunks_exact(3) {
                let indices=[face[0],face[1],face[2]];
                let [a,b,c]=indices.map(|i|self.rest[i]);
                let det=(b.y-c.y)*(a.x-c.x)+(c.x-b.x)*(a.y-c.y);
                if det.abs()<1e-12 {continue;}
                let u=((b.y-c.y)*(point.x-c.x)+(c.x-b.x)*(point.y-c.y))/det;
                let v=((c.y-a.y)*(point.x-c.x)+(a.x-c.x)*(point.y-c.y))/det;
                let weights=[u,v,1.0-u-v];
                if weights.iter().all(|w|*w>=-1e-9&&*w<=1.0+1e-9) {
                    return Some(Binding{indices,weights});
                }
            }
            None
        }).collect();
        MeshBindings{parent:self,bindings}
    }

    /// Same addition order as addArtOffsets + evaluateArtMesh in the editor.
    /// Unknown offset IDs do not create vertices; UV and indices are borrowed.
    pub fn evaluate<'a>(&'a self, base: &MeshOffsets, live: &MeshOffsets) -> EvaluatedMesh<'a> {
        let zero = Vec2 { x: 0.0, y: 0.0 };
        let targets = self.ids.iter().zip(&self.rest).map(|(id, rest)| {
            let a = base.get(id).unwrap_or(&zero);
            let (x, y) = match live.get(id) {
                Some(b) => (a.x + b.x, a.y + b.y),
                None => (a.x, a.y),
            };
            Vec2 { x: rest.x + x, y: rest.y + y }
        }).collect();
        EvaluatedMesh { targets, uv: &self.uv, triangles: &self.triangles }
    }
}

impl MeshBindings<'_> {
    /// Applies the bound parent's current pose. Points with no containing face
    /// retain their original coordinates. Size mismatches fail without output.
    pub fn apply(&self, points:&[Vec2], base:&MeshOffsets, live:&MeshOffsets) -> Result<Vec<Vec2>,String> {
        if points.len()!=self.bindings.len() {return Err("mesh binding size mismatch".into());}
        let evaluated=self.parent.evaluate(base,live);
        self.apply_evaluated(points,&evaluated)
    }
    /// Reuse one already evaluated parent across multiple child point sets.
    /// The borrowed topology must belong to this binding's parent revision.
    /// This primitive does not compute child/world transforms or a hierarchy.
    pub fn apply_evaluated(&self,points:&[Vec2],evaluated:&EvaluatedMesh<'_>)->Result<Vec<Vec2>,String>{
        if points.len()!=self.bindings.len()||evaluated.targets.len()!=self.parent.ids.len(){return Err("mesh binding size mismatch".into());}
        if !std::ptr::eq(evaluated.uv,self.parent.uv.as_slice())||!std::ptr::eq(evaluated.triangles,self.parent.triangles.as_slice()) {return Err("mesh binding topology mismatch".into());}
        let targets=&evaluated.targets;
        Ok(points.iter().zip(&self.bindings).map(|(p,binding)|match binding {
            None=>*p,
            Some(binding)=>{
                let mut result=Vec2{x:0.0,y:0.0};
                for i in 0..3 {
                    let target=targets[binding.indices[i]];
                    result.x+=target.x*binding.weights[i];result.y+=target.y*binding.weights[i];
                }
                result
            }
        }).collect())
    }
}

/// Sparse poses in one state layer. Values are stored as pairs like the project
/// format; timeline parsing and weight calculation remain outside this module.
#[derive(Debug, Clone, Deserialize)]
pub struct MeshPose {
    #[serde(default)]
    pub points: HashMap<String,[f64;2]>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct MeshStateLayer {
    pub normalize: String,
    pub poses: Vec<MeshPose>,
}
fn valid_vertex_id(id:&str)->bool {
    let bytes=id.as_bytes();
    bytes.len()>=2 && bytes[0]==b'v' && (bytes[1]==b'0'&&bytes.len()==2 || (b'1'..=b'9').contains(&bytes[1])&&bytes[2..].iter().all(u8::is_ascii_digit))
}
/// Equivalent to blendArtLayer for valid project data, including neutral poses,
/// missing points, negative/zero weights and average normalization.
pub fn blend_mesh_layer(layer:&MeshStateLayer,weights:&[f64])->MeshOffsets {
    let mut result=MeshOffsets::new();let mut denominator=0.0;
    for (i,pose) in layer.poses.iter().enumerate() {
        let Some(&weight)=weights.get(i) else {continue};
        if !weight.is_finite(){continue;}denominator+=weight;
        for (id,point) in &pose.points {
            if !valid_vertex_id(id){continue;}
            let previous=result.entry(id.clone()).or_insert(Vec2{x:0.0,y:0.0});
            previous.x+=point[0]*weight;previous.y+=point[1]*weight;
        }
    }
    if layer.normalize=="average" {
        for value in result.values_mut(){
            if denominator.abs()>1e-9 {value.x/=denominator;value.y/=denominator;}
            else {*value=Vec2{x:0.0,y:0.0};}
        }
    }
    result
}

/// Per-object transient editor preview, replacing only the selected layer.
pub struct MeshLayerPreview<'a> {pub layer:usize,pub points:&'a MeshOffsets}
/// Combine the already evaluated weights for a single object. `weights` are in
/// the order of layers with poses, matching the current JS playback semantics.
/// This does not parse scripts, calculate weights or transform parent geometry.
pub fn combine_mesh_layers(mesh:&CompiledMesh,layers:&[MeshStateLayer],weights:&[Vec<f64>],preview:Option<MeshLayerPreview<'_>>)->MeshOffsets {
    let ids:HashSet<&str>=mesh.ids.iter().map(String::as_str).collect();
    let mut result=MeshOffsets::new();
    for (index,layer) in layers.iter().filter(|layer|!layer.poses.is_empty()).enumerate() {
        if let Some(preview)=preview.as_ref().filter(|p|p.layer==index) {
            for (id,p) in preview.points {
                if ids.contains(id.as_str()) {
                    let old=result.entry(id.clone()).or_insert(Vec2{x:0.0,y:0.0});old.x+=p.x;old.y+=p.y;
                }
            }
            continue;
        }
        let offsets=blend_mesh_layer(layer,weights.get(index).map(Vec::as_slice).unwrap_or(&[]));
        for (id,p) in offsets {
            if ids.contains(id.as_str())&&(p.x!=0.0||p.y!=0.0) {
                let old=result.entry(id).or_insert(Vec2{x:0.0,y:0.0});old.x+=p.x;old.y+=p.y;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::{json, Value};

    #[derive(Deserialize)]
    struct Fixture { mesh: MeshInput, base: MeshOffsets, live: MeshOffsets, expected: Value }
    fn fixture() -> Fixture { serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-parity.json")).unwrap() }
    #[test]
    fn mesh_native_shared_fixture_matches_js() {
        let f=fixture();let mesh=CompiledMesh::compile(&f.mesh).unwrap();
        assert_eq!(serde_json::to_value(mesh.evaluate(&f.base,&f.live)).unwrap(),f.expected);
        let empty=MeshOffsets::new();let plain=serde_json::to_value(mesh.evaluate(&empty,&empty)).unwrap();
        assert_eq!(plain["targets"],json!([{ "x":0.0,"y":0.0 },{ "x":12.5,"y":-2.0 },{ "x":3.0,"y":10.0 }]));
        assert_eq!(serde_json::to_value(mesh.evaluate(&f.base,&f.live)).unwrap(),f.expected);
    }
    #[test]
    fn mesh_native_rejects_broken_topology_without_affecting_previous() {
        let f=fixture();let good=CompiledMesh::compile(&f.mesh).unwrap();let mut broken=f.mesh.clone();
        broken.triangles[0][1]="missing".into();assert!(CompiledMesh::compile(&broken).is_err());
        broken=f.mesh.clone();broken.vertices[1].id=broken.vertices[0].id.clone();assert!(CompiledMesh::compile(&broken).is_err());
        broken=f.mesh.clone();broken.triangles.push(["v3".into(),"v1".into(),"v0".into()]);assert!(CompiledMesh::compile(&broken).is_err());
        broken=f.mesh.clone();broken.vertices[0].rest.x=f64::NAN;assert!(CompiledMesh::compile(&broken).is_err());
        assert_eq!(serde_json::to_value(good.evaluate(&f.base,&f.live)).unwrap(),f.expected);
    }
    #[test]
    fn mesh_native_revisions_are_isolated_and_unlimited_by_object_count() {
        let f=fixture();let old=CompiledMesh::compile(&f.mesh).unwrap();let mut changed=f.mesh.clone();changed.vertices[0].rest.x=100.0;
        let next=CompiledMesh::compile(&changed).unwrap();let empty=MeshOffsets::new();
        assert_eq!(old.evaluate(&empty,&empty).targets[0].x,0.0);assert_eq!(next.evaluate(&empty,&empty).targets[0].x,100.0);
        // Many independent meshes, with no global limit or shared mutable state.
        let meshes: Vec<_>=(0..1500).map(|_|CompiledMesh::compile(&f.mesh).unwrap()).collect();
        assert_eq!(meshes.iter().map(|m|m.evaluate(&f.base,&f.live).targets.len()).sum::<usize>(),4500);
    }
    #[test]
    #[ignore = "synthetic timing; run explicitly in release, not a correctness threshold"]
    fn mesh_native_benchmark_100x100() {
        use std::time::Instant;
        let project: Value=serde_json::from_str(include_str!("../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let meshes: Vec<CompiledMesh>=project["objects"].as_array().unwrap().iter().map(|obj|{
            let mesh:MeshInput=serde_json::from_value(obj["artMesh"].clone()).unwrap();CompiledMesh::compile(&mesh).unwrap()
        }).collect();
        let mut base=MeshOffsets::new();let mut live=MeshOffsets::new();
        for id in &meshes[0].ids {base.insert(id.clone(),Vec2{x:1.0,y:2.0});live.insert(id.clone(),Vec2{x:3.0,y:4.0});}
        let mut eval=0.0;let mut json_ms=0.0;let mut binary_ms=0.0;let mut bytes=0;let mut binary_bytes=0;
        for _ in 0..20 {
            let start=Instant::now();let result:Vec<_>=meshes.iter().map(|m|m.evaluate(&base,&live)).collect();eval+=start.elapsed().as_secs_f64()*1000.0;
            let start=Instant::now();let encoded=serde_json::to_vec(&result).unwrap();json_ms+=start.elapsed().as_secs_f64()*1000.0;bytes=encoded.len();
            let slices:Vec<&[Vec2]>=result.iter().map(|mesh|mesh.targets.as_slice()).collect();
            let start=Instant::now();let binary=crate::mesh_wire::encode_mesh_frame(&[0;16],1,1,&slices).unwrap();binary_ms+=start.elapsed().as_secs_f64()*1000.0;binary_bytes=binary.len();
            std::hint::black_box((encoded,binary));
        }
        println!("native 100×100 ×20: evaluate {eval:.2} ms, JSON {json_ms:.2} ms ({bytes} bytes/frame), binary {binary_ms:.2} ms ({binary_bytes} bytes/frame); not IPC or WebView");
    }

    #[test]
    fn mesh_native_bindings_match_shared_fixture() {
        #[derive(Deserialize)]
        struct BindingFixture {mesh:MeshInput,points:Vec<Vec2>,base:MeshOffsets,live:MeshOffsets,expected:Value}
        let f:BindingFixture=serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-binding-parity.json")).unwrap();
        let mesh=CompiledMesh::compile(&f.mesh).unwrap();let binding=mesh.bind_points(&f.points);
        assert_eq!(serde_json::to_value(binding.apply(&f.points,&f.base,&f.live).unwrap()).unwrap(),f.expected);
        assert!(binding.apply(&f.points[..1],&f.base,&f.live).is_err());
        let other=CompiledMesh::compile(&f.mesh).unwrap();let other_binding=other.bind_points(&f.points);
        assert_eq!(serde_json::to_value(other_binding.apply(&f.points,&f.base,&f.live).unwrap()).unwrap(),f.expected);
    }

    #[test]
    fn mesh_binding_reuses_parent_evaluation_and_rejects_other_topology() {
        #[derive(Deserialize)]
        struct BindingFixture {mesh:MeshInput,points:Vec<Vec2>,base:MeshOffsets,live:MeshOffsets}
        let f:BindingFixture=serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-binding-parity.json")).unwrap();
        let parent=CompiledMesh::compile(&f.mesh).unwrap();let binding=parent.bind_points(&f.points);
        let evaluated=parent.evaluate(&f.base,&f.live);
        let reused=binding.apply_evaluated(&f.points,&evaluated).unwrap();
        assert_eq!(serde_json::to_value(&reused).unwrap(),serde_json::to_value(binding.apply(&f.points,&f.base,&f.live).unwrap()).unwrap());
        assert!(binding.apply_evaluated(&f.points[..1],&evaluated).is_err());
        let other=CompiledMesh::compile(&f.mesh).unwrap();let wrong=other.evaluate(&f.base,&f.live);
        assert!(binding.apply_evaluated(&f.points,&wrong).is_err());
        let incomplete=EvaluatedMesh{targets:vec![],uv:evaluated.uv,triangles:evaluated.triangles};
        assert!(binding.apply_evaluated(&f.points,&incomplete).is_err());
        // Reuse the same parent result across independent child point bindings.
        let second=parent.bind_points(&f.points[..1]);
        assert_eq!(serde_json::to_value(second.apply_evaluated(&f.points[..1],&evaluated).unwrap()).unwrap(),serde_json::to_value(&reused[..1]).unwrap());
    }
    #[test]
    fn mesh_native_bindings_skip_degenerate_faces_and_preserve_holes() {
        let v=|id:&str,x:f64,y:f64|MeshVertex{id:id.into(),rest:Vec2{x,y},uv:Vec2{x:0.0,y:0.0}};
        let input=MeshInput{vertices:vec![v("a",0.0,0.0),v("b",4.0,0.0),v("c",8.0,0.0)],triangles:vec![["a".into(),"b".into(),"c".into()]]};
        let mesh=CompiledMesh::compile(&input).unwrap();let points=[Vec2{x:2.0,y:0.0},Vec2{x:3.0,y:2.0}];let bindings=mesh.bind_points(&points);
        let mut offsets=MeshOffsets::new();offsets.insert("a".into(),Vec2{x:10.0,y:20.0});
        let result=bindings.apply(&points,&offsets,&MeshOffsets::new()).unwrap();
        for (actual,expected) in result.iter().zip(points){assert_eq!(actual.x,expected.x);assert_eq!(actual.y,expected.y);}
    }

    #[test]
    fn mesh_native_blend_matches_shared_fixture() {
        #[derive(Deserialize)] struct Case {weights:Vec<f64>,expected:Value}
        #[derive(Deserialize)] struct BlendFixture {layer:MeshStateLayer,cases:Vec<Case>}
        let f:BlendFixture=serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-blend-parity.json")).unwrap();
        for case in f.cases {assert_eq!(serde_json::to_value(blend_mesh_layer(&f.layer,&case.weights)).unwrap(),case.expected);}
        let mut layer=f.layer;layer.normalize="sum".into();
        let offsets=blend_mesh_layer(&layer,&[3.0,1.0,f64::NAN]);assert_eq!(offsets["v0"].x,20.0);assert!(!offsets.contains_key("invalid"));assert!(!offsets.contains_key("v3"));
        assert!(valid_vertex_id("v0"));assert!(valid_vertex_id("v100"));assert!(!valid_vertex_id("v01"));assert!(!valid_vertex_id("v"));assert!(!valid_vertex_id("vx"));
    }

    #[test]
    fn mesh_native_layer_combination_and_preview_match_shared_fixture() {
        #[derive(Deserialize)] struct Preview {layer:usize,points:MeshOffsets}
        #[derive(Deserialize)] #[serde(rename_all="camelCase")]
        struct Fixture {layers:Vec<MeshStateLayer>,weights:Vec<Vec<f64>>,normal:Value,preview:Preview,preview_expected:Value}
        let f:Fixture=serde_json::from_str(include_str!("../../../tests/fixtures/native-mesh-layers-parity.json")).unwrap();
        let mesh_fixture:MeshInput=serde_json::from_value(serde_json::from_str::<Value>(include_str!("../../../tests/fixtures/native-mesh-binding-parity.json")).unwrap()["mesh"].clone()).unwrap();
        let mesh=CompiledMesh::compile(&mesh_fixture).unwrap();
        assert_eq!(serde_json::to_value(combine_mesh_layers(&mesh,&f.layers,&f.weights,None)).unwrap(),f.normal);
        let preview=MeshLayerPreview{layer:f.preview.layer,points:&f.preview.points};
        assert_eq!(serde_json::to_value(combine_mesh_layers(&mesh,&f.layers,&f.weights,Some(preview))).unwrap(),f.preview_expected);
        let empty=MeshOffsets::new();let empty_preview=MeshLayerPreview{layer:0,points:&empty};
        let only_second=combine_mesh_layers(&mesh,&f.layers,&f.weights,Some(empty_preview));
        assert_eq!(only_second.len(),2);assert_eq!(only_second["v0"].x,2.0);assert_eq!(only_second["v1"].y,3.0);
        assert!(combine_mesh_layers(&mesh,&f.layers,&[],None).is_empty());
    }

}
