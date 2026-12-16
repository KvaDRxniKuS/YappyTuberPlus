import {test,expect} from '@playwright/test';
import {transformArtPoint,artPointBounds,hitPointFrame} from '../../src/engine/artPointTransform';
import {editArtTopology} from '../../src/engine/artMeshTopology';
import {createDemoPreset} from '../../src/data/demoPreset';
import {emptyArtDeformation} from '../../src/engine/artDeformation';
const bounds={left:0,top:0,right:100,bottom:100},pivot={x:50,y:50};
test('point frame translates, rotates, scales and flips around its pivot',()=>{
 expect(transformArtPoint({x:0,y:0},{x:10,y:10},{x:20,y:30},bounds,'move',pivot)).toEqual({x:10,y:20});
 expect(transformArtPoint({x:100,y:100},{x:100,y:100},{x:150,y:150},bounds,'se',pivot)).toEqual({x:150,y:150});
 expect(transformArtPoint({x:100,y:50},{x:100,y:50},{x:0,y:50},bounds,'e',pivot)).toEqual({x:0,y:50});
 const p=transformArtPoint({x:100,y:50},{x:100,y:50},{x:50,y:100},bounds,'rotate',pivot);expect(p.x).toBeCloseTo(50);expect(p.y).toBeCloseTo(100);
 expect(hitPointFrame(bounds,{x:0,y:0},1,pivot)).toBe('nw');expect(artPointBounds([{x:-10,y:30},{x:70,y:80}])).toEqual({left:-10,top:30,right:70,bottom:80});
});
test('symmetric point authoring and deletion are one immutable topology transaction',()=>{
 const object={...createDemoPreset().objects[0],width:100,height:100,artMesh:emptyArtDeformation(),artPose:{}};
 const symmetry={angle:0,center:{x:50,y:50}};
 const next=editArtTopology(object,{type:'create',point:{x:20,y:10},connect:true,symmetry});
 expect(next.artMesh!.vertices.map(v=>v.rest)).toEqual([{x:20,y:10},{x:80,y:10}]);expect(object.artMesh.vertices).toHaveLength(0);
 const axis=editArtTopology(next,{type:'create',point:{x:50,y:20},connect:true,symmetry});expect(axis.artMesh!.vertices).toHaveLength(3);
 const removed=editArtTopology(axis,{type:'remove',ids:['v0'],rebuild:true,symmetry});expect(removed.artMesh!.vertices.map(v=>v.id)).toEqual(['v2']);
});
test('mirror fragment reuses axis points, preserves internal edges and never creates repeated faces',()=>{
 const object={...createDemoPreset().objects[0],width:100,height:100,artMesh:emptyArtDeformation(),artPose:{}};
 let source=object as typeof object;
 for(const point of [{x:50,y:0},{x:20,y:50},{x:50,y:100}])source=editArtTopology(source,{type:'create',point,connect:true}) as typeof object;
 const clip={mesh:source.artMesh,pose:{},width:100,height:100};
 const next=editArtTopology(source,{type:'paste',clip,at:{x:35,y:50},mirror:{angle:0,center:{x:50,y:50}}});
 expect(next.artMesh!.vertices).toHaveLength(4);expect(next.artMesh!.triangles).toHaveLength(2);expect(next.artMesh!.vertices[3].rest).toEqual({x:80,y:50});
});
test('Shift locks point group movement to the dominant scene axis',()=>{
 expect(transformArtPoint({x:3,y:5},{x:0,y:0},{x:25,y:-10},bounds,'move',pivot,true)).toEqual({x:28,y:5});
 expect(transformArtPoint({x:3,y:5},{x:0,y:0},{x:2,y:-10},bounds,'move',pivot,true)).toEqual({x:3,y:-5});
});
