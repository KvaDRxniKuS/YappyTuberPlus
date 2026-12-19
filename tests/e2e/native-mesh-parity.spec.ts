import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';
import {compileArtMesh,evaluateArtMesh,addArtOffsets,evaluateArtMeshLayers} from '../../src/engine/artMeshRuntime';
test('native mesh fixture matches TypeScript reference for authored and live poses',()=>{
 const f=JSON.parse(readFileSync('tests/fixtures/native-mesh-parity.json','utf8'));const compiled=compileArtMesh(f.mesh);
 expect(evaluateArtMesh(compiled,addArtOffsets(f.base,f.live))).toEqual(f.expected);
 expect(evaluateArtMeshLayers(compiled,f.base,f.live)).toEqual(f.expected);
});

test('native binding fixture matches TypeScript including unbound exterior',async()=>{
 const {bindArtVertices,applyArtBindings}=await import('../../src/engine/artMeshRuntime');
 const f=JSON.parse(readFileSync('tests/fixtures/native-mesh-binding-parity.json','utf8'));const compiled=compileArtMesh(f.mesh);
 const targets=evaluateArtMesh(compiled,addArtOffsets(f.base,f.live)).targets;
 expect(applyArtBindings(compiled,targets,f.points,bindArtVertices(compiled,f.points))).toEqual(f.expected);
});

test('native state blend fixture matches TypeScript sparse average semantics',async()=>{
 const {blendArtLayer}=await import('../../src/engine/artMeshBlend');
 const f=JSON.parse(readFileSync('tests/fixtures/native-mesh-blend-parity.json','utf8'));
 for(const item of f.cases)expect(blendArtLayer(f.layer,item.weights)).toEqual(item.expected);
});

test('native layer combination and preview fixture matches live TypeScript playback',async()=>{
 const {artStateOffsets}=await import('../../src/engine/artMeshPlayback');const {makeLayer,writeStates}=await import('../../src/engine/states');
 const {createDemoPreset}=await import('../../src/data/demoPreset');const {neutralFrame}=await import('../../src/engine/frame');
 const f=JSON.parse(readFileSync('tests/fixtures/native-mesh-layers-parity.json','utf8'));
 const {mesh}=JSON.parse(readFileSync('tests/fixtures/native-mesh-binding-parity.json','utf8'));
 const preset=createDemoPreset();const object={...preset.objects[0],artMesh:mesh};
 const layers=f.layers.map((layer:any,index:number)=>({...makeLayer(index),...layer}));
 object.script=writeStates(object.script,{layers},object).script;
 const project={...preset,objects:[object]},frame=neutralFrame(project);frame.vars={[object.id]:{}};
 f.weights.forEach((weights:number[],i:number)=>weights.forEach((weight,j)=>frame.vars![object.id][`states_art_w${i}_${j}`]=weight));
 expect(artStateOffsets(object,frame)).toEqual(f.normal);
 expect(artStateOffsets(object,frame,{id:object.id,pose:{},live:{},pointLayer:f.preview.layer,points:f.preview.points})).toEqual(f.previewExpected);
 expect(artStateOffsets(object,frame,{id:object.id,pose:{},live:{},pointLayer:0,points:{}})).toEqual({v0:{x:2,y:0},v1:{x:2,y:3}});
});
