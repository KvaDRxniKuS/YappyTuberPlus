import {useEffect,useRef,useState} from 'react';
import {brushPressure,pressureResponse,type PressureCurve} from '../engine/brushPressure';
/** A dedicated input surface: pointer events here never reach the scene. */
export function PressureTester({curve}:{curve:PressureCurve}){
 const surface=useRef<HTMLDivElement>(null),[pressure,setPressure]=useState<number|null>(null);
 useEffect(()=>{const el=surface.current;if(!el)return;const raw=(event:PointerEvent)=>{if(event.pointerType==='pen')setPressure(brushPressure(event));};el.addEventListener('pointerrawupdate',raw as EventListener);return()=>el.removeEventListener('pointerrawupdate',raw as EventListener);},[]);
 const update=(event:React.PointerEvent<HTMLDivElement>)=>{event.stopPropagation();if(event.pointerType==='pen')setPressure(brushPressure(event));else setPressure(null);};
 return <div className="pressure-tester"><strong>Проверка нажима пера</strong><div ref={surface} className="pressure-test-surface" role="region" aria-label="Область проверки нажима пера" onPointerDown={event=>{event.preventDefault();update(event);try{event.currentTarget.setPointerCapture(event.pointerId);}catch{/* Synthetic events need not be active pointers. */}}} onPointerMove={update} onPointerUp={event=>{event.stopPropagation();setPressure(null);}} onPointerCancel={event=>{event.stopPropagation();setPressure(null);}}><span>Нажмите здесь пером — проект не изменится</span><div className="pressure-test-track" aria-hidden="true"><div style={{width:`${(pressure??0)*100}%`}}/></div><output aria-label="Нажим в тестовой области">{pressure===null?'Нет сигнала пера':`Нажим ${Math.round(pressure*100)}% · после кривой ${Math.round(pressureResponse(pressure,curve)*100)}%`}</output></div></div>;
}
