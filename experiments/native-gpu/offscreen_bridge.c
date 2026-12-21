/* Offscreen research harness for wgpu-native v29.0.1.1 C ABI.
 * Not linked into the application. The Rust side owns and validates scene data.
 * A full renderer still needs image loading, clipping, masks, device-loss handling,
 * surfaces, presentation, threading, and Windows integration. */
#include <webgpu.h>
#include <wgpu.h>
#include <stdint.h>
#include <stdbool.h>
#include <math.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

static void on_adapter(WGPURequestAdapterStatus status, WGPUAdapter adapter, WGPUStringView msg, void *out, void *unused) {
  (void)unused;if(status==WGPURequestAdapterStatus_Success) *(WGPUAdapter*)out=adapter;
  else fprintf(stderr,"adapter: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
static void on_device(WGPURequestDeviceStatus status, WGPUDevice device, WGPUStringView msg, void *out, void *unused) {
  (void)unused;if(status==WGPURequestDeviceStatus_Success) *(WGPUDevice*)out=device;
  else fprintf(stderr,"device: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
typedef struct {atomic_int refs,done,ok;} MapState;
static void release_map(MapState *state){if(atomic_fetch_sub(&state->refs,1)==1)free(state);}
static void on_map(WGPUMapAsyncStatus status,WGPUStringView msg,void *out,void *unused) {
  (void)unused;MapState *state=out;
  if(status==WGPUMapAsyncStatus_Success)atomic_store(&state->ok,1);
  else fprintf(stderr,"map: %.*s\n",(int)msg.length,msg.data?msg.data:"");
  atomic_store(&state->done,1);release_map(state);
}
/* Reflect clip-space Y to match WebGL MSAA coverage. A second GPU pass below
 * reverses the intermediate image. This has not been tested on a surface. */
static const char *shader =
  "struct VOut { @builtin(position) p:vec4<f32>, @location(0) color:vec4<f32>, @location(1) uv:vec2<f32> };\n"
  "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var image_sampler:sampler;\n"
  "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) c:vec4<f32>, @location(2) uv:vec2<f32>)->VOut {"
  "var o:VOut; o.p=vec4<f32>(p.x,-p.y,0.0,1.0); o.color=c; o.uv=uv; return o; }\n"
  /* Input texture is already premultiplied, as in the current WebGL upload. */
  "@fragment fn fs(i:VOut)->@location(0) vec4<f32> {let size=vec2<f32>(textureDimensions(image)); let coverage=clamp(i.uv*size+vec2<f32>(0.5),vec2<f32>(0.0),vec2<f32>(1.0))*clamp((vec2<f32>(1.0)-i.uv)*size+vec2<f32>(0.5),vec2<f32>(0.0),vec2<f32>(1.0)); let t=textureSample(image,image_sampler,clamp(i.uv,vec2<f32>(0.0),vec2<f32>(1.0)))*coverage.x*coverage.y; return vec4<f32>(t.rgb*i.color.rgb*i.color.a,t.a*i.color.a);}";

/* Opt-in diagnostic only: visualize the fractional texel coordinates so that
 * small interpolation differences are not rounded away in RGBA8. Keep the
 * texture bindings alive; this output is not a renderable scene. */
static const char *uv_diagnostic_shader =
 "struct VOut { @builtin(position) p:vec4<f32>, @location(0) color:vec4<f32>, @location(1) uv:vec2<f32> };"
 "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var image_sampler:sampler;"
 "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) c:vec4<f32>, @location(2) uv:vec2<f32>)->VOut {"
 "var o:VOut; o.p=vec4<f32>(p.x,-p.y,0.0,1.0); o.color=c; o.uv=uv; return o; }"
 "@fragment fn fs(i:VOut)->@location(0) vec4<f32> {"
 "let t=textureSample(image,image_sampler,clamp(i.uv,vec2<f32>(0.0),vec2<f32>(1.0)));"
 "return vec4<f32>(fract(i.uv*64.),0.,1.)+t*0.00000001;}";

/* Experimental packed-U diagnostic: meaningful only for opaque, fully
 * covered pixels with u in [0,1). G is the fractional base-256 part. */
static const char *packed_uv_diagnostic_shader =
 "struct VOut { @builtin(position) p:vec4<f32>, @location(0) color:vec4<f32>, @location(1) uv:vec2<f32> };"
 "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var image_sampler:sampler;"
 "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) c:vec4<f32>, @location(2) uv:vec2<f32>)->VOut {"
 "var o:VOut; o.p=vec4<f32>(p.x,-p.y,0.0,1.0); o.color=c; o.uv=uv; return o; }"
 "@fragment fn fs(i:VOut)->@location(0) vec4<f32> {"
 "let t=textureSample(image,image_sampler,clamp(i.uv,vec2<f32>(0.0),vec2<f32>(1.0)));"
 "return vec4<f32>(floor(i.uv.x*256.)/255.,fract(i.uv.x*256.),fract(i.uv.y*256.),1.)+t*0.00000001;}";

/* Integer-coordinate blit avoids filtering and reverses the framebuffer on
 * GPU. A real surface may require another format or color conversion. */
static const char *flip_shader =
  "@group(0) @binding(0) var src:texture_2d<f32>;"
  "@vertex fn vs(@builtin(vertex_index) n:u32)->@builtin(position) vec4<f32> {"
  "var p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[n],0.,1.); }"
  "@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {"
  "let size=textureDimensions(src);return textureLoad(src,vec2<i32>(i32(p.x),i32(size.y)-1-i32(p.y)),0);}";

/* Composite each resolved layer separately, matching the browser's
 * per-object resolve followed by source-over. */
static const char *composite_shader =
 "@group(0) @binding(0) var src:texture_2d<f32>;"
 "@vertex fn vs(@builtin(vertex_index) n:u32)->@builtin(position) vec4<f32> {"
 "var p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[n],0.,1.); }"
 "@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {return textureLoad(src,vec2<i32>(i32(p.x),i32(p.y)),0);}";

/* Screen-aligned raster alpha mask only. Coordinates are top-down for the
 * mask, but the per-layer intermediate is vertically reflected. */
static const char *mask_shader =
 "@group(0) @binding(0) var src:texture_2d<f32>; @group(0) @binding(1) var mask:texture_2d<f32>;"
 "struct Options { strength:f32, feather:f32 }; @group(0) @binding(2) var<uniform> options:Options;"
 "@vertex fn vs(@builtin(vertex_index) n:u32)->@builtin(position) vec4<f32> {"
 "var p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[n],0.,1.); }"
 "fn factor(p:vec4<f32>)->f32 {let size=vec2<i32>(textureDimensions(mask));let xy=vec2<i32>(i32(p.x),size.y-1-i32(p.y));"
 "if options.feather<=0.0 {return textureLoad(mask,xy,0).a;}"
 "let r=i32(ceil(3.0*options.feather));var total=0.0;var norm=0.0;"
 "for(var y=-r;y<=r;y++){let w=exp(-f32(y*y)/(2.0*options.feather*options.feather));norm+=w;let q=xy+vec2<i32>(0,y);if all(q>=vec2<i32>(0))&&all(q<size){total+=textureLoad(mask,q,0).a*w;}}return total/norm;}"
 "fn composite(p:vec4<f32>,coverage:f32)->vec4<f32> {let a=textureLoad(src,vec2<i32>(i32(p.x),i32(p.y)),0);let masked=a*coverage*options.strength;let plain=a*(1.-options.strength);return plain+masked*(1.-plain.a);}"
 "@fragment fn normal(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {return composite(p,factor(p));}"
 "@fragment fn inverse(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {return composite(p,1.-factor(p));}";

/* First half of the separable blur. The intermediate is top-down like the
 * source mask; the vertical half is folded into mask compositing. */
static const char *horizontal_shader =
 "@group(0) @binding(0) var mask:texture_2d<f32>;"
 "struct Options { strength:f32, feather:f32 }; @group(0) @binding(1) var<uniform> options:Options;"
 "@vertex fn vs(@builtin(vertex_index) n:u32)->@builtin(position) vec4<f32> {"
 "var p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));return vec4<f32>(p[n],0.,1.); }"
 "@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {let size=vec2<i32>(textureDimensions(mask));let xy=vec2<i32>(i32(p.x),i32(p.y));let r=i32(ceil(3.0*options.feather));var total=0.0;var norm=0.0;"
 "for(var x=-r;x<=r;x++){let w=exp(-f32(x*x)/(2.0*options.feather*options.feather));norm+=w;let q=xy+vec2<i32>(x,0);if all(q>=vec2<i32>(0))&&all(q<size){total+=textureLoad(mask,q,0).a*w;}}return vec4<f32>(0.,0.,0.,total/norm);}";

/* Experimental context: single owner/thread, fixed texture and dimensions.
 * It is not a surface renderer and is not used by the application. */
typedef struct NativeGpuContext {
 WGPUInstance instance; WGPUAdapter adapter; WGPUDevice device; WGPUQueue queue;
 WGPUShaderModule module,flip_module,composite_module; WGPURenderPipeline pipeline,flip_pipeline,composite_pipeline; WGPUShaderModule mask_module,blur_module;WGPURenderPipeline mask_pipeline[2],blur_pipeline;WGPUBindGroupLayout mask_layout[2],blur_layout; WGPUBuffer vb,readback;
 WGPUTexture texture,msaa,image,flipped,scene,blur; WGPUTextureView view,msaa_view,image_view,flipped_view,scene_view,blur_view;
 WGPUSampler sampler; WGPUBindGroupLayout bind_layout,flip_layout,composite_layout; WGPUBindGroup bind_group,flip_group,composite_group;
 uint32_t width,height,capacity,stride,tex_width,tex_height; uint64_t total;
} NativeGpuContext;

void native_gpu_destroy(NativeGpuContext *c) {
 if(!c)return;
 if(c->blur_view)wgpuTextureViewRelease(c->blur_view);if(c->blur)wgpuTextureRelease(c->blur);
 if(c->blur_layout)wgpuBindGroupLayoutRelease(c->blur_layout);if(c->blur_pipeline)wgpuRenderPipelineRelease(c->blur_pipeline);if(c->blur_module)wgpuShaderModuleRelease(c->blur_module);
 for(int i=0;i<2;i++){if(c->mask_layout[i])wgpuBindGroupLayoutRelease(c->mask_layout[i]);if(c->mask_pipeline[i])wgpuRenderPipelineRelease(c->mask_pipeline[i]);}
 if(c->mask_module)wgpuShaderModuleRelease(c->mask_module);
 if(c->composite_group)wgpuBindGroupRelease(c->composite_group);if(c->composite_layout)wgpuBindGroupLayoutRelease(c->composite_layout);
 if(c->composite_pipeline)wgpuRenderPipelineRelease(c->composite_pipeline);if(c->composite_module)wgpuShaderModuleRelease(c->composite_module);
 if(c->scene_view)wgpuTextureViewRelease(c->scene_view);if(c->scene)wgpuTextureRelease(c->scene);
 if(c->flip_group)wgpuBindGroupRelease(c->flip_group);if(c->flip_layout)wgpuBindGroupLayoutRelease(c->flip_layout);
 if(c->flip_pipeline)wgpuRenderPipelineRelease(c->flip_pipeline);if(c->flip_module)wgpuShaderModuleRelease(c->flip_module);
 if(c->flipped_view)wgpuTextureViewRelease(c->flipped_view);if(c->flipped)wgpuTextureRelease(c->flipped);
  if(c->bind_group)wgpuBindGroupRelease(c->bind_group);if(c->bind_layout)wgpuBindGroupLayoutRelease(c->bind_layout);if(c->sampler)wgpuSamplerRelease(c->sampler);if(c->image_view)wgpuTextureViewRelease(c->image_view);if(c->image)wgpuTextureRelease(c->image);
  if(c->msaa_view)wgpuTextureViewRelease(c->msaa_view);if(c->msaa)wgpuTextureRelease(c->msaa);if(c->view)wgpuTextureViewRelease(c->view);if(c->texture)wgpuTextureRelease(c->texture);if(c->readback)wgpuBufferRelease(c->readback);if(c->vb)wgpuBufferRelease(c->vb);
  if(c->pipeline)wgpuRenderPipelineRelease(c->pipeline);if(c->module)wgpuShaderModuleRelease(c->module);if(c->queue)wgpuQueueRelease(c->queue);if(c->device)wgpuDeviceRelease(c->device);if(c->adapter)wgpuAdapterRelease(c->adapter);if(c->instance)wgpuInstanceRelease(c->instance);
 free(c);
}

NativeGpuContext *native_gpu_create(uint32_t count,uint32_t width,uint32_t height,const uint8_t *texels,uint32_t tex_width,uint32_t tex_height,char *name,size_t name_size) {
 if(!name||!name_size||!count||count%3||!width||!height||width>2048||height>2048||!texels||!tex_width||!tex_height||tex_width>2048||tex_height>2048)return NULL;
#if SIZE_MAX <= UINT32_MAX
 if(count>SIZE_MAX/32)return NULL;
#endif
 if(wgpuGetVersion()!=0x1d000101u){fprintf(stderr,"probe requires wgpu-native v29.0.1.1\n");return NULL;}
 NativeGpuContext *c=calloc(1,sizeof(*c));if(!c)return NULL;
 c->width=width;c->height=height;c->capacity=count;c->tex_width=tex_width;c->tex_height=tex_height;
  c->instance=wgpuCreateInstance(NULL);if(!c->instance)goto fail;
  /* wgpu-native v29.0.1.1 invokes adapter/device callbacks synchronously.
   * Its wgpuInstanceWaitAny is unimplemented. Do not generalize this bridge
   * to other WebGPU implementations or versions. */
  wgpuInstanceRequestAdapter(c->instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=on_adapter,.userdata1=&c->adapter});
  if(!c->adapter){fprintf(stderr,"adapter unavailable\n");goto fail;}
  WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;
  if(wgpuAdapterGetInfo(c->adapter,&info)==WGPUStatus_Success){snprintf(name,name_size,"%.*s (backend=%d, type=%d)",(int)info.device.length,info.device.data?info.device.data:"",(int)info.backendType,(int)info.adapterType);wgpuAdapterInfoFreeMembers(info);}
  wgpuAdapterRequestDevice(c->adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=on_device,.userdata1=&c->device});
  if(!c->device){fprintf(stderr,"device unavailable\n");goto fail;}c->queue=wgpuDeviceGetQueue(c->device);if(!c->queue)goto fail;
  const char *visualize_uv=getenv("NATIVE_GPU_SCENE_VISUALIZE_UV");
  const char *pack_uv=getenv("NATIVE_GPU_SCENE_PACK_UV");
  const char *selected_shader=pack_uv&&strcmp(pack_uv,"1")==0?packed_uv_diagnostic_shader:visualize_uv&&strcmp(visualize_uv,"1")==0?uv_diagnostic_shader:shader;
  WGPUShaderSourceWGSL wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;wgsl.code=(WGPUStringView){selected_shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;sd.nextInChain=&wgsl.chain;c->module=wgpuDeviceCreateShaderModule(c->device,&sd);if(!c->module)goto fail;
  WGPUVertexAttribute attrs[3]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},{.format=WGPUVertexFormat_Float32x4,.offset=8,.shaderLocation=1},{.format=WGPUVertexFormat_Float32x2,.offset=24,.shaderLocation=2}};
  WGPUVertexBufferLayout layout=WGPU_VERTEX_BUFFER_LAYOUT_INIT;layout.stepMode=WGPUVertexStepMode_Vertex;layout.arrayStride=32;layout.attributeCount=3;layout.attributes=attrs;
  WGPUBlendState blend=WGPU_BLEND_STATE_INIT;blend.color.operation=blend.alpha.operation=WGPUBlendOperation_Add;blend.color.srcFactor=blend.alpha.srcFactor=WGPUBlendFactor_One;blend.color.dstFactor=blend.alpha.dstFactor=WGPUBlendFactor_OneMinusSrcAlpha;
  WGPUColorTargetState target=WGPU_COLOR_TARGET_STATE_INIT;target.format=WGPUTextureFormat_RGBA8Unorm;target.blend=&blend;target.writeMask=WGPUColorWriteMask_All;
  WGPUFragmentState fragment=WGPU_FRAGMENT_STATE_INIT;fragment.module=c->module;fragment.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};fragment.targetCount=1;fragment.targets=&target;
  WGPURenderPipelineDescriptor pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;pd.vertex.module=c->module;pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};pd.vertex.bufferCount=1;pd.vertex.buffers=&layout;pd.fragment=&fragment;pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;pd.multisample.count=4;pd.multisample.mask=0xffffffff;
  c->pipeline=wgpuDeviceCreateRenderPipeline(c->device,&pd);if(!c->pipeline)goto fail;
  WGPUTextureDescriptor image_desc=WGPU_TEXTURE_DESCRIPTOR_INIT;
  image_desc.size=(WGPUExtent3D){tex_width,tex_height,1};image_desc.mipLevelCount=1;image_desc.sampleCount=1;image_desc.dimension=WGPUTextureDimension_2D;image_desc.format=WGPUTextureFormat_RGBA8Unorm;image_desc.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
  c->image=wgpuDeviceCreateTexture(c->device,&image_desc);if(!c->image)goto fail;
  WGPUTexelCopyTextureInfo image_dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;image_dst.texture=c->image;image_dst.aspect=WGPUTextureAspect_All;
  WGPUTexelCopyBufferLayout image_layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;image_layout.bytesPerRow=tex_width*4;image_layout.rowsPerImage=tex_height;
  wgpuQueueWriteTexture(c->queue,&image_dst,texels,(size_t)tex_width*tex_height*4,&image_layout,&image_desc.size);
  c->image_view=wgpuTextureCreateView(c->image,NULL);if(!c->image_view)goto fail;
  WGPUSamplerDescriptor sampler_desc=WGPU_SAMPLER_DESCRIPTOR_INIT;sampler_desc.addressModeU=WGPUAddressMode_ClampToEdge;sampler_desc.addressModeV=WGPUAddressMode_ClampToEdge;sampler_desc.magFilter=WGPUFilterMode_Linear;sampler_desc.minFilter=WGPUFilterMode_Linear;
  c->sampler=wgpuDeviceCreateSampler(c->device,&sampler_desc);if(!c->sampler)goto fail;
  c->bind_layout=wgpuRenderPipelineGetBindGroupLayout(c->pipeline,0);if(!c->bind_layout)goto fail;
  WGPUBindGroupEntry entries[2]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=c->image_view;entries[1].binding=1;entries[1].sampler=c->sampler;
  WGPUBindGroupDescriptor bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bg.layout=c->bind_layout;bg.entryCount=2;bg.entries=entries;c->bind_group=wgpuDeviceCreateBindGroup(c->device,&bg);if(!c->bind_group)goto fail;
  WGPUBufferDescriptor vd=WGPU_BUFFER_DESCRIPTOR_INIT;vd.size=(uint64_t)count*32;vd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;c->vb=wgpuDeviceCreateBuffer(c->device,&vd);if(!c->vb)goto fail;
  uint32_t stride=(width*4+255)&~255u;uint64_t total=(uint64_t)stride*height;
  WGPUBufferDescriptor rd=WGPU_BUFFER_DESCRIPTOR_INIT;rd.size=total;rd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;c->readback=wgpuDeviceCreateBuffer(c->device,&rd);if(!c->readback)goto fail;
  WGPUExtent3D extent={.width=width,.height=height,.depthOrArrayLayers=1};WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;
  td.size=extent;td.mipLevelCount=1;td.sampleCount=1;td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_TextureBinding;
  c->texture=wgpuDeviceCreateTexture(c->device,&td);if(!c->texture)goto fail;c->view=wgpuTextureCreateView(c->texture,NULL);if(!c->view)goto fail;
  td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
  c->flipped=wgpuDeviceCreateTexture(c->device,&td);if(!c->flipped)goto fail;c->flipped_view=wgpuTextureCreateView(c->flipped,NULL);if(!c->flipped_view)goto fail;
  td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_TextureBinding;
  c->scene=wgpuDeviceCreateTexture(c->device,&td);if(!c->scene)goto fail;c->scene_view=wgpuTextureCreateView(c->scene,NULL);if(!c->scene_view)goto fail;
  c->blur=wgpuDeviceCreateTexture(c->device,&td);if(!c->blur)goto fail;c->blur_view=wgpuTextureCreateView(c->blur,NULL);if(!c->blur_view)goto fail;
  WGPUShaderSourceWGSL flip_wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;flip_wgsl.code=(WGPUStringView){flip_shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor flip_sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;flip_sd.nextInChain=&flip_wgsl.chain;c->flip_module=wgpuDeviceCreateShaderModule(c->device,&flip_sd);if(!c->flip_module)goto fail;
  WGPUColorTargetState flip_target=WGPU_COLOR_TARGET_STATE_INIT;flip_target.format=WGPUTextureFormat_RGBA8Unorm;flip_target.writeMask=WGPUColorWriteMask_All;
  WGPUFragmentState flip_fs=WGPU_FRAGMENT_STATE_INIT;flip_fs.module=c->flip_module;flip_fs.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};flip_fs.targetCount=1;flip_fs.targets=&flip_target;
  WGPURenderPipelineDescriptor flip_pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;flip_pd.vertex.module=c->flip_module;flip_pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};flip_pd.fragment=&flip_fs;flip_pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;flip_pd.multisample.count=1;flip_pd.multisample.mask=0xffffffff;
  c->flip_pipeline=wgpuDeviceCreateRenderPipeline(c->device,&flip_pd);if(!c->flip_pipeline)goto fail;
  c->flip_layout=wgpuRenderPipelineGetBindGroupLayout(c->flip_pipeline,0);if(!c->flip_layout)goto fail;
  WGPUBindGroupEntry flip_entry=WGPU_BIND_GROUP_ENTRY_INIT;flip_entry.binding=0;flip_entry.textureView=c->scene_view;
  WGPUBindGroupDescriptor flip_bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;flip_bg.layout=c->flip_layout;flip_bg.entryCount=1;flip_bg.entries=&flip_entry;
  c->flip_group=wgpuDeviceCreateBindGroup(c->device,&flip_bg);if(!c->flip_group)goto fail;
  WGPUShaderSourceWGSL blur_wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;blur_wgsl.code=(WGPUStringView){horizontal_shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor blur_sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;blur_sd.nextInChain=&blur_wgsl.chain;c->blur_module=wgpuDeviceCreateShaderModule(c->device,&blur_sd);if(!c->blur_module)goto fail;
  WGPUFragmentState blur_fs=flip_fs;blur_fs.module=c->blur_module;
  WGPURenderPipelineDescriptor blur_pd=flip_pd;blur_pd.vertex.module=c->blur_module;blur_pd.fragment=&blur_fs;
  c->blur_pipeline=wgpuDeviceCreateRenderPipeline(c->device,&blur_pd);if(!c->blur_pipeline)goto fail;
  c->blur_layout=wgpuRenderPipelineGetBindGroupLayout(c->blur_pipeline,0);if(!c->blur_layout)goto fail;
  WGPUShaderSourceWGSL comp_wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;comp_wgsl.code=(WGPUStringView){composite_shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor comp_sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;comp_sd.nextInChain=&comp_wgsl.chain;c->composite_module=wgpuDeviceCreateShaderModule(c->device,&comp_sd);if(!c->composite_module)goto fail;
  WGPUColorTargetState comp_target=WGPU_COLOR_TARGET_STATE_INIT;comp_target.format=WGPUTextureFormat_RGBA8Unorm;comp_target.writeMask=WGPUColorWriteMask_All;comp_target.blend=&blend;
  WGPUFragmentState comp_fs=WGPU_FRAGMENT_STATE_INIT;comp_fs.module=c->composite_module;comp_fs.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};comp_fs.targetCount=1;comp_fs.targets=&comp_target;
  WGPURenderPipelineDescriptor comp_pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;comp_pd.vertex.module=c->composite_module;comp_pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};comp_pd.fragment=&comp_fs;comp_pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;comp_pd.multisample.count=1;comp_pd.multisample.mask=0xffffffff;
  c->composite_pipeline=wgpuDeviceCreateRenderPipeline(c->device,&comp_pd);if(!c->composite_pipeline)goto fail;
  c->composite_layout=wgpuRenderPipelineGetBindGroupLayout(c->composite_pipeline,0);if(!c->composite_layout)goto fail;
  WGPUBindGroupEntry comp_entry=WGPU_BIND_GROUP_ENTRY_INIT;comp_entry.binding=0;comp_entry.textureView=c->view;
  WGPUBindGroupDescriptor comp_bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;comp_bg.layout=c->composite_layout;comp_bg.entryCount=1;comp_bg.entries=&comp_entry;
  c->composite_group=wgpuDeviceCreateBindGroup(c->device,&comp_bg);if(!c->composite_group)goto fail;
  WGPUShaderSourceWGSL mask_wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;mask_wgsl.code=(WGPUStringView){mask_shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor mask_sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;mask_sd.nextInChain=&mask_wgsl.chain;c->mask_module=wgpuDeviceCreateShaderModule(c->device,&mask_sd);if(!c->mask_module)goto fail;
  comp_fs.module=c->mask_module;comp_pd.vertex.module=c->mask_module;
  for(int mode=0;mode<2;mode++){
   comp_fs.entryPoint=(WGPUStringView){mode?"inverse":"normal",WGPU_STRLEN};c->mask_pipeline[mode]=wgpuDeviceCreateRenderPipeline(c->device,&comp_pd);if(!c->mask_pipeline[mode])goto fail;
   c->mask_layout[mode]=wgpuRenderPipelineGetBindGroupLayout(c->mask_pipeline[mode],0);if(!c->mask_layout[mode])goto fail;
  }
  td.sampleCount=4;td.usage=WGPUTextureUsage_RenderAttachment;c->msaa=wgpuDeviceCreateTexture(c->device,&td);if(!c->msaa)goto fail;c->msaa_view=wgpuTextureCreateView(c->msaa,NULL);if(!c->msaa_view)goto fail;
  c->stride=stride;c->total=total;
  return c;
fail:
  native_gpu_destroy(c);return NULL;
}

