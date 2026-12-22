/* Standalone SDL2 + wgpu-native surface probe. NOT the app or a renderer.
 * Requires the pinned wgpu-native 29.0.1.1 callback behavior. */
#include <SDL.h>
#include <SDL_syswm.h>
#include <webgpu.h>
#include <wgpu.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct SharedGpu {
    WGPUInstance instance; WGPUAdapter adapter; WGPUDevice device; WGPUQueue queue;
    size_t refs;
} SharedGpu;
/* Single event thread only. Every live surface holds one reference. */
static SharedGpu *shared_gpu;
typedef struct {
    SharedGpu *shared;
    WGPUInstance instance; WGPUSurface surface; WGPUAdapter adapter;
    WGPUDevice device; WGPUQueue queue; WGPUTextureFormat format;
    WGPUCompositeAlphaMode alpha; int width, height, configured;
    WGPUShaderModule shader; WGPURenderPipeline pipeline; WGPUBuffer vertices; uint32_t vertex_capacity;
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
    if(g->vertices) wgpuBufferRelease(g->vertices);
    if(g->pipeline) wgpuRenderPipelineRelease(g->pipeline);
    if(g->shader) wgpuShaderModuleRelease(g->shader);
    if(g->surface) wgpuSurfaceRelease(g->surface);
    if(g->shared) {
        SharedGpu *s=g->shared;g->shared=NULL;
        if(--s->refs==0) {
            if(s->queue)wgpuQueueRelease(s->queue);
            if(s->device)wgpuDeviceRelease(s->device);
            if(s->adapter)wgpuAdapterRelease(s->adapter);
            if(s->instance)wgpuInstanceRelease(s->instance);
            shared_gpu=NULL;free(s);
        }
    } else {
        /* Headless test contexts may own these directly. */
        if(g->queue)wgpuQueueRelease(g->queue);
        if(g->device)wgpuDeviceRelease(g->device);
        if(g->adapter)wgpuAdapterRelease(g->adapter);
        if(g->instance)wgpuInstanceRelease(g->instance);
    }
    *g=(Gpu){0};
}
static int share_acquire(Gpu *g,int *first) {
    *first=shared_gpu==NULL;
    if(*first) {
        shared_gpu=calloc(1,sizeof(*shared_gpu));if(!shared_gpu)return 0;
        shared_gpu->refs=1;g->shared=shared_gpu;
        shared_gpu->instance=wgpuCreateInstance(NULL);if(!shared_gpu->instance)return 0;
    } else {
        if(shared_gpu->refs==SIZE_MAX)return 0;
        shared_gpu->refs++;g->shared=shared_gpu;
    }
    g->instance=shared_gpu->instance;g->adapter=shared_gpu->adapter;
    g->device=shared_gpu->device;g->queue=shared_gpu->queue;
    return 1;
}
static int share_device(Gpu *g,WGPUSurface surface) {
    WGPURequestAdapterOptions options=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;options.compatibleSurface=surface;
    /* Pinned wgpu-native invokes these callbacks synchronously. */
    wgpuInstanceRequestAdapter(g->instance,&options,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb,.userdata1=&g->shared->adapter});
    g->adapter=g->shared->adapter;if(!g->adapter)return 0;
    wgpuAdapterRequestDevice(g->adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g->shared->device});
    g->device=g->shared->device;if(!g->device)return 0;
    g->queue=g->shared->queue=wgpuDeviceGetQueue(g->device);return g->queue!=NULL;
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
static int make_pipeline(Gpu *g) {
    const char *code=
        "struct V { @builtin(position) p: vec4<f32>, @location(0) c: vec4<f32> };"
        "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) c:vec4<f32>)->V {"
        "var o:V; o.p=vec4<f32>(p,0.,1.); o.c=c; return o; }"
        "@fragment fn fs(i:V)->@location(0) vec4<f32> { return vec4<f32>(i.c.rgb*i.c.a,i.c.a); }";
    WGPUShaderSourceWGSL wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;wgsl.code=(WGPUStringView){code,WGPU_STRLEN};
    WGPUShaderModuleDescriptor sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;sd.nextInChain=&wgsl.chain;
    g->shader=wgpuDeviceCreateShaderModule(g->device,&sd);if(!g->shader)return 0;
    WGPUVertexAttribute attrs[2]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},
        {.format=WGPUVertexFormat_Float32x4,.offset=8,.shaderLocation=1}};
    WGPUVertexBufferLayout layout=WGPU_VERTEX_BUFFER_LAYOUT_INIT;layout.arrayStride=32;layout.stepMode=WGPUVertexStepMode_Vertex;layout.attributeCount=2;layout.attributes=attrs;
    WGPUBlendState blend=WGPU_BLEND_STATE_INIT;blend.color.operation=blend.alpha.operation=WGPUBlendOperation_Add;
    blend.color.srcFactor=blend.alpha.srcFactor=WGPUBlendFactor_One;blend.color.dstFactor=blend.alpha.dstFactor=WGPUBlendFactor_OneMinusSrcAlpha;
    WGPUColorTargetState target=WGPU_COLOR_TARGET_STATE_INIT;target.format=g->format;target.blend=&blend;target.writeMask=WGPUColorWriteMask_All;
    WGPUFragmentState fragment=WGPU_FRAGMENT_STATE_INIT;fragment.module=g->shader;fragment.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};fragment.targetCount=1;fragment.targets=&target;
    WGPURenderPipelineDescriptor pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;pd.vertex.module=g->shader;pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};
    pd.vertex.bufferCount=1;pd.vertex.buffers=&layout;pd.fragment=&fragment;pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;pd.multisample.count=1;pd.multisample.mask=0xffffffff;
    g->pipeline=wgpuDeviceCreateRenderPipeline(g->device,&pd);return g->pipeline!=NULL;
}
static int gpu_open(Gpu *g,SDL_Window *window) {
    if(wgpuGetVersion()!=0x1d000101u) {fprintf(stderr,"requires wgpu-native 29.0.1.1\n");return 0;}
    int first=0;if(!share_acquire(g,&first))return 0;
    g->surface=surface_for(window,g->instance);if(!g->surface)return 0;
    if(first && !share_device(g,g->surface))return 0;
    if(!g->adapter || !g->device || !g->queue)return 0;
    WGPUSurfaceCapabilities caps=WGPU_SURFACE_CAPABILITIES_INIT;
    if(wgpuSurfaceGetCapabilities(g->surface,g->adapter,&caps)!=WGPUStatus_Success) {
        fprintf(stderr,"surface incompatible with shared GPU adapter\n");wgpuSurfaceCapabilitiesFreeMembers(caps);return 0;
    }
    if(!caps.formatCount || !caps.alphaModeCount) {wgpuSurfaceCapabilitiesFreeMembers(caps);return 0;}
    g->format=caps.formats[0];g->alpha=caps.alphaModes[0];wgpuSurfaceCapabilitiesFreeMembers(caps);
    return make_pipeline(g);
}

