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
#[derive(Clone)] struct Change {id:String,field:Field,before:Value,after:Value}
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
        let obj=self.root.get_mut("objects").and_then(Value::as_array_mut).and_then(|a|a.iter_mut().find(|o|o.get("id").and_then(Value::as_str)==Some(c.id.as_str()))).ok_or("missing object")?;
        let field=obj.get_mut("base").and_then(Value::as_object_mut).and_then(|b|b.get_mut(c.field.key())).ok_or("missing base field")?;
        let expected=if forward {&c.before}else{&c.after};if field!=expected{return Err("stale change");}
        *field=if forward {c.after.clone()}else{c.before.clone()};Ok(())
    }
    pub fn set(&mut self,id:&str,field:Field,value:f64)->Result<bool,&'static str>{
        if !value.is_finite() || value.abs()>1_000_000. {return Err("invalid value");}
        let before=object(&self.root,id).and_then(|o|o.get("base")).and_then(|b|b.get(field.key())).filter(|v|v.as_f64().is_some_and(f64::is_finite)).ok_or("missing base field")?.clone();
        if before.as_f64()==Some(value){return Ok(false);}
        let change=Change{id:id.to_owned(),field,before,after:Value::from(value)};self.write(&change,true)?;
        self.undo.push(change);if self.undo.len()>128{self.undo.remove(0);}self.redo.clear();Ok(true)
    }
    pub fn undo(&mut self)->Result<bool,&'static str>{let Some(c)=self.undo.last().cloned() else{return Ok(false);};self.write(&c,false)?;self.undo.pop();self.redo.push(c);Ok(true)}
    pub fn redo(&mut self)->Result<bool,&'static str>{let Some(c)=self.redo.last().cloned() else{return Ok(false);};self.write(&c,true)?;self.redo.pop();self.undo.push(c);Ok(true)}
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn base_properties_are_explicit_sanitized_and_read_only(){let p=serde_json::json!({"objects":[{"id":"a","name":"A\nB","kind":"sprite","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}]});let copy=p.clone();let summary=lines(&p,Some("a"));assert_eq!(summary[1],"Имя: AB");assert!(summary[3].contains("1.00"));assert!(summary[5].contains('—'));assert_eq!(p,copy);assert_eq!(lines(&p,Some("missing"))[1],"Нет выбранного объекта");}
 #[test] fn draft_undo_redo_isolated_and_rejects_invalid_input(){let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}],"unknown":[1,2]});let mut d=Draft::new(&p).unwrap();assert!(d.set("a",Field::X,4.).unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],4.);assert_eq!(p["objects"][0]["base"]["x"],1);assert!(d.set("a",Field::Y,f64::NAN).is_err());assert!(d.set("bad",Field::X,2.).is_err());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw()["unknown"],p["unknown"]);assert!(d.undo().unwrap());assert!(d.set("a",Field::Rotation,5.).unwrap());assert!(!d.redo().unwrap());assert!(!d.set("a",Field::Rotation,5.).unwrap());}
 #[test] fn rejects_duplicate_or_missing_ids(){assert!(Draft::new(&serde_json::json!({"objects":[{"id":"a"},{"id":"a"}]})).is_err());assert!(Draft::new(&serde_json::json!({"objects":[{}]})).is_err());}
}
