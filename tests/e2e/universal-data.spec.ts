import {test,expect} from '@playwright/test';
import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import {scalarValue,scalarExpression} from '../../src/engine/scalarValue';
import {synchronizePhysicsNames} from '../../src/engine/physicsRename';
import {newPhysicsChain,physicsChains,physicsWatch} from '../../src/modules/physics';
import {DEFAULT_BASE,type RigPreset,type ModuleInstance} from '../../src/types';
import {DEFAULT_BEHAVIOUR,behaviourBlock} from '../../src/engine/behaviour';
import {makeLayer,setStateField,statesBlock,readStates,watchNames,resolveStateLayer,stateBindingName} from '../../src/engine/states';
import {History} from '../../src/engine/history';
import {retainedDataBytes} from '../../src/engine/retainedSize';
import {ScalarField,scalarPatch} from '../../src/components/ScalarField';
import {SignalPreview} from '../../src/components/SignalPreview';
const object={id:'head',name:'head',kind:'sprite' as const,enabled:true,image:null,parentId:null,pivot:{x:.5,y:.5},base:{...DEFAULT_BASE},script:'',width:100,height:100};
const physics=(name:string):ModuleInstance=>({name:'physics',type:'physics',enabled:true,config:{chains:[newPhysicsChain(name)]}} as ModuleInstance);

