/** A bounded, per-WebGL-context cache for small immutable images.
 * Pages never move: old slots can become unused when an image changes, and once
 * full callers fall back to individual textures. No project data is modified.
 */
export interface AtlasRegion { texture:WebGLTexture; x:number; y:number; width:number; height:number; pageSize:number }
interface Page {texture:WebGLTexture; x:number; y:number; rowHeight:number}
interface Entry {url:string; width:number; height:number; region:AtlasRegion}
export class MeshAtlas {
 private pages:Page[]=[];
 private entries=new WeakMap<object,Entry>();
 readonly pageSize=1024;
 readonly maxPages=2;
 constructor(private gl:WebGL2RenderingContext){}
 get bytes(){return this.pages.length*this.pageSize*this.pageSize*4;}
 get size(){return this.pages.length;}
 clear(){for(const page of this.pages)this.gl.deleteTexture(page.texture);this.pages=[];this.entries=new WeakMap();}
 /** Return null for mutable, oversized, unsupported, or full: caller uses its normal path. */
 acquire(image:HTMLImageElement,url:string,width:number,height:number):AtlasRegion|null {
  if(!Number.isInteger(width)||!Number.isInteger(height)||width<1||height<1||width>128||height>128)return null;
  const prior=this.entries.get(image);
  if(prior&&prior.url===url&&prior.width===width&&prior.height===height)return prior.region;
  const gl=this.gl,slotWidth=width+2,slotHeight=height+2;
  let page:Page|undefined,x=0,y=0;
  for(const candidate of this.pages){
   let px=candidate.x,py=candidate.y;
   if(px+slotWidth>this.pageSize){px=0;py+=candidate.rowHeight;}
   if(py+slotHeight<=this.pageSize){page=candidate;x=px;y=py;break;}
  }
  if(!page){
   if(this.pages.length>=this.maxPages||gl.getParameter(gl.MAX_TEXTURE_SIZE)<this.pageSize)return null;
   const texture=gl.createTexture();if(!texture)return null;
   gl.bindTexture(gl.TEXTURE_2D,texture);
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);
   gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
   try {gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,this.pageSize,this.pageSize,0,gl.RGBA,gl.UNSIGNED_BYTE,null);} catch {gl.deleteTexture(texture);return null;}
   if(gl.getError()!==gl.NO_ERROR){gl.deleteTexture(texture);return null;}
   page={texture,x:0,y:0,rowHeight:0};this.pages.push(page);
  }
  gl.bindTexture(gl.TEXTURE_2D,page.texture);
  try {gl.texSubImage2D(gl.TEXTURE_2D,0,x+1,y+1,gl.RGBA,gl.UNSIGNED_BYTE,image);} catch {return null;}
  if(gl.getError()!==gl.NO_ERROR)return null;
  if(x===0&&y!==page.y){page.y=y;page.rowHeight=0;}
  page.x=x+slotWidth;page.rowHeight=Math.max(page.rowHeight,slotHeight);
  const region={texture:page.texture,x:x+1,y:y+1,width,height,pageSize:this.pageSize};
  this.entries.set(image,{url,width,height,region});return region;
 }
}
