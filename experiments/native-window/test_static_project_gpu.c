#define SDL_MAIN_HANDLED
#define PROJECT_TEST_FAILURES
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <assert.h>
#if defined(NATIVE_GPU_FAULT_DIAGNOSTIC) || defined(NATIVE_GPU_SCOPE_DIAGNOSTIC)
#include "gpu_fault_signal.h"
/* When compiled with the fault monitor, use the surface adapter's real
 * diagnostic signal rather than a separate wrapper or userdata object. */
#ifdef NATIVE_GPU_FAULT_MONITOR
#define observed_fault monitored_fault
#else
static NativeGpuFaultSignal observed_fault;
#endif
#ifdef NATIVE_GPU_SCOPE_DIAGNOSTIC
#include "gpu_scope_barrier.h"
static NativeScopeBarrier diagnostic_barrier;
#endif
#endif
static void test_adapter_cb(WGPURequestAdapterStatus s,WGPUAdapter a,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestAdapterStatus_Success);*(WGPUAdapter*)p=a;}
static void test_device_cb(WGPURequestDeviceStatus s,WGPUDevice d,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestDeviceStatus_Success);*(WGPUDevice*)p=d;}
static void map_cb(WGPUMapAsyncStatus s,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPUMapAsyncStatus_Success);*(int*)p=1;}
int main(int argc,char **argv){
 (void)argv;int inverted=argc>1 && argv[1][0]=='i';int animated=argc>2;int reverse=argc>3 && argv[3][0]=='r';int half=argc>3 && argv[3][0]=='h';
 WGPUInstance instance=wgpuCreateInstance(NULL);WGPUAdapter adapter=NULL;WGPUDevice dev=NULL;
#if defined(NATIVE_GPU_SCOPE_DIAGNOSTIC) || defined(NATIVE_GPU_FAULT_DIAGNOSTIC)
 NativeBackend requested=native_backend_parse(SDL_getenv("NATIVE_WGPU_BACKEND"));assert(requested!=NATIVE_BACKEND_INVALID);
 WGPURequestAdapterOptions options=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;if(requested==NATIVE_BACKEND_DX12)options.backendType=WGPUBackendType_D3D12;
 wgpuInstanceRequestAdapter(instance,&options,(WGPURequestAdapterCallbackInfo){.callback=test_adapter_cb,.userdata1=&adapter});assert(adapter);
#else
 wgpuInstanceRequestAdapter(instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=test_adapter_cb,.userdata1=&adapter});assert(adapter);
#endif
#if defined(NATIVE_GPU_FAULT_DIAGNOSTIC) || defined(NATIVE_GPU_SCOPE_DIAGNOSTIC)
 WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;
 int has_info=wgpuAdapterGetInfo(adapter,&info)==WGPUStatus_Success;
#if defined(NATIVE_GPU_SCOPE_DIAGNOSTIC) || defined(NATIVE_GPU_FAULT_DIAGNOSTIC)
 assert(requested!=NATIVE_BACKEND_DX12||(has_info&&info.backendType==WGPUBackendType_D3D12));
#endif
 if(has_info){fprintf(stderr,"adapter backend=%d type=%d vendor=%04x device=%04x\n",(int)info.backendType,(int)info.adapterType,info.vendorID,info.deviceID);wgpuAdapterInfoFreeMembers(info);}
 WGPUDeviceDescriptor descriptor=WGPU_DEVICE_DESCRIPTOR_INIT;
 descriptor.deviceLostCallbackInfo.mode=WGPUCallbackMode_AllowSpontaneous;descriptor.deviceLostCallbackInfo.callback=native_gpu_fault_device_lost;descriptor.deviceLostCallbackInfo.userdata1=&observed_fault;
 descriptor.uncapturedErrorCallbackInfo.callback=native_gpu_fault_uncaptured;descriptor.uncapturedErrorCallbackInfo.userdata1=&observed_fault;
 wgpuAdapterRequestDevice(adapter,&descriptor,(WGPURequestDeviceCallbackInfo){.callback=test_device_cb,.userdata1=&dev});assert(dev);
#else
 wgpuAdapterRequestDevice(adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=test_device_cb,.userdata1=&dev});assert(dev);
