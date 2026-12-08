import {useMemo} from 'react';
import type {ModuleInstance,RigFrame} from '../types';
import {pulseConfig} from '../modules/pulse';
/** Analytic chart only. Live value comes from the shared engine frame. */
export function SignalPreview({module,frame}:{module:ModuleInstance;frame?:RigFrame|null}){
 const c=pulseConfig([{...module,enabled:true}])[0];
 const sources:Record<string,number>={...frame?.globals,...frame?.pulses};
 for(const [id,vars] of Object.entries(frame?.vars??{}))for(const [name,value]of Object.entries(vars))sources[`${id}.${name}`]=value;
 const unresolved:string[]=[];
 for(const [field,source]of Object.entries(c.bindings)){const value=source==='time'?frame?.time:sources[source];if(typeof value==='number'&&Number.isFinite(value))(c as unknown as Record<string,unknown>)[field]=value;else unresolved.push(source);}
 c.frequency=Math.max(0,c.frequency);c.frequencyNoise=Math.max(0,Math.min(1,c.frequencyNoise));c.amplitudeNoise=Math.max(0,Math.min(1,c.amplitudeNoise));c.duty=Math.max(.001,Math.min(.999,c.duty));
 const data=useMemo(()=>{
  const duration=Math.min(20,Math.max(.1,c.frequency?2/c.frequency:2)),bound=Math.abs(c.amplitude)*(1+c.amplitudeNoise)||1;
  const value=(time:number)=>{
   let integral=0,noise=0;const rate=Math.max(.001,c.noiseFrequency),tau=2*Math.PI;
   for(const [i,[speed,weight]] of [[1,.5],[1.731,.3],[2.417,.2]].entries()){
    const raw=Math.sin(c.seed+i*13.7)*43758.5453123,hash=((raw%1)+1)%1*2-1,phase=hash*tau,w=rate*speed*tau;
    integral+=weight*(Math.sin(w*time+phase)-Math.sin(phase))/w;noise+=weight*Math.sin(w*time+phase);
   }
   const cycles=c.frequency*(time+c.frequencyNoise*integral)+c.phase/360,p=((cycles%1)+1)%1;
   const v=c.wave==='linear'?2*p-1:c.wave==='triangle'?1-4*Math.abs(p-.5):c.wave==='square'?(p<c.duty?1:-1):Math.sin(cycles*tau);
   const power=Math.abs(c.curve)<.001?1:Math.min(20,Math.abs(c.curve)),unit=Math.max(0,Math.min(1,(v+1)/2));
   const shaped=c.curve<0?1-(1-unit)**power:unit**power;
   return c.offset+c.amplitude*(1+c.amplitudeNoise*noise)*(2*shaped-1)*(c.invert?-1:1);
  };
  return {duration,bound,points:Array.from({length:401},(_,i)=>`${i},${60-(value(i/400*duration)-c.offset)/bound*49}`).join(' ')};
 },[JSON.stringify(c)]);
 const live=frame?.pulses?.[`${module.name}.value`];
 return <figure className="signal-preview"><figcaption><span>Генератор сигнала · {data.duration.toFixed(2)} с</span><output>{live===undefined?'Нет кадра':live.toFixed(3)}</output></figcaption><svg viewBox="0 0 400 120" preserveAspectRatio="none" role="img" aria-label="Форма генерируемого сигнала"><path d="M0 60H400 M200 8V112" stroke="#596470" strokeDasharray="3 5" opacity=".4"/><polyline points={data.points} stroke="#8ad5bf" strokeWidth="1.5" fill="none"/></svg><small>Предпросмотр формы{unresolved.length?` (нет снимка ${unresolved.join(", ")}: значения по умолчанию)`:""}; число справа — результат общего движка. Смещение {c.offset} · размах ±{data.bound.toFixed(2)}</small></figure>;
}
