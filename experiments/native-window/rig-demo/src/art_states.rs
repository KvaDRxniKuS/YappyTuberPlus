//! Compile and evaluate point-state layers without reading newer input values.
//! Playback is driven solely by weights returned by the same rig frame.
use rig_core::{mesh::MeshOffsets,Frame,Vec2};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug)] struct Pose { at:f64, points:MeshOffsets }
#[derive(Debug)] struct Layer { average:bool, poses:Vec<Pose> }
#[derive(Debug)] pub struct ArtStates { layers:Vec<Layer> }
fn vertex_id(id:&str)->bool {
    let Some(n)=id.strip_prefix('v') else{return false};
    !n.is_empty() && n.bytes().all(|c|c.is_ascii_digit()) && (n.len()==1 || !n.starts_with('0'))
}
impl ArtStates {
    pub fn parse(script:&str,ids:&HashSet<String>)->Result<Self,String> {
        let Some(meta)=script.lines().find_map(|line|line.trim().strip_prefix("// @states ")) else{return Ok(Self{layers:vec![]})};
        let value:Value=serde_json::from_str(meta).map_err(|_|"invalid states metadata")?;
        let layers=value.get("layers").and_then(Value::as_array).ok_or("invalid state layers")?;
        let mut result=Vec::new();let mut point_count=0usize;
        for layer in layers {
            if !layer.is_object(){continue;}
            let empty=Vec::new();let poses=layer.get("poses").and_then(Value::as_array).unwrap_or(&empty);
            // readLayer normalizes absent, empty and invalid params to "0",
            // so imported layers are bound and keys are sorted/deduplicated.
            let bound=true;
            let mut items=Vec::new();
            for pose in poses {
                if !pose.is_object(){continue;}
                let at=pose.get("at").and_then(Value::as_f64).filter(|n|n.is_finite()).unwrap_or(items.len() as f64);
                let mut points=MeshOffsets::new();
                if let Some(raw)=pose.get("points").and_then(Value::as_object) {
                    for (id,p) in raw {
                        if !vertex_id(id) || !ids.contains(id) {continue;}
                        let Some(a)=p.as_array() else {continue};
                        let Some(x)=a.first().and_then(Value::as_f64).filter(|v|v.is_finite()) else {continue};
                        let Some(y)=a.get(1).and_then(Value::as_f64).filter(|v|v.is_finite()) else {continue};
                        point_count=point_count.checked_add(1).filter(|n|*n<=4_000_000).ok_or("state point memory budget exceeded")?;
                        points.insert(id.clone(),Vec2{x,y});
                    }
                }
                items.push(Pose{at,points});
            }
            if bound {
                items.sort_by(|a,b|a.at.total_cmp(&b.at));
                let mut unique:Vec<Pose>=Vec::new();
                for item in items {if unique.last().is_some_and(|last|last.at==item.at){unique.pop();}unique.push(item);}
                items=unique;
            }
            if !items.is_empty(){result.push(Layer{average:layer.get("normalize").and_then(Value::as_str)==Some("average"),poses:items});}
        }
        Ok(Self{layers:result})
    }
    pub fn weight_names(&self)->Vec<String> {
        self.layers.iter().enumerate().flat_map(|(i,l)|{
            let has_points=l.poses.iter().any(|p|!p.points.is_empty());
            (0..l.poses.len()).filter(move |_|has_points).map(move |j|format!("states_art_w{i}_{j}"))
        }).collect()
    }
    pub fn offsets(&self,object_id:&str,frame:&Frame)->Result<MeshOffsets,String> {
        let mut result=MeshOffsets::new();
        for (i,layer) in self.layers.iter().enumerate() {
            let mut sum=MeshOffsets::new();let mut denominator=0.;
            for (j,pose) in layer.poses.iter().enumerate() {
                let weight=frame.vars.get(object_id).and_then(|v|v.get(&format!("states_art_w{i}_{j}"))).copied().unwrap_or(0.);
                if !weight.is_finite(){continue;}
                denominator+=weight;
                for (id,p) in &pose.points {let q=sum.entry(id.clone()).or_insert(Vec2{x:0.,y:0.});q.x+=p.x*weight;q.y+=p.y*weight;}
            }
            for (id,mut p) in sum {
                if layer.average {if denominator.abs()>1e-9 {p.x/=denominator;p.y/=denominator;} else {p=Vec2{x:0.,y:0.};}}
                let q=result.entry(id).or_insert(Vec2{x:0.,y:0.});q.x+=p.x;q.y+=p.y;
                if !q.x.is_finite()||!q.y.is_finite(){return Err("nonfinite state offset".into());}
            }
        }
        Ok(result)
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn average_counts_missing_points_and_layers_sum() {
        let script=r#"// @states {"layers":[{"poses":[]},{"param":"input.x","normalize":"average","poses":[{"at":1,"points":{"v0":[10,0]}},{"at":0}]},{"param":"","poses":[{"points":{"v0":[2,4],"v99":[5,5]}}]}]}"#;
        let states=ArtStates::parse(script,&HashSet::from(["v0".into()])).unwrap();
        assert_eq!(states.weight_names(),["states_art_w0_0","states_art_w0_1","states_art_w1_0"]);
        let mut frame=Frame::default();frame.vars.insert("o".into(),[("states_art_w0_0".into(),1.),("states_art_w0_1".into(),1.),("states_art_w1_0".into(),0.5)].into());
        let offsets=states.offsets("o",&frame).unwrap();assert_eq!(offsets["v0"].x,6.);assert_eq!(offsets["v0"].y,2.);assert_eq!(offsets.len(),1);
    }
    #[test] fn zero_average_and_duplicate_bound_key() {
        let s=r#"// @states {"layers":[{"param":"x","normalize":"average","poses":[{"at":0,"points":{"v0":[1,0]}},{"at":0,"points":{"v0":[3,0]}},{"at":1}]}]}"#;
        let states=ArtStates::parse(s,&HashSet::from(["v0".into()])).unwrap();
        assert_eq!(states.weight_names().len(),2);
        let mut f=Frame::default();f.vars.insert("o".into(),[("states_art_w0_0".into(),1.),("states_art_w0_1".into(),-1.)].into());
        assert_eq!(states.offsets("o",&f).unwrap()["v0"].x,0.);
        f.vars.get_mut("o").unwrap().insert("states_art_w0_1".into(),0.);
        assert_eq!(states.offsets("o",&f).unwrap()["v0"].x,3.);
    }
}
