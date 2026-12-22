/* Test the exact surface pipeline against an offscreen texture, not a surface. */
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <stdatomic.h>
#include <stdbool.h>
#include <string.h>
#include <SDL_ttf.h>

typedef struct { atomic_int refs, done, ok; } MapState;
static void release_map(MapState *s) {if(atomic_fetch_sub(&s->refs,1)==1)free(s);}
static void mapped(WGPUMapAsyncStatus status,WGPUStringView message,void *out,void *unused) {
    (void)message;(void)unused;MapState *s=out;
    if(status==WGPUMapAsyncStatus_Success)atomic_store(&s->ok,1);
    atomic_store(&s->done,1);release_map(s);
}
int pipeline_smoke(const float *before,const float *after,uint32_t count,uint8_t *pixels,
                   const uint8_t *text,uint32_t tw,uint32_t th,int clip_w,int clip_h) {
    Gpu g={0},second={0},rejected={0};WGPUTexture tex=NULL;WGPUTextureView view=NULL;WGPUBuffer readback=NULL;
    WGPUCommandEncoder encoder=NULL;WGPUCommandBuffer command=NULL;int ok=0;
    if(wgpuGetVersion()!=0x1d000101u)return 0;
    int first=0;if(!share_acquire(&g,&first) || !first || !share_device(&g,NULL))goto done;
    g.format=WGPUTextureFormat_RGBA8Unorm;if(!make_pipeline(&g))goto done;
    if(!share_acquire(&second,&first) || first || second.device!=g.device || second.queue!=g.queue)goto done;
    second.format=g.format;if(!make_pipeline(&second))goto done;
    second.width=64;second.height=64;
    if(!surface_set_text(&second,text,tw,th))goto done;
    surface_text_position(&second,1,1,clip_w,clip_h);
    // Simulate a failed additional window initialization and ensure the existing two remain valid.
    if(!share_acquire(&rejected,&first) || first || shared_gpu->refs!=3)goto done;
    gpu_close(&rejected);if(!shared_gpu || shared_gpu->refs!=2)goto done;
    WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){64,64,1};td.dimension=WGPUTextureDimension_2D;
    td.format=g.format;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_RenderAttachment|WGPUTextureUsage_CopySrc;
    tex=wgpuDeviceCreateTexture(g.device,&td);if(!tex)goto done;view=wgpuTextureCreateView(tex,NULL);if(!view)goto done;
    WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=64*64*4;bd.usage=WGPUBufferUsage_CopyDst|WGPUBufferUsage_MapRead;
    readback=wgpuDeviceCreateBuffer(g.device,&bd);if(!readback)goto done;
    for(int frame=0;frame<2;frame++) {
        Gpu *current=frame?&second:&g;
        if(!upload(current,frame?after:before,count) || !upload_text_quad(current))goto done;
        encoder=wgpuDeviceCreateCommandEncoder(current->device,NULL);if(!encoder || !encode(current,encoder,view,count))goto done;
        WGPUTexelCopyTextureInfo src=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;src.texture=tex;src.aspect=WGPUTextureAspect_All;
        WGPUTexelCopyBufferInfo dst=WGPU_TEXEL_COPY_BUFFER_INFO_INIT;dst.buffer=readback;dst.layout.bytesPerRow=256;dst.layout.rowsPerImage=64;
        WGPUExtent3D extent={64,64,1};wgpuCommandEncoderCopyTextureToBuffer(encoder,&src,&dst,&extent);
        command=wgpuCommandEncoderFinish(encoder,NULL);if(!command)goto done;
        wgpuQueueSubmit(current->queue,1,&command);wgpuCommandBufferRelease(command);command=NULL;wgpuCommandEncoderRelease(encoder);encoder=NULL;
        MapState *state=calloc(1,sizeof(*state));if(!state)goto done;
        atomic_init(&state->refs,2);atomic_init(&state->done,0);atomic_init(&state->ok,0);
        wgpuBufferMapAsync(readback,WGPUMapMode_Read,0,64*64*4,(WGPUBufferMapCallbackInfo){.callback=mapped,.userdata1=state});
        wgpuDevicePoll(current->device,true,NULL);int success=atomic_load(&state->done)&&atomic_load(&state->ok);release_map(state);
        if(!success)goto done;
        const uint8_t *data=wgpuBufferGetConstMappedRange(readback,0,64*64*4);
        if(!data){wgpuBufferUnmap(readback);goto done;}
        memcpy(pixels+frame*64*64*4,data,64*64*4);wgpuBufferUnmap(readback);
        if(frame==0) {gpu_close(&g);if(!shared_gpu || shared_gpu->refs!=1)goto done;}
    }
    ok=1;
done:
    if(command)wgpuCommandBufferRelease(command);if(encoder)wgpuCommandEncoderRelease(encoder);
    if(readback)wgpuBufferRelease(readback);if(view)wgpuTextureViewRelease(view);if(tex)wgpuTextureRelease(tex);
    gpu_close(&rejected);gpu_close(&g);gpu_close(&second);
    if(shared_gpu)ok=0;
    return ok;
}

/* Raster through the same SDL_ttf + HarfBuzz path as the window host. */
uint8_t *pipeline_raster_text(const char *text,uint32_t *width,uint32_t *height) {
    uint8_t *copy=NULL;TTF_Font *f=NULL;SDL_Surface *image=NULL,*rgba=NULL;
    const char *path=SDL_getenv("NATIVE_UI_FONT");if(!path || SDL_Init(0)!=0)return NULL;
    if(TTF_Init()!=0){SDL_Quit();return NULL;}
    f=TTF_OpenFont(path,18);if(!f)goto done;
    image=TTF_RenderUTF8_Blended(f,text,(SDL_Color){245,245,245,255});if(!image)goto done;
    rgba=SDL_ConvertSurfaceFormat(image,SDL_PIXELFORMAT_RGBA32,0);
    if(!rgba || rgba->w<=0 || rgba->h<=0 || rgba->w>INT32_MAX/4 || rgba->pitch!=rgba->w*4)goto done;
    size_t size=(size_t)rgba->pitch*rgba->h;copy=malloc(size);if(!copy)goto done;
    memcpy(copy,rgba->pixels,size);*width=(uint32_t)rgba->w;*height=(uint32_t)rgba->h;
done:
    if(rgba)SDL_FreeSurface(rgba);if(image)SDL_FreeSurface(image);if(f)TTF_CloseFont(f);TTF_Quit();SDL_Quit();return copy;
}
void pipeline_free_text(uint8_t *data) {free(data);}
