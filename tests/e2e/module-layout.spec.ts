import {expect,test} from '@playwright/test';
import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import {readFileSync} from 'node:fs';
import {moveItem} from '../../src/components/orderedLayout';
import {normalizeModules,engineStructure} from '../../src/engine/preset';
import {createEmptyPreset} from '../../src/data/demoPreset';
import {normalizeDefinition,registerDefinitions} from '../../src/modules/registry';
import {newPhysicsChain,newPhysicsNode} from '../../src/modules/physics';
import {SourcePicker} from '../../src/components/SourcePicker';
import {SignalPreview} from '../../src/components/SignalPreview';
import type {ModuleInstance} from '../../src/types';
test('linear order is identical after row wrapping and ungrouping',()=>{
 expect(moveItem(['a','b','c','d'],0,2,true)).toEqual(['b','c','a','d']);
 expect(moveItem(['a','b','c','d'],3,1)).toEqual(['a','d','b','c']);
 expect(moveItem(['a','b'],0,0)).toEqual(['a','b']);
});
test('layout persists with module, but never recompiles the rig',()=>{
 const preset=createEmptyPreset('layout');const m={name:'manual',type:'manual',enabled:true,source:'manual',config:{},layout:{collapsed:true,fullWidth:true}} as ModuleInstance;
 const normalized=normalizeModules(JSON.parse(JSON.stringify([m])));expect(normalized[0].layout).toMatchObject(m.layout!);
 expect(engineStructure({...preset,modules:[m]})).toBe(engineStructure({...preset,modules:[{...m,layout:{collapsed:false,fullWidth:false}}]}));
});
test('definition declares card minimum independent of table columns',()=>{
 const def=normalizeDefinition(JSON.parse(readFileSync('public/modules/physics.json','utf8')))!;registerDefinitions([def]);expect(def.editor?.cardMinWidth).toBe(420);
 const tracker=normalizeDefinition(JSON.parse(readFileSync('public/modules/vtuberstudio.json','utf8')))!;expect(tracker.editor?.cardMinWidth).toBe(620);expect(tracker.editor?.columns?.path).toBe(104);
});
test('new nodes no longer use tip; drag reorder moves the complete configuration',()=>{
 const c=newPhysicsChain();expect(c.nodes[0].name).toBe('node_1');const next={...newPhysicsNode('node_2'),length:123};c.nodes.push(next);expect(moveItem(c.nodes,1,0)[0]).toEqual(next);
});
test('source picker is custom and truncates a long selected parameter in its button',()=>{
 const html=renderToStaticMarkup(createElement(SourcePicker,{value:'physics.tail.node_1',options:[],onChange:()=>{}}));
 expect(html).toContain('role="combobox"');expect(html).not.toContain('<select');expect(html).not.toContain('<datalist');
});
test('signal generator provides an SVG preview without starting a second runtime',()=>{
 const module={name:'oscillator',type:'oscillator',enabled:true,config:{}} as ModuleInstance;
 const html=renderToStaticMarkup(createElement(SignalPreview,{module}));expect(html).toContain('<polyline');expect(html).toContain('Генератор сигнала');
});

