export interface WindowBounds {x:number;y:number;width:number;height:number}
export function recoverWindowBounds(bounds:WindowBounds,monitors:WindowBounds[]):WindowBounds {
 const safe={x:Number.isFinite(bounds.x)?bounds.x:0,y:Number.isFinite(bounds.y)?bounds.y:0,width:Number.isFinite(bounds.width)?Math.max(340,bounds.width):850,height:Number.isFinite(bounds.height)?Math.max(240,bounds.height):750};
 if(!monitors.length)return safe;
 const overlap=(m:WindowBounds)=>Math.max(0,Math.min(safe.x+safe.width,m.x+m.width)-Math.max(safe.x,m.x))*Math.max(0,Math.min(safe.y+safe.height,m.y+m.height)-Math.max(safe.y,m.y));
 const sorted=[...monitors].sort((a,b)=>overlap(b)-overlap(a));const m=sorted[0],width=Math.min(safe.width,m.width),height=Math.min(safe.height,m.height);
 return {x:Math.max(m.x,Math.min(safe.x,m.x+m.width-width)),y:Math.max(m.y,Math.min(safe.y,m.y+m.height-height)),width,height};
}
