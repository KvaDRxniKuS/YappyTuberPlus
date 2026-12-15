import {useEffect,useLayoutEffect,useRef,useState,type ReactNode} from 'react';
import {createPortal} from 'react-dom';
/** Portal escapes the scrollable mesh toolbar; close on outside click, scroll or Escape. */
export function ArtMeshDropdown({label,children}:{label:string;children:ReactNode}){
 const [open,setOpen]=useState(false),[position,setPosition]=useState({left:0,top:0});
 const trigger=useRef<HTMLButtonElement>(null),menu=useRef<HTMLDivElement>(null);
 useLayoutEffect(()=>{if(!open||!trigger.current)return;const r=trigger.current.getBoundingClientRect(),height=menu.current?.offsetHeight??100;setPosition({left:Math.max(4,Math.min(r.left,innerWidth-164)),top:r.bottom+height<=innerHeight?r.bottom:Math.max(4,r.top-height)});},[open]);
 useEffect(()=>{if(!open)return;const pointer=(event:PointerEvent)=>{if(!trigger.current?.contains(event.target as Node)&&!menu.current?.contains(event.target as Node))setOpen(false);};const key=(event:KeyboardEvent)=>{if(event.key==='Escape'){event.stopPropagation();setOpen(false);trigger.current?.focus();}};const close=()=>setOpen(false);document.addEventListener('pointerdown',pointer);document.addEventListener('keydown',key);window.addEventListener('resize',close);document.addEventListener('scroll',close,true);return()=>{document.removeEventListener('pointerdown',pointer);document.removeEventListener('keydown',key);window.removeEventListener('resize',close);document.removeEventListener('scroll',close,true);};},[open]);
 return <><button ref={trigger} type="button" aria-haspopup="menu" aria-expanded={open} onClick={()=>setOpen(v=>!v)}>{label} ▾</button>{open&&createPortal(<div ref={menu} className="artmesh-popup" role="menu" style={{left:position.left,top:position.top}} onClick={event=>{if((event.target as Element).closest('button'))setOpen(false);}}>{children}</div>,document.body)}</>;
}
