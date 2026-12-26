//! Narrow validation for an inspector's numeric layer-script change.
//! This does not mutate a rig or make arbitrary script hot-reload safe.
use crate::parser::{parse_script,AssignTarget,Expr,UnaryOp};
use std::sync::Arc;

pub(crate) struct LiteralLayerPatch {pub old:Option<f64>,pub new:Option<Arc<Expr>>}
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
    prepare_with_insert(before,after,expected,false)
}
/// Only callers that have independently verified the exact insertion point
/// in every binding-origin script may allow insertion inside generated text.
pub(crate) fn prepare_with_insert(before:&str,after:&str,expected:f64,generated:bool)->Result<LiteralLayerPatch,&'static str>{
    if !expected.is_finite()||expected.abs()>1_000_000. {return Err("invalid layer");}
    let old=parsed_layer(before)?;let new=parsed_layer(after)?;
    if old.is_none() && new.is_none(){return Err("missing layer assignment");}
    if new.as_deref().is_some_and(|expr|literal(expr)!=Some(expected)){return Err("layer value mismatch");}
    let old_lines:Vec<_>=before.split('\n').collect();let new_lines:Vec<_>=after.split('\n').collect();
    let old_indices:Vec<_>=old_lines.iter().enumerate().filter_map(|(i,s)|is_layer_line(s).then_some(i)).collect();
    let new_indices:Vec<_>=new_lines.iter().enumerate().filter_map(|(i,s)|is_layer_line(s).then_some(i)).collect();
    if old_indices.len()!=usize::from(old.is_some())||new_indices.len()!=usize::from(new.is_some()){return Err("ambiguous layer line");}
    let (old_index,new_index)=(old_indices.first().copied(),new_indices.first().copied());
    let old_rest:Vec<_>=old_lines.iter().enumerate().filter_map(|(i,s)|(Some(i)!=old_index).then_some(*s)).collect();
    let new_rest:Vec<_>=new_lines.iter().enumerate().filter_map(|(i,s)|(Some(i)!=new_index).then_some(*s)).collect();
    let valid_position=match (old_index,new_index){(Some(a),Some(b))=>a==b,(None,Some(b))=>generated||b==old_lines.len(),(Some(a),None)=>generated||a==new_lines.len(),_=>false};
    if old_rest!=new_rest || !valid_position{return Err("non-layer script changed");}
    Ok(LiteralLayerPatch{old:old.as_deref().and_then(literal),new})
}
/// Rebase a validated authored layer edit into one generated binding script.
/// Insertion/removal occurs exactly at the old authored boundary, before all
/// generated wrappers. Literal insertion does not change parser call IDs.
pub(crate) fn rebase_existing(generated:&str,before:&str,after:&str,value:f64)->Result<String,&'static str>{
    let patch=prepare(before,after,value)?;
    let old:Vec<_>=before.split('\n').collect();let new:Vec<_>=after.split('\n').collect();
    let mut lines:Vec<_>=generated.split('\n').collect();
    match (patch.old,patch.new.is_some()) {
        (Some(_),true)=>{let index=old.iter().position(|s|is_layer_line(s)).ok_or("missing authored layer")?;
            if lines.get(index)!=old.get(index){return Err("generated layer differs from authored script");}lines[index]=new[index];}
        (None,true)=>{let index=old.len();if lines.len()<index{return Err("generated script shorter than authored script");}
            lines.insert(index,*new.get(index).ok_or("missing new layer")?);}
        (Some(_),false)=>{let index=new.len();if lines.get(index)!=old.get(index){return Err("generated layer differs from authored script");}lines.remove(index);}
        _=>return Err("missing layer assignment"),
    }
    let candidate=lines.join("\n");prepare_with_insert(generated,&candidate,value,true)?;Ok(candidate)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn accepts_only_one_replaced_or_appended_literal(){
    let p=prepare("x = time\n  layer = -2 // old\ny = 7","x = time\nlayer = 3\ny = 7",3.).unwrap();
    assert_eq!(p.old,Some(-2.));assert_eq!(p.new.as_deref().and_then(literal),Some(3.));
    let p=prepare("x = 2","x = 2\nlayer = -0.25",-0.25).unwrap();assert_eq!(p.old,None);
    let p=prepare("","\nlayer = 1",1.).unwrap();assert_eq!(p.old,None);
    let p=prepare("x = 2\nlayer = -0.25","x = 2",9.).unwrap();assert_eq!(p.old,Some(-0.25));assert!(p.new.is_none());
    let p=prepare("\nlayer = 1","",0.).unwrap();assert_eq!(p.old,Some(1.));assert!(p.new.is_none());
    let p=prepare("// @states {metadata}\nx = time // {comment}\nlayer = 0","// @states {metadata}\nx = time // {comment}\nlayer = 1",1.).unwrap();assert_eq!(p.old,Some(0.));
    let old="event speak() { mic.talking > 0.5 in 300 }\non speak {\n  ticks = ticks + 1\n}\nlayer = 0";
    let new="event speak() { mic.talking > 0.5 in 300 }\non speak {\n  ticks = ticks + 1\n}\nlayer = 2";
    assert!(prepare(old,new,2.).is_ok());
 }
 #[test] fn rebases_layer_insertion_and_removal_before_generated_wrappers(){
    let old="x = smooth(mouse.x, 100)";let new="x = smooth(mouse.x, 100)\nlayer = 3";
    let generated="x = (smooth(mouse.x, 100)) + ((base_bound_x) - (0))\nbase_bound_x = mouse.x";
    let candidate=rebase_existing(generated,old,new,3.).unwrap();assert_eq!(candidate,"x = (smooth(mouse.x, 100)) + ((base_bound_x) - (0))\nlayer = 3\nbase_bound_x = mouse.x");
    assert_eq!(rebase_existing(&candidate,new,old,0.).unwrap(),generated);
    assert!(rebase_existing("layer = 4\nbase_bound_x = 1",old,new,3.).is_err());
    assert!(rebase_existing("x = 1\nlayer = 4\nbase_bound_x = 1",new,old,0.).is_err());
 }
 #[test] fn rejects_complex_or_unrelated_changes(){
    for (old,new,value) in [
      ("x = 1\nlayer = time","x = 1\nlayer = 3",3.),
      ("x = 1\nlayer = 0","x = 2\nlayer = 3",3.),
      ("layer = 0\nx = 1","x = 1\nlayer = 3",3.),
      ("layer = 0\nx = 1","x = 1",0.),
      ("x = 1\nlayer = time","x = 1",0.),
      ("on start {\n layer = 1\n}\nlayer = 0","on start {\n layer = 3\n}\nlayer = 3",3.),
      ("on start { x = 1 }\nlayer = 0","on start { x = 2 }\nlayer = 3",3.),
      ("x = 1","layer = 2\nx = 1",2.),
      ("layer = 0","layer = 1\nlayer = 2",2.),
      ("layer = 0","layer = 1 + 1",2.),
      ("layer = 0","layer = 3",2.),
    ] {assert!(prepare(old,new,value).is_err(),"{old:?} -> {new:?}");}
 }
}