/* Additional fixed-size texture objects for ordered layer experiments.
 * Must be destroyed by the owner before destroying the context. */
typedef struct NativeGpuTexture {NativeGpuContext *owner;WGPUTexture image;WGPUTextureView view;WGPUBindGroup group;uint32_t width,height;} NativeGpuTexture;
typedef struct NativeGpuDraw {uint32_t first,count;NativeGpuTexture *texture,*mask;uint32_t invert;float strength,feather;} NativeGpuDraw;
void native_gpu_texture_destroy(NativeGpuTexture *t){if(!t)return;if(t->group)wgpuBindGroupRelease(t->group);if(t->view)wgpuTextureViewRelease(t->view);if(t->image)wgpuTextureRelease(t->image);free(t);}
NativeGpuTexture *native_gpu_texture_create(NativeGpuContext *c,const uint8_t *pixels,size_t length,uint32_t width,uint32_t height){
 if(!c||!pixels||!width||!height||width>2048||height>2048||length!=(size_t)width*height*4)return NULL;
 NativeGpuTexture *t=calloc(1,sizeof(*t));if(!t)return NULL;t->owner=c;t->width=width;t->height=height;
 WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){width,height,1};td.mipLevelCount=1;td.sampleCount=1;td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
 t->image=wgpuDeviceCreateTexture(c->device,&td);if(!t->image)goto fail;
 WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=t->image;dst.aspect=WGPUTextureAspect_All;
 WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=width*4;layout.rowsPerImage=height;wgpuQueueWriteTexture(c->queue,&dst,pixels,length,&layout,&td.size);
 t->view=wgpuTextureCreateView(t->image,NULL);if(!t->view)goto fail;
 WGPUBindGroupEntry entries[2]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=t->view;entries[1].binding=1;entries[1].sampler=c->sampler;
 WGPUBindGroupDescriptor bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bg.layout=c->bind_layout;bg.entryCount=2;bg.entries=entries;t->group=wgpuDeviceCreateBindGroup(c->device,&bg);if(!t->group)goto fail;
 return t;
