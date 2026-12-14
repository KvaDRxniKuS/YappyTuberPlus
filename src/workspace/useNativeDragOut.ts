import {useEffect,useRef} from 'react';
import {ExternalDockDrag,type DesktopPoint,type SharedDockDrag} from '../engine/workspaceDrag';
import {isTauri} from '../overlay/window';
import type {WindowBounds} from '../engine/panelLink';
export function useNativeDragOut(detach:(drag:SharedDockDrag,point:DesktopPoint)=>void,cancel:()=>void,onError:(e:unknown)=>void){
 const latest=useRef({detach,cancel,onError});latest.current={detach,cancel,onError};const controller=useRef<ExternalDockDrag|null>(null);if(!controller.current)controller.current=new ExternalDockDrag((drag,point)=>latest.current.detach(drag,point));
 useEffect(()=>{if(!isTauri())return;let disposed=false,stop:(()=>void)|undefined;const timers=new Set<ReturnType<typeof setTimeout>>();
  void Promise.all([import('@tauri-apps/api/event'),import('@tauri-apps/api/window')]).then(async([{listen},{getAllWindows,cursorPosition}])=>{
   const bounds=async()=>{const windows=(await getAllWindows()).filter(win=>win.label==='main'||win.label.startsWith('dock-'));const values=await Promise.all(windows.map(async win=>{if(!await win.isVisible()||await win.isMinimized())return null;const [p,s]=await Promise.all([win.outerPosition(),win.outerSize()]);return {x:p.x,y:p.y,width:s.width,height:s.height};}));return values.filter((v):v is WindowBounds=>!!v);};
   const unlisten=await listen<{kind:string;button?:string;code?:string;down?:boolean}>('yappy://pointer',event=>{const v=event.payload;if(controller.current!.token===null)return;if(v.down&&(v.button==='right'||v.code==='Escape')){controller.current!.cancel();latest.current.cancel();return;}if(v.kind!=='button'||v.button!=='left'||v.down)return;const token=controller.current!.token;void cursorPosition().then(point=>{if(disposed)return;const timer=setTimeout(()=>{timers.delete(timer);void controller.current!.release(point,bounds,token).catch(e=>latest.current.onError(e));},120);timers.add(timer);}).catch(e=>latest.current.onError(e));});if(disposed)unlisten();else stop=unlisten;
  }).catch(e=>latest.current.onError(e));return()=>{disposed=true;stop?.();timers.forEach(clearTimeout);controller.current!.cancel();};
 },[]);return controller.current;
}
