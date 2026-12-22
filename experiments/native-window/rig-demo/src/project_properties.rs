//! Read-only base properties and an isolated, in-memory edit experiment.
//! Neither API changes playback, the inspection, or the project file.
use serde_json::Value;

fn clean(s:&str)->String{s.chars().filter(|c|!c.is_control()).take(100).collect()}
fn number(o:&Value,key:&str)->String{o.get(key).and_then(Value::as_f64).filter(|n|n.is_finite()).map(|n|format!("{n:.2}")).unwrap_or_else(||"—".into())}
fn object<'a>(root:&'a Value,id:&str)->Option<&'a Value>{root.get("objects")?.as_array()?.iter().find(|o|o.get("id").and_then(Value::as_str)==Some(id))}
/// Fixed-line, bounded, display-only summary. Numbers are source base values,
/// not the animation output. Missing values are never invented.
pub fn lines(root:&Value,id:Option<&str>)->Vec<String>{
    let mut out=vec!["Свойства (база; только просмотр)".into()];
    let Some(o)=id.and_then(|id|object(root,id)) else{out.push("Нет выбранного объекта".into());return out;};
    let text=|v:&Value|v.as_str().map(clean).filter(|s|!s.is_empty()).unwrap_or_else(||"—".into());
    let base=&o["base"];let pivot=&o["pivot"];
    out.push(format!("Имя: {}",text(&o["name"])));
    out.push(format!("Тип: {}  ID: {}",text(&o["kind"]),text(&o["id"])));
    out.push(format!("X: {}  Y: {}",number(base,"x"),number(base,"y")));
    out.push(format!("Поворот: {}  размер: {} × {}",number(base,"rotation"),number(o,"width"),number(o,"height")));
    out.push(format!("Масштаб: {} / {}",number(base,"sizeX"),number(base,"sizeY")));
    out.push(format!("Наклон: {} / {}",number(base,"skewX"),number(base,"skewY")));
    out.push(format!("Пивот: {} / {}",number(pivot,"x"),number(pivot,"y")));
    out.push(format!("Непрозрачность: {}  видно: {}",number(base,"opacity"),number(base,"visible")));
    out.push(format!("Родитель: {}",text(&o["parentId"])));out
}

