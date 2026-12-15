import {test,expect} from "@playwright/test";
import {brushPressure,pressureTravel} from "../../src/engine/brushPressure";
test("pen pressure controls brush strength including zero and can be disabled",()=>{
 for(const pressure of [0,.1,.5,1])expect(brushPressure({pointerType:"pen",pressure})).toBe(pressure);
 expect(brushPressure({pointerType:"pen",pressure:.2},false)).toBe(1);
 expect(brushPressure({pointerType:"pen",pressure:-1})).toBe(0);
 expect(brushPressure({pointerType:"pen",pressure:2})).toBe(1);
 expect(brushPressure({pointerType:"pen",pressure:NaN})).toBe(1);
});
test("mouse and touch keep full strength regardless of reported pressure",()=>{
 for(const pointerType of ["mouse","touch",""])for(const pressure of [0,.5,1])expect(brushPressure({pointerType,pressure})).toBe(1);
});

test("pressure integrates each movement without snapping when pressure changes",()=>{
 let travel={x:0,y:0};
 travel=pressureTravel(travel,{x:10,y:4},.25);expect(travel).toEqual({x:2.5,y:1});
 travel=pressureTravel(travel,{x:0,y:0},1);expect(travel).toEqual({x:2.5,y:1});
 travel=pressureTravel(travel,{x:10,y:4},.75);expect(travel).toEqual({x:10,y:4});
 travel=pressureTravel(travel,{x:30,y:20},0);expect(travel).toEqual({x:10,y:4});
 travel=pressureTravel(travel,{x:-10,y:-4},1);expect(travel).toEqual({x:0,y:0});
});

test('three-knot response is linear by default and editable without crossing or losing endpoints',async()=>{
 const {defaultPressureCurve,pressureResponse,movePressureKnot}=await import('../../src/engine/brushPressure');
 const linear=defaultPressureCurve();for(const p of [0,.1,.25,.5,.8,1])expect(pressureResponse(p,linear)).toBeCloseTo(p);
 const soft=movePressureKnot(linear,1,.5,.3);expect(pressureResponse(.5,soft)).toBeCloseTo(.3);
 const bounded=movePressureKnot(soft,1,10,-10);expect(bounded[1].x).toBeLessThan(bounded[2].x);expect(bounded[1].y).toBeGreaterThanOrEqual(bounded[0].y);
 expect(pressureResponse(0,bounded)).toBe(0);expect(pressureResponse(1,bounded)).toBe(1);
 expect(linear[1]).toEqual({x:.5,y:.5});
});

test('pressure channels are independent, bounded, and ignored by mouse and touch',async()=>{
 const {pressureBrushValues,defaultPressureCurve}=await import('../../src/engine/brushPressure');
 const curve=defaultPressureCurve(),base={radius:100,hardness:.8},event={pointerType:'pen',pressure:.25};
 const evaluate=(strength:boolean,radius:boolean,hardness:boolean)=>pressureBrushValues(event,curve,base,{strength,radius,hardness});
 expect(evaluate(true,false,false)).toMatchObject({strength:.25,radius:100,hardness:.8});
 expect(evaluate(false,true,false)).toMatchObject({strength:1,radius:25,hardness:.8});
 expect(evaluate(false,false,true)).toMatchObject({strength:1,radius:100,hardness:.2});
 expect(pressureBrushValues({...event,pressure:0},curve,base,{strength:true,radius:true,hardness:true})).toMatchObject({strength:0,radius:0,hardness:0});
 for(const pointerType of ['mouse','touch'])expect(pressureBrushValues({pointerType,pressure:0},curve,base,{strength:true,radius:true,hardness:true})).toMatchObject({strength:1,radius:100,hardness:.8});
});
