//! Narrow validation for an inspector's numeric layer-script change.
//! This does not mutate a rig or make arbitrary script hot-reload safe.
use crate::parser::{parse_script,AssignTarget,Expr,UnaryOp};
use std::sync::Arc;

pub(crate) struct LiteralLayerPatch {pub old:Option<f64>,pub new:Arc<Expr>}
pub(crate) fn literal(expr:&Expr)->Option<f64>{
    match expr {
        Expr::Number(v) if v.is_finite()=>Some(*v),
        Expr::Unary{op:UnaryOp::Neg,expr}=>literal(expr).map(|v|-v),
        Expr::Unary{op:UnaryOp::Pos,expr}=>literal(expr),
        _=>None,
    }
}
fn is_layer_line(line:&str)->bool{
    let rest=line.trim_start();let end=rest.bytes().take_while(|b|b.is_ascii_alphanumeric()||*b==b'_').count();
    &rest[..end]=="layer" && rest[end..].trim_start().starts_with('=')
}
fn parsed_layer(script:&str)->Result<Option<Arc<Expr>>,&'static str>{
    let parsed=parse_script(script).map_err(|_|"invalid script")?;
    let mut found=None;
    for (target,expr) in parsed.assignments {
        if target==AssignTarget::Local("layer".into()){
            if found.is_some(){return Err("multiple layer assignments");}
            if literal(&expr).is_none(){return Err("nonliteral layer assignment");}
            found=Some(expr);
        }
    }
    Ok(found)
}
/// Only a single top-level literal layer line may be changed, or appended at
/// the end. All unrelated lines (including event definitions and handlers)
/// must match byte-for-byte and stay at the same line numbers. Ambiguous
/// layer assignments inside blocks are rejected rather than recompiled.
pub(crate) fn prepare(before:&str,after:&str,expected:f64)->Result<LiteralLayerPatch,&'static str>{
    if !expected.is_finite()||expected.abs()>1_000_000. {return Err("invalid layer");}
    let old=parsed_layer(before)?;let new=parsed_layer(after)?.ok_or("missing new layer")?;
    if literal(&new)!=Some(expected){return Err("layer value mismatch");}
    let old_lines:Vec<_>=before.split('\n').collect();let new_lines:Vec<_>=after.split('\n').collect();
    let old_indices:Vec<_>=old_lines.iter().enumerate().filter_map(|(i,s)|is_layer_line(s).then_some(i)).collect();
    let new_indices:Vec<_>=new_lines.iter().enumerate().filter_map(|(i,s)|is_layer_line(s).then_some(i)).collect();
    if old_indices.len()!=usize::from(old.is_some())||new_indices.len()!=1{return Err("ambiguous layer line");}
    let (old_index,new_index)=(old_indices.first().copied(),new_indices[0]);
    let old_rest:Vec<_>=old_lines.iter().enumerate().filter_map(|(i,s)|(Some(i)!=old_index).then_some(*s)).collect();
    let new_rest:Vec<_>=new_lines.iter().enumerate().filter_map(|(i,s)|(i!=new_index).then_some(*s)).collect();
    if old_rest!=new_rest || old_index.map_or(new_index!=old_lines.len(),|i|i!=new_index){return Err("non-layer script changed");}
    Ok(LiteralLayerPatch{old:old.as_deref().and_then(literal),new})
}
/// Apply an already validated authored-layer replacement to a generated
/// script. Existing binding wrappers may follow it, but the original line must
/// still be present byte-for-byte at the original position. Appended layer
/// lines remain unsupported here because wrappers change the insertion point.
pub(crate) fn rebase_existing(generated:&str,before:&str,after:&str,value:f64)->Result<String,&'static str>{
    if prepare(before,after,value)?.old.is_none(){return Err("new layer line requires rebase");}
    let old:Vec<_>=before.split('\n').collect();let new:Vec<_>=after.split('\n').collect();
    let index=old.iter().position(|s|is_layer_line(s)).ok_or("missing authored layer")?;
    let mut lines:Vec<_>=generated.split('\n').collect();
    if lines.get(index)!=old.get(index){return Err("generated layer differs from authored script");}
    lines[index]=new[index];let candidate=lines.join("\n");prepare(generated,&candidate,value)?;Ok(candidate)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn accepts_only_one_replaced_or_appended_literal(){
    let p=prepare("x = time\n  layer = -2 // old\ny = 7","x = time\nlayer = 3\ny = 7",3.).unwrap();
    assert_eq!(p.old,Some(-2.));assert_eq!(literal(&p.new),Some(3.));
    let p=prepare("x = 2","x = 2\nlayer = -0.25",-0.25).unwrap();assert_eq!(p.old,None);
    let p=prepare("","\nlayer = 1",1.).unwrap();assert_eq!(p.old,None);
    let p=prepare("// @states {metadata}\nx = time // {comment}\nlayer = 0","// @states {metadata}\nx = time // {comment}\nlayer = 1",1.).unwrap();assert_eq!(p.old,Some(0.));
    let old="event speak() { mic.talking > 0.5 in 300 }\non speak {\n  ticks = ticks + 1\n}\nlayer = 0";
    let new="event speak() { mic.talking > 0.5 in 300 }\non speak {\n  ticks = ticks + 1\n}\nlayer = 2";
    assert!(prepare(old,new,2.).is_ok());
 }
 #[test] fn rejects_complex_or_unrelated_changes(){
    for (old,new,value) in [
      ("x = 1\nlayer = time","x = 1\nlayer = 3",3.),
      ("x = 1\nlayer = 0","x = 2\nlayer = 3",3.),
      ("layer = 0\nx = 1","x = 1\nlayer = 3",3.),
      ("on start {\n layer = 1\n}\nlayer = 0","on start {\n layer = 3\n}\nlayer = 3",3.),
      ("on start { x = 1 }\nlayer = 0","on start { x = 2 }\nlayer = 3",3.),
      ("x = 1","layer = 2\nx = 1",2.),
      ("layer = 0","layer = 1\nlayer = 2",2.),
      ("layer = 0","layer = 1 + 1",2.),
      ("layer = 0","layer = 3",2.),
    ] {assert!(prepare(old,new,value).is_err(),"{old:?} -> {new:?}");}
 }
}