#endif
 SharedGpu shared={0};Gpu g={0};g.shared=&shared;g.instance=instance;g.device=dev;g.queue=wgpuDeviceGetQueue(dev);g.format=WGPUTextureFormat_RGBA8Unorm;
 assert(make_pipeline(&g));g.width=64;g.height=1;g.scene_clip_enabled=1;g.scene_first=3;g.scene_x=0;g.scene_y=0;g.scene_w=48;g.scene_h=1;
 float ui[3*8]={0};assert(upload(&g,ui,3));
 uint8_t red[4]={255,0,0,255},green[4]={0,255,0,128},mask[8]={255,255,255,255,0,0,0,0},empty_mask[8]={0};ProjectImageInput inputs[3]={{red,1,1},{green,1,1},{animated?empty_mask:mask,2,1}};ProjectDraw draws[2]={{0,3,0,0},{3,3,1,2}};
 assert(surface_project(&g,inputs,3,1,draws,2));
 /* Failed replacement must retain old image set, binding groups and scene
    metadata, even if some new textures or bind groups already exist. */
 ProjectImage *old_images=shared.project_images;WGPUBindGroup *old_groups=g.project_groups;
 const ProjectDraw *old_draws=g.project_draws;g.project_has_frame=1;
 ProjectDraw bad_draws[2]={{0,3,99,0},{3,3,1,2}};
 assert(!surface_project(&g,inputs,3,2,bad_draws,2));
 for(int fail=1;fail<=2;fail++) {
  project_test_fail_stage=fail;assert(!surface_project(&g,inputs,3,2,draws,2));
  assert(shared.project_images==old_images && shared.project_revision==1);
  assert(g.project_groups==old_groups && g.project_revision==1);
  assert(g.project_enabled && g.project_has_frame && g.project_draws==old_draws && g.project_draw_count==2);
 }
 project_test_fail_stage=0;
 assert(shared.project_images==old_images && shared.project_revision==1 && g.project_groups==old_groups);
 g.project_has_frame=0; /* Return to the initial static draw path. */

 uint32_t reverse_order[2]={1,0};if(reverse)assert(surface_project_order(&g,reverse_order,2,1));
 if(animated){ProjectMaskUpdate update={2,mask,2,1};assert(surface_project_masks(&g,&update,1,1));}
 float all[9*8]={0};float xy[6]={-1,-1,3,-1,-1,3};
 for(int layer=0;layer<2;layer++)for(int i=0;i<3;i++){float *p=all+(3+layer*3+i)*8;p[0]=xy[2*i];p[1]=xy[2*i+1];p[2]=p[0]+1;p[3]=.5f;p[4]=layer?(half?(inverted?4.5f:2.5f):(float)inverted):-1.f;p[5]=layer?.5f:1.f;p[6]=p[7]=.5f;}
 assert(upload(&g,all,animated?3:9));
 if(animated){const float tr[4]={.5f,.5f,-.5f,-.5f};for(int i=3;i<9;i++){all[i*8]=(all[i*8]+.5f)*2;all[i*8+1]=(all[i*8+1]+.5f)*2;}assert(surface_project_frame(&g,all+3*8,6,1,tr));}
 WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;
 WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){64,1,1};td.dimension=WGPUTextureDimension_2D;td.format=g.format;td.mipLevelCount=td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;WGPUTexture t=wgpuDeviceCreateTexture(dev,&td);WGPUTextureView v=wgpuTextureCreateView(t,NULL);
 bd.size=256;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;WGPUBuffer read=wgpuDeviceCreateBuffer(dev,&bd);
 WGPUCommandEncoder e=wgpuDeviceCreateCommandEncoder(dev,NULL);
 /* Exercise the application encoder: UI first, shared geometry and panel scissor. */
 assert(encode(&g,e,v,animated?3:9));
 WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=t;WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=read;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=1;WGPUExtent3D extent={64,1,1};wgpuCommandEncoderCopyTextureToBuffer(e,&src,&dst,&extent);WGPUCommandBuffer cmd=wgpuCommandEncoderFinish(e,NULL);wgpuQueueSubmit(g.queue,1,&cmd);
 int done=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&done});wgpuDevicePoll(dev,1,NULL);assert(done);const uint8_t *p=wgpuBufferGetConstMappedRange(read,0,256);fprintf(stderr,"pixel: %u %u %u %u; mask end: %u %u %u %u\n",p[0],p[1],p[2],p[3],p[31*4],p[31*4+1],p[31*4+2],p[31*4+3]);
 if(half && !inverted){assert(p[0]>=190&&p[0]<=192&&p[1]>=63&&p[1]<=65);assert(p[31*4]>=222&&p[31*4]<=224&&p[31*4+1]>=31&&p[31*4+1]<=33);}
 else if(half){assert(p[0]>=222&&p[0]<=224&&p[1]>=31&&p[1]<=33);assert(p[31*4]>=190&&p[31*4]<=192&&p[31*4+1]>=63&&p[31*4+1]<=65);}
 else if(reverse){assert(p[0]==255&&p[1]==0&&p[31*4]==255&&p[31*4+1]==0);}
 else if(!inverted){assert(p[0]>=190&&p[0]<=192&&p[1]>=63&&p[1]<=65);assert(p[31*4]==255&&p[31*4+1]==0);}
 else {assert(p[0]==255&&p[1]==0);assert(p[31*4]>=190&&p[31*4]<=192&&p[31*4+1]>=63&&p[31*4+1]<=65);}
 assert(p[2]==0&&p[3]==255);assert(p[63*4]>=25&&p[63*4]<=26&&p[63*4+1]>=40&&p[63*4+1]<=41&&p[63*4+2]>=63&&p[63*4+2]<=64&&p[63*4+3]==255);
 wgpuBufferUnmap(read);
 if(argc==1){
  /* Two independent per-window bind group sets on one real GPU device.
   * Exercise abort, stale frame rejection, successful publish and readback. */
  Gpu g2={0};g2.shared=&shared;g2.instance=instance;g2.device=dev;g2.queue=g.queue;g2.format=g.format;
  assert(make_pipeline(&g2));g2.width=64;g2.height=1;g2.scene_clip_enabled=1;g2.scene_first=3;g2.scene_x=0;g2.scene_y=0;g2.scene_w=48;g2.scene_h=1;
  assert(upload(&g2,ui,3));assert(surface_project(&g2,inputs,3,1,draws,2));
  void *surfaces[2]={&g,&g2};uint32_t order[2]={0,1};
  ProjectImage *previous_images=shared.project_images;WGPUBindGroup *previous_g=g.project_groups,*previous_g2=g2.project_groups;
  for(int failure=3;failure<=4;failure++){
   project_test_fail_stage=failure;assert(!surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,2,2));
   assert(shared.project_images==previous_images&&shared.project_revision==1&&g.project_groups==previous_g&&g2.project_groups==previous_g2);
  }
  project_test_fail_stage=0;
  void *candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,2,2);assert(candidate);
  uint64_t saved_frame=g.project_frame_revision;g.project_frame_revision=99;
  assert(!surface_commit_staged_project(candidate));g.project_frame_revision=saved_frame;
  /* Mutate one snapshot field at a time without touching any real GPU object.
     A rejected commit must retain the candidate for a later abort. */
  uint32_t saved_count=shared.project_count;shared.project_count=saved_count+1;assert(!surface_commit_staged_project(candidate));shared.project_count=saved_count;
  uint32_t saved_capacity=g2.project_vertex_capacity;g2.project_vertex_capacity=saved_capacity+1;assert(!surface_commit_staged_project(candidate));g2.project_vertex_capacity=saved_capacity;
  uint32_t saved_groups=g2.project_group_count;g2.project_group_count=saved_groups+1;assert(!surface_commit_staged_project(candidate));g2.project_group_count=saved_groups;
  WGPUBindGroupLayout saved_layout=g2.project_layout;g2.project_layout=NULL;assert(!surface_commit_staged_project(candidate));g2.project_layout=saved_layout;
  WGPUBuffer saved_transform=g2.project_transform;g2.project_transform=NULL;assert(!surface_commit_staged_project(candidate));g2.project_transform=saved_transform;
  WGPUSampler saved_sampler=g2.text_sampler;g2.text_sampler=NULL;assert(!surface_commit_staged_project(candidate));g2.text_sampler=saved_sampler;
  WGPUDevice saved_device=g2.device;g2.device=NULL;assert(!surface_commit_staged_project(candidate));g2.device=saved_device;
  assert(shared.project_images==previous_images&&g.project_groups==previous_g&&g2.project_groups==previous_g2);
  surface_abort_staged_project(candidate);
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,2,2);assert(candidate&&surface_commit_staged_project(candidate));
  assert(shared.project_revision==2&&g.project_revision==2&&g2.project_revision==2&&g.project_has_frame&&g2.project_has_frame);
  Gpu *pair[2]={&g,&g2};
  for(int i=0;i<2;i++){
   WGPUCommandEncoder pass=wgpuDeviceCreateCommandEncoder(dev,NULL);assert(encode(pair[i],pass,v,3));
   wgpuCommandEncoderCopyTextureToBuffer(pass,&src,&dst,&extent);WGPUCommandBuffer finished=wgpuCommandEncoderFinish(pass,NULL);wgpuQueueSubmit(g.queue,1,&finished);
   int mapped=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&mapped});wgpuDevicePoll(dev,1,NULL);assert(mapped);
   const uint8_t *result=wgpuBufferGetConstMappedRange(read,0,256);assert(result[0]>=190&&result[0]<=192&&result[1]>=63&&result[1]<=65);
   assert(result[31*4]==255&&result[31*4+1]==0);wgpuBufferUnmap(read);
   wgpuCommandBufferRelease(finished);wgpuCommandEncoderRelease(pass);
  }
  /* Real offscreen readback: independent masks in two windows on the same
   * device, with the same scene and revision, must yield different pixels. */
  uint8_t opposite_mask[8]={0,0,0,0,255,255,255,255};
  ProjectMaskUpdate per_mask[2]={{2,mask,2,1},{2,opposite_mask,2,1}};
  float identity[4]={1,1,0,0};ProjectWindowInput per_window[2]={{&per_mask[0],1,all+3*8,identity},{&per_mask[1],1,all+3*8,identity}};
  candidate=surface_stage_project_windows(surfaces,2,inputs,3,draws,order,2,per_window,6,3,3);assert(candidate&&surface_commit_staged_project(candidate));
  assert(g.project_window_images&&g2.project_window_images&&g.project_window_images[2].texture!=g2.project_window_images[2].texture);
  for(int i=0;i<2;i++){
   WGPUCommandEncoder pass=wgpuDeviceCreateCommandEncoder(dev,NULL);assert(encode(pair[i],pass,v,3));
   wgpuCommandEncoderCopyTextureToBuffer(pass,&src,&dst,&extent);WGPUCommandBuffer finished=wgpuCommandEncoderFinish(pass,NULL);wgpuQueueSubmit(g.queue,1,&finished);
   int mapped=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&mapped});wgpuDevicePoll(dev,1,NULL);assert(mapped);
   const uint8_t *result=wgpuBufferGetConstMappedRange(read,0,256);
   if(i==0){assert(result[0]>=190&&result[0]<=192&&result[1]>=63&&result[1]<=65);assert(result[31*4]==255&&result[31*4+1]==0);}
   else {assert(result[0]==255&&result[1]==0);assert(result[31*4]>=190&&result[31*4]<=192&&result[31*4+1]>=63&&result[31*4+1]<=65);}
   wgpuBufferUnmap(read);wgpuCommandBufferRelease(finished);wgpuCommandEncoderRelease(pass);
  }
  /* Fractional mask alpha exercises the filtering/alpha path used by soft
   * masks. Different windows retain independent textures and blending. This
   * checks GPU sampling, not the CPU blur or Canvas parity. */
  uint8_t soft_a[4]={128,128,128,128},soft_b[4]={64,64,64,64};
  ProjectMaskUpdate soft_masks[2]={{2,soft_a,1,1},{2,soft_b,1,1}};
  ProjectWindowInput soft_windows[2]={{&soft_masks[0],1,all+3*8,identity},{&soft_masks[1],1,all+3*8,identity}};
  candidate=surface_stage_project_windows(surfaces,2,inputs,3,draws,order,2,soft_windows,6,4,4);assert(candidate&&surface_commit_staged_project(candidate));
  for(int i=0;i<2;i++){
   WGPUCommandEncoder pass=wgpuDeviceCreateCommandEncoder(dev,NULL);assert(encode(pair[i],pass,v,3));
   wgpuCommandEncoderCopyTextureToBuffer(pass,&src,&dst,&extent);WGPUCommandBuffer finished=wgpuCommandEncoderFinish(pass,NULL);wgpuQueueSubmit(g.queue,1,&finished);
   int mapped=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&mapped});wgpuDevicePoll(dev,1,NULL);assert(mapped);
   const uint8_t *result=wgpuBufferGetConstMappedRange(read,0,256);int green_expected=i?16:32;
   assert(result[1]>=green_expected-2&&result[1]<=green_expected+2);assert(result[0]>=255-green_expected-2&&result[0]<=255-green_expected+2);assert(result[2]==0&&result[3]==255);
   wgpuBufferUnmap(read);wgpuCommandBufferRelease(finished);wgpuCommandEncoderRelease(pass);
  }
  fprintf(stderr,"GPU independent fractional masks and alpha blending: OK\n");
  /* Two sequential synthetic animation frames use opposite alpha halves.
   * A rejected candidate must leave both previous window images visible. This
   * tests GPU upload/publish only, not GIF decoding or browser timing. */
  uint8_t anim_first[16]={255,255,255,255,255,255,255,255,0,0,0,0,0,0,0,0};
  uint8_t anim_next[16]={0,0,0,0,0,0,0,0,255,255,255,255,255,255,255,255};
  ProjectMaskUpdate anim_mask={2,anim_first,4,1};ProjectWindowInput anim_views[2]={{&anim_mask,1,all+3*8,identity},{&anim_mask,1,all+3*8,identity}};
  candidate=surface_stage_project_windows(surfaces,2,inputs,3,draws,order,2,anim_views,6,5,5);assert(candidate&&surface_commit_staged_project(candidate));
  anim_mask.rgba=anim_next;candidate=surface_stage_project_windows(surfaces,2,inputs,3,draws,order,2,anim_views,6,6,6);assert(candidate);
  uint64_t media_saved_frame=g2.project_frame_revision;g2.project_frame_revision=99;assert(!surface_commit_staged_project(candidate));g2.project_frame_revision=media_saved_frame;surface_abort_staged_project(candidate);
  for(int step=0;step<2;step++){
   if(step==1){candidate=surface_stage_project_windows(surfaces,2,inputs,3,draws,order,2,anim_views,6,7,7);assert(candidate&&surface_commit_staged_project(candidate));}
   for(int i=0;i<2;i++){
    WGPUCommandEncoder pass=wgpuDeviceCreateCommandEncoder(dev,NULL);assert(encode(pair[i],pass,v,3));
    wgpuCommandEncoderCopyTextureToBuffer(pass,&src,&dst,&extent);WGPUCommandBuffer finished=wgpuCommandEncoderFinish(pass,NULL);wgpuQueueSubmit(g.queue,1,&finished);
    int mapped=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&mapped});wgpuDevicePoll(dev,1,NULL);assert(mapped);
    const uint8_t *result=wgpuBufferGetConstMappedRange(read,0,256);const uint8_t *left=result,*right=result+31*4;
    if(step==0){assert(left[0]>=190&&left[0]<=192&&left[1]>=63&&left[1]<=65);assert(right[0]==255&&right[1]==0);}
    else {assert(left[0]==255&&left[1]==0);assert(right[0]>=190&&right[0]<=192&&right[1]>=63&&right[1]<=65);}
    wgpuBufferUnmap(read);wgpuCommandBufferRelease(finished);wgpuCommandEncoderRelease(pass);
   }
  }
  fprintf(stderr,"GPU animated mask replacement and rollback in two windows: OK\n");
  /* Restore the original staged setup for the existing diagnostic cases. */
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,2,2);assert(candidate&&surface_commit_staged_project(candidate));
  assert(!g.project_window_images&&!g2.project_window_images);
  /* A floating inspector popup must be painted after the project, and may
   * extend outside the scene clip. Verify actual pixels on the selected GPU. */
  float overlay[6*8]={0};const float full[6]={-1,-1,3,-1,-1,3};
  for(int i=0;i<3;i++){float *q=overlay+(3+i)*8;q[0]=full[2*i];q[1]=full[2*i+1];q[4]=1.f;q[5]=1.f;}
  assert(upload(&g,overlay,6));g.ui_overlay_count=3;
  WGPUCommandEncoder over=wgpuDeviceCreateCommandEncoder(dev,NULL);assert(encode(&g,over,v,6));
  wgpuCommandEncoderCopyTextureToBuffer(over,&src,&dst,&extent);WGPUCommandBuffer over_cmd=wgpuCommandEncoderFinish(over,NULL);wgpuQueueSubmit(g.queue,1,&over_cmd);
  int overlay_done=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&overlay_done});wgpuDevicePoll(dev,1,NULL);assert(overlay_done);
  const uint8_t *overlay_pixel=wgpuBufferGetConstMappedRange(read,0,256);
  assert(overlay_pixel[0]==0&&overlay_pixel[1]==0&&overlay_pixel[2]==255&&overlay_pixel[3]==255);
  assert(overlay_pixel[63*4]==0&&overlay_pixel[63*4+1]==0&&overlay_pixel[63*4+2]==255&&overlay_pixel[63*4+3]==255);
  wgpuBufferUnmap(read);wgpuCommandBufferRelease(over_cmd);wgpuCommandEncoderRelease(over);g.ui_overlay_count=0;
  fprintf(stderr,"GPU full-window UI overlay order and clipping: OK\n");
  fprintf(stderr,"GPU two-window transaction test: OK\n");
