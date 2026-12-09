/** CLAMP_TO_EDGE is a storage requirement, not the image's visible border.
 * Reproduce transparent-border linear filtering without a padded bitmap. */
export const TRANSPARENT_TEXTURE_BORDER_GLSL = `
vec4 sampleImage(sampler2D image, vec2 uv) {
  vec2 size = vec2(textureSize(image, 0));
  vec2 coverage = clamp(uv * size + 0.5, 0.0, 1.0)
                * clamp((1.0 - uv) * size + 0.5, 0.0, 1.0);
  return texture(image, clamp(uv, vec2(0.0), vec2(1.0))) * coverage.x * coverage.y;
}`;
/** Reference for boundary regression tests, same half-texel footprint as GLSL. */
export function textureBorderCoverage(u:number,v:number,width:number,height:number):number {
 const clamp=(x:number)=>Math.max(0,Math.min(1,x));
 return clamp(u*width+.5)*clamp((1-u)*width+.5)*clamp(v*height+.5)*clamp((1-v)*height+.5);
}
