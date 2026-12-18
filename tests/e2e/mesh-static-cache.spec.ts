import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {meshGeometry,meshSurfaceGeometry} from '../../src/render/mesh';
import {compiledArtMesh,evaluateArtMesh,addArtOffsets} from '../../src/engine/artMeshRuntime';
import type {RigPreset} from '../../src/types';

test('static geometry is reused only for unchanged mesh and authored pose; live and inherited changes remain visible',()=>{
 const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8')) as RigPreset;
 const object=preset.objects[0],base=meshGeometry(object)!;
 expect(meshGeometry({...object,base:{...object.base,x:object.base.x+5}},object.width,object.height,null,{})).toBe(base);
 expect(base).toEqual(evaluateArtMesh(compiledArtMesh(object.artMesh!),addArtOffsets(object.artPose,{})));
 const moved={...object,artPose:{...object.artPose,v0:{x:11,y:7}}};
 expect(meshGeometry(moved)!.targets[0]).toEqual({x:base.targets[0].x+11,y:base.targets[0].y+7});
 const live=meshGeometry(object,object.width,object.height,null,{v0:{x:3,y:4}})!;
 expect(live.targets[0]).toEqual({x:base.targets[0].x+3,y:base.targets[0].y+4});expect(meshGeometry(object)).toBe(base);
 const inherited=meshSurfaceGeometry(object,object.width,object.height,null,{},p=>({x:p.x+20,y:p.y-10}))!;
 expect(inherited.targets[0]).toEqual({x:base.targets[0].x+20,y:base.targets[0].y-10});expect(meshGeometry(object)).toBe(base);
 const edited={...object,artMesh:{...object.artMesh!,vertices:object.artMesh!.vertices.map((v,i)=>i===0?{...v,rest:{...v.rest,x:v.rest.x+13}}:v)}};
 expect(meshGeometry(edited)!.targets[0].x).toBe(base.targets[0].x+13);
});

test('static many-object geometry avoids repeated vertex evaluation',()=>{
 const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-200x100.yappy.json','utf8')) as RigPreset;
 for(const object of preset.objects)meshGeometry(object);
 let start=performance.now();for(let n=0;n<20;n++)for(const object of preset.objects)evaluateArtMesh(compiledArtMesh(object.artMesh!),addArtOffsets(object.artPose,{}));const baseline=performance.now()-start;
 start=performance.now();for(let n=0;n<20;n++)for(const object of preset.objects)meshGeometry(object,object.width,object.height,null,{});const cached=performance.now()-start;
 console.log(`Static 200 objects × 100 vertices, 20 iterations: evaluation ${baseline.toFixed(1)} ms, cached ${cached.toFixed(1)} ms (Node; not FPS or GPU)`);
});
