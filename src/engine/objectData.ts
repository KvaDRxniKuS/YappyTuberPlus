import type {RigFrame, RigObject, RigPreset} from '../types';
import {scalarValue} from './scalarValue';
import {writeMaskBlock} from './maskScript';
import {lightBounds} from '../render/light';

/** Explicit allowlist: never assign arbitrary paths from a preset. */
export const OBJECT_DATA_FIELDS = {
 'light.radius':[1,20000], 'light.angle':[1,360],
 'light.brightness':[0,200], 'light.softness':[0,100],
 'light.height':[1,20000], 'light.specular':[0,200],
 'normal.strength':[0,200],
 'material.roughness.value':[0,1], 'material.metallic.value':[0,1],
 'material.ao.value':[0,1], 'material.emissive.strength':[0,200],
 'material.specular':[0,200], 'material.ior':[1,2.5],
 'mask.feather':[0,2000], 'shape.strokeWidth':[0,10000],
 'text.size':[4,400], 'text.strokeWidth':[0,24], 'text.lineHeight':[.5,3],
 'media.volume':[0,1], 'media.speed':[.1,4], 'media.fade':[0,10], 'media.voices':[1,8],
} as const;
export type ObjectDataPath=keyof typeof OBJECT_DATA_FIELDS;
export const objectDataName=(path:ObjectDataPath)=>`object_data_${path.replaceAll('.','_')}`;
export function readObjectData(object:RigObject,path:ObjectDataPath):number|undefined {
 let node:unknown=object;
 for(const key of path.split('.'))node=node&&typeof node==='object'?(node as Record<string,unknown>)[key]:undefined;
 return typeof node==='number'&&Number.isFinite(node)?node:undefined;
}
export function normalizeDataBindings(raw:unknown):Record<string,string>|undefined {
 if(!raw||typeof raw!=='object')return;
 const pairs=Object.entries(raw).filter(([path,source])=>Object.hasOwn(OBJECT_DATA_FIELDS,path)&&typeof source==='string'&&typeof scalarValue(source)==='string');
 return pairs.length?Object.fromEntries(pairs):undefined;
}
const entriesCache=new WeakMap<RigObject,[ObjectDataPath,string][]>();
const NO_ENTRIES:[ObjectDataPath,string][]=[];
export function objectDataEntries(object:RigObject):[ObjectDataPath,string][] {
 if(!object.dataBindings)return NO_ENTRIES;
 const cached=entriesCache.get(object);if(cached)return cached;
 const entries=Object.entries(normalizeDataBindings(object.dataBindings)??{}).filter(([path])=>readObjectData(object,path as ObjectDataPath)!==undefined) as [ObjectDataPath,string][];
 entriesCache.set(object,entries);return entries;
}
const plansCache=new WeakMap<RigObject[],{index:number;entries:[ObjectDataPath,string][]}[]>();
function bindingPlan(objects:RigObject[]){
 const cached=plansCache.get(objects);if(cached)return cached;
 const plan=objects.flatMap((object,index)=>{const entries=objectDataEntries(object);return entries.length?[{index,entries}]:[];});
 plansCache.set(objects,plan);return plan;
}
function writePath(object:RigObject,path:ObjectDataPath,value:number):RigObject {
 const keys=path.split('.');
 const copy=(node:unknown,index:number):unknown=>{
  const source=node as Record<string,unknown>,key=keys[index];
  return {...source,[key]:index===keys.length-1?value:copy(source[key],index+1)};
 };
 return copy(object,0) as RigObject;
}
export function setObjectData(object:RigObject,path:ObjectDataPath,value:number|string):RigObject {
 if(readObjectData(object,path)===undefined)return object;
 const bindings={...object.dataBindings};
 if(typeof value==='string'){
  if(typeof scalarValue(value)!=='string')return object;
  bindings[path]=value;
  return {...object,dataBindings:bindings};
 }
 if(!Number.isFinite(value))return object;
 delete bindings[path];
 const [min,max]=OBJECT_DATA_FIELDS[path];
 const number=Math.max(min,Math.min(max,value));
 let next=writePath(object,path,path==='media.voices'?Math.round(number):number);
 if(path.startsWith('light.')&&next.light&&next.light.shape!=='screen')next={...next,...lightBounds(next.light,{width:object.width,height:object.height})};
 if(path==='mask.feather')next={...next,script:writeMaskBlock(next.script,next.mask)};
 return {...next,dataBindings:Object.keys(bindings).length?bindings:undefined};
}
/** Appended only to the runtime script, never to authored code/history. */
export function objectDataScript(object:RigObject):string {
 return objectDataEntries(object).map(([path,source])=>`${objectDataName(path)} = ${source}`).join('\n');
}
export function resolveObjectData(preset:RigPreset,frame:RigFrame|null):RigPreset {
 if(!frame)return preset;
 let environment=preset.environment;
 const level=frame.globals.environment_data_level;
 if(environment?.levelSource&&typeof level==='number'&&Number.isFinite(level)){const limited=Math.max(0,Math.min(200,level));if(limited!==environment.level)environment={...environment,level:limited};}
 let changed=environment!==preset.environment;
 let objects=preset.objects;
 for(const {index,entries} of bindingPlan(preset.objects)){
  const object=preset.objects[index];
  let next=object;
  for(const [path] of entries){
   const value=frame.vars?.[object.id]?.[objectDataName(path)];
   if(typeof value!=='number'||!Number.isFinite(value))continue;
   const [min,max]=OBJECT_DATA_FIELDS[path];
   const limited=Math.max(min,Math.min(max,value));
   const resolved=path==='media.voices'?Math.round(limited):limited;
   if(resolved!==readObjectData(next,path))next=writePath(next,path,resolved);
  }
  if(next!==object&&next.light){
   const bounds=lightBounds(next.light,preset.canvas);
   next={...next,width:bounds.width,height:bounds.height};
  }
  if(next!==object){if(objects===preset.objects)objects=[...preset.objects];objects[index]=next;changed=true;}
 }
 return changed?{...preset,objects,environment}:preset;
}

export function environmentDataScript(preset:RigPreset):string {
 const source=scalarValue(preset.environment?.levelSource);
 return typeof source==='string'?`environment_data_level = ${source}`:'';
}

/** Explicit reset operations must remove bindings as well as their fallbacks. */
export function clearObjectDataBindings(object:RigObject,prefix:string):RigObject {
 const entries=Object.entries(object.dataBindings??{}).filter(([path])=>!path.startsWith(prefix+'.'));
 return {...object,dataBindings:entries.length?Object.fromEntries(entries):undefined};
}
