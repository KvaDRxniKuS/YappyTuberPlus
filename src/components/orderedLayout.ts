/** Rendering (wrapped rows / grid) never changes this canonical linear order. */
export function moveItem<T>(items:readonly T[],from:number,to:number,after=false):T[]{
 if(from<0||to<0||from>=items.length||to>=items.length||from===to)return [...items];
 const next=[...items],item=next.splice(from,1)[0];let index=to+(after?1:0);if(from<index)index--;next.splice(index,0,item);return next;
}
export const MODULE_DRAG='application/x-yappy-module';
export const NODE_DRAG='application/x-yappy-physics-node';
