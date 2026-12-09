/** Small constant-folding DSL builder. Expressions run in rig-core, never JS eval. */
export type ScalarExpr=number|string;
export const exprText=(v:ScalarExpr)=>typeof v==='number'?String(Math.round(v*1000)/1000):`(${v})`;
const binary=(name:string,fn:(a:number,b:number)=>number)=>(a:ScalarExpr,b:ScalarExpr):ScalarExpr=>typeof a==='number'&&typeof b==='number'?fn(a,b):`${name}(${exprText(a)}, ${exprText(b)})`;
const infix=(sign:string,fn:(a:number,b:number)=>number)=>(a:ScalarExpr,b:ScalarExpr):ScalarExpr=>typeof a==='number'&&typeof b==='number'?fn(a,b):`${exprText(a)} ${sign} ${exprText(b)}`;
export const exprMin=binary('min',Math.min),exprMax=binary('max',Math.max);
export const exprMul=infix('*',(a,b)=>a*b),exprDiv=infix('/',(a,b)=>a/b),exprAdd=infix('+',(a,b)=>a+b),exprSub=infix('-',(a,b)=>a-b);
export const exprPositive=(v:ScalarExpr)=>typeof v==='string'||v>0;
export const exprNonPositive=(v:ScalarExpr)=>typeof v==='number'&&v<=0;
export const exprNeg=(v:ScalarExpr):ScalarExpr=>typeof v==='number'?-v:`-(${v})`;
