//! Narrow, fixture-only bridge from real rig-core state weights to mesh offsets.
//! This is not a general states parser or a renderer.
use rig_core::{instances::{InstanceId,Instances},mesh::{MeshInput,MeshOffsets},mesh_scene::NativeMeshScene,InputValues,RigPreset,Vec2};
use serde_json::Value;
use std::collections::HashMap;

struct ObjectState {id:String, points:MeshOffsets, expanded:Vec<Vec2>}
pub struct FixtureMotion {instances:Instances,instance:InstanceId,scene:NativeMeshScene,objects:Vec<ObjectState>}
impl FixtureMotion {
    /// Uses only the checked-in fixture: external scripts are not evaluated here.
    pub fn bundled()->Result<Self,String> {
        let raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).map_err(|e|e.to_string())?;
        let mut preset:RigPreset=serde_json::from_value(raw.clone()).map_err(|e|format!("fixture runtime: {e}"))?;
        let objects=raw["objects"].as_array().ok_or("fixture objects missing")?;
        if objects.len()!=preset.objects.len() {return Err("fixture object count mismatch".into());}
        let mut mesh_inputs=Vec::with_capacity(objects.len());let mut states=Vec::with_capacity(objects.len());
        for (raw,object) in objects.iter().zip(preset.objects.iter_mut()) {
            if raw["id"].as_str()!=Some(&object.id) || raw["kind"]!="sprite" || !raw["parentId"].is_null() {return Err("unsupported fixture object".into());}
            let script=raw["script"].as_str().ok_or("fixture script missing")?;
            let meta=script.lines().find_map(|line|line.trim().strip_prefix("// @states ")).ok_or("fixture states missing")?;
            let meta:Value=serde_json::from_str(meta).map_err(|_|"invalid fixture states")?;
            let layers=meta["layers"].as_array().ok_or("fixture layers missing")?;
            if layers.len()!=1 || layers[0]["normalize"]!="sum" {return Err("unsupported fixture layers".into());}
            let poses=layers[0]["poses"].as_array().ok_or("fixture poses missing")?;
            if poses.len()!=2 || poses[0]["at"]!=0 || poses[1]["at"]!=1 || !poses[0]["points"].is_null() {return Err("unsupported fixture poses".into());}
            let points=poses[1]["points"].as_object().ok_or("fixture vertex offsets missing")?;
            let mut offsets=MeshOffsets::new();
            for (id,p) in points {
                let a=p.as_array().filter(|p|p.len()==2).ok_or("invalid fixture point")?;
                let x=a[0].as_f64().filter(|v|v.is_finite()).ok_or("invalid fixture point x")?;
                let y=a[1].as_f64().filter(|v|v.is_finite()).ok_or("invalid fixture point y")?;
                offsets.insert(id.clone(),Vec2{x,y});
            }
            let mesh:MeshInput=serde_json::from_value(raw["artMesh"].clone()).map_err(|_|"invalid fixture mesh")?;
            if offsets.len()!=mesh.vertices.len() || mesh.vertices.iter().any(|v|!offsets.contains_key(&v.id)) {return Err("fixture point ids do not match mesh".into());}
            let mut expanded=Vec::with_capacity(mesh.triangles.len().checked_mul(3).ok_or("fixture mesh too large")?);
            for face in &mesh.triangles {for id in face {expanded.push(*offsets.get(id).ok_or("fixture face offset missing")?);}}
            object.watch=vec!["states_art_w0_1".into()];
            mesh_inputs.push((object.id.clone(),mesh));states.push(ObjectState{id:object.id.clone(),points:offsets,expanded});
        }
        let scene=NativeMeshScene::new([0;16],1,&mesh_inputs)?;
        let mut instances=Instances::new();let instance=instances.create(preset).map_err(|e|format!("fixture rig: {e:?}"))?;
        instances.play(instance).map_err(|e|format!("fixture rig: {e:?}"))?;
        Ok(Self{instances,instance,scene,objects:states})
    }
    pub fn pause(&mut self)->Result<(),String> {self.instances.pause(self.instance).map_err(|e|format!("{e:?}"))}
    pub fn play(&mut self)->Result<(),String> {self.instances.play(self.instance).map_err(|e|format!("{e:?}"))}
    /// Expanded deltas follow the same object and triangle order as the
    /// bundled preview, evaluated once per simulation tick for all windows.
    pub fn deltas(&mut self,time:f64)->Result<Vec<[f32;2]>,String> {
        let frame=self.instances.tick(self.instance,time,InputValues::default()).map_err(|e|format!("fixture tick: {e:?}"))?.ok_or("fixture is paused")?;
        if !frame.diagnostics.is_empty() {return Err(format!("fixture diagnostics: {:?}",frame.diagnostics));}
        let mut result=Vec::new();
        for object in &self.objects {
            let weight=*frame.vars.get(&object.id).and_then(|v|v.get("states_art_w0_1")).filter(|v|v.is_finite()).ok_or("fixture state weight missing")?;
            result.try_reserve(object.expanded.len()).map_err(|_|"fixture delta allocation failed")?;
            result.extend(object.expanded.iter().map(|p|[(p.x*weight) as f32,(p.y*weight) as f32]));
        }
        Ok(result)
    }
    pub fn offsets(&mut self,time:f64)->Result<HashMap<String,MeshOffsets>,String> {
        let frame=self.instances.tick(self.instance,time,InputValues::default()).map_err(|e|format!("fixture tick: {e:?}"))?.ok_or("fixture is paused")?;
        if !frame.diagnostics.is_empty() {return Err(format!("fixture diagnostics: {:?}",frame.diagnostics));}
        let mut offsets=HashMap::with_capacity(self.objects.len());
        for object in &self.objects {
            let weight=*frame.vars.get(&object.id).and_then(|vars|vars.get("states_art_w0_1")).filter(|v|v.is_finite()).ok_or("fixture state weight missing")?;
            offsets.insert(object.id.clone(),object.points.iter().map(|(id,p)|(id.clone(),Vec2{x:p.x*weight,y:p.y*weight})).collect());
        }
        Ok(offsets)
    }
    pub fn first_vertex(&mut self,time:f64)->Result<Vec2,String> {
        let offsets=self.offsets(time)?;
        let frame=self.scene.evaluate(1,&HashMap::new(),&offsets)?;
        frame.meshes.first().and_then(|m|m.targets.first()).copied().ok_or("fixture vertex missing".into())
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn fixture_scripts_drive_authored_vertex_states_not_a_global_translation() {
        let mut motion=FixtureMotion::bundled().unwrap();
        let first=motion.first_vertex(0.).unwrap();
        assert!(first.x.abs()<1e-9 && (first.y-3.5).abs()<1e-6,"{first:?}");
        let later=motion.first_vertex(std::f64::consts::PI/6.).unwrap();
        assert!(later.x.abs()<1e-9 && (later.y-7.).abs()<1e-6,"{later:?}");
        let offsets=motion.offsets(std::f64::consts::PI/6.).unwrap();
        assert!((offsets["detail_0"]["v1"].x-3.045).abs()<1e-6);
        assert_ne!(offsets["detail_0"]["v1"].x,offsets["detail_1"]["v1"].x);
        let deltas=motion.deltas(std::f64::consts::PI/6.).unwrap();assert_eq!(deltas.len(),16200*3);
        assert!((deltas[0][1]-7.).abs()<1e-5);assert!((deltas[1][0]-3.045).abs()<1e-5);
    }
}
