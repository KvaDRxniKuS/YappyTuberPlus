/* Offscreen integration check: field and list text must coexist independently.
 * Requires the pinned wgpu-native SDK and an available adapter; not a GUI test. */
#define SDL_MAIN_HANDLED
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <assert.h>
static void adapter_cb_test(WGPURequestAdapterStatus s,WGPUAdapter a,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestAdapterStatus_Success);*(WGPUAdapter*)p=a;}
static void device_cb_test(WGPURequestDeviceStatus s,WGPUDevice d,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPURequestDeviceStatus_Success);*(WGPUDevice*)p=d;}
static void map_cb_test(WGPUMapAsyncStatus s,WGPUStringView m,void *p,void *u){(void)m;(void)u;assert(s==WGPUMapAsyncStatus_Success);*(int*)p=1;}
static void render_and_check(Gpu *g,WGPUTexture target,WGPUTextureView view,int panel_enabled) {
    WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=256*16;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;
    WGPUBuffer read=wgpuDeviceCreateBuffer(g->device,&bd);assert(read);assert(upload_text_quad(g));
    WGPUCommandEncoder e=wgpuDeviceCreateCommandEncoder(g->device,NULL);assert(encode(g,e,view,0));
    WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=target;
    WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=read;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=16;
    WGPUExtent3D extent={16,16,1};wgpuCommandEncoderCopyTextureToBuffer(e,&src,&dst,&extent);
    WGPUCommandBuffer cmd=wgpuCommandEncoderFinish(e,NULL);wgpuQueueSubmit(g->queue,1,&cmd);
    int done=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256*16,(WGPUBufferMapCallbackInfo){.callback=map_cb_test,.userdata1=&done});wgpuDevicePoll(g->device,1,NULL);assert(done);
    const uint8_t *p=wgpuBufferGetConstMappedRange(read,0,256*16);assert(p);
    const uint8_t *field=p+4*256+4*4,*panel=p+4*256+12*4;
    assert(field[0]>240 && field[1]<5 && field[2]<5);
    if(panel_enabled)assert(panel[1]>240 && panel[0]<5 && panel[2]<5);
    else assert(panel[0]>=25 && panel[0]<=26 && panel[1]>=40 && panel[1]<=41);
    wgpuBufferUnmap(read);wgpuCommandBufferRelease(cmd);wgpuCommandEncoderRelease(e);wgpuBufferRelease(read);
}
int main(void) {
    WGPUInstance instance=wgpuCreateInstance(NULL);WGPUAdapter adapter=NULL;WGPUDevice dev=NULL;
    wgpuInstanceRequestAdapter(instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb_test,.userdata1=&adapter});assert(adapter);
    wgpuAdapterRequestDevice(adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb_test,.userdata1=&dev});assert(dev);
    SharedGpu shared={0};Gpu g={0};g.shared=&shared;g.device=dev;g.queue=wgpuDeviceGetQueue(dev);g.format=WGPUTextureFormat_RGBA8Unorm;g.width=16;g.height=16;assert(make_pipeline(&g));
    const uint8_t red[4]={255,0,0,255},green[4]={0,255,0,255};
    assert(surface_set_text(&g,red,1,1));assert(surface_set_panel_text(&g,green,1,1));
    surface_text_position(&g,0,0,8,8);surface_panel_position(&g,8,0,8,8);
    WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){16,16,1};td.dimension=WGPUTextureDimension_2D;td.format=g.format;td.mipLevelCount=td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
    WGPUTexture target=wgpuDeviceCreateTexture(dev,&td);WGPUTextureView view=wgpuTextureCreateView(target,NULL);assert(target&&view);
    render_and_check(&g,target,view,1);surface_panel_position(&g,0,0,0,0);render_and_check(&g,target,view,0);
    assert(surface_set_panel_text(&g,green,1,1));surface_panel_position(&g,8,0,8,8);render_and_check(&g,target,view,1);
    return 0;
}