static void configure(Gpu *g,int w,int h) {
    WGPUSurfaceConfiguration config=WGPU_SURFACE_CONFIGURATION_INIT;
    config.device=g->device;config.format=g->format;config.width=(uint32_t)w;config.height=(uint32_t)h;
    config.presentMode=WGPUPresentMode_Fifo;config.alphaMode=g->alpha;
    wgpuSurfaceConfigure(g->surface,&config);g->width=w;g->height=h;g->configured=1;
}
static int upload(Gpu *g,const float *vertices,uint32_t count) {
    if((count && !vertices) || count%3) return 0;
    if(count>g->vertex_capacity) {
        WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=(uint64_t)count*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
        WGPUBuffer next=wgpuDeviceCreateBuffer(g->device,&bd);if(!next)return 0;
        if(g->vertices)wgpuBufferRelease(g->vertices);
        g->vertices=next;g->vertex_capacity=count;
    }
    if(count)wgpuQueueWriteBuffer(g->queue,g->vertices,0,vertices,(size_t)count*32);
    return 1;
}
static int encode(Gpu *g,WGPUCommandEncoder encoder,WGPUTextureView view,uint32_t count) {
    WGPURenderPassColorAttachment attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    attachment.view=view;attachment.loadOp=WGPULoadOp_Clear;attachment.storeOp=WGPUStoreOp_Store;
    attachment.clearValue=(WGPUColor){0.10,0.16,0.25,1.0};
    WGPURenderPassDescriptor desc=WGPU_RENDER_PASS_DESCRIPTOR_INIT;desc.colorAttachmentCount=1;desc.colorAttachments=&attachment;
    WGPURenderPassEncoder pass=wgpuCommandEncoderBeginRenderPass(encoder,&desc);if(!pass)return 0;
    if(count) {wgpuRenderPassEncoderSetPipeline(pass,g->pipeline);wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->vertices,0,(uint64_t)count*32);
        wgpuRenderPassEncoderDraw(pass,count,1,0,0);}
    wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 1;
}
/* Returns 1 on success, 0 for temporary retry on a later event, -1 on fatal error. */
static int draw(Gpu *g,SDL_Window *window,const float *vertices,uint32_t count) {
    if((count && !vertices) || count%3) return -1;
    int w,h;SDL_GetWindowSize(window,&w,&h);if(w<=0 || h<=0)return 0;
    if(w!=g->width || h!=g->height)configure(g,w,h);
    if(!upload(g,vertices,count))return -1;
    WGPUSurfaceTexture texture=WGPU_SURFACE_TEXTURE_INIT;wgpuSurfaceGetCurrentTexture(g->surface,&texture);
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_Timeout) {if(texture.texture)wgpuTextureRelease(texture.texture);return 0;}
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_Outdated) {if(texture.texture)wgpuTextureRelease(texture.texture);g->width=0;return 0;}
    if(texture.status!=WGPUSurfaceGetCurrentTextureStatus_SuccessOptimal && texture.status!=WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal) {
        fprintf(stderr,"surface acquire failed: %d\n",(int)texture.status);if(texture.texture)wgpuTextureRelease(texture.texture);return -1;
    }
    WGPUTextureView view=wgpuTextureCreateView(texture.texture,NULL);
    WGPUCommandEncoder encoder=wgpuDeviceCreateCommandEncoder(g->device,NULL);
    if(!view || !encoder) {if(view)wgpuTextureViewRelease(view);if(encoder)wgpuCommandEncoderRelease(encoder);wgpuTextureRelease(texture.texture);return -1;}
    if(!encode(g,encoder,view,count)) {wgpuCommandEncoderRelease(encoder);wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);return -1;}
    WGPUCommandBuffer commands=wgpuCommandEncoderFinish(encoder,NULL);wgpuCommandEncoderRelease(encoder);
    if(!commands) {wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);return -1;}
    wgpuQueueSubmit(g->queue,1,&commands);wgpuCommandBufferRelease(commands);
    WGPUStatus result=wgpuSurfacePresent(g->surface);wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal)g->width=0;
    return result==WGPUStatus_Success?1:-1;
}
/* The SDL window must outlive this single-thread-owned context. */
void *surface_create(SDL_Window *window) {
    Gpu *g=calloc(1,sizeof(*g));if(!g)return NULL;
    if(!gpu_open(g,window)){gpu_close(g);free(g);return NULL;}return g;
}
int surface_draw(void *ctx,SDL_Window *window,const float *vertices,uint32_t count) {
    return ctx && window ? draw(ctx,window,vertices,count) : -1;
}
void surface_destroy(void *ctx) {Gpu *g=ctx;if(g){gpu_close(g);free(g);}}
#ifndef WGPU_SURFACE_LIBRARY
int main(void) {
    int result=1;SDL_Window *window=NULL;Gpu gpu={0};
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0) {fprintf(stderr,"SDL: %s\n",SDL_GetError());goto done;}
    window=SDL_CreateWindow("wgpu surface probe - not the app",SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED,800,600,SDL_WINDOW_RESIZABLE);
    if(!window) {fprintf(stderr,"window: %s\n",SDL_GetError());goto done;}
    if(!gpu_open(&gpu,window)) {fprintf(stderr,"wgpu surface initialization failed\n");goto done;}
    int dirty=1,running=1;
    while(running) {
        if(dirty) {int r=draw(&gpu,window,NULL,0);if(r<0)goto done;dirty=r==0;}
        SDL_Event e;if(SDL_WaitEventTimeout(&e,dirty?100:1000)) {
            if(e.type==SDL_QUIT || (e.type==SDL_WINDOWEVENT && e.window.event==SDL_WINDOWEVENT_CLOSE))running=0;
            else if(e.type==SDL_WINDOWEVENT && (e.window.event==SDL_WINDOWEVENT_SIZE_CHANGED || e.window.event==SDL_WINDOWEVENT_EXPOSED))dirty=1;
        }
    }
    result=0;
done:
    gpu_close(&gpu);if(window)SDL_DestroyWindow(window);SDL_Quit();return result;
}

#endif