fail:native_gpu_texture_destroy(t);return NULL;
}

/* Update an existing layer or mask texture without rebuilding its bind group.
 * Caller owns straight validation and must supply premultiplied RGBA8. */
int native_gpu_texture_update(NativeGpuContext *c,NativeGpuTexture *t,const uint8_t *pixels,size_t length,uint32_t width,uint32_t height){
 if(!c||!t||t->owner!=c||!pixels||width!=t->width||height!=t->height||length!=(size_t)width*height*4)return 0;
 WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=t->image;dst.aspect=WGPUTextureAspect_All;
 WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=width*4;layout.rowsPerImage=height;
 WGPUExtent3D extent={width,height,1};wgpuQueueWriteTexture(c->queue,&dst,pixels,length,&layout,&extent);return 1;
}

/* Test-only resize: recreate size-dependent offscreen targets and readback.
 * Frames are already synchronously drained. Commit only after all handles exist. */
int native_gpu_resize(NativeGpuContext *c,uint32_t width,uint32_t height) {
 if(!c||!width||!height||width>2048||height>2048)return 0;
 if(width==c->width&&height==c->height)return 1;
 WGPUTexture texture=NULL,msaa=NULL,flipped=NULL,scene=NULL,blur=NULL;WGPUTextureView view=NULL,msaa_view=NULL,flipped_view=NULL,scene_view=NULL,blur_view=NULL;WGPUBuffer readback=NULL;WGPUBindGroup group=NULL,comp_group=NULL;int ok=0;
 uint32_t stride=(width*4+255)&~255u;uint64_t total=(uint64_t)stride*height;
 WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){width,height,1};td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;
 td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_TextureBinding;texture=wgpuDeviceCreateTexture(c->device,&td);if(!texture)goto done;view=wgpuTextureCreateView(texture,NULL);if(!view)goto done;
 td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;flipped=wgpuDeviceCreateTexture(c->device,&td);if(!flipped)goto done;flipped_view=wgpuTextureCreateView(flipped,NULL);if(!flipped_view)goto done;
 td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_TextureBinding;scene=wgpuDeviceCreateTexture(c->device,&td);if(!scene)goto done;scene_view=wgpuTextureCreateView(scene,NULL);if(!scene_view)goto done;
 blur=wgpuDeviceCreateTexture(c->device,&td);if(!blur)goto done;blur_view=wgpuTextureCreateView(blur,NULL);if(!blur_view)goto done;
 td.usage=WGPUTextureUsage_RenderAttachment;td.sampleCount=4;msaa=wgpuDeviceCreateTexture(c->device,&td);if(!msaa)goto done;msaa_view=wgpuTextureCreateView(msaa,NULL);if(!msaa_view)goto done;
 WGPUBufferDescriptor rd=WGPU_BUFFER_DESCRIPTOR_INIT;rd.size=total;rd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;readback=wgpuDeviceCreateBuffer(c->device,&rd);if(!readback)goto done;
 WGPUBindGroupEntry entry=WGPU_BIND_GROUP_ENTRY_INIT;entry.binding=0;entry.textureView=scene_view;
 WGPUBindGroupDescriptor bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bg.layout=c->flip_layout;bg.entryCount=1;bg.entries=&entry;group=wgpuDeviceCreateBindGroup(c->device,&bg);if(!group)goto done;
 entry.textureView=view;bg.layout=c->composite_layout;comp_group=wgpuDeviceCreateBindGroup(c->device,&bg);if(!comp_group)goto done;
 wgpuTextureViewRelease(c->blur_view);wgpuTextureRelease(c->blur);
 wgpuBindGroupRelease(c->composite_group);wgpuTextureViewRelease(c->scene_view);wgpuTextureRelease(c->scene);
 wgpuBindGroupRelease(c->flip_group);wgpuTextureViewRelease(c->view);wgpuTextureRelease(c->texture);
 wgpuTextureViewRelease(c->flipped_view);wgpuTextureRelease(c->flipped);wgpuTextureViewRelease(c->msaa_view);wgpuTextureRelease(c->msaa);wgpuBufferRelease(c->readback);
 c->blur=blur;c->blur_view=blur_view;c->scene=scene;c->scene_view=scene_view;c->composite_group=comp_group;c->texture=texture;c->view=view;c->flipped=flipped;c->flipped_view=flipped_view;c->msaa=msaa;c->msaa_view=msaa_view;c->readback=readback;c->flip_group=group;
 c->width=width;c->height=height;c->stride=stride;c->total=total;return 1;
