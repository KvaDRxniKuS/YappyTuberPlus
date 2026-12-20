import {setLinkedFrame} from './linkedFrame';
import {LinkedFrameOrder} from './linkedFrameOrder';
import {commandMatches} from '../engine/commandBindings';
import {useScrollMotion} from './useScrollMotion';
import {useEditorPreferences} from "./useEditorPreferences";
import {frameProduced} from '../engine/frameSignal';
import {readPhysicsFrame,replacePhysicsTests} from '../modules/physics';
import type {SharedDockDrag} from '../engine/workspaceDrag';
import {useEffect,useLayoutEffect,useRef,useState,type ReactNode} from 'react';
import {DockWorkspace,type DockApi} from '../components/DockWorkspace';
import {defaultWorkspace,readWorkspace,dockLeaves,type Workspace} from '../engine/workspace';
import {createLinkBus,flushEditors,type LinkBus} from './linkBus';
import {decodePanel,encodePanel,type WireCallbacks} from './linkWire';
import {panelUiStore} from './panelUi';
import {trackWorkspaceWindowPlacement} from './linkedWindow';
import {isTauri} from '../overlay/window';
export function LinkedPanelWindow({session,host}:{session:string;host:string}){
 useEditorPreferences(false);
 useScrollMotion();
 const returning=useRef(false),content=useRef<HTMLDivElement|null>(null);
 const [returningView,setReturningView]=useState(false);
 const [connected,setConnected]=useState(false);const lastOwnerMessage=useRef(0);
 const [drag,setDrag]=useState<SharedDockDrag|null>(null);
 const [workspace,setWorkspace]=useState<Workspace>({...defaultWorkspace(),panels:[],root:null}),[views,setViews]=useState<Record<string,ReactNode>>({}),[error,setError]=useState('');const api=useRef<DockApi|null>(null),bus=useRef<LinkBus|null>(null),sequence=useRef(0),inFlight=useRef(new Set<Promise<unknown>>());
 const recoveryKey=`yappy.recovery.${host}`,readRecovery=()=>{try{return JSON.parse(localStorage.getItem(recoveryKey)??'[]') as unknown[];}catch{return [];}};
 const [recovery,setRecovery]=useState<unknown[]>(readRecovery);const [recoveryOpen,setRecoveryOpen]=useState(false);const recoveryRef=useRef(recovery);recoveryRef.current=recovery;
 const layout=useRef<{request:string;resolve:()=>void;reject:(e:Error)=>void;promise:Promise<void>;timer:ReturnType<typeof setTimeout>}|null>(null);
 const wireCallbacks=useRef(new Map<string,WireCallbacks>());
 const frameRefs=useRef(new Map<string,Map<string,{current:any}>>());
 const pending=useRef(new Map<string,{resolve:(value:unknown)=>void;reject:(e:Error)=>void;timer:ReturnType<typeof setTimeout>}>());
 const flush=async()=>{flushEditors();let failed=false;while(inFlight.current.size){const results=await Promise.allSettled([...inFlight.current]);failed||=results.some(r=>r.status==='rejected');}if(layout.current)await layout.current.promise;if(failed||recoveryRef.current.length)throw new Error('Есть неподтверждённые правки. Скопируйте сохранённый черновик перед переносом.');};
 const action=(type:string)=>{
  if(returning.current)return;
  if(type==='return'){returning.current=true;if(content.current)content.current.inert=true;setReturningView(true);}
  void flush().then(()=>bus.current?.send({session,host,type})).catch(e=>{returning.current=false;if(content.current)content.current.inert=false;setReturningView(false);setError(String(e));});
 };
 useEffect(()=>{
  const key=(event:KeyboardEvent)=>{
   if(commandMatches('save',event)||commandMatches('saveAs',event)){event.preventDefault();action(commandMatches('saveAs',event)?'saveAs':'save');return;}
   if((event.target as HTMLElement)?.closest('input,textarea,select,[contenteditable="true"]'))return;
   const redo=commandMatches('redo',event);
   if(!commandMatches('undo',event)&&!redo)return;
   event.preventDefault();action(redo?'redo':'undo');
  };
  window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);
 });
 useLayoutEffect(()=>{let bootstrapLayout:Workspace|null=null;const bootstrapPanels=new Set<string>(),frameOrder=new LinkedFrameOrder();
  const hello=()=>bus.current?.send({session,host,type:'hello',needsSnapshot:!bootstrapLayout||dockLeaves(bootstrapLayout.root).some(leaf=>!bootstrapPanels.has(leaf.active))||Date.now()-lastOwnerMessage.current>6000});
  let disposed=false,stopPlacement:(()=>void)|undefined,stopClose:(()=>void)|undefined;
  const call=(panel:string,epoch:number,callback:string,args:unknown[])=>{
   const request=`${host}-${++sequence.current}`,encoded=encodePanel(args,new Map()),readOnly=['checkScript','onPreviewState','onActivatePreview','onDiscover'].includes(callback.split('.').at(-1)!);
   const promise=new Promise<unknown>((resolve,reject)=>{const timer=setTimeout(()=>{pending.current.delete(request);reject(new Error('Основной редактор не подтвердил команду.'));},15000);pending.current.set(request,{resolve,reject,timer});bus.current?.send({session,host,type:'invoke',panel,epoch,callback,args:encoded,request});}).catch(e=>{if(!readOnly){const next=[...recoveryRef.current,{panel,callback,args:encoded,error:String(e)}];recoveryRef.current=next;setRecovery(next);localStorage.setItem(recoveryKey,JSON.stringify(next));}throw e;});
   if(!readOnly)inFlight.current.add(promise);void promise.then(()=>inFlight.current.delete(promise),()=>inFlight.current.delete(promise));return promise;
  };
  void createLinkBus(session,message=>{if(message.host!==host)return;
   if(['snapshot','frame','layout','result','heartbeat'].includes(message.type)){lastOwnerMessage.current=Date.now();setConnected(true);}
   if(message.type==='layout'&&(!layout.current||message.ack===layout.current.request)){if(layout.current){clearTimeout(layout.current.timer);layout.current.resolve();layout.current=null;}const next=readWorkspace(message.workspace),ids=new Set(next.panels.map(p=>p.id));bootstrapLayout=next;for(const id of bootstrapPanels)if(!ids.has(id))bootstrapPanels.delete(id);setWorkspace(next);
    setViews(old=>Object.fromEntries(Object.entries(old).filter(([id])=>ids.has(id))));for(const id of frameRefs.current.keys())if(!ids.has(id))frameRefs.current.delete(id);for(const id of wireCallbacks.current.keys())if(!ids.has(id))wireCallbacks.current.delete(id);}
   if(message.type==='frame'){
    if(frameOrder.accept(message.endpoint,message.sequence)){setLinkedFrame(message.frame??null);if(message.frame)readPhysicsFrame(message.frame);for(const refs of frameRefs.current.values())for(const ref of refs.values())ref.current=message.frame;frameProduced();}
    // A stale frame still receives an ACK; sender validates the exact sequence.
    if(typeof message.sequence==='number'&&Number.isSafeInteger(message.sequence)&&message.sequence>0)bus.current?.send({session,host,type:'frame-ack',sequence:message.sequence,frameEndpoint:message.endpoint});
   }
   if(message.type==='drag-state')setDrag(message.drag??null);
   if(message.type==='flush')void flush().then(()=>bus.current?.send({session,host,type:'flush-result',request:message.request})).catch(e=>bus.current?.send({session,host,type:'flush-result',request:message.request,error:String(e)}));
   if(message.type==='snapshot')try{panelUiStore(message.panel).replace(message.ui??{});if(Array.isArray(message.physicsTests))replacePhysicsTests(message.physicsTests);let refs=frameRefs.current.get(message.panel);if(!refs){refs=new Map();frameRefs.current.set(message.panel,refs);}const panelId=message.panel as string,revision=message.epoch as number;let registry=wireCallbacks.current.get(panelId);if(!registry){registry={current:()=>{},values:new Map()};wireCallbacks.current.set(panelId,registry);}registry.current=(path,args)=>call(panelId,revision,path,args);const view=decodePanel(message.tree,registry.current,0,refs,registry);bootstrapPanels.add(panelId);setViews(old=>({...old,[message.panel]:view}));}catch(e){setError(String(e));}
   if(message.type==='result'){const item=pending.current.get(message.request);if(item){clearTimeout(item.timer);pending.current.delete(message.request);if(message.error)item.reject(new Error(message.error));else item.resolve(decodePanel(message.value,()=>{}));}}
   if(message.type==='owner-closed'){lastOwnerMessage.current=0;setConnected(false);setError('Основной редактор закрыт. Сохраните локальные черновики.');}
  }).then(transport=>{if(disposed)transport.close();else{bus.current=transport;hello();}}).catch(e=>setError(String(e)));
  const helloTimer=setInterval(()=>{if(Date.now()-lastOwnerMessage.current>6000)setConnected(false);hello();},1000);
  const ui=(event:Event)=>{const detail=(event as CustomEvent).detail;bus.current?.send({session,host,type:'ui',panel:detail.panel,values:detail.values});};window.addEventListener('yappy-panel-ui',ui);
  const shortcuts=()=>bus.current?.send({session,host,type:'open-shortcuts'});window.addEventListener('yappy-open-shortcuts',shortcuts);
  const physics=(event:Event)=>{const detail=(event as CustomEvent).detail;bus.current?.send({session,host,type:'physics-test',...detail});};window.addEventListener('yappy-physics-test',physics);
  void trackWorkspaceWindowPlacement(e=>setError(String(e))).then(stop=>{if(disposed)stop();else stopPlacement=stop;});
  if(isTauri())void import('@tauri-apps/api/window').then(async({getCurrentWindow})=>{const win=getCurrentWindow();const stop=await win.onCloseRequested(e=>{e.preventDefault();void flush().then(()=>{bus.current?.send({session,host,type:'hide'});return win.destroy();}).catch(e=>setError(String(e)));});if(disposed)stop();else stopClose=stop;});
  return()=>{disposed=true;setLinkedFrame(null);window.removeEventListener('yappy-open-shortcuts',shortcuts);clearInterval(helloTimer);window.removeEventListener('yappy-panel-ui',ui);window.removeEventListener('yappy-physics-test',physics);bus.current?.close();bus.current=null;stopPlacement?.();stopClose?.();for(const item of pending.current.values()){clearTimeout(item.timer);item.reject(new Error('Окно закрыто'));}pending.current.clear();};
 },[session,host]);
 const editLayout=(next:Workspace)=>{void flush().then(()=>{
  const request=`layout-${++sequence.current}`;let resolve!:()=>void,reject!:(e:Error)=>void;const promise=new Promise<void>((yes,no)=>{resolve=yes;reject=no;});void promise.catch(e=>setError(String(e)));
  const timer=setTimeout(()=>{if(layout.current?.request===request){layout.current=null;reject(new Error('Раскладка не подтверждена редактором.'));}},15000);layout.current={request,resolve,reject,promise,timer};setWorkspace(next);bus.current?.send({session,host,type:'layout-edit',request,workspace:next});
 }).catch(e=>setError(String(e)));};
 return <div className="app-shell linked-panel-window"><header className="linked-panel-title"><b>Панели — YappyTuberPlus</b><div className="linked-panel-title-actions">{recovery.length>0&&<details className="linked-recovery" onToggle={event=>setRecoveryOpen(event.currentTarget.open)}><summary aria-label={`Неподтверждённые правки: ${recovery.length}`}>Черновики <span>{recovery.length}</span></summary>{recoveryOpen&&<div className="linked-recovery-popover"><strong>Неподтверждённые правки</strong><p>Редактор не подтвердил эти действия. Черновики сохранены в этом окне — скопируйте их перед удалением.</p><textarea aria-label="Сохранённые черновики" readOnly value={JSON.stringify(recovery,null,2)} onFocus={event=>event.currentTarget.select()}/><button onClick={()=>{if(confirm('Черновик скопирован? Удалить запись, не применяя правки?')){localStorage.removeItem(recoveryKey);recoveryRef.current=[];setRecovery([]);}}}>Очистить после копирования</button></div>}</details>}<button disabled={returningView} onClick={()=>action('return')}>{returningView?'Возвращение…':'Вернуть в редактор'}</button></div></header>{!connected&&<div role="status" aria-label="Связь с редактором">Нет связи с основным редактором. Ожидаем подключение; локальные черновики не удаляются.</div>}{error&&<div role="alert" className="linked-panel-error">{error}</div>}<div ref={content} inert={returningView} style={{display:"contents"}}><DockWorkspace value={workspace} onChange={editLayout} apiRef={api} remote={{host,drag,broadcastDrag:next=>bus.current?.send({session,host,type:'drag-state',drag:next}),move:(source,target,edge,before)=>{void flush().then(()=>bus.current?.send({session,host,type:'drop',drag:source,target,edge,before})).catch(e=>setError(String(e)));},detach:(source,point)=>{void flush().then(()=>bus.current?.send({session,host,type:'detach-drag',drag:source,point})).catch(e=>setError(String(e)));}}} render={panel=>views[panel.id]??<p>Подключение…</p>}/></div></div>;
}
