import type {ModuleInstance,RigFrame} from '../types';
import {moduleDefinition} from './registry';
import {scalarValue} from '../engine/scalarValue';

/** Only continuously adjustable values; never device IDs, ports or capture resources. */
const FIELDS:Record<string,Record<string,readonly [number,number,number]>>={
 loudness:{gain:[.1,8,1],threshold:[-80,0,-43],attack:[0,1000,70],release:[0,2000,220]},
 viseme:{gate:[-80,0,-50],contrast:[1,8,3]},
 mouse:{offsetX:[-1,1,0],offsetY:[-1,1,0]},
};
export function moduleConfigRange(module:ModuleInstance,key:string){
 return (FIELDS[moduleDefinition(module.type).kind]??FIELDS[module.type])?.[key];
}
export function normalizeConfigBindings(raw:unknown):Record<string,string>|undefined {
 if(!raw||typeof raw!=='object')return;
 const keys=new Set(Object.values(FIELDS).flatMap(fields=>Object.keys(fields)));
 const entries=Object.entries(raw).flatMap(([key,value])=>{const parsed=scalarValue(value);return keys.has(key)&&typeof parsed==='string'?[[key,parsed]]:[];});
 return entries.length?Object.fromEntries(entries):undefined;
}
export function setModuleConfigValue(module:ModuleInstance,key:string,value:number|string):ModuleInstance {
 if(!moduleConfigRange(module,key))return module;
 const bindings={...module.configBindings};
 if(typeof value==='string'){
  const source=scalarValue(value);if(typeof source!=='string')return module;
  return {...module,configBindings:{...bindings,[key]:source}};
 }
 if(!Number.isFinite(value))return module;
 delete bindings[key];
 const [min,max]=moduleConfigRange(module,key)!;
 return {...module,config:{...module.config,[key]:Math.max(min,Math.min(max,value))},configBindings:Object.keys(bindings).length?bindings:undefined};
}
export const configValueKey=(module:string,key:string)=>`${module}:${key}`;
function snapshotSource(name:string,frame:RigFrame|null,inputs:Record<string,number>):number|undefined {
 if(name==='time')return frame?.time;
 if(name==='dt')return frame?.dt;
 if(Object.hasOwn(inputs,name))return inputs[name];
 if(frame&&Object.hasOwn(frame.globals,name))return frame.globals[name];
 const dot=name.indexOf('.');
 if(dot>0){const id=name.slice(0,dot),field=name.slice(dot+1);return frame?.vars?.[id]?.[field]??frame?.objects[id]?.[field as keyof RigFrame['objects'][string]];}
 return undefined;
}
/** One immutable input/core snapshot for all modules: no recursive same-tick evaluation. */
export function moduleConfigSnapshot(modules:ModuleInstance[],frame:RigFrame|null,inputs:Record<string,number>):Record<string,number>{
 const values:Record<string,number>={};
 for(const module of modules){
  if(!module.enabled)continue;
  for(const [key,source] of Object.entries(normalizeConfigBindings(module.configBindings)??{})){
   const range=moduleConfigRange(module,key);if(!range)continue;
   const value=snapshotSource(source,frame,inputs);
   if(typeof value==='number'&&Number.isFinite(value))values[configValueKey(module.name,key)]=Math.max(range[0],Math.min(range[1],value));
  }
 }
 return values;
}
export function resolveModuleConfigs(modules:ModuleInstance[],snapshot:Record<string,number>):ModuleInstance[]{
 let changed=false;
 const next=modules.map(module=>{
  let config=module.config;
  for(const key of Object.keys(module.configBindings??{})){
   if(!moduleConfigRange(module,key))continue;
   const value=snapshot[configValueKey(module.name,key)];
   if(typeof value!=='number'||!Number.isFinite(value)||value===config[key])continue;
   if(config===module.config)config={...config};config[key]=value;
  }
  if(config===module.config)return module;
  changed=true;return {...module,config};
 });
 return changed?next:modules;
}
/** Module-side local references need explicit watches, just like physics sources. */
export function moduleConfigWatch(modules:ModuleInstance[],id:string):string[]{
 const names=new Set<string>();
 for(const module of modules)if(module.enabled)for(const [key,name] of Object.entries(normalizeConfigBindings(module.configBindings)??{})){
  if(!name.startsWith(id+'.'))continue;
  const local=name.slice(id.length+1);if(/^[A-Za-z_]\w*$/.test(local))names.add(local);
 }
 return [...names];
}

export function renameModuleConfigGlobal(modules:ModuleInstance[],from:string,to:string):ModuleInstance[]{
 return modules.map(module=>{
  if(!Object.values(module.configBindings??{}).includes(from))return module;
  return {...module,configBindings:Object.fromEntries(Object.entries(module.configBindings!).map(([key,source])=>[key,source===from?to:source]))};
 });
}
