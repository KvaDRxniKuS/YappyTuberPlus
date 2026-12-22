/* Standalone SDL2 + wgpu-native surface probe. NOT the app or a renderer.
 * Requires the pinned wgpu-native 29.0.1.1 callback behavior. */
#include <SDL.h>
#include <SDL_syswm.h>
#include <webgpu.h>
#include <wgpu.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    WGPUInstance instance; WGPUSurface surface; WGPUAdapter adapter;
    WGPUDevice device; WGPUQueue queue; WGPUTextureFormat format;
    WGPUCompositeAlphaMode alpha; int width, height, configured;
} Gpu;
static void adapter_cb(WGPURequestAdapterStatus status,WGPUAdapter adapter,WGPUStringView msg,void *out,void *unused) {
    (void)unused; if (status==WGPURequestAdapterStatus_Success) *(WGPUAdapter*)out=adapter;
    else fprintf(stderr,"adapter: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
static void device_cb(WGPURequestDeviceStatus status,WGPUDevice device,WGPUStringView msg,void *out,void *unused) {
    (void)unused; if (status==WGPURequestDeviceStatus_Success) *(WGPUDevice*)out=device;
    else fprintf(stderr,"device: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
static void gpu_close(Gpu *g) {
    if(g->surface && g->configured) wgpuSurfaceUnconfigure(g->surface);
    if(g->queue) wgpuQueueRelease(g->queue);
    if(g->device) wgpuDeviceRelease(g->device);
    if(g->adapter) wgpuAdapterRelease(g->adapter);
    if(g->surface) wgpuSurfaceRelease(g->surface);
    if(g->instance) wgpuInstanceRelease(g->instance);
}
static WGPUSurface surface_for(SDL_Window *window,WGPUInstance instance) {
    SDL_SysWMinfo info; SDL_VERSION(&info.version);
    if (!SDL_GetWindowWMInfo(window,&info)) { fprintf(stderr,"SDL native window handle unavailable: %s\n",SDL_GetError()); return NULL; }
    WGPUSurfaceDescriptor desc=WGPU_SURFACE_DESCRIPTOR_INIT;
#if defined(SDL_VIDEO_DRIVER_WINDOWS)
    if (info.subsystem==SDL_SYSWM_WINDOWS) {
        WGPUSurfaceSourceWindowsHWND source=WGPU_SURFACE_SOURCE_WINDOWS_HWND_INIT;
        source.hinstance=info.info.win.hinstance;source.hwnd=info.info.win.window;desc.nextInChain=&source.chain;
        return wgpuInstanceCreateSurface(instance,&desc);
    }
#endif
#if defined(SDL_VIDEO_DRIVER_X11)
    if (info.subsystem==SDL_SYSWM_X11) {
        WGPUSurfaceSourceXlibWindow source=WGPU_SURFACE_SOURCE_XLIB_WINDOW_INIT;
        source.display=info.info.x11.display;source.window=info.info.x11.window;desc.nextInChain=&source.chain;
        return wgpuInstanceCreateSurface(instance,&desc);
    }
#endif
#if defined(SDL_VIDEO_DRIVER_WAYLAND)
    if (info.subsystem==SDL_SYSWM_WAYLAND) {
        WGPUSurfaceSourceWaylandSurface source=WGPU_SURFACE_SOURCE_WAYLAND_SURFACE_INIT;
        source.display=info.info.wl.display;source.surface=info.info.wl.surface;desc.nextInChain=&source.chain;
        return wgpuInstanceCreateSurface(instance,&desc);
    }
#endif
    (void)desc;(void)instance;fprintf(stderr,"unsupported SDL window backend\n");return NULL;
}
static int gpu_open(Gpu *g,SDL_Window *window) {
    if(wgpuGetVersion()!=0x1d000101u) {fprintf(stderr,"requires wgpu-native 29.0.1.1\n");return 0;}
    g->instance=wgpuCreateInstance(NULL);if(!g->instance)return 0;
    g->surface=surface_for(window,g->instance);if(!g->surface)return 0;
    /* This ABI's callbacks are synchronous. Do not use with another version. */
    WGPURequestAdapterOptions options=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;options.compatibleSurface=g->surface;
    wgpuInstanceRequestAdapter(g->instance,&options,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb,.userdata1=&g->adapter});
    if(!g->adapter)return 0;
    wgpuAdapterRequestDevice(g->adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g->device});
    if(!g->device)return 0;
    g->queue=wgpuDeviceGetQueue(g->device);if(!g->queue)return 0;
    WGPUSurfaceCapabilities caps=WGPU_SURFACE_CAPABILITIES_INIT;
    if(wgpuSurfaceGetCapabilities(g->surface,g->adapter,&caps)!=WGPUStatus_Success)return 0;
    if(!caps.formatCount || !caps.alphaModeCount) {wgpuSurfaceCapabilitiesFreeMembers(caps);return 0;}
    g->format=caps.formats[0];g->alpha=caps.alphaModes[0];wgpuSurfaceCapabilitiesFreeMembers(caps);
    return 1;
}
static void configure(Gpu *g,int w,int h) {
    WGPUSurfaceConfiguration config=WGPU_SURFACE_CONFIGURATION_INIT;
    config.device=g->device;config.format=g->format;config.width=(uint32_t)w;config.height=(uint32_t)h;
    config.presentMode=WGPUPresentMode_Fifo;config.alphaMode=g->alpha;
    wgpuSurfaceConfigure(g->surface,&config);g->width=w;g->height=h;g->configured=1;
}
/* Returns 1 on success, 0 for temporary retry on a later event, -1 on fatal error. */
static int draw(Gpu *g,SDL_Window *window) {
    int w,h;SDL_GetWindowSize(window,&w,&h);if(w<=0 || h<=0)return 0;
    if(w!=g->width || h!=g->height)configure(g,w,h);
    WGPUSurfaceTexture texture=WGPU_SURFACE_TEXTURE_INIT;wgpuSurfaceGetCurrentTexture(g->surface,&texture);
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_Timeout) {if(texture.texture)wgpuTextureRelease(texture.texture);return 0;}
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_Outdated) {if(texture.texture)wgpuTextureRelease(texture.texture);g->width=0;return 0;}
    if(texture.status!=WGPUSurfaceGetCurrentTextureStatus_SuccessOptimal && texture.status!=WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal) {
        fprintf(stderr,"surface acquire failed: %d\n",(int)texture.status);if(texture.texture)wgpuTextureRelease(texture.texture);return -1;
    }
    WGPUTextureView view=wgpuTextureCreateView(texture.texture,NULL);
    WGPUCommandEncoder encoder=wgpuDeviceCreateCommandEncoder(g->device,NULL);
    if(!view || !encoder) {if(view)wgpuTextureViewRelease(view);if(encoder)wgpuCommandEncoderRelease(encoder);wgpuTextureRelease(texture.texture);return -1;}
    WGPURenderPassColorAttachment attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    attachment.view=view;attachment.loadOp=WGPULoadOp_Clear;attachment.storeOp=WGPUStoreOp_Store;
    attachment.clearValue=(WGPUColor){0.10,0.16,0.25,1.0};
    WGPURenderPassDescriptor pass_desc=WGPU_RENDER_PASS_DESCRIPTOR_INIT;pass_desc.colorAttachmentCount=1;pass_desc.colorAttachments=&attachment;
    WGPURenderPassEncoder pass=wgpuCommandEncoderBeginRenderPass(encoder,&pass_desc);
    if(!pass) {wgpuCommandEncoderRelease(encoder);wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);return -1;}
    wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);
    WGPUCommandBuffer commands=wgpuCommandEncoderFinish(encoder,NULL);wgpuCommandEncoderRelease(encoder);
    if(!commands) {wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);return -1;}
    wgpuQueueSubmit(g->queue,1,&commands);wgpuCommandBufferRelease(commands);
    WGPUStatus result=wgpuSurfacePresent(g->surface);wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal)g->width=0;
    return result==WGPUStatus_Success?1:-1;
}
int main(void) {
    int result=1;SDL_Window *window=NULL;Gpu gpu={0};
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0) {fprintf(stderr,"SDL: %s\n",SDL_GetError());goto done;}
    window=SDL_CreateWindow("wgpu surface probe - not the app",SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED,800,600,SDL_WINDOW_RESIZABLE);
    if(!window) {fprintf(stderr,"window: %s\n",SDL_GetError());goto done;}
    if(!gpu_open(&gpu,window)) {fprintf(stderr,"wgpu surface initialization failed\n");goto done;}
    int dirty=1,running=1;
    while(running) {
        if(dirty) {int r=draw(&gpu,window);if(r<0)goto done;dirty=r==0;}
        SDL_Event e;if(SDL_WaitEventTimeout(&e,dirty?100:1000)) {
            if(e.type==SDL_QUIT || (e.type==SDL_WINDOWEVENT && e.window.event==SDL_WINDOWEVENT_CLOSE))running=0;
            else if(e.type==SDL_WINDOWEVENT && (e.window.event==SDL_WINDOWEVENT_SIZE_CHANGED || e.window.event==SDL_WINDOWEVENT_EXPOSED))dirty=1;
        }
    }
    result=0;
done:
    gpu_close(&gpu);if(window)SDL_DestroyWindow(window);SDL_Quit();return result;
}