#ifdef NATIVE_GPU_SCOPE_DIAGNOSTIC
  /* The scope covers only validation from resource staging on this thread.
   * It is not a GPU completion fence or protection against later device loss. */
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);
  assert(native_scope_begin(&diagnostic_barrier,dev));assert(!native_scope_begin(&diagnostic_barrier,dev));
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,3,3);
  NativeScopeOutcome clean=native_scope_finish(&diagnostic_barrier,instance,dev,2000);assert(clean==NATIVE_SCOPE_CLEAN&&candidate);
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);assert(surface_commit_staged_project(candidate));
  assert(shared.project_revision==3&&g.project_revision==3&&g2.project_revision==3);
  ProjectImage *scope_images=shared.project_images;WGPUBindGroup *scope_g=g.project_groups,*scope_g2=g2.project_groups;
  assert(native_scope_begin(&diagnostic_barrier,dev));
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,4,4);
  fprintf(stderr,"Injecting expected scoped validation error during diagnostic staging...\n");
  WGPUBufferDescriptor bad_scope=WGPU_BUFFER_DESCRIPTOR_INIT;bad_scope.size=4;bad_scope.usage=0;WGPUBuffer invalid_scope=wgpuDeviceCreateBuffer(dev,&bad_scope);
  NativeScopeOutcome captured=native_scope_finish(&diagnostic_barrier,instance,dev,2000);assert(captured==NATIVE_SCOPE_CAPTURED&&candidate);
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);
  surface_abort_staged_project(candidate);if(invalid_scope)wgpuBufferRelease(invalid_scope);
  assert(shared.project_images==scope_images&&g.project_groups==scope_g&&g2.project_groups==scope_g2&&shared.project_revision==3);
  assert(native_scope_begin(&diagnostic_barrier,dev));assert(native_scope_finish(&diagnostic_barrier,instance,dev,2000)==NATIVE_SCOPE_CLEAN);
  fprintf(stderr,"Two-scope two-view GPU staging barrier: OK\n");
