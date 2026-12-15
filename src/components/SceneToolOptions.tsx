import {ChevronDown} from "lucide-react";
import {useEffect,useId,useState,useRef,type ReactNode} from "react";
const OPEN_EVENT="scene-tool-options-open";
export function SceneToolOptions({label,active,onClick,icon,children,pinnable=false}:{label:string;active:boolean;onClick:()=>void;icon:ReactNode;children:ReactNode;pinnable?:boolean}){
 const dragging=useRef(false);
 const id=useId(),[open,setOpen]=useState(false),[pinned,setPinned]=useState(false);
 const show=()=>{window.dispatchEvent(new CustomEvent(OPEN_EVENT,{detail:id}));setOpen(true);};
 useEffect(()=>{
  const other=(event:Event)=>{if((event as CustomEvent).detail!==id){setOpen(false);setPinned(false);}};
  const close=()=>{dragging.current=false;setOpen(false);setPinned(false);};
  const release=()=>{dragging.current=false;};document.addEventListener("pointerup",release);document.addEventListener("pointercancel",release);
  window.addEventListener(OPEN_EVENT,other);window.addEventListener("blur",close);
  return()=>{document.removeEventListener("pointerup",release);document.removeEventListener("pointercancel",release);window.removeEventListener(OPEN_EVENT,other);window.removeEventListener("blur",close);};
 },[id]);
 return <div className={`scene-tool-options${open?" options-open":""}`} onPointerDownCapture={event=>{dragging.current=!!(event.target as Element).closest(".pressure-curve svg,input[type=range]");}} onMouseEnter={show} onMouseLeave={()=>{if(!dragging.current&&!pinned)setOpen(false);}} onFocus={show} onBlur={event=>{if(!pinned&&!event.currentTarget.contains(event.relatedTarget as Node|null))setOpen(false);}} onKeyDown={event=>{if(event.key==="Escape"){setOpen(false);setPinned(false);event.stopPropagation();}}}><button aria-label={label} title={label} aria-expanded={open} className={active?"active":""} onClick={()=>{if(pinnable&&pinned){setPinned(false);setOpen(false);}else{show();if(pinnable)setPinned(true);}onClick();}}>{icon}<ChevronDown size={9}/></button><div className="scene-tool-popover" role="group" aria-label={`Настройки: ${label}`}>{children}</div></div>;
}
