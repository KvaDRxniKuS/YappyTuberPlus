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
