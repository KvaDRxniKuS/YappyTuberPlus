//! Read-only base properties and an isolated, in-memory edit experiment.
//! Neither API changes playback, the inspection, or the project file.
use serde_json::Value;

fn clean(s:&str)->String{s.chars().filter(|c|!c.is_control()).take(100).collect()}
fn number(o:&Value,key:&str)->String{o.get(key).and_then(Value::as_f64).filter(|n|n.is_finite()).map(|n|format!("{n:.2}")).unwrap_or_else(||"—".into())}
fn object<'a>(root:&'a Value,id:&str)->Option<&'a Value>{root.get("objects")?.as_array()?.iter().find(|o|o.get("id").and_then(Value::as_str)==Some(id))}
// The inspector displays a binding in preference to its numeric base, like
// ScalarField's `binding ?? value`. This is presentation only: a displayed
// source is not evidence of a supported runtime binding or a live input.
fn displayed_base(o:&Value,key:&str)->String {
    if let Some(bindings)=o.get("baseBindings").filter(|v|!v.is_null()) {
        let Some(map)=bindings.as_object() else{return "—".into()};
        if let Some(value)=map.get(key).filter(|v|!v.is_null()) {
            return value.as_str().filter(|s|s.len()<=256&&(source_name(s)||rig_core::instances::binding_expression_references(s).is_ok())).map(clean).filter(|s|!s.is_empty()).unwrap_or_else(||"—".into());
        }
    }
    o.get("base").and_then(|b|b.get(key)).and_then(Value::as_f64).filter(|n|n.is_finite()).map(|n|n.to_string()).filter(|s|s.len()<=100).unwrap_or_else(||"—".into())
}
/// Fixed-line, bounded, display-only summary. Bindings are shown when present;
/// other numbers are exact source base values, not animation output. Missing or
/// unsupported values are never invented.
pub fn lines(root:&Value,id:Option<&str>)->Vec<String>{
    let mut out=vec!["Свойства (база; только просмотр)".into()];
    let Some(o)=id.and_then(|id|object(root,id)) else{out.push("Нет выбранного объекта".into());return out;};
    let text=|v:&Value|v.as_str().map(clean).filter(|s|!s.is_empty()).unwrap_or_else(||"—".into());
    let base=&o["base"];let pivot=&o["pivot"];
    out.push(format!("Имя: {}",text(&o["name"])));
    out.push(format!("Тип: {}  ID: {}",text(&o["kind"]),text(&o["id"])));
    out.push(format!("X: {}  Y: {}",displayed_base(o,"x"),displayed_base(o,"y")));
    out.push(format!("Поворот: {}  размер: {} × {}",displayed_base(o,"rotation"),number(o,"width"),number(o,"height")));
    out.push(format!("Масштаб: {} / {}",displayed_base(o,"sizeX"),displayed_base(o,"sizeY")));
    out.push(format!("Наклон: {} / {}",displayed_base(o,"skewX"),displayed_base(o,"skewY")));
    out.push(format!("Пивот: {} / {}",number(pivot,"x"),number(pivot,"y")));
    out.push(format!("Непрозрачность: {}  видно: {}",displayed_base(o,"opacity"),number(base,"visible")));
    out.push(format!("Родитель: {}",text(&o["parentId"])));out
}

/// Exact, single-selection display snapshot in the inspector grid order. A
/// missing/non-finite value is None, never a fabricated zero. Invalid binding
/// maps or duplicate IDs fail the whole snapshot rather than presenting a
/// potentially editable value for an ambiguous object. This is read-only.
pub fn inspector_base_snapshot(root:&Value,id:&str)->Result<[Option<String>;9],&'static str>{
    let objects=root.get("objects").and_then(Value::as_array).ok_or("invalid project objects")?;
    let mut found=objects.iter().filter(|o|o.get("id").and_then(Value::as_str)==Some(id));
    let obj=found.next().ok_or("missing selected object")?;if found.next().is_some(){return Err("ambiguous selected object");}
    let bindings=canonical_bindings(obj.get("baseBindings"))?;
    let keys=["x","y","rotation","sizeX","sizeY","layer","skewX","skewY","opacity"];
    Ok(std::array::from_fn(|i|{
        let text=if let Some(value)=bindings.get(keys[i]) {value.as_str().map(str::to_owned)}
        else {obj.get("base").and_then(|base|base.get(keys[i])).and_then(Value::as_f64).filter(|n|n.is_finite()).map(|n|n.to_string())};
        text.filter(|s|s.len()<=256 && !s.chars().any(|c|matches!(c,'\0'|'\r'|'\n')))
    }))
}

