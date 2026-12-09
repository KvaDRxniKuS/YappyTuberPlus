import {test,expect} from '@playwright/test';
import {textureBorderCoverage as coverage,TRANSPARENT_TEXTURE_BORDER_GLSL} from '../../src/render/textureBorder';
import {readFileSync} from 'node:fs';
test('artmesh UVs outside image cannot stretch opaque edge pixels',()=>{
 for(const [w,h] of [[100,200],[1,1],[4096,2048]]){
  expect(coverage(.5,.5,w,h)).toBe(1);
  expect(coverage(-1,.5,w,h)).toBe(0);
  expect(coverage(2,.5,w,h)).toBe(0);
  expect(coverage(.5,-1,w,h)).toBe(0);
  expect(coverage(.5,2,w,h)).toBe(0);
  expect(coverage(0,.5,w,h)).toBeCloseTo(.5);
  expect(coverage(0,0,w,h)).toBeCloseTo(.25);
  expect(coverage(-.5/w,.5,w,h)).toBe(0);
  expect(coverage(.5/w,.5,w,h)).toBe(1);
  expect(coverage(1+.5/w,.5,w,h)).toBeCloseTo(0);
 }
});
test('premultiplied texture shader uses transparent bilinear footprint',()=>{
 const shader=readFileSync('src/render/mesh.ts','utf8');
 expect(shader).toContain('${TRANSPARENT_TEXTURE_BORDER_GLSL}');
 expect(shader).toContain('outColor = sampleImage(u_image, v_uv)');
 expect(TRANSPARENT_TEXTURE_BORDER_GLSL).toContain('* coverage.x * coverage.y');
 expect(TRANSPARENT_TEXTURE_BORDER_GLSL).toContain('textureSize(image, 0)');
});
