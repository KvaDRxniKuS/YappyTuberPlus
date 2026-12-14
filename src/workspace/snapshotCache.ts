/** Cache serialized payloads, never callback closures or project objects. */
export class SnapshotCache{
 private values=new Map<string,string>();
 changed(key:string,value:unknown){const next=JSON.stringify(value);if(this.values.get(key)===next)return false;this.values.set(key,next);return true;}
 forget(key:string){this.values.delete(key);}
 retain(keys:Set<string>){for(const key of this.values.keys())if(!keys.has(key))this.values.delete(key);}
}
