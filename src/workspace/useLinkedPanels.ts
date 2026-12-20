import {panelSnapshotKey} from './panelSnapshotKey';
import {linkedHostNeedsFrames} from './linkedFrameDemand';
import {recordPanelEncode,recordFrameAck,recordSnapshotPreparation} from './linkMetrics';
import {LatestFrameStream,frameAckMatchesEndpoint} from './latestFrameStream';
import {SnapshotCache} from './snapshotCache';
import {PanelSnapshotCache} from './panelSnapshotCache';
import {ImmutableWireCache} from './immutableWireCache';
import {onFrameProduced} from '../engine/frameSignal';
import {physicsTest,physicsConfig} from '../modules/physics';
import type {RigFrame,RigPreset} from '../types';
import type {RefObject} from 'react';
import {canContinueSceneEdit} from '../engine/sceneEditLineage';
import type {SharedDockDrag,DesktopPoint} from '../engine/workspaceDrag';
import type {DockEdge} from '../engine/workspace';
import {useEffect,useRef,useState,type ReactNode} from 'react';
import {dockLeaves,moveWorkspaceGroup,moveWorkspaceNode,moveWorkspacePanel,panelHost,placeDockTab,readWorkspace,windowDockRoot,type PanelInstance,type Workspace} from '../engine/workspace';
import {createLinkBus,flushEditors,type LinkBus,type LinkMessage} from './linkBus';
import {encodePanel,encodeLinkedPanel,decodePanel,type Callbacks} from './linkWire';
import {openLinkedWindow,type LinkedWindowHandle} from './linkedWindow';
import {panelUiStore} from './panelUi';
/** The owner alone executes callbacks and holds project/history/simulation. */
export function useLinkedPanels(value:Workspace,onChange:(v:Workspace)=>void,render:(p:PanelInstance,active:boolean)=>ReactNode,context:unknown,enabled:boolean,frameRef?:RefObject<RigFrame|null>,historyActions?:{undo:()=>void;redo:()=>void;save?:()=>void;saveAs?:()=>void}){
 const session=useRef(crypto.randomUUID()).current,latest=useRef({value,onChange,render,context,historyActions});latest.current={value,onChange,render,context,historyActions};
 const [starting,setStarting]=useState<string[]>([]);
 const [drag,setDrag]=useState<SharedDockDrag|null>(null);
 const flushWaiters=useRef(new Map<string,{resolve:()=>void;reject:(e:Error)=>void;timer:ReturnType<typeof setTimeout>}>());
 const placements=useRef(new Map<string,DesktopPoint>());
 const [error,setError]=useState('');const bus=useRef<LinkBus|null>(null),windows=useRef(new Map<string,LinkedWindowHandle>()),opening=useRef(new Set<string>()),callbacks=useRef(new Map<string,Callbacks>()),ready=useRef(new Set<string>()),startup=useRef(new Map<string,ReturnType<typeof setTimeout>>());
 const closing=useRef(new Map<string,Promise<void>>()),closeFailures=useRef(new Map<string,string>());
 const closeTracked=(host:string,handle:LinkedWindowHandle)=>{const promise=handle.close().catch(error=>{closeFailures.current.set(host,String(error));setError(String(error));}).finally(()=>{if(closing.current.get(host)===promise)closing.current.delete(host);});closing.current.set(host,promise);};
 const contexts=useRef(new Map<number,{preset:WeakRef<object>;selection:unknown}>());
 const epoch=useRef({context,revision:0});if(epoch.current.context!==context)epoch.current={context,revision:epoch.current.revision+1};
 const commandContext=context as {preset?:object;selection?:unknown}|undefined;if(commandContext?.preset)contexts.current.set(epoch.current.revision,{preset:new WeakRef(commandContext.preset),selection:commandContext.selection});while(contexts.current.size>512)contexts.current.delete(contexts.current.keys().next().value!);
 const change=(next:Workspace)=>{latest.current={...latest.current,value:next};latest.current.onChange(next);};
 const returnHost=(host:string)=>{const current=latest.current.value;const next=moveWorkspaceGroup(current,host,null,dockLeaves(current.root).at(-1)?.id??null,'center');change(next);};
 const broadcastDrag=(next:SharedDockDrag|null)=>{setDrag(next);for(const host of new Set(latest.current.value.panels.filter(p=>p.window==='open').map(panelHost)))bus.current?.send({session,host,type:'drag-state',drag:next});};
 const flushHost=(host:string|null)=>{if(host===null){flushEditors();return Promise.resolve();}return new Promise<void>((resolve,reject)=>{const request=crypto.randomUUID();const timer=setTimeout(()=>{flushWaiters.current.delete(request);reject(new Error('Окно не подтвердило сохранение. Перенос отменён.'));},15000);flushWaiters.current.set(request,{resolve,reject,timer});bus.current?.send({session,host,type:'flush',request});});};
 const flushAll=()=>Promise.all([flushHost(null),...[...new Set(latest.current.value.panels.filter(p=>p.window==='open').map(panelHost))].map(flushHost)]).then(()=>{});
 const afterFlush=(hosts:(string|null)[],perform:()=>void)=>{void Promise.all([...new Set(hosts)].map(flushHost)).then(perform).catch(e=>setError(String(e)));};
 const move=(source:SharedDockDrag,destination:string|null,target:string|null,edge:DockEdge,before?:string)=>afterFlush([source.source,...(destination&&latest.current.value.panels.some(p=>p.window==='open'&&panelHost(p)===destination)?[destination]:[])],()=>{const current=latest.current.value;change(source.panel?moveWorkspacePanel(current,source.panel,destination,target,edge,before):moveWorkspaceNode(current,source.source,source.node!,destination,target,edge));broadcastDrag(null);});
 const detachDrag=(source:SharedDockDrag,point?:DesktopPoint)=>{const host=crypto.randomUUID();if(point)placements.current.set(host,point);move(source,host,null,'center');};
 const launch=(panel:PanelInstance)=>{const host=panelHost(panel);if(windows.current.has(host)||opening.current.has(host))return;closeFailures.current.delete(host);opening.current.add(host);setStarting(list=>[...new Set([...list,host])]);
  clearTimeout(startup.current.get(host));startup.current.set(host,setTimeout(()=>{startup.current.delete(host);setStarting(list=>list.filter(id=>id!==host));if(!ready.current.has(host)){setError('Окно не подключилось. Панели возвращены.');returnHost(host);}},15000));
  void openLinkedWindow(session,host,()=>{const current=latest.current.value;if(!current.panels.some(p=>p.window==='open'&&panelHost(p)===host))return;if(!ready.current.has(host)){setError('Окно не подключилось. Панели возвращены.');returnHost(host);}else change({...current,panels:current.panels.map(p=>panelHost(p)===host&&p.window==='open'?{...p,window:'hidden'}:p)});windows.current.delete(host);ready.current.delete(host);clearTimeout(startup.current.get(host));startup.current.delete(host);},placements.current.get(host)).then(handle=>{placements.current.delete(host);if(!latest.current.value.panels.some(p=>p.window==='open'&&panelHost(p)===host)){closeTracked(host,handle);return;}windows.current.set(host,handle);}).catch(e=>{setError(String(e));returnHost(host);}).finally(()=>opening.current.delete(host));
 };
 useEffect(()=>{
  if(!enabled)return;let disposed=false;const results=new Map<string,Promise<LinkMessage>>(),snapshots=new SnapshotCache(),panelSnapshots=new PanelSnapshotCache(),peers=new Map<string,unknown>(),initializedPanels=new Set<string>();
  const frames=new LatestFrameStream<RigFrame>((host,frame,sequence)=>bus.current?.send({session,host,type:'frame',frame,sequence}));
  const sendFrame=(host:string,force=false)=>{if(!linkedHostNeedsFrames(latest.current.value,host)){frames.reset(host);return;}if(frameRef?.current)frames.offer(host,frameRef.current,force);};
  let stableRevision=-1,stableWire:ImmutableWireCache|undefined;
  const snapshot=(host:string)=>{
   if(stableRevision!==epoch.current.revision){
    stableRevision=epoch.current.revision;
    const preset=(latest.current.context as {preset?:RigPreset}|undefined)?.preset;
    const started=performance.now();
    // Project updates are immutable: unchanged objects retain identity across
    // drag revisions. Reuse their validated wire trees, never callback closures.
    stableWire??=new ImmutableWireCache([]);
    stableWire.setSources(preset?[...preset.objects,...preset.modules,preset.objects,preset.modules,preset.canvas,preset]:[]);
    recordSnapshotPreparation(performance.now()-started);
   }
   const current=latest.current,root=windowDockRoot(current.value,host);
   const workspace={...current.value,root,panels:current.value.panels.filter(p=>panelHost(p)===host&&p.window==='open').map(({host:_,window:__,...p})=>p),detached:{}};
   if(snapshots.changed(`layout:${host}`,workspace))bus.current?.send({session,host,type:'layout',workspace});
   let changed=false,forceFrame=false;
   for(const panel of current.value.panels.filter(p=>p.window==='open'&&panelHost(p)===host))try{
    const handlers:Callbacks=new Map(),started=performance.now(),tree=encodeLinkedPanel(current.render(panel,dockLeaves(root).some(l=>l.active===panel.id)),handlers,stableWire);recordPanelEncode(performance.now()-started);callbacks.current.set(panel.id,handlers);
    const payload={panel:panel.id,tree,physicsTests:[...physicsTest],epoch:epoch.current.revision,ui:panelUiStore(panel.id).snapshot()};
    const panelKey=panelSnapshotKey(host,panel.id);if(panelSnapshots.changed(panelKey,tree,{panel:payload.panel,physicsTests:payload.physicsTests,epoch:payload.epoch,ui:payload.ui})){changed=true;if(!initializedPanels.has(panelKey)){initializedPanels.add(panelKey);forceFrame=true;}bus.current?.send({session,host,type:'snapshot',...payload});}
   }catch(e){setError(String(e));}
   if(changed)sendFrame(host,forceFrame);
  };
  void createLinkBus(session,message=>{
   const current=latest.current.value,host=message.host;if(!current.panels.some(p=>p.window==='open'&&panelHost(p)===host))return;
   if(message.type==='frame-ack'&&typeof message.sequence==='number'&&frameAckMatchesEndpoint(message.frameEndpoint,bus.current?.endpointId)){recordFrameAck();if(linkedHostNeedsFrames(current,host))frames.acknowledge(host,message.sequence);else frames.reset(host);}
   if(message.type==='physics-test'&&typeof message.key==='string'){
    const preset=(latest.current.context as {preset?:RigPreset}|undefined)?.preset;
    if(preset&&physicsConfig(preset.modules).some(chain=>chain.name===message.key)){
     const v=message.value;if(v===null)physicsTest.delete(message.key);else if(v&&['x','y','rotation'].every(key=>typeof v[key]==='number'&&Number.isFinite(v[key])))physicsTest.set(message.key,{x:v.x,y:v.y,rotation:v.rotation,xyEnabled:v.xyEnabled===true,rotationEnabled:v.rotationEnabled===true});
    }
   }
   if(message.type==='flush-result'){const waiter=flushWaiters.current.get(message.request);if(waiter){clearTimeout(waiter.timer);flushWaiters.current.delete(message.request);if(message.error)waiter.reject(new Error(message.error));else waiter.resolve();}}
   if(message.type==='drag-state')broadcastDrag(message.drag??null);
   if(message.type==='drop'&&message.drag)move(message.drag,host,message.target??null,message.edge,message.before);
   if(message.type==='detach-drag'&&message.drag)detachDrag(message.drag,message.point);
   if(message.type==='undo'||message.type==='redo'||message.type==='save'||message.type==='saveAs')latest.current.historyActions?.[message.type]?.();
   if(message.type==='hello'){const newPeer=peers.get(host)!==message.endpoint;if(newPeer)frames.reset(host);if(newPeer||message.needsSnapshot===true){peers.set(host,message.endpoint);snapshots.forget(`layout:${host}`);for(const panel of current.panels.filter(p=>panelHost(p)===host)){const key=panelSnapshotKey(host,panel.id);panelSnapshots.forget(key);initializedPanels.delete(key);}}setStarting(list=>list.includes(host)?list.filter(id=>id!==host):list);ready.current.add(host);clearTimeout(startup.current.get(host));startup.current.delete(host);bus.current?.send({session,host,type:'heartbeat'});snapshot(host);}
   if(message.type==='layout-edit'){
    const local=readWorkspace(message.workspace);const ids=new Set(dockLeaves(local.root).flatMap(l=>l.tabs));
    const existing=current.panels.filter(p=>panelHost(p)!==host||!p.window);
    // Metadata from another host may not be retargeted by a linked layout edit.
    const localPanels=local.panels.filter(p=>!current.panels.some(old=>old.id===p.id&&(!old.window||panelHost(old)!==host)));
    const next={...current,panels:[...existing,...localPanels.map(p=>({...p,host,window:ids.has(p.id)?'open' as const:'hidden' as const}))],detached:{...current.detached,[host]:local.root}};
    change(next);bus.current?.send({session,host,type:'layout',ack:message.request,workspace:local});
   }
   if(message.type==='open-shortcuts')window.dispatchEvent(new Event('yappy-open-shortcuts'));
   if(message.type==='return')returnHost(host);
   if(message.type==='hide')change({...current,panels:current.panels.map(p=>panelHost(p)===host&&p.window==='open'?{...p,window:'hidden'}:p)});
   if(message.type==='ui'&&typeof message.panel==='string'&&current.panels.some(p=>p.id===message.panel&&panelHost(p)===host)&&message.values&&typeof message.values==='object')panelUiStore(message.panel).replace(message.values);
   if(message.type==='invoke'&&typeof message.request==='string'&&typeof message.callback==='string'){
    const key=`${host}:${message.request}`;let result=results.get(key);if(!result){result=Promise.resolve().then(()=>{const p=latest.current.value.panels.find(p=>p.id===message.panel&&p.window==='open'&&panelHost(p)===host);if(!p)throw new Error('Панель перемещена или закрыта.');if(message.epoch!==epoch.current.revision&&!['checkScript','onPreviewState','onActivatePreview'].includes(message.callback.split('.').at(-1)!)){
     const name=message.callback.split('.').at(-1),before=contexts.current.get(message.epoch),now=latest.current.context as {preset?:object;selection?:unknown}|undefined;
     const stream=p.kind==='scene'&&['onDragStart','onDragObjects','onTransform','onArtMesh','onPivot','onPenPoints'].includes(name);
     const previous=before?.preset.deref();const cleanup=p.kind==='scene'&&['onDragEnd','onPenDragEnd'].includes(name);
     if(!cleanup&&!(stream&&previous&&now?.preset&&before?.selection===now.selection&&canContinueSceneEdit(previous,now.preset,p.id)))throw new Error('Устаревшее действие не применено. Черновик сохранён.');
    }const callback=callbacks.current.get(p.id)?.get(message.callback);if(!callback)throw new Error('Действие недоступно.');return callback(...decodePanel(message.args,()=>{throw new Error('Callback arguments are not executable');}));}).then(result=>({session,host,type:'result',request:message.request,value:encodePanel(result,new Map())})).catch(e=>({session,host,type:'result',request:message.request,error:String(e)}));results.set(key,result);while(results.size>256)results.delete(results.keys().next().value!);}void result.then(reply=>bus.current?.send(reply));
   }
  }).then(transport=>{if(disposed)transport.close();else bus.current=transport;}).catch(e=>setError(String(e)));
  let lastFrame=-Infinity;const stopFrames=onFrameProduced(()=>{if(!frameRef||performance.now()-lastFrame<33)return;lastFrame=performance.now();for(const host of new Set(latest.current.value.panels.filter(p=>p.window==='open').map(panelHost)))sendFrame(host);});
  const timer=setInterval(()=>{const panels=latest.current.value.panels.filter(p=>p.window==='open'),hosts=new Set(panels.map(panelHost));frames.retain(new Set([...hosts].filter(host=>linkedHostNeedsFrames(latest.current.value,host))));frames.flushExpired();for(const host of peers.keys())if(!hosts.has(host))peers.delete(host);snapshots.retain(new Set([...hosts].map(h=>`layout:${h}`)));panelSnapshots.retain(new Set(panels.map(p=>panelSnapshotKey(panelHost(p),p.id))));for(const id of callbacks.current.keys())if(!panels.some(p=>p.id===id))callbacks.current.delete(id);const activePanelKeys=new Set(panels.map(p=>panelSnapshotKey(panelHost(p),p.id)));for(const key of initializedPanels)if(!activePanelKeys.has(key))initializedPanels.delete(key);for(const host of hosts)snapshot(host);},150);
  const unload=()=>{for(const [host,handle] of windows.current){bus.current?.send({session,host,type:'owner-closed'});void handle.close().catch(()=>{});}windows.current.clear();};window.addEventListener('beforeunload',unload);
  return()=>{disposed=true;window.removeEventListener('beforeunload',unload);unload();frames.clear();stopFrames();clearInterval(timer);for(const timeout of startup.current.values())clearTimeout(timeout);startup.current.clear();bus.current?.close();bus.current=null;};
 },[enabled,session]);
 useEffect(()=>{if(!enabled)return;const hosts=new Set(value.panels.filter(p=>p.window==='open').map(panelHost));for(const [host,handle] of windows.current)if(!hosts.has(host)){windows.current.delete(host);ready.current.delete(host);clearTimeout(startup.current.get(host));startup.current.delete(host);closeTracked(host,handle);}for(const host of hosts){const panel=value.panels.find(p=>p.window==='open'&&panelHost(p)===host)!;launch(panel);}},[value,enabled]);
 const waitReady=async(hosts:string[],signal:AbortSignal)=>{const deadline=Date.now()+15000;while(!hosts.every(host=>ready.current.has(host))){if(signal.aborted)throw new DOMException('Тест отменён','AbortError');if(Date.now()>deadline)throw new Error('Тестовые окна не подключились.');await new Promise(resolve=>setTimeout(resolve,100));}};
 const waitClosed=async(hosts:string[])=>{const deadline=Date.now()+15000;while(true){const failed=hosts.find(host=>closeFailures.current.has(host));if(failed)throw new Error(`Закрытие тестового окна не подтверждено: ${closeFailures.current.get(failed)}`);if(hosts.every(host=>!windows.current.has(host)&&!opening.current.has(host)&&!closing.current.has(host)))return;if(Date.now()>deadline)throw new Error('Закрытие тестовых окон не подтверждено за 15 секунд.');await new Promise(resolve=>setTimeout(resolve,100));}};
 return {waitReady,waitClosed,error,starting,flushAll,drag,broadcastDrag,move,detachDrag,detach:(panel:PanelInstance)=>{flushEditors();const host=panel.window?crypto.randomUUID():panel.id;change(moveWorkspacePanel(latest.current.value,panel.id,host,null,'center'));},show:(panel:PanelInstance)=>{const current=latest.current.value;const host=panelHost(panel);const root=current.detached[host];change({...current,panels:current.panels.map(p=>p.id===panel.id?{...p,window:'open'}:p),detached:{...current.detached,[host]:dockLeaves(root??null).some(l=>l.tabs.includes(panel.id))?root:placeDockTab(root??null,panel.id,null,'center')}});},restore:(next:Workspace)=>{flushEditors();change(readWorkspace(next));}};
}
