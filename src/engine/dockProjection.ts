import {dockLeaves,findDock,moveWorkspaceNode,moveWorkspacePanel,rootOf,type DockEdge,type DockNode,type Workspace} from './workspace';
import type {SharedDockDrag} from './workspaceDrag';
export interface DockRect {left:number;top:number;width:number;height:number}
export function projectDockLeaves(root:DockNode|null,rect:DockRect,gap=8):Map<string,DockRect>{
 const result=new Map<string,DockRect>();
 const visit=(node:DockNode|null,r:DockRect)=>{if(!node)return;if(node.type==='tabs'){for(const id of node.tabs)result.set(id,r);return;}
  const horizontal=node.axis==='row',size=Math.max(0,(horizontal?r.width:r.height)-gap),first=size*node.ratio,second=size-first;
  visit(node.first,{...r,...(horizontal?{width:first}:{height:first})});
  visit(node.second,{...r,...(horizontal?{left:r.left+first+gap,width:second}:{top:r.top+first+gap,height:second})});
 };visit(root,rect);return result;
}
/** Preview the same remove/collapse/insert operation as commit, not the old DOM target. */
export function projectDockDrop(workspace:Workspace,drag:SharedDockDrag,host:string|null,target:string,edge:DockEdge,rect:DockRect,before?:string):DockRect|null{
 // Linked hosts receive a local view of their tree (host metadata stripped).
 const local=host!==null;
 const source=local?(drag.source===host?null:drag.source):drag.source;
 let model=workspace,ids:string[],next:Workspace;
 const incoming=drag.node?findDock(rootOf(model,source),drag.node):null;
 if(drag.panel&&model.panels.some(p=>p.id===drag.panel)){
  ids=[drag.panel];next=moveWorkspacePanel(model,drag.panel,null,target,edge,before);
 }else if(incoming){ids=dockLeaves(incoming).flatMap(l=>l.tabs);next=moveWorkspaceNode(model,source,drag.node!,null,target,edge);}
 else {const ghost='__dock_preview__';ids=[ghost];model={...model,panels:[...model.panels,{id:ghost,kind:'scene',binding:'auto'}]};next=moveWorkspacePanel(model,ghost,null,target,edge,before);}
 if(next===model)return null;
 const projected=projectDockLeaves(next.root,rect),areas=ids.flatMap(id=>projected.get(id)?[projected.get(id)!]:[]);if(!areas.length)return null;
 const left=Math.min(...areas.map(r=>r.left)),top=Math.min(...areas.map(r=>r.top));
 return {left,top,width:Math.max(...areas.map(r=>r.left+r.width))-left,height:Math.max(...areas.map(r=>r.top+r.height))-top};
}
