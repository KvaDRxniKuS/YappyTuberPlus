/* Fixture texture-array sharing, layer uploads and failure cleanup without a GPU. */
#define PROJECT_TEST_FAILURES
#define WGPU_SURFACE_LIBRARY
#define NATIVE_GPU_FAULT_MONITOR
/* Keep fake handles away from the real wgpu runtime; simulate the pinned
 * synchronous scope callbacks and forbid event pumping in staged publication. */
#define wgpuDevicePushErrorScope fixture_push_scope
#define wgpuDevicePopErrorScope fixture_pop_scope
#define wgpuDevicePoll fixture_device_poll
#define wgpuInstanceProcessEvents fixture_process_events
#include "wgpu_surface.c"
#include <assert.h>
static int textures,views,groups,shaders,pipelines,layouts,writes,buffers,vertex_writes,uniform_writes,project_writes,fail_view,fail_group,low_limits;
static unsigned next_layer,next_buffer_id=100,next_texture_id=100,next_group_id=100;
static float vertex_first[2048],uniform_first[2048];static unsigned char texture_first[2048];static uintptr_t group_mask_view[2048];
#define H(T,n) ((T)(uintptr_t)(n))
static int fake_scope_index,fake_scope_error;
void fixture_push_scope(WGPUDevice d,WGPUErrorFilter filter){(void)d;assert(filter==WGPUErrorFilter_Validation||filter==WGPUErrorFilter_OutOfMemory);}
WGPUFuture fixture_pop_scope(WGPUDevice d,WGPUPopErrorScopeCallbackInfo info){
 (void)d;WGPUStringView message={0};WGPUErrorType type=fake_scope_error&&fake_scope_index%2==0?WGPUErrorType_Validation:WGPUErrorType_NoError;
 fake_scope_index++;info.callback(WGPUPopErrorScopeStatus_Success,type,message,info.userdata1,info.userdata2);return (WGPUFuture){0};
}
WGPUBool fixture_device_poll(WGPUDevice d,WGPUBool wait,WGPUSubmissionIndex const *index){(void)d;(void)wait;(void)index;assert(!"unexpected GPU event polling");return 0;}
void fixture_process_events(WGPUInstance instance){(void)instance;assert(!"unexpected GPU event dispatch");}
WGPUStatus wgpuDeviceGetLimits(WGPUDevice d,WGPULimits *l){(void)d;l->maxTextureDimension2D=64;l->maxBufferSize=1048576;l->maxTextureArrayLayers=low_limits?99:100;return WGPUStatus_Success;}
WGPUTexture wgpuDeviceCreateTexture(WGPUDevice d,const WGPUTextureDescriptor *x){(void)d;assert(x->size.depthOrArrayLayers==100 || x->size.depthOrArrayLayers==1);textures++;return H(WGPUTexture,x->size.depthOrArrayLayers==100?1:next_texture_id++);}
WGPUTextureView wgpuTextureCreateView(WGPUTexture t,const WGPUTextureViewDescriptor *d){if(t==H(WGPUTexture,1))assert(d && d->dimension==WGPUTextureViewDimension_2DArray && d->arrayLayerCount==100);else assert(!d);if(fail_view)return NULL;views++;return H(WGPUTextureView,(uintptr_t)t+2048);}
void wgpuTextureRelease(WGPUTexture t){(void)t;textures--;}
void wgpuTextureViewRelease(WGPUTextureView v){(void)v;views--;}
void wgpuQueueWriteTexture(WGPUQueue q,const WGPUTexelCopyTextureInfo *d,const void *data,size_t n,const WGPUTexelCopyBufferLayout *l,const WGPUExtent3D *e){(void)q;if(d->texture==H(WGPUTexture,1)){assert(d->origin.z==next_layer++ && n==64*64*4 && l->bytesPerRow==256 && e->depthOrArrayLayers==1);writes++;}else{assert(n==16 && l->bytesPerRow==8);assert((uintptr_t)d->texture<2048);texture_first[(uintptr_t)d->texture]=((const unsigned char*)data)[0];project_writes++;}}
WGPUShaderModule wgpuDeviceCreateShaderModule(WGPUDevice d,const WGPUShaderModuleDescriptor *x){(void)d;(void)x;shaders++;return H(WGPUShaderModule,3);}
void wgpuShaderModuleRelease(WGPUShaderModule s){(void)s;shaders--;}
WGPURenderPipeline wgpuDeviceCreateRenderPipeline(WGPUDevice d,const WGPURenderPipelineDescriptor *x){(void)d;assert(x->vertex.bufferCount==1);pipelines++;return H(WGPURenderPipeline,4);}
void wgpuRenderPipelineRelease(WGPURenderPipeline p){(void)p;pipelines--;}
WGPUBindGroupLayout wgpuRenderPipelineGetBindGroupLayout(WGPURenderPipeline p,uint32_t i){(void)p;assert(i<=1);layouts++;return H(WGPUBindGroupLayout,5);}
void wgpuBindGroupLayoutRelease(WGPUBindGroupLayout l){(void)l;layouts--;}
WGPUBindGroup wgpuDeviceCreateBindGroup(WGPUDevice d,const WGPUBindGroupDescriptor *x){(void)d;assert(x->entryCount==3 || x->entryCount==2 || x->entryCount==1);if(fail_group)return NULL;groups++;unsigned id=next_group_id++;assert(id<2048);if(x->entryCount==3)group_mask_view[id]=(uintptr_t)x->entries[2].textureView;return H(WGPUBindGroup,id);}
void wgpuBindGroupRelease(WGPUBindGroup b){(void)b;groups--;}
WGPUBuffer wgpuDeviceCreateBuffer(WGPUDevice d,const WGPUBufferDescriptor *x){(void)d;buffers++;return H(WGPUBuffer,next_buffer_id++);}
void wgpuBufferRelease(WGPUBuffer b){(void)b;buffers--;}
void wgpuQueueWriteBuffer(WGPUQueue q,WGPUBuffer b,uint64_t offset,const void *p,size_t size){(void)q;(void)offset;(void)p;if(size==16){assert((uintptr_t)b<2048);uniform_first[(uintptr_t)b]=((const float *)p)[0];uniform_writes++;}else{assert(size==100*486*32 || size==6*32);if(size==6*32){assert((uintptr_t)b<2048);vertex_first[(uintptr_t)b]=((const float *)p)[0];}vertex_writes++;}}

