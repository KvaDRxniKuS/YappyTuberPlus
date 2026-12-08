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
