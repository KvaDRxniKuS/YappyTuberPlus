import {useLayoutEffect,type RefObject} from 'react';

// Suggestions never own hit testing. Preserve only an inert visual after React
// removes a zone, so closing or changing target does not delay the actual drop.
export function useDockSuggestMotion(root:RefObject<HTMLElement|null>){
 useLayoutEffect(()=>{
  const host=root.current;if(!host)return;
  const exits=new Set<{element:Element;animation:Animation}>(),opacity=new WeakMap<Element,number>();
  let frame=0;
  const sample=()=>{frame=0;const nodes=Array.from(host.querySelectorAll<HTMLElement|SVGElement>('.dock-outer-zones:not([data-suggest-exit]),.dock-drop-zones:not([data-suggest-exit]),.dock-preview:not([data-suggest-exit]),.dock-insert-marker:not([data-suggest-exit])'));for(const node of nodes)opacity.set(node,Number.parseFloat(getComputedStyle(node).opacity)||0);if(nodes.length)frame=requestAnimationFrame(sample);};
  const selector='.dock-outer-zones,.dock-drop-zones,.dock-preview,.dock-insert-marker';
  const stop=()=>{for(const item of exits){item.animation.cancel();item.element.remove();}exits.clear();};
  const enabled=()=>document.documentElement.dataset.editorMotion!=='off'&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
  const observer=new MutationObserver(records=>{
   if(!frame&&enabled()&&(parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-suggest-duration'))>0)&&records.some(record=>Array.from(record.addedNodes).some(node=>node instanceof Element&&node.matches(selector)&&!node.hasAttribute('data-suggest-exit'))))frame=requestAnimationFrame(sample);
   for(const record of records){
    if(!(record.target instanceof Element)||!record.target.isConnected)continue;
    for(const node of record.removedNodes){
     if(!(node instanceof Element)||!node.matches(selector)||node.hasAttribute('data-suggest-exit')||!enabled())continue;
     const style=getComputedStyle(document.documentElement),duration=parseFloat(style.getPropertyValue('--editor-motion-suggest-duration'))||0;
     if(duration<=0)continue;
     const copy=node.cloneNode(true) as HTMLElement|SVGElement;copy.setAttribute('data-suggest-exit','true');copy.setAttribute('aria-hidden','true');
     copy.querySelectorAll('.zone-active').forEach(el=>{el.classList.remove('zone-active');el.classList.add('zone-fading');});
     copy.querySelectorAll('[data-dock-edge],[data-outer-edge],[id]').forEach(el=>{el.removeAttribute('data-dock-edge');el.removeAttribute('data-outer-edge');el.removeAttribute('id');});
     Object.assign(copy.style,{pointerEvents:'none',animation:'none'});record.target.appendChild(copy);
     const animation=copy.animate([{opacity:opacity.get(node)??0},{opacity:0}],{duration,easing:style.getPropertyValue('--editor-motion-suggest-easing').trim()||'ease-in-out'}),item={element:copy,animation};exits.add(item);
     const clear=()=>{exits.delete(item);copy.remove();};animation.onfinish=clear;animation.oncancel=clear;
    }
   }
  });
  observer.observe(host,{childList:true,subtree:true});
  const cancel=()=>{if(!enabled()||!(parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-suggest-duration'))>0)){stop();cancelAnimationFrame(frame);frame=0;}};
  const settings=new MutationObserver(cancel);settings.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});
  const media=matchMedia('(prefers-reduced-motion: reduce)');media.addEventListener('change',cancel);
  return()=>{observer.disconnect();settings.disconnect();media.removeEventListener('change',cancel);cancelAnimationFrame(frame);stop();};
 },[root]);
}
