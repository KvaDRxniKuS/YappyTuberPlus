// Compare the source sampler cases used by native inherited_deform tests with
// the WebView implementation. Does not read a user's project.
import {createServer} from 'vite';
import assert from 'node:assert/strict';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {prepareDeformOffset,createParentMeshTransforms}=await vite.ssrLoadModule('/src/render/bend.ts');
  const {staticValues}=await vite.ssrLoadModule('/src/render/rigCanvas.ts');
  const mesh={schema:1,nextId:3,vertices:[{id:'v0',rest:{x:0,y:0},uv:{x:0,y:0}},{id:'v1',rest:{x:10,y:0},uv:{x:1,y:0}},{id:'v2',rest:{x:0,y:10},uv:{x:0,y:1}}],triangles:[['v0','v1','v2']]};
  const pose=Object.fromEntries(mesh.vertices.map(v=>[v.id,{x:2,y:0}]));
  const object={width:10,height:10,pivot:{x:0,y:0},base:{x:10,y:20,rotation:90,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0},artMesh:mesh,artPose:pose};
  const sampler=prepareDeformOffset(object,staticValues(object));assert.ok(sampler);
  const inside=sampler({x:8,y:22}),outside=sampler({x:40,y:40});
  assert.ok(Math.abs(inside.x)<1e-8&&Math.abs(inside.y-2)<1e-8);assert.ok(Math.abs(outside.x)<1e-8&&Math.abs(outside.y)<1e-8);
  const plain={...object,base:{...object.base,x:0,y:0,rotation:0}};const next=prepareDeformOffset(plain,staticValues(plain));let p={x:1,y:1};for(let i=0;i<2;i++){const d=next(p);p={x:p.x+d.x,y:p.y+d.y};}assert.ok(Math.abs(p.x-5)<1e-8);
  const root={...plain,id:'root',parentId:null,script:'',artPose:Object.fromEntries(mesh.vertices.map(v=>[v.id,{x:1,y:0}]))};
  const mid={...plain,id:'mid',parentId:'root',script:'',artPose:{v0:{x:0,y:0},v1:{x:10,y:0},v2:{x:0,y:0}}};
  const child={...plain,id:'child',parentId:'mid',script:'',deformParent:true,deformSources:['root','mid','root','missing','child']};
  const lookup=createParentMeshTransforms({objects:[root,mid,child]},null);const childTransform=lookup(child);assert.ok(childTransform);assert.ok(Math.abs(childTransform({x:1,y:1}).x-3)<1e-8);
  const disabled={...child,deformSources:[]};assert.equal(lookup(disabled),undefined);
  console.log('WebView inherited mesh source: rotated, outside, chained and ordered source cases');
} finally {await vite.close();}
