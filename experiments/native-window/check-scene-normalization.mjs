// Narrow legacy loader reference cases mirrored by native shape/mask tests.
// Synthetic data only; no project files are opened.
import {createServer} from 'vite';
import assert from 'node:assert/strict';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {normalizeMask,normalizeShape,tracePath,readPoints}=await vite.ssrLoadModule('/src/render/shape.ts');
  assert.equal(normalizeMask({kind:'points',feather:-1}).feather,0);
  assert.equal(normalizeMask({kind:'points',feather:2}).feather,2);
  const defaults=normalizeShape({},4,4);assert.equal(defaults.items.length,1);assert.deepEqual([defaults.items[0].x,defaults.items[0].y,defaults.items[0].width,defaults.items[0].height],[0,0,4,4]);
  assert.equal(normalizeShape({items:[]},4,4).items.length,0);
  assert.equal(normalizeShape({strokeWidth:-1,draw:'false'},4,4).strokeWidth,0);
  assert.equal(normalizeShape({strokeWidth:-1,draw:'false'},4,4).draw,true);
  const points=[{x:0,y:0},{x:10,y:0},{x:10,y:10}];const ops=[];const ctx={moveTo(){},lineTo(){ops.push('line')},bezierCurveTo(){ops.push('cubic')},closePath(){}};
  const normalized=normalizeShape({items:[{kind:'path',points,smooth:true,smoothPoints:[null,'',false],closed:false}]},4,4).items[0];tracePath(ctx,normalized.points,normalized.smoothPoints,normalized.closed);assert.deepEqual(ops,['line','line']);
  ops.length=0;tracePath(ctx,points,[0.005,0.005,0.005],false);assert.deepEqual(ops,['line','line']);
  ops.length=0;tracePath(ctx,points,[50,0,0],false);assert.ok(ops.includes('cubic'));
  assert.deepEqual(readPoints('1,2; 0x10,3\n-4 5; bad,9; 7'),[{x:1,y:2},{x:16,y:3},{x:-4,y:5}]);
  assert.deepEqual(readPoints([{x:'2',y:null},{x:'bad',y:1},{x:true,y:'3.5'},null]),[{x:2,y:0},{x:1,y:3.5}]);
  const fallback=normalizeShape({items:[{kind:'unknown',x:'2',y:null,width:'4',height:3}]},4,4).items[0];assert.deepEqual([fallback.kind,fallback.x,fallback.y,fallback.width,fallback.height],['rect',2,0,4,3]);
  console.log('WebView shape and mask normalization: 12 cases');
} finally {await vite.close();}
