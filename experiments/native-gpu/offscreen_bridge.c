/* Offscreen research harness for wgpu-native v29.0.1.1 C ABI.
 * Not linked into the application. The Rust side owns and validates scene data.
 * A full renderer still needs image loading, clipping, masks, device-loss handling,
 * surfaces, presentation, threading, and Windows integration. */
#include <webgpu.h>
#include <wgpu.h>
#include <stdint.h>
#include <stdbool.h>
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
/* Experiment: reflect clip-space Y, then reverse readback rows. This tests
 * whether the opposite WebGL framebuffer origin changes MSAA sample coverage.
 * It is NOT a zero-copy presentation solution; a window would need a measured
 * GPU-side orientation strategy and parity tests on its actual backend. */
static const char *shader =
  "struct VOut { @builtin(position) p:vec4<f32>, @location(0) color:vec4<f32>, @location(1) uv:vec2<f32> };\n"
  "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var image_sampler:sampler;\n"
  "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) c:vec4<f32>, @location(2) uv:vec2<f32>)->VOut {"
  "var o:VOut; o.p=vec4<f32>(p.x,-p.y,0.0,1.0); o.color=c; o.uv=uv; return o; }\n"
  /* Input texture is already premultiplied, as in the current WebGL upload. */
  "@fragment fn fs(i:VOut)->@location(0) vec4<f32> {let size=vec2<f32>(textureDimensions(image)); let coverage=clamp(i.uv*size+vec2<f32>(0.5),vec2<f32>(0.0),vec2<f32>(1.0))*clamp((vec2<f32>(1.0)-i.uv)*size+vec2<f32>(0.5),vec2<f32>(0.0),vec2<f32>(1.0)); let t=textureSample(image,image_sampler,clamp(i.uv,vec2<f32>(0.0),vec2<f32>(1.0)))*coverage.x*coverage.y; return vec4<f32>(t.rgb*i.color.rgb*i.color.a,t.a*i.color.a);}";

/* One invocation reuses one device and its resources across `frames` packed
 * scenes of `count` vertices each. It synchronously reads back every frame,
 * and returns only the last image. This is not a production frame loop. */
