/* Test the exact surface pipeline against an offscreen texture, not a surface. */
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <stdatomic.h>
#include <stdbool.h>
#include <string.h>

typedef struct { atomic_int refs, done, ok; } MapState;
static void release_map(MapState *s) {if(atomic_fetch_sub(&s->refs,1)==1)free(s);}
static void mapped(WGPUMapAsyncStatus status,WGPUStringView message,void *out,void *unused) {
    (void)message;(void)unused;MapState *s=out;
    if(status==WGPUMapAsyncStatus_Success)atomic_store(&s->ok,1);
    atomic_store(&s->done,1);release_map(s);
}
int pipeline_smoke(const float *before,const float *after,uint32_t count,uint8_t *pixels) {
    Gpu g={0};WGPUTexture tex=NULL;WGPUTextureView view=NULL;WGPUBuffer readback=NULL;
    WGPUCommandEncoder encoder=NULL;WGPUCommandBuffer command=NULL;int ok=0;
    if(wgpuGetVersion()!=0x1d000101u)return 0;
    g.instance=wgpuCreateInstance(NULL);if(!g.instance)goto done;
    wgpuInstanceRequestAdapter(g.instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb,.userdata1=&g.adapter});if(!g.adapter)goto done;
    wgpuAdapterRequestDevice(g.adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g.device});if(!g.device)goto done;
    g.queue=wgpuDeviceGetQueue(g.device);g.format=WGPUTextureFormat_RGBA8Unorm;if(!g.queue || !make_pipeline(&g))goto done;
    WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){64,64,1};td.dimension=WGPUTextureDimension_2D;
    td.format=g.format;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
    tex=wgpuDeviceCreateTexture(g.device,&td);if(!tex)goto done;view=wgpuTextureCreateView(tex,NULL);if(!view)goto done;
    WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=64*64*4;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;
    readback=wgpuDeviceCreateBuffer(g.device,&bd);if(!readback)goto done;
    for(int frame=0;frame<2;frame++) {
        if(!upload(&g,frame?after:before,count))goto done;
        encoder=wgpuDeviceCreateCommandEncoder(g.device,NULL);if(!encoder || !encode(&g,encoder,view,count))goto done;
        WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=tex;src.aspect=WGPUTextureAspect_All;
        WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=readback;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=64;
        WGPUExtent3D extent={64,64,1};wgpuCommandEncoderCopyTextureToBuffer(encoder,&src,&dst,&extent);
        command=wgpuCommandEncoderFinish(encoder,NULL);if(!command)goto done;
        wgpuQueueSubmit(g.queue,1,&command);wgpuCommandBufferRelease(command);command=NULL;wgpuCommandEncoderRelease(encoder);encoder=NULL;
        MapState *state=calloc(1,sizeof(*state));if(!state)goto done;
        atomic_init(&state->refs,2);atomic_init(&state->done,0);atomic_init(&state->ok,0);
        wgpuBufferMapAsync(readback,WGPUMapMode_Read,0,64*64*4,(WGPUBufferMapCallbackInfo){.callback=mapped,.userdata1=state});
        wgpuDevicePoll(g.device,true,NULL);int success=atomic_load(&state->done)&&atomic_load(&state->ok);release_map(state);
        if(!success)goto done;
        const uint8_t *data=wgpuBufferGetConstMappedRange(readback,0,64*64*4);
        if(!data){wgpuBufferUnmap(readback);goto done;}
        memcpy(pixels+frame*64*64*4,data,64*64*4);wgpuBufferUnmap(readback);
    }
    ok=1;
done:
    if(command)wgpuCommandBufferRelease(command);if(encoder)wgpuCommandEncoderRelease(encoder);
    if(readback)wgpuBufferRelease(readback);if(view)wgpuTextureViewRelease(view);if(tex)wgpuTextureRelease(tex);
    gpu_close(&g);return ok;
}
