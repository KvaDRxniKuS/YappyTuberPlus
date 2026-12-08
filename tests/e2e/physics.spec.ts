import {test,expect} from '@playwright/test';
import {newPhysicsChain,physicsChains,physicsConfig,physicsWatch,physicsTest,physicsTestInputs,readPhysicsFrame,physicsPreview} from '../../src/modules/physics';
import type {ModuleInstance,RigFrame} from '../../src/types';
const module=():ModuleInstance=>({name:'physics',type:'physics',enabled:true,config:{chains:[newPhysicsChain()]}} as unknown as ModuleInstance);
test('chain names and node names remain unique after imported JSON',()=>{
 const m=module(),c=newPhysicsChain();c.nodes.push({...c.nodes[0]});m.config.chains=[c,c];
 const fixed=physicsChains(m);expect(new Set(fixed.map(c=>c.name)).size).toBe(2);
 expect(new Set(fixed[0].nodes.map(n=>n.name)).size).toBe(2);
});
test('core configuration names outputs, excludes disabled modules and watches source locals',()=>{
 const m=module();const c=physicsChains(m)[0];c.x=[{param:'object1.turn',min:-1,max:1,invert:false,weight:1,mode:'sum'}];m.config.chains=[c];
 expect(physicsConfig([m])[0].name).toBe('physics.tail');expect(physicsWatch([m],'object1')).toEqual(['turn']);
 expect(physicsConfig([{...m,enabled:false}])).toEqual([]);
});
test('preview only reads frames and test controls only send inputs',()=>{
 physicsTest.set('physics.tail',{x:1,y:2,rotation:3});expect(physicsTestInputs()['__physics_test.physics.tail.rotation']).toBe(3);
 const pose=[{x:1,y:2,angle:3,value:4}];readPhysicsFrame({physics:{'physics.tail':pose}} as unknown as RigFrame);
 expect(physicsPreview.get('physics.tail')).toEqual(pose);readPhysicsFrame({} as RigFrame);expect(physicsPreview.size).toBe(0);physicsTest.clear();
});
test('JSON roundtrip retains independent spaces, empty limits and sanitizes invalid values',()=>{
 const m=module();const c=physicsChains(m)[0];c.nodes[0].restSpace='world';c.nodes[0].outputSpace='world';c.nodes[0].min=null;c.nodes[0].max=null;m.config.chains=[c];
 expect(physicsChains(JSON.parse(JSON.stringify(m)))[0]).toEqual(c);
 c.nodes[0].length=NaN;m.config.chains=[c];expect(physicsChains(m)[0].nodes[0].length).toBe(60);
});
