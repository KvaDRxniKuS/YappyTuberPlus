import {useLayoutEffect,useRef,type RefObject} from 'react';

type Position={element:HTMLElement;left:number;top:number;header:HTMLElement|null;groupId:string|null;groupBox:{left:number;top:number;width:number;height:number}|null;tabs:string[];scrollLeft:number;width:number;height:number};
/** FLIP is presentation only: React commits order and panel ownership first.
 * Keep just one animation per tab; interrupted moves start at the visual position.
 */
export function useDockTabMotion(root:RefObject<HTMLElement|null>,order:string,selector='[data-dock-tab]',motion='tabMove'){
 const previous=useRef(new Map<string,Position>());
 const running=useRef(new Map<HTMLElement,Animation>());
 const cleanups=useRef(new Map<Animation,()=>void>());
 const cancelRunning=()=>{for(const animation of running.current.values()){cleanups.current.get(animation)?.();animation.cancel();}running.current.clear();};
 useLayoutEffect(()=>{
  const host=root.current;if(!host)return;
  const style=getComputedStyle(document.documentElement);
  const duration=Number.parseFloat(style.getPropertyValue(`--editor-motion-${motion}-duration`)||style.getPropertyValue('--editor-motion-duration'));
  const enabled=duration>0&&document.documentElement.dataset.editorMotion!=='off'&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
  const origins=new Map<string,{left:number;top:number;width:number;height:number}>(),flying=new Set<string>();
  for(const [id,old] of previous.current){
   // The old element can have been reparented/replaced during docking.
   const active=running.current.get(old.element),visual=(active?.effect as KeyframeEffect|null)?.target;
   if(visual instanceof HTMLElement&&visual.dataset.dockFlight==='true'){const rect=visual.getBoundingClientRect();origins.set(id,{left:rect.left,top:rect.top,width:rect.width,height:rect.height});flying.add(id);continue;}
   if(motion==='panelMove'&&active&&old.element.isConnected){const rect=old.element.getBoundingClientRect();origins.set(id,{left:rect.left,top:rect.top,width:rect.width,height:rect.height});continue;}
   const transform=old.element.isConnected?getComputedStyle(old.element).transform:'none';
   const matrix=transform==='none'?null:new DOMMatrixReadOnly(transform);
   const scrollLeft=old.header?.isConnected?old.header.scrollLeft:old.scrollLeft;
   origins.set(id,{left:old.left+(matrix?.m41??0)-(scrollLeft-old.scrollLeft),top:old.top+(matrix?.m42??0),width:old.width,height:old.height});
  }
  cancelRunning();
  const next=new Map<string,Position>();
  for(const element of host.querySelectorAll<HTMLElement>(selector)){
   const id=(element.dataset.dockAction?`action:${element.dataset.dockAction}`:element.dataset.dockTab??element.dataset.dockNode)!,rect=element.getBoundingClientRect();
   const header=element.closest<HTMLElement>('.dock-tabs'),group=header?.closest<HTMLElement>('[data-dock-node]'),groupRect=group?.getBoundingClientRect();
   const tabs=motion==='panelMove'?Array.from(element.querySelectorAll<HTMLElement>('[data-dock-tab]'),tab=>tab.dataset.dockTab!):[];
   next.set(id,{element,left:rect.left,top:rect.top,header,groupId:group?.dataset.dockNode??null,groupBox:groupRect?{left:groupRect.left,top:groupRect.top,width:groupRect.width,height:groupRect.height}:null,tabs,scrollLeft:header?.scrollLeft??0,width:rect.width,height:rect.height});
   // A split creates a new leaf id. Match its tab against the pre-drag leaf,
   // otherwise the live panel appears immediately at its destination.
   const source=motion==='panelMove'&&!previous.current.has(id)&&tabs.length?[...previous.current].find(([,position])=>tabs.some(tab=>position.tabs.includes(tab))):undefined;
   const old=previous.current.get(id)??source?.[1],from=origins.get(id)??(source&&origins.get(source[0]));
   if(!enabled||!from||typeof element.animate!=='function')continue;
   const dx=from.left-rect.left,dy=from.top-rect.top;
   if(Math.abs(dx)<.5&&Math.abs(dy)<.5&&Math.abs(from.width-rect.width)<.5&&Math.abs(from.height-rect.height)<.5)continue;
   const scale=old?` scale(${from.width/Math.max(1,rect.width)}, ${from.height/Math.max(1,rect.height)})`:'';
   // Cross-group tabs would be clipped by the destination header. Present an
   // inert snapshot above both headers while keeping the one live tab in place.
   const movedGroup=!!(old?.groupBox&&groupRect&&(['left','top','width','height'] as const).some(key=>Math.abs(old.groupBox![key]-groupRect[key])>.5));
   // A transformed panel would apply its FLIP on top of the tab's FLIP. An
   // independent snapshot keeps the tab in screen coordinates instead.
   const crossGroup=motion==='tabMove'&&!!(element.dataset.dockTab||element.dataset.dockAction)&&old?.header&&header&&(old.groupId!==(group?.dataset.dockNode??null)||flying.has(id)||movedGroup);
   let visual:HTMLElement=element,restore:(()=>void)|undefined;
   if(motion==='panelMove'){
    // Every moving leaf can extend beyond its new branch, not just a new
    // leaf. Branch overflow would otherwise cut the expanding area instantly.
    // Present each live leaf above the tree while its branch reserves space.
    const keys=['position','left','top','width','height','zIndex','pointerEvents'] as const;
    const saved=Object.fromEntries(keys.map(key=>[key,element.style[key]]));
    Object.assign(element.style,{position:'fixed',left:`${rect.left}px`,top:`${rect.top}px`,width:`${rect.width}px`,height:`${rect.height}px`,zIndex:source?'31':'30',pointerEvents:'none'});
    restore=()=>{for(const key of keys)element.style[key]=saved[key]??'';};
   }
   if(crossGroup){visual=old!.element.cloneNode(true) as HTMLElement;visual.inert=true;visual.setAttribute('aria-hidden','true');visual.dataset.dockFlight='true';visual.querySelectorAll('[id]').forEach(n=>n.removeAttribute('id'));Object.assign(visual.style,{position:'fixed',left:`${rect.left}px`,top:`${rect.top}px`,width:`${rect.width}px`,height:`${rect.height}px`,margin:'0',pointerEvents:'none',visibility:'visible',zIndex:'32'});document.body.appendChild(visual);const visibility=element.style.visibility;element.style.visibility='hidden';restore=()=>{visual.remove();element.style.visibility=visibility;};}
   // Panels must reflow at their current size: transforming a final-width
   // panel stretches text, canvases and controls during the entire transition.
   const frames:Keyframe[]=motion==='panelMove'
    ?[{left:`${from.left}px`,top:`${from.top}px`,width:`${from.width}px`,height:`${from.height}px`},{left:`${rect.left}px`,top:`${rect.top}px`,width:`${rect.width}px`,height:`${rect.height}px`}]
    :[{transformOrigin:'top left',transform:`translate(${dx}px, ${dy}px)${scale}`},{transform:'translate(0px, 0px)'}];
   const animation=visual.animate(frames,{duration,fill:'backwards',easing:style.getPropertyValue(`--editor-motion-${motion}-easing`).trim()||'ease-in-out'});
   running.current.set(element,animation);
   const clear=()=>{if(!cleanups.current.has(animation))return;cleanups.current.delete(animation);restore?.();if(running.current.get(element)===animation)running.current.delete(element);};
   cleanups.current.set(animation,clear);
   animation.onfinish=clear;animation.oncancel=clear;
  }
  previous.current=next;
 },[root,order,selector,motion]);
 // Layout can change between commits (resizing, fonts or panel content). Capture
 // the actual pre-drag layout rather than the last order-change measurement.
 const capture=()=>{
  const host=root.current;if(!host)return;
  for(const element of host.querySelectorAll<HTMLElement>(selector)){
   const id=(element.dataset.dockAction?`action:${element.dataset.dockAction}`:element.dataset.dockTab??element.dataset.dockNode)!;
   const rect=element.getBoundingClientRect(),header=element.closest<HTMLElement>('.dock-tabs'),group=header?.closest<HTMLElement>('[data-dock-node]'),groupRect=group?.getBoundingClientRect(),transform=getComputedStyle(element).transform,matrix=transform==='none'?null:new DOMMatrixReadOnly(transform);
   previous.current.set(id,{element,left:rect.left-(matrix?.m41??0),top:rect.top-(matrix?.m42??0),width:rect.width,height:rect.height,header,groupId:group?.dataset.dockNode??null,groupBox:groupRect?{left:groupRect.left,top:groupRect.top,width:groupRect.width,height:groupRect.height}:null,tabs:motion==='panelMove'?Array.from(element.querySelectorAll<HTMLElement>('[data-dock-tab]'),tab=>tab.dataset.dockTab!):[],scrollLeft:header?.scrollLeft??0});
  }
 };
 useLayoutEffect(()=>{
  const cancel=()=>cancelRunning();
  // A preference change interrupts ongoing motion immediately, not on next drop.
  const observer=new MutationObserver(cancel);observer.observe(document.documentElement,{attributes:true,attributeFilter:['data-editor-motion','style']});
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');reduced.addEventListener('change',cancel);
  return ()=>{observer.disconnect();reduced.removeEventListener('change',cancel);cancel();previous.current.clear();};
 },[]);
 return capture;
}
