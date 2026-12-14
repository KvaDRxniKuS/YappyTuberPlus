import {projectDockDrop} from '../engine/dockProjection';
import {useNativeDragOut} from '../workspace/useNativeDragOut';
import type {SharedDockDrag,DesktopPoint} from '../engine/workspaceDrag';
import {useLinkedPanels} from '../workspace/useLinkedPanels';
import {PanelUiProvider} from '../workspace/panelUi';
import {useEffect,useLayoutEffect,useRef,useState,type ReactNode} from 'react';
import {createPortal} from 'react-dom';
import {Settings,X,Copy} from 'lucide-react';
import {defaultWorkspace,dockId,dockLeaves,dockTarget,filterDock,mapDock,moveWorkspaceNode,moveWorkspacePanel,placeDockTab,readWorkspace,PANEL_TITLES,type DockEdge,type DockNode,type PanelInstance,type PanelKind,type Workspace} from '../engine/workspace';
export interface DockApi {flush:()=>Promise<void>;openReference:(kind:PanelKind,binding:string)=>void;open:(kind:PanelKind,binding?:string,copy?:boolean)=>void}
export interface RemoteDockActions {host:string;drag:SharedDockDrag|null;broadcastDrag:(drag:SharedDockDrag|null)=>void;move:(drag:SharedDockDrag,target:string|null,edge:DockEdge,before?:string)=>void;detach:(drag:SharedDockDrag,point?:DesktopPoint)=>void}
interface Props {historyActions?:{undo:()=>void;redo:()=>void};frameRef?:React.RefObject<import("../types").RigFrame|null>;remote?:RemoteDockActions;commandContext?:unknown;value:Workspace;onChange:(value:Workspace)=>void;render:(panel:PanelInstance,active:boolean)=>ReactNode;apiRef:React.MutableRefObject<DockApi|null>}
/** Each panel has one stable portal container. Reparent containers, never remount editors. */
export function DockWorkspace({value,onChange,render,apiRef,remote,commandContext,frameRef,historyActions}:Props){
 const linked=useLinkedPanels(value,onChange,render,commandContext,!remote,frameRef,historyActions);
 const [settings,setSettings]=useState(false),[name,setName]=useState('');
 const [profiles,setProfiles]=useState<Record<string,Workspace>>(()=>{try{return JSON.parse(localStorage.getItem('yappytuberplus.workspaces.saved.v1')??'{}');}catch{return {};}});
 const [localDrag,setDrag]=useState<SharedDockDrag|null>(null),[hover,setHover]=useState<{id:string;edge:DockEdge;before?:string;header?:boolean}|null>(null);
 const drag=localDrag??remote?.drag??linked.drag;
 useEffect(()=>{if(!drag)setHover(null);},[drag]);
 const dragEndTimer=useRef<ReturnType<typeof setTimeout>|undefined>(undefined);
 useEffect(()=>()=>clearTimeout(dragEndTimer.current),[]);
 const broadcast=(next:SharedDockDrag|null)=>{clearTimeout(dragEndTimer.current);setDrag(next);if(remote)remote.broadcastDrag(next);else linked.broadcastDrag(next);};
 const [nativeError,setNativeError]=useState('');
 const native=useNativeDragOut((source,point)=>{if(remote)remote.detach(source,point);else linked.detachDrag(source,point);broadcast(null);},()=>broadcast(null),e=>setNativeError(String(e)));
 const startDrag=(value:{panel?:string;node?:string})=>{const source={...value,source:remote?.host??null};native.begin(source);broadcast(source);};
 useEffect(()=>{if(!remote?.drag&&!linked.drag&&!localDrag)native.cancel();},[remote?.drag,linked.drag,localDrag]);
 useEffect(()=>{const wheel=(event:WheelEvent)=>{const header=(event.target as HTMLElement)?.closest<HTMLElement>('.dock-tabs');if(!header||header.scrollWidth<=header.clientWidth)return;event.preventDefault();header.scrollLeft+=event.deltaY||event.deltaX;};document.addEventListener('wheel',wheel,{passive:false});return()=>document.removeEventListener('wheel',wheel);},[]);
 const surface=useRef<HTMLDivElement|null>(null);
 const projection=drag&&hover&&!hover.header&&surface.current?projectDockDrop(value,drag,remote?.host??null,hover.id,hover.edge,{left:0,top:0,width:surface.current.clientWidth,height:surface.current.clientHeight},hover.before):null;
 const containers=useRef(new Map<string,HTMLDivElement>()),slots=useRef(new Map<string,HTMLDivElement>()),parking=useRef<HTMLDivElement|null>(null),visited=useRef(new Set<string>());
 for(const leaf of dockLeaves(value.root))visited.current.add(leaf.active);
 for(const panel of value.panels)if(!containers.current.has(panel.id))containers.current.set(panel.id,document.createElement('div'));
 useLayoutEffect(()=>{for(const panel of value.panels){const container=containers.current.get(panel.id)!;container.className='dock-panel-content';const slot=slots.current.get(panel.id)??parking.current;if(slot&&container.parentElement!==slot)slot.appendChild(container);}});
 const open=(kind:PanelKind,binding='auto',copy=false)=>{
  const existing=!copy&&value.panels.find(p=>p.kind===kind&&p.binding===binding);
  if(existing&&existing.window){linked.show(existing);return;}
  const panel=existing||{id:dockId(),kind,binding};const leaf=dockLeaves(value.root).find(l=>l.tabs.includes(panel.id));
  onChange({...value,panels:existing?value.panels:[...value.panels,panel],root:leaf?mapDock(value.root,leaf.id,n=>n.type==='tabs'?{...n,active:panel.id}:n):placeDockTab(value.root,panel.id,dockLeaves(value.root).at(-1)?.id??null,'center')});
 };
 apiRef.current={open,flush:linked.flushAll,openReference:(kind,binding)=>{const old=value.panels.find(p=>p.kind===kind&&p.binding===binding&&(p.window==='hidden'||!p.window&&!dockLeaves(value.root).some(l=>l.tabs.includes(p.id))));if(old){if(old.window)linked.show(old);else linked.detach(old);return;}const id=dockId();onChange({...value,panels:[...value.panels,{id,kind,binding,host:id,window:'open'}],detached:{...value.detached,[id]:{id:dockId(),type:'tabs',tabs:[id],active:id}}});}};
 const close=(id:string)=>{window.dispatchEvent(new Event('yappy-flush-editors'));onChange({...value,root:filterDock(value.root,tab=>tab!==id)});};
 const reset=()=>{window.dispatchEvent(new Event('yappy-flush-editors'));onChange(defaultWorkspace());};
 const drop=()=>{if(!drag||!hover)return;native.cancel();if(remote)remote.move(drag,hover.id,hover.edge,hover.before);else linked.move(drag,null,hover.id,hover.edge,hover.before);broadcast(null);setHover(null);};
 const tree=(node:DockNode):ReactNode=>{
  if(node.type==='split')return <div key={node.id} data-dock-node={node.id} className={`dock-split dock-${node.axis}`}>
   <div className="dock-branch" style={{flex:`${node.ratio} 1 0`}}>{tree(node.first)}</div>
   <div role="separator" aria-label="Размер панелей" aria-orientation={node.axis==='row'?'vertical':'horizontal'} className="dock-divider" onDoubleClick={()=>onChange({...value,root:mapDock(value.root,node.id,n=>n.type==='split'?{...n,ratio:.5}:n)})} onPointerDown={event=>{
    event.preventDefault();const parent=event.currentTarget.parentElement!,box=parent.getBoundingClientRect(),start=event.clientX,startY=event.clientY,ratio=node.ratio;event.currentTarget.setPointerCapture(event.pointerId);
    const target=event.currentTarget;
    const move=(e:PointerEvent)=>{const delta=node.axis==='row'?(e.clientX-start)/box.width:(e.clientY-startY)/box.height;onChange({...value,root:mapDock(value.root,node.id,n=>n.type==='split'?{...n,ratio:Math.max(.05,Math.min(.95,ratio+delta))}:n)});};
    const end=()=>{target.removeEventListener('pointermove',move);target.removeEventListener('pointerup',end);target.removeEventListener('pointercancel',end);};target.addEventListener('pointermove',move);target.addEventListener('pointerup',end);target.addEventListener('pointercancel',end);
   }}/><div className="dock-branch" style={{flex:`${1-node.ratio} 1 0`}}>{tree(node.second)}</div>

  </div>;
  return <section key={node.id} data-dock-node={node.id} className="dock-leaf"><div className="dock-tabs" role="tablist" draggable onDragStart={e=>{if((e.target as HTMLElement).closest('.dock-tab'))return;e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('application/x-yappy-dock',node.id);startDrag({node:node.id});}}>
   {node.tabs.map(id=>{const panel=value.panels.find(p=>p.id===id);if(!panel)return null;return <div key={id} data-dock-tab={id} className="dock-tab" draggable onDragStart={e=>{e.stopPropagation();e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('application/x-yappy-dock',id);startDrag({panel:id});}}>
    {hover?.header&&hover.id===node.id&&hover.before===id&&<span className="dock-insert-marker"/>}<button role="tab" aria-selected={node.active===id} onClick={()=>onChange({...value,root:mapDock(value.root,node.id,n=>n.type==='tabs'?{...n,active:id}:n)})}>{PANEL_TITLES[panel.kind]}{!['objects','scene','globals','inputs','modules'].includes(panel.kind)&&<small>{panel.binding==='auto'?'Авто':'📌'}</small>}</button>
    {!remote&&<button className="dock-tab-action" aria-label={`Отделить: ${PANEL_TITLES[panel.kind]}`} onClick={()=>linked.detach(panel)}>↗</button>}
    <button className="dock-tab-action" aria-label={`Копия: ${PANEL_TITLES[panel.kind]}`} onClick={()=>open(panel.kind,panel.binding,true)}><Copy size={11}/></button>
    <button className="dock-tab-action" aria-label={`Скрыть: ${PANEL_TITLES[panel.kind]}`} onClick={()=>close(id)}><X size={12}/></button>
   </div>;})}
   {hover?.header&&hover.id===node.id&&!hover.before&&<span className="dock-insert-marker dock-insert-end"/>}<button aria-label="Отделить группу" onClick={()=>{const source={source:remote?.host??null,node:node.id};if(remote)remote.detach(source);else linked.detachDrag(source);}}>↗</button></div><div className="dock-slot" ref={el=>{if(el)slots.current.set(node.active,el);else slots.current.delete(node.active);}} key={node.active}/>

  </section>;
 };
 return <>{linked.starting.length>0&&<span role="status" aria-label="Подключение окна" className="dock-connecting">Подключение окна…</span>}{nativeError&&<div role="alert">{nativeError}</div>}{linked.error&&<div role="alert">{linked.error}</div>}{!remote&&<div className="dock-tools"><button aria-label="Настроить рабочую область" onClick={()=>setSettings(v=>!v)}><Settings size={15}/> Рабочая область</button></div>}
 <div ref={surface} className="dock-workspace" onDragEnd={()=>{native.domEnd();setHover(null);dragEndTimer.current=setTimeout(()=>broadcast(null),1000);}} onDragOverCapture={e=>{
  if(!drag)return;e.preventDefault();e.stopPropagation();if(e.dataTransfer)e.dataTransfer.dropEffect='move';const path=e.nativeEvent.composedPath().filter((el):el is HTMLElement=>el instanceof HTMLElement&&!!el.dataset.dockNode);
  const header=(e.target as HTMLElement).closest('.dock-tabs'),leaf=header?.closest<HTMLElement>('[data-dock-node]');
  if(header&&leaf){const r=header.getBoundingClientRect();if(e.clientX<r.left+24)header.scrollLeft-=18;else if(e.clientX>r.right-24)header.scrollLeft+=18;const tab=(e.target as HTMLElement).closest<HTMLElement>('[data-dock-tab]');let before:string|undefined;
   if(tab){const rect=tab.getBoundingClientRect();before=e.clientX<rect.left+rect.width/2?tab.dataset.dockTab:tab.nextElementSibling instanceof HTMLElement?tab.nextElementSibling.dataset.dockTab:undefined;}
   setHover({id:leaf.dataset.dockNode!,edge:'center',before,header:true});return;
  }
  const outer=[...path].reverse().find(el=>{const r=el.getBoundingClientRect();return Math.min(e.clientX-r.left,r.right-e.clientX,e.clientY-r.top,r.bottom-e.clientY)<12;});const el=outer??path[0];if(el)setHover({id:el.dataset.dockNode!,edge:dockTarget(el.getBoundingClientRect(),e.clientX,e.clientY)});
 }} onDragLeave={e=>{if(!(e.relatedTarget instanceof Node)||!e.currentTarget.contains(e.relatedTarget))setHover(null);}} onDropCapture={e=>{if(!drag)return;e.preventDefault();e.stopPropagation();drop();}}>{value.root?tree(value.root):<div className="dock-empty"><button onClick={()=>setSettings(true)}>Открыть панели</button><button onClick={reset}>Стандартная раскладка</button></div>}<div hidden ref={parking}/>{projection&&<div className="dock-preview" style={{inset:'auto',...projection}}/>}
 {value.panels.filter(p=>visited.current.has(p.id)).map(panel=>createPortal(<PanelUiProvider panel={panel.id}>{render(panel,dockLeaves(value.root).some(l=>l.active===panel.id))}</PanelUiProvider>,containers.current.get(panel.id)!,panel.id))}</div>
 {settings&&<div className="dock-settings" role="dialog" aria-label="Рабочая область"><h3>Панели и раскладки</h3><button onClick={()=>setSettings(false)} aria-label="Закрыть настройки">×</button>
 {(Object.keys(PANEL_TITLES) as PanelKind[]).map(kind=>{const visible=dockLeaves(value.root).some(l=>l.tabs.some(id=>value.panels.some(p=>p.id===id&&p.kind===kind&&p.binding==='auto')));return <label key={kind}><input type="checkbox" aria-label={PANEL_TITLES[kind]} checked={visible} onChange={()=>visible?onChange({...value,root:filterDock(value.root,id=>!value.panels.some(p=>p.id===id&&p.kind===kind&&p.binding==='auto'))}):open(kind)}/>{PANEL_TITLES[kind]}<button onClick={()=>open(kind,'auto',true)}>Ещё копия</button></label>;})}
 <label>Имя раскладки<input value={name} onChange={e=>setName(e.target.value)}/></label><button disabled={!name.trim()} onClick={()=>{const next={...profiles,[name.trim()]:value};setProfiles(next);localStorage.setItem('yappytuberplus.workspaces.saved.v1',JSON.stringify(next));}}>Сохранить раскладку</button>
 <select aria-label="Сохранённые раскладки" value="" onChange={e=>{const saved=profiles[e.target.value];if(saved)onChange(readWorkspace(saved));}}><option value="" disabled>Выбрать раскладку</option>{Object.keys(profiles).map(key=><option key={key}>{key}</option>)}</select><button onClick={reset}>Стандартная раскладка</button></div>}</>;
}
