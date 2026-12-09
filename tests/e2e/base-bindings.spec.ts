import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import {createDemoPreset,rootScript,childScript} from '../../src/data/demoPreset';
import {compileBaseBindings,setBaseBinding,clearEditedBaseBindings,clearChangedBaseBindings,bakeBaseGesture,baseBindingWatch,BASE_BINDABLE_FIELDS} from '../../src/engine/baseBindings';
import {engineStructure,normalizePreset} from '../../src/engine/preset';
import {neutralFrame} from '../../src/engine/frame';
import {renameGlobalInObjects} from '../../src/engine/rename';
import {resolveLayer} from '../../src/engine/layers';
import {withBases} from '../../src/engine/structure';
import {BaseValueField} from '../../src/components/BaseValueField';

function setup(){const preset=createDemoPreset();return {preset,object:{...preset.objects[0],parentId:null,script:rootScript(),base:{...preset.objects[0].base,x:100,y:200,rotation:10,sizeX:2,sizeY:3,opacity:.5}}};}

test('every base field accepts a source, survives loading, and participates in runtime config',()=>{
 for(const field of BASE_BINDABLE_FIELDS){
  const {preset,object}=setup(),bound=setBaseBinding(object,field,'control.value');
  const config=JSON.parse(engineStructure({...preset,objects:[bound]}));
  expect(config.objects[0].script).toContain(`base_bound_${field} = control.value`);
  expect(config.objects[0].watch).toContain(`base_bound_${field}`);
  expect(bound.script).not.toContain('base_bound_');
  expect(normalizePreset(JSON.parse(JSON.stringify({...preset,objects:[bound]})))?.objects[0].baseBindings?.[field]).toBe('control.value');
  expect(setBaseBinding(bound,field,4).baseBindings?.[field]).toBeUndefined();
 }
});

test('base compilation retains inherit, states, behaviour, custom formulas, comments and event assignments',()=>{
 const {object}=setup();
 const script='// x = 200\nx = inherit + x_states + x_behaviour // authored\nsizeX = inherit * sizeX_states\non test {\n  x = 999\n}\ntext = "// x = keep"';
 const bound=setBaseBinding(setBaseBinding({...object,parentId:'parent',script},'x','mouse.x'),'sizeX','scale');
 const result=compileBaseBindings(bound);
 expect(result).toContain('x = (inherit + x_states + x_behaviour) + ((base_bound_x) - (100)) // authored');
 expect(result).toContain('sizeX = (inherit * sizeX_states) * ((base_bound_sizeX) / (2))');
 expect(result).toContain('on test {\n  x = 999\n}');
 expect(result).toContain('text = "// x = keep"');
 expect(result).toContain('// x = 200');
 expect(bound.script).toBe(script);
});

test('zero multiplicative base uses an explicit neutral fallback; a live source may still produce zero',()=>{
 const {object,preset}=setup();
 for(const field of ['sizeX','sizeY','opacity'] as const){
  const bound=setBaseBinding({...object,base:{...object.base,[field]:0}},field,'control.zero');
  expect(bound.base[field]).toBe(1);
  expect(compileBaseBindings(bound)).not.toContain('/ (0)');
  const malformed={...bound,base:{...bound.base,[field]:0}};
  expect(normalizePreset({...preset,objects:[malformed]})?.objects[0].base[field]).toBe(1);
 }
});

test('explicit numeric edits clear only edited bindings; reference-only binding edits are not detached',()=>{
 const {object}=setup();
 const bound=setBaseBinding(setBaseBinding(object,'x','position'),'rotation','angle');
 expect(clearEditedBaseBindings(bound,{x:100}).baseBindings).toEqual({rotation:'angle'});
 expect(clearChangedBaseBindings(bound,{...bound,base:{...bound.base,x:110}}).baseBindings).toEqual({rotation:'angle'});
 const replacement=setBaseBinding(bound,'x','new_position');
 expect(clearChangedBaseBindings(bound,replacement)).toBe(replacement);
});

test('gesture detaches a changed source around the live base, keeping states/behaviour out of the baked value',()=>{
 const {object,preset}=setup();
 const bound=setBaseBinding(setBaseBinding(object,'x','position'),'rotation','angle');
 const frame=neutralFrame({...preset,objects:[bound]});
 frame.vars={[bound.id]:{base_bound_x:500,base_bound_rotation:80}};
 // Frame x includes independent contributions. Bake only the watched base source.
 frame.objects[bound.id].x=460;
 const baked=bakeBaseGesture(bound,{...bound.base,x:110},frame);
 expect(baked.base.x).toBe(510);expect(baked.base.rotation).toBe(10);
 expect(baked.baseBindings).toEqual({rotation:'angle'});
 const child={...object,id:'child',parentId:bound.id,script:childScript(),base:{...object.base,x:200}};
 const moved=withBases([bound,child],[bound.id],()=>baked.base);
 expect(moved[1].base.x).toBe(610);
 const scale=setBaseBinding(object,'sizeX','scale');
 frame.vars={[object.id]:{base_bound_sizeX:6}};
 expect(bakeBaseGesture(scale,{...scale.base,sizeX:4},frame).base.sizeX).toBe(12);
});

test('bound layer uses core order rather than the old literal script layer',()=>{
 const {object,preset}=setup();const bound=setBaseBinding(object,'layer','z_order');
 const frame=neutralFrame({...preset,objects:[bound]});frame.objects[bound.id].layer=42;
 expect(resolveLayer([bound],frame,bound)).toBe(42);
 expect(compileBaseBindings(bound)).toContain('layer = base_bound_layer');
 expect(baseBindingWatch(bound)).toEqual(['base_bound_layer']);
});

test('global renaming includes base sources but respects a shadowing local',()=>{
 const {object}=setup();const bound=setBaseBinding({...object,script:''},'rotation','angle');
 expect(renameGlobalInObjects([bound],'angle','turn').objects[0].baseBindings?.rotation).toBe('turn');
 expect(renameGlobalInObjects([{...bound,script:'angle = 4'}],'angle','turn').objects[0].baseBindings?.rotation).toBe('angle');
});

test('single and multi inspector expose all base fields via the shared searchable field',()=>{
 const {object}=setup();
 const html=renderToStaticMarkup(createElement(BaseValueField,{object:setBaseBinding(object,'x','position'),field:'x',label:'X',onCommit:()=>{}}));
 expect(html).toContain('position');expect(html).toContain('role="combobox"');expect(html).not.toContain('parameter-search-button');
 const inspector=readFileSync('src/components/Inspector.tsx','utf8');
 expect(inspector.match(/<BaseValueField/g)).toHaveLength(2);
 for(const file of ['src/engine/useRigEngine.ts','src/engine/preset.ts'])expect(readFileSync(file,'utf8')).toContain('compileBaseBindings(object');
});
