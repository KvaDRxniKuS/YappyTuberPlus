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

export type DockSplitEdge=Exclude<DockEdge,'center'>;
/** Normalized Voronoi regions are shared by the hit test and SVG preview.
 * They do not overlap except on boundaries; ties follow the listed edge order. */
export const DOCK_SPLIT_FRACTION=.36;
export function dockSplitRegions(){
 const t=DOCK_SPLIT_FRACTION,u=1-t;
 return [
  {edge:'left' as const,points:[[0,0],[t,t],[t,u],[0,1]]},
  {edge:'right' as const,points:[[1,0],[u,t],[u,u],[1,1]]},
  {edge:'top' as const,points:[[0,0],[1,0],[u,t],[t,t]]},
  {edge:'bottom' as const,points:[[0,1],[1,1],[u,u],[t,u]]},
 ];
}
export function dockSplitTarget(rect:DockRect,x:number,y:number):DockSplitEdge|null{
 if(rect.width<=0||rect.height<=0)return null;
 const dx=(x-rect.left)/rect.width,dy=(y-rect.top)/rect.height;
 if(dx<0||dy<0||dx>1||dy>1)return null;
 const distances:[DockSplitEdge,number][]=[['left',dx],['right',1-dx],['top',dy],['bottom',1-dy]];
 distances.sort((a,b)=>a[1]-b[1]);return distances[0][1]<DOCK_SPLIT_FRACTION?distances[0][0]:null;
}

/** Header drops only join a group over its tabs or within a small end margin.
 * The midpoint rule handles uneven widths, gaps and a scrolled strip. */
export function dockTabInsertion(tabs:Array<{id:string;left:number;right:number}>,x:number,margin=24):{before?:string}|null{
 if(!tabs.length||x<tabs[0].left-margin||x>tabs[tabs.length-1].right+margin)return null;
 const next=tabs.find(tab=>x<(tab.left+tab.right)/2);
 return next?{before:next.id}:{};
}

/** Outer bands use CSS pixels, clipped on tiny rectangles, with nearest-edge
 * corners. Both the SVG and hit-test consume this geometry. */
export function dockOuterRegions(width:number,height:number,thickness=22){
 const w=Math.max(0,width),h=Math.max(0,height),t=Math.max(0,Math.min(thickness,w/2,h/2));
 return [
  {edge:'left' as const,points:[[0,0],[t,t],[t,h-t],[0,h]]},
  {edge:'right' as const,points:[[w,0],[w-t,t],[w-t,h-t],[w,h]]},
  {edge:'top' as const,points:[[0,0],[w,0],[w-t,t],[t,t]]},
  {edge:'bottom' as const,points:[[0,h],[w,h],[w-t,h-t],[t,h-t]]},
 ];
}
export function dockOuterTarget(rect:DockRect,x:number,y:number,thickness=22):DockSplitEdge|null{
 if(rect.width<=0||rect.height<=0)return null;
 const dx=x-rect.left,dy=y-rect.top;if(dx<0||dy<0||dx>rect.width||dy>rect.height)return null;
 const distances:[DockSplitEdge,number][]=[['left',dx],['right',rect.width-dx],['top',dy],['bottom',rect.height-dy]];
 distances.sort((a,b)=>a[1]-b[1]);return distances[0][1]<Math.min(thickness,rect.width/2,rect.height/2)?distances[0][0]:null;
}
