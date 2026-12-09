import {test,expect} from '@playwright/test';
import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import {searchParameters,parameterScore} from '../../src/engine/parameterSearch';
import {ParamPicker} from '../../src/components/ParamPicker';
import {SourcePicker} from '../../src/components/SourcePicker';
import type {ParamGroup} from '../../src/engine/paramNames';
const groups:ParamGroup[]=[
 {title:'входы',items:[{name:'vtuberstudio.eyeleft',note:'Левый глаз'},{name:'mouse.x'}]},
 {title:'свои переменные',items:[{name:'eye'},{name:'actor.eye'}]},
 {title:'глобальные',items:[{name:'speed'},{name:'mouse.x'}]},
];
test('parameter search accepts non-contiguous script-style abbreviations and labels',()=>{
 expect(searchParameters(groups,'vteyle').map(i=>i.name)).toEqual(['vtuberstudio.eyeleft']);
 expect(searchParameters(groups,'ЛВГЛ').map(i=>i.name)).toEqual(['vtuberstudio.eyeleft']);
 expect(searchParameters(groups,'SPEED').map(i=>i.name)).toEqual(['speed']);
 expect(searchParameters(groups,'zzzz')).toEqual([]);
 expect(parameterScore('speed','speed')).toBeLessThan(parameterScore('some_speed','speed'));
 expect(parameterScore('eye','ey')).toBeLessThan(parameterScore('energy','ey'));
});
test('shared categories filter sources without duplicates or changing stored paths',()=>{
 expect(searchParameters(groups,'','locals').map(i=>i.name)).toEqual(['eye','actor.eye']);
 expect(searchParameters(groups,'','modules').map(i=>i.name)).toEqual(['vtuberstudio.eyeleft','mouse.x']);
 expect(searchParameters(groups,'','globals').map(i=>i.name)).toEqual(['speed','mouse.x']);
 expect(searchParameters(groups,'').map(i=>i.name)).toEqual(['vtuberstudio.eyeleft','mouse.x','eye','actor.eye','speed']);
});
test('literal fields and source-only facade share focus-activated search without an icon',()=>{
 for(const element of [createElement(ParamPicker,{value:'2',groups,onChange:()=>{}}),createElement(SourcePicker,{value:'speed',options:[{value:'speed'}],onChange:()=>{}})]){
  const html=renderToStaticMarkup(element);
  expect(html).toContain('role="combobox"');
  expect(html).toContain('role="combobox"');
  expect(html).not.toContain('parameter-search-button');
  expect(html).not.toContain('<datalist');expect(html).not.toContain('<select');
 }
});


test('shared picker opens from the input and reserves no space for a search icon',async()=>{
 const {readFileSync}=await import('node:fs');
 const picker=readFileSync('src/components/ParamPicker.tsx','utf8'),css=readFileSync('src/styles.css','utf8');
 expect(picker).toContain('onFocus={()=>{editing.current=true;show();}}');
 expect(picker).toContain('onClick={()=>{if(!open){editing.current=true;show();}}}');
 expect(picker).not.toContain('parameter-search-button');
 expect(css).not.toContain('.parameter-search-button');
 expect(css).not.toMatch(/\.pick > \.pick-input\s*\{[^}]*padding-right:\s*25px/);
});
