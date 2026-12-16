import {rememberWorkspaceTest,completeWorkspaceTest} from '../workspace/workspaceStressRecovery';
import {smoothScrollBy} from '../workspace/useScrollMotion';
import {DockActiveShape} from './DockActiveShape';
import {MotionTabContent} from './MotionTabContent';
import {runWorkspaceStress} from '../workspace/workspaceStress';
import {resizeDockDivider} from '../engine/dockResize';
import {useDockSuggestMotion} from '../workspace/useDockSuggestMotion';
import {useDockTabMotion} from "../workspace/useDockTabMotion";
import {ContextMenu} from './ContextMenu';
import {WorkspaceViewDialog} from './WorkspaceViewDialog';
import {useWorkspaceProfiles} from '../workspace/useWorkspaceProfiles';
import {projectDockDrop,dockSplitRegions,dockSplitTarget,dockTabInsertion,dockOuterTarget,dockOuterRegions} from '../engine/dockProjection';
import {useNativeDragOut} from '../workspace/useNativeDragOut';
import type {SharedDockDrag,DesktopPoint} from '../engine/workspaceDrag';
import {useLinkedPanels} from '../workspace/useLinkedPanels';
import {PanelUiProvider} from '../workspace/panelUi';
import {useEffect,useLayoutEffect,useRef,useState,type ReactNode} from 'react';
import {createPortal} from 'react-dom';
import {Settings,X,Copy} from 'lucide-react';
import {defaultWorkspace,activateDockTab,dockId,dockLeaves,filterDock,mapDock,moveWorkspaceNode,moveWorkspacePanel,placeDockTab,readWorkspace,PANEL_TITLES,type DockEdge,type DockNode,type PanelInstance,type PanelKind,type Workspace} from '../engine/workspace';
/** Native HTML drag images follow the pointer; docking uses only its target preview. */
function suppressDockDragImage(dataTransfer:DataTransfer){
 const image=document.createElement('canvas');image.width=1;image.height=1;
 Object.assign(image.style,{position:'fixed',left:'0',top:'0',width:'1px',height:'1px',opacity:'0',pointerEvents:'none'});
 document.body.appendChild(image);dataTransfer.setDragImage(image,0,0);requestAnimationFrame(()=>image.remove());
}
export interface DockApi {stress:(signal:AbortSignal,measure:(stage:string,signal?:AbortSignal)=>Promise<string>,progress:(stage:string)=>void,inspect?:(stage:string)=>Promise<void>,recoverySignal?:AbortSignal)=>Promise<unknown>;showView:()=>void;flush:()=>Promise<void>;openReference:(kind:PanelKind,binding:string)=>void;open:(kind:PanelKind,binding?:string,copy?:boolean)=>void}
export interface RemoteDockActions {host:string;drag:SharedDockDrag|null;broadcastDrag:(drag:SharedDockDrag|null)=>void;move:(drag:SharedDockDrag,target:string|null,edge:DockEdge,before?:string)=>void;detach:(drag:SharedDockDrag,point?:DesktopPoint)=>void}
interface Props {historyActions?:{undo:()=>void;redo:()=>void;save?:()=>void;saveAs?:()=>void};frameRef?:React.RefObject<import("../types").RigFrame|null>;remote?:RemoteDockActions;commandContext?:unknown;value:Workspace;onChange:(value:Workspace)=>void;render:(panel:PanelInstance,active:boolean)=>ReactNode;apiRef:React.MutableRefObject<DockApi|null>}
/** Structural changes can move tabs even when leaf order is unchanged. Ratios
 * are intentionally omitted: dragging a divider must track the pointer directly. */
