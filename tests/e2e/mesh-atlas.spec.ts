import {test,expect} from '@playwright/test';
import {MeshAtlas} from '../../src/render/meshAtlas';

function fakeGl(){
 let created=0,uploads=0,deleted=0,fail=false;
 const gl={TEXTURE_2D:1,TEXTURE_MIN_FILTER:2,TEXTURE_MAG_FILTER:3,LINEAR:4,TEXTURE_WRAP_S:5,TEXTURE_WRAP_T:6,CLAMP_TO_EDGE:7,RGBA:8,UNSIGNED_BYTE:9,MAX_TEXTURE_SIZE:10,NO_ERROR:0,
  createTexture:()=>({id:++created}),deleteTexture:()=>{deleted++;},bindTexture:()=>{},texParameteri:()=>{},texImage2D:()=>{},texSubImage2D:()=>{uploads++;if(fail)throw Error('upload failed');},getError:()=>0,getParameter:()=>4096};
 return {gl:gl as unknown as WebGL2RenderingContext,uploads:()=>uploads,created:()=>created,deleted:()=>deleted,fail:(v:boolean)=>{fail=v;}};
}
test('atlas reuses immutable image slots, changes create new slots, and rejects large images',()=>{
 const mock=fakeGl(),atlas=new MeshAtlas(mock.gl),image={} as HTMLImageElement;
 const first=atlas.acquire(image,'a',16,16)!;expect(first).toMatchObject({x:1,y:1,width:16,height:16});
 expect(atlas.acquire(image,'a',16,16)).toBe(first);expect(mock.uploads()).toBe(1);
 const second=atlas.acquire(image,'b',16,16)!;expect(second.x).toBeGreaterThan(first.x);expect(mock.uploads()).toBe(2);
 expect(atlas.acquire(image,'b',129,16)).toBeNull();expect(atlas.bytes).toBe(1024*1024*4);
});
test('atlas is bounded and safely falls back when full or uploads fail',()=>{
 const mock=fakeGl(),atlas=new MeshAtlas(mock.gl);
 for(let i=0;i<98;i++)expect(atlas.acquire({} as HTMLImageElement,`${i}`,128,128)).not.toBeNull();
 expect(atlas.size).toBe(2);expect(atlas.bytes).toBe(8*1024**2);
 expect(atlas.acquire({} as HTMLImageElement,'overflow',128,128)).toBeNull();expect(mock.created()).toBe(2);atlas.clear();expect(mock.deleted()).toBe(2);expect(atlas.bytes).toBe(0);expect(atlas.acquire({} as HTMLImageElement,'fresh',128,128)).not.toBeNull();
 const other=fakeGl(),failed=new MeshAtlas(other.gl),image={} as HTMLImageElement;other.fail(true);expect(failed.acquire(image,'a',8,8)).toBeNull();other.fail(false);expect(failed.acquire(image,'a',8,8)).not.toBeNull();
});
