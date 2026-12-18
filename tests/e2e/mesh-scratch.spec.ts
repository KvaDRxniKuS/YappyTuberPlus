import {test,expect} from '@playwright/test';
import {MeshBuffers} from '../../src/render/meshBuffers';
test('scratch buffers reuse bounded storage but rewrite every active value',()=>{
 const buffers=new MeshBuffers();const geometry={targets:[{x:1,y:2},{x:3,y:4}],uv:[{x:.25,y:.5},{x:1,y:0}],triangles:[0,1,0]};
 const first=buffers.pack(geometry);expect([...first.positions]).toEqual([1,2,3,4]);expect([...first.uvs]).toEqual([.25,.5,1,0]);expect([...first.indices]).toEqual([0,1,0]);
 geometry.targets[0].x=8;geometry.uv[0].x=.75;geometry.triangles[0]=1;const next=buffers.pack(geometry);
 expect(next.positions.buffer).toBe(first.positions.buffer);expect(next.uvs.buffer).toBe(first.uvs.buffer);expect(next.indices.buffer).toBe(first.indices.buffer);
 expect([...next.positions]).toEqual([8,2,3,4]);expect([...next.uvs]).toEqual([.75,.5,1,0]);expect([...next.indices]).toEqual([1,1,0]);
 const large={...geometry,triangles:Array(524289).fill(1)};const oversized=buffers.pack(large);expect(oversized.indices.length).toBe(524289);expect(buffers.pack(geometry).indices.buffer).toBe(first.indices.buffer);
});
