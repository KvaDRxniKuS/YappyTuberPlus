import {test,expect} from '@playwright/test';
import {moduleColumns,moveModuleColumn} from '../../src/components/moduleColumns';
import {normalizeModules,normalizePreset,engineStructure} from '../../src/engine/preset';
import {createEmptyPreset} from '../../src/data/demoPreset';
import type {ModuleInstance} from '../../src/types';
const module=(name:string,column?:number):ModuleInstance=>({name,type:'manual',source:'manual',enabled:true,config:{},...(column===undefined?{}:{layout:{column}})});
const names=(items:ModuleInstance[])=>moduleColumns(items).map(c=>c.map(m=>m.name));
test('defaults to full-width single column and preserves manual order',()=>{
 const initial=[module('a'),module('b'),module('c')];expect(names(initial)).toEqual([['a','b','c']]);
 const right=moveModuleColumn(initial,'b','a','right');expect(names(right)).toEqual([['a','c'],['b']]);expect(right.map(m=>m.name)).toEqual(['a','b','c']);
 const third=moveModuleColumn(right,'c','b','right');expect(names(third)).toEqual([['a'],['b'],['c']]);
 const merged=moveModuleColumn(third,'a','b','after');expect(names(merged)).toEqual([['b','a'],['c']]);
 expect(names(moveModuleColumn(merged,'c','b','left'))).toEqual([['c'],['b','a']]);
});
test('column drop never rejects for width and removes empty columns',()=>{
 const items=[module('a',0),module('b',0),module('c',1)];
 expect(names(moveModuleColumn(items,'a','a','right'))).toEqual([['b'],['a'],['c']]);
 expect(names(moveModuleColumn(items,'c','a','before'))).toEqual([['c','a','b']]);
 expect(names(moveModuleColumn(items,'a','b','after'))).toEqual([['b','a'],['c']]);
 expect(names(moveModuleColumn(items,'missing','a','left'))).toEqual(names(items));
});
test('column metadata survives normalization and does not change the simulation structure',()=>{
 const m=module('a',2),preset=createEmptyPreset('columns');
 expect(normalizeModules(JSON.parse(JSON.stringify([m])))[0].layout?.column).toBe(2);
 const moved=moveModuleColumn([module('a'),module('b'),module('c')],'b','a','right');expect(normalizeModules(JSON.parse(JSON.stringify(moved))).map(x=>x.layout?.columnOrder)).toEqual([0,0,1]);expect(names(normalizeModules(JSON.parse(JSON.stringify(moved))))).toEqual([['a','c'],['b']]);
 expect(engineStructure({...preset,modules:moved})).toBe(engineStructure({...preset,modules:[module('a'),module('b'),module('c')]}));
 expect(engineStructure({...preset,modules:[m]})).toBe(engineStructure({...preset,modules:[module('a',9)]}));
 for(const bad of [-1,1.5,Number.MAX_SAFE_INTEGER+1,'2']){expect(normalizeModules([{...m,layout:{column:bad,columnOrder:bad}}])[0].layout?.column).toBeUndefined();expect(normalizeModules([{...m,layout:{column:bad,columnOrder:bad}}])[0].layout?.columnOrder).toBeUndefined();}
});

test('project file roundtrip keeps visual columns without changing authoritative module order',()=>{
 const preset=createEmptyPreset('columns');const initial=[module('a'),module('b'),module('c')];
 const arranged=moveModuleColumn(initial,'b','a','right');
 const reopened=normalizePreset(JSON.parse(JSON.stringify({...preset,modules:arranged})));expect(reopened).not.toBeNull();
 expect(reopened!.modules.map(m=>m.name)).toEqual(['a','b','c']);expect(names(reopened!.modules)).toEqual([['a','c'],['b']]);
 const old=normalizePreset(JSON.parse(JSON.stringify({...preset,version:9,modules:initial})));expect(old).not.toBeNull();expect(names(old!.modules)).toEqual([['a','b','c']]);
});
