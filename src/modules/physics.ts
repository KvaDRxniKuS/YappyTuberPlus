import type {ModuleInstance,RigFrame} from "../types";
export type Space="parent"|"world";
export interface PhysicsSource {param:string;min:number;max:number;invert:boolean;weight:number;mode:"sum"|"average"}
export interface PhysicsNode {name:string;length:number;rest:number;restSpace:Space;min:number;max:number;limitSpace:Space;stiffness:number;damping:number;output:"angle"|"sin"|"projection"|"normalized";outputSpace:Space}
export interface PhysicsChain {name:string;x:PhysicsSource[];y:PhysicsSource[];rotation:PhysicsSource[];gainX:number;gainY:number;gainRotation:number;nodes:PhysicsNode[]}
export const newPhysicsNode=(name="tip"):PhysicsNode=>({name,length:60,rest:0,restSpace:"parent",min:-90,max:90,limitSpace:"parent",stiffness:30,damping:6,output:"angle",outputSpace:"parent"});
export const newPhysicsChain=(name="tail"):PhysicsChain=>({name,x:[],y:[],rotation:[],gainX:100,gainY:100,gainRotation:45,nodes:[newPhysicsNode()]});
const finite=(v:unknown,fallback:number)=>typeof v==="number"&&Number.isFinite(v)?v:fallback;
const identifier=(v:unknown,fallback:string)=>typeof v==="string"&&/^[A-Za-z_]\w*$/.test(v)?v:fallback;
/** Treat imported JSON as untrusted configuration, not solver state. */
export function physicsChains(module:ModuleInstance):PhysicsChain[]{
 const names=new Set<string>();
 return (Array.isArray(module.config.chains)?module.config.chains:[]).filter(v=>v&&typeof v==="object").map((value,index)=>{
  const c=value as unknown as PhysicsChain,d=newPhysicsChain();let name=identifier(c.name,`chain${index+1}`);while(names.has(name))name+="_";names.add(name);
  const sources=(list:PhysicsSource[])=>Array.isArray(list)?list.filter(v=>v&&typeof v.param==="string").map(v=>({...v,min:finite(v.min,-1),max:finite(v.max,1),weight:finite(v.weight,1),invert:!!v.invert,mode:v.mode==="sum"?"sum" as const:"average" as const})):[];
  const nodeNames=new Set<string>();
  return {...d,name,x:sources(c.x),y:sources(c.y),rotation:sources(c.rotation),gainX:finite(c.gainX,100),gainY:finite(c.gainY,100),gainRotation:finite(c.gainRotation,45),nodes:(Array.isArray(c.nodes)?c.nodes:[]).filter(n=>n&&typeof n==="object").map((n,i)=>{
   const base=newPhysicsNode();let name=identifier(n.name,`node${i+1}`);while(nodeNames.has(name))name+="_";nodeNames.add(name);
   return {...base,name,length:Math.max(.01,finite(n.length,60)),rest:finite(n.rest,0),min:Math.min(finite(n.min,-90),finite(n.max,90)),max:Math.max(finite(n.min,-90),finite(n.max,90)),stiffness:Math.max(0,Math.min(14400,finite(n.stiffness,30))),damping:Math.max(0,finite(n.damping,6)),restSpace:n.restSpace==="world"?"world" as const:"parent" as const,limitSpace:n.limitSpace==="world"?"world" as const:"parent" as const,outputSpace:n.outputSpace==="world"?"world" as const:"parent" as const,output:["angle","sin","projection","normalized"].includes(n.output)?n.output:base.output};
  })};
 });
}
export function mixPhysics(sources:PhysicsSource[],values:Record<string,number>){let sum=0,average=0,weight=0;for(const s of sources){const raw=values[s.param];if(!Number.isFinite(raw))continue;let v=s.max>s.min?Math.max(-1,Math.min(1,2*(raw-s.min)/(s.max-s.min)-1)):0;if(s.invert)v=-v;if(s.mode==="average"){average+=v*s.weight;weight+=Math.abs(s.weight);}else sum+=v*s.weight;}return sum+(weight?average/weight:0);}
export interface PhysicsPose {x:number;y:number;angle:number;value:number}
export const physicsPreview=new Map<string,PhysicsPose[]>();
export const physicsTest=new Map<string,{x:number;y:number;rotation:number}>();
const rad=Math.PI/180,wrap=(v:number)=>((v+180)%360+360)%360-180;
interface State {signature:string;acc:number;root:{x:number;y:number;rotation:number};nodes:Array<{x:number;y:number;px:number;py:number}>}
/** One owner per engine. Preview only reads snapshots and never steps this solver. */
export class PhysicsRuntime {
 private states=new Map<string,State>();private last:number|null=null;
 reset(){this.states.clear();this.last=null;physicsPreview.clear();}
 step(modules:ModuleInstance[],values:Record<string,number>,frame:RigFrame|null,now:number,paused=false){
  const inputs={...values,...frame?.globals};
  for(const [id,vars] of Object.entries(frame?.vars??{}))for(const [name,v] of Object.entries(vars))inputs[`${id}.${name}`]=v;
  const dt=this.last===null||paused?0:Math.max(0,Math.min(.1,(now-this.last)/1000));this.last=now;
  const output:Record<string,number>={},alive=new Set<string>();
  for(const module of modules)if(module.type==="physics"&&module.enabled)for(const chain of physicsChains(module)){
   const key=`${module.name}.${chain.name}`;alive.add(key);
   const root=physicsTest.get(key)??{x:mixPhysics(chain.x,inputs)*chain.gainX,y:mixPhysics(chain.y,inputs)*chain.gainY,rotation:mixPhysics(chain.rotation,inputs)*chain.gainRotation};
   const signature=JSON.stringify(chain);let state=this.states.get(key);
   if(!state||state.signature!==signature){let x=root.x,y=root.y,angle=root.rotation;const nodes=chain.nodes.map(n=>{angle=(n.restSpace==="world"?0:angle)+n.rest;x+=Math.sin(angle*rad)*n.length;y+=Math.cos(angle*rad)*n.length;return {x,y,px:x,py:y};});state={signature,acc:0,root,nodes};this.states.set(key,state);}
   state.acc+=dt;const steps=Math.floor((state.acc+1e-10)*120);state.acc-=steps/120;
   for(let step=0;step<steps;step++){
    const t=(step+1)/steps,r={x:state.root.x+(root.x-state.root.x)*t,y:state.root.y+(root.y-state.root.y)*t,rotation:state.root.rotation+(root.rotation-state.root.rotation)*t};
    let parent:{x:number;y:number}=r,parentAngle=r.rotation;
    chain.nodes.forEach((n,i)=>{const p=state!.nodes[i],length=Math.max(.01,n.length),rest=(n.restSpace==="parent"?parentAngle:0)+n.rest;
     const tx=parent.x+Math.sin(rest*rad)*length,ty=parent.y+Math.cos(rest*rad)*length;
     const damping=Math.exp(-Math.max(0,n.damping)/120),x=p.x+(p.x-p.px)*damping+(tx-p.x)*Math.max(0,n.stiffness)/14400,y=p.y+(p.y-p.py)*damping+(ty-p.y)*Math.max(0,n.stiffness)/14400;
     let angle=Math.atan2(x-parent.x,y-parent.y)/rad,origin=n.limitSpace==="parent"?parentAngle:0;
     angle=origin+Math.max(n.min,Math.min(n.max,wrap(angle-origin)));
     p.px=p.x;p.py=p.y;p.x=parent.x+Math.sin(angle*rad)*length;p.y=parent.y+Math.cos(angle*rad)*length;parent=p;parentAngle=angle;
    });
   }
   if(steps)state.root=root;
   let parentAngle=root.rotation;const pose:PhysicsPose[]=[{...root,angle:root.rotation,value:0}];
   chain.nodes.forEach((n,i)=>{const p=state!.nodes[i],parent=pose[i],absolute=Math.atan2(p.x-parent.x,p.y-parent.y)/rad,angle=wrap(absolute-(n.outputSpace==="parent"?parentAngle:0));
    const rest=(n.restSpace==="world"?0:parentAngle)+n.rest,limitOrigin=n.limitSpace==="world"?0:parentAngle,offset=wrap(absolute-rest),low=wrap(limitOrigin+n.min-rest),high=wrap(limitOrigin+n.max-rest);
    const value=n.output==="angle"?angle:n.output==="sin"?Math.sin(angle*rad):n.output==="projection"?n.length*Math.sin(angle*rad):Math.max(-1,Math.min(1,offset<0?offset/Math.max(.001,-low):offset/Math.max(.001,high)));
    output[`${key}.${n.name}`]=value;pose.push({x:p.x,y:p.y,angle:absolute,value});parentAngle=absolute;
   });physicsPreview.set(key,pose);
  }
  for(const key of this.states.keys())if(!alive.has(key)){this.states.delete(key);physicsPreview.delete(key);physicsTest.delete(key);}
  return output;
 }
}
export function physicsInputs(module:ModuleInstance){return physicsChains(module).flatMap(c=>c.nodes.map(n=>({name:`${c.name}.${n.name}`,label:`${c.name} / ${n.name}`,min:n.output==="angle"?-180:n.output==="projection"?-n.length:-1,max:n.output==="angle"?180:n.output==="projection"?n.length:1,step:.01,kind:"level" as const})));}
