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
