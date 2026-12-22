#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <assert.h>
static void test_adapter_cb(WGPURequestAdapterStatus s,WGPUAdapter a,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestAdapterStatus_Success);*(WGPUAdapter*)p=a;}
static void test_device_cb(WGPURequestDeviceStatus s,WGPUDevice d,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestDeviceStatus_Success);*(WGPUDevice*)p=d;}
static void map_cb(WGPUMapAsyncStatus s,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPUMapAsyncStatus_Success);*(int*)p=1;}
int main(void){
 WGPUInstance instance=wgpuCreateInstance(NULL);WGPUAdapter adapter=NULL;WGPUDevice dev=NULL;
 wgpuInstanceRequestAdapter(instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=test_adapter_cb,.userdata1=&adapter});assert(adapter);
 wgpuAdapterRequestDevice(adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=test_device_cb,.userdata1=&dev});assert(dev);
 SharedGpu shared={0};Gpu g={0};g.shared=&shared;g.device=dev;g.queue=wgpuDeviceGetQueue(dev);g.format=WGPUTextureFormat_RGBA8Unorm;
 WGPUSamplerDescriptor sd=WGPU_SAMPLER_DESCRIPTOR_INIT;sd.magFilter=sd.minFilter=WGPUFilterMode_Linear;g.text_sampler=wgpuDeviceCreateSampler(dev,&sd);
 uint8_t *pixels=calloc(100,64*64*4);for(int i=0;i<64*64;i++){pixels[4*i]=255;pixels[4*i+3]=255;pixels[64*64*4+4*i+1]=255;pixels[64*64*4+4*i+3]=128;}
 assert(surface_fixture_textures(&g,pixels,100*64*64*4,1));free(pixels);
 /* Two overlapping triangles, one per layer; remaining vertices degenerate. */
 float *verts=calloc(100*486*8,sizeof(float));for(int layer=0;layer<2;layer++){float xy[6]={-1,-1,3,-1,-1,3};for(int i=0;i<3;i++){float *v=verts+(layer*486+i)*8;v[0]=xy[2*i];v[1]=xy[2*i+1];v[6]=v[7]=.5f;}}
 WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=100*486*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;WGPUBuffer vb=wgpuDeviceCreateBuffer(dev,&bd);wgpuQueueWriteBuffer(g.queue,vb,0,verts,bd.size);free(verts);
 WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){64,1,1};td.dimension=WGPUTextureDimension_2D;td.format=g.format;td.mipLevelCount=td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;WGPUTexture t=wgpuDeviceCreateTexture(dev,&td);WGPUTextureView v=wgpuTextureCreateView(t,NULL);
 bd.size=256;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;WGPUBuffer read=wgpuDeviceCreateBuffer(dev,&bd);
 WGPUCommandEncoder e=wgpuDeviceCreateCommandEncoder(dev,NULL);WGPURenderPassColorAttachment ca=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;ca.view=v;ca.loadOp=WGPULoadOp_Clear;ca.storeOp=WGPUStoreOp_Store;WGPURenderPassDescriptor pd=WGPU_RENDER_PASS_DESCRIPTOR_INIT;pd.colorAttachmentCount=1;pd.colorAttachments=&ca;
 WGPURenderPassEncoder pass=wgpuCommandEncoderBeginRenderPass(e,&pd);wgpuRenderPassEncoderSetPipeline(pass,g.fixture_pipeline);wgpuRenderPassEncoderSetBindGroup(pass,0,g.fixture_group,0,NULL);wgpuRenderPassEncoderSetVertexBuffer(pass,0,vb,0,100*486*32);wgpuRenderPassEncoderDraw(pass,100*486,1,0,0);wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);
 WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=t;WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=read;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=1;WGPUExtent3D extent={64,1,1};wgpuCommandEncoderCopyTextureToBuffer(e,&src,&dst,&extent);WGPUCommandBuffer cmd=wgpuCommandEncoderFinish(e,NULL);wgpuQueueSubmit(g.queue,1,&cmd);
 int done=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256,(WGPUBufferMapCallbackInfo){.callback=map_cb,.userdata1=&done});wgpuDevicePoll(dev,1,NULL);assert(done);const uint8_t *p=wgpuBufferGetConstMappedRange(read,0,256);fprintf(stderr,"pixel: %u %u %u %u\n",p[0],p[1],p[2],p[3]);assert(p[0]>=126&&p[0]<=128&&p[1]>=127&&p[1]<=129&&p[2]==0&&p[3]==255);return 0;
}
