import {mapDock,type DockNode,type DockSplit} from './workspace';
const GAP=8,MIN=48;
function minimum(node:DockNode,axis:DockSplit['axis']):number{return node.type==='tabs'?MIN:node.axis===axis?minimum(node.first,axis)+minimum(node.second,axis)+GAP:Math.max(minimum(node.first,axis),minimum(node.second,axis));}
function firstSize(node:DockSplit,available:number,desired:number){const low=minimum(node.first,node.axis),high=available-minimum(node.second,node.axis);return high<low?available*node.ratio:Math.max(low,Math.min(high,desired));}
/** Resize the touching edge only; preserve all non-adjacent divider positions
 * until a minimum-size constraint requires redistribution.
 */
function edge(node:DockNode,axis:DockSplit['axis'],before:number,after:number,side:'start'|'end'):DockNode{
 if(node.type==='tabs')return node;
 if(node.axis!==axis)return {...node,first:edge(node.first,axis,before,after,side),second:edge(node.second,axis,before,after,side)};
 const oldAvailable=Math.max(1,before-GAP),available=Math.max(1,after-GAP),oldFirst=oldAvailable*node.ratio,oldSecond=oldAvailable-oldFirst;
 const first=firstSize(node,available,side==='end'?oldFirst:available-oldSecond),second=available-first;
 return {...node,ratio:first/available,first:edge(node.first,axis,oldFirst,first,side),second:edge(node.second,axis,oldSecond,second,side)};
}
export function resizeDockDivider(root:DockNode|null,id:string,ratio:number,span:number):DockNode|null{
 return mapDock(root,id,node=>{
  if(node.type!=='split')return node;const available=Math.max(1,span-GAP),oldFirst=available*node.ratio,first=firstSize(node,available,available*ratio);
  return {...node,ratio:first/available,first:edge(node.first,node.axis,oldFirst,first,'end'),second:edge(node.second,node.axis,available-oldFirst,available-first,'start')};
 });
}
