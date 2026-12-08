import type {ModuleInstance} from '../types';
const num=(v:unknown,d:number)=>typeof v==='number'&&Number.isFinite(v)?v:d;
export function pulseConfig(modules:ModuleInstance[]){return modules.filter(m=>m.enabled&&m.type==='oscillator').map(m=>({
 bindings:Object.fromEntries(['frequency','amplitude','offset','phase','curve','amplitudeNoise','frequencyNoise','noiseFrequency','seed','duty'].filter(key=>typeof m.config[key]==='string'&&/^[A-Za-z_]\w*(?:\.[A-Za-z_]\w*){0,2}$/.test(String(m.config[key]))).map(key=>[key,String(m.config[key])])),
 curve:num(m.config.curve,1),invert:m.config.invert===true,
 name:m.name,wave:['sine','linear','triangle','square'].includes(String(m.config.wave))?String(m.config.wave):'sine',
 frequency:Math.max(0,num(m.config.frequency,1)),amplitude:num(m.config.amplitude,1),offset:num(m.config.offset,0),phase:num(m.config.phase,0),
 amplitudeNoise:Math.max(0,Math.min(1,num(m.config.amplitudeNoise,0))),frequencyNoise:Math.max(0,Math.min(1,num(m.config.frequencyNoise,0))),
 noiseFrequency:Math.max(.001,num(m.config.noiseFrequency,1)),seed:num(m.config.seed,1),duty:Math.max(.001,Math.min(.999,num(m.config.duty,.5))),
}));}
export function pulseInputs(module:ModuleInstance){const c=pulseConfig([{...module,enabled:true}])[0],amp=Math.abs(c.amplitude)*(1+c.amplitudeNoise);return [{name:'value',label:'Сигнал',min:c.offset-amp,max:c.offset+amp,step:.01,kind:'level' as const}];}
