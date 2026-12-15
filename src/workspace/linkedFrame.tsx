import React,{createContext,useContext,useEffect,useState,type ElementType} from 'react';
import {onFrameProduced} from '../engine/frameSignal';
import type {RigFrame} from '../types';
let current:RigFrame|null=null;
export function setLinkedFrame(frame:RigFrame|null){current=frame;}
const visibleContext=createContext(true);
/** Frame data flows independently from structural snapshots. React panels use
 * a coalesced ~120ms view, as the owner does; canvas refs still receive frames
 * immediately. Inactive panels don't rerender on each frame. */
export function StreamedLinkedFrame({component,componentProps}:{component:ElementType;componentProps:Record<string,any>}){
 const parentVisible=useContext(visibleContext),visible=parentVisible&&componentProps.active!==false;
 const [frame,setFrame]=useState(()=>current);
 useEffect(()=>{if(!visible)return;let timer:ReturnType<typeof setTimeout>|undefined,last=-Infinity,closed=false;
  const update=()=>{timer=undefined;if(closed)return;last=performance.now();setFrame(current);};
  const schedule=()=>{const delay=Math.max(0,120-(performance.now()-last));if(!delay){if(timer){clearTimeout(timer);timer=undefined;}update();}else if(!timer)timer=setTimeout(update,delay);};
  schedule();const unsubscribe=onFrameProduced(schedule);return()=>{closed=true;unsubscribe();if(timer)clearTimeout(timer);};
 },[visible]);
 return <visibleContext.Provider value={visible}>{React.createElement(component,{...componentProps,frame})}</visibleContext.Provider>;
}
