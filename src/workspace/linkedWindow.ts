import {idempotentWindowClose} from './windowLifecycle';
import type {DesktopPoint} from '../engine/workspaceDrag';
import {isTauri} from '../overlay/window';
import {recoverWindowBounds,type WindowBounds} from '../engine/panelLink';
export function linkedWindowLabel(host:string){return `dock-${host.replace(/[^a-zA-Z0-9-]/g,'-')}`;}
export interface LinkedWindowHandle {close:()=>Promise<void>;show:()=>Promise<void>}
export async function openLinkedWindow(session:string,host:string,onClose:()=>void,drop?:DesktopPoint):Promise<LinkedWindowHandle>{
 const url=new URL(import.meta.env.BASE_URL,location.href);url.searchParams.set('linkedPanel',host);url.searchParams.set('editorSession',session);if(drop){url.searchParams.set('dropX',String(drop.x));url.searchParams.set('dropY',String(drop.y));}const label=linkedWindowLabel(host);
 if(isTauri()){
  const {WebviewWindow}=await import('@tauri-apps/api/webviewWindow');const existing=await WebviewWindow.getByLabel(label);if(existing)await existing.destroy();
  const child=new WebviewWindow(label,{url:url.toString(),title:'YappyTuberPlus — Панели',width:850,height:750,minWidth:340,minHeight:240,visible:false,dragDropEnabled:false});
  try{await new Promise<void>((resolve,reject)=>{const timer=setTimeout(()=>reject(new Error('Окно не создано за 15 секунд')),15000);void child.once('tauri://created',()=>{clearTimeout(timer);resolve();});void child.once('tauri://error',e=>{clearTimeout(timer);reject(new Error(String(e.payload)));});});}catch(e){await child.destroy().catch(()=>{});throw e;}
  await child.once('tauri://destroyed',onClose);return {show:async()=>{await child.show();await child.setFocus();},close:idempotentWindowClose(()=>child.destroy(),async()=>!!await WebviewWindow.getByLabel(label))};
 }
 const popup=window.open(url.toString(),label,'popup,width=850,height=750');if(!popup)throw new Error('Разрешите всплывающие окна редактора.');const timer=setInterval(()=>{if(popup.closed){clearInterval(timer);onClose();}},500);return {show:async()=>popup.focus(),close:async()=>{clearInterval(timer);popup.close();}};
}
export async function trackWorkspaceWindowPlacement(onError:(e:unknown)=>void){
 if(!isTauri())return ()=>{};
 const {getCurrentWindow,availableMonitors,PhysicalPosition,PhysicalSize}=await import('@tauri-apps/api/window');const win=getCurrentWindow(),key=`yappytuberplus.window.${win.label}.v1`;let stopped=false,busy=false,timer:ReturnType<typeof setTimeout>|undefined;
 const read=async()=>{const [p,s]=await Promise.all([win.outerPosition(),win.outerSize()]);return {x:p.x,y:p.y,width:s.width,height:s.height};};
 const recover=async(saved?:WindowBounds)=>{if(stopped||busy)return;busy=true;try{if(!saved&&(await win.isMaximized()||await win.isMinimized()||await win.isFullscreen()))return;const old=saved??await read(),monitors=await availableMonitors();const next=recoverWindowBounds(old,monitors.map(m=>({x:m.workArea.position.x,y:m.workArea.position.y,width:m.workArea.size.width,height:m.workArea.size.height})));if(stopped)return;if(saved||old.width!==next.width||old.height!==next.height){const [outer,inner]=await Promise.all([win.outerSize(),win.innerSize()]);await win.setSize(new PhysicalSize(Math.max(1,next.width-outer.width+inner.width),Math.max(1,next.height-outer.height+inner.height)));}if(saved||old.x!==next.x||old.y!==next.y)await win.setPosition(new PhysicalPosition(next.x,next.y));if(monitors.length)localStorage.setItem(key,JSON.stringify(next));}finally{busy=false;}};
 let saved:WindowBounds|undefined;try{const v=JSON.parse(localStorage.getItem(key)??'null');if(v&&['x','y','width','height'].every(k=>typeof v[k]==='number'&&Number.isFinite(v[k])))saved=v;}catch{}
 const query=new URLSearchParams(location.search);if(query.has('dropX')&&query.has('dropY')){const x=Number(query.get('dropX')),y=Number(query.get('dropY'));if(Number.isFinite(x)&&Number.isFinite(y))saved={...(saved??await read()),x:x-60,y:y-16};const next=new URL(location.href);next.searchParams.delete('dropX');next.searchParams.delete('dropY');history.replaceState(history.state,'',next.toString());}
 try{await recover(saved);}finally{await win.show();await win.setFocus();}
 const persist=()=>{if(busy||stopped)return;clearTimeout(timer);timer=setTimeout(()=>void read().then(v=>{if(!stopped)localStorage.setItem(key,JSON.stringify(v));}).catch(onError),200);};
 const listeners=[await win.onMoved(persist),await win.onResized(persist)];const interval=setInterval(()=>void recover().catch(onError),3000);
 return ()=>{stopped=true;clearTimeout(timer);clearInterval(interval);listeners.forEach(stop=>stop());};
}
