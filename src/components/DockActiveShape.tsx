import {useLayoutEffect,useRef} from 'react';
export function DockActiveShape({active,order}:{active:string;order:string}){
 const element=useRef<HTMLSpanElement>(null);
 useLayoutEffect(()=>{
  const shape=element.current,header=shape?.parentElement;if(!shape||!header)return;
  const update=()=>{const tab=header.querySelector<HTMLElement>('[role=tab][aria-selected=true]');if(!tab)return;const box=tab.getBoundingClientRect(),origin=header.getBoundingClientRect();Object.assign(shape.style,{left:`${box.left-origin.left+header.scrollLeft}px`,top:`${box.top-origin.top+header.scrollTop}px`,width:`${box.width}px`,height:`${box.height}px`});};
  update();const observer=new ResizeObserver(update);observer.observe(header);return()=>observer.disconnect();
 },[active,order]);
 return <span ref={element} aria-hidden="true" className="dock-active-shape"/>;
}
