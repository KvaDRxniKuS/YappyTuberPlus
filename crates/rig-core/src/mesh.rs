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

impl CompiledMesh {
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
        let mut eval=0.0;let mut json_ms=0.0;let mut bytes=0;
        for _ in 0..20 {
            let start=Instant::now();let result:Vec<_>=meshes.iter().map(|m|m.evaluate(&base,&live)).collect();eval+=start.elapsed().as_secs_f64()*1000.0;
            let start=Instant::now();let encoded=serde_json::to_vec(&result).unwrap();json_ms+=start.elapsed().as_secs_f64()*1000.0;bytes=encoded.len();
            std::hint::black_box(encoded);
        }
        println!("native 100×100 ×20: evaluate {eval:.2} ms, JSON {json_ms:.2} ms, bytes/frame {bytes}; not IPC or WebView");
    }

}
