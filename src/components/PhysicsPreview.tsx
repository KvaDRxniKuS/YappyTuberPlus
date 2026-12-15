import {useEffect,useRef,useState} from "react";
import {physicsPreview,physicsTest,physicsRestPose,type PhysicsChain} from "../modules/physics";

export function PhysicsPreview({chain,chainKey,testing,onTestingChange,selectedNode,onSelect}:{chain:PhysicsChain;chainKey:string;testing:boolean;onTestingChange:(enabled:boolean)=>void;selectedNode?:string|null;onSelect?:(name:string|null|undefined)=>void}) {
 const [size,setSize]=useState({width:500,height:360});
 const [camera,setCamera]=useState({x:0,y:150,scale:1});
 const [localSelected,setLocalSelected]=useState<number[]>([]);
 const selected=onSelect?(selectedNode===undefined?[]:[selectedNode===null?0:chain.nodes.findIndex(n=>n.name===selectedNode)+1]):localSelected;
 const select=(next:number[]|((previous:number[])=>number[]))=>{const value=typeof next==="function"?next(selected):next;setLocalSelected(value);const i=value[value.length-1];onSelect?.(i===undefined?undefined:i===0?null:chain.nodes[i-1]?.name);};
 const [box,setBox]=useState<{x:number;y:number;endX:number;endY:number}|null>(null);
 const [panning,setPanning]=useState(false);
 const svgRef=useRef<SVGSVGElement>(null);
 const drag=useRef<{id:number;x:number;y:number;mode:"pan"|"root"|"box";startX:number;startY:number;add:boolean}|null>(null);
 const live=physicsPreview.get(chainKey);
 const pose=live?.length===chain.nodes.length+1?live:physicsRestPose(chain);
 const parentIndex=(i:number)=>{const name=chain.nodes[i]?.parent;return name?chain.nodes.findIndex(n=>n.name===name)+1:0;};
 const point=(svg:SVGSVGElement,x:number,y:number)=>{
  const matrix=svg.getScreenCTM();return matrix?new DOMPoint(x,y).matrixTransform(matrix.inverse()):new DOMPoint();
 };
 useEffect(()=>{const svg=svgRef.current;if(!svg)return;const observer=new ResizeObserver(([entry])=>{const {width,height}=entry.contentRect;if(width>0&&height>0)setSize({width,height});});observer.observe(svg);return()=>observer.disconnect();},[]);
 // React wheel handlers are passive in some browser roots. A native non-passive
 // listener is necessary to prevent the surrounding module list from scrolling.
 useEffect(()=>{
  const svg=svgRef.current;if(!svg)return;
  const wheel=(e:WheelEvent)=>{e.preventDefault();e.stopPropagation();const p=point(svg,e.clientX,e.clientY);setCamera(c=>{const scale=Math.max(.1,Math.min(10,c.scale*Math.exp(-e.deltaY*.0015)));return {x:p.x-(p.x-c.x)*c.scale/scale,y:p.y-(p.y-c.y)*c.scale/scale,scale};});};
  svg.addEventListener("wheel",wheel,{passive:false});return()=>svg.removeEventListener("wheel",wheel);
 },[]);
 useEffect(()=>{if(!panning)return;const block=(e:WheelEvent)=>e.preventDefault();document.addEventListener("wheel",block,{passive:false,capture:true});return()=>document.removeEventListener("wheel",block,true);},[panning]);
 const cross=(x:number,y:number,angle:number,label:string,color:string,active=false)=><g transform={`translate(${x} ${y}) rotate(${angle})`} stroke={color} opacity={active?1:.28} strokeWidth={(active?1.5:1)/camera.scale} strokeDasharray={active?undefined:`${3/camera.scale} ${4/camera.scale}`} fill="none" pointerEvents="none"><title>{`${label}: ${angle.toFixed(1)}°`}</title><path d={`M ${-16/camera.scale} 0 H ${16/camera.scale} M 0 ${-12/camera.scale} V ${30/camera.scale}`}/><path d={`M ${-4/camera.scale} ${24/camera.scale} L 0 ${30/camera.scale} L ${4/camera.scale} ${24/camera.scale}`}/></g>;
 const finish=()=>{const d=drag.current;if(d?.mode==="box"&&box){const inside=(pose??[]).flatMap((p,i)=>p.x>=Math.min(box.x,box.endX)&&p.x<=Math.max(box.x,box.endX)&&p.y>=Math.min(box.y,box.endY)&&p.y<=Math.max(box.y,box.endY)?[i]:[]);select(prev=>d.add?[...new Set([...prev,...inside])]:inside);}drag.current=null;setBox(null);setPanning(false);};
 return <div className="physics-graph" tabIndex={-1} onPointerDownCapture={e=>{if(!(e.target as Element).closest('input,textarea,select,button'))e.currentTarget.focus({preventScroll:true});}} onKeyDown={e=>{if((e.ctrlKey||e.metaKey)&&e.code==='KeyA'&&!(e.target as Element).closest('input,textarea,select,[contenteditable=true]')){e.preventDefault();e.stopPropagation();select(Array.from({length:chain.nodes.length+1},(_,i)=>i));}}}>
  <div className="physics-actions"><button onClick={()=>setCamera({x:0,y:150,scale:1})}>Сбросить вид</button><small>Клик — выбрать звено · Колесо — масштаб · СКМ — панорама</small></div>
  <div className="physics-viewport"><label className="physics-xy-toggle"><input type="checkbox" checked={testing} onChange={e=>onTestingChange(e.target.checked)}/>Тест X/Y — тянуть основание</label>
  <svg ref={svgRef} viewBox={`${camera.x-size.width/2/camera.scale} ${camera.y-size.height/2/camera.scale} ${size.width/camera.scale} ${size.height/camera.scale}`} className="physics-preview" aria-label="Предпросмотр общей симуляции" onContextMenu={e=>e.preventDefault()}
   onPointerDown={e=>{
    if(e.button!==0&&e.button!==1)return;e.preventDefault();e.currentTarget.setPointerCapture(e.pointerId);
    const p=point(e.currentTarget,e.clientX,e.clientY);
    const nearest=(pose??[]).map((v,i)=>({i,d:Math.hypot(v.x-p.x,v.y-p.y)})).sort((a,b)=>a.d-b.d)[0];
    let hit=nearest&&nearest.d<=10/camera.scale?nearest.i:-1;
    if(hit<0){let best=8/camera.scale;chain.nodes.forEach((_,i)=>{const a=pose[parentIndex(i)],b=pose[i+1];if(!a||!b)return;const dx=b.x-a.x,dy=b.y-a.y,t=Math.max(0,Math.min(1,((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy||1)));const d=Math.hypot(p.x-a.x-t*dx,p.y-a.y-t*dy);if(d<best){best=d;hit=i+1;}});}
    const pan=e.button===1||e.altKey;
    if(!pan&&!e.shiftKey&&hit<0&&!e.ctrlKey&&!e.metaKey)select([]);
    if(!pan&&!e.shiftKey&&hit>=0){select(prev=>e.ctrlKey||e.metaKey?prev.includes(hit)?prev.filter(i=>i!==hit):[...prev,hit]:[hit]);if(!(testing&&hit===0&&!e.ctrlKey&&!e.metaKey))return;}
    const mode=pan?"pan":e.shiftKey?"box":testing&&hit===0?"root":"pan";
    drag.current={id:e.pointerId,x:e.clientX,y:e.clientY,mode,startX:p.x,startY:p.y,add:e.ctrlKey||e.metaKey};
    if(mode==="box")setBox({x:p.x,y:p.y,endX:p.x,endY:p.y});if(mode==="pan")setPanning(true);
   }}
   onPointerMove={e=>{const d=drag.current;if(!d||d.id!==e.pointerId)return;const p=point(e.currentTarget,e.clientX,e.clientY),previous=point(e.currentTarget,d.x,d.y);if(d.mode==="pan")setCamera(c=>({...c,x:c.x+previous.x-p.x,y:c.y+previous.y-p.y}));else if(d.mode==="box")setBox({x:d.startX,y:d.startY,endX:p.x,endY:p.y});else physicsTest.set(chainKey,{...(physicsTest.get(chainKey)??{rotation:0}),xyEnabled:true,x:p.x,y:p.y});d.x=e.clientX;d.y=e.clientY;}}
   onPointerUp={finish} onPointerCancel={()=>{drag.current=null;setBox(null);setPanning(false);}} onLostPointerCapture={()=>{drag.current=null;setBox(null);setPanning(false);}}>
   {cross(0,0,0,"Мировые оси", "#7891a0")}
   {pose&&<>
    {chain.nodes.map((n,i)=>{const a=pose[parentIndex(i)],b=pose[i+1];return a&&b?<line key={n.name} data-node={n.name} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={selected.includes(i+1)?"#b4a0ff":"#82d5c1"} strokeWidth={(selected.includes(i+1)?4:2)/camera.scale}/>:null;})}
    {cross(pose[0].x,pose[0].y,pose[0].angle,"Вращение основания","#ffcd7a",selected.includes(0))}
    {chain.nodes.map((n,i)=>{const parent=pose[parentIndex(i)];if(!parent)return null;const target=(n.restSpace==="parent"?parent.angle:0)+n.rest;const active=selected.includes(i+1);return <g key={n.name}>{cross(parent.x,parent.y,target,`Покой ${n.name}`,"#cc98f1",active)}<line x1={parent.x} y1={parent.y} x2={parent.x-Math.sin(target*Math.PI/180)*n.length} y2={parent.y+Math.cos(target*Math.PI/180)*n.length} stroke="#cc98f1" strokeDasharray={`${4/camera.scale} ${5/camera.scale}`} opacity={active?.75:.16} strokeWidth={1/camera.scale}/></g>;})}
    {pose.map((p,i)=><g key={i} role="button" tabIndex={0} aria-label={i?`Выбрать звено ${chain.nodes[i-1]?.name}`:"Выбрать основание"} onKeyDown={e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();select([i]);}}}><circle cx={p.x} cy={p.y} r={(i?4:6)/camera.scale} fill={i?"#dcebf3":"#ffcd7a"} stroke={selected.includes(i)?"#b4a0ff":"none"} strokeWidth={3/camera.scale}/><text x={p.x+9/camera.scale} y={p.y-8/camera.scale} fill="#cddfe8" fontSize={11/camera.scale}>{i?`${chain.nodes[i-1]?.name}: ${p.value.toFixed(2)}`:"основание"}</text></g>)}
   </>}
   {box&&<rect x={Math.min(box.x,box.endX)} y={Math.min(box.y,box.endY)} width={Math.abs(box.endX-box.x)} height={Math.abs(box.endY-box.y)} fill="#ac9aff22" stroke="#ac9aff" strokeWidth={1/camera.scale}/>}
  </svg></div><small>Жёлтый — основание · фиолетовый — покой звена. Выберите точку, чтобы подсветить её оси.</small>
 </div>;
}