done:
 if(blur_view)wgpuTextureViewRelease(blur_view);if(blur)wgpuTextureRelease(blur);if(comp_group)wgpuBindGroupRelease(comp_group);if(scene_view)wgpuTextureViewRelease(scene_view);if(scene)wgpuTextureRelease(scene);if(group)wgpuBindGroupRelease(group);if(readback)wgpuBufferRelease(readback);if(msaa_view)wgpuTextureViewRelease(msaa_view);if(msaa)wgpuTextureRelease(msaa);
 if(flipped_view)wgpuTextureViewRelease(flipped_view);if(flipped)wgpuTextureRelease(flipped);if(view)wgpuTextureViewRelease(view);if(texture)wgpuTextureRelease(texture);return ok;
}

/* Replace image contents only when size and byte length match exactly. */
int native_gpu_update_texture(NativeGpuContext *c,const uint8_t *texels,size_t length,uint32_t width,uint32_t height) {
 if(!c||!texels||width!=c->tex_width||height!=c->tex_height||length!=(size_t)width*height*4)return 0;
 WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=c->image;dst.aspect=WGPUTextureAspect_All;
 WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=width*4;layout.rowsPerImage=height;
 WGPUExtent3D extent={width,height,1};wgpuQueueWriteTexture(c->queue,&dst,texels,length,&layout,&extent);
 return 1;
}