test('universal data accepts signed constants and source names, but not code',()=>{
 expect(scalarValue('-130')).toBe(-130);expect(scalarExpression('-130')).toBe('(-130)');
 expect(scalarValue('0,5')).toBe(.5);expect(scalarValue('physics.tail.tip')).toBe('physics.tail.tip');
 for(const value of ['',NaN,Infinity,'a = 1','a; x = 4','x\n=4'])expect(scalarValue(value)).toBeNull();
 expect(behaviourBlock({...DEFAULT_BEHAVIOUR,rotationSource:'-130'},object)).toContain('(-130)');
});
test('physics rename updates code and generated metadata in the same immutable transaction',()=>{
 const before={modules:[physics('chain')],globals:'turn = physics.chain.node_1\n// physics.chain.node_1\ntext = "physics.chain.node_1"',objects:[{...object,dataBindings:{'text.size':'physics.chain.node_1'},baseBindings:{rotation:'physics.chain.node_1'},script:'x = physics.chain.node_1 + physics.chain_other.node_1\n// @states {"layers":[{"param":"physics.chain.node_1"}]}\n// @behaviour {"rotationSource":"physics.chain.node_1","visibility":[{"kind":"input","module":"physics","name":"chain.node_1"}]}'}]} as unknown as RigPreset;
 const next=synchronizePhysicsNames(before,[physics('tail'),{name:'osc',type:'oscillator',enabled:true,config:{amplitude:'physics.chain.node_1'}} as ModuleInstance]);
 expect(next.globals).toContain('turn = physics.tail.node_1');
 expect(next.globals).toContain('// physics.chain.node_1');expect(next.globals).toContain('"physics.chain.node_1"');
 expect(next.objects[0].script).toContain('x = physics.tail.node_1 + physics.chain_other.node_1');
 expect(next.objects[0].dataBindings?.['text.size']).toBe('physics.tail.node_1');
 expect(next.objects[0].baseBindings?.rotation).toBe('physics.tail.node_1');
 expect(next.objects[0].script).toContain('"param":"physics.tail.node_1"');
 expect(next.objects[0].script).toContain('"name":"tail.node_1"');
 expect(next.modules[1].config.amplitude).toBe('physics.tail.node_1');
 expect(before.objects[0].script).toContain('x = physics.chain.node_1');
 const deleted=synchronizePhysicsNames(before,[]);expect(deleted.objects).toBe(before.objects);
});
test('physics numeric bindings survive normalization and request object watches',()=>{
 const m=physics('tail'),chain=physicsChains(m)[0];
 chain.bindings={gainX:'head.gain'};chain.nodes[0].bindings={length:'head.length',rest:'angle'};m.config.chains=[chain];
 const roundtrip=physicsChains(JSON.parse(JSON.stringify(m)))[0];
 expect(roundtrip.bindings).toEqual(chain.bindings);expect(roundtrip.nodes[0].bindings).toEqual(chain.nodes[0].bindings);
 expect(physicsWatch([m],'head').sort()).toEqual(['gain','length']);
 const patch=scalarPatch(chain.nodes[0],'length','head.size');expect(patch.bindings?.length).toBe('head.size');
 expect(scalarPatch({...chain.nodes[0],...patch},'length',70)).toMatchObject({length:70});
});
test('state data bindings compile into evaluated frame variables and roundtrip',()=>{
 const base=makeLayer(0,'0');let layer=setStateField(base,0,'rotation','turn');
 layer=setStateField(layer,0,'sizeX','tracker.scale');layer=setStateField(layer,0,'visible','enabled');
 layer={...layer,smooth:100,smoothSource:'delay'};
 const block=statesBlock({layers:[layer]},object),parsed=readStates(block);
 expect(parsed.layers[0].param).toBe('0');expect(parsed.layers[0].poses[0].bindings).toEqual(layer.poses[0].bindings);
 expect(block).toContain('states_bound_0_0_rotation = (turn)');
 expect(block).toContain('(states_bound_0_0_rotation) * 1');
 expect(watchNames(parsed)).toContain(stateBindingName(0,0,'rotation'));
 expect(watchNames(parsed)).toContain('turn');expect(watchNames(parsed)).not.toContain('tracker');
 const resolved=resolveStateLayer(layer,{turn:12,[stateBindingName(0,0,'rotation')]:-130});
 expect(resolved.poses[0].pose.rotation).toBe(-130);
 const numeric=setStateField(layer,0,'rotation',25);expect(numeric.poses[0].bindings?.rotation).toBeUndefined();expect(numeric.poses[0].bindings?.visible).toBe('enabled');
});
test('history memory accounting respects structural sharing and evicts old heavy steps',()=>{
 const shared={data:'a'.repeat(4000)},first={shared},second={shared};
 expect(retainedDataBytes([first,second])).toBeLessThan(retainedDataBytes([first])+retainedDataBytes([second]));
 const history=new History(100,700,1000);
 for(let i=0;i<6;i++)history.record({preset:{globals:String(i).repeat(1000)} as RigPreset,selection:[]},String(i));
 expect(history.depth).toBe(1);expect(history.canUndo).toBe(true);
});
test('idle scope always displays a reference shape and numeric fields always expose search',()=>{
 const module={name:'osc',type:'oscillator',enabled:true,config:{}} as ModuleInstance;
 const scope=renderToStaticMarkup(createElement(SignalPreview,{module}));
 expect(scope).toContain('stroke-dasharray="4 4"');expect(scope).toMatch(/points="0,/);
 const field=renderToStaticMarkup(createElement(ScalarField,{value:-130,onCommit:()=>{}}));
 expect(field).toContain('value="-130"');expect(field).toContain('role="combobox"');
});

test('empty state source keeps timeline controls and exposes search for every pose field',async()=>{
 const {StatesPanel}=await import('../../src/components/StatesPanel');
 const raw='// @states '+JSON.stringify({layers:[{name:'empty',param:null,smooth:0,normalize:'sum',poses:[{pose:{x:2}},{pose:{x:4}}]}]});
 const html=renderToStaticMarkup(createElement(StatesPanel,{object:{...object,script:raw},frame:null,inputs:{values:{}},modules:[],onChange:()=>{}}));
 expect(html).toContain('states-track');expect(html).not.toContain('states-weights');
 expect((html.match(/role="combobox"/g)??[]).length).toBeGreaterThanOrEqual(10);
 const parsed=readStates(raw);expect(parsed.layers[0].param).toBe('0');expect(parsed.layers[0].poses.map(k=>k.at)).toEqual([0,1]);
});
test('inserting and mirroring state keys retains variable-based data',async()=>{
 const {addInterpolatedKey}=await import('../../src/engine/artMeshBlend');
 const {mirrorStateKey}=await import('../../src/engine/stateKeyActions');
 let layer={...makeLayer(0,'speed'),poses:[{at:0,pose:{rotation:10}},{at:1,pose:{rotation:30}}]};
 const bound=setStateField(layer,0,'rotation','turn');
 const added=addInterpolatedKey(bound,.5).poses.find(k=>k.at===.5)!;
 expect(added.bindings?.rotation).toContain('turn');
 const mirrored=mirrorStateKey(added,undefined,100,100,0);
 expect(mirrored.bindings?.rotation).toBe(`-(${added.bindings?.rotation})`);
});
