import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {moduleConfigRange,moduleConfigSnapshot,resolveModuleConfigs,setModuleConfigValue,moduleConfigWatch,renameModuleConfigGlobal} from '../../src/modules/configBindings';
import {createDemoPreset} from '../../src/data/demoPreset';
import {normalizePreset,engineStructure} from '../../src/engine/preset';
import {neutralFrame} from '../../src/engine/frame';
import type {ModuleInstance} from '../../src/types';
const module=(type:string,name=type):ModuleInstance=>({name,type,source:'live',enabled:true,config:{gain:1,attack:70,release:220,threshold:-43,gate:-50,contrast:3,offsetX:0,offsetY:0}});

test('continuous microphone, viseme and pointer settings resolve from one previous snapshot with finite clamps',()=>{
 const cases=[['loudness','gain',8],['loudness','threshold',0],['loudness','attack',1000],['loudness','release',2000],['viseme','gate',0],['viseme','contrast',8],['mouse','offsetX',1],['mouse','offsetY',1]] as const;
 for(const [type,key,max] of cases){
  const bound=setModuleConfigValue(module(type),key,'control.value');
  const snapshot=moduleConfigSnapshot([bound],null,{'control.value':10000});
  expect(resolveModuleConfigs([bound],snapshot)[0].config[key],key).toBe(max);
  expect(bound.config[key]).not.toBe(10000);
  expect(moduleConfigSnapshot([bound],null,{'control.value':NaN})).toEqual({});
  expect(setModuleConfigValue(bound,key,.5).configBindings?.[key]).toBeUndefined();
 }
});

test('module binding cannot change capture resources or execute expressions',()=>{
 const mic=module('loudness');
 for(const field of ['deviceId','processing','port','monitor'])expect(moduleConfigRange(mic,field)).toBeUndefined();
 expect(setModuleConfigValue(mic,'gain','x = 5')).toBe(mic);
 expect(setModuleConfigValue(mic,'deviceId','other')).toBe(mic);
});

test('global, watched local, time and prior input sources resolve; absent values retain config fallback',()=>{
 const preset=createDemoPreset(),object=preset.objects[0],frame=neutralFrame(preset);
 frame.globals.boost=3;frame.vars={[object.id]:{filter_ms:150}};
 frame.time=.75;
 let mic=setModuleConfigValue(module('loudness'),'gain','boost');
 mic=setModuleConfigValue(mic,'attack',`${object.id}.filter_ms`);
 mic=setModuleConfigValue(mic,'release','time');
 mic=setModuleConfigValue(mic,'threshold','missing');
 const resolved=resolveModuleConfigs([mic],moduleConfigSnapshot([mic],frame,{}))[0];
 expect(resolved.config.gain).toBe(3);expect(resolved.config.attack).toBe(150);expect(resolved.config.release).toBe(.75);expect(resolved.config.threshold).toBe(-43);
 expect(moduleConfigWatch([mic],object.id)).toEqual(['filter_ms']);
 expect(JSON.parse(engineStructure({...preset,modules:[mic]})).objects[0].watch).toContain('filter_ms');
});

test('config bindings roundtrip and rename without changing numeric fallbacks or resource settings',()=>{
 const preset=createDemoPreset(),mic=setModuleConfigValue(module('loudness'),'gain','boost');
 mic.config.deviceId='device-A';
 const restored=normalizePreset(JSON.parse(JSON.stringify({...preset,modules:[mic]})))!;
 expect(restored.modules[0].configBindings?.gain).toBe('boost');
 expect(restored.modules[0].config.gain).toBe(1);
 const renamed=renameModuleConfigGlobal([mic],'boost','volume')[0];
 expect(renamed.configBindings?.gain).toBe('volume');expect(renamed.config.deviceId).toBe('device-A');
 const hook=readFileSync('src/hooks/useModuleInputs.ts','utf8');
 expect(hook).toContain('current.setSettings(module.name, module.config)');
 expect(hook).toContain('module.config.deviceId, module.config.processing');
 expect(hook).toContain('moduleConfigSnapshot(authoredModules');
 expect(readFileSync('src/components/ModulesPanel.tsx','utf8')).toContain('binding={module.configBindings?.[field.key]}');
});