/* Submit one scene and wait for completion, with optional synchronous
 * readback. The wait bounds in-flight work; it is not presentation. */
int native_gpu_frame_layers(NativeGpuContext *c,const float *vertices,uint32_t count,const NativeGpuDraw *draws,size_t draw_count,uint8_t *out) {
 if(!c||!vertices||!count||count%3||count>c->capacity||(!draws&&draw_count)||(draws&&!draw_count))return 0;
 for(size_t i=0;i<draw_count;i++)if(!draws[i].texture||draws[i].texture->owner!=c||!draws[i].count||draws[i].first%3||draws[i].count%3||draws[i].first>count||draws[i].count>count-draws[i].first||draws[i].invert>1||(draws[i].mask&&(!isfinite(draws[i].strength)||draws[i].strength<0||draws[i].strength>1||!isfinite(draws[i].feather)||draws[i].feather<0||draws[i].feather>8||draws[i].mask->owner!=c||draws[i].mask->width!=c->width||draws[i].mask->height!=c->height)))return 0;
 uint32_t width=c->width,height=c->height,stride=c->stride;uint64_t total=c->total;
 WGPUExtent3D extent={.width=width,.height=height,.depthOrArrayLayers=1};
 WGPUCommandEncoder encoder=NULL;WGPURenderPassEncoder pass=NULL;WGPUCommandBuffer command=NULL;
 WGPUBindGroup mask_group=NULL,blur_group=NULL;WGPUBuffer mask_options=NULL;
 int mapped=0,ok=0;
  wgpuQueueWriteBuffer(c->queue,c->vb,0,vertices,(size_t)count*32);
  encoder=wgpuDeviceCreateCommandEncoder(c->device,NULL);if(!encoder)goto cleanup;
  size_t count_passes=draws?draw_count:1;
  for(size_t i=0;i<count_passes;i++){
   WGPURenderPassColorAttachment attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;attachment.view=c->msaa_view;attachment.resolveTarget=c->view;attachment.loadOp=WGPULoadOp_Clear;attachment.storeOp=WGPUStoreOp_Store;attachment.depthSlice=WGPU_DEPTH_SLICE_UNDEFINED;attachment.clearValue=(WGPUColor){0,0,0,0};
   WGPURenderPassDescriptor rp=WGPU_RENDER_PASS_DESCRIPTOR_INIT;rp.colorAttachmentCount=1;rp.colorAttachments=&attachment;
   pass=wgpuCommandEncoderBeginRenderPass(encoder,&rp);if(!pass)goto cleanup;
   wgpuRenderPassEncoderSetPipeline(pass,c->pipeline);wgpuRenderPassEncoderSetVertexBuffer(pass,0,c->vb,0,(uint64_t)count*32);
   wgpuRenderPassEncoderSetBindGroup(pass,0,draws?draws[i].texture->group:c->bind_group,0,NULL);wgpuRenderPassEncoderDraw(pass,draws?draws[i].count:count,1,draws?draws[i].first:0,0);
   wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);pass=NULL;
   if(draws&&draws[i].mask){
    WGPUBufferDescriptor uniform=WGPU_BUFFER_DESCRIPTOR_INIT;uniform.size=16;uniform.usage=WGPUBufferUsage_Uniform|WGPUBufferUsage_CopyDst;
    mask_options=wgpuDeviceCreateBuffer(c->device,&uniform);if(!mask_options)goto cleanup;
    float data[4]={draws[i].strength,draws[i].feather,0,0};wgpuQueueWriteBuffer(c->queue,mask_options,0,data,sizeof(data));
    WGPUTextureView mask_view=draws[i].mask->view;
    if(draws[i].feather>0){
     WGPUBindGroupEntry h_entries[2]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};h_entries[0].binding=0;h_entries[0].textureView=mask_view;h_entries[1].binding=1;h_entries[1].buffer=mask_options;h_entries[1].size=16;
     WGPUBindGroupDescriptor h_bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;h_bg.layout=c->blur_layout;h_bg.entryCount=2;h_bg.entries=h_entries;blur_group=wgpuDeviceCreateBindGroup(c->device,&h_bg);if(!blur_group)goto cleanup;
     WGPURenderPassColorAttachment h_attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;h_attachment.view=c->blur_view;h_attachment.loadOp=WGPULoadOp_Clear;h_attachment.storeOp=WGPUStoreOp_Store;h_attachment.depthSlice=WGPU_DEPTH_SLICE_UNDEFINED;
     WGPURenderPassDescriptor h_pass=WGPU_RENDER_PASS_DESCRIPTOR_INIT;h_pass.colorAttachmentCount=1;h_pass.colorAttachments=&h_attachment;
     pass=wgpuCommandEncoderBeginRenderPass(encoder,&h_pass);if(!pass)goto cleanup;
     wgpuRenderPassEncoderSetPipeline(pass,c->blur_pipeline);wgpuRenderPassEncoderSetBindGroup(pass,0,blur_group,0,NULL);wgpuRenderPassEncoderDraw(pass,3,1,0,0);wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);pass=NULL;
     wgpuBindGroupRelease(blur_group);blur_group=NULL;mask_view=c->blur_view;
    }
    WGPUBindGroupEntry mask_entries[3]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};mask_entries[0].binding=0;mask_entries[0].textureView=c->view;mask_entries[1].binding=1;mask_entries[1].textureView=mask_view;mask_entries[2].binding=2;mask_entries[2].buffer=mask_options;mask_entries[2].size=16;
    WGPUBindGroupDescriptor mask_bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;mask_bg.layout=c->mask_layout[draws[i].invert];mask_bg.entryCount=3;mask_bg.entries=mask_entries;mask_group=wgpuDeviceCreateBindGroup(c->device,&mask_bg);if(!mask_group)goto cleanup;
   }
   WGPURenderPassColorAttachment comp_attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;comp_attachment.view=c->scene_view;comp_attachment.loadOp=i?WGPULoadOp_Load:WGPULoadOp_Clear;comp_attachment.storeOp=WGPUStoreOp_Store;comp_attachment.depthSlice=WGPU_DEPTH_SLICE_UNDEFINED;comp_attachment.clearValue=(WGPUColor){0,0,0,0};
   WGPURenderPassDescriptor comp_pass=WGPU_RENDER_PASS_DESCRIPTOR_INIT;comp_pass.colorAttachmentCount=1;comp_pass.colorAttachments=&comp_attachment;
   pass=wgpuCommandEncoderBeginRenderPass(encoder,&comp_pass);if(!pass)goto cleanup;
   wgpuRenderPassEncoderSetPipeline(pass,mask_group?c->mask_pipeline[draws[i].invert]:c->composite_pipeline);wgpuRenderPassEncoderSetBindGroup(pass,0,mask_group?mask_group:c->composite_group,0,NULL);wgpuRenderPassEncoderDraw(pass,3,1,0,0);
   wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);pass=NULL;
   if(mask_group){wgpuBindGroupRelease(mask_group);mask_group=NULL;}if(mask_options){wgpuBufferRelease(mask_options);mask_options=NULL;}
  }
  WGPURenderPassColorAttachment flip_attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;flip_attachment.view=c->flipped_view;flip_attachment.loadOp=WGPULoadOp_Clear;flip_attachment.storeOp=WGPUStoreOp_Store;flip_attachment.depthSlice=WGPU_DEPTH_SLICE_UNDEFINED;
  WGPURenderPassDescriptor flip_pass=WGPU_RENDER_PASS_DESCRIPTOR_INIT;flip_pass.colorAttachmentCount=1;flip_pass.colorAttachments=&flip_attachment;
  pass=wgpuCommandEncoderBeginRenderPass(encoder,&flip_pass);if(!pass)goto cleanup;
  wgpuRenderPassEncoderSetPipeline(pass,c->flip_pipeline);wgpuRenderPassEncoderSetBindGroup(pass,0,c->flip_group,0,NULL);wgpuRenderPassEncoderDraw(pass,3,1,0,0);wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);pass=NULL;
  if(out){
  WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=c->flipped;src.aspect=WGPUTextureAspect_All;
  WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=c->readback;dst.layout.bytesPerRow=stride;dst.layout.rowsPerImage=WGPU_COPY_STRIDE_UNDEFINED;
  wgpuCommandEncoderCopyTextureToBuffer(encoder,&src,&dst,&extent);}
  command=wgpuCommandEncoderFinish(encoder,NULL);if(!command)goto cleanup;
  wgpuQueueSubmit(c->queue,1,&command);
  if(out){
  MapState *map=calloc(1,sizeof(*map));if(!map)goto cleanup;atomic_init(&map->refs,2);atomic_init(&map->done,0);atomic_init(&map->ok,0);
  wgpuBufferMapAsync(c->readback,WGPUMapMode_Read,0,total,(WGPUBufferMapCallbackInfo){.callback=on_map,.userdata1=map});wgpuDevicePoll(c->device,true,NULL);
  mapped=atomic_load(&map->done)&&atomic_load(&map->ok);release_map(map);
  if(!mapped)goto cleanup;const uint8_t *data=wgpuBufferGetConstMappedRange(c->readback,0,total);if(!data)goto cleanup;
  for(uint32_t y=0;y<height;y++)memcpy(out+(size_t)y*width*4,data+(size_t)y*stride,(size_t)width*4);
  wgpuBufferUnmap(c->readback);mapped=0;
  } else {
    wgpuDevicePoll(c->device,true,NULL);
  }
  wgpuCommandBufferRelease(command);command=NULL;wgpuCommandEncoderRelease(encoder);encoder=NULL;
  ok=1;
