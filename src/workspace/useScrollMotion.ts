import {motionProgress,type MotionCurve} from '../engine/editorPreferences';
import {useEffect} from 'react';
type ScrollRun={left:number;top:number;frame:number;vx:number;vy:number;last:number;};
const running=new Map<HTMLElement,ScrollRun>();
export function cancelScrollMotion(element?:HTMLElement){for(const [target,run] of running)if(!element||target===element){cancelAnimationFrame(run.frame);running.delete(target);}}
export function smoothScrollBy(element:HTMLElement,x:number,y:number){
 const duration=parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-scroll-duration'));
 if(document.documentElement.dataset.editorMotion==='off'||!duration||matchMedia('(prefers-reduced-motion: reduce)').matches){cancelScrollMotion(element);element.scrollLeft+=x;element.scrollTop+=y;return;}
 const old=running.get(element),left=Math.max(0,Math.min(element.scrollWidth-element.clientWidth,(old?.left??element.scrollLeft)+x)),top=Math.max(0,Math.min(element.scrollHeight-element.clientHeight,(old?.top??element.scrollTop)+y));
 cancelScrollMotion(element);const initialLeft=element.scrollLeft,initialTop=element.scrollTop,start=performance.now(),run:ScrollRun={left,top,frame:0,vx:old?.vx??0,vy:old?.vy??0,last:start};running.set(element,run);
 const style=getComputedStyle(document.documentElement),curve=(style.getPropertyValue('--editor-motion-scroll-curve').trim()||'in-out') as MotionCurve,power=Number(style.getPropertyValue('--editor-motion-scroll-power'))||3;
 const vx=run.vx,vy=run.vy;
 const position=(from:number,to:number,velocity:number,t:number)=>{if(!old)return from+(to-from)*motionProgress(t,curve,power);const t2=t*t,t3=t2*t;return (2*t3-3*t2+1)*from+(t3-2*t2+t)*duration*velocity+(-2*t3+3*t2)*to;};
 const step=(now:number)=>{if(!element.isConnected){running.delete(element);return;}const t=Math.min(1,(now-start)/duration),dt=Math.max(1,now-run.last),beforeX=element.scrollLeft,beforeY=element.scrollTop;element.scrollLeft=position(initialLeft,left,vx,t);element.scrollTop=position(initialTop,top,vy,t);run.vx=(element.scrollLeft-beforeX)/dt;run.vy=(element.scrollTop-beforeY)/dt;run.last=now;if(t<1)run.frame=requestAnimationFrame(step);else running.delete(element);};run.frame=requestAnimationFrame(step);
}
export function useScrollMotion(){useEffect(()=>{
 const wheel=(event:WheelEvent)=>{
  if(event.defaultPrevented||event.ctrlKey||(event.target as Element)?.closest('select,input[type=number]:focus,input[type=range],input[type=checkbox],canvas,.dock-tabs'))return;
  const horizontal=Math.abs(event.deltaX)>Math.abs(event.deltaY)||event.shiftKey;
  let element=event.target instanceof Element?event.target as HTMLElement:null;
  while(element&&element!==document.documentElement){
   const style=getComputedStyle(element),factor=event.deltaMode===1?16:event.deltaMode===2?(horizontal?element.clientWidth:element.clientHeight):1;
   const delta=(horizontal?(event.deltaX||event.deltaY):event.deltaY)*factor;
   const position=horizontal?element.scrollLeft:element.scrollTop,max=horizontal?element.scrollWidth-element.clientWidth:element.scrollHeight-element.clientHeight,overflow=horizontal?style.overflowX:style.overflowY;
   if(delta&&/auto|scroll/.test(overflow)&&max>0&&((delta<0&&position>0)||(delta>0&&position<max))){
    const duration=parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-scroll-duration'));
    if(duration>0&&document.documentElement.dataset.editorMotion!=='off'&&!matchMedia('(prefers-reduced-motion: reduce)').matches){event.preventDefault();smoothScrollBy(element,horizontal?delta:0,horizontal?0:delta);}
    return;
   }
   element=element.parentElement;
  }
 };
 const cancel=()=>cancelScrollMotion();document.addEventListener('wheel',wheel,{passive:false});document.addEventListener('pointerdown',cancel);document.addEventListener('keydown',cancel);document.addEventListener('dragstart',cancel);const observer=new MutationObserver(cancel);observer.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});
 return()=>{document.removeEventListener('wheel',wheel);document.removeEventListener('pointerdown',cancel);document.removeEventListener('keydown',cancel);document.removeEventListener('dragstart',cancel);observer.disconnect();cancel();};
 },[]);}
