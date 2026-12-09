import type {BasePose,RigObject,RigFrame} from '../types';
import {scalarValue} from './scalarValue';
import {maskScript} from './scripts';

export const BASE_BINDABLE_FIELDS=['x','y','rotation','sizeX','sizeY','skewX','skewY','opacity','layer'] as const;
export type BaseBindableField=typeof BASE_BINDABLE_FIELDS[number];
const multiplicative=(field:BaseBindableField)=>field==='sizeX'||field==='sizeY'||field==='opacity';
export function normalizeBaseBindings(raw:unknown):Partial<Record<BaseBindableField,string>>|undefined {
 if(!raw||typeof raw!=='object')return;
 const entries=Object.entries(raw).filter(([field,source])=>BASE_BINDABLE_FIELDS.includes(field as BaseBindableField)&&typeof scalarValue(source)==='string');
 return entries.length?Object.fromEntries(entries):undefined;
}
export const baseBindingName=(field:BaseBindableField)=>`base_bound_${field}`;
export const baseBindingWatch=(object:RigObject)=>Object.keys(normalizeBaseBindings(object.baseBindings)??{}).map(field=>baseBindingName(field as BaseBindableField));
export function normalizeBindingBase(base:BasePose,bindings:RigObject['baseBindings']):BasePose {
 let next=base;
 for(const field of ['sizeX','sizeY','opacity'] as const)if(bindings?.[field]&&base[field]===0)next={...next,[field]:1};
 return next;
}
export function setBaseBinding(object:RigObject,field:BaseBindableField,value:number|string):RigObject {
 const bindings={...normalizeBaseBindings(object.baseBindings)};
 if(typeof value==='string'){
  const source=scalarValue(value);if(typeof source!=='string')return object;
  bindings[field]=source;
  // A multiplicative base must be nonzero: the bound source may still be zero.
  const base=multiplicative(field)&&object.base[field]===0?{...object.base,[field]:1}:object.base;
  return {...object,base,baseBindings:bindings};
 }
 if(!Number.isFinite(value))return object;
 delete bindings[field];
 return {...object,base:{...object.base,[field]:field==='opacity'?Math.max(0,Math.min(1,value)):value},baseBindings:Object.keys(bindings).length?bindings:undefined};
}
/** Called only for authored numeric edits, not when resolving animation frames. */
export function clearEditedBaseBindings(object:RigObject,patch:Partial<BasePose>):RigObject {
 const bindings={...object.baseBindings};
 for(const field of Object.keys(patch))delete bindings[field as BaseBindableField];
 return {...object,baseBindings:Object.keys(bindings).length?bindings:undefined};
}
/** Numeric manipulators keep unrelated sources. Explicit binding edits take priority. */
export function clearChangedBaseBindings(previous:RigObject,next:RigObject):RigObject {
 if(next.baseBindings!==previous.baseBindings)return next;
 const patch:Partial<BasePose>={};
 for(const field of BASE_BINDABLE_FIELDS)if(previous.base[field]!==next.base[field])patch[field]=next.base[field];
 return Object.keys(patch).length?clearEditedBaseBindings(next,patch):next;
}

/** Decorate only top-level channel assignments. Authored formulas/events stay intact. */
export function compileBaseBindings(object:RigObject,script=object.script):string {
 const bindings=normalizeBaseBindings(object.baseBindings);
 if(!bindings)return script;
 const sources=new Map(Object.entries(bindings) as [BaseBindableField,string][]);
 const masked=maskScript(script).split('\n');
 let depth=0;
 const lines=script.split('\n').map((line,index)=>{
  const clean=masked[index]??'';
  const assignment=depth===0?/^(\s*)([A-Za-z_]\w*)\s*=/.exec(clean):null;
  depth+=(clean.match(/\{/g)?.length??0)-(clean.match(/\}/g)?.length??0);
  const field=assignment?.[2] as BaseBindableField;
  const source=sources.get(field);
  if(!assignment||!source)return line;
  sources.delete(field);
  // Find // outside quoted literals, so numeric functions may still use strings.
  let quote='',escaped=false,comment=line.length;
  for(let i=assignment[0].length;i<line.length;i++){
   const c=line[i];if(escaped){escaped=false;continue;}if(quote){if(c==='\\')escaped=true;else if(c===quote)quote='';}
   else if(c==='"'||c==="'")quote=c;
   else if(c==='/'&&line[i+1]==='/'){comment=i;break;}
  }
  const rhs=line.slice(assignment[0].length,comment).trim();
  return `${assignment[1]}${field} = ${boundExpression(object,field,baseBindingName(field),rhs)}${comment<line.length?' '+line.slice(comment):''}`;
 });
 for(const [field,source] of sources){
  const fallback=object.parentId?'inherit':multiplicative(field)?'1':'0';
  lines.push(`${field} = ${boundExpression(object,field,baseBindingName(field),fallback)}`);
 }
 for(const [field,source] of Object.entries(bindings))lines.push(`${baseBindingName(field as BaseBindableField)} = ${source}`);
 return lines.join('\n');
}
function boundExpression(object:RigObject,field:BaseBindableField,source:string,rhs:string):string {
 if(field==='layer')return source; // The layer inspector already owns absolute layer.
 const base=object.base[field];
 const value=field==='opacity'?`limit(${source}, 0, 1)`:source;
 if(multiplicative(field))return `(${rhs}) * ((${value}) / (${base===0?1:base}))`;
 return `(${rhs}) + ((${value}) - (${base}))`;
}

export function clearChangedBases(before:RigObject[],after:RigObject[],ids:Iterable<string>):RigObject[]{
 const picked=new Set(ids),previous=new Map(before.map(o=>[o.id,o]));
 return after.map(object=>picked.has(object.id)&&previous.has(object.id)?clearChangedBaseBindings(previous.get(object.id)!,object):object);
}

/** Convert a gesture's authored delta to a numeric base around its live source. */
export function bakeBaseGesture(original:RigObject,nextBase:BasePose,frame:RigFrame|null):RigObject {
 let base=nextBase;
 const patch:Partial<BasePose>={};
 for(const field of BASE_BINDABLE_FIELDS){
  if(nextBase[field]===original.base[field])continue;
  patch[field]=nextBase[field];
  if(!original.baseBindings?.[field])continue;
  const live=frame?.vars?.[original.id]?.[baseBindingName(field)];
  if(typeof live!=='number'||!Number.isFinite(live))continue;
  const value=field==='opacity'?Math.max(0,Math.min(1,live)):live;
  const baked=multiplicative(field)?nextBase[field]*value/(original.base[field]||1):nextBase[field]+value-original.base[field];
  if(Number.isFinite(baked))base={...base,[field]:baked};
 }
 return {...clearEditedBaseBindings(original,patch),base};
}
