// Exercise the actual WebView drawRig sequencing with a synthetic one-pixel
// source-over Canvas model. This checks alpha composition, not rasterization,
// sampling, color management, a browser Canvas, or GPU output.
import {createServer} from 'vite';
import {readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
class MockContext {
  constructor(canvas){this.canvas=canvas;this.globalAlpha=1;this.globalCompositeOperation='source-over';this.alpha=0;this.stack=[];}
  save(){this.stack.push([this.globalAlpha,this.globalCompositeOperation]);}
  restore(){[this.globalAlpha,this.globalCompositeOperation]=this.stack.pop();}
  getTransform(){return {a:1,b:0,c:0,d:1,e:0,f:0};}
  setTransform(){} transform(){} translate(){} clearRect(){this.alpha=0;}
  drawImage(source){const alpha=(source.context?.alpha ?? source.alpha)*this.globalAlpha;
    if(this.globalCompositeOperation==='destination-in')this.alpha*=alpha;
    else if(this.globalCompositeOperation==='destination-out')this.alpha*=1-alpha;
    else if(this.globalCompositeOperation==='source-over')this.alpha=alpha+this.alpha*(1-alpha);
    else throw Error(`unexpected composite ${this.globalCompositeOperation}`);
  }
}
class MockCanvas {constructor(){this.width=100;this.height=100;this.context=new MockContext(this);}getContext(kind){assert.equal(kind,'2d');return this.context;}}
globalThis.document={createElement(kind){assert.equal(kind,'canvas');return new MockCanvas();}};
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {drawRig}=await vite.ssrLoadModule('/src/render/rigCanvas.ts');
  const cases=[];
  for(const base of [0.2,0.5,1])for(const mask of [0,0.25,1])for(const strength of [0,0.5,1])for(const invert of [false,true]){
    const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'sprite',width:10,height:10,pivot:{x:0,y:0},base:{x:10,y:10,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:base,visible:1,layer:0},mask:{kind:'file',file:'mask',feather:0,invert}};
    const values={x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0,mask:strength};
    const canvas=new MockCanvas();const assets=new Map([['sprite',{complete:true,naturalWidth:1,alpha:1}],['mask',{alpha:mask}]]);
    drawRig(canvas.context,{objects:[object]},{objects:{sprite:values}},assets,{preparedMeshes:{}});
    cases.push({base,mask,strength,invert,expected:canvas.context.alpha});
  }
  const target='experiments/native-window/rig-demo/tests/fixtures/mask_alpha_reference.json';const output=JSON.stringify(cases,null,2)+'\n';
  if(process.argv.includes('--check')) {if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==output)throw Error('mask alpha reference changed');}else await writeFile(target,output);
  console.log(`WebView mask source-over sequence: ${cases.length} synthetic alpha cases`);
} finally {await vite.close();delete globalThis.document;}
