import {useEffect,useRef,useState} from 'react';
import {ChevronRight,ChevronDown} from 'lucide-react';
import type {RigObject} from '../types';
import {TreeThumbnail} from './TreePanel';
/** Structural object references share one picker; callers supply eligibility rules. */
export function ObjectTreePicker({objects,value,onChange,label='Объект',allowEmpty=false,disabledIds=[]}:{objects:RigObject[];value:string;onChange:(id:string)=>void;label?:string;allowEmpty?:boolean;disabledIds?:string[]}){
 const [open,setOpen]=useState(false),[query,setQuery]=useState(''),[collapsed,setCollapsed]=useState(new Set<string>());
 const root=useRef<HTMLDivElement>(null),trigger=useRef<HTMLButtonElement>(null),popup=useRef<HTMLDivElement>(null),exit=useRef<HTMLElement|null>(null);
 const clearExit=()=>{exit.current?.remove();exit.current=null;};
 const close=()=>{clearExit();const el=popup.current,duration=parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-dialog-duration'));if(el&&duration>0&&document.documentElement.dataset.editorMotion!=='off'&&!matchMedia('(prefers-reduced-motion: reduce)').matches){const copy=el.cloneNode(true) as HTMLElement;copy.inert=true;copy.setAttribute('aria-hidden','true');copy.querySelectorAll('[id]').forEach(n=>n.removeAttribute('id'));el.parentElement?.appendChild(copy);exit.current=copy;const animation=copy.animate([{opacity:1,transform:'translateY(0)'},{opacity:0,transform:'translateY(-6px)'}],{duration,easing:'ease-out'});animation.onfinish=()=>{copy.remove();if(exit.current===copy)exit.current=null;};}setOpen(false);};
 useEffect(()=>{const cancel=()=>{if(document.documentElement.dataset.editorMotion==='off'||!parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--editor-motion-dialog-duration'))||matchMedia('(prefers-reduced-motion: reduce)').matches)clearExit();};const observer=new MutationObserver(cancel),media=matchMedia('(prefers-reduced-motion: reduce)');observer.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-editor-motion']});media.addEventListener('change',cancel);return()=>{observer.disconnect();media.removeEventListener('change',cancel);clearExit();};},[]);
 useEffect(()=>{if(!open)return;const outside=(event:PointerEvent)=>{if(!root.current?.contains(event.target as Node))close();};window.addEventListener('pointerdown',outside);return()=>window.removeEventListener('pointerdown',outside);},[open]);
 const selected=objects.find(o=>o.id===value),needle=query.trim().toLocaleLowerCase();
 const rows:{object:RigObject;depth:number;path:string}[]=[],seen=new Set<string>();
 const visit=(object:RigObject,depth:number,path:string)=>{if(seen.has(object.id))return;seen.add(object.id);const full=path?`${path} / ${object.name}`:object.name;if(!needle||full.toLocaleLowerCase().includes(needle))rows.push({object,depth,path:full});if(needle||!collapsed.has(object.id))for(const child of objects.filter(o=>o.parentId===object.id))visit(child,depth+1,full);};
 for(const object of objects.filter(o=>!o.parentId||!objects.some(p=>p.id===o.parentId)))visit(object,0,'');
 const choose=(id:string)=>{onChange(id);close();trigger.current?.focus();};
 return <div className="object-tree-picker" ref={root} onKeyDown={event=>{
  if(event.key==='Escape'&&open){event.preventDefault();event.stopPropagation();close();trigger.current?.focus();return;}
  if(['ArrowDown','ArrowUp','Home','End'].includes(event.key)&&open){const items=Array.from(root.current?.querySelectorAll<HTMLButtonElement>('[role=treeitem]:not(:disabled)')??[]);if(!items.length)return;event.preventDefault();const current=items.indexOf(document.activeElement as HTMLButtonElement);items[event.key==='Home'?0:event.key==='End'?items.length-1:Math.max(0,Math.min(items.length-1,current+(event.key==='ArrowDown'?1:-1)))].focus();}
 }}>
  <button ref={trigger} type="button" className="object-picker-trigger" aria-label={label} aria-haspopup="tree" aria-expanded={open} onClick={()=>{if(open){close();return;}clearExit();setOpen(true);setQuery('');setCollapsed(old=>{const next=new Set(old),seen=new Set<string>();let parent=selected?.parentId;while(parent&&!seen.has(parent)){seen.add(parent);next.delete(parent);parent=objects.find(o=>o.id===parent)?.parentId;}return next;});}}>{selected&&<TreeThumbnail object={selected}/>}<span>{selected?.name??(value?'Объект удалён':'Выберите объект')}</span><ChevronDown size={13}/></button>
  {open&&<div ref={popup} className="object-picker-popup"><input autoFocus aria-label={`Поиск: ${label}`} placeholder="Имя или путь…" value={query} onChange={e=>setQuery(e.target.value)}/><div role="tree" aria-label={label}>
   {allowEmpty&&<button role="treeitem" aria-selected={!value} onClick={()=>choose('')}>Нет</button>}
   {rows.map(({object,depth,path})=><div className="object-picker-row" key={object.id} style={{paddingLeft:depth*14}}>
    {objects.some(o=>o.parentId===object.id)?<button aria-label={`Ветка: ${object.name}`} aria-expanded={!collapsed.has(object.id)} onClick={()=>setCollapsed(old=>{const next=new Set(old);if(next.has(object.id))next.delete(object.id);else next.add(object.id);return next;})}><ChevronRight size={12} style={{transform:collapsed.has(object.id)?'none':'rotate(90deg)'}}/></button>:<span className="object-picker-indent"/>}
    <button role="treeitem" aria-level={depth+1} aria-selected={object.id===value} disabled={disabledIds.includes(object.id)} title={path} onClick={()=>choose(object.id)}><TreeThumbnail object={object}/><span>{object.name}</span></button>
   </div>)}{!rows.length&&<p>Нет объектов</p>}
  </div></div>}
 </div>;
}
