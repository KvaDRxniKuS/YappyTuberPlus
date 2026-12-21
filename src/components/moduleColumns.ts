import type {ModuleInstance} from '../types';

/** Persisted explicit columns. Missing/legacy layout means the first column;
 * sorting or resizing must never move a module to another column. */
export function moduleColumns(modules:readonly ModuleInstance[]):ModuleInstance[][] {
 const columns=new Map<number,ModuleInstance[]>();
 for(const module of modules){
  const raw=module.layout?.column;
  const column=typeof raw==='number'&&Number.isSafeInteger(raw)&&raw>=0?raw:0;
  const items=columns.get(column);if(items)items.push(module);else columns.set(column,[module]);
 }
 return [...columns.entries()].sort(([a],[b])=>a-b).map(([,items])=>items.map((item,index)=>({item,index})).sort((a,b)=>{
  const order=(entry:typeof a)=>{const n=entry.item.layout?.columnOrder;return typeof n==='number'&&Number.isSafeInteger(n)&&n>=0?n:entry.index;};
  return order(a)-order(b)||a.index-b.index;
 }).map(entry=>entry.item));
}
export type ModuleDrop='left'|'right'|'before'|'after';

/** Move a whole module; edges insert an explicit column, center reorders in the
 * target column. Empty columns are removed and no width check cancels a drop. */
export function moveModuleColumn(modules:readonly ModuleInstance[],sourceName:string,targetName:string,drop:ModuleDrop):ModuleInstance[]{
 const columns=moduleColumns(modules).map(column=>[...column]);
 const sourceColumn=columns.findIndex(c=>c.some(m=>m.name===sourceName));
 let targetColumn=columns.findIndex(c=>c.some(m=>m.name===targetName));
 if(sourceColumn<0||targetColumn<0)return [...modules];
 if(sourceName===targetName){
  if(drop==='before'||drop==='after')return [...modules];
  const sibling=columns[targetColumn].find(m=>m.name!==sourceName);if(!sibling)return [...modules];
  targetName=sibling.name;
 }
 const sourceIndex=columns[sourceColumn].findIndex(m=>m.name===sourceName);
 const [source]=columns[sourceColumn].splice(sourceIndex,1);
 if(!columns[sourceColumn].length)columns.splice(sourceColumn,1);
 targetColumn=columns.findIndex(c=>c.some(m=>m.name===targetName));
 if(targetColumn<0)return [...modules];
 if(drop==='left'||drop==='right')columns.splice(targetColumn+(drop==='right'?1:0),0,[source]);
 else {const index=columns[targetColumn].findIndex(m=>m.name===targetName);columns[targetColumn].splice(index+(drop==='after'?1:0),0,source);}
 // Layout must not reorder the authoritative module array: simulation,
 // configuration and generated event ordering may depend on that order.
 const placement=new Map<string,{column:number;columnOrder:number}>();
 columns.forEach((column,index)=>column.forEach((item,order)=>placement.set(item.name,{column:index,columnOrder:order})));
 return modules.map(module=>{const next=placement.get(module.name)!;return module.layout?.column===next.column&&module.layout?.columnOrder===next.columnOrder?module:{...module,layout:{...module.layout,...next}};});
}
