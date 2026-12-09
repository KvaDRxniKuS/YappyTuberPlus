import {createContext,useContext,useEffect,useId,useMemo,useRef,useState} from 'react';
import {createPortal} from 'react-dom';
import type {ParamGroup} from '../engine/paramNames';
import {searchParameters,type ParameterCategory} from '../engine/parameterSearch';

export const ParameterSources=createContext<ParamGroup[]>([]);
interface ParamPickerProps {
 value:string; groups?:ParamGroup[]; placeholder?:string; title?:string; className?:string;
 autoFocus?:boolean; accept?:(value:string)=>boolean; onChange:(value:string)=>void;
}
/** Shared literal/source/expression editor. Only commits on blur, Enter or selection. */
export function ParamPicker(props:ParamPickerProps){
 const inherited=useContext(ParameterSources),groups=props.groups??inherited;
 const [draft,setDraft]=useState(props.value),[open,setOpen]=useState(false),[query,setQuery]=useState(''),[tab,setTab]=useState<ParameterCategory|'all'>('all'),[active,setActive]=useState(0);
 const navigating=useRef(false);
 const [rect,setRect]=useState({left:8,top:8,width:300});
 const input=useRef<HTMLInputElement>(null),popup=useRef<HTMLDivElement>(null),editing=useRef(false),id=useId();
 useEffect(()=>{if(!editing.current)setDraft(props.value);},[props.value]);
 const choices=useMemo(()=>open?searchParameters(groups,query,tab):[],[groups,query,tab,open]);
 const commit=(value:string)=>{if(props.accept&&!props.accept(value)){editing.current=false;setDraft(props.value);setOpen(false);return;}editing.current=false;setDraft(value);setOpen(false);if(value!==props.value)props.onChange(value);};
 const place=()=>{
  const r=input.current?.getBoundingClientRect();if(!r)return;
  const width=Math.min(innerWidth-16,Math.max(320,r.width));
  setRect({left:Math.max(8,Math.min(r.left,innerWidth-width-8)),top:r.bottom+330>innerHeight?Math.max(8,r.top-330):r.bottom+4,width});
 };
 const show=()=>{place();setOpen(true);setQuery('');setActive(0);navigating.current=false;};
 useEffect(()=>{if(!props.autoFocus)return;input.current?.focus();},[props.autoFocus]);
 useEffect(()=>{if(!open)return;const close=(e:Event)=>{if(!popup.current?.contains(e.target as Node))setOpen(false);};window.addEventListener('resize',close);const scroll=(e:Event)=>{if(popup.current?.contains(e.target as Node))return;const field=input.current;if(!field)return;const r=field.getBoundingClientRect();let parent=field.parentElement;while(parent){const style=getComputedStyle(parent);if(/auto|scroll|hidden/.test(style.overflowY)){const clip=parent.getBoundingClientRect();if(r.bottom<=clip.top||r.top>=clip.bottom){setOpen(false);return;}}parent=parent.parentElement;}place();};document.addEventListener('scroll',scroll,true);return()=>{window.removeEventListener('resize',close);document.removeEventListener('scroll',scroll,true);};},[open]);
 useEffect(()=>{popup.current?.querySelector(`[data-option="${active}"]`)?.scrollIntoView({block:'nearest'});},[active,query,tab]);
 return <div className={`pick ${props.className??''}`}><input ref={input} className="pick-input" role="combobox" aria-label={props.title??props.placeholder??'Значение или переменная'} aria-expanded={open} aria-controls={id} aria-autocomplete="list" aria-activedescendant={open&&choices[active]?`${id}-${active}`:undefined} value={draft} placeholder={props.placeholder??'Число или переменная'} title={props.title} spellCheck={false}
 onFocus={()=>{editing.current=true;show();}}
 onClick={()=>{if(!open){editing.current=true;show();}}}
 onChange={e=>{editing.current=true;navigating.current=false;setDraft(e.target.value);setQuery(e.target.value);setActive(0);setOpen(true);}}
 onBlur={e=>{if(!popup.current?.contains(e.relatedTarget as Node))commit(draft.trim());}}
 onKeyDown={e=>{
  if(e.key==='Escape'){e.preventDefault();editing.current=false;setDraft(props.value);setOpen(false);}
  else if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();if(!open)show();else {navigating.current=true;setActive(i=>Math.max(0,Math.min(choices.length-1,i+(e.key==='ArrowDown'?1:-1))));}}
  else if(e.key==='Enter'){e.preventDefault();commit(navigating.current&&choices[active]?choices[active].name:draft.trim());}
 }}/>
 {open&&createPortal(<div ref={popup} className="source-picker-popup parameter-popup" style={{position:'fixed',...rect}} onMouseDown={e=>e.preventDefault()}>
 <div className="segmented parameter-tabs" role="tablist" aria-label="Категории переменных">{([['all','Все'],['modules','Модули'],['locals','Локальные'],['globals','Глобальные']] as const).map(([key,label])=><button type="button" role="tab" aria-selected={tab===key} className={tab===key?'active':''} key={key} onClick={()=>{setTab(key);setActive(0);}}>{label}</button>)}</div>
 <input aria-label="Поиск переменной по имени" placeholder="Поиск: например vteyle…" value={query} onMouseDown={e=>e.stopPropagation()} onChange={e=>{setQuery(e.target.value);setActive(0);}} onBlur={e=>{if(!popup.current?.contains(e.relatedTarget as Node)&&e.relatedTarget!==input.current)commit(draft.trim());}} onKeyDown={e=>{if(e.key==='Escape'){setOpen(false);}else if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();setActive(i=>Math.max(0,Math.min(choices.length-1,i+(e.key==='ArrowDown'?1:-1))));}else if(e.key==='Enter'&&choices[active]){e.preventDefault();commit(choices[active].name);}}}/>
 <div id={id} role="listbox">{choices.map((item,i)=><button type="button" id={`${id}-${i}`} role="option" aria-selected={active===i} data-option={i} className={active===i?'active':''} key={item.name} onMouseEnter={()=>setActive(i)} onClick={()=>commit(item.name)}><code>{item.name}</code>{item.note&&<small>{item.note}</small>}</button>)}{!choices.length&&<p>Нет совпадений — значение можно вписать вручную</p>}</div>
 </div>,document.body)}</div>;
}
