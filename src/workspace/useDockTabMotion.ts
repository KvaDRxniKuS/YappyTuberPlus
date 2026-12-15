import {useLayoutEffect,useRef,type RefObject} from 'react';

type Position={element:HTMLElement;left:number;top:number;header:HTMLElement|null;scrollLeft:number;width:number;height:number};
/** FLIP is presentation only: React commits order and panel ownership first.
 * Keep just one animation per tab; interrupted moves start at the visual position.
 */
export function useDockTabMotion(root:RefObject<HTMLElement|null>,order:string,selector='[data-dock-tab]',motion='tabMove',dropOrigin?:RefObject<{id:string;left:number;top:number;expires:number}|null>){
 const previous=useRef(new Map<string,Position>());
 const running=useRef(new Map<HTMLElement,Animation>());
 useLayoutEffect(()=>{
  const host=root.current;if(!host)return;
  const style=getComputedStyle(document.documentElement);
  const duration=Number.parseFloat(style.getPropertyValue(`--editor-motion-${motion}-duration`)||style.getPropertyValue('--editor-motion-duration'));
  const enabled=duration>0&&document.documentElement.dataset.editorMotion!=='off'&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
  const origins=new Map<string,{left:number;top:number}>();
  for(const [id,old] of previous.current){
   // The old element can have been reparented/replaced during docking.
   const transform=old.element.isConnected?getComputedStyle(old.element).transform:'none';
   const matrix=transform==='none'?null:new DOMMatrixReadOnly(transform);
   origins.set(id,{left:old.left+(matrix?.m41??0)-((old.header?.scrollLeft??0)-old.scrollLeft),top:old.top+(matrix?.m42??0)});
  }
  const drop=dropOrigin?.current;if(drop&&performance.now()<drop.expires&&origins.has(drop.id))origins.set(drop.id,{left:drop.left,top:drop.top});if(dropOrigin)dropOrigin.current=null;
  for(const animation of running.current.values())animation.cancel();
  running.current.clear();
  const next=new Map<string,Position>();
  for(const element of host.querySelectorAll<HTMLElement>(selector)){
   const id=(element.dataset.dockTab??element.dataset.dockNode)!,rect=element.getBoundingClientRect();
   const header=element.closest<HTMLElement>('.dock-tabs');
   next.set(id,{element,left:rect.left,top:rect.top,header,scrollLeft:header?.scrollLeft??0,width:rect.width,height:rect.height});
   const from=origins.get(id);if(!enabled||!from||typeof element.animate!=='function')continue;
   const dx=from.left-rect.left,dy=from.top-rect.top;
   if(Math.abs(dx)<.5&&Math.abs(dy)<.5&&(motion!=='panelMove'||Math.abs((previous.current.get(id)?.width??rect.width)-rect.width)<.5&&Math.abs((previous.current.get(id)?.height??rect.height)-rect.height)<.5))continue;
   const old=previous.current.get(id),scale=motion==='panelMove'&&old?` scale(${old.width/Math.max(1,rect.width)}, ${old.height/Math.max(1,rect.height)})`:'';
   const animation=element.animate([{transformOrigin:'top left',transform:`translate(${dx}px, ${dy}px)${scale}`},{transform:'translate(0px, 0px)'}],{duration,easing:style.getPropertyValue(`--editor-motion-${motion}-easing`).trim()||'ease-in-out'});
   running.current.set(element,animation);
   const clear=()=>{if(running.current.get(element)===animation)running.current.delete(element);};
   animation.onfinish=clear;animation.oncancel=clear;
  }
  previous.current=next;
 },[root,order,selector,motion,dropOrigin]);
 useLayoutEffect(()=>{
  const cancel=()=>{for(const animation of running.current.values())animation.cancel();running.current.clear();};
  // A preference change interrupts ongoing motion immediately, not on next drop.
  const observer=new MutationObserver(cancel);observer.observe(document.documentElement,{attributes:true,attributeFilter:['data-editor-motion','style']});
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');reduced.addEventListener('change',cancel);
  return ()=>{observer.disconnect();reduced.removeEventListener('change',cancel);cancel();previous.current.clear();};
 },[]);
}
