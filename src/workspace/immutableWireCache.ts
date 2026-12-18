import type {WireValue} from './linkWire';
/** Owner-supplied immutable data can be reused across context revisions.
 * Values and validity are weakly held; no callbacks, refs or frames are cached. */
export class ImmutableWireCache {
 private sources=new WeakSet<object>();
 private entries=new WeakMap<object,Map<string,WireValue>>();
 private validity=new WeakMap<object,boolean>();
 constructor(values:unknown[]){this.setSources(values);}
 /** Replace the eligible roots, but keep weak entries for unchanged subtrees. */
 setSources(values:unknown[]){
  this.sources=new WeakSet<object>();
  const roots=new WeakSet<object>();
  for(const value of values)if(value&&typeof value==='object')roots.add(value);
  for(const value of values)if(value&&typeof value==='object'&&isPlainData(value,this.validity,roots))this.sources.add(value);
 }
 get(value:object,path:string){return this.sources.has(value)?this.entries.get(value)?.get(path):undefined;}
 set(value:object,path:string,wire:WireValue){
  if(!this.sources.has(value))return;
  let paths=this.entries.get(value);if(!paths){paths=new Map();this.entries.set(value,paths);}
  // Repeated reorderings must not retain indefinitely many path-specific trees.
  if(!paths.has(path)&&paths.size>=4)paths.delete(paths.keys().next().value!);
  paths.set(path,wire);
 }
}
/** Iterative post-order validation, memoized for immutable object identities.
 * Reject accessors, functions, non-plain objects, cycles and keys that could
 * introduce path-sensitive wire refs/aliases. Such values take the old path. */
function isPlainData(root:object,memo:WeakMap<object,boolean>,roots:WeakSet<object>):boolean{
 const known=memo.get(root);if(known!==undefined)return known;
 type Node={item:object;keys:string[];next:number;valid:boolean};
 const active=new WeakSet<object>();
 const frame=(item:object):Node=>{
  const proto=Object.getPrototypeOf(item);
  return {item,keys:Object.keys(item),next:0,valid:proto===Object.prototype||proto===Array.prototype||proto===null};
 };
 const stack:Node[]=[frame(root)];active.add(root);
 while(stack.length){
  const node=stack[stack.length-1];
  if(!node.valid||node.next===node.keys.length){
   const valid=node.valid;if(roots.has(node.item))memo.set(node.item,valid);active.delete(node.item);stack.pop();
   if(!valid&&stack.length)stack[stack.length-1].valid=false;
   continue;
  }
  const key=node.keys[node.next++];
  if(key==='props'||key==='frameRef'||key.includes('.')){node.valid=false;continue;}
  const descriptor=Object.getOwnPropertyDescriptor(node.item,key);
  if(!descriptor||!('value' in descriptor)){node.valid=false;continue;}
  const value=descriptor.value;
  if(value===null||value===undefined||['string','number','boolean'].includes(typeof value))continue;
  if(typeof value!=='object'){node.valid=false;continue;}
  if(active.has(value)){node.valid=false;continue;}
  const cached=memo.get(value);if(cached!==undefined){if(!cached)node.valid=false;continue;}
  active.add(value);stack.push(frame(value));
 }
 return memo.get(root)===true;
}