function dockMotionStructure(node:DockNode|null):unknown{
 if(!node)return null;
 return node.type==='tabs'?[node.id,node.tabs]:[node.id,node.axis,dockMotionStructure(node.first),dockMotionStructure(node.second)];
}
function DockSlot({active,tabs,slots}:{active:string;tabs:string[];slots:React.MutableRefObject<Map<string,HTMLDivElement>>}){return <MotionTabContent value={active} index={tabs.indexOf(active)} orientation="horizontal" className="dock-slot" onElement={(element,id)=>{if(element)slots.current.set(id,element);else slots.current.delete(id);}}/>;}
/** Each panel has one stable portal container. Reparent containers, never remount editors. */
export function DockWorkspace({value,onChange,render,apiRef,remote,commandContext,frameRef,historyActions}:Props){
 const linked=useLinkedPanels(value,onChange,render,commandContext,!remote,frameRef,historyActions);
 const [stressActive,setStressActive]=useState(false);
 const [settings,setSettings]=useState(false);
 const [tabMenu,setTabMenu]=useState<{id:string;x:number;y:number}|null>(null);
 const [book,setBook]=useWorkspaceProfiles(value,!remote&&!stressActive);
 const [localDrag,setDrag]=useState<SharedDockDrag|null>(null),[hover,setHover]=useState<{id:string;edge:DockEdge|null;before?:string;header?:boolean;outer?:boolean}|null>(null);
 const drag=localDrag??remote?.drag??linked.drag;
 useEffect(()=>{if(!drag)setHover(null);},[drag]);
 const dragEndTimer=useRef<ReturnType<typeof setTimeout>|undefined>(undefined);
 useEffect(()=>()=>clearTimeout(dragEndTimer.current),[]);
 const broadcast=(next:SharedDockDrag|null)=>{clearTimeout(dragEndTimer.current);setDrag(next);if(remote)remote.broadcastDrag(next);else linked.broadcastDrag(next);};
 const [nativeError,setNativeError]=useState('');
 const native=useNativeDragOut((source,point)=>{if(remote)remote.detach(source,point);else linked.detachDrag(source,point);broadcast(null);},()=>broadcast(null),e=>setNativeError(String(e)));
 const startDrag=(value:{panel?:string;node?:string})=>{captureTabs();capturePanels();const source={...value,source:remote?.host??null};native.begin(source);broadcast(source);};
 useEffect(()=>{if(!remote?.drag&&!linked.drag&&!localDrag)native.cancel();},[remote?.drag,linked.drag,localDrag]);
 useEffect(()=>{const wheel=(event:WheelEvent)=>{const header=(event.target as HTMLElement)?.closest<HTMLElement>('.dock-tabs');if(!header||header.scrollWidth<=header.clientWidth)return;event.preventDefault();smoothScrollBy(header,event.deltaY||event.deltaX,0);};document.addEventListener('wheel',wheel,{passive:false});return()=>document.removeEventListener('wheel',wheel);},[]);
 const surface=useRef<HTMLDivElement|null>(null);
 useDockSuggestMotion(surface);
 const motionStructure=JSON.stringify(dockMotionStructure(value.root));
 const captureTabs=useDockTabMotion(surface,motionStructure,'[data-dock-tab], [data-dock-action]','tabMove');
 const capturePanels=useDockTabMotion(surface,motionStructure,'.dock-leaf','panelMove');
 const projection=drag&&hover?.edge&&!hover.header&&surface.current?projectDockDrop(value,drag,remote?.host??null,hover.id,hover.edge,{left:0,top:0,width:surface.current.clientWidth,height:surface.current.clientHeight},hover.before):null;
 const hoverElement=hover&&surface.current?Array.from(surface.current.querySelectorAll<HTMLElement>('[data-dock-node]')).find(el=>el.dataset.dockNode===hover.id):null;
 const hoverBox=hoverElement?.getBoundingClientRect(),surfaceBox=surface.current?.getBoundingClientRect();
 const zones=drag&&hoverBox&&surfaceBox?{left:hoverBox.left-surfaceBox.left,top:hoverBox.top-surfaceBox.top,width:hoverBox.width,height:hoverBox.height}:null;
 const containers=useRef(new Map<string,HTMLDivElement>()),slots=useRef(new Map<string,HTMLDivElement>()),parking=useRef<HTMLDivElement|null>(null),visited=useRef(new Set<string>());
 for(const leaf of dockLeaves(value.root))visited.current.add(leaf.active);
 for(const panel of value.panels)if(!containers.current.has(panel.id))containers.current.set(panel.id,document.createElement('div'));
 useLayoutEffect(()=>{for(const panel of value.panels){const container=containers.current.get(panel.id)!;container.className='dock-panel-content';const slot=slots.current.get(panel.id)??parking.current;if(slot&&container.parentElement!==slot)slot.appendChild(container);}});
 const open=(kind:PanelKind,binding='auto',copy=false)=>{
  const existing=!copy&&value.panels.find(p=>p.kind===kind&&p.binding===binding);
  if(existing&&existing.window){linked.show(existing);return;}
  const panel=existing||{id:dockId(),kind,binding};const leaf=dockLeaves(value.root).find(l=>l.tabs.includes(panel.id));
  onChange({...value,panels:existing?value.panels:[...value.panels,panel],root:leaf?mapDock(value.root,leaf.id,n=>n.type==='tabs'?activateDockTab(n,panel.id):n):placeDockTab(value.root,panel.id,dockLeaves(value.root).at(-1)?.id??null,'center')});
 };
 apiRef.current={stress:async(signal,measure,progress,inspect,recoverySignal)=>{if(remote||stressActive)throw new Error('Тест уже выполняется или окно не является владельцем.');setStressActive(true);try{rememberWorkspaceTest(value);return await runWorkspaceStress({initial:value,apply:onChange,flush:linked.flushAll,signal,recoverySignal,measure,progress,inspect,waitReady:linked.waitReady,waitClosed:linked.waitClosed});}finally{try{completeWorkspaceTest(value);}finally{setStressActive(false);}}},showView:()=>setSettings(true),open,flush:linked.flushAll,openReference:(kind,binding)=>{const old=value.panels.find(p=>p.kind===kind&&p.binding===binding&&(p.window==='hidden'||!p.window&&!dockLeaves(value.root).some(l=>l.tabs.includes(p.id))));if(old){if(old.window)linked.show(old);else linked.detach(old);return;}const id=dockId();onChange({...value,panels:[...value.panels,{id,kind,binding,host:id,window:'open'}],detached:{...value.detached,[id]:{id:dockId(),type:'tabs',tabs:[id],active:id}}});}};
 const close=(id:string)=>{window.dispatchEvent(new Event('yappy-flush-editors'));onChange({...value,root:filterDock(value.root,tab=>tab!==id)});};
 const reset=()=>{window.dispatchEvent(new Event('yappy-flush-editors'));onChange(defaultWorkspace());};
 const drop=()=>{if(!drag||!hover?.edge){broadcast(null);setHover(null);return;}native.cancel();if(remote)remote.move(drag,hover.id,hover.edge,hover.before);else linked.move(drag,null,hover.id,hover.edge,hover.before);broadcast(null);setHover(null);};
 const menuPanel=value.panels.find(p=>p.id===tabMenu?.id);
 const tree=(node:DockNode):ReactNode=>{
  if(node.type==='split')return <div key={node.id} data-dock-node={node.id} className={`dock-split dock-${node.axis}`}>
   <div className="dock-branch" style={{flex:`${node.ratio} 1 0`}}>{tree(node.first)}</div>
   <div role="separator" aria-label="Размер панелей" aria-orientation={node.axis==='row'?'vertical':'horizontal'} className="dock-divider" onDoubleClick={()=>onChange({...value,root:mapDock(value.root,node.id,n=>n.type==='split'?{...n,ratio:.5}:n)})} onPointerDown={event=>{
    event.preventDefault();const parent=event.currentTarget.parentElement!,box=parent.getBoundingClientRect(),start=event.clientX,startY=event.clientY,ratio=node.ratio;event.currentTarget.setPointerCapture(event.pointerId);
    const target=event.currentTarget;
    const move=(e:PointerEvent)=>{const span=node.axis==='row'?box.width:box.height,delta=(node.axis==='row'?e.clientX-start:e.clientY-startY)/Math.max(1,span-8);onChange({...value,root:resizeDockDivider(value.root,node.id,ratio+delta,span)});};
    const end=()=>{target.removeEventListener('pointermove',move);target.removeEventListener('pointerup',end);target.removeEventListener('pointercancel',end);};target.addEventListener('pointermove',move);target.addEventListener('pointerup',end);target.addEventListener('pointercancel',end);
   }}/><div className="dock-branch" style={{flex:`${1-node.ratio} 1 0`}}>{tree(node.second)}</div>

  </div>;
  return <section key={node.id} data-dock-node={node.id} className="dock-leaf"><div className={`dock-tabs${hover?.header&&hover.edge==='center'&&hover.id===node.id?" dock-tabs-drop-target":""}`} role="tablist" draggable onDragStart={e=>{if((e.target as HTMLElement).closest('.dock-tab'))return;e.dataTransfer.effectAllowed='move';suppressDockDragImage(e.dataTransfer);e.dataTransfer.setData('application/x-yappy-dock',node.id);startDrag({node:node.id});setHover({id:node.id,edge:'center',header:true});}}>
   <DockActiveShape active={node.active} order={node.tabs.join("|")}/>{node.tabs.map(id=>{const panel=value.panels.find(p=>p.id===id);if(!panel)return null;return <div key={id} data-dock-tab={id} className="dock-tab" onContextMenu={e=>{e.preventDefault();e.stopPropagation();setTabMenu({id,x:e.clientX,y:e.clientY});}} draggable onDragStart={e=>{e.stopPropagation();e.dataTransfer.effectAllowed='move';suppressDockDragImage(e.dataTransfer);e.dataTransfer.setData('application/x-yappy-dock',id);startDrag({panel:id});setHover({id:node.id,edge:'center',before:id,header:true});}}>
    {hover?.header&&hover.edge==='center'&&hover.id===node.id&&hover.before===id&&<span className="dock-insert-marker"/>}<button role="tab" aria-selected={node.active===id} onClick={()=>onChange({...value,root:mapDock(value.root,node.id,n=>n.type==='tabs'?activateDockTab(n,id):n)})}>{PANEL_TITLES[panel.kind]}{panel.binding!=='auto'&&<small title="Закреплённая панель">📌</small>}</button>
    <button className="dock-tab-action" aria-label={`Скрыть: ${PANEL_TITLES[panel.kind]}`} onClick={()=>close(id)}><X size={12}/></button>
    {hover?.header&&hover.edge==='center'&&hover.id===node.id&&!hover.before&&id===node.tabs[node.tabs.length-1]&&<span className="dock-insert-marker dock-insert-end"/>}
   </div>;})}
   <button data-dock-action={node.id} aria-label="Отделить группу" onClick={()=>{const source={source:remote?.host??null,node:node.id};if(remote)remote.detach(source);else linked.detachDrag(source);}}>↗</button></div><DockSlot active={node.active} tabs={node.tabs} slots={slots}/>

  </section>;
 };
 return <>{linked.starting.length>0&&<span role="status" aria-label="Подключение окна" className="dock-connecting">Подключение окна…</span>}{nativeError&&<div role="alert">{nativeError}</div>}{linked.error&&<div role="alert">{linked.error}</div>}
 <div ref={surface} inert={stressActive} className="dock-workspace" onDragEnd={()=>{native.domEnd();setHover(null);dragEndTimer.current=setTimeout(()=>broadcast(null),1000);}} onDragOverCapture={e=>{
  if(!drag)return;e.preventDefault();e.stopPropagation();if(e.dataTransfer)e.dataTransfer.dropEffect='move';const path=e.nativeEvent.composedPath().filter((el):el is HTMLElement=>el instanceof HTMLElement&&!!el.dataset.dockNode);
  const header=(e.target as HTMLElement).closest('.dock-tabs'),leaf=header?.closest<HTMLElement>('[data-dock-node]');
  if(header&&leaf){const tabs=Array.from(header.querySelectorAll<HTMLElement>('[data-dock-tab]')).map(tab=>{const rect=tab.getBoundingClientRect();return {id:tab.dataset.dockTab!,left:rect.left,right:rect.right};});
   const insertion=dockTabInsertion(tabs,e.clientX);if(insertion){const r=header.getBoundingClientRect();if(e.clientX<r.left+24)header.scrollLeft-=18;else if(e.clientX>r.right-24)header.scrollLeft+=18;
    setHover({id:leaf.dataset.dockNode!,edge:'center',before:insertion.before,header:true});return;}
  }
  const outer=[...path].reverse().map(el=>({el,edge:dockOuterTarget(el.getBoundingClientRect(),e.clientX,e.clientY)})).find(item=>item.edge);const el=outer?.el??path[0];if(el)setHover({id:el.dataset.dockNode!,edge:outer?.edge??dockSplitTarget(el.getBoundingClientRect(),e.clientX,e.clientY)??'center',outer:!!outer});
 }} onDragLeave={e=>{if(!(e.relatedTarget instanceof Node)||!e.currentTarget.contains(e.relatedTarget))setHover(null);}} onDropCapture={e=>{if(!drag)return;e.preventDefault();e.stopPropagation();drop();}}>{value.root?tree(value.root):<div className="dock-empty"><button onClick={()=>setSettings(true)}>Открыть панели</button><button onClick={reset}>Стандартная раскладка</button></div>}<div hidden ref={parking}/>{drag&&!hover?.header&&surface.current&&<svg key={`outer:${hover?.id}:${hover?.edge}:${hover?.outer}`} className="dock-outer-zones" viewBox={`0 0 ${surface.current.clientWidth} ${surface.current.clientHeight}`} preserveAspectRatio="none" aria-hidden="true">{dockOuterRegions(surface.current.clientWidth,surface.current.clientHeight).map(({edge,points})=><polygon key={edge} data-outer-edge={edge} className={`dock-outer-region${hover?.outer&&hover.id===value.root?.id&&hover.edge===edge?' zone-active':''}`} points={points.map(p=>p.join(',')).join(' ')}/>)}</svg>}{hover?.outer&&hover.id!==value.root?.id&&zones&&<svg key={`zones:${hover?.id}:${hover?.edge}:${hover?.outer}`} className="dock-drop-zones" style={zones} viewBox={`0 0 ${zones.width} ${zones.height}`} preserveAspectRatio="none" aria-hidden="true">{dockOuterRegions(zones.width,zones.height).map(({edge,points})=><polygon key={edge} data-outer-edge={edge} className={`dock-outer-region${hover.edge===edge?' zone-active':''}`} points={points.map(p=>p.join(',')).join(' ')}/>)}</svg>}{zones&&!hover?.header&&!hover?.outer&&<svg key={`zones:${hover?.id}:${hover?.edge}:${hover?.outer}`} className="dock-drop-zones" style={zones} viewBox="0 0 1 1" preserveAspectRatio="none" aria-hidden="true">{dockSplitRegions().map(({edge,points})=><polygon key={edge} data-dock-edge={edge} className={`dock-drop-region${hover?.edge===edge?' zone-active':''}`} points={points.map(p=>p.join(',')).join(' ')}/>)}<rect data-dock-edge="center" className={`dock-drop-region dock-group-region${hover?.edge==='center'?' zone-active':''}`} x=".36" y=".36" width=".28" height=".28"/></svg>}{projection&&<div key={`preview:${hover?.id}:${hover?.edge}:${hover?.outer}`} className="dock-preview" style={{inset:'auto',...projection}}/>}
 {value.panels.filter(p=>visited.current.has(p.id)).map(panel=>createPortal(<PanelUiProvider panel={panel.id}>{render(panel,dockLeaves(value.root).some(l=>l.active===panel.id))}</PanelUiProvider>,containers.current.get(panel.id)!,panel.id))}</div>
 {tabMenu&&menuPanel&&<ContextMenu x={tabMenu.x} y={tabMenu.y} onClose={()=>setTabMenu(null)} items={[
  {label:`Копия: ${PANEL_TITLES[menuPanel.kind]}`,onSelect:()=>open(menuPanel.kind,menuPanel.binding,true)},
  {label:`Отделить: ${PANEL_TITLES[menuPanel.kind]}`,onSelect:()=>{if(remote)remote.detach({source:remote.host,panel:menuPanel.id});else linked.detach(menuPanel);}},
  {label:`Скрыть: ${PANEL_TITLES[menuPanel.kind]}`,onSelect:()=>close(menuPanel.id)},
 ]}/>}
 {settings&&!remote&&<WorkspaceViewDialog value={value} book={book} setBook={setBook} selectedObject={(commandContext as {selection?:string[]})?.selection?.at(-1)??''} onClose={()=>setSettings(false)} onOpen={(kind,binding)=>open(kind,binding)} onCreate={(kind,binding)=>open(kind,binding,true)} onChange={async next=>{await linked.flushAll();onChange(next);}}/>}</>;
}
