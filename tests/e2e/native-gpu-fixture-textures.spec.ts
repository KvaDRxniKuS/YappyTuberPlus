import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

test('prepared fixture textures match the browser WebGL premultiplied upload',async({page})=>{
 const texturePath=process.env.NATIVE_GPU_SCENE_TEXTURES,fixturePath=process.env.NATIVE_GPU_SCENE_FIXTURE;
 test.skip(!texturePath||!fixturePath,'Supply the prepared fixture and texture cache');
 const project=JSON.parse(readFileSync(fixturePath!,'utf8')),bytes=readFileSync(texturePath!);
 expect(bytes.subarray(0,4).toString()).toBe('YTX2');let offset=4;
 const u32=()=>{expect(offset+4).toBeLessThanOrEqual(bytes.length);const value=bytes.readUInt32LE(offset);offset+=4;return value;};
 const take=(n:number)=>{expect(offset+n).toBeLessThanOrEqual(bytes.length);const value=bytes.subarray(offset,offset+n);offset+=n;return value;};
 expect(u32()).toBe(project.objects.length);
 const prepared:{width:number;height:number;rgba:number[];source:string}[]=[];
 for(const object of project.objects){
  expect(take(u32()).toString()).toBe(object.id);expect(take(u32()).toString()).toBe(object.image);
  const width=u32(),height=u32();expect(width).toBeGreaterThan(0);expect(height).toBeGreaterThan(0);
  prepared.push({width,height,rgba:Array.from(take(width*height*4)),source:object.image});
 }
 expect(offset).toBe(bytes.length);
 await page.goto('/');
 const result=await page.evaluate(async(images)=>{
  const canvas=document.createElement('canvas'),gl=canvas.getContext('webgl2');if(!gl)throw Error('WebGL2 unavailable');
  let max=0,changed=0,alphaChanged=0;
  for(const entry of images){
   const image=new Image();image.src=entry.source;await image.decode();
   if(image.naturalWidth!==entry.width||image.naturalHeight!==entry.height)throw Error('image size mismatch');
   const texture=gl.createTexture(),framebuffer=gl.createFramebuffer();if(!texture||!framebuffer)throw Error('WebGL allocation failed');
   gl.bindTexture(gl.TEXTURE_2D,texture);gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);
   gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,image);
   gl.bindFramebuffer(gl.FRAMEBUFFER,framebuffer);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,texture,0);
   if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('incomplete framebuffer');
   const pixels=new Uint8Array(entry.width*entry.height*4);gl.readPixels(0,0,entry.width,entry.height,gl.RGBA,gl.UNSIGNED_BYTE,pixels);
   if(gl.getError()!==gl.NO_ERROR)throw Error('WebGL texture read failed');
   for(let i=0;i<pixels.length;i++){const diff=Math.abs(entry.rgba[i]-pixels[i]);max=Math.max(max,diff);if(diff){changed++;if(i%4===3)alphaChanged++;}}
   gl.deleteFramebuffer(framebuffer);gl.deleteTexture(texture);
  }
  return {images:images.length,max,changed,alphaChanged};
 },prepared);
 console.log('NATIVE_FIXTURE_TEXTURE_DIFF',JSON.stringify(result));expect(result.changed).toBe(0);
});
