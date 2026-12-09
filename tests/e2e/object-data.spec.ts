import {setBaseBinding} from "../../src/engine/baseBindings";
import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';
import {createDemoPreset} from '../../src/data/demoPreset';
import {neutralFrame} from '../../src/engine/frame';
import {engineStructure,normalizePreset,makeLight,makeText,makeMedia} from '../../src/engine/preset';
import {OBJECT_DATA_FIELDS,normalizeDataBindings,objectDataName,objectDataScript,readObjectData,resolveObjectData,setObjectData,clearObjectDataBindings} from '../../src/engine/objectData';
import {ObjectDataField} from '../../src/components/ObjectDataField';
import {DEFAULT_LIGHT,DEFAULT_MATERIAL} from '../../src/types';
import {DEFAULT_TEXT} from '../../src/render/text';
import {writeMaskBlock} from '../../src/engine/maskScript';
import {renameGlobalInObjects} from '../../src/engine/rename';
import {normalizeEnvironment} from '../../src/render/material';
import {defaultShape} from '../../src/render/shape';
import {defaultMask} from '../../src/render/shape';

function setup(){
 const preset=createDemoPreset();
 const object={...preset.objects[0] as const,light:{...DEFAULT_LIGHT},normal:{src:'asset:normal',strength:100,animate:false},material:structuredClone(DEFAULT_MATERIAL),text:{...DEFAULT_TEXT},media:makeMedia('media','media',{},100,100,0,0).media,mask:defaultMask(),shape:defaultShape(100,100)};
 object.script=writeMaskBlock(object.script,object.mask);
 return {preset:{...preset,objects:[object]},object};
}

test('allowlisted data fields preserve numeric fallback, resolve each frame, and clear independently',()=>{
 for(const path of Object.keys(OBJECT_DATA_FIELDS) as (keyof typeof OBJECT_DATA_FIELDS)[]){
  const {preset,object}=setup();
  const fallback=readObjectData(object,path);
  const bound=setObjectData(object,path,'control.value');
  expect(readObjectData(bound,path),path).toBe(fallback);
  const project={...preset,objects:[bound]},frame=neutralFrame(project);
  frame.vars={[bound.id]:{[objectDataName(path)]:.75}};
  const resolved=resolveObjectData(project,frame).objects[0];
  const [min,max]=OBJECT_DATA_FIELDS[path];
  const expected=Math.max(min,Math.min(max,.75));
  expect(readObjectData(resolved,path),path).toBe(path==='media.voices'?Math.round(expected):expected);
  expect(readObjectData(project.objects[0],path),path).toBe(fallback);
  expect(setObjectData(bound,path,.75).dataBindings?.[path],path).toBeUndefined();
  frame.vars[bound.id][objectDataName(path)]=NaN;
  expect(resolveObjectData(project,frame)).toBe(project);
 }
});

test('runtime script and watch are generated without altering authored script',()=>{
 const {preset,object}=setup();
 const bound=setObjectData(setObjectData(object,'material.ior','control.ior'),'normal.strength','strength');
 const structure=JSON.parse(engineStructure({...preset,objects:[bound]}));
 expect(bound.script).not.toContain('object_data_');
 expect(structure.objects[0].script).toContain('object_data_material_ior = control.ior');
 expect(structure.objects[0].watch).toEqual(expect.arrayContaining(['object_data_material_ior','object_data_normal_strength']));
 expect(objectDataScript(bound)).toContain('object_data_normal_strength = strength');
});

test('bindings survive normalization and mask literals survive save/load',()=>{
 const preset=createDemoPreset();
 const light=makeLight('light','Light',100,100);
 const text=makeText('text','Text',{},200,100,0,0);
 let masked={...text,mask:defaultMask()};masked.script=writeMaskBlock(masked.script,masked.mask);
 const objects=[setObjectData(light,'light.radius','radius'),setObjectData(text,'text.size','font_size'),setObjectData(masked,'mask.feather',12)];
 const restored=normalizePreset(JSON.parse(JSON.stringify({...preset,objects})))!;
 expect(restored.objects[0].dataBindings).toEqual({'light.radius':'radius'});
 expect(restored.objects[1].dataBindings).toEqual({'text.size':'font_size'});
 expect(restored.objects[2].mask?.feather).toBe(12);
 expect(normalizeDataBindings({'__proto__.polluted':'input.value','light.radius':'x = 3','text.size':'valid.source'})).toEqual({'text.size':'valid.source'});
});

test('live light radius has matching bounds and missing snapshots retain fallback',()=>{
 const preset=createDemoPreset(),light=setObjectData(makeLight('light','Light',0,0),'light.radius','radius');
 const project={...preset,objects:[light]},frame=neutralFrame(project);
 expect(resolveObjectData(project,frame)).toBe(project);
 frame.vars={light:{object_data_light_radius:123}};
 const object=resolveObjectData(project,frame).objects[0];
 expect(object.width).toBe(246);expect(object.height).toBe(246);
 expect(setObjectData(light,'light.radius',50).width).toBe(100);
});

