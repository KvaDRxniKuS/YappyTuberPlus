//! Transform evaluated mesh points into canvas coordinates following objectMatrix.
//! This is a CPU building block, not yet wired to the GPU or dynamic masks.
use rig_core::Vec2;
use std::collections::BTreeMap;
use serde_json::Value;

pub struct Transform {a:f64,b:f64,c:f64,d:f64,x:f64,y:f64,left:f64,top:f64,pub opacity:f32,pub visible:bool}
fn base(v:&Value,key:&str)->Result<f64,String>{v.get(key).and_then(Value::as_f64).filter(|x|x.is_finite()).ok_or_else(||format!("invalid base {key}"))}
fn value(v:&BTreeMap<String,f64>,key:&str,default:f64)->Result<f64,String>{let n=v.get(key).copied().unwrap_or(default);if !n.is_finite(){Err(format!("nonfinite frame {key}"))}else{Ok(n)}}
impl Transform {
    pub fn from_frame(object:&Value,frame:&BTreeMap<String,f64>)->Result<Self,String> {
        let b=&object["base"];let p=&object["pivot"];
        let angle=(base(b,"rotation")?+value(frame,"rotation",0.)?).to_radians();
        let skx=(base(b,"skewX")?+value(frame,"skewX",0.)?).to_radians().tan();
        let sky=(base(b,"skewY")?+value(frame,"skewY",0.)?).to_radians().tan();
        let sx=base(b,"sizeX")?*value(frame,"sizeX",1.)?;let sy=base(b,"sizeY")?*value(frame,"sizeY",1.)?;
        let (sin,cos)=angle.sin_cos();let(a0,b0,c0,d0)=(cos*sx,sin*sx,-sin*sy,cos*sy);
        let opacity=(base(b,"opacity")?*value(frame,"opacity",1.)?).clamp(0.,1.) as f32;
        let result=Self{a:a0+c0*sky,b:b0+d0*sky,c:a0*skx+c0,d:b0*skx+d0,
            x:base(b,"x")?+value(frame,"x",0.)?,y:base(b,"y")?+value(frame,"y",0.)?,
            left:-base(p,"x")?*base(object,"width")?,top:-base(p,"y")?*base(object,"height")?,
            opacity,visible:value(frame,"visible",1.)?!=0. && opacity>0. && sx!=0. && sy!=0.};
        if [result.a,result.b,result.c,result.d,result.x,result.y,result.left,result.top].iter().any(|v|!v.is_finite()){return Err("nonfinite object transform".into());}
        Ok(result)
    }
    /// Affine mapping from unpivoted object coordinates into canvas space.
    pub fn matrix(&self)->[f64;6] { [self.a,self.b,self.c,self.d,self.x+self.a*self.left+self.c*self.top,self.y+self.b*self.left+self.d*self.top] }
    pub fn point(&self,p:Vec2)->Result<Vec2,String> {
        let(x,y)=(p.x+self.left,p.y+self.top);let v=Vec2{x:self.a*x+self.c*y+self.x,y:self.b*x+self.d*y+self.y};
        if !v.x.is_finite()||!v.y.is_finite(){return Err("nonfinite transformed point".into());}Ok(v)
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn base_and_dynamic_transform_combine_like_renderer() {
        let o=serde_json::json!({"width":100,"height":50,"pivot":{"x":0.5,"y":0.5},"base":{"x":10,"y":20,"rotation":10,"sizeX":2,"sizeY":3,"skewX":0,"skewY":0,"opacity":0.8}});
        let f=BTreeMap::from([("x".into(),5.),("rotation".into(),80.),("sizeY".into(),2.),("opacity".into(),0.5)]);
        let t=Transform::from_frame(&o,&f).unwrap();let pivot=t.point(Vec2{x:50.,y:25.}).unwrap();assert!((pivot.x-15.).abs()<1e-8 && (pivot.y-20.).abs()<1e-8);
        let p=t.point(Vec2{x:60.,y:30.}).unwrap();assert!((p.x+15.).abs()<1e-8 && (p.y-40.).abs()<1e-8);assert!((t.opacity-0.4).abs()<1e-6);
    }
    #[test] fn visibility_and_nonfinite_frame_are_checked(){
        let o=serde_json::json!({"width":1,"height":1,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1}});
        assert!(!Transform::from_frame(&o,&BTreeMap::from([("visible".into(),0.)])).unwrap().visible);
        assert!(Transform::from_frame(&o,&BTreeMap::from([("x".into(),f64::NAN)])).is_err());
    }
}
