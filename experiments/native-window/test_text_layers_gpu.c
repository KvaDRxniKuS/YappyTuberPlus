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
/* Verify the entire layer stack with overlapping content: base field and
 * panel text, opaque popup rectangle, then popup text. */
static void render_popup_check(Gpu *g,WGPUTexture target,WGPUTextureView view) {
    const uint8_t green[4]={0,255,0,255};assert(surface_set_popup_text(g,green,1,1));
    surface_text_position(g,0,0,16,16);surface_panel_position(g,0,0,16,16);surface_popup_position(g,8,0,8,16);
    float vertices[6*8]={0};const float xy[]={-1,-1,3,-1,-1,3};
    for(int i=0;i<3;i++){float *v=vertices+(3+i)*8;v[0]=xy[2*i];v[1]=xy[2*i+1];v[4]=1;v[5]=1;}
    assert(upload(g,vertices,6));g->ui_overlay_count=3;assert(upload_text_quad(g));
    WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=256*16;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;
    WGPUBuffer read=wgpuDeviceCreateBuffer(g->device,&bd);assert(read);WGPUCommandEncoder e=wgpuDeviceCreateCommandEncoder(g->device,NULL);assert(encode(g,e,view,6));
    WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=target;
    WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=read;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=16;
    WGPUExtent3D extent={16,16,1};wgpuCommandEncoderCopyTextureToBuffer(e,&src,&dst,&extent);WGPUCommandBuffer cmd=wgpuCommandEncoderFinish(e,NULL);wgpuQueueSubmit(g->queue,1,&cmd);
    int done=0;wgpuBufferMapAsync(read,WGPUMapMode_Read,0,256*16,(WGPUBufferMapCallbackInfo){.callback=map_cb_test,.userdata1=&done});wgpuDevicePoll(g->device,1,NULL);assert(done);
    const uint8_t *p=wgpuBufferGetConstMappedRange(read,0,256*16);assert(p);const uint8_t *bg=p+4*256+4*4,*popup=p+8*4;
    assert(bg[0]<5 && bg[1]<5 && bg[2]>240);assert(popup[0]<5 && popup[1]>240 && popup[2]<5);
    wgpuBufferUnmap(read);wgpuCommandBufferRelease(cmd);wgpuCommandEncoderRelease(e);wgpuBufferRelease(read);g->ui_overlay_count=0;
    surface_popup_position(g,0,0,0,0);assert(surface_set_popup_text(g,NULL,0,0));
}
int main(void) {
    WGPUInstance instance=wgpuCreateInstance(NULL);WGPUAdapter adapter=NULL;WGPUDevice dev=NULL;
    NativeBackend requested=native_backend_parse(SDL_getenv("NATIVE_WGPU_BACKEND"));assert(requested!=NATIVE_BACKEND_INVALID);
    WGPURequestAdapterOptions options=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;if(requested==NATIVE_BACKEND_DX12)options.backendType=WGPUBackendType_D3D12;
    wgpuInstanceRequestAdapter(instance,&options,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb_test,.userdata1=&adapter});assert(adapter);
    WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;int has_info=wgpuAdapterGetInfo(adapter,&info)==WGPUStatus_Success;
    assert(requested!=NATIVE_BACKEND_DX12||(has_info&&info.backendType==WGPUBackendType_D3D12));
    if(has_info){fprintf(stderr,"adapter backend=%d type=%d vendor=%04x device=%04x\n",(int)info.backendType,(int)info.adapterType,info.vendorID,info.deviceID);wgpuAdapterInfoFreeMembers(info);}
    wgpuAdapterRequestDevice(adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb_test,.userdata1=&dev});assert(dev);
    SharedGpu shared={0};Gpu g={0};g.shared=&shared;g.device=dev;g.queue=wgpuDeviceGetQueue(dev);g.format=WGPUTextureFormat_RGBA8Unorm;g.width=16;g.height=16;assert(make_pipeline(&g));
    const uint8_t red[4]={255,0,0,255},green[4]={0,255,0,255};
    assert(surface_set_text(&g,red,1,1));assert(surface_set_panel_text(&g,green,1,1));
    surface_text_position(&g,0,0,8,8);surface_panel_position(&g,8,0,8,8);
    WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){16,16,1};td.dimension=WGPUTextureDimension_2D;td.format=g.format;td.mipLevelCount=td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
    WGPUTexture target=wgpuDeviceCreateTexture(dev,&td);WGPUTextureView view=wgpuTextureCreateView(target,NULL);assert(target&&view);
    render_and_check(&g,target,view,1);surface_panel_position(&g,0,0,0,0);render_and_check(&g,target,view,0);
    assert(surface_set_panel_text(&g,green,1,1));surface_panel_position(&g,8,0,8,8);render_and_check(&g,target,view,1);
    render_popup_check(&g,target,view);
    fprintf(stderr,"GPU field, panel, popup background and popup text layers: OK\n");
    return 0;
}
