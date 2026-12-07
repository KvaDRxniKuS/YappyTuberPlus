import {test,expect} from "@playwright/test";
import {addInterpolatedKey,artPosePoints} from "../../src/engine/artMeshBlend";
import {makeLayer,poseAt} from "../../src/engine/states";
for(const normalize of ["sum","average"] as const)test(`new timeline key samples transform and mesh interpolation (${normalize})`,()=>{
 const layer={...makeLayer(0),param:"manual.value",normalize,poses:[{at:0,pose:{x:10,rotation:-30,sizeX:1},points:{v0:[0,0] as [number,number]}},{at:1,pose:{x:30,rotation:50,sizeX:2},points:{v0:[20,40] as [number,number],v1:[10,0] as [number,number]}}]};
 const before=structuredClone(layer),next=addInterpolatedKey(layer,.5),key=next.poses.find(p=>p.at===.5)!;
 expect(key.pose).toEqual(poseAt(layer,.5));expect(key.points).toEqual({v0:[10,20],v1:[5,0]});
 for(const at of [0,.25,.5,.75,1]){
  expect(poseAt(next,at)).toEqual(poseAt(layer,at));expect(artPosePoints(next,at)).toEqual(artPosePoints(layer,at));
 }
 expect(layer).toEqual(before);expect(addInterpolatedKey(layer,0)).toBe(layer);
});
test("empty layer and insertion beyond the existing keys use sampled neutral/end pose",()=>{
 const layer={...makeLayer(0),param:"manual.value",poses:[{at:0,pose:{rotation:20},points:{v0:[5,10] as [number,number]}}]};
 expect(addInterpolatedKey(layer,2).poses.find(p=>p.at===2)).toMatchObject({pose:poseAt(layer,2),points:{v0:[5,10]}});
 expect(addInterpolatedKey({...layer,poses:[]},.5).poses).toEqual([{at:.5,pose:{}}]);
});