int native_gpu_render(const float *vertices,uint32_t count,uint32_t frames,uint8_t *out,uint32_t width,uint32_t height,const uint8_t *texels,uint32_t tex_width,uint32_t tex_height,char *name,size_t name_size) {
  if(!vertices||!out||!name||!name_size||!count||!frames||((size_t)count>SIZE_MAX/32/frames)||count%3||!width||!height||width>2048||height>2048||!texels||!tex_width||!tex_height||tex_width>2048||tex_height>2048)return 0;
  if(wgpuGetVersion()!=0x1d000101u){fprintf(stderr,"probe requires wgpu-native v29.0.1.1\n");return 0;}
  int ok=0,mapped=0;WGPUInstance instance=NULL;WGPUAdapter adapter=NULL;WGPUDevice device=NULL;WGPUQueue queue=NULL;
  WGPUShaderModule module=NULL;WGPURenderPipeline pipeline=NULL;WGPUBuffer vb=NULL,readback=NULL;WGPUTexture texture=NULL,msaa=NULL;WGPUTextureView view=NULL,msaa_view=NULL;
  WGPUTexture image=NULL;WGPUTextureView image_view=NULL;WGPUSampler sampler=NULL;WGPUBindGroupLayout bind_layout=NULL;WGPUBindGroup bind_group=NULL;
  WGPUCommandEncoder encoder=NULL;WGPURenderPassEncoder pass=NULL;WGPUCommandBuffer command=NULL;
  instance=wgpuCreateInstance(NULL);if(!instance)goto cleanup;
  /* wgpu-native v29.0.1.1 invokes adapter/device callbacks synchronously.
   * Its wgpuInstanceWaitAny is unimplemented. Do not generalize this bridge
   * to other WebGPU implementations or versions. */
  wgpuInstanceRequestAdapter(instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=on_adapter,.userdata1=&adapter});
  if(!adapter){fprintf(stderr,"adapter unavailable\n");goto cleanup;}
  WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;
  if(wgpuAdapterGetInfo(adapter,&info)==WGPUStatus_Success){snprintf(name,name_size,"%.*s (backend=%d, type=%d)",(int)info.device.length,info.device.data?info.device.data:"",(int)info.backendType,(int)info.adapterType);wgpuAdapterInfoFreeMembers(info);}
  wgpuAdapterRequestDevice(adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=on_device,.userdata1=&device});
  if(!device){fprintf(stderr,"device unavailable\n");goto cleanup;}queue=wgpuDeviceGetQueue(device);if(!queue)goto cleanup;
  WGPUShaderSourceWGSL wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;wgsl.code=(WGPUStringView){shader,WGPU_STRLEN};
  WGPUShaderModuleDescriptor sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;sd.nextInChain=&wgsl.chain;module=wgpuDeviceCreateShaderModule(device,&sd);if(!module)goto cleanup;
  WGPUVertexAttribute attrs[3]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},{.format=WGPUVertexFormat_Float32x4,.offset=8,.shaderLocation=1},{.format=WGPUVertexFormat_Float32x2,.offset=24,.shaderLocation=2}};
  WGPUVertexBufferLayout layout=WGPU_VERTEX_BUFFER_LAYOUT_INIT;layout.stepMode=WGPUVertexStepMode_Vertex;layout.arrayStride=32;layout.attributeCount=3;layout.attributes=attrs;
  WGPUBlendState blend=WGPU_BLEND_STATE_INIT;blend.color.operation=blend.alpha.operation=WGPUBlendOperation_Add;blend.color.srcFactor=blend.alpha.srcFactor=WGPUBlendFactor_One;blend.color.dstFactor=blend.alpha.dstFactor=WGPUBlendFactor_OneMinusSrcAlpha;
  WGPUColorTargetState target=WGPU_COLOR_TARGET_STATE_INIT;target.format=WGPUTextureFormat_RGBA8Unorm;target.blend=&blend;target.writeMask=WGPUColorWriteMask_All;
  WGPUFragmentState fragment=WGPU_FRAGMENT_STATE_INIT;fragment.module=module;fragment.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};fragment.targetCount=1;fragment.targets=&target;
  WGPURenderPipelineDescriptor pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;pd.vertex.module=module;pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};pd.vertex.bufferCount=1;pd.vertex.buffers=&layout;pd.fragment=&fragment;pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;pd.multisample.count=4;pd.multisample.mask=0xffffffff;
  pipeline=wgpuDeviceCreateRenderPipeline(device,&pd);if(!pipeline)goto cleanup;
  WGPUTextureDescriptor image_desc=WGPU_TEXTURE_DESCRIPTOR_INIT;
  image_desc.size=(WGPUExtent3D){tex_width,tex_height,1};image_desc.mipLevelCount=1;image_desc.sampleCount=1;image_desc.dimension=WGPUTextureDimension_2D;image_desc.format=WGPUTextureFormat_RGBA8Unorm;image_desc.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
  image=wgpuDeviceCreateTexture(device,&image_desc);if(!image)goto cleanup;
  WGPUTexelCopyTextureInfo image_dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;image_dst.texture=image;image_dst.aspect=WGPUTextureAspect_All;
  WGPUTexelCopyBufferLayout image_layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;image_layout.bytesPerRow=tex_width*4;image_layout.rowsPerImage=tex_height;
  wgpuQueueWriteTexture(queue,&image_dst,texels,(size_t)tex_width*tex_height*4,&image_layout,&image_desc.size);
  image_view=wgpuTextureCreateView(image,NULL);if(!image_view)goto cleanup;
  WGPUSamplerDescriptor sampler_desc=WGPU_SAMPLER_DESCRIPTOR_INIT;sampler_desc.addressModeU=WGPUAddressMode_ClampToEdge;sampler_desc.addressModeV=WGPUAddressMode_ClampToEdge;sampler_desc.magFilter=WGPUFilterMode_Linear;sampler_desc.minFilter=WGPUFilterMode_Linear;
  sampler=wgpuDeviceCreateSampler(device,&sampler_desc);if(!sampler)goto cleanup;
  bind_layout=wgpuRenderPipelineGetBindGroupLayout(pipeline,0);if(!bind_layout)goto cleanup;
  WGPUBindGroupEntry entries[2]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=image_view;entries[1].binding=1;entries[1].sampler=sampler;
  WGPUBindGroupDescriptor bg=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bg.layout=bind_layout;bg.entryCount=2;bg.entries=entries;bind_group=wgpuDeviceCreateBindGroup(device,&bg);if(!bind_group)goto cleanup;
  WGPUBufferDescriptor vd=WGPU_BUFFER_DESCRIPTOR_INIT;vd.size=(uint64_t)count*32;vd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;vb=wgpuDeviceCreateBuffer(device,&vd);if(!vb)goto cleanup;
  uint32_t stride=(width*4+255)&~255u;uint64_t total=(uint64_t)stride*height;
  WGPUBufferDescriptor rd=WGPU_BUFFER_DESCRIPTOR_INIT;rd.size=total;rd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;readback=wgpuDeviceCreateBuffer(device,&rd);if(!readback)goto cleanup;
  WGPUExtent3D extent={.width=width,.height=height,.depthOrArrayLayers=1};WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;
  td.size=extent;td.mipLevelCount=1;td.sampleCount=1;td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
  texture=wgpuDeviceCreateTexture(device,&td);if(!texture)goto cleanup;view=wgpuTextureCreateView(texture,NULL);if(!view)goto cleanup;
  td.sampleCount=4;td.usage=WGPUTextureUsage_RenderAttachment;msaa=wgpuDeviceCreateTexture(device,&td);if(!msaa)goto cleanup;msaa_view=wgpuTextureCreateView(msaa,NULL);if(!msaa_view)goto cleanup;
  for(uint32_t frame=0;frame<frames;frame++){
  wgpuQueueWriteBuffer(queue,vb,0,vertices+(size_t)frame*count*8,(size_t)count*32);
  encoder=wgpuDeviceCreateCommandEncoder(device,NULL);if(!encoder)goto cleanup;
  WGPURenderPassColorAttachment attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;attachment.view=msaa_view;attachment.resolveTarget=view;attachment.loadOp=WGPULoadOp_Clear;attachment.storeOp=WGPUStoreOp_Store;attachment.depthSlice=WGPU_DEPTH_SLICE_UNDEFINED;attachment.clearValue=(WGPUColor){0,0,0,0};
  WGPURenderPassDescriptor rp=WGPU_RENDER_PASS_DESCRIPTOR_INIT;rp.colorAttachmentCount=1;rp.colorAttachments=&attachment;
  pass=wgpuCommandEncoderBeginRenderPass(encoder,&rp);if(!pass)goto cleanup;
  wgpuRenderPassEncoderSetPipeline(pass,pipeline);wgpuRenderPassEncoderSetBindGroup(pass,0,bind_group,0,NULL);wgpuRenderPassEncoderSetVertexBuffer(pass,0,vb,0,(uint64_t)count*32);wgpuRenderPassEncoderDraw(pass,count,1,0,0);wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);pass=NULL;
  WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=texture;src.aspect=WGPUTextureAspect_All;
  WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=readback;dst.layout.bytesPerRow=stride;dst.layout.rowsPerImage=WGPU_COPY_STRIDE_UNDEFINED;
  wgpuCommandEncoderCopyTextureToBuffer(encoder,&src,&dst,&extent);command=wgpuCommandEncoderFinish(encoder,NULL);if(!command)goto cleanup;
  wgpuQueueSubmit(queue,1,&command);
  MapState *map=calloc(1,sizeof(*map));if(!map)goto cleanup;atomic_init(&map->refs,2);atomic_init(&map->done,0);atomic_init(&map->ok,0);
  wgpuBufferMapAsync(readback,WGPUMapMode_Read,0,total,(WGPUBufferMapCallbackInfo){.callback=on_map,.userdata1=map});wgpuDevicePoll(device,true,NULL);
  mapped=atomic_load(&map->done)&&atomic_load(&map->ok);release_map(map);
  if(!mapped)goto cleanup;const uint8_t *data=wgpuBufferGetConstMappedRange(readback,0,total);if(!data)goto cleanup;
  for(uint32_t y=0;y<height;y++)memcpy(out+(size_t)y*width*4,data+(size_t)(height-1-y)*stride,(size_t)width*4);
  wgpuBufferUnmap(readback);mapped=0;
  wgpuCommandBufferRelease(command);command=NULL;wgpuCommandEncoderRelease(encoder);encoder=NULL;
  }
  ok=1;
cleanup:
  if(mapped)wgpuBufferUnmap(readback);if(command)wgpuCommandBufferRelease(command);if(pass)wgpuRenderPassEncoderRelease(pass);if(encoder)wgpuCommandEncoderRelease(encoder);
  if(bind_group)wgpuBindGroupRelease(bind_group);if(bind_layout)wgpuBindGroupLayoutRelease(bind_layout);if(sampler)wgpuSamplerRelease(sampler);if(image_view)wgpuTextureViewRelease(image_view);if(image)wgpuTextureRelease(image);
  if(msaa_view)wgpuTextureViewRelease(msaa_view);if(msaa)wgpuTextureRelease(msaa);if(view)wgpuTextureViewRelease(view);if(texture)wgpuTextureRelease(texture);if(readback)wgpuBufferRelease(readback);if(vb)wgpuBufferRelease(vb);
  if(pipeline)wgpuRenderPipelineRelease(pipeline);if(module)wgpuShaderModuleRelease(module);if(queue)wgpuQueueRelease(queue);if(device)wgpuDeviceRelease(device);if(adapter)wgpuAdapterRelease(adapter);if(instance)wgpuInstanceRelease(instance);
  return ok;
}