/// Deliberately small allowlist: this isolated model is not wired to the UI,
/// animation or saving. Unknown project data is preserved verbatim in memory.
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Field {X,Y,Rotation,SizeX,SizeY,SkewX,SkewY,Opacity,Layer}
impl Field {pub(crate) fn key(self)->&'static str {match self {Self::X=>"x",Self::Y=>"y",Self::Rotation=>"rotation",Self::SizeX=>"sizeX",Self::SizeY=>"sizeY",Self::SkewX=>"skewX",Self::SkewY=>"skewY",Self::Opacity=>"opacity",Self::Layer=>"layer"}}}
/// Bindable inspector fields from BASE_BINDABLE_FIELDS in the original.
#[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum BindingField {X,Y,Rotation,SizeX,SizeY,SkewX,SkewY,Opacity,Layer}
impl BindingField {
    pub(crate) fn key(self)->&'static str{match self{Self::X=>"x",Self::Y=>"y",Self::Rotation=>"rotation",Self::SizeX=>"sizeX",Self::SizeY=>"sizeY",Self::SkewX=>"skewX",Self::SkewY=>"skewY",Self::Opacity=>"opacity",Self::Layer=>"layer"}}
    fn multiplicative(self)->bool{matches!(self,Self::SizeX|Self::SizeY|Self::Opacity)}
}
impl From<BindingField> for Field {
    fn from(field:BindingField)->Self{match field{BindingField::X=>Self::X,BindingField::Y=>Self::Y,BindingField::Rotation=>Self::Rotation,BindingField::SizeX=>Self::SizeX,BindingField::SizeY=>Self::SizeY,BindingField::SkewX=>Self::SkewX,BindingField::SkewY=>Self::SkewY,BindingField::Opacity=>Self::Opacity,BindingField::Layer=>Self::Layer}}
}
/// Bounded scalar parsing for a future native inspector. JavaScript whitespace
/// is accepted at the edges; nondecimal integers are accepted only up to 2^53
/// so their conversion is exact. No JavaScript expressions are evaluated.
#[derive(Debug,PartialEq)] pub enum InspectorScalar<'a>{Number(f64),Source(&'a str)}
pub fn parse_inspector_text(text:&str)->Result<InspectorScalar<'_>,&'static str>{
    if text.len()>256{return Err("unsupported scalar text");}
    let text=text.trim_matches(crate::parameter_search::js_space);if text.is_empty(){return Err("empty scalar text");}
    if !text.is_ascii(){return Err("unsupported scalar text");}
    let normalized=text.replacen(',',".",1);
    let radix=match normalized.as_bytes().get(..2){Some(b"0x"|b"0X")=>Some(16),Some(b"0o"|b"0O")=>Some(8),Some(b"0b"|b"0B")=>Some(2),_=>None};
    if let Some(radix)=radix {
        let digits=&normalized[2..];if digits.is_empty() || !digits.bytes().all(|b|(b as char).to_digit(radix).is_some()){return Err("invalid scalar text");}
        let value=u64::from_str_radix(digits,radix).map_err(|_|"invalid scalar text")?;
        if value>(1u64<<53){return Err("nondecimal scalar exceeds exact range");}
        return Ok(InspectorScalar::Number(value as f64));
    }
    if normalized.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'+'|b'-'|b'.'|b'e'|b'E')) {
        if let Ok(value)=normalized.parse::<f64>() {if value.is_finite(){return Ok(InspectorScalar::Number(value));}}
    }
    if source_name(text){Ok(InspectorScalar::Source(text))}else{Err("invalid scalar text")}
}
// Mirrors the source-name branch of scalarValue. Numeric strings are not
// sources; noncanonical existing data is rejected rather than discarded.
fn source_name(source:&str)->bool {
    !source.is_empty() && source.split('.').all(|part|{let mut c=part.bytes();c.next().is_some_and(|v|v.is_ascii_alphabetic()||v==b'_') && c.all(|v|v.is_ascii_alphanumeric()||v==b'_')})
}
pub(crate) fn canonical_bindings(value:Option<&Value>)->Result<serde_json::Map<String,Value>,&'static str>{
    let Some(value)=value.filter(|v|!v.is_null()) else{return Ok(Default::default());};
    let map=value.as_object().ok_or("invalid base bindings")?;
    for (key,v) in map {
        if !["x","y","rotation","sizeX","sizeY","skewX","skewY","opacity","layer"].contains(&key.as_str()){return Err("unsupported base binding");}
        let source=v.as_str().ok_or("invalid base binding")?;if !source_name(source)&&rig_core::instances::binding_expression_references(source).is_err(){return Err("unsupported base binding");}
    }
    Ok(map.clone())
}
#[derive(Clone)] struct Mutation {id:String,before:Value,after:Value,before_bindings:Option<Value>,after_bindings:Option<Value>,before_script:Option<Value>,after_script:Option<Value>}
// Equivalent to preset.ts::setScriptValue for the layer assignment. Numeric
// formatting may differ from JavaScript for very small values, but is parsed
// as the same finite value by the rig; no source expression is evaluated.
fn set_layer_script(script:&str,value:f64)->String{
    let value=if value==0. {"0".to_owned()}else{value.to_string()};let mut found=false;
    let mut lines:Vec<String>=script.split('\n').map(|line|{
        let rest=line.trim_start();let end=rest.bytes().take_while(|c|c.is_ascii_alphanumeric()||*c==b'_').count();
        if &rest[..end]=="layer" && rest[end..].trim_start().starts_with('='){found=true;format!("layer = {value}")}else{line.to_owned()}
    }).collect();
    if !found{lines.push(format!("layer = {value}"));}lines.join("\n")
}
// `coalesce_at` is present only for numeric inspector edits. Ordinary draft
// calls remain independent steps; time is supplied explicitly by the host.
#[derive(Clone)] struct Change {objects:Vec<Mutation>,coalesce_at:Option<u64>}
const HISTORY_LIMIT:usize=100;
// WebView uses a 64 MiB retained-data estimate and retains at least one
// step. Native stores cloned mutations, not shared JS snapshots, so this is a
// conservative estimate of our own history allocations, not a byte-for-byte
// reproduction of retainedDataBytes or a bound on total process memory.
const HISTORY_BYTE_LIMIT:usize=64*1024*1024;
fn value_heap_size(root:&Value)->usize{
    let mut pending=vec![root];let mut total=0usize;
    while let Some(value)=pending.pop(){match value {
        Value::String(s)=>total=total.saturating_add(s.capacity()),
        Value::Array(items)=>{total=total.saturating_add(items.capacity().saturating_mul(std::mem::size_of::<Value>()));pending.extend(items);},
        Value::Object(items)=>{for (key,value) in items {total=total.saturating_add(key.capacity()).saturating_add(128);pending.push(value);}},
        _=>{},
    }}total
}
fn change_size(change:&Change)->usize{
    let mut total=std::mem::size_of::<Change>().saturating_add(change.objects.capacity().saturating_mul(std::mem::size_of::<Mutation>()));
    for m in &change.objects {
        total=total.saturating_add(m.id.capacity()).saturating_add(value_heap_size(&m.before)).saturating_add(value_heap_size(&m.after));
        for value in [&m.before_bindings,&m.after_bindings,&m.before_script,&m.after_script].into_iter().flatten(){total=total.saturating_add(value_heap_size(value));}
    }total
}
fn compose_changes(mut before:Change,after:Change)->Result<Change,&'static str>{
    for next in after.objects {
        if let Some(prev)=before.objects.iter_mut().find(|m|m.id==next.id){
            if prev.after!=next.before||prev.after_bindings!=next.before_bindings||prev.after_script!=next.before_script{return Err("cannot coalesce divergent history");}
            prev.after=next.after;prev.after_bindings=next.after_bindings;prev.after_script=next.after_script;
        }else{before.objects.push(next);}
    }
    Ok(before)
}
#[derive(Clone)] pub struct Draft {root:Value,undo:Vec<Change>,redo:Vec<Change>,history_token:std::rc::Rc<()>}
/// Identity of a draft history, including its undo/redo stacks. Equal JSON is
/// not enough: undo followed by redo can restore bytes but change the history.
pub struct DraftCheckpoint {token:std::rc::Rc<()>}
impl DraftCheckpoint {pub fn is_current(&self,draft:&Draft)->bool{std::rc::Rc::ptr_eq(&self.token,&draft.history_token)}}
impl Draft {
    pub fn new(root:&Value)->Result<Self,&'static str>{
        let objects=root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let mut ids=std::collections::HashSet::new();
        for o in objects {let id=o.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or("invalid id")?;if !ids.insert(id){return Err("duplicate id");}}
        Ok(Self{root:root.clone(),undo:Vec::new(),redo:Vec::new(),history_token:std::rc::Rc::new(())})
    }
    pub fn raw(&self)->&Value {&self.root}
    pub fn checkpoint(&self)->DraftCheckpoint{DraftCheckpoint{token:self.history_token.clone()}}
    /// Number of reversible operations in this isolated draft. This does not
    /// imply parity with WebView history limits, coalescing, or selection.
    pub fn history_depths(&self)->(usize,usize){(self.undo.len(),self.redo.len())}
    fn invalidate_checkpoint(&mut self){self.history_token=std::rc::Rc::new(());}
    fn trim_history(&mut self,byte_limit:usize){
        while self.undo.len()>HISTORY_LIMIT {self.undo.remove(0);}
        let mut bytes=self.undo.iter().chain(&self.redo).fold(0usize,|n,c|n.saturating_add(change_size(c)));
        while self.undo.len()+self.redo.len()>1 && bytes>byte_limit {
            let discarded=if !self.undo.is_empty(){self.undo.remove(0)}else{self.redo.remove(0)};
            bytes=bytes.saturating_sub(change_size(&discarded));
        }
    }
    fn write(&mut self,c:&Change,forward:bool)->Result<(),&'static str>{
        // Validate every original base before writing any of them.
        let objects=self.root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let by_id:std::collections::HashMap<&str,usize>=objects.iter().enumerate().filter_map(|(i,o)|Some((o.get("id")?.as_str()?,i))).collect();
        let mut indices=Vec::with_capacity(c.objects.len());
        for m in &c.objects {let index=*by_id.get(m.id.as_str()).ok_or("missing object")?;let expected=if forward {&m.before}else{&m.after};
            if objects[index].get("base")!=Some(expected) || objects[index].get("baseBindings")!=if forward {m.before_bindings.as_ref()}else{m.after_bindings.as_ref()} {return Err("stale change");}
            if objects[index].get("script")!=if forward {m.before_script.as_ref()}else{m.after_script.as_ref()} {return Err("stale change");}indices.push(index);}
        let objects=self.root.get_mut("objects").and_then(Value::as_array_mut).ok_or("missing objects")?;
        for (m,i) in c.objects.iter().zip(indices){let obj=objects[i].as_object_mut().ok_or("invalid object")?;obj.insert("base".into(),if forward {m.after.clone()}else{m.before.clone()});
            let bindings=if forward {&m.after_bindings}else{&m.before_bindings};if let Some(v)=bindings {obj.insert("baseBindings".into(),v.clone());}else{obj.remove("baseBindings");}
            let script=if forward {&m.after_script}else{&m.before_script};if let Some(v)=script {obj.insert("script".into(),v.clone());}else{obj.remove("script");}}
        Ok(())
    }
    /// Routes a confirmed scalar field edit into the isolated draft only.
    /// Staging may reject additional unsupported scenes/sources. This does not
    /// modify a live scene, history in the host, GPU resources or a project file.
    pub fn set_inspector_text(&mut self,id:&str,field:BindingField,text:&str)->Result<bool,&'static str>{
        match parse_inspector_text(text).or_else(|_|{let value=text.trim_matches(crate::parameter_search::js_space);rig_core::instances::binding_expression_references(value).map(|_|InspectorScalar::Source(value))})? {
            InspectorScalar::Number(value)=>self.set(id,field.into(),value),
            InspectorScalar::Source(source)=>self.set_binding(id,field,source),
        }
    }
    /// Inspector-only coalescing corresponding to updateSelectedBases'
    /// `multi-base` key. A numeric non-layer edit within 700 ms of the last
    /// such history step is one undo step, even across fields/objects. Bindings
    /// and layer are separate steps. Clock is monotonic host time in millis.
    /// No-op edits do not record a step (a deliberate remaining difference).
    /// Returns (changed, coalesced). Work happens on a clone so any failure
    /// leaves the draft, history, and checkpoint intact.
    pub fn set_inspector_text_at(&mut self,id:&str,field:BindingField,text:&str,now_ms:u64)->Result<(bool,bool),&'static str>{
        self.set_inspector_text_at_policy(id,field,text,now_ms,true)
    }
    /// Fallback when the narrower runtime bridge cannot undo a merged step.
    pub(crate) fn set_inspector_text_at_unmerged(&mut self,id:&str,field:BindingField,text:&str,now_ms:u64)->Result<(bool,bool),&'static str>{
        self.set_inspector_text_at_policy(id,field,text,now_ms,false)
    }
    fn set_inspector_text_at_policy(&mut self,id:&str,field:BindingField,text:&str,now_ms:u64,allow_merge:bool)->Result<(bool,bool),&'static str>{
        let numeric=matches!(parse_inspector_text(text),Ok(InspectorScalar::Number(_)));
        let eligible=numeric && field!=BindingField::Layer;
        let coalesce=allow_merge && eligible && self.undo.last().and_then(|c|c.coalesce_at).is_some_and(|last|now_ms>=last && now_ms-last<700);
        let prior=self.undo.clone();let mut next=self.clone();
        if !next.set_inspector_text(id,field,text)?{return Ok((false,false));}
        if coalesce {
            let latest=next.undo.pop().ok_or("missing edit history")?;
            let mut history=prior;let previous=history.pop().ok_or("missing coalesce history")?;
            let mut combined=compose_changes(previous,latest)?;combined.coalesce_at=Some(now_ms);history.push(combined);next.undo=history;
        }else if eligible {next.undo.last_mut().ok_or("missing edit history")?.coalesce_at=Some(now_ms);}
        next.trim_history(HISTORY_BYTE_LIMIT);*self=next;Ok((true,coalesce))
    }
    /// Numeric single-object inspector edit, with original propagateBase for
    /// translation, rotation and scale. Canonical base binding names are
    /// cleared on numeric commits, as in setBaseBinding; unsupported binding
    /// forms are rejected rather than silently normalized or dropped.
    pub fn set(&mut self,id:&str,field:Field,value:f64)->Result<bool,&'static str>{
        if !value.is_finite() {return Err("invalid value");}
        // ScalarField clamps numeric opacity before setBaseBinding.
        let value=if field==Field::Opacity {value.clamp(0.,1.)} else {value};
        if value.abs()>1_000_000. {return Err("invalid value");}
        let objects=self.root.get("objects").and_then(Value::as_array).ok_or("missing objects")?;
        let target=object(&self.root,id).ok_or("missing object")?;
        let before_bindings=target.get("baseBindings").cloned();
        let mut after_bindings=before_bindings.clone();
        if before_bindings.is_some(){
            let mut map=canonical_bindings(before_bindings.as_ref())?;
            // A project may explicitly store {} or null. Removing a field
            // that was never bound must not change that representation: the
            // runtime history bridge requires an exact reversible transition.
            if map.remove(field.key()).is_some(){after_bindings=if map.is_empty(){None}else{Some(Value::Object(map))};}
        }
        let base=target.get("base").and_then(Value::as_object).ok_or("missing base")?;
        let get=|o:&serde_json::Map<String,Value>,key:&str|o.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid base");
        let old=get(base,field.key())?;let before_script=target.get("script").cloned();let mut after_script=before_script.clone();
        if field==Field::Layer {let script=before_script.as_ref().and_then(Value::as_str).ok_or("missing script")?;after_script=Some(Value::String(set_layer_script(script,value)));}
        if old==value && before_bindings==after_bindings && before_script==after_script{return Ok(false);}
        let (origin_x,origin_y)=(get(base,"x")?,get(base,"y")?);let delta=value-old;
        if !delta.is_finite(){return Err("invalid delta");}
        let mut children:std::collections::HashMap<&str,Vec<usize>>=std::collections::HashMap::new();
        for (i,o) in objects.iter().enumerate(){if let Some(parent)=o.get("parentId").and_then(Value::as_str){children.entry(parent).or_default().push(i);}}
        let mut stack=children.get(id).cloned().unwrap_or_default();let mut seen=std::collections::HashSet::from([id]);let mut descendants=Vec::new();
        while let Some(i)=stack.pop(){let child_id=objects[i]["id"].as_str().ok_or("invalid id")?;if !seen.insert(child_id){return Err("cyclic hierarchy");}descendants.push(i);if let Some(next)=children.get(child_id){stack.extend(next);}}
        let mut after=Value::Object(base.clone());after[field.key()]=Value::from(value);
        let mut changes=vec![Mutation{id:id.to_owned(),before:Value::Object(base.clone()),after,before_bindings,after_bindings,before_script,after_script}];
        let angle=if field==Field::Rotation {delta.to_radians()}else{0.};let (sin,cos)=angle.sin_cos();
        let ratio=if matches!(field,Field::SizeX|Field::SizeY) && old!=0. {value/old}else{1.};if !ratio.is_finite(){return Err("invalid scale ratio");}
        let (sx,sy)=(if field==Field::SizeX {ratio}else{1.},if field==Field::SizeY {ratio}else{1.});
        for i in descendants {
            // Skew and opacity are inspector properties but are not part of
            // structure.ts::propagateBase's descendant transform.
            if matches!(field,Field::SkewX|Field::SkewY|Field::Opacity|Field::Layer){continue;}
            if delta==0. || (matches!(field,Field::SizeX|Field::SizeY) && ratio==1.){continue;}
            let obj=&objects[i];let before=obj.get("base").and_then(Value::as_object).ok_or("missing descendant base")?;
            let (x,y,r)=(get(before,"x")?,get(before,"y")?,get(before,"rotation")?);
            let (dx,dy)=((x-origin_x)*sx,(y-origin_y)*sy);let (shift_x,shift_y)=(if field==Field::X {delta}else{0.},if field==Field::Y {delta}else{0.});
            let (nx,ny,nr)=(origin_x+dx*cos-dy*sin+shift_x,origin_y+dx*sin+dy*cos+shift_y,r+angle.to_degrees());
            if [nx,ny,nr].iter().any(|v|!v.is_finite()||v.abs()>1_000_000.){return Err("invalid propagated value");}
            let mut after=Value::Object(before.clone());after["x"]=nx.into();after["y"]=ny.into();after["rotation"]=nr.into();
            if sx!=1. {let size=get(before,"sizeX")?*sx;if !size.is_finite()||size.abs()>1_000_000.{return Err("invalid propagated scale");}after["sizeX"]=size.into();}
            if sy!=1. {let size=get(before,"sizeY")?*sy;if !size.is_finite()||size.abs()>1_000_000.{return Err("invalid propagated scale");}after["sizeY"]=size.into();}
            let bindings=obj.get("baseBindings").cloned();changes.push(Mutation{id:obj["id"].as_str().ok_or("invalid id")?.to_owned(),before:Value::Object(before.clone()),after,before_bindings:bindings.clone(),after_bindings:bindings,before_script:obj.get("script").cloned(),after_script:obj.get("script").cloned()});
        }
        let change=Change{objects:changes,coalesce_at:None};self.write(&change,true)?;
        self.undo.push(change);self.redo.clear();self.trim_history(HISTORY_BYTE_LIMIT);self.invalidate_checkpoint();Ok(true)
    }
    /// Set a source name as in Inspector/baseValue + setBaseBinding. This is
    /// draft-only: live binding compilation and playback publication are not
    /// implemented. Unsupported existing data is preserved by rejecting it.
    pub fn set_binding(&mut self,id:&str,field:BindingField,source:&str)->Result<bool,&'static str>{
        let source=source.trim();if !source_name(source){rig_core::instances::binding_expression_references(source).map_err(|_|"invalid binding source")?;}
        let target=object(&self.root,id).ok_or("missing object")?;
        let base=target.get("base").and_then(Value::as_object).ok_or("missing base")?;
        let value=base.get(field.key()).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid base")?;
        let before_bindings=target.get("baseBindings").cloned();let mut bindings=canonical_bindings(before_bindings.as_ref())?;
        bindings.insert(field.key().into(),Value::String(source.into()));let after_bindings=Some(Value::Object(bindings));
        let before=Value::Object(base.clone());let mut after=before.clone();
        if field.multiplicative() && value==0. {after[field.key()]=Value::from(1.);}
        if before==after && before_bindings==after_bindings{return Ok(false);}
        // Zero scale -> 1 uses propagateBase's zero-divisor rule (ratio 1),
        // so even group descendants remain unchanged for this operation.
        let script=target.get("script").cloned();
        let change=Change{objects:vec![Mutation{id:id.to_owned(),before,after,before_bindings,after_bindings,before_script:script.clone(),after_script:script}],coalesce_at:None};
        self.write(&change,true)?;self.undo.push(change);self.redo.clear();self.trim_history(HISTORY_BYTE_LIMIT);self.invalidate_checkpoint();Ok(true)
    }
    pub fn undo(&mut self)->Result<bool,&'static str>{let Some(c)=self.undo.last().cloned() else{return Ok(false);};self.write(&c,false)?;self.undo.pop();let mut c=c;c.coalesce_at=None;self.redo.push(c);self.trim_history(HISTORY_BYTE_LIMIT);self.invalidate_checkpoint();Ok(true)}
    pub fn redo(&mut self)->Result<bool,&'static str>{let Some(c)=self.redo.last().cloned() else{return Ok(false);};self.write(&c,true)?;self.redo.pop();let mut c=c;c.coalesce_at=None;self.undo.push(c);self.trim_history(HISTORY_BYTE_LIMIT);self.invalidate_checkpoint();Ok(true)}
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn read_only_summary_shows_bindings_before_bases_without_rounding(){
    let p=serde_json::json!({"objects":[{"id":"a","name":"A","kind":"sprite","base":{"x":1.23456789012345,"y":2,"rotation":3,"sizeX":1,"sizeY":1,"opacity":1},"baseBindings":{"y":"mouse.y","rotation":"twitch.cheer","sizeX":"mouse.x"}}]});
    let copy=p.clone();let summary=lines(&p,Some("a"));assert_eq!(summary[3],"X: 1.23456789012345  Y: mouse.y");assert!(summary[4].contains("twitch.cheer"));assert!(summary[5].contains("mouse.x"));assert_eq!(p,copy);
    let mut malformed=p.clone();malformed["objects"][0]["baseBindings"]["y"]=serde_json::json!("not valid\n");assert!(lines(&malformed,Some("a"))[3].contains("Y: —"));
 }
 #[test] fn legacy_nested_source_remains_visible_even_when_live_staging_cannot_resolve_it(){
    let raw=serde_json::json!({"objects":[{"id":"a","name":"A","kind":"sprite","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"layer":0},"baseBindings":{"x":"physics.tail.tip"},"script":""}]});
    assert_eq!(inspector_base_snapshot(&raw,"a").unwrap()[0].as_deref(),Some("physics.tail.tip"));assert!(lines(&raw,Some("a"))[3].contains("physics.tail.tip"));let mut draft=Draft::new(&raw).unwrap();assert!(draft.set_binding("a",BindingField::Y,"mouse.x*200").unwrap());assert_eq!(draft.raw()["objects"][0]["baseBindings"]["x"],"physics.tail.tip");assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&raw);
 }
 #[test] fn base_properties_are_explicit_sanitized_and_read_only(){let p=serde_json::json!({"objects":[{"id":"a","name":"A\nB","kind":"sprite","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}]});let copy=p.clone();let summary=lines(&p,Some("a"));assert_eq!(summary[1],"Имя: AB");assert!(summary[3].contains("1"));assert!(summary[5].contains('—'));assert_eq!(p,copy);assert_eq!(lines(&p,Some("missing"))[1],"Нет выбранного объекта");}
 #[test] fn draft_undo_redo_isolated_and_rejects_invalid_input(){let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":3},"future":{"x":99}}],"unknown":[1,2]});let mut d=Draft::new(&p).unwrap();assert!(d.set("a",Field::X,4.).unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],4.);assert_eq!(p["objects"][0]["base"]["x"],1);assert!(d.set("a",Field::Y,f64::NAN).is_err());assert!(d.set("bad",Field::X,2.).is_err());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw()["unknown"],p["unknown"]);assert!(d.undo().unwrap());assert!(d.set("a",Field::Rotation,5.).unwrap());assert!(!d.redo().unwrap());assert!(!d.set("a",Field::Rotation,5.).unwrap());}
 #[test] fn descendant_transforms_match_webview_propagate_base_reference(){
    let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/inspector_propagation_reference.json")).unwrap();
    for case in cases {
        let field=match case["field"].as_str().unwrap(){"x"=>Field::X,"y"=>Field::Y,"rotation"=>Field::Rotation,"sizeX"=>Field::SizeX,"sizeY"=>Field::SizeY,_=>panic!("unsupported fixture")};
        let original=serde_json::json!({"objects":case["objects"],"future":"retained"});let mut draft=Draft::new(&original).unwrap();
        assert!(draft.set("group",field,case["value"].as_f64().unwrap()).unwrap());
        for (actual,expected) in draft.raw()["objects"].as_array().unwrap().iter().zip(case["expected"].as_array().unwrap()) {
            assert_eq!(actual["id"],expected["id"]);assert_eq!(actual["parentId"],expected["parentId"]);
            for key in ["x","y","rotation","sizeX","sizeY","skewX","skewY","opacity","visible","layer"] {
                let a=actual["base"][key].as_f64().unwrap();let b=expected["base"][key].as_f64().unwrap();
                assert!((a-b).abs()<1e-10,"{} {} {}: {a} != {b}",case["field"],actual["id"],key);
            }
        }
        assert_eq!(draft.raw()["future"],"retained");let edited=draft.raw().clone();assert!(draft.undo().unwrap());assert_eq!(draft.raw(),&original);assert!(draft.redo().unwrap());assert_eq!(draft.raw(),&edited);
    }
 }
 #[test] fn history_budget_evicts_oldest_and_keeps_one_step(){
    let root=serde_json::json!({"objects":[{"id":"a","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"extra":"some retained data"},"script":""}]});let mut d=Draft::new(&root).unwrap();
    d.set("a",Field::X,1.).unwrap();d.set("a",Field::X,2.).unwrap();d.set("a",Field::Y,3.).unwrap();assert_eq!(d.history_depths(),(3,0));d.trim_history(0);assert_eq!(d.history_depths(),(1,0));assert!(d.undo().unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],2.);assert_eq!(d.raw()["objects"][0]["base"]["y"],0);assert!(!d.undo().unwrap());
    let mut d=Draft::new(&root).unwrap();d.set("a",Field::X,1.).unwrap();d.set("a",Field::X,2.).unwrap();d.set("a",Field::Y,3.).unwrap();d.undo().unwrap();d.undo().unwrap();assert_eq!(d.history_depths(),(1,2));d.trim_history(0);assert_eq!(d.history_depths(),(0,1));assert!(d.redo().unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],2.);assert!(!d.redo().unwrap());
 }
 #[test] fn timed_numeric_inspector_history_coalesces_like_multi_base(){
    let base=serde_json::json!({"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"layer":0});
    let original=serde_json::json!({"objects":[{"id":"a","base":base,"script":"layer = 0"},{"id":"b","base":base,"script":"layer = 0"}]});let mut d=Draft::new(&original).unwrap();
    assert_eq!(d.set_inspector_text_at("a",BindingField::X,"1",100).unwrap(),(true,false));assert_eq!(d.set_inspector_text_at("b",BindingField::Y,"2",799).unwrap(),(true,true));assert_eq!(d.set_inspector_text_at("a",BindingField::Rotation,"30",1498).unwrap(),(true,true));assert_eq!(d.history_depths(),(1,0));let edited=d.raw().clone();
    assert!(d.undo().unwrap());assert_eq!(d.raw(),&original);assert!(d.redo().unwrap());assert_eq!(d.raw(),&edited);
    // WebView redo adds a step without a coalescing key.
    assert_eq!(d.set_inspector_text_at("a",BindingField::X,"3",1500).unwrap(),(true,false));assert_eq!(d.set_inspector_text_at("a",BindingField::Y,"4",2200).unwrap(),(true,false));
    // Binding/layer have no coalescing key; failed/no-op calls do not mutate.
    assert_eq!(d.set_inspector_text_at("a",BindingField::X,"mouse.x",2201).unwrap(),(true,false));assert_eq!(d.set_inspector_text_at("a",BindingField::Layer,"2",2202).unwrap(),(true,false));let checkpoint=d.checkpoint();let snapshot=d.raw().clone();assert!(d.set_inspector_text_at("a",BindingField::X,"not valid!",2203).is_err());assert!(checkpoint.is_current(&d));assert_eq!(d.raw(),&snapshot);
    assert_eq!(d.set_inspector_text_at("b",BindingField::X,"9",2203).unwrap(),(true,false));assert_eq!(d.set_inspector_text_at("b",BindingField::X,"9",2204).unwrap(),(false,false));assert_eq!(d.set_inspector_text_at("b",BindingField::Y,"8",2205).unwrap(),(true,true));assert!(d.undo().unwrap());assert_eq!(d.raw(),&snapshot);
 }
 #[test] fn coalesced_history_preserves_descendant_and_binding_changes(){
    let base=serde_json::json!({"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"layer":0});
    let original=serde_json::json!({"objects":[{"id":"p","base":base,"script":""},{"id":"c","parentId":"p","base":base,"script":"","baseBindings":{"x":"mouse.x"}}]});let mut d=Draft::new(&original).unwrap();
    assert_eq!(d.set_inspector_text_at("p",BindingField::X,"2",1).unwrap(),(true,false));assert_eq!(d.set_inspector_text_at("c",BindingField::X,"3",2).unwrap(),(true,true));assert_eq!(d.history_depths(),(1,0));let edited=d.raw().clone();assert!(d.undo().unwrap());assert_eq!(d.raw(),&original);assert!(d.redo().unwrap());assert_eq!(d.raw(),&edited);
 }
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
    let original=serde_json::json!({"objects":[{"id":"a","parentId":null,"base":{"x":0,"y":0,"rotation":0},"baseBindings":{"x":"not valid!"}},{"id":"b","parentId":"a","base":{"x":1,"y":2}}]});
    let mut d=Draft::new(&original).unwrap();assert!(d.set("a",Field::X,3.).is_err());assert_eq!(d.raw(),&original);assert!(!d.undo().unwrap());
    let mut invalid=original.clone();invalid["objects"][0].as_object_mut().unwrap().remove("baseBindings");let mut d=Draft::new(&invalid).unwrap();assert!(d.set("a",Field::X,3.).is_err());assert_eq!(d.raw(),&invalid);
    invalid["objects"][1]["base"]["rotation"]=0.into();invalid["objects"][0]["parentId"]="b".into();let mut d=Draft::new(&invalid).unwrap();assert!(d.set("a",Field::Rotation,30.).is_err());assert_eq!(d.raw(),&invalid);
 }
 #[test] fn scale_matches_parent_pivot_and_zero_scale_rule(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":10,"y":20,"rotation":0,"sizeX":2,"sizeY":1}},
      {"id":"b","parentId":"a","base":{"x":14,"y":30,"rotation":15,"sizeX":3,"sizeY":4},"baseBindings":{"x":"foo.bar"}}]});
    let mut d=Draft::new(&p).unwrap();assert!(d.set("a",Field::SizeX,-4.).unwrap());let b=&d.raw()["objects"][1];
    assert_eq!(b["base"]["x"],2.);assert_eq!(b["base"]["y"],30.);assert_eq!(b["base"]["sizeX"],-6.);assert_eq!(b["baseBindings"]["x"],"foo.bar");assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);
    assert!(d.set("a",Field::SizeX,0.).unwrap());let before=d.raw()["objects"][1].clone();assert!(d.set("a",Field::SizeX,5.).unwrap());assert_eq!(d.raw()["objects"][1],before);
 }
 #[test] fn source_binding_matches_inspector_and_is_undoable_without_mutating_children(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0,"sizeX":0,"sizeY":2,"opacity":0,"skewX":0,"skewY":0,"layer":1},"baseBindings":{"rotation":"mouse.x"}},
      {"id":"b","parentId":"a","base":{"x":3,"y":4,"rotation":0,"sizeX":2,"sizeY":3},"baseBindings":{"x":"mouse.y"}}]});
    let mut d=Draft::new(&p).unwrap();assert!(d.set_binding("a",BindingField::SizeX,"  mic.level  ").unwrap());
    assert_eq!(d.raw()["objects"][0]["base"]["sizeX"],1.);assert_eq!(d.raw()["objects"][0]["baseBindings"]["sizeX"],"mic.level");
    assert_eq!(d.raw()["objects"][0]["baseBindings"]["rotation"],"mouse.x");assert_eq!(d.raw()["objects"][1],p["objects"][1]);
    assert!(!d.set_binding("a",BindingField::SizeX,"mic.level").unwrap());let snapshot=d.raw().clone();
    for invalid in ["", "foo..bar", "мышь.x"] {assert!(d.set_binding("a",BindingField::X,invalid).is_err());assert_eq!(d.raw(),&snapshot);}
    assert!(d.set_binding("a",BindingField::Opacity,"auto.alpha").unwrap());assert_eq!(d.raw()["objects"][0]["base"]["opacity"],1.);
    assert!(d.undo().unwrap());assert_eq!(d.raw(),&snapshot);assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw(),&snapshot);
    assert!(d.set("a",Field::SizeX,2.).unwrap());assert!(d.raw()["objects"][0]["baseBindings"].get("sizeX").is_none());assert!(d.undo().unwrap());assert_eq!(d.raw(),&snapshot);
 }
 #[test] fn inspector_text_matches_bounded_webview_reference_and_draft_history(){
    let cases:Vec<Value>=serde_json::from_str(include_str!("../tests/fixtures/scalar_value_reference.json")).unwrap();
    for case in cases {let text=case["text"].as_str().unwrap();let result=parse_inspector_text(text);match &case["result"] {
        Value::Null=>assert!(result.is_err(),"{text:?}: {result:?}"),
        Value::String(expected)=>assert_eq!(result.unwrap(),InspectorScalar::Source(expected),"{text:?}"),
        Value::Number(expected)=>assert_eq!(result.unwrap(),InspectorScalar::Number(expected.as_f64().unwrap()),"{text:?}"),_=>panic!("invalid reference")
    }}
    // These are intentionally outside the supported subset, not parity claims.
    for text in ["0x20000000000001","0x","0b2","\u{0085}1\u{0085}"]{assert!(parse_inspector_text(text).is_err(),"{text:?}");}
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"opacity":0.5},"script":""}]});let mut d=Draft::new(&p).unwrap();
    assert!(d.set_inspector_text("a",BindingField::X," 2,5 ").unwrap());assert_eq!(d.raw()["objects"][0]["base"]["x"],2.5);
    assert!(d.set_inspector_text("a",BindingField::Opacity,"2").unwrap());assert_eq!(d.raw()["objects"][0]["base"]["opacity"],1.);
    assert!(d.set_inspector_text("a",BindingField::Y," mouse.y ").unwrap());assert_eq!(d.raw()["objects"][0]["baseBindings"]["y"],"mouse.y");
    let snapshot=d.raw().clone();let checkpoint=d.checkpoint();for bad in ["", "0xzz", "mouse.x +"]{assert!(d.set_inspector_text("a",BindingField::Y,bad).is_err());assert_eq!(d.raw(),&snapshot);assert!(checkpoint.is_current(&d));}
    assert!(d.undo().unwrap());assert!(d.raw()["objects"][0].get("baseBindings").is_none());assert!(d.redo().unwrap());assert_eq!(d.raw(),&snapshot);
 }
 #[test] fn numeric_skew_and_opacity_match_inspector_clamping_and_do_not_move_children(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":0.5},"baseBindings":{"opacity":"mic.level","skewX":"mouse.x"}},
      {"id":"b","parentId":"a","base":{"x":3,"y":4,"rotation":5,"sizeX":2,"sizeY":3}}]});let mut d=Draft::new(&p).unwrap();
    assert!(d.set("a",Field::Opacity,5.).unwrap());assert_eq!(d.raw()["objects"][0]["base"]["opacity"],1.);assert!(d.raw()["objects"][0]["baseBindings"].get("opacity").is_none());assert_eq!(d.raw()["objects"][1],p["objects"][1]);
    assert!(!d.set("a",Field::Opacity,2.).unwrap());assert!(d.set("a",Field::SkewX,-12.).unwrap());assert!(d.set("a",Field::SkewY,30.).unwrap());
    assert_eq!(d.raw()["objects"][0]["base"]["skewX"],-12.);assert_eq!(d.raw()["objects"][0]["base"]["skewY"],30.);assert_eq!(d.raw()["objects"][1],p["objects"][1]);
    let changed=d.raw().clone();assert!(d.set("a",Field::Opacity,f64::NAN).is_err());assert_eq!(d.raw(),&changed);
    assert!(d.undo().unwrap());assert!(d.undo().unwrap());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw()["objects"][0]["base"]["opacity"],1.);
    assert!(d.set("a",Field::Opacity,-4.).unwrap());assert_eq!(d.raw()["objects"][0]["base"]["opacity"],0.);
 }
 #[test] fn numeric_layer_rewrites_script_like_inspector_and_undo_restores_it(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"layer":2},"script":"x = 3\n  layer = time // old\nother = 2\nlayer = 8","baseBindings":{"layer":"driver.layer","x":"mouse.x"}},
      {"id":"b","parentId":"a","base":{"x":5,"y":4,"rotation":0,"sizeX":1,"sizeY":1},"script":"layer = inherit"}]});
    let mut d=Draft::new(&p).unwrap();assert!(d.set("a",Field::Layer,2.).unwrap());
    assert_eq!(d.raw()["objects"][0]["script"],"x = 3\nlayer = 2\nother = 2\nlayer = 2");assert!(d.raw()["objects"][0]["baseBindings"].get("layer").is_none());
    assert_eq!(d.raw()["objects"][0]["baseBindings"]["x"],"mouse.x");assert_eq!(d.raw()["objects"][1],p["objects"][1]);
    let changed=d.raw().clone();assert!(!d.set("a",Field::Layer,2.).unwrap());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert_eq!(d.raw(),&changed);
    let mut no_script=p.clone();no_script["objects"][0].as_object_mut().unwrap().remove("script");let mut bad=Draft::new(&no_script).unwrap();assert!(bad.set("a",Field::Layer,3.).is_err());assert_eq!(bad.raw(),&no_script);
    assert_eq!(set_layer_script("x = 1",-0.),"x = 1\nlayer = 0");assert_eq!(set_layer_script("",3.),"\nlayer = 3");
 }
 #[test] fn source_binding_rejects_noncanonical_existing_data_without_changes(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1},"baseBindings":{"future":"value"}}]});let mut d=Draft::new(&p).unwrap();
    assert!(d.set_binding("a",BindingField::X,"mouse.x").is_err());assert_eq!(d.raw(),&p);assert!(!d.undo().unwrap());
 }
 #[test] fn numeric_edit_removes_only_its_binding_and_undo_restores_it(){
    let p=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0,"sizeX":1},"baseBindings":{"x":"mic.level","rotation":"mouse.x"}}]});let mut d=Draft::new(&p).unwrap();
    assert!(d.set("a",Field::X,1.).unwrap());assert!(d.raw()["objects"][0]["baseBindings"].get("x").is_none());assert_eq!(d.raw()["objects"][0]["baseBindings"]["rotation"],"mouse.x");
    assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);assert!(d.redo().unwrap());assert!(d.set("a",Field::Rotation,3.).unwrap());assert!(d.raw()["objects"][0].get("baseBindings").is_none());assert!(d.undo().unwrap());assert!(d.undo().unwrap());assert_eq!(d.raw(),&p);
 }
 #[test] fn rejects_duplicate_or_missing_ids(){assert!(Draft::new(&serde_json::json!({"objects":[{"id":"a"},{"id":"a"}]})).is_err());assert!(Draft::new(&serde_json::json!({"objects":[{}]})).is_err());}
}

#[cfg(test)] mod inspector_snapshot_tests {
    use super::*;
    #[test] fn exact_values_bindings_missing_and_ambiguous_selection(){
        let root=serde_json::json!({"objects":[{"id":"one","base":{"x":1.234567890123,"y":0,"rotation":12,"sizeX":1,"sizeY":2,"layer":3,"skewX":4,"skewY":5},"baseBindings":{"x":"cursor.x"}}]});
        let values=inspector_base_snapshot(&root,"one").unwrap();assert_eq!(values[0].as_deref(),Some("cursor.x"));assert_eq!(values[5].as_deref(),Some("3"));assert_eq!(values[8],None);
        let mut invalid=root.clone();invalid["objects"][0]["baseBindings"]=serde_json::json!({"x":"bad text"});assert!(inspector_base_snapshot(&invalid,"one").is_err());
        let mut dup=root.clone();dup["objects"].as_array_mut().unwrap().push(root["objects"][0].clone());assert!(inspector_base_snapshot(&dup,"one").is_err());
        assert!(inspector_base_snapshot(&root,"missing").is_err());
    }
}
