import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {addArtOffsets,compiledArtMesh,evaluateArtMesh,evaluateArtMeshLayers} from '../../src/engine/artMeshRuntime';
import {meshGeometry} from '../../src/render/mesh';
import type {RigPreset,Vec2} from '../../src/types';

test('direct evaluation matches combined authored and live poses across frames',()=>{
 const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8')) as RigPreset;
 for(const [i,object] of preset.objects.entries()){
  const mesh=compiledArtMesh(object.artMesh!),base={v0:{x:i/3,y:-i},v4:{x:-2,y:3}},live:Record<string,Vec2>={v0:{x:-i/4,y:i/7},v3:{x:3,y:-5},v999999:{x:1,y:2}};
  for(let frame=0;frame<3;frame++){
   live.v0.x+=frame*.3;const baseline=evaluateArtMesh(mesh,addArtOffsets(base,live));
   expect(evaluateArtMeshLayers(mesh,base,live)).toEqual(baseline);
   expect(meshGeometry({...object,artPose:base},object.width,object.height,null,live)).toEqual(baseline);
  }
 }
});

test('direct animated geometry avoids intermediate offset maps in synthetic load',()=>{
 const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8')) as RigPreset;
 const meshes=preset.objects.map(o=>compiledArtMesh(o.artMesh!));const base:Record<string,Vec2>={},live:Record<string,Vec2>={};
 for(const id of meshes[0].ids){base[id]={x:1,y:2};live[id]={x:3,y:4};}
 let start=performance.now();for(let n=0;n<20;n++)for(const mesh of meshes)evaluateArtMesh(mesh,addArtOffsets(base,live));const baseline=performance.now()-start;
 start=performance.now();for(let n=0;n<20;n++)for(const mesh of meshes)evaluateArtMeshLayers(mesh,base,live);const direct=performance.now()-start;
 console.log(`Animated 100×100, 20 iterations: combined map ${baseline.toFixed(1)} ms, direct ${direct.toFixed(1)} ms (Node; not FPS)`);
});
