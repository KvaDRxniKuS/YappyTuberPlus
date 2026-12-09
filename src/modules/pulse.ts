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

/** Pure reference shape for an idle scope; never advances a runtime clock. */
export function pulseReference(module:ModuleInstance){
 const c=pulseConfig([{...module,enabled:true}])[0],tau=2*Math.PI;
 const duration=Math.min(20,Math.max(.1,c.frequency?2/c.frequency:2));
 const bound=Math.abs(c.amplitude)*(1+c.amplitudeNoise)||1;
 const points=Array.from({length:401},(_,i)=>{
  const time=i/400*duration;let integral=0,noise=0;
  for(const [j,[speed,weight]] of [[1,.5],[1.731,.3],[2.417,.2]].entries()){
   const raw=Math.sin(c.seed+j*13.7)*43758.5453123;
   const phase=(((raw%1)+1)%1*2-1)*tau,w=Math.max(.001,c.noiseFrequency)*speed*tau;
   integral+=weight*(Math.sin(w*time+phase)-Math.sin(phase))/w;noise+=weight*Math.sin(w*time+phase);
  }
  const cycles=c.frequency*(time+c.frequencyNoise*integral)+c.phase/360,p=((cycles%1)+1)%1;
  const v=c.wave==='linear'?2*p-1:c.wave==='triangle'?1-4*Math.abs(p-.5):c.wave==='square'?(p<c.duty?1:-1):Math.sin(cycles*tau);
  const u=Math.max(0,Math.min(1,(v+1)/2)),power=Math.abs(c.curve)<.001?1:Math.min(20,Math.abs(c.curve));
  const shaped=c.curve<0?1-(1-u)**power:u**power;
  const value=c.amplitude*(1+c.amplitudeNoise*noise)*(2*shaped-1)*(c.invert?-1:1);
  return `${i},${60-value/bound*49}`;
 }).join(' ');
 return {points,bound,hasBindings:Object.keys(c.bindings).length>0};
}
