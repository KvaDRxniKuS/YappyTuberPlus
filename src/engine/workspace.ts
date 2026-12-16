/** Workspace contains view references only: never project, history or engine state. */
export const PANEL_TITLES={objects:'Объекты',scene:'Сцена',behaviour:'Поведение',states:'Состояния',parameters:'Параметры',shape:'Фигура',inputs:'Входы',modules:'Модули',object:'Скрипт объекта',globals:'Глобальные',assistant:'Ассистент'} as const;
export type PanelKind=keyof typeof PANEL_TITLES;
export interface PanelInstance {id:string;kind:PanelKind;binding:'auto'|string;host?:string;window?:'open'|'hidden'}
export interface DockTabs {id:string;type:'tabs';tabs:string[];active:string;history?:string[]}
export interface DockSplit {id:string;type:'split';axis:'row'|'column';ratio:number;first:DockNode;second:DockNode}
export type DockNode=DockTabs|DockSplit;
export type DockEdge='center'|'left'|'right'|'top'|'bottom';
export interface Workspace {version:1;panels:PanelInstance[];root:DockNode|null;detached:Record<string,DockNode|null>}
let serial=0;
export const dockId=()=>`dock-${Date.now().toString(36)}-${(serial++).toString(36)}`;
export const dockLeaves=(node:DockNode|null):DockTabs[]=>!node?[]:node.type==='tabs'?[node]:[...dockLeaves(node.first),...dockLeaves(node.second)];
export const findDock=(node:DockNode|null,id:string):DockNode|null=>!node?null:node.id===id?node:node.type==='split'?findDock(node.first,id)??findDock(node.second,id):null;
export function mapDock(node:DockNode|null,id:string,fn:(node:DockNode)=>DockNode):DockNode|null {
 if(!node)return null;if(node.id===id)return fn(node);if(node.type==='tabs')return node;
 const first=mapDock(node.first,id,fn)!,second=mapDock(node.second,id,fn)!;return first===node.first&&second===node.second?node:{...node,first,second};
}
export function activateDockTab(node:DockTabs,id:string):DockTabs{return {...node,active:id,history:[id,node.active,...node.history??[]].filter((value,index,all)=>node.tabs.includes(value)&&all.indexOf(value)===index)};}
export function filterDock(node:DockNode|null,keep:(id:string)=>boolean):DockNode|null {
 if(!node)return null;
 if(node.type==='tabs'){const tabs=node.tabs.filter(keep);if(!tabs.length)return null;const history=(node.history??[]).filter(id=>tabs.includes(id));const nearest=tabs[Math.min(Math.max(0,node.tabs.indexOf(node.active)-1),tabs.length-1)];return {...node,tabs,history,active:tabs.includes(node.active)?node.active:history[0]??nearest};}
 const first=filterDock(node.first,keep),second=filterDock(node.second,keep);return first&&second?{...node,first,second}:first??second;
}
export const removeDockTab=(root:DockNode|null,id:string)=>filterDock(root,tab=>tab!==id);
export function placeDockNode(root:DockNode|null,incoming:DockNode,target:string|null,edge:DockEdge):DockNode {
 if(!root)return incoming;
 const at=target?findDock(root,target):root;if(!at)return root;
 if(edge==='center'){
  const leaf=at.type==='tabs'?at:dockLeaves(at)[0];const tabs=dockLeaves(incoming).flatMap(n=>n.tabs);
  return mapDock(root,leaf.id,n=>n.type==='tabs'?{...n,tabs:[...n.tabs,...tabs],active:tabs[0]??n.active}:n)!;
 }
 const before=edge==='left'||edge==='top';
 return mapDock(root,at.id,n=>({id:dockId(),type:'split',axis:edge==='left'||edge==='right'?'row':'column',ratio:.5,first:before?incoming:n,second:before?n:incoming}))!;
}
export function placeDockTab(root:DockNode|null,id:string,target:string|null,edge:DockEdge,before?:string):DockNode{
 if(edge==='center'&&root&&before){
  const at=target?findDock(root,target):root,leaf=at?.type==='tabs'?at:dockLeaves(at??null)[0];
  if(leaf)return mapDock(root,leaf.id,node=>{if(node.type!=='tabs')return node;const tabs=[...node.tabs],index=tabs.indexOf(before);tabs.splice(index<0?tabs.length:index,0,id);return {...node,tabs,active:id};})!;
 }
 return placeDockNode(root,{id:dockId(),type:'tabs',tabs:[id],active:id},target,edge);
}
export const panelHost=(panel:PanelInstance)=>panel.host??panel.id;
export function windowDockRoot(workspace:Workspace,host:string,includeHidden=false){
 return filterDock(workspace.detached[host]??null,id=>workspace.panels.some(p=>p.id===id&&panelHost(p)===host&&(p.window==='open'||includeHidden&&p.window==='hidden')));
}
export function rootOf(workspace:Workspace,host:string|null){return host===null?workspace.root:windowDockRoot(workspace,host);}
function setRoot(workspace:Workspace,host:string|null,root:DockNode|null):Workspace {return host===null?{...workspace,root}:{...workspace,detached:{...workspace.detached,[host]:root}};}
/** Keep a collapsed ancestor target inside its original surviving subtree. */
function survivingTarget(before:DockNode|null,after:DockNode|null,target:string|null):string|null{
 if(!target||findDock(after,target))return target;
 const original=findDock(before,target);if(!original)return null;
 const survivors=new Set(dockLeaves(original).flatMap(l=>l.tabs).filter(id=>dockLeaves(after).some(l=>l.tabs.includes(id))));
 if(!survivors.size)return null;
 const smallest=(node:DockNode|null):DockNode|null=>{
  if(!node)return null;
  if(![...survivors].every(id=>dockLeaves(node).some(l=>l.tabs.includes(id))))return null;
  return node.type==='split'?(smallest(node.first)??smallest(node.second)??node):node;
 };
 return smallest(after)?.id??null;
}
/** Remove first, then resolve target. Invalid/self targets are a no-op. */
export function moveWorkspaceNode(workspace:Workspace,source:string|null,nodeId:string,destination:string|null,target:string|null,edge:DockEdge):Workspace {
 const sourceRoot=rootOf(workspace,source),incoming=findDock(sourceRoot,nodeId);if(!incoming)return workspace;
 if(source===destination&&(!target||findDock(incoming,target)))return workspace;
 if(target&&!findDock(rootOf(workspace,destination),target))return workspace;
 const ids=new Set(dockLeaves(incoming).flatMap(n=>n.tabs));
 let next=setRoot(workspace,source,filterDock(sourceRoot,id=>!ids.has(id)));
 let dest=rootOf(next,destination);
 // Removing a sibling may collapse its parent target. Attach to the surviving root.
 const resolved=survivingTarget(rootOf(workspace,destination),dest,target);
 dest=placeDockNode(dest,incoming,resolved,edge);next=setRoot(next,destination,dest);
 return {...next,panels:next.panels.map(p=>{if(!ids.has(p.id))return p;const {host:_,window:__,...local}=p;return destination===null?local:{...local,host:destination,window:'open'};})};
}
export function moveWorkspacePanel(workspace:Workspace,id:string,destination:string|null,target:string|null,edge:DockEdge,before?:string):Workspace {
 const panel=workspace.panels.find(p=>p.id===id);if(!panel)return workspace;
 if(before===id)return workspace;
 const source=panel.window?panelHost(panel):null,root=rootOf(workspace,source);
 if(target&&!findDock(rootOf(workspace,destination),target))return workspace;
 const leaf=dockLeaves(root).find(n=>n.tabs.includes(id));
 if(leaf?.id===target&&source===destination&&leaf.tabs.length===1)return workspace;
 let next=setRoot(workspace,source,removeDockTab(root,id));
 const dest=rootOf(next,destination),resolved=survivingTarget(rootOf(workspace,destination),dest,target);
 next=setRoot(next,destination,placeDockTab(dest,id,resolved,edge,before));
 return {...next,panels:next.panels.map(p=>{if(p.id!==id)return p;const {host:_,window:__,...local}=p;return destination===null?local:{...local,host:destination,window:'open'};})};
}
export function moveWorkspaceGroup(workspace:Workspace,source:string,destination:string|null,target:string|null,edge:DockEdge){const root=windowDockRoot(workspace,source);return root?moveWorkspaceNode(workspace,source,root.id,destination,target,edge):workspace;}
export function defaultWorkspace():Workspace {
 const tabs=(id:string,items:string[]):DockTabs=>({id,type:'tabs',tabs:items,active:items[0]});
 return {version:1,panels:(Object.keys(PANEL_TITLES) as PanelKind[]).map(kind=>({id:kind,kind,binding:'auto'})),root:{id:'root',type:'split',axis:'row',ratio:.18,first:tabs('tree',['objects']),second:{id:'main',type:'split',axis:'row',ratio:.64,first:tabs('view',['scene']),second:tabs('details',['behaviour','states','parameters','shape','inputs','modules','object','globals','assistant'])}},detached:{}};
}
/** Untrusted persisted layout: bounded depth/count, unique nodes/tabs and valid membership. */
export function readWorkspace(raw:unknown):Workspace {
 if(!raw||typeof raw!=='object')return defaultWorkspace();const r=raw as Record<string,unknown>;
 if(r.version!==1||!Array.isArray(r.panels))return defaultWorkspace();
 const seenPanels=new Set<string>(),panels:PanelInstance[]=[];
 for(const item of r.panels.slice(0,10000)){
  if(!item||typeof item!=='object')continue;const p=item as PanelInstance;
  if(typeof p.id!=='string'||!p.id||seenPanels.has(p.id)||!Object.hasOwn(PANEL_TITLES,p.kind)||typeof p.binding!=='string')continue;
  seenPanels.add(p.id);panels.push({id:p.id,kind:p.kind,binding:p.binding,...(p.window==='open'||p.window==='hidden'?{window:p.window,host:typeof p.host==='string'&&p.host?p.host:p.id}:{})});
 }
 if(!panels.length)return defaultWorkspace();
 const nodeIds=new Set<string>(),used=new Set<string>();let count=0;
 const parse=(value:unknown,host:string|null,depth=0):DockNode|null=>{
  if(!value||typeof value!=='object'||depth>64||++count>20000)return null;const n=value as DockNode;
  if(typeof n.id!=='string'||!n.id||nodeIds.has(n.id))return null;nodeIds.add(n.id);
  if(n.type==='tabs'&&Array.isArray(n.tabs)){
   const tabs=n.tabs.filter(id=>{const p=panels.find(p=>p.id===id);if(!p||used.has(id)||(host===null?!!p.window:!p.window||panelHost(p)!==host))return false;used.add(id);return true;});
   return tabs.length?{id:n.id,type:'tabs',tabs,active:tabs.includes(n.active)?n.active:tabs[0],...(Array.isArray(n.history)?{history:n.history.filter((id,index,all)=>tabs.includes(id)&&all.indexOf(id)===index)}:{})}:null;
  }
  if(n.type!=='split'||!['row','column'].includes(n.axis))return null;
  const first=parse(n.first,host,depth+1),second=parse(n.second,host,depth+1);
  return first&&second?{id:n.id,type:'split',axis:n.axis,ratio:typeof n.ratio==='number'&&Number.isFinite(n.ratio)?Math.max(.05,Math.min(.95,n.ratio)):.5,first,second}:first??second;
 };
 const root=parse(r.root,null),detached:Record<string,DockNode|null>={};
 for(const host of new Set(panels.filter(p=>p.window).map(panelHost))){const data=r.detached&&typeof r.detached==='object'?(r.detached as Record<string,unknown>)[host]:null;const tree=parse(data,host);Object.defineProperty(detached,host,{value:tree,writable:true,enumerable:true,configurable:true});}
 // Never lose an open native panel because its persisted tree was damaged.
 for(const panel of panels)if(panel.window==='open'&&!used.has(panel.id)){const host=panelHost(panel);detached[host]=placeDockTab(detached[host]??null,panel.id,null,'center');}
 return {version:1,panels,root,detached};
}
export function dockTarget(rect:{left:number;top:number;width:number;height:number},x:number,y:number):DockEdge {
 const dx=(x-rect.left)/Math.max(1,rect.width),dy=(y-rect.top)/Math.max(1,rect.height);
 const distances:[DockEdge,number][]=[['left',dx],['right',1-dx],['top',dy],['bottom',1-dy]];distances.sort((a,b)=>a[1]-b[1]);return distances[0][1]<.22?distances[0][0]:'center';
}
