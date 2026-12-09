import {expect,test} from '@playwright/test';
import {newPhysicsChain,newPhysicsNode,physicsChains,physicsConfig,physicsRestPose,physicsDescendants,normalizePhysicsTree,reparentPhysicsNode,removePhysicsNode,type PhysicsChain} from '../../src/modules/physics';
import type {ModuleInstance} from '../../src/types';
const tree=():PhysicsChain=>({...newPhysicsChain(),nodes:[
 {...newPhysicsNode('stem'),rest:30},
 {...newPhysicsNode('left'),parent:'stem',rest:20},
 {...newPhysicsNode('right'),parent:'stem',rest:-20},
 {...newPhysicsNode('tip'),parent:'left',rest:10},
]});
const angle=(c:PhysicsChain,name:string)=>physicsRestPose(c)[c.nodes.findIndex(n=>n.name===name)+1].angle;
test('siblings start at their common parent, never at the previous sibling',()=>{
 const c=tree(),pose=physicsRestPose(c);
 expect(pose[2].angle).toBe(50);expect(pose[3].angle).toBe(10);expect(pose[4].angle).toBe(60);
 for(const i of [2,3])expect(Math.hypot(pose[i].x-pose[1].x,pose[i].y-pose[1].y)).toBeCloseTo(60);
});
test('parent-first evaluation does not reorder authored nodes',()=>{
 const c=tree();c.nodes.reverse();expect(angle(c,'tip')).toBe(60);expect(angle(c,'right')).toBe(10);
 expect(c.nodes[0].name).toBe('tip');
});
test('moving a node carries its subtree, preserving world rest angles',()=>{
 const c=tree(),moved={...c,nodes:reparentPhysicsNode(c,'left','right')};
 expect(moved.nodes.find(n=>n.name==='left')?.parent).toBe('right');
 expect(moved.nodes.find(n=>n.name==='tip')?.parent).toBe('left');
 for(const n of c.nodes)expect(angle(moved,n.name)).toBeCloseTo(angle(c,n.name));
 expect(physicsRestPose(moved)[4].x).not.toBeCloseTo(physicsRestPose(c)[4].x);
 expect(physicsDescendants(moved.nodes,'right')).toEqual(new Set(['right','left','tip']));
});
test('self, descendant and missing parents are rejected without changing authored values',()=>{
 const c=tree();for(const p of ['stem','tip','missing'])expect(reparentPhysicsNode(c,'stem',p)).toBe(c.nodes);
 expect(reparentPhysicsNode(c,'left','left')).toBe(c.nodes);
});
test('deleting an internal node promotes only its immediate children and keeps subtrees',()=>{
 const c=tree(),next={...c,nodes:removePhysicsNode(c,'stem')};
 expect(next.nodes.map(n=>n.name)).toEqual(['left','right','tip']);
 expect(next.nodes[0].parent).toBeNull();expect(next.nodes[1].parent).toBeNull();expect(next.nodes[2].parent).toBe('left');
 for(const n of next.nodes)expect(angle(next,n.name)).toBeCloseTo(angle(c,n.name));
 expect(removePhysicsNode({...c,nodes:[c.nodes[0]]},'stem')).toEqual([]);
});
test('round trip and engine config preserve explicit parents, including forward references',()=>{
 const c=tree();c.nodes.reverse();const m={name:'physics',type:'physics',enabled:true,config:{chains:[c]}} as unknown as ModuleInstance;
 const normalized=physicsChains(JSON.parse(JSON.stringify(m)))[0];expect(normalized).toEqual(c);
 expect(physicsConfig([m])[0].nodes).toEqual(c.nodes);
});
test('old linear data is normalized once into explicit edges; invalid imports cannot form cycles',()=>{
 const c=tree();const legacy=c.nodes.map(({parent,...n})=>n);
 const m={config:{chains:[{...c,nodes:legacy}]}} as unknown as ModuleInstance;
 expect(physicsChains(m)[0].nodes.map(n=>n.parent)).toEqual([null,'stem','left','right']);
 const nodes=normalizePhysicsTree([{...newPhysicsNode('a'),parent:'b'},{...newPhysicsNode('b'),parent:'a'},{...newPhysicsNode('c'),parent:'missing'}]);
 expect(nodes[0].parent).toBeNull();expect(nodes[2].parent).toBeNull();
 expect(physicsRestPose({...c,nodes})).toHaveLength(4);
});
test('reparenting bakes only the relative rest binding and preserves all other bindings',()=>{
 const c=tree();c.nodes[1].bindings={rest:'angle',length:'size'};
 expect(reparentPhysicsNode(c,'left','stem')).toBe(c.nodes);
 const n=reparentPhysicsNode(c,'left','right')[1];expect(n.bindings).toEqual({length:'size'});
 c.nodes[1].restSpace='world';expect(reparentPhysicsNode(c,'left',null)[1].bindings).toEqual({rest:'angle',length:'size'});
});
