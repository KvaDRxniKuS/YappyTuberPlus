import type {ModuleInstance,RigPreset} from '../types';
import {physicsChains} from '../modules/physics';
import {maskScript} from './scripts';

export function synchronizePhysicsNames(preset:RigPreset,modules:ModuleInstance[]):RigPreset {
 const renames=new Map<string,string>();
 for(const next of modules){
  if(next.type!=='physics')continue;
  const previous=preset.modules.find(m=>m.type==='physics'&&m.name===next.name);if(!previous)continue;
  const before=physicsChains(previous),after=physicsChains(next);
  // A rename replaces one name without adding/removing/reordering chains.
  if(before.length!==after.length)continue;
  before.forEach((chain,i)=>{
   const target=after[i];
   if(chain.name===target.name||after.some(c=>c.name===chain.name)||before.some(c=>c.name===target.name))return;
   if(chain.nodes.length!==target.nodes.length||chain.nodes.some((n,j)=>n.name!==target.nodes[j].name))return;
   renames.set(`${next.name}.${chain.name}`,`${next.name}.${target.name}`);
  });
 }
 if(!renames.size)return {...preset,modules};
 const replace=(text:string)=>text.replace(/\b[A-Za-z_]\w*\.[A-Za-z_]\w*(?=\.[A-Za-z_]\w*)/g,key=>renames.get(key)??key);
 const data=(value:unknown):unknown=>{
  if(typeof value==='string')return value.includes('://')?value:replace(value);
  if(Array.isArray(value))return value.map(data);
  if(value&&typeof value==='object'){
   const result=Object.fromEntries(Object.entries(value).map(([key,item])=>[key,data(item)]));
   if(result.kind==='input'&&typeof result.module==='string'&&typeof result.name==='string'){
    const path=replace(`${result.module}.${result.name}`);result.name=path.slice(result.module.length+1);
   }
   return result;
  }
  return value;
 };
 const script=(text:string)=>{
  const masked=maskScript(text);
  // Generated metadata is also a reference owner, ordinary comments/strings are not.
  const spans=[...masked.matchAll(/\b[A-Za-z_]\w*\.[A-Za-z_]\w*(?=\.[A-Za-z_]\w*)/g)]
   .filter(m=>renames.has(m[0])).map(m=>({at:m.index!,length:m[0].length,value:renames.get(m[0])!}));
  let result=text;
  for(const s of spans.reverse())result=result.slice(0,s.at)+s.value+result.slice(s.at+s.length);
  return result.replace(/^(\s*\/\/ @(?:states|behaviour) )(.+)$/gm,(line,prefix,json)=>{
   try{return prefix+JSON.stringify(data(JSON.parse(json)));}catch{return line;}
  });
 };
 return {...preset,globals:script(preset.globals),environment:data(preset.environment) as RigPreset['environment'],objects:preset.objects.map(o=>({...o,script:script(o.script),...(o.baseBindings?{baseBindings:data(o.baseBindings) as typeof o.baseBindings}:{}),...(o.dataBindings?{dataBindings:data(o.dataBindings) as Record<string,string>}:{})})),modules:modules.map(m=>({...m,...(m.configBindings?{configBindings:data(m.configBindings) as Record<string,string>}:{}),config:data(m.config) as ModuleInstance['config'],...(m.disabledInputs?{disabledInputs:m.disabledInputs.map(name=>replace(`${m.name}.${name}`).slice(m.name.length+1))}:{})}))};
}