int main(void){
 static uint8_t pixels[100*64*64*4];SharedGpu s={0};Gpu a={0},b={0};a.shared=b.shared=&s;a.instance=b.instance=H(WGPUInstance,1);a.device=b.device=H(WGPUDevice,1);a.queue=b.queue=H(WGPUQueue,1);a.text_sampler=b.text_sampler=H(WGPUSampler,1);
 low_limits=1;assert(!surface_fixture_textures(&a,pixels,sizeof pixels,1));assert(!textures);low_limits=0;
 fail_view=1;assert(!surface_fixture_textures(&a,pixels,sizeof pixels,1));assert(!textures&&!views);fail_view=0;
 fail_group=1;assert(!surface_fixture_textures(&a,pixels,sizeof pixels,1));assert(textures==1&&views==1&&writes==100&&!groups&&!shaders&&!pipelines&&!layouts);fail_group=0;
 assert(surface_fixture_textures(&a,pixels,sizeof pixels,1));assert(surface_fixture_textures(&b,pixels,sizeof pixels,1));
 assert(textures==1&&views==1&&writes==100&&groups==2&&shaders==2&&pipelines==2&&layouts==2);
 static float points[100*486*8],transform[4]={1,1,0,0};
 assert(!surface_fixture_frame(&a,points,3,1,transform));
 assert(surface_fixture_frame(&a,points,100*486,1,transform));
 assert(surface_fixture_frame(&b,points,100*486,1,transform));
 assert(vertex_writes==1&&uniform_writes==2&&buffers==3);
 assert(surface_fixture_frame(&b,points,100*486,2,transform));assert(vertex_writes==2);
 assert(surface_fixture_textures(&a,NULL,0,0));assert(!a.fixture_enabled&&b.fixture_enabled);
 clear_fixture(&a);clear_fixture(&b);clear_shared_fixture(&s);
 ProjectImageInput project[2]={{pixels,2,2},{pixels+16,2,2}};ProjectDraw draws[2]={{0,3,0,0},{3,3,1,0}};
 assert(surface_project(&a,project,2,1,draws,2));assert(surface_project(&b,project,2,1,draws,2));
 assert(textures==2&&views==2&&project_writes==2&&groups==6&&shaders==2&&pipelines==2&&layouts==4);
 assert(surface_project(&a,project,2,1,draws,2));assert(project_writes==2);
 uint32_t valid_order[2]={1,0},invalid_order[2]={1,1};assert(!surface_project_order(&a,invalid_order,2,1));assert(surface_project_order(&a,valid_order,2,1));
 ProjectMaskUpdate update={1,pixels,2,2},bad_update[2]={{0,pixels,2,2},{1,pixels,1,2}};
 assert(!surface_project_masks(&a,bad_update,2,1));assert(project_writes==2);
 assert(surface_project_masks(&a,&update,1,1));assert(surface_project_masks(&b,&update,1,1));assert(project_writes==3);
 assert(surface_project_masks(&a,&update,1,2));assert(project_writes==4);
 static float project_points[6*8],other_points[6*8];project_points[0]=10.f;other_points[0]=20.f;assert(!surface_project_frame(&a,project_points,3,1,transform));
 assert(surface_project_frame(&a,project_points,6,1,transform));assert(surface_project_frame(&b,other_points,6,1,transform));assert(vertex_writes==4);
 assert(a.project_vertices&&b.project_vertices&&a.project_vertices!=b.project_vertices);assert(vertex_first[(uintptr_t)a.project_vertices]==10.f&&vertex_first[(uintptr_t)b.project_vertices]==20.f);
 assert(surface_project_frame(&b,project_points,6,2,transform));assert(vertex_writes==5);assert(vertex_first[(uintptr_t)a.project_vertices]==10.f&&vertex_first[(uintptr_t)b.project_vertices]==10.f);
 /* Two-window candidate stages all textures, frame and bind groups without
    touching live state. Inject allocation failures, abort and stale commit. */
 Gpu *windows[2]={&a,&b};void *contexts[2]={&a,&b};ProjectImage *old_images=s.project_images;WGPUBuffer old_vertices_a=a.project_vertices,old_vertices_b=b.project_vertices;
 WGPUBindGroup *old_a=a.project_groups,*old_b=b.project_groups;const ProjectDraw *old_draws=a.project_draws;
 for(int k=0;k<3;k++){
  int stage=(int[]){3,4,6}[k];project_test_fail_stage=stage;assert(!stage_project_gpu(windows,2,project,2,draws,valid_order,2,project_points,6,2,3));
  assert(s.project_revision==1&&s.project_images==old_images&&a.project_vertices==old_vertices_a&&b.project_vertices==old_vertices_b&&a.project_groups==old_a&&b.project_groups==old_b);
  assert(textures==2&&views==2&&groups==6&&buffers==4);
 }
 project_test_fail_stage=0;
 assert(!stage_project_gpu(windows,2,project,2,draws,invalid_order,2,project_points,6,2,3));
 Gpu *duplicate[2]={&a,&a};assert(!stage_project_gpu(duplicate,2,project,2,draws,valid_order,2,project_points,6,2,3));
 void *candidate=surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,2,3);assert(candidate);
 assert(s.project_revision==1&&a.project_draws==old_draws&&a.project_groups==old_a&&b.project_groups==old_b);
 a.project_frame_revision=99;assert(!surface_commit_staged_project(candidate));assert(s.project_revision==1&&a.project_groups==old_a&&b.project_groups==old_b);
 a.project_frame_revision=1;b.project_enabled=0;assert(!surface_commit_staged_project(candidate));b.project_enabled=1;
 surface_abort_staged_project(candidate);assert(textures==2&&views==2&&groups==6&&buffers==4);
 candidate=surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,2,3);assert(candidate&&surface_commit_staged_project(candidate));
 assert(s.project_revision==2&&a.project_frame_revision==3&&b.project_frame_revision==3&&s.project_mask_revision==3);
 assert(a.project_revision==2&&b.project_revision==2&&a.project_has_frame&&b.project_has_frame&&a.project_draws==draws&&b.project_order==valid_order);
 assert(textures==2&&views==2&&groups==6&&buffers==4);
 /* The real staging wrapper must discard the candidate when a synchronous
    scope callback reports validation; active resources stay unchanged. */
 old_images=s.project_images;old_vertices_a=a.project_vertices;old_vertices_b=b.project_vertices;old_a=a.project_groups;old_b=b.project_groups;fake_scope_error=1;
 assert(!surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,3,4));fake_scope_error=0;
 assert(s.project_revision==2&&s.project_images==old_images&&a.project_vertices==old_vertices_a&&b.project_vertices==old_vertices_b&&a.project_groups==old_a&&b.project_groups==old_b);
 assert(textures==2&&views==2&&groups==6&&buffers==4);
 candidate=surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,3,4);assert(candidate);surface_abort_staged_project(candidate);
 assert(textures==2&&views==2&&groups==6&&buffers==4);
 ProjectImageInput bad={pixels,65,1};assert(!surface_project(&a,&bad,1,3,draws,2));assert(s.project_revision==2&&textures==2&&views==2);
 /* Per-window cropped masks and UV buffers must remain distinct even when
    revisions coincide. A failed or stale multi-window candidate is inert. */
 uint8_t mask_a[16]={17},mask_b[16]={29};ProjectMaskUpdate ma={1,mask_a,2,2},mb={1,mask_b,2,2};
 ProjectDraw masked[2]={{0,3,0,1},{3,3,0,1}};float tr_a[4]={1,1,0,0},tr_b[4]={2,1,0,0};ProjectWindowInput inputs[2]={{&ma,1,project_points,tr_a},{&mb,1,other_points,tr_b}};
 int old_writes=project_writes,old_vertex_writes=vertex_writes;
 inputs[1].transform=NULL;assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));inputs[1].transform=tr_b;
 tr_b[0]=NAN;assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));tr_b[0]=2.f;
 inputs[1].points=NULL;assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));inputs[1].points=other_points;
 mb.index=0;assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));mb.index=1;
 ProjectMaskUpdate duplicate_masks[2]={ma,ma};inputs[0].masks=duplicate_masks;inputs[0].mask_count=2;
 assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));inputs[0].masks=&ma;inputs[0].mask_count=1;
 assert(project_writes==old_writes&&vertex_writes==old_vertex_writes&&textures==2&&buffers==4);
 project_test_fail_stage=6;assert(!surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4));project_test_fail_stage=0;
 assert(textures==2&&views==2&&groups==6&&buffers==4&&s.project_images==old_images);
 candidate=surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4);assert(candidate);
 b.project_frame_revision=99;assert(!surface_commit_staged_project(candidate));b.project_frame_revision=3;surface_abort_staged_project(candidate);
 assert(textures==2&&views==2&&groups==6&&buffers==4&&s.project_images==old_images);
 candidate=surface_stage_project_windows(contexts,2,project,2,masked,valid_order,2,inputs,6,3,4);assert(candidate&&surface_commit_staged_project(candidate));
 assert(a.project_window_images&&b.project_window_images&&a.project_window_images!=b.project_window_images);
 uintptr_t ta=(uintptr_t)a.project_window_images[1].texture,tb=(uintptr_t)b.project_window_images[1].texture;
 assert(ta!=tb&&texture_first[ta]==17&&texture_first[tb]==29);
 assert(group_mask_view[(uintptr_t)a.project_groups[0]]==ta+2048&&group_mask_view[(uintptr_t)b.project_groups[0]]==tb+2048);
 assert(vertex_first[(uintptr_t)a.project_vertices]==10.f&&vertex_first[(uintptr_t)b.project_vertices]==20.f);
 assert(a.project_transform!=b.project_transform&&uniform_first[(uintptr_t)a.project_transform]==1.f&&uniform_first[(uintptr_t)b.project_transform]==2.f);
 assert(!surface_project_masks(&a,&ma,1,5));assert(!surface_project_masks(&b,&mb,1,5));
 assert(textures==4&&views==4&&groups==6&&buffers==4);
 /* Replacing with the legacy candidate releases both window-specific sets. */
 candidate=surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,4,5);assert(candidate&&surface_commit_staged_project(candidate));
 assert(!a.project_window_images&&!b.project_window_images&&textures==2&&views==2&&groups==6&&buffers==4);
 old_images=s.project_images;old_vertices_a=a.project_vertices;old_vertices_b=b.project_vertices;old_a=a.project_groups;old_b=b.project_groups;
 /* Once the process-lifetime signal is set, every public upload/draw/stage
    boundary fails without touching the old owner or calling a fake GPU. */
 WGPUStringView fault_msg={0};native_gpu_fault_uncaptured(NULL,WGPUErrorType_Validation,fault_msg,&monitored_fault,NULL);
 int before_writes=vertex_writes+uniform_writes+project_writes;
 assert(!surface_project(&a,project,2,3,draws,2));assert(!surface_project_frame(&a,project_points,6,4,transform));
 assert(!surface_project_order(&a,valid_order,2,4));assert(!surface_project_masks(&a,&update,1,4));
 assert(!surface_fixture_textures(&a,pixels,sizeof pixels,1));assert(!surface_fixture_frame(&a,points,100*486,4,transform));
 assert(!surface_set_text(&a,pixels,1,1));assert(!surface_set_panel_text(&a,pixels,1,1));
 assert(!surface_stage_project(contexts,2,project,2,draws,valid_order,2,project_points,6,3,4));
 assert(surface_draw(&a,NULL,project_points,3)==-1);assert(before_writes==vertex_writes+uniform_writes+project_writes);
 assert(s.project_revision==4&&s.project_images==old_images&&a.project_vertices==old_vertices_a&&b.project_vertices==old_vertices_b&&a.project_groups==old_a&&b.project_groups==old_b);
 surface_forget_project(&a);assert(!a.project_enabled);
 clear_project_groups(&a);clear_project_groups(&b);wgpuBindGroupRelease(a.project_transform_group);wgpuBindGroupRelease(b.project_transform_group);
 wgpuBindGroupLayoutRelease(a.project_transform_layout);wgpuBindGroupLayoutRelease(b.project_transform_layout);wgpuBufferRelease(a.project_transform);wgpuBufferRelease(b.project_transform);
 wgpuBindGroupLayoutRelease(a.project_layout);wgpuBindGroupLayoutRelease(b.project_layout);
 wgpuRenderPipelineRelease(a.project_pipeline);wgpuRenderPipelineRelease(b.project_pipeline);wgpuShaderModuleRelease(a.project_shader);wgpuShaderModuleRelease(b.project_shader);
 release_project_images(s.project_images,s.project_count);if(a.project_vertices)wgpuBufferRelease(a.project_vertices);if(b.project_vertices)wgpuBufferRelease(b.project_vertices);
 assert(!textures&&!views&&!groups&&!shaders&&!pipelines&&!layouts&&!buffers);return 0;
}
