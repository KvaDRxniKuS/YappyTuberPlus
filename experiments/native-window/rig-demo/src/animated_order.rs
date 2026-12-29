//! Resolve project draw order for a rig frame, independent of window count.
use crate::{project_inspect::Inspection,static_project::StaticProject};
use rig_core::Frame;
use serde_json::Value;
use std::{cmp::Ordering,collections::HashMap};
/// Matches the relevant WebView scriptLayer/Number semantics for numeric
/// literals, including unsigned radix forms. A whitespace-only expression
/// selects the base layer as in WebView.
pub(crate) fn layer_expression(script:&str)->Option<&str>{
    script.lines().find_map(|line|{let line=line.trim_start_matches([' ', '\t']);let (left,right)=line.split_once('=')?;if left.trim_end_matches([' ', '\t'])!="layer"{return None;}if right.is_empty(){None}else{Some(right.trim())}})
}
pub(crate) fn numeric_layer(expr:&str)->Option<f64>{
    let radix=if expr.starts_with("0x")||expr.starts_with("0X"){Some(16)}else if expr.starts_with("0b")||expr.starts_with("0B"){Some(2)}else if expr.starts_with("0o")||expr.starts_with("0O"){Some(8)}else{None};
    let n=if let Some(radix)=radix {let digits=&expr[2..];if digits.is_empty(){return None;}let mut n=0.;for c in digits.chars(){n=n*radix as f64+c.to_digit(radix)? as f64;}n}else{expr.parse::<f64>().ok()?};
    if n.is_finite(){Some(n)}else{None}
}
struct Entry {path:Vec<usize>,index:usize}
enum Layer {Base(f64),Frame(f64),Inherit(usize)}
pub struct AnimatedOrder {entries:Vec<Entry>,layers:Vec<Layer>,ids:Vec<String>}
fn number(o:&Value)->Result<f64,String>{o["base"]["layer"].as_f64().filter(|v|v.is_finite()).ok_or_else(||"invalid base layer".into())}
fn frontness(a:&[usize],b:&[usize])->Ordering {for (x,y) in a.iter().zip(b){if x!=y{return y.cmp(x)}}a.len().cmp(&b.len())}
impl AnimatedOrder {
 pub fn compile(scene:&StaticProject,inspection:&Inspection)->Result<Self,String>{
    let objects=inspection.raw()["objects"].as_array().ok_or("missing objects")?;let mut indices=HashMap::new();let mut ids=Vec::new();
    for (i,o) in objects.iter().enumerate(){let id=o["id"].as_str().filter(|s|!s.is_empty()).ok_or("invalid object id")?;if indices.insert(id,i).is_some(){return Err("duplicate object id".into());}ids.push(id.to_owned());}
    let mut parents=Vec::with_capacity(objects.len());let mut layers=Vec::with_capacity(objects.len());
    for o in objects {
        let parent=match o.get("parentId"){None|Some(Value::Null)=>None,Some(v)=>Some(*indices.get(v.as_str().ok_or("invalid parent id")?).ok_or("missing parent")?)};parents.push(parent);
        let base=number(o)?;let binding=o.get("baseBindings").and_then(|v|v.get("layer")).is_some_and(|v|!v.is_null() && v!=false && v!="");
        let expression=o.get("script").and_then(Value::as_str).and_then(layer_expression);
        let rule=if binding {Layer::Frame(base)} else if let Some(expr)=expression {
            if expr=="inherit" {parent.map_or(Layer::Base(base),|i|Layer::Inherit(i))}
            else if expr.is_empty(){Layer::Base(base)}
            else if let Some(n)=numeric_layer(expr) {Layer::Base(n)}else{Layer::Frame(base)}
        }else{Layer::Base(base)};
        layers.push(rule);
    }
    let mut entries=Vec::with_capacity(scene.draw_ids.len());let mut budget=0usize;
    for id in &scene.draw_ids {let mut cursor=Some(*indices.get(id.as_str()).ok_or("draw object missing")?);let mut path=Vec::new();
        while let Some(i)=cursor {if path.len()>=objects.len()||path.len()>=4096{return Err("cyclic or too deep hierarchy".into());}path.push(i);cursor=parents[i];}
        path.reverse();budget=budget.checked_add(path.len()).filter(|n|*n<=4_000_000).ok_or("draw paths exceed memory budget")?;
        let idx=*indices.get(id.as_str()).unwrap();entries.push(Entry{path,index:idx});
    }
    Ok(Self{entries,layers,ids})
 }
 fn resolve(&self,mut i:usize,frame:&Frame)->Result<f64,String>{
    for _ in 0..=self.layers.len() {match self.layers.get(i).ok_or("invalid layer object")? {
        Layer::Base(v)=>return Ok(*v),Layer::Frame(default)=>return match frame.objects.get(&self.ids[i]).and_then(|v|v.get("layer")){Some(v) if v.is_finite()=>Ok(*v),Some(_)=>Err("nonfinite frame layer".into()),None=>Ok(*default)},
        Layer::Inherit(parent)=>i=*parent,
    }}Err("cyclic layer inheritance".into())
 }
 pub fn order(&self,frame:&Frame)->Result<Vec<u32>,String>{
    let mut ranked=Vec::with_capacity(self.entries.len());
    for (i,e) in self.entries.iter().enumerate(){ranked.push((i,self.resolve(e.index,frame)?));}
    ranked.sort_by(|(a,x),(b,y)|x.total_cmp(y).then_with(||frontness(&self.entries[*a].path,&self.entries[*b].path)));
    ranked.into_iter().map(|(i,_)|u32::try_from(i).map_err(|_|"too many draws".into())).collect()
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn layer_literal_matches_javascript_number_for_supported_forms(){
    for (s,n) in [("12",12.),("-2.5",-2.5),("1e2",100.),("0xff",255.),("0b101",5.),("0o17",15.)] {assert_eq!(numeric_layer(s),Some(n));}
    for s in ["", "0x", "0xzz", "-0x1", "Infinity", "NaN", "1+2"] {assert_eq!(numeric_layer(s),None);}
    assert_eq!(layer_expression("layer =  \nlayer = -2.5"),Some(""));assert_eq!(layer_expression("layer ="),None);assert_eq!(layer_expression("layer_extra = 2"),None);
 }
 #[test] fn inherited_layer_tracks_parent_formula(){
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
    a["parentId"]="parent".into();a["script"]="layer = inherit".into();b["script"]="layer = 1".into();
    let parent=serde_json::json!({"id":"parent","kind":"group","enabled":true,"parentId":null,"base":{"layer":0},"script":"layer = time"});
    p["objects"]=serde_json::json!([a,b,parent]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();
    let order=AnimatedOrder::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert("parent".into(),[("layer".into(),2.)].into());
    let ids=order.order(&f).unwrap().into_iter().map(|i|scene.draw_ids[i as usize].as_str()).collect::<Vec<_>>();assert_eq!(ids,["detail_1","detail_0"]);
 }
 #[test] fn formula_changes_order_but_base_literal_and_structure_stay_stable(){
    let mut p:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();
    a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");a["script"]="layer = time".into();b["script"]="layer = 1".into();
    p["objects"]=serde_json::json!([a,b]);let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();
    let order=AnimatedOrder::compile(&scene,&data).unwrap();let mut f=Frame::default();f.objects.insert("detail_0".into(),[("layer".into(),2.)].into());
    let ids=|indices:Vec<u32>|indices.into_iter().map(|i|scene.draw_ids[i as usize].clone()).collect::<Vec<_>>();
    assert_eq!(ids(order.order(&f).unwrap()),["detail_1","detail_0"]);f.objects.get_mut("detail_0").unwrap().insert("layer".into(),0.);
    assert_eq!(ids(order.order(&f).unwrap()),["detail_0","detail_1"]);
 }
 #[test] fn equal_layers_follow_structure_not_array_position(){
    // WebView sorts equal layers by structure (children after parents, later
    // siblings in front). Array position alone must not change that result.
    let template:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut base=template["objects"][0].clone();base.as_object_mut().unwrap().remove("artMesh");base["script"]="".into();base["enabled"]=true.into();base["base"]["layer"]=0.into();
    let object=|id:&str,parent:Option<&str>|{let mut o=base.clone();o["id"]=id.into();o["parentId"]=parent.map_or(Value::Null,|p|p.into());o};
    let mut raw=template.clone();let mut dynamic=object("P",None);dynamic["script"]="layer = time".into();raw["objects"]=serde_json::json!([dynamic,object("C",Some("P")),object("S",None)]);
    let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=crate::static_project::from_inspection(&data).unwrap();
    let order=AnimatedOrder::compile(&scene,&data).unwrap();let names=|f:&Frame|order.order(f).unwrap().into_iter().map(|i|scene.draw_ids[i as usize].clone()).collect::<Vec<_>>();
    let mut f=Frame::default();assert_eq!(names(&f),["S","P","C"]);
    f.objects.insert("P".into(),[("layer".into(),1.)].into());assert_eq!(names(&f),["S","C","P"]);
    // Cyclic parents are refused before any order is compiled.
    let mut cyclic=template.clone();cyclic["objects"]=serde_json::json!([object("A",Some("B")),object("B",Some("A"))]);
    let bytes=serde_json::to_vec(&cyclic).unwrap();let inspected=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();assert!(crate::static_project::from_inspection(&inspected).is_err());
 }
}
