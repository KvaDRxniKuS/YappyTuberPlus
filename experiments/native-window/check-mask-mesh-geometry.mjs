// Synthetic mesh-mask geometry samples from the existing WebView renderer.
// This checks geometry only, not textured rasterization or GPU publication.
import {createServer} from 'vite';
import {readFile,writeFile} from 'node:fs/promises';
const target='experiments/native-window/rig-demo/tests/fixtures/mask-mesh-geometry.json';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
 const {meshSurfaceGeometry}=await vite.ssrLoadModule('/src/render/mesh.ts');
 const {createParentMeshTransforms}=await vite.ssrLoadModule('/src/render/bend.ts');
 const {objectMatrix,staticValues,transformPoint}=await vite.ssrLoadModule('/src/render/rigCanvas.ts');
 const mesh={schema:1,nextId:3,vertices:[{id:'v0',rest:{x:0,y:0},uv:{x:0,y:0}},{id:'v1',rest:{x:10,y:0},uv:{x:1,y:0}},{id:'v2',rest:{x:0,y:10},uv:{x:0,y:1}}],triangles:[['v0','v1','v2']]};
 const common={width:10,height:10,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0}};
 const cases=[];
 for(const inherited of [false,true])for(const empty of [false,true])for(const weight of [0,0.5,1])for(const rotation of [0,30]){
  const parent={...common,id:'parent',kind:'sprite',enabled:true,parentId:null,script:'',artMesh:mesh,artPose:{v0:{x:2,y:0},v1:{x:2,y:0},v2:{x:2,y:0}}};
  const shape={...common,id:'shape',kind:'shape',enabled:true,parentId:'parent',deformParent:inherited,pivot:{x:0.25,y:0.5},base:{...common.base,x:2,y:3,rotation},artMesh:{...mesh,triangles:empty?[]:mesh.triangles},artPose:{v0:{x:1,y:0}},script:'// @states {"layers":[{"poses":[{"at":0,"points":{"v1":[4,2]}}]}]}'};
  const frame={objects:{shape:staticValues(shape),parent:staticValues(parent)}};
  const points=new Map([['shape',{v1:{x:4*weight,y:2*weight}}]]);
  const deform=createParentMeshTransforms({objects:[parent,shape]},frame,points)?.(shape);
  const geometry=meshSurfaceGeometry(shape,10,10,frame.objects.shape,points.get('shape'),deform);
  const matrix=objectMatrix(shape,frame.objects.shape);
  const targets=geometry.targets.map(p=>{const q=transformPoint(matrix,p.x-shape.pivot.x*shape.width,p.y-shape.pivot.y*shape.height);return [q.x,q.y]});
  cases.push({objects:[parent,shape],weight,targets,uv:geometry.uv.map(p=>[p.x,p.y]),triangles:geometry.triangles});
 }
 const output=JSON.stringify(cases,null,2)+'\n';
 if(process.argv.includes('--check')){
  const previous=JSON.parse(await readFile(target,'utf8'));
  const compare=(a,b)=>{if(typeof a==='number'&&typeof b==='number')return Number.isFinite(a)&&Number.isFinite(b)&&Math.abs(a-b)<1e-9;if(Array.isArray(a))return Array.isArray(b)&&a.length===b.length&&a.every((x,i)=>compare(x,b[i]));if(a&&typeof a==='object')return b&&typeof b==='object'&&Object.keys(a).length===Object.keys(b).length&&Object.keys(a).every(k=>Object.hasOwn(b,k)&&compare(a[k],b[k]));return a===b;};
  if(!compare(previous,cases))throw Error('mesh mask geometry reference changed');
 }else await writeFile(target,output);
 console.log(`WebView mesh-mask geometry: ${cases.length} synthetic samples`);
} finally {await vite.close();}
