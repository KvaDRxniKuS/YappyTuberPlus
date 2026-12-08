import {test,expect} from '@playwright/test';
import {pulseConfig,pulseInputs} from '../../src/modules/pulse';
import {DEFAULT_BEHAVIOUR,isDefault} from '../../src/engine/behaviour';
import type {ModuleInstance} from '../../src/types';
const module=():ModuleInstance=>({name:'oscillator',type:'oscillator',enabled:true,config:{amplitude:2,offset:3,amplitudeNoise:.5}} as ModuleInstance);
test('pulse config and ranges include noisy amplitude and offset',()=>{
 expect(pulseInputs(module())[0]).toMatchObject({min:0,max:6,name:'value'});
 expect(pulseConfig([{...module(),enabled:false}])).toEqual([]);
 expect(pulseConfig([module()])[0]).toMatchObject({wave:'sine',frequency:1,noiseFrequency:1});
});
test('rotation source is not a default behaviour',()=>{
 expect(isDefault({...DEFAULT_BEHAVIOUR,rotationSource:'physics.tail.tip'})).toBe(false);
});

test('numeric signal settings can bind to variables without losing defaults',()=>{
 const m={...module(),config:{frequency:'speed',amplitude:'mouse.x',curve:-2,invert:true}};
 const config=pulseConfig([m])[0];expect(config.bindings).toEqual({frequency:'speed',amplitude:'mouse.x'});
 expect(config).toMatchObject({frequency:1,amplitude:1,curve:-2,invert:true});
});
test('signal parameter fields preserve source names when normalizing saved modules',async()=>{
 const {readFileSync}=await import('node:fs');
 const {normalizeDefinition,registerDefinitions}=await import('../../src/modules/registry');
 const {normalizeModules}=await import('../../src/engine/preset');
 const definition=normalizeDefinition(JSON.parse(readFileSync('public/modules/oscillator.json','utf8')))!;registerDefinitions([definition]);
 expect(definition.fields.find(f=>f.key==='frequency')?.type).toBe('parameter');
 const [restored]=normalizeModules([{...module(),config:{frequency:'speed',curve:-2,invert:true}}]);
 expect(restored.config).toMatchObject({frequency:'speed',curve:-2,invert:true});
 expect(pulseConfig([restored])[0].bindings.frequency).toBe('speed');
});

test('signal scope scrolls actual samples and resets on engine clock restart',async()=>{
 const {SignalHistory}=await import('../../src/modules/signalHistory');
 const history=new SignalHistory();
 expect(history.push(10,0)).toEqual([{x:399,y:60}]);
 const moved=history.push(11,1);
 expect(moved[0].x).toBeCloseTo(299.5);
 expect(moved[1]).toEqual({x:399,y:11});
 expect(history.push(11,2)).toHaveLength(2);
 expect(history.push(16,3)).toHaveLength(1);
 expect(history.push(0,0)).toEqual([{x:399,y:60}]);
 expect(history.push(1,NaN)).toEqual([]);
});