/// Deliberately small allowlist: this isolated model is not wired to the UI,
/// animation or saving. Unknown project data is preserved verbatim in memory.
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Field {X,Y,Rotation}
impl Field {fn key(self)->&'static str {match self {Self::X=>"x",Self::Y=>"y",Self::Rotation=>"rotation"}}}
#[derive(Clone)] struct Mutation {id:String,before:Value,after:Value}
#[derive(Clone)] struct Change {objects:Vec<Mutation>}
pub struct Draft {root:Value,undo:Vec<Change>,redo:Vec<Change>}
impl Draft {
    pub fn new(root:&Value)->Result<Self,&'static str>{
        let objects=root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let mut ids=std::collections::HashSet::new();
        for o in objects {let id=o.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("invalid id")?;if !ids.insert(id){return Err("duplicate id");}}
        Ok(Self{root:root.clone(),undo:Vec::new(),redo:Vec::new()})
    }
    pub fn raw(&self)->&Value {&self.root}
    fn write(&mut self,c:&Change,forward:bool)->Result<(),&'static str>{
        // Validate every original base before writing any of them.
        let objects=self.root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let by_id:std::collections::HashMap<&str,usize>=objects.iter().enumerate().filter_map(|(i,o)|Some((o.get("id")?.as_str()?,i))).collect();
        let mut indices=Vec::with_capacity(c.objects.len());
        for m in &c.objects {let index=*by_id.get(m.id.as_str()).ok_or("missing object")?;let expected=if forward {&m.before}else{&m.after};
            if objects[index].get("base")!=Some(expected){return Err("stale change");}indices.push(index);}
        let objects=self.root.get_mut("objects").and_then(Value::as_array_mut).ok_or("missing objects")?;
        for (m,i) in c.objects.iter().zip(indices){objects[i]["base"]=if forward {m.after.clone()}else{m.before.clone()};}Ok(())
    }
    /// Numeric single-object inspector edit, with original propagateBase for
    /// translation and rotation. Base bindings are rejected until their
    /// expression semantics can be implemented faithfully.
    pub fn set(&mut self,id:&str,field:Field,value:f64)->Result<bool,&'static str>{
        if !value.is_finite() || value.abs()>1_000_000. {return Err("invalid value");}
        let objects=self.root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let target=object(&self.root,id).ok_or("missing object")?;
        if target.get("baseBindings").is_some_and(|v|!v.is_null() && !v.as_object().is_some_and(|m|m.is_empty())) {return Err("base bindings not supported");}
        let base=target.get("base").and_then(Value::as_object).ok_or("missing base")?;
        let get=|o:&serde_json::Map<String,Value>,key:&str|o.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid base");
        let old=get(base,field.key())?;if old==value{return Ok(false);}
        let (origin_x,origin_y)=(get(base,"x")?,get(base,"y")?);let delta=value-old;
        if !delta.is_finite(){return Err("invalid delta");}
        let mut children:std::collections::HashMap<&str,Vec<usize>>=std::collections::HashMap::new();
        for (i,o) in objects.iter().enumerate(){if let Some(parent)=o.get("parentId").and_then(Value::as_str){children.entry(parent).or_default().push(i);}}
        let mut stack=children.get(id).cloned().unwrap_or_default();let mut seen=std::collections::HashSet::from([id]);let mut descendants=Vec::new();
        while let Some(i)=stack.pop(){let child_id=objects[i]["id"].as_str().ok_or("invalid id")?;if !seen.insert(child_id){return Err("cyclic hierarchy");}descendants.push(i);if let Some(next)=children.get(child_id){stack.extend(next);}}
        let mut after=Value::Object(base.clone());after[field.key()]=Value::from(value);
        let mut changes=vec![Mutation{id:id.to_owned(),before:Value::Object(base.clone()),after}];
        let angle=if field==Field::Rotation {delta.to_radians()}else{0.};let (sin,cos)=angle.sin_cos();
        for i in descendants {
            let obj=&objects[i];let before=obj.get("base").and_then(Value::as_object).ok_or("missing descendant base")?;
            let (x,y,r)=(get(before,"x")?,get(before,"y")?,get(before,"rotation")?);
            let (dx,dy)=(x-origin_x,y-origin_y);let (shift_x,shift_y)=(if field==Field::X {delta}else{0.},if field==Field::Y {delta}else{0.});
            let (nx,ny,nr)=(origin_x+dx*cos-dy*sin+shift_x,origin_y+dx*sin+dy*cos+shift_y,r+angle.to_degrees());
            if [nx,ny,nr].iter().any(|v|!v.is_finite()||v.abs()>1_000_000.){return Err("invalid propagated value");}
            let mut after=Value::Object(before.clone());after["x"]=nx.into();after["y"]=ny.into();after["rotation"]=nr.into();
            changes.push(Mutation{id:obj["id"].as_str().ok_or("invalid id")?.to_owned(),before:Value::Object(before.clone()),after});
        }
        let change=Change{objects:changes};self.write(&change,true)?;
        self.undo.push(change);if self.undo.len()>128{self.undo.remove(0);}self.redo.clear();Ok(true)
    }
    pub fn undo(&mut self)->Result<bool,&'static str>{let Some(c)=self.undo.last().cloned() else{return Ok(false);};self.write(&c,false)?;self.undo.pop();self.redo.push(c);Ok(true)}
    pub fn redo(&mut self)->Result<bool,&'static str>{let Some(c)=self.redo.last().cloned() else{return Ok(false);};self.write(&c,true)?;self.redo.pop();self.undo.push(c);Ok(true)}
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn base_properties_are_explicit_sanitized_and_read_only(){let p=serde_json::json!({"objects":[{"id":"a","name":"A\nB","kind":"sprite","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}]});let copy=p.clone();let summary=lines(&p,Some("a"));assert_eq!(summary[1],"Имя: AB");assert!(summary[3].contains("1.00"));assert!(summary[5].contains('—'));assert_eq!(p,copy);assert_eq!(lines(&p,Some("missing"))[1],"Нет выбранного объекта");}
 #[test] fn draft_undo_redo_isolated_and_rejects_invalid_input(){let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}],"unknown":[1,2]});let mut d=Draft::new(&p).unwrap();assert!(d.set("a",Field::X,4.).unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],4.);assert_eq!(p["objects"][0]["base"]["x"],1);assert!(d.set("a",Field::Y,f64::NAN).is_err());assert!(d.set("bad",Field::X,2.).is_err());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw()["unknown"],p["unknown"]);assert!(d.undo().unwrap());assert!(d.set("a",Field::Rotation,5.).unwrap());assert!(!d.redo().unwrap());assert!(!d.set("a",Field::Rotation,5.).unwrap());}
 #[test] fn parent_edits_propagate_once_and_undo_as_one_transaction(){
    let root=serde_json::json!({"objects":[
      {"id":"p","parentId":null,"base":{"x":10,"y":20,"rotation":0,"sizeX":1,"future":7}},
      {"id":"c","parentId":"p","base":{"x":20,"y":20,"rotation":10}},
      {"id":"g","parentId":"c","base":{"x":20,"y":25,"rotation":20}},
      {"id":"other","parentId":null,"base":{"x":77,"y":88,"rotation":2}}],"future":[1,2]});
    let mut d=Draft::new(&root).unwrap();assert!(d.set("p",Field::Rotation,90.).unwrap());
    let b=&d.raw()["objects"];let val=|i:usize,k:&str|b[i]["base"][k].as_f64().unwrap();
    assert!((val(1,"x")-10.).abs()<1e-9 && (val(1,"y")-30.).abs()<1e-9 && (val(1,"rotation")-100.).abs()<1e-9);
    assert!((val(2,"x")-5.).abs()<1e-9 && (val(2,"y")-30.).abs()<1e-9 && (val(2,"rotation")-110.).abs()<1e-9);assert_eq!(b[3],root["objects"][3]);
    let rotated=d.raw().clone();assert!(d.undo().unwrap());assert_eq!(d.raw(),&root);assert!(d.redo().unwrap());assert_eq!(d.raw(),&rotated);
    assert!(d.set("p",Field::X,13.).unwrap());let b=&d.raw()["objects"];assert!((b[2]["base"]["x"].as_f64().unwrap()-8.).abs()<1e-9);assert!(d.undo().unwrap());assert_eq!(d.raw(),&rotated);
 }
 #[test] fn rejects_bindings_cycles_and_invalid_descendant_without_partial_changes(){
    let original=serde_json::json!({"objects":[{"id":"a","parentId":null,"base":{"x":0,"y":0,"rotation":0},"baseBindings":{"x":"signal"}},{"id":"b","parentId":"a","base":{"x":1,"y":2}}]});
    let mut d=Draft::new(&original).unwrap();assert!(d.set("a",Field::X,3.).is_err());assert_eq!(d.raw(),&original);assert!(!d.undo().unwrap());
    let mut invalid=original.clone();invalid["objects"][0].as_object_mut().unwrap().remove("baseBindings");let mut d=Draft::new(&invalid).unwrap();assert!(d.set("a",Field::X,3.).is_err());assert_eq!(d.raw(),&invalid);
    invalid["objects"][1]["base"]["rotation"]=0.into();invalid["objects"][0]["parentId"]="b".into();let mut d=Draft::new(&invalid).unwrap();assert!(d.set("a",Field::Rotation,30.).is_err());assert_eq!(d.raw(),&invalid);
 }
 #[test] fn rejects_duplicate_or_missing_ids(){assert!(Draft::new(&serde_json::json!({"objects":[{"id":"a"},{"id":"a"}]})).is_err());assert!(Draft::new(&serde_json::json!({"objects":[{}]})).is_err());}
}
