/* Fixture texture-array sharing, layer uploads and failure cleanup without a GPU. */
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <assert.h>
static int textures,views,groups,shaders,pipelines,layouts,writes,buffers,vertex_writes,uniform_writes,fail_view,fail_group,low_limits;
static unsigned next_layer;
#define H(T,n) ((T)(uintptr_t)(n))
WGPUStatus wgpuDeviceGetLimits(WGPUDevice d,WGPULimits *l){(void)d;l->maxTextureDimension2D=64;l->maxTextureArrayLayers=low_limits?99:100;return WGPUStatus_Success;}
WGPUTexture wgpuDeviceCreateTexture(WGPUDevice d,const WGPUTextureDescriptor *x){(void)d;assert(x->size.depthOrArrayLayers==100);textures++;return H(WGPUTexture,1);}
WGPUTextureView wgpuTextureCreateView(WGPUTexture t,const WGPUTextureViewDescriptor *d){(void)t;assert(d->dimension==WGPUTextureViewDimension_2DArray && d->arrayLayerCount==100);if(fail_view)return NULL;views++;return H(WGPUTextureView,2);}
void wgpuTextureRelease(WGPUTexture t){(void)t;textures--;}
void wgpuTextureViewRelease(WGPUTextureView v){(void)v;views--;}
void wgpuQueueWriteTexture(WGPUQueue q,const WGPUTexelCopyTextureInfo *d,const void *data,size_t n,const WGPUTexelCopyBufferLayout *l,const WGPUExtent3D *e){(void)q;(void)data;assert(d->origin.z==next_layer++ && n==64*64*4 && l->bytesPerRow==256 && e->depthOrArrayLayers==1);writes++;}
WGPUShaderModule wgpuDeviceCreateShaderModule(WGPUDevice d,const WGPUShaderModuleDescriptor *x){(void)d;(void)x;shaders++;return H(WGPUShaderModule,3);}
void wgpuShaderModuleRelease(WGPUShaderModule s){(void)s;shaders--;}
WGPURenderPipeline wgpuDeviceCreateRenderPipeline(WGPUDevice d,const WGPURenderPipelineDescriptor *x){(void)d;assert(x->vertex.bufferCount==1);pipelines++;return H(WGPURenderPipeline,4);}
void wgpuRenderPipelineRelease(WGPURenderPipeline p){(void)p;pipelines--;}
WGPUBindGroupLayout wgpuRenderPipelineGetBindGroupLayout(WGPURenderPipeline p,uint32_t i){(void)p;assert(i==0);layouts++;return H(WGPUBindGroupLayout,5);}
void wgpuBindGroupLayoutRelease(WGPUBindGroupLayout l){(void)l;layouts--;}
WGPUBindGroup wgpuDeviceCreateBindGroup(WGPUDevice d,const WGPUBindGroupDescriptor *x){(void)d;assert(x->entryCount==3);if(fail_group)return NULL;groups++;return H(WGPUBindGroup,6);}
void wgpuBindGroupRelease(WGPUBindGroup b){(void)b;groups--;}
WGPUBuffer wgpuDeviceCreateBuffer(WGPUDevice d,const WGPUBufferDescriptor *x){(void)d;buffers++;return H(WGPUBuffer,x->size==16?7:8);}
void wgpuBufferRelease(WGPUBuffer b){(void)b;buffers--;}
void wgpuQueueWriteBuffer(WGPUQueue q,WGPUBuffer b,uint64_t offset,const void *p,size_t size){(void)q;(void)offset;(void)p;if(b==H(WGPUBuffer,7)){assert(size==16);uniform_writes++;}else{assert(size==100*486*32);vertex_writes++;}}

int main(void){
 static uint8_t pixels[100*64*64*4];SharedGpu s={0};Gpu a={0},b={0};a.shared=b.shared=&s;a.device=b.device=H(WGPUDevice,1);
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
 assert(!textures&&!views&&!groups&&!shaders&&!pipelines&&!layouts&&!buffers);return 0;
}
