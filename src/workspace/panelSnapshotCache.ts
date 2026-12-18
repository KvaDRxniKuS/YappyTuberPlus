import {recordSnapshot} from './linkMetrics';
import type {WireValue} from './linkWire';

/** Previous encoded trees contain no callbacks or live project references. Reused
 * immutable wire subtrees compare by identity; all other values are compared.
 * Metadata is serialized every time because UI and physics may be mutable. */
export class PanelSnapshotCache {
 private values=new Map<string,{metadata:string;tree:WireValue}>();
 changed(key:string,tree:WireValue,metadata:unknown){
  const start=performance.now(),encoded=JSON.stringify(metadata),previous=this.values.get(key);
  const changed=!previous||previous.metadata!==encoded||!equalWire(previous.tree,tree);
  recordSnapshot(encoded.length,performance.now()-start,changed);
  if(changed)this.values.set(key,{metadata:encoded,tree});
  return changed;
 }
 forget(key:string){this.values.delete(key);}
 retain(keys:Set<string>){for(const key of this.values.keys())if(!keys.has(key))this.values.delete(key);}
}
/** Iterative comparison avoids depending on JSON serialization for large trees. */
function equalWire(a:unknown,b:unknown):boolean{
 const pending:[unknown,unknown][]=[[a,b]];
 while(pending.length){
  const [left,right]=pending.pop()!;
  if(Object.is(left,right))continue;
  if(!left||!right||typeof left!=='object'||typeof right!=='object')return false;
  if(Array.isArray(left)!==Array.isArray(right))return false;
  const l=Object.keys(left),r=Object.keys(right);if(l.length!==r.length)return false;
  for(let i=0;i<l.length;i++){const key=l[i];if(key!==r[i])return false;pending.push([(left as Record<string,unknown>)[key],(right as Record<string,unknown>)[key]]);}
 }
 return true;
}
