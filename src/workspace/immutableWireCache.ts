import type {WireValue} from './linkWire';
/** Reuse only plain project data explicitly supplied by the owner for one
 * immutable context revision. Never cache callbacks, refs, elements or frames. */
export class ImmutableWireCache {
 private sources=new WeakSet<object>();
 private entries=new WeakMap<object,Map<string,WireValue>>();
 constructor(values:unknown[]){for(const value of values)if(value&&typeof value==='object'&&isPlainData(value))this.sources.add(value);}
 get(value:object,path:string){return this.sources.has(value)?this.entries.get(value)?.get(path):undefined;}
 set(value:object,path:string,wire:WireValue){if(!this.sources.has(value))return;let paths=this.entries.get(value);if(!paths){paths=new Map();this.entries.set(value,paths);}paths.set(path,wire);}
}
/** Exclude keys which could introduce path-sensitive ref/alias behaviour, custom
 * accessors, non-data objects and cycles. Such values simply use the old path. */
function isPlainData(root:object){
 const seen=new WeakSet<object>(),pending:unknown[]=[root];
 while(pending.length){const value=pending.pop();if(value===null||value===undefined||['string','number','boolean'].includes(typeof value))continue;
  if(typeof value!=='object')return false;
  const item=value as object;if(seen.has(item))return false;seen.add(item);
  const proto=Object.getPrototypeOf(item);if(proto!==Object.prototype&&proto!==Array.prototype&&proto!==null)return false;
  for(const key of Object.keys(item)){if(key==='props'||key==='frameRef'||key.includes('.'))return false;const descriptor=Object.getOwnPropertyDescriptor(item,key);if(!descriptor||!('value' in descriptor))return false;pending.push(descriptor.value);}
 }
 return true;
}
