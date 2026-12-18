import {test,expect} from '@playwright/test';
import React from 'react';
import {Scene} from '../../src/components/Scene';
import {TreePanel} from '../../src/components/TreePanel';
import {encodeLinkedPanel,decodePanel} from '../../src/workspace/linkWire';
import {ImmutableWireCache} from '../../src/workspace/immutableWireCache';
import {PanelSnapshotCache} from '../../src/workspace/panelSnapshotCache';
import {SnapshotCache} from '../../src/workspace/snapshotCache';
import {readLinkMetrics} from '../../src/workspace/linkMetrics';

test('stable project wire is reused while callbacks always refresh and metadata stays live',()=>{
 const preset={objects:Array.from({length:1300},(_,i)=>({id:`object_${i}`,script:'x'.repeat(500)})),modules:[],canvas:{width:100,height:100}};
 const cache=new ImmutableWireCache([preset,preset.objects,preset.modules,preset.canvas]),snapshots=new PanelSnapshotCache();let result=0;
 const make=(n:number)=>React.createElement(Scene as any,{preset,frameRef:{current:{seq:n}},onSelect:()=>{result=n;}});
 const callbacks1=new Map(),first=encodeLinkedPanel(make(1),callbacks1,cache),meta={epoch:1,ui:{query:''},physicsTests:[]};
 const before=readLinkMetrics();expect(snapshots.changed('host:panel',first,meta)).toBe(true);
 const callbacks2=new Map(),second=encodeLinkedPanel(make(2),callbacks2,cache);expect(snapshots.changed('host:panel',second,meta)).toBe(false);
 expect(readLinkMetrics().snapshotJsonChars-before.snapshotJsonChars).toBeLessThan(1000);
 const view=decodePanel(second,(path,args)=>callbacks2.get(path)(...args));view.props.onSelect();expect(result).toBe(2);
 expect(snapshots.changed('host:panel',second,{...meta,ui:{query:'changed'}})).toBe(true);
 expect(snapshots.changed('host:panel',second,{...meta,epoch:2})).toBe(true);
 snapshots.forget('host:panel');expect(snapshots.changed('host:panel',second,meta)).toBe(true);
 snapshots.retain(new Set());expect(snapshots.changed('host:panel',second,meta)).toBe(true);
});

test('immutable revisions, aliases, host bootstrap and non-data values remain correct',()=>{
 const objects=[{id:'a',name:'old'}],cache=new ImmutableWireCache([objects]),snapshot=new PanelSnapshotCache();
 const make=(value:unknown)=>React.createElement(TreePanel as any,{objects:value});
 const a=encodeLinkedPanel(make(objects),new Map(),cache);expect(snapshot.changed('first',a,{})).toBe(true);expect(snapshot.changed('second',a,{})).toBe(true);
 const newObjects=[{id:'a',name:'new'}],revision=new ImmutableWireCache([newObjects]);const b=encodeLinkedPanel(make(newObjects),new Map(),revision);
 expect(snapshot.changed('first',b,{})).toBe(true);expect(decodePanel(b,()=>{}).props.objects).toEqual(newObjects);
 let current='initial';const unsafe={get name(){return current;}},uncached=new ImmutableWireCache([unsafe]);
 const x=encodeLinkedPanel(make(unsafe),new Map(),uncached);current='updated';const y=encodeLinkedPanel(make(unsafe),new Map(),uncached);
 expect(snapshot.changed('unsafe',x,{})).toBe(true);expect(snapshot.changed('unsafe',y,{})).toBe(true);expect(decodePanel(y,()=>{}).props.objects.name).toBe('updated');
});


test('real stress preset preserves identical wire and avoids repeated full snapshot serialization',async()=>{
 const {readFileSync}=await import('node:fs');const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-200x100.yappy.json','utf8'));
 const start=performance.now(),cache=new ImmutableWireCache([preset,preset.objects,preset.modules,preset.canvas]),setupMs=performance.now()-start,snapshots=new PanelSnapshotCache();
 const render=()=>React.createElement(Scene as any,{preset,frameRef:{current:null},onSelect:()=>{}});
 const legacy=encodeLinkedPanel(render(),new Map()),expected=JSON.stringify(legacy);const before=readLinkMetrics(),old=new SnapshotCache();
 const oldStart=performance.now();for(let i=0;i<10;i++)old.changed('old',{tree:encodeLinkedPanel(render(),new Map()),epoch:1,ui:{},physicsTests:[]});const oldMs=performance.now()-oldStart;
 const newStart=performance.now();
 for(let i=0;i<10;i++){
  const tree=encodeLinkedPanel(render(),new Map(),cache);
  if(i===0){expect(JSON.stringify(tree)).toBe(expected);expect(cache.get(preset,'root.props.preset')).toBeDefined();}
  expect(snapshots.changed('panel',tree,{epoch:1,ui:{},physicsTests:[]})).toBe(i===0);
 }
 const newMs=performance.now()-newStart,chars=readLinkMetrics().snapshotJsonChars-before.snapshotJsonChars-10*JSON.stringify({tree:legacy,epoch:1,ui:{},physicsTests:[]}).length;
 console.log(`200-object preset, 10 checks: baseline ${oldMs.toFixed(1)} ms, cached ${newMs.toFixed(1)} ms, setup ${setupMs.toFixed(1)} ms (Node, not WebView2)`);
 expect(expected.length).toBeGreaterThan(1000000);expect(chars).toBeLessThan(10000);
});

