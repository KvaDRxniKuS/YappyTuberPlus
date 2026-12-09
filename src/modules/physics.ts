import {scalarValue} from "../engine/scalarValue";
import type {ModuleInstance,RigFrame} from "../types";
export type Space="parent"|"world";
export interface PhysicsSource {bindings?:Record<string,string>;param:string;min:number;max:number;invert:boolean;weight:number;mode:"sum"|"average"}
export interface PhysicsNode {bindings?:Record<string,string>;name:string;length:number;rest:number;restSpace:Space;min:number|null;max:number|null;limitSpace:Space;stiffness:number;damping:number;output:"angle"|"sin"|"projection"|"normalized";outputSpace:Space}
export interface PhysicsChain {bindings?:Record<string,string>;name:string;x:PhysicsSource[];y:PhysicsSource[];rotation:PhysicsSource[];gainX:number;gainY:number;gainRotation:number;nodes:PhysicsNode[]}
export const newPhysicsNode=(name="node_1"):PhysicsNode=>({name,length:60,rest:0,restSpace:"parent",min:-90,max:90,limitSpace:"parent",stiffness:30,damping:6,output:"angle",outputSpace:"parent"});
export const newPhysicsChain=(name="tail"):PhysicsChain=>({name,x:[],y:[],rotation:[],gainX:100,gainY:100,gainRotation:45,nodes:[newPhysicsNode()]});
const clampAngle=(v:number)=>Math.max(-180,Math.min(180,v));
const finite=(v:unknown,fallback:number)=>typeof v==="number"&&Number.isFinite(v)?v:fallback;
const identifier=(v:unknown,fallback:string)=>typeof v==="string"&&/^[A-Za-z_]\w*$/.test(v)?v:fallback;
const readBindings=(raw:unknown):Record<string,string>|undefined=>{
 if(!raw||typeof raw!=="object")return undefined;
 const entries=Object.entries(raw).filter(([,v])=>typeof scalarValue(v)==='string') as [string,string][];
 return entries.length?Object.fromEntries(entries):undefined;
};
/** Treat imported JSON as untrusted configuration, not solver state. */
export function physicsChains(module:ModuleInstance):PhysicsChain[]{
 const names=new Set<string>();
 return (Array.isArray(module.config.chains)?module.config.chains:[]).filter(v=>v&&typeof v==="object").map((value,index)=>{
  const c=value as unknown as PhysicsChain,d=newPhysicsChain();let name=identifier(c.name,`chain${index+1}`);while(names.has(name))name+="_";names.add(name);
  const sources=(list:PhysicsSource[])=>Array.isArray(list)?list.filter(v=>v&&typeof v.param==="string").map(v=>({...v,bindings:readBindings(v.bindings),min:finite(v.min,-1),max:finite(v.max,1),weight:finite(v.weight,1),invert:!!v.invert,mode:v.mode==="sum"?"sum" as const:"average" as const})):[];
  const nodeNames=new Set<string>();
  return {...d,bindings:readBindings(c.bindings),name,x:sources(c.x),y:sources(c.y),rotation:sources(c.rotation),gainX:finite(c.gainX,100),gainY:finite(c.gainY,100),gainRotation:finite(c.gainRotation,45),nodes:(Array.isArray(c.nodes)?c.nodes:[]).filter(n=>n&&typeof n==="object").map((n,i)=>{
   const base=newPhysicsNode();let name=identifier(n.name,`node${i+1}`);while(nodeNames.has(name))name+="_";nodeNames.add(name);
   return {...base,bindings:readBindings(n.bindings),name,length:Math.max(.01,finite(n.length,60)),rest:finite(n.rest,0),min:n.min==null?null:clampAngle(Math.min(finite(n.min,-180),finite(n.max,180))),max:n.max==null?null:clampAngle(Math.max(finite(n.min,-180),finite(n.max,180))),stiffness:Math.max(0,Math.min(14400,finite(n.stiffness,30))),damping:Math.max(0,finite(n.damping,6)),restSpace:n.restSpace==="world"?"world" as const:"parent" as const,limitSpace:n.limitSpace==="world"?"world" as const:"parent" as const,outputSpace:n.outputSpace==="world"?"world" as const:"parent" as const,output:["angle","sin","projection","normalized"].includes(n.output)?n.output:base.output};
  })};
 });
}
export interface PhysicsPose {x:number;y:number;angle:number;value:number}
export const physicsPreview=new Map<string,PhysicsPose[]>();
export const physicsTest=new Map<string,{x:number;y:number;rotation:number;xyEnabled?:boolean;rotationEnabled?:boolean}>();
/** Only Rust owns simulation state. JS keeps the latest frame for editor readers. */
export function readPhysicsFrame(frame:RigFrame){
 physicsPreview.clear();for(const [key,pose] of Object.entries(frame.physics??{}))physicsPreview.set(key,pose);
}
export function physicsConfig(modules:ModuleInstance[]){return modules.filter(m=>m.enabled&&m.type==="physics").flatMap(m=>physicsChains(m).map(c=>({...c,name:`${m.name}.${c.name}`})));}
export function physicsTestInputs(){const values:Record<string,number>={};for(const [key,p] of physicsTest){const prefix=`__physics_test.${key}`;values[`${prefix}.xyEnabled`]=p.xyEnabled?1:0;values[`${prefix}.rotationEnabled`]=p.rotationEnabled?1:0;values[`${prefix}.x`]=p.x;values[`${prefix}.y`]=p.y;values[`${prefix}.rotation`]=p.rotation;}return values;}
function bindingNames(value:unknown):string[]{
 if(!value||typeof value!=="object")return [];
 return Object.entries(value).flatMap(([key,item])=>key==='bindings'&&item&&typeof item==='object'?Object.values(item).filter((v):v is string=>typeof v==='string'):bindingNames(item));
}
export function physicsWatch(modules:ModuleInstance[],id:string){return [...new Set([...physicsConfig(modules).flatMap(c=>[...c.x,...c.y,...c.rotation]),...modules.filter(m=>m.enabled&&m.type==='physics').flatMap(m=>bindingNames(m.config).map(param=>({param}))),...modules.filter(m=>m.enabled&&m.type==='oscillator').flatMap(m=>Object.values(m.config).filter((v):v is string=>typeof v==='string').map(param=>({param})))].filter(s=>s.param.startsWith(`${id}.`)).map(s=>s.param.slice(id.length+1)).filter(s=>/^[A-Za-z_]\w*$/.test(s)))];}
export function physicsInputs(module:ModuleInstance){return physicsChains(module).flatMap(c=>c.nodes.map(n=>({name:`${c.name}.${n.name}`,label:`${c.name} / ${n.name}`,min:n.output==="angle"?-180:n.output==="projection"?-n.length:-1,max:n.output==="angle"?180:n.output==="projection"?n.length:1,step:.01,kind:"level" as const})));}