test('height packing fills short columns with equal-width cards without changing data order',async()=>{
 const {moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const layout=moduleMasonry(808,400,[{height:300},{height:80},{height:90},{height:60}]);
 expect(layout.columns).toBe(2);expect(layout.boxes.map(b=>b.width)).toEqual([400,400,400,400]);
 expect(layout.boxes.map(b=>[b.left,b.top])).toEqual([[0,0],[408,98],[408,0],[408,186]]);
 expect(layout.height).toBe(300);
});
test('full-width cards are barriers and changing width only changes placement',async()=>{
 const {moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const items=[{height:100},{height:60},{height:40,fullWidth:true},{height:25}];
 const wide=moduleMasonry(808,400,items),narrow=moduleMasonry(350,400,items);
 expect(wide.boxes[2]).toMatchObject({left:0,top:108,width:808});expect(wide.boxes[3].top).toBe(156);
 expect(narrow.columns).toBe(1);expect(narrow.boxes.map(b=>b.width)).toEqual([350,350,350,350]);
 expect(items.map(i=>i.height)).toEqual([100,60,40,25]);expect(moduleMasonry(800,400,[]).height).toBe(0);
});

test('column count prefers two filled columns over three dominated by tall modules',async()=>{
 const {chooseModuleColumns,moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const items=[{height:900},{height:900},...Array.from({length:4},()=>({height:100}))];
 const candidates=[1,2,3].map(columns=>moduleMasonry(1000,300,items,8,columns));
 expect(chooseModuleColumns(candidates)).toBe(2);
 expect(chooseModuleColumns([{columns:1,height:1800},{columns:2,height:1000},{columns:3,height:1000}])).toBe(2);
});
test('balanced short modules still use three columns, and actual wider-card heights count',async()=>{
 const {chooseModuleColumns}=await import('../../src/components/useModuleMasonry');
 expect(chooseModuleColumns([{columns:1,height:640},{columns:2,height:316},{columns:3,height:208}])).toBe(3);
 expect(chooseModuleColumns([{columns:1,height:1400},{columns:2,height:700},{columns:3,height:1100}])).toBe(2);
});


test('a late tall tracker is placed at the top instead of below preceding small modules',async()=>{
 const {moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const items=[{height:70},{height:80},{height:90},{height:900},{height:600}];
 const result=moduleMasonry(808,400,items,8,2);
 expect(result.boxes[3]).toMatchObject({top:0,left:0});
 expect(result.boxes[4]).toMatchObject({top:0,left:408});
 expect(result.height).toBe(900);
 expect(items.map(i=>i.height)).toEqual([70,80,90,900,600]);
});

test('single-column view returns to manual order, not height priority',async()=>{
 const {moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const result=moduleMasonry(350,400,[{height:70},{height:80},{height:900}]);
 expect(result.boxes.map(b=>b.top)).toEqual([0,78,166]);
});

test('one wide tracker does not force collapsed cards to inherit its minimum width',async()=>{
 const {moduleCardWidths,moduleMasonry}=await import('../../src/components/useModuleMasonry');
 const sizing=moduleCardWidths(808,3,[620,260,260,260],[false,false,false,false]);
 expect(sizing[0]).toEqual({fullWidth:true,width:808});
 expect(sizing.slice(1).map(s=>s.fullWidth)).toEqual([false,false,false]);
 const result=moduleMasonry(808,260,sizing.map((s,i)=>({height:i===0?900:60,fullWidth:s.fullWidth})),8,3);
 expect(result.boxes.slice(1).map(b=>b.top)).toEqual([908,908,908]);
 expect(new Set(result.boxes.slice(1).map(b=>b.left)).size).toBe(3);
 expect(moduleCardWidths(808,2,[260,260],[true,false])[0]).toEqual({fullWidth:true,width:808});
});

test('physics node heading displays the complete source path beside its editable suffix',async()=>{
 const {PhysicsEditor}=await import('../../src/components/PhysicsEditor');
 const module={name:'physics',type:'physics',enabled:true,config:{chains:[newPhysicsChain('chain')]}} as ModuleInstance;
 const html=renderToStaticMarkup(createElement(PhysicsEditor,{module,modules:[],onConfig:()=>{}}));
 const legend=html.match(/<legend class="physics-node-title">([\s\S]*?)<\/legend>/)?.[1]??'';
 expect(legend).toContain('class="physics-node-prefix">physics.chain.');
 expect(legend).toContain('aria-label="Имя выхода узла 1"');expect(legend).toContain('value="node_1"');
 expect(html).not.toContain('<code>physics.chain.node_1</code>');
});

test('angle bounds have their own two-field group, independent of reference space', async()=>{
 const {PhysicsEditor}=await import('../../src/components/PhysicsEditor');
 const module={name:'physics',type:'physics',enabled:true,config:{chains:[newPhysicsChain()]}} as unknown as ModuleInstance;
 const html=renderToStaticMarkup(createElement(PhysicsEditor,{module,modules:[module],onConfig:()=>{}}));
 expect(html).toContain('class="physics-bounds"');
 expect(html).toContain('Минимальный угол');
 expect(html).toContain('Максимальный угол');
 expect(html.slice(html.indexOf('class="physics-limit"'))).not.toContain('class="physics-range"');
 expect(html).toContain('Формат выхода');
 const css=readFileSync('src/styles.css','utf8');
 expect(css).toContain('.physics-bounds { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,140px),1fr))');
 expect(css).toContain('container-name:module-card');
 expect(css).toContain('@container module-card (max-width: 380px)');
});

test('dense channel and timing editors use common responsive control groups',()=>{
 for(const name of ['AutoBlink','Color','Ambient']){
  expect(readFileSync(`src/components/${name}Editor.tsx`,'utf8')).toContain('className="module-control-grid"');
 }
 const css=readFileSync('src/styles.css','utf8');
 expect(css).toContain('.module-card .module-field { grid-template-columns:minmax(0,1fr)');
 expect(css).toContain('.module-card .module-field-label { white-space:normal');
});