test('metadata changes are detected even when mutated in place, and unsafe data stays uncached',()=>{
 const cache=new PanelSnapshotCache(),wire=encodeLinkedPanel(React.createElement('div',{title:'stable'}),new Map());
 const metadata={ui:{query:'a'},physicsTests:[['p',{x:0}]]};expect(cache.changed('p',wire,metadata)).toBe(true);
 metadata.ui.query='b';expect(cache.changed('p',wire,metadata)).toBe(true);
 (metadata.physicsTests[0][1] as {x:number}).x=1;expect(cache.changed('p',wire,metadata)).toBe(true);
 const data={'unknown.props.objects':{id:'a'}},unsafe=new ImmutableWireCache([data]);
 encodeLinkedPanel(React.createElement(TreePanel as any,{objects:data}),new Map(),unsafe);
 expect(unsafe.get(data,'root.props.objects')).toBeUndefined();
});

test('reused object-list wire still registers aliases in each new snapshot',async()=>{
 const {RightPanel}=await import('../../src/components/RightPanel'),{Inspector}=await import('../../src/components/Inspector');
 const objects=[{id:'a',name:'same'}],cache=new ImmutableWireCache([objects]);
 const make=()=>React.createElement(RightPanel as any,{objects,inspector:React.createElement(Inspector as any,{objects})});
 encodeLinkedPanel(make(),new Map(),cache);const wire=encodeLinkedPanel(make(),new Map(),cache),decoded=decodePanel(wire,()=>{});
 const outer=decoded.props.componentProps,inner=outer.inspector.props.componentProps;
 expect(outer.objects).toBe(inner.objects);expect(outer.objects).toEqual(objects);
});

test('drag revisions reuse unchanged object wire and preserve fresh object data',async()=>{
 const {readFileSync}=await import('node:fs');const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8'));
 const cache=new ImmutableWireCache([]),snapshots=new PanelSnapshotCache();
 const sources=(p:any)=>[...p.objects,...p.modules,p.objects,p.modules,p.canvas,p];
 const render=(p:any)=>React.createElement(Scene as any,{preset:p,frameRef:{current:null},onDragObjects:()=>{}});
 cache.setSources(sources(preset));const first=encodeLinkedPanel(render(preset),new Map(),cache),original=cache.get(preset.objects[1],'root.props.preset.objects.1');
 expect(original).toBeDefined();expect(snapshots.changed('scene',first,{epoch:1})).toBe(true);
 const changed={...preset,objects:preset.objects.map((obj:any,i:number)=>i===0?{...obj,base:{...obj.base,x:obj.base.x+30}}:obj)};
 cache.setSources(sources(changed));const next=encodeLinkedPanel(render(changed),new Map(),cache);
 expect(cache.get(changed.objects[1],'root.props.preset.objects.1')).toBe(original);
 expect(cache.get(changed.objects[0],'root.props.preset.objects.0')).not.toBe(cache.get(preset.objects[0],'root.props.preset.objects.0'));
 expect(JSON.stringify(next)).toBe(JSON.stringify(encodeLinkedPanel(render(changed),new Map())));
 expect(decodePanel(next,()=>{}).props.preset.objects[0].base.x).toBe(changed.objects[0].base.x);
 expect(snapshots.changed('scene',next,{epoch:2})).toBe(true);
});

test('revision cache rejects cycles, accessors and retains at most four paths',()=>{
 const cycle:any={};cycle.self=cycle;const unsafe={get x(){return 1;}},data={name:'safe'};
 const cache=new ImmutableWireCache([cycle,unsafe,data]);
 for(let i=0;i<6;i++)cache.set(data,`path${i}`,{tag:'object',entries:[]});
 expect(cache.get(data,'path0')).toBeUndefined();expect(cache.get(data,'path1')).toBeUndefined();expect(cache.get(data,'path5')).toBeDefined();
 cache.set(cycle,'x',null);cache.set(unsafe,'x',null);expect(cache.get(cycle,'x')).toBeUndefined();expect(cache.get(unsafe,'x')).toBeUndefined();
 cache.setSources([]);expect(cache.get(data,'path5')).toBeUndefined();cache.setSources([data]);expect(cache.get(data,'path5')).toBeDefined();
});
