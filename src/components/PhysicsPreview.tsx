import {useRef,useState} from "react";
import {physicsPreview,physicsTest,type PhysicsChain} from "../modules/physics";

/** Read-only view of the engine snapshot. Camera gestures never advance physics. */
export function PhysicsPreview({chain,chainKey,testing}:{chain:PhysicsChain;chainKey:string;testing:boolean}) {
 const [camera,setCamera]=useState({x:0,y:150,scale:1});
 const drag=useRef<{id:number;x:number;y:number;pan:boolean}|null>(null);
 const pose=physicsPreview.get(chainKey);
 const point=(svg:SVGSVGElement,x:number,y:number)=>{
  const matrix=svg.getScreenCTM();return matrix?new DOMPoint(x,y).matrixTransform(matrix.inverse()):new DOMPoint();
 };
 const cross=(x:number,y:number,angle:number,label:string,color:string)=><g transform={`translate(${x} ${y}) rotate(${-angle})`} stroke={color} strokeWidth={1.5/camera.scale} fill="none"><title>{label}: {angle.toFixed(1)}°</title><path d={`M ${-16/camera.scale} 0 H ${16/camera.scale} M 0 ${-12/camera.scale} V ${30/camera.scale}`}/><path d={`M ${-4/camera.scale} ${24/camera.scale} L 0 ${30/camera.scale} L ${4/camera.scale} ${24/camera.scale}`}/></g>;
 return <div>
  <div className="physics-actions"><button onClick={()=>setCamera({x:0,y:150,scale:1})}>Сбросить вид</button><small>Колесо — масштаб · СКМ / Alt + drag — панорама{testing?" · ЛКМ — основание":" · ЛКМ — панорама"}</small></div>
  <svg viewBox={`${camera.x-250/camera.scale} ${camera.y-180/camera.scale} ${500/camera.scale} ${360/camera.scale}`} className="physics-preview" aria-label="Предпросмотр общей симуляции" onContextMenu={e=>e.preventDefault()}
   onWheel={e=>{e.preventDefault();const p=point(e.currentTarget,e.clientX,e.clientY);const scale=Math.max(.1,Math.min(10,camera.scale*Math.exp(-e.deltaY*.0015)));setCamera({x:p.x-(p.x-camera.x)*camera.scale/scale,y:p.y-(p.y-camera.y)*camera.scale/scale,scale});}}
   onPointerDown={e=>{if(e.button!==0&&e.button!==1)return;e.preventDefault();e.currentTarget.setPointerCapture(e.pointerId);drag.current={id:e.pointerId,x:e.clientX,y:e.clientY,pan:!testing||e.button===1||e.altKey};}}
   onPointerMove={e=>{const d=drag.current;if(!d||d.id!==e.pointerId)return;const p=point(e.currentTarget,e.clientX,e.clientY),previous=point(e.currentTarget,d.x,d.y);if(d.pan)setCamera(c=>({...c,x:c.x+previous.x-p.x,y:c.y+previous.y-p.y}));else physicsTest.set(chainKey,{...(physicsTest.get(chainKey)??{rotation:0}),x:p.x,y:p.y});d.x=e.clientX;d.y=e.clientY;}}
   onPointerUp={()=>{drag.current=null;}} onPointerCancel={()=>{drag.current=null;}} onLostPointerCapture={()=>{drag.current=null;}}>
   {cross(0,0,0,"Мировые оси", "#435b6b")}
   {pose&&<>
    <polyline points={pose.map(p=>`${p.x},${p.y}`).join(" ")} fill="none" stroke="#82d5c1" strokeWidth={2/camera.scale}/>
    {cross(pose[0].x,pose[0].y,pose[0].angle,"Вращение основания","#ffcd7a")}
    {chain.nodes.map((n,i)=>{const parent=pose[i];if(!parent)return null;const target=(n.restSpace==="parent"?parent.angle:0)+n.rest;return <g key={n.name}>{cross(parent.x,parent.y,target,`Покой ${n.name}`,"#cc98f1")}<line x1={parent.x} y1={parent.y} x2={parent.x+Math.sin(target*Math.PI/180)*n.length} y2={parent.y+Math.cos(target*Math.PI/180)*n.length} stroke="#cc98f1" strokeDasharray={`${4/camera.scale} ${5/camera.scale}`} opacity=".4" strokeWidth={1/camera.scale}/></g>;})}
    {pose.map((p,i)=><g key={i}><circle cx={p.x} cy={p.y} r={(i?4:6)/camera.scale} fill={i?"#dcebf3":"#ffcd7a"}/><text x={p.x+9/camera.scale} y={p.y-8/camera.scale} fill="#cddfe8" fontSize={11/camera.scale}>{i?`${chain.nodes[i-1]?.name}: ${p.value.toFixed(2)}`:"основание"}</text></g>)}
   </>}
  </svg><small>Жёлтый — вращение основания · фиолетовый — целевой угол покоя звена · пунктир — его целевое направление.</small>
 </div>;
}
