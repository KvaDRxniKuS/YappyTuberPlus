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
