import {useEffect,useId,useRef,useState} from 'react';
import {createPortal} from 'react-dom';
export interface SourceOption {value:string;label?:string}
/** Searchable application popup; never opens a native datalist/select window. */
export function SourcePicker({value,options,onChange,placeholder='Выбрать источник',allowCustom=false,emptyLabel}:{value:string;options:SourceOption[];onChange:(value:string)=>void;placeholder?:string;allowCustom?:boolean;emptyLabel?:string}){
 const [open,setOpen]=useState(false),[query,setQuery]=useState(''),[active,setActive]=useState(0),[rect,setRect]=useState({left:0,top:0,width:280});
 const root=useRef<HTMLDivElement>(null),popup=useRef<HTMLDivElement>(null),button=useRef<HTMLButtonElement>(null);const id=useId();
 const choices=[...(emptyLabel!==undefined?[{value:'',label:emptyLabel}]:[]),...options.filter((o,i)=>options.findIndex(v=>v.value===o.value)===i)].filter(o=>`${o.value} ${o.label??''}`.toLowerCase().includes(query.trim().toLowerCase()));
 useEffect(()=>{if(open)popup.current?.querySelector(`[data-option="${active}"]`)?.scrollIntoView({block:"nearest"});},[active,open,query]);
 const choose=(v:string)=>{onChange(v);setOpen(false);button.current?.focus();};
 useEffect(()=>{if(!open)return;const outside=(e:PointerEvent)=>{if(!root.current?.contains(e.target as Node)&&!popup.current?.contains(e.target as Node))setOpen(false);};const close=(e:Event)=>{if(!popup.current?.contains(e.target as Node))setOpen(false);};document.addEventListener('pointerdown',outside);document.addEventListener('scroll',close,true);window.addEventListener('resize',close);return()=>{document.removeEventListener('pointerdown',outside);document.removeEventListener('scroll',close,true);window.removeEventListener('resize',close);};},[open]);
 const show=()=>{const r=button.current?.getBoundingClientRect();if(!r)return;const width=Math.min(innerWidth-16,Math.max(280,r.width));setRect({left:Math.max(8,Math.min(r.left,innerWidth-width-8)),top:r.bottom+290>innerHeight?Math.max(8,r.top-290):r.bottom+4,width});setQuery('');setActive(0);setOpen(true);};
 return <div className="source-picker" ref={root}><button ref={button} type="button" role="combobox" aria-haspopup="listbox" aria-expanded={open} aria-controls={id} aria-label={placeholder} title={value||placeholder} onClick={()=>open?setOpen(false):show()}><span>{value||emptyLabel||placeholder}</span><span aria-hidden>⌄</span></button>
 {open&&createPortal(<div className="source-picker-popup" ref={popup} style={{position:'fixed',...rect}} onKeyDown={e=>{if(e.key==='Escape'){e.preventDefault();setOpen(false);button.current?.focus();}if(e.key==='Tab')setOpen(false);}}>
 <input autoFocus aria-label="Поиск источника" placeholder="Поиск по имени…" value={query} onChange={e=>{setQuery(e.target.value);setActive(0);}} onKeyDown={e=>{if(e.key==='ArrowDown'){e.preventDefault();setActive(i=>Math.max(0,Math.min(choices.length-1,i+1)));}if(e.key==='ArrowUp'){e.preventDefault();setActive(i=>Math.max(0,i-1));}if(e.key==='Enter'){e.preventDefault();if(choices[active])choose(choices[active].value);else if(allowCustom&&query.trim())choose(query.trim());}}}/>
 <div id={id} role="listbox">{choices.map((o,i)=><button type="button" role="option" data-option={i} aria-selected={o.value===value} className={i===active?'active':''} key={o.value} onMouseEnter={()=>setActive(i)} onClick={()=>choose(o.value)}><code>{o.value||o.label}</code>{o.value&&o.label&&o.label!==o.value&&<small>{o.label}</small>}</button>)}{!choices.length&&<p>Нет совпадений</p>}</div>
 {allowCustom&&query.trim()&&!choices.some(o=>o.value===query.trim())&&<button className="source-picker-custom" onClick={()=>choose(query.trim())}>Использовать «{query.trim()}»</button>}
 </div>,document.body)}
 </div>;
}
