/** Mouse pressure is conventionally 0.5 while pressed, not half brush strength.
 * Only pens opt in to hardware pressure. Zero is meaningful: no displacement. */
export function brushPressure(event:{pointerType:string;pressure:number},enabled=true):number {
 if(!enabled||event.pointerType!=="pen")return 1;
 return Number.isFinite(event.pressure)?Math.max(0,Math.min(1,event.pressure)):1;
}

/** Integrate pointer movement, not total displacement times current pressure:
 * changing pressure at rest must not snap already moved vertices backwards. */
export function pressureTravel(total:{x:number;y:number},step:{x:number;y:number},pressure:number){
 return {x:total.x+step.x*pressure,y:total.y+step.y*pressure};
}

export type PressureCurve=[{x:number;y:number},{x:number;y:number},{x:number;y:number}];
export const defaultPressureCurve=():PressureCurve=>[{x:.25,y:.25},{x:.5,y:.5},{x:.75,y:.75}];
/** Three editable knots between fixed zero/full-pressure endpoints. */
export function pressureResponse(value:number,curve:PressureCurve):number{
 const p=Math.max(0,Math.min(1,value)),points=[{x:0,y:0},...curve,{x:1,y:1}];
 for(let i=1;i<points.length;i++){const a=points[i-1],b=points[i];if(p<=b.x)return a.y+(b.y-a.y)*(p-a.x)/(b.x-a.x);}
 return 1;
}
export function movePressureKnot(curve:PressureCurve,index:number,x:number,y:number):PressureCurve{
 const before=index?curve[index-1]:{x:0,y:0},after=index<2?curve[index+1]:{x:1,y:1};
 return curve.map((p,i)=>i===index?{x:Math.max(before.x+.02,Math.min(after.x-.02,x)),y:Math.max(before.y,Math.min(after.y,y))}:p) as PressureCurve;
}

/** A pen response temporarily replaces manual strength/hardness; mouse, touch
 * and unavailable pressure retain manual settings. Radius keeps its multiplier. */
export function pressureBrushValues(event:{pointerType:string;pressure:number},curve:PressureCurve,base:{radius:number;hardness:number;strength?:number},channels:{strength:boolean;radius:boolean;hardness:boolean}){
 const hasPenPressure=event.pointerType==='pen'&&Number.isFinite(event.pressure);
 const response=pressureResponse(brushPressure(event),curve),strength=Math.max(0,Math.min(1,base.strength??1)),hardness=Math.max(0,Math.min(1,base.hardness));
 return {response,strength:hasPenPressure&&channels.strength?response:strength,radius:base.radius*(hasPenPressure&&channels.radius?response:1),hardness:hasPenPressure&&channels.hardness?response:hardness};
}
