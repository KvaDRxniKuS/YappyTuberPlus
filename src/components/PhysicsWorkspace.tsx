import {usePanelState} from "../workspace/panelUi";
import {useRef,useState,type ReactNode,type PointerEvent} from 'react';

/** View-only dimensions: resizing must not modify the physics configuration. */
export function PhysicsWorkspace({canvas,children}:{canvas:ReactNode;children:ReactNode}){
 const [ratio,setRatio]=usePanelState("physics.ratio",42),[height,setHeight]=usePanelState("physics.height",460);
 const root=useRef<HTMLDivElement>(null);
 const drag=useRef<{id:number;axis:'width'|'height';y:number;height:number}|null>(null);
 const limitRatio=(v:number)=>setRatio(Math.max(25,Math.min(65,v)));
 const limitHeight=(v:number)=>setHeight(Math.max(280,Math.min(1400,v)));
 const handle=(axis:'width'|'height')=>({
  onPointerDown:(e:PointerEvent<HTMLDivElement>)=>{if(e.button!==0)return;e.preventDefault();e.currentTarget.setPointerCapture(e.pointerId);drag.current={id:e.pointerId,axis,y:e.clientY,height};},
  onPointerMove:(e:PointerEvent<HTMLDivElement>)=>{const d=drag.current;if(!d||d.id!==e.pointerId)return;e.preventDefault();if(d.axis==='height')limitHeight(d.height+e.clientY-d.y);else {const r=root.current!.getBoundingClientRect();limitRatio((r.right-e.clientX)/r.width*100);}},
  onPointerUp:()=>{drag.current=null;},onPointerCancel:()=>{drag.current=null;},onLostPointerCapture:()=>{drag.current=null;},
 });
 return <div className="physics-workspace-shell">
  <div ref={root} className="physics-workspace" style={{gridTemplateColumns:`minmax(0,${100-ratio}fr) 10px minmax(0,${ratio}fr)`,height}}>
   <div className="physics-canvas-pane">{canvas}</div>
   <div className="physics-width-handle" role="separator" tabIndex={0} aria-label="Ширина параметров физики" aria-orientation="vertical" aria-valuemin={25} aria-valuemax={65} aria-valuenow={Math.round(ratio)} {...handle('width')} onKeyDown={e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){e.preventDefault();limitRatio(ratio+(e.key==='ArrowLeft'?2:-2));}else if(e.key==='Home'){e.preventDefault();limitRatio(42);}}}/>
   {children}
  </div>
  <div className="physics-height-handle" role="separator" tabIndex={0} aria-label="Высота канвы физики" aria-orientation="horizontal" aria-valuemin={280} aria-valuemax={1400} aria-valuenow={height} {...handle('height')} onKeyDown={e=>{if(e.key==='ArrowUp'||e.key==='ArrowDown'){e.preventDefault();limitHeight(height+(e.key==='ArrowDown'?20:-20));}else if(e.key==='Home'){e.preventDefault();limitHeight(460);}}}/>
 </div>;
}
