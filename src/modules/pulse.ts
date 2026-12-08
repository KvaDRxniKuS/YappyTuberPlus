import type {ModuleInstance} from '../types';
const num=(v:unknown,d:number)=>typeof v==='number'&&Number.isFinite(v)?v:d;
export function pulseConfig(modules:ModuleInstance[]){return modules.filter(m=>m.enabled&&m.type==='oscillator').map(m=>({
 name:m.name,wave:['sine','linear','triangle','quadratic','cubic','square'].includes(String(m.config.wave))?String(m.config.wave):'sine',
 frequency:Math.max(0,num(m.config.frequency,1)),amplitude:num(m.config.amplitude,1),offset:num(m.config.offset,0),phase:num(m.config.phase,0),
 amplitudeNoise:Math.max(0,Math.min(1,num(m.config.amplitudeNoise,0))),frequencyNoise:Math.max(0,Math.min(1,num(m.config.frequencyNoise,0))),
 noiseFrequency:Math.max(.001,num(m.config.noiseFrequency,1)),seed:num(m.config.seed,1),duty:Math.max(.001,Math.min(.999,num(m.config.duty,.5))),
}));}
export function pulseInputs(module:ModuleInstance){const c=pulseConfig([{...module,enabled:true}])[0],amp=Math.abs(c.amplitude)*(1+c.amplitudeNoise);return [{name:'value',label:'Импульс',min:c.offset-amp,max:c.offset+amp,step:.01,kind:'level' as const}];}
