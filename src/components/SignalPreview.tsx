import {pulseReference} from "../modules/pulse";
import {useEffect,useMemo,useRef,type RefObject} from 'react';
import type {ModuleInstance,RigFrame} from '../types';
import {onFrameProduced,createOnDemandLoop} from '../engine/frameSignal';
import {SignalHistory} from '../modules/signalHistory';

/** Scope of the shared engine output, never a second oscillator simulation. */
export function SignalPreview({module,frame,frameRef}:{module:ModuleInstance;frame?:RigFrame|null;frameRef?:RefObject<RigFrame|null>}){
 const reference=useMemo(()=>pulseReference(module),[module]);
 const ghost=useRef<SVGPolylineElement>(null);
 const line=useRef<SVGPolylineElement>(null),dot=useRef<SVGCircleElement>(null),output=useRef<HTMLOutputElement>(null);
 const history=useRef(new SignalHistory());
 const requestDraw=useRef<(()=>void)|null>(null);
 const latest=useRef(frame);latest.current=frame;
 const name=module.name;
 useEffect(()=>{
  history.current=new SignalHistory();
  const draw=()=>{
   const f=frameRef?.current??latest.current;
   const value=f?.pulses?.[`${name}.value`];
   if(!f||typeof value!=='number'||!Number.isFinite(value)){
    history.current=new SignalHistory();
    line.current?.setAttribute('points','');ghost.current?.setAttribute('visibility','visible');dot.current?.setAttribute('visibility','hidden');
    if(output.current)output.current.textContent='Нет кадра сигнала';return;
   }
   const points=history.current.push(f.time,value);
   ghost.current?.setAttribute('visibility',points.length>1?'hidden':'visible');
   if(line.current)line.current.setAttribute('points',points.map(p=>`${p.x},${p.y}`).join(' '));
   const last=points.at(-1);
   if(last&&dot.current){dot.current.setAttribute('cx',String(last.x));dot.current.setAttribute('cy',String(last.y));dot.current.setAttribute('visibility','visible');}
   if(output.current)output.current.textContent=value.toFixed(3);
  };
  const loop=createOnDemandLoop(draw);
  requestDraw.current=loop.request;
  const off=onFrameProduced(loop.request);
  draw();
  return()=>{off();loop.stop();requestDraw.current=null;};
 },[name,frameRef,module.enabled]);
 // Also redraw from snapshots: useful for native delivery and initially empty refs.
 useEffect(()=>{requestDraw.current?.();},[frame,frameRef,name]);
 return <figure className="signal-preview"><figcaption><span>Генератор сигнала · последние 4 с</span><output ref={output}>Нет сигнала</output></figcaption><svg viewBox="0 0 400 120" preserveAspectRatio="none" role="img" aria-label="Сигнал общего движка в реальном времени"><path d="M0 60H400 M399 8V112" stroke="#596470" strokeDasharray="3 5" opacity=".4"/><polyline ref={ghost} points={reference.points} stroke="#718f87" strokeDasharray="4 4" strokeWidth="1" fill="none"/><polyline ref={line} stroke="#8ad5bf" strokeWidth="1.5" fill="none"/><circle ref={dot} r="3" fill="#8ad5bf" visibility="hidden"/></svg><small>Сигнал движется справа налево; точка справа — текущее значение. Масштаб по вертикали автоматический. Пунктир без истории — форма по настройкам{reference.hasBindings?' (без снимка переменных)':''}.</small></figure>;
}
