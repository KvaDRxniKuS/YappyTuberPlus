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