#ifdef NATIVE_GPU_SCOPED_STAGE
  /* Unlike the external-scope test above, inject inside the actual diagnostic
   * stage operation. Its wrapper must discard the candidate on scope error. */
  scope_images=shared.project_images;scope_g=g.project_groups;scope_g2=g2.project_groups;
  project_test_fail_stage=5;
  assert(!surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,5,5));
  project_test_fail_stage=0;
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);
  assert(shared.project_images==scope_images&&g.project_groups==scope_g&&g2.project_groups==scope_g2&&shared.project_revision==3);
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,5,5);assert(candidate);surface_abort_staged_project(candidate);
  fprintf(stderr,"Injected GPU staging validation is rejected: OK\n");
#endif
#endif
#ifdef NATIVE_GPU_FAULT_DIAGNOSTIC
  /* Stage against two real GPU views, then trigger a real validation callback
   * and observe it BEFORE attempting the diagnostic-only commit. */
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);
  ProjectImage *live_images=shared.project_images;WGPUBindGroup *live_g=g.project_groups,*live_g2=g2.project_groups;
  candidate=surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,3,3);assert(candidate);
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY);
  fprintf(stderr,"Injecting expected GPU validation error before diagnostic commit...\n");
  WGPUBufferDescriptor bad=WGPU_BUFFER_DESCRIPTOR_INIT;bad.size=4;bad.usage=0;WGPUBuffer invalid=wgpuDeviceCreateBuffer(dev,&bad);
  for(int i=0;i<200 && native_gpu_fault_read(&observed_fault)==NATIVE_GPU_HEALTHY;i++){wgpuDevicePoll(dev,0,NULL);wgpuInstanceProcessEvents(instance);SDL_Delay(10);}
  assert(native_gpu_fault_read(&observed_fault)==NATIVE_GPU_UNCAPTURED_ERROR);
  assert(!surface_commit_staged_project(candidate));assert(shared.project_images==live_images&&g.project_groups==live_g&&g2.project_groups==live_g2);
  surface_abort_staged_project(candidate);
  assert(!surface_stage_project(surfaces,2,inputs,3,draws,order,2,all+3*8,6,3,3));
  if(invalid)wgpuBufferRelease(invalid);
  fprintf(stderr,"Observed GPU fault blocks diagnostic transaction: OK\n");
#endif
 }
 return 0;
}
