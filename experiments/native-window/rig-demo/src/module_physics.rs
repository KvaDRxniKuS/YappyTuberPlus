//! Conservative extraction of canonical physics module configuration.
//! The web editor normalizes imported config first; until that normalization is
//! ported, reject noncanonical values instead of silently changing the model.
use rig_core::PhysicsChain as Chain;
use serde_json::Value;
use std::collections::{HashMap,HashSet};
fn ident(s:&str)->bool {let mut it=s.bytes();it.next().is_some_and(|c|c.is_ascii_alphabetic()||c==b'_')&&it.all(|c|c.is_ascii_alphanumeric()||c==b'_')}
fn number(v:&Value,key:&str)->Result<f64,String>{v.get(key).and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or_else(||format!("physics: invalid {key}"))}
fn text<'a>(v:&'a Value,key:&str)->Result<&'a str,String>{v.get(key).and_then(Value::as_str).ok_or_else(||format!("physics: invalid {key}"))}
fn check_bindings(v:&Value)->Result<(),String>{
    if let Some(b)=v.get("bindings").filter(|v|!v.is_null()) {for (_,value) in b.as_object().ok_or("physics: invalid bindings")? {
        let path=value.as_str().ok_or("physics: invalid binding")?;
        if path.split('.').any(|part|!ident(part)) {return Err("physics: noncanonical binding".into());}
    }}Ok(())
}
pub fn extract(raw:&Value)->Result<Vec<Chain>,String>{
    let modules=match raw.get("modules") {None|Some(Value::Null)=>return Ok(vec![]),Some(v)=>v.as_array().ok_or("physics: invalid modules")?};
    let mut result=Vec::new();let mut full_names=HashSet::new();
    for module in modules {
        if module.get("type").and_then(Value::as_str)!=Some("physics") {continue;}
        if !module.get("enabled").and_then(Value::as_bool).ok_or("physics: missing enabled flag")? {continue;}
        let prefix=text(module,"name")?;if !ident(prefix){return Err("physics: invalid module name".into());}
        let chains=module.get("config").and_then(|v|v.get("chains")).and_then(Value::as_array).ok_or("physics: missing chains")?;
        for config in chains {
            let short=text(config,"name")?;if !ident(short){return Err("physics: invalid chain name".into());}
            let name=format!("{prefix}.{short}");if !full_names.insert(name.clone()){return Err("physics: duplicate chain name".into());}
            check_bindings(config)?;for k in ["gainX","gainY","gainRotation"] {number(config,k)?;}
            for k in ["x","y","rotation"] {
                for source in config.get(k).and_then(Value::as_array).ok_or("physics: invalid sources")? {
                    text(source,"param")?;number(source,"min")?;number(source,"max")?;number(source,"weight")?;
                    if source.get("invert").and_then(Value::as_bool).is_none() || !matches!(text(source,"mode")?,"sum"|"average"){return Err("physics: noncanonical source".into());}check_bindings(source)?;
                }
            }
            let nodes=config.get("nodes").and_then(Value::as_array).ok_or("physics: invalid nodes")?;let mut node_names=HashSet::new();
            for node in nodes {
                let id=text(node,"name")?;if !ident(id)||!node_names.insert(id.to_string()){return Err("physics: invalid or duplicate node".into());}
                if node.get("parent").is_none(){return Err("physics: noncanonical missing parent".into());}
                if number(node,"length")?<0.01 || !(0. ..=14400.).contains(&number(node,"stiffness")?) || number(node,"damping")?<0. {return Err("physics: noncanonical node".into());}
                number(node,"rest")?;
                for k in ["min","max"] {match node.get(k) {Some(Value::Null)=>{},_=>{if !(-180. ..=180.).contains(&number(node,k)?){return Err("physics: noncanonical limit".into());}}}}
                if let (Some(min),Some(max))=(node["min"].as_f64(),node["max"].as_f64()){if min>max{return Err("physics: reversed limits".into());}}
                for k in ["restSpace","limitSpace","outputSpace"] {if !matches!(text(node,k)?,"parent"|"world"){return Err("physics: invalid space".into());}}
                if !matches!(text(node,"output")?,"angle"|"sin"|"projection"|"normalized"){return Err("physics: invalid output".into());}check_bindings(node)?;
            }
            let indices:HashMap<&str,usize>=nodes.iter().enumerate().map(|(i,n)|(n["name"].as_str().unwrap(),i)).collect();
            let mut done=vec![false;nodes.len()];
            for start in 0..nodes.len() {
                let mut cursor=Some(start);let mut path=Vec::new();let mut active=HashSet::new();
                while let Some(i)=cursor {
                    if done[i] {break;}
                    if !active.insert(i){return Err("physics: cyclic parent".into());}
                    path.push(i);
                    cursor=match nodes[i].get("parent") {Some(Value::Null)=>None,Some(v)=>Some(*indices.get(v.as_str().ok_or("physics: invalid parent")?).ok_or("physics: missing parent")?),None=>return Err("physics: missing parent".into())};
                }
                for i in path {done[i]=true;}
            }
            let mut c:Chain=serde_json::from_value(config.clone()).map_err(|_|"physics: invalid chain")?;c.name=name;result.push(c);
        }
    }
    Ok(result)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn extracts_enabled_module_and_rejects_cycles(){
        let mut p=serde_json::json!({"modules":[{"type":"physics","name":"physics","enabled":true,"config":{"chains":[{"name":"tail","x":[],"y":[],"rotation":[],"gainX":100,"gainY":100,"gainRotation":45,"nodes":[{"name":"tip","parent":null,"length":60,"rest":40,"restSpace":"parent","min":-90,"max":90,"limitSpace":"parent","stiffness":30,"damping":6,"output":"sin","outputSpace":"parent"}]}]}}]});
        let chains=extract(&p).unwrap();assert_eq!(chains.len(),1);assert_eq!(chains[0].name,"physics.tail");
        p["modules"][0]["config"]["chains"][0]["nodes"][0]["parent"]="tip".into();assert!(extract(&p).is_err());
        p["modules"][0]["enabled"]=false.into();assert!(extract(&p).unwrap().is_empty());
    }
}
