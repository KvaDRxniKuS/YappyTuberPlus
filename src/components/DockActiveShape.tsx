import {useLayoutEffect,useRef} from 'react';
/** Measure layout, not an in-flight FLIP transform: the indicator's target is
 * always the whole active tab (including its close button). */
export function DockActiveShape({active,order}:{active:string;order:string}){
 const element=useRef<HTMLSpanElement>(null);
 useLayoutEffect(()=>{
  const shape=element.current,header=shape?.parentElement;if(!shape||!header)return;
  const update=()=>{const button=header.querySelector<HTMLElement>('[role=tab][aria-selected=true]'),tab=button?.closest<HTMLElement>('[data-dock-tab]');if(!tab)return;Object.assign(shape.style,{left:`${tab.offsetLeft}px`,top:`${tab.offsetTop}px`,width:`${tab.offsetWidth}px`,height:`${tab.offsetHeight}px`});};
  update();const observer=new ResizeObserver(update);observer.observe(header);for(const tab of header.querySelectorAll<HTMLElement>('[data-dock-tab]'))observer.observe(tab);return()=>observer.disconnect();
 },[active,order]);
 return <span ref={element} aria-hidden="true" className="dock-active-shape"/>;
}
