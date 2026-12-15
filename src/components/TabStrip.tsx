import {useLayoutEffect,useRef,type ReactNode} from 'react';
export interface TabItem {id:string;label:ReactNode}
/** Both orientations share geometry, keyboard navigation and a single active shape. */
export function TabStrip({items,value,onChange,orientation='horizontal',label}:{items:TabItem[];value:string;onChange:(id:string)=>void;orientation?:'horizontal'|'vertical';label:string}){
 const root=useRef<HTMLElement>(null),indicator=useRef<HTMLSpanElement>(null);
 useLayoutEffect(()=>{
  const nav=root.current,shape=indicator.current,tab=nav?.querySelector<HTMLElement>('[aria-selected=true]');if(!nav||!shape||!tab)return;
  const apply=()=>{shape.style.left=`${tab.offsetLeft}px`;shape.style.top=`${tab.offsetTop}px`;shape.style.width=`${tab.offsetWidth}px`;shape.style.height=`${tab.offsetHeight}px`;};apply();
  const observer=new ResizeObserver(apply);observer.observe(nav);observer.observe(tab);return()=>observer.disconnect();
 },[value,items.length,orientation]);
 return <nav ref={root} role="tablist" aria-label={label} aria-orientation={orientation} className={`editor-tabstrip editor-tabstrip-${orientation}`} onKeyDown={event=>{
  const backward=orientation==='vertical'?'ArrowUp':'ArrowLeft',forward=orientation==='vertical'?'ArrowDown':'ArrowRight';if(![backward,forward,'Home','End'].includes(event.key))return;event.preventDefault();const index=items.findIndex(item=>item.id===value),next=event.key==='Home'?0:event.key==='End'?items.length-1:(index+(event.key===forward?1:-1)+items.length)%items.length;onChange(items[next].id);root.current?.querySelectorAll<HTMLButtonElement>('[role=tab]')[next]?.focus();
 }}><span ref={indicator} aria-hidden="true" className="editor-tab-indicator"/>{items.map(item=><button key={item.id} role="tab" type="button" tabIndex={value===item.id?0:-1} aria-selected={value===item.id} onClick={()=>onChange(item.id)}>{item.label}</button>)}</nav>;
}
