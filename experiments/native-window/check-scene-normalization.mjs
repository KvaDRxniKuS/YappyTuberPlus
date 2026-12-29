// Narrow legacy loader reference cases mirrored by native shape/mask tests.
// Synthetic data only; no project files are opened.
import {createServer} from 'vite';
import assert from 'node:assert/strict';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {normalizeMask,normalizeShape,tracePath,readPoints}=await vite.ssrLoadModule('/src/render/shape.ts');
  assert.equal(normalizeMask({kind:'points',feather:-1}).feather,0);
  assert.equal(normalizeMask({kind:'points',feather:2}).feather,2);
  assert.equal(normalizeMask({kind:'points',feather:'bad',invert:'true'}).feather,0);
  assert.equal(normalizeMask({kind:'points',feather:'bad',invert:'true'}).invert,false);
  assert.equal(normalizeMask({kind:'points',feather:'1'}).feather,1);
  assert.equal(normalizeMask({kind:'unknown'}),undefined);
  assert.equal(normalizeMask({kind:'file',file:123}).file,null);
  const {normalizeMedia}=await vite.ssrLoadModule('/src/engine/preset.ts');assert.equal(normalizeMedia({type:'unknown'}).type,'image');
  assert.equal(normalizeMask({}),undefined);
  const defaults=normalizeShape({},4,4);assert.equal(defaults.items.length,1);assert.deepEqual([defaults.items[0].x,defaults.items[0].y,defaults.items[0].width,defaults.items[0].height],[0,0,4,4]);
  assert.equal(normalizeShape({items:[]},4,4).items.length,0);
  for(const [raw,want] of [[null,0],[true,1],[false,0],['0x10',16],['bad',0],[-7,0],['2',2]])assert.equal(normalizeShape({strokeWidth:raw},4,4).strokeWidth,want);
  assert.deepEqual(((s)=>[s.fill,s.stroke])(normalizeShape({fill:true,stroke:123},4,4)),['#6bc0aa','#e8eef4']);
  assert.equal(normalizeShape({strokeWidth:-1,draw:'false'},4,4).strokeWidth,0);
  assert.equal(normalizeShape({strokeWidth:-1,draw:'false'},4,4).draw,true);
  const points=[{x:0,y:0},{x:10,y:0},{x:10,y:10}];const ops=[];const ctx={moveTo(){},lineTo(){ops.push('line')},bezierCurveTo(){ops.push('cubic')},closePath(){}};
  const normalized=normalizeShape({items:[{kind:'path',points,smooth:true,smoothPoints:[null,'',false],closed:false}]},4,4).items[0];tracePath(ctx,normalized.points,normalized.smoothPoints,normalized.closed);assert.deepEqual(ops,['line','line']);
  ops.length=0;tracePath(ctx,points,[0.005,0.005,0.005],false);assert.deepEqual(ops,['line','line']);
  ops.length=0;tracePath(ctx,points,[50,0,0],false);assert.ok(ops.includes('cubic'));
  assert.deepEqual(readPoints('1,2; 0x10,3\n-4 5; bad,9; 7'),[{x:1,y:2},{x:16,y:3},{x:-4,y:5}]);
  assert.deepEqual(readPoints([{x:'2',y:null},{x:'bad',y:1},{x:true,y:'3.5'},null]),[{x:2,y:0},{x:1,y:3.5}]);
  const fallback=normalizeShape({items:[{kind:'unknown',x:'2',y:null,width:'4',height:3}]},4,4).items[0];assert.deepEqual([fallback.kind,fallback.x,fallback.y,fallback.width,fallback.height],['rect',2,0,4,3]);
  const {drawRig}=await vite.ssrLoadModule('/src/render/rigCanvas.ts');let fills=0;
  const shapeCtx={save(){},restore(){},transform(){},translate(){},beginPath(){},rect(){},fill(){fills++}};
  const shape={id:'shape',kind:'shape',enabled:true,parentId:null,script:'',width:4,height:4,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0},shape:{draw:true,fill:'#f00',stroke:'',strokeWidth:0,items:[{kind:'rect',x:0,y:0,width:4,height:4}]},mask:{kind:'file',file:'missing',feather:10}};
  drawRig(shapeCtx,{objects:[shape]},null,new Map(),{preparedMeshes:{}});assert.equal(fills,1);
  console.log('WebView shape and mask normalization: 20 cases');
} finally {await vite.close();}
