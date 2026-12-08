import {test,expect} from '@playwright/test';
import {PhysicsRuntime,newPhysicsChain,mixPhysics,physicsChains,physicsPreview} from '../../src/modules/physics';
import type {ModuleInstance} from '../../src/types';
const module=():ModuleInstance=>({name:'physics',type:'physics',enabled:true,config:{chains:[newPhysicsChain()]}} as unknown as ModuleInstance);
test('normalized weighted average plus additive inputs',()=>{
 const source={param:'a',min:0,max:10,invert:false,weight:1,mode:'average' as const};
 expect(mixPhysics([source,{...source,param:'b',weight:3}],{a:10,b:0})).toBe(-.5);
 expect(mixPhysics([source,{...source,param:'b',mode:'sum'}],{a:10,b:10})).toBe(2);
 expect(mixPhysics([{...source,invert:true}],{a:10})).toBe(-1);
});
test('fixed steps agree at 30 and 120Hz for stationary root',()=>{
 const m=module();const c=physicsChains(m)[0];c.nodes[0].rest=40;c.nodes[0].output='sin';m.config.chains=[c];
 const run=(fps:number)=>{const r=new PhysicsRuntime();let out={};for(let i=0;i<=fps;i++)out=r.step([m],{},null,i*1000/fps);return out;};
 expect(run(30)).toEqual(run(120));
 expect((run(60) as Record<string,number>)['physics.tail.tip']).toBeCloseTo(Math.sin(40*Math.PI/180));
});
test('pause freezes nodes, reset and disable clear shared preview',()=>{
 const m=module(),r=new PhysicsRuntime();r.step([m],{},null,0);const before=physicsPreview.get('physics.tail');
 r.step([m],{},null,500,true);expect(physicsPreview.get('physics.tail')).toEqual(before);
 r.step([{...m,enabled:false}],{},null,520);expect(physicsPreview.has('physics.tail')).toBe(false);r.reset();
});
test('JSON roundtrip retains independent spaces and sanitizes invalid values',()=>{
 const m=module();const c=physicsChains(m)[0];c.nodes[0].restSpace='world';c.nodes[0].outputSpace='world';m.config.chains=[c];
 expect(physicsChains(JSON.parse(JSON.stringify(m)))[0]).toEqual(c);
 c.nodes[0].length=NaN;m.config.chains=[c];expect(physicsChains(m)[0].nodes[0].length).toBe(60);
});
