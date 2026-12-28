// Narrow legacy loader reference cases mirrored by native shape/mask tests.
// Synthetic data only; no project files are opened.
import {createServer} from 'vite';
import assert from 'node:assert/strict';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {normalizeMask,normalizeShape,tracePath}=await vite.ssrLoadModule('/src/render/shape.ts');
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
  console.log('WebView shape and mask normalization: 9 cases');
} finally {await vite.close();}