test('shared searchable control displays a bound source instead of a separate variable setting',()=>{
 const {object}=setup();
 const html=renderToStaticMarkup(createElement(ObjectDataField,{object:setObjectData(object,'text.size','font_size'),path:'text.size',label:'Размер',onChange:()=>{}}));
 expect(html).toContain('font_size');expect(html).toContain('role="combobox"');expect(html).not.toContain('parameter-search-button');
});

test('real bundled WASM computes watched object data from local and module sources on successive ticks',async()=>{
 const {instance}=await WebAssembly.instantiate(readFileSync('public/rig_core.wasm'),{});
 const {rig_alloc,rig_free,rig_call,memory}=instance.exports as unknown as {rig_alloc:(n:number)=>number;rig_free:(p:number,n:number)=>void;rig_call:(p:number,n:number)=>bigint;memory:WebAssembly.Memory};
 const call=(request:unknown)=>{
  const input=new TextEncoder().encode(JSON.stringify(request)),pointer=rig_alloc(input.length);
  new Uint8Array(memory.buffer,pointer,input.length).set(input);
  const packed=rig_call(pointer,input.length);rig_free(pointer,input.length);
  const p=Number(packed&0xffffffffn),n=Number(packed>>32n);
  const result=JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer,p,n)));rig_free(p,n);return result;
 };
 const preset=createDemoPreset();
 let object=makeText('label','Label',{},200,100,0,0);
 object={...object,script:'font_size = control.value * 2'};
 object=setBaseBinding(setObjectData(object,'text.size','font_size'),'x','control.value');
 const project={...preset,objects:[object],modules:[],globals:''};
 const config=JSON.parse(engineStructure(project));
 config.objects[0]={...config.objects[0],base:object.base,pivot:object.pivot};
 const created=call({op:'create',config});
 test.skip(!created.ok&&String(created.error).includes('unknown variant `text`'),'Bundled WASM predates text/locals/watch; rebuild current rig-core to run this integration test.');
 expect(created.ok,JSON.stringify(created)).toBe(true);
 for(const [now,value] of [[.016,20],[.032,40]]){
  const result=call({op:'tick',handle:created.handle,now,inputs:{values:{'control.value':value},signals:{}},paused:false,resetClock:now===.016});
  expect(result.ok,JSON.stringify(result)).toBe(true);
  expect(result.frame.vars?.label?.object_data_text_size).toBe(value*2);
  expect(result.frame.objects.label.x+object.base.x).toBe(value);
  expect(resolveObjectData(project,result.frame).objects[0].text?.size).toBe(value*2);
 }
});


test('global environment binding roundtrips, compiles and resolves without local object scope',()=>{
 const {preset}=setup();
 const environment=normalizeEnvironment({color:'#ffffff',level:30,levelSource:'ambient.level'});
 const project={...preset,environment};
 expect(JSON.parse(engineStructure(project)).globals).toContain('environment_data_level = ambient.level');
 expect(normalizePreset(JSON.parse(JSON.stringify(project)))?.environment?.levelSource).toBe('ambient.level');
 const frame=neutralFrame(project);frame.globals.environment_data_level=250;
 expect(resolveObjectData(project,frame).environment?.level).toBe(200);
 expect(project.environment.level).toBe(30);
 expect(normalizeEnvironment({...environment,levelSource:undefined}).levelSource).toBeUndefined();
});

test('global rename and explicit reset include render bindings, respecting local shadowing',()=>{
 const {object}=setup();
 const bound=setObjectData(setObjectData({...object,script:''},'material.ior','amount'),'normal.strength','other');
 expect(renameGlobalInObjects([bound],'amount','reflectivity').objects[0].dataBindings).toEqual({'material.ior':'reflectivity','normal.strength':'other'});
 expect(renameGlobalInObjects([{...bound,script:'amount = 2'}],'amount','reflectivity').objects[0].dataBindings?.['material.ior']).toBe('amount');
 expect(clearObjectDataBindings(bound,'material').dataBindings).toEqual({'normal.strength':'other'});
});

test('bound media defaults use a neutral core multiplier rather than multiplying the fallback twice',()=>{
 const preset=createDemoPreset();
 const media=setObjectData(setObjectData(makeMedia('media','Media',{speed:2,volume:.25},100,100,0,0),'media.speed','rate'),'media.volume','loudness');
 const config=JSON.parse(engineStructure({...preset,objects:[media]}));
 expect(config.objects[0].media.speed).toBe(1);expect(config.objects[0].media.volume).toBe(1);
 expect(media.media?.speed).toBe(2);expect(media.media?.volume).toBe(.25);
 const hook=readFileSync('src/engine/useRigEngine.ts','utf8');
 expect(hook).toContain('objectDataScript(object)');expect(hook).toContain('objectDataEntries(object)');
 for(const file of ['src/components/Scene.tsx','src/overlay/OverlayApp.tsx'])expect(readFileSync(file,'utf8')).toContain('resolveObjectData(');
});