cleanup:
  if(blur_group)wgpuBindGroupRelease(blur_group);if(mask_group)wgpuBindGroupRelease(mask_group);if(mask_options)wgpuBufferRelease(mask_options);
  if(mapped)wgpuBufferUnmap(c->readback);if(command)wgpuCommandBufferRelease(command);if(pass)wgpuRenderPassEncoderRelease(pass);if(encoder)wgpuCommandEncoderRelease(encoder);
  return ok;
}

int native_gpu_frame(NativeGpuContext *c,const float *vertices,uint32_t count,uint8_t *out){return native_gpu_frame_layers(c,vertices,count,NULL,0,out);}

int native_gpu_render(const float *vertices,uint32_t count,uint32_t frames,uint8_t *out,uint32_t width,uint32_t height,const uint8_t *texels,uint32_t tex_width,uint32_t tex_height,char *name,size_t name_size) {
 if(!vertices||!out||!frames||(size_t)count>SIZE_MAX/32/frames)return 0;
 NativeGpuContext *c=native_gpu_create(count,width,height,texels,tex_width,tex_height,name,name_size);if(!c)return 0;
 int ok=1;for(uint32_t i=0;i<frames;i++)if(!native_gpu_frame(c,vertices+(size_t)i*count*8,count,out)){ok=0;break;}
 native_gpu_destroy(c);return ok;
}
