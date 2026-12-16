import type {Vec2} from '../types';
export interface PointBounds {left:number;top:number;right:number;bottom:number}
export type PointHandle='move'|'nw'|'n'|'ne'|'e'|'se'|'s'|'sw'|'w'|'rotate'|'pivot';
export function artPointBounds(points:Vec2[]):PointBounds|null{
 if(!points.length)return null;return {left:Math.min(...points.map(p=>p.x)),top:Math.min(...points.map(p=>p.y)),right:Math.max(...points.map(p=>p.x)),bottom:Math.max(...points.map(p=>p.y))};
}
export function pointHandles(b:PointBounds,zoom:number,pivot:Vec2){const x=(b.left+b.right)/2,y=(b.top+b.bottom)/2;return [
 ['nw',b.left,b.top],['n',x,b.top],['ne',b.right,b.top],['e',b.right,y],['se',b.right,b.bottom],['s',x,b.bottom],['sw',b.left,b.bottom],['w',b.left,y],['rotate',x,b.top-24/zoom],['pivot',pivot.x,pivot.y],
 ].map(([kind,x,y])=>({kind:kind as PointHandle,point:{x:x as number,y:y as number}}));}
export function hitPointFrame(b:PointBounds,point:Vec2,zoom:number,pivot:Vec2):PointHandle|null{
 // Pivot is deliberately after border handles for flat selections.
 for(const h of pointHandles(b,zoom,pivot))if(Math.hypot(h.point.x-point.x,h.point.y-point.y)<7/zoom)return h.kind;
 return point.x>=b.left&&point.x<=b.right&&point.y>=b.top&&point.y<=b.bottom?'move':null;
}
export function transformArtPoint(p:Vec2,start:Vec2,end:Vec2,b:PointBounds,handle:PointHandle,pivot:Vec2,proportional=false):Vec2{
 if(handle==='move'){let dx=end.x-start.x,dy=end.y-start.y;if(proportional){if(Math.abs(dx)>=Math.abs(dy))dy=0;else dx=0;}return {x:p.x+dx,y:p.y+dy};}
 if(handle==='rotate'){let angle=Math.atan2(end.y-pivot.y,end.x-pivot.x)-Math.atan2(start.y-pivot.y,start.x-pivot.x);if(proportional)angle=Math.round(angle/(Math.PI/12))*Math.PI/12;const x=p.x-pivot.x,y=p.y-pivot.y;return {x:pivot.x+x*Math.cos(angle)-y*Math.sin(angle),y:pivot.y+x*Math.sin(angle)+y*Math.cos(angle)};}
 if(handle==='pivot')return p;
 let sx=1,sy=1;
 if(/[ew]/.test(handle))sx=Math.abs(start.x-pivot.x)>1e-6?(end.x-pivot.x)/(start.x-pivot.x):1;
 if(/[ns]/.test(handle))sy=Math.abs(start.y-pivot.y)>1e-6?(end.y-pivot.y)/(start.y-pivot.y):1;
 if(proportional){const s=Math.abs(sx-1)>Math.abs(sy-1)?sx:sy;sx=s;sy=s;}
 return {x:pivot.x+(p.x-pivot.x)*sx,y:pivot.y+(p.y-pivot.y)*sy};
}
