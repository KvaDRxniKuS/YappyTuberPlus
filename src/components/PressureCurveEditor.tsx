import {useRef} from 'react';
import {defaultPressureCurve,movePressureKnot,pressureResponse,type PressureCurve} from '../engine/brushPressure';
export function PressureCurveEditor({value,onChange,disabled=false,pressure=0}:{pressure?:number;value:PressureCurve;onChange:(v:PressureCurve)=>void;disabled?:boolean}){
 const drag=useRef<number|null>(null);
 return <fieldset className="pressure-curve" disabled={disabled}><legend>Кривая усилия · 3 точки</legend>
  <svg preserveAspectRatio="none" viewBox="0 0 240 130" aria-label="Кривая нажима пера" onPointerMove={e=>{if(drag.current===null||disabled)return;const r=e.currentTarget.getBoundingClientRect();onChange(movePressureKnot(value,drag.current,(e.clientX-r.left)/r.width,(1-(e.clientY-r.top)/r.height)));}} onPointerUp={()=>{drag.current=null;}} onPointerCancel={()=>{drag.current=null;}} onLostPointerCapture={()=>{drag.current=null;}}>
   <rect className="pressure-live-fill" x="0" y="0" width={Math.max(0,Math.min(1,pressure))*240} height="130" fill="#82d5c1" opacity=".18"/>
   <circle cx={pressure*240} cy={(1-pressureResponse(pressure,value))*130} r="4" fill="#f0d77a"/>
   <path d="M 0 130 L 240 0 M 60 0 V 130 M 120 0 V 130 M 180 0 V 130 M 0 65 H 240" className="pressure-grid"/>
   <polyline points={[{x:0,y:0},...value,{x:1,y:1}].map(p=>`${p.x*240},${(1-p.y)*130}`).join(' ')} fill="none" stroke="#82d5c1" strokeWidth="2"/>
   {value.map((p,i)=><circle key={i} cx={p.x*240} cy={(1-p.y)*130} r="6" role="slider" tabIndex={disabled?-1:0} aria-label={`Усилие: точка ${i+1}`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(p.y*100)} onPointerDown={e=>{if(disabled)return;e.preventDefault();drag.current=i;e.currentTarget.ownerSVGElement!.setPointerCapture(e.pointerId);}} onKeyDown={e=>{if(disabled)return;const deltas:Record<string,[number,number]>={ArrowLeft:[-.02,0],ArrowRight:[.02,0],ArrowUp:[0,.02],ArrowDown:[0,-.02]};const d=deltas[e.key];if(d){e.preventDefault();e.stopPropagation();onChange(movePressureKnot(value,i,p.x+d[0],p.y+d[1]));}}}/>)}
  </svg>
  <div className="pressure-curve-caption"><span>Нажим → сила</span><button type="button" onClick={()=>onChange(defaultPressureCurve())}>Сбросить</button></div>
 </fieldset>;
}
