/** Weak causal links allow only one scene's own gesture stream, not arbitrary stale edits. */
const lineage=new WeakMap<object,{parent:WeakRef<object>;source:string}>();
export function markSceneEdit<T extends object>(before:T,after:T,source:string|null):T {if(source&&before!==after)lineage.set(after,{parent:new WeakRef(before),source});return after;}
export function canContinueSceneEdit(before:object,after:object,source:string):boolean {let current:object|undefined=after;for(let i=0;i<512&&current;i++){if(current===before)return true;const link=lineage.get(current);if(!link||link.source!==source)return false;current=link.parent.deref();}return false;}
