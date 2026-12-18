import type {MeshGeometry} from './mesh';

/** Scratch storage is per renderer, never per project object. Retained capacity is
 * bounded; unusually large index lists use temporary storage instead. Every
 * call rewrites active values, including mutable viewer/RPC geometry. */
export class MeshBuffers {
 private positions=new Float32Array(0);
 private uvs=new Float32Array(0);
 private indices=new Uint16Array(0);
 private readonly maxFloats=131072;
 private readonly maxIndices=524288;
 pack(geometry:MeshGeometry){
  const n=geometry.targets.length*2,count=geometry.triangles.length;
  if(n>this.positions.length&&n<=this.maxFloats){const size=Math.min(this.maxFloats,Math.max(n,this.positions.length*2,256));this.positions=new Float32Array(size);this.uvs=new Float32Array(size);}
  if(count>this.indices.length&&count<=this.maxIndices){const size=Math.min(this.maxIndices,Math.max(count,this.indices.length*2,256));this.indices=new Uint16Array(size);}
  const positions=n<=this.positions.length?this.positions.subarray(0,n):new Float32Array(n);
  const uvs=n<=this.uvs.length?this.uvs.subarray(0,n):new Float32Array(n);
  const indices=count<=this.indices.length?this.indices.subarray(0,count):new Uint16Array(count);
  for(let i=0;i<geometry.targets.length;i++){
   positions[i*2]=geometry.targets[i].x;positions[i*2+1]=geometry.targets[i].y;
   uvs[i*2]=geometry.uv[i].x;uvs[i*2+1]=geometry.uv[i].y;
  }
  for(let i=0;i<count;i++)indices[i]=geometry.triangles[i];
  return {positions,uvs,indices};
 }
}
