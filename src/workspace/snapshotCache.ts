import {recordSnapshot} from './linkMetrics';
/** Cache serialized payloads, never callback closures or project objects. */
export class SnapshotCache{
 private values=new Map<string,string>();
 changed(key:string,value:unknown){const start=performance.now(),next=JSON.stringify(value),changed=this.values.get(key)!==next;recordSnapshot(next.length,performance.now()-start,changed);if(!changed)return false;this.values.set(key,next);return true;}
 forget(key:string){this.values.delete(key);}
 retain(keys:Set<string>){for(const key of this.values.keys())if(!keys.has(key))this.values.delete(key);}
}
