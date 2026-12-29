/* Standalone SDL2 + wgpu-native surface probe. NOT the app or a renderer.
 * Requires the pinned wgpu-native 29.0.1.1 callback behavior. */
#include <SDL.h>
#include <SDL_syswm.h>
#include <webgpu.h>
#include <wgpu.h>
#include <stdio.h>
#include <math.h>
#include <stdlib.h>
#include "scene_clip.h"
#ifndef NATIVE_PROBE_QUEUE_GATE
#include "native_backend.h"
#endif
#ifdef NATIVE_PROBE_QUEUE_GATE
#include "probe_queue_gate.h"
#endif
#ifdef NATIVE_GPU_FAULT_MONITOR
/* Diagnostic build only. No userdata outlives process-lifetime storage; the
 * sticky signal is never reset, including after intentional device teardown. */
#include "gpu_fault_signal.h"
static NativeGpuFaultSignal monitored_fault;
#endif

#define FIXTURE_VERTICES_PER_TEXTURE 486
#define STRINGIFY_INNER(x) #x
#define STRINGIFY(x) STRINGIFY_INNER(x)
enum { FIXTURE_TEXTURES=100, FIXTURE_SIDE=64 };
typedef struct {const uint8_t *rgba;uint32_t width,height;} ProjectImageInput;
typedef struct {WGPUTexture texture;WGPUTextureView view;uint32_t width,height;} ProjectImage;
typedef struct {uint32_t index;const uint8_t *rgba;uint32_t width,height;} ProjectMaskUpdate;
typedef struct {uint32_t first,count,image,mask;} ProjectDraw;
/* Experimental, event-thread-only staging input. Bytes and points are copied
 * during staging; draws/order retain the existing borrowed-lifetime contract. */
typedef struct {const ProjectMaskUpdate *masks;uint32_t mask_count;const float *points;const float *transform;} ProjectWindowInput;
typedef struct SharedGpu {
    WGPUInstance instance; WGPUAdapter adapter; WGPUDevice device; WGPUQueue queue;
    size_t refs;
    WGPUBackendType backend_type;WGPUAdapterType adapter_type;
    WGPUTexture fixture_texture;WGPUTextureView fixture_view;int fixture_ready;
    WGPUBuffer fixture_vertices;uint64_t fixture_revision;
    ProjectImage *project_images;uint32_t project_count;uint64_t project_revision;
    uint64_t project_mask_revision,project_order_revision;
    const uint32_t *project_order_source;uint32_t project_order_count;
#ifdef NATIVE_PROBE_QUEUE_GATE
    ProbeQueueGate queue_gate;
#endif
} SharedGpu;
/* Single event thread only. Every live surface holds one reference. */
static SharedGpu *shared_gpu;
#ifdef NATIVE_PROBE_QUEUE_GATE
/* Probe only; set before any GPU initialization, never changed while live. */
static int probe_isolate_devices,probe_use_dx12,probe_software_adapter;
static SDL_atomic_t probe_gpu_error;
/* These callbacks can run on a wgpu thread: no WebGPU or window API calls. */
static void probe_device_lost(WGPUDevice const *device,WGPUDeviceLostReason reason,WGPUStringView msg,void *a,void *b) {
    (void)a;(void)b;
    int len=msg.data?(int)(msg.length>8192?8192:msg.length):0;
    fprintf(stderr,"device lost reason=%d message=%.*s\n",(int)reason,len,msg.data?msg.data:"");
    if(reason!=WGPUDeviceLostReason_Destroyed && reason!=WGPUDeviceLostReason_CallbackCancelled &&
       (reason==WGPUDeviceLostReason_FailedCreation || (device && *device)))SDL_AtomicSet(&probe_gpu_error,1);
}
static void probe_uncaptured_error(WGPUDevice const *device,WGPUErrorType type,WGPUStringView msg,void *a,void *b) {
    (void)device;(void)a;(void)b;
    int len=msg.data?(int)(msg.length>8192?8192:msg.length):0;
    fprintf(stderr,"device error type=%d message=%.*s\n",(int)type,len,msg.data?msg.data:"");
    SDL_AtomicSet(&probe_gpu_error,1);
}
#endif
typedef struct {
    SharedGpu *shared;
    WGPUInstance instance; WGPUSurface surface; WGPUAdapter adapter;
    WGPUDevice device; WGPUQueue queue; WGPUTextureFormat format;
    WGPUCompositeAlphaMode alpha; int width, height, configured;
    WGPUShaderModule shader; WGPURenderPipeline pipeline; WGPUBuffer vertices; uint32_t vertex_capacity;
    WGPUShaderModule text_shader;WGPURenderPipeline text_pipeline;WGPUSampler text_sampler;
    WGPUBindGroupLayout text_layout;WGPUBindGroup text_group;WGPUTexture text_texture;WGPUTextureView text_view;
    WGPUBuffer text_vertices;uint32_t text_width,text_height;int clip_x,clip_y,clip_w,clip_h;
    WGPUBindGroup panel_group;WGPUTexture panel_texture;WGPUTextureView panel_view;WGPUBuffer panel_vertices;
    uint32_t panel_width,panel_height;int panel_x,panel_y,panel_w,panel_h,panel_inset;
    WGPUBindGroup popup_group;WGPUTexture popup_texture;WGPUTextureView popup_view;WGPUBuffer popup_vertices;
    uint32_t popup_width,popup_height;int popup_x,popup_y,popup_w,popup_h;
    int scene_clip_enabled,scene_x,scene_y,scene_w,scene_h;uint32_t scene_first,scene_overlay_count,ui_overlay_count;
    int fixture_ready,fixture_enabled,fixture_has_frame;
    WGPUBuffer fixture_transform;
    WGPUShaderModule fixture_shader;WGPURenderPipeline fixture_pipeline;
    WGPUBindGroupLayout fixture_layout;WGPUBindGroup fixture_group;
    WGPUShaderModule project_shader;WGPURenderPipeline project_pipeline;WGPUBindGroupLayout project_layout;
    WGPUBindGroup *project_groups;uint32_t project_group_count;uint64_t project_revision;
    ProjectImage *project_window_images;uint32_t project_window_image_count;
    WGPUBuffer project_transform;WGPUBindGroupLayout project_transform_layout;WGPUBindGroup project_transform_group;
    WGPUBuffer project_vertices;uint32_t project_vertex_capacity;uint64_t project_frame_revision;
    uint32_t project_frame_count;int project_has_frame;
    const ProjectDraw *project_draws;const uint32_t *project_order;uint32_t project_draw_count;int project_enabled;
    double acquire_wall_ms,present_wall_ms;
#ifdef NATIVE_PROBE_QUEUE_GATE
    double gate_wait_wall_ms,configure_wall_ms;
    int probe_first_draw_started;
#endif
} Gpu;
static void adapter_cb(WGPURequestAdapterStatus status,WGPUAdapter adapter,WGPUStringView msg,void *out,void *unused) {
    (void)unused; if (status==WGPURequestAdapterStatus_Success) *(WGPUAdapter*)out=adapter;
    else fprintf(stderr,"adapter: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
static void device_cb(WGPURequestDeviceStatus status,WGPUDevice device,WGPUStringView msg,void *out,void *unused) {
    (void)unused; if (status==WGPURequestDeviceStatus_Success) *(WGPUDevice*)out=device;
    else fprintf(stderr,"device: %.*s\n",(int)msg.length,msg.data?msg.data:"");
}
static void clear_fixture(Gpu *g) {
    if(g->fixture_group)wgpuBindGroupRelease(g->fixture_group);
    if(g->fixture_transform)wgpuBufferRelease(g->fixture_transform);
    g->fixture_transform=NULL;
    if(g->fixture_layout)wgpuBindGroupLayoutRelease(g->fixture_layout);
    if(g->fixture_pipeline)wgpuRenderPipelineRelease(g->fixture_pipeline);
    if(g->fixture_shader)wgpuShaderModuleRelease(g->fixture_shader);
    g->fixture_group=NULL;g->fixture_layout=NULL;g->fixture_pipeline=NULL;g->fixture_shader=NULL;
    g->fixture_ready=0;g->fixture_enabled=0;g->fixture_has_frame=0;
}
/* Separate array layers preserve independent images without atlas seams. */
static void clear_shared_fixture(SharedGpu *s) {
    if(s->fixture_vertices)wgpuBufferRelease(s->fixture_vertices);
    s->fixture_vertices=NULL;s->fixture_revision=0;
    if(s->fixture_view)wgpuTextureViewRelease(s->fixture_view);
    if(s->fixture_texture)wgpuTextureRelease(s->fixture_texture);
    s->fixture_view=NULL;s->fixture_texture=NULL;s->fixture_ready=0;
}
static void release_project_images(ProjectImage *images,uint32_t count) {
    if(!images)return;
    for(uint32_t i=0;i<count;i++){if(images[i].view)wgpuTextureViewRelease(images[i].view);if(images[i].texture)wgpuTextureRelease(images[i].texture);}
    free(images);
}
static void clear_project_groups(Gpu *g) {
    if(g->project_groups){for(uint32_t i=0;i<g->project_group_count;i++)if(g->project_groups[i])wgpuBindGroupRelease(g->project_groups[i]);free(g->project_groups);}
    g->project_groups=NULL;g->project_group_count=0;g->project_revision=0;
    release_project_images(g->project_window_images,g->project_window_image_count);
    g->project_window_images=NULL;g->project_window_image_count=0;
}
static void gpu_close(Gpu *g) {
    if(g->surface && g->configured) wgpuSurfaceUnconfigure(g->surface);
    clear_fixture(g);clear_project_groups(g);
    if(g->project_vertices)wgpuBufferRelease(g->project_vertices);
    if(g->project_transform_group)wgpuBindGroupRelease(g->project_transform_group);
    if(g->project_transform_layout)wgpuBindGroupLayoutRelease(g->project_transform_layout);
    if(g->project_transform)wgpuBufferRelease(g->project_transform);
    if(g->project_layout)wgpuBindGroupLayoutRelease(g->project_layout);
    if(g->project_pipeline)wgpuRenderPipelineRelease(g->project_pipeline);
    if(g->project_shader)wgpuShaderModuleRelease(g->project_shader);
    if(g->popup_vertices)wgpuBufferRelease(g->popup_vertices);
    if(g->popup_group)wgpuBindGroupRelease(g->popup_group);
    if(g->popup_view)wgpuTextureViewRelease(g->popup_view);
    if(g->popup_texture)wgpuTextureRelease(g->popup_texture);
    if(g->panel_vertices)wgpuBufferRelease(g->panel_vertices);
    if(g->panel_group)wgpuBindGroupRelease(g->panel_group);
    if(g->panel_view)wgpuTextureViewRelease(g->panel_view);
    if(g->panel_texture)wgpuTextureRelease(g->panel_texture);
    if(g->text_vertices)wgpuBufferRelease(g->text_vertices);
    if(g->text_group)wgpuBindGroupRelease(g->text_group);
    if(g->text_view)wgpuTextureViewRelease(g->text_view);
    if(g->text_texture)wgpuTextureRelease(g->text_texture);
    if(g->text_layout)wgpuBindGroupLayoutRelease(g->text_layout);
    if(g->text_sampler)wgpuSamplerRelease(g->text_sampler);
    if(g->text_pipeline)wgpuRenderPipelineRelease(g->text_pipeline);
    if(g->text_shader)wgpuShaderModuleRelease(g->text_shader);
    if(g->vertices) wgpuBufferRelease(g->vertices);
    if(g->pipeline) wgpuRenderPipelineRelease(g->pipeline);
    if(g->shader) wgpuShaderModuleRelease(g->shader);
    if(g->surface) wgpuSurfaceRelease(g->surface);
    if(g->shared) {
        SharedGpu *s=g->shared;g->shared=NULL;
        if(--s->refs==0) {
            clear_shared_fixture(s);
            release_project_images(s->project_images,s->project_count);
            if(s->queue)wgpuQueueRelease(s->queue);
            if(s->device)wgpuDeviceRelease(s->device);
            if(s->adapter)wgpuAdapterRelease(s->adapter);
            if(s->instance)wgpuInstanceRelease(s->instance);
#ifdef NATIVE_PROBE_QUEUE_GATE
            probe_gate_destroy(&s->queue_gate);
#endif
            if(shared_gpu==s)shared_gpu=NULL;
            free(s);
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
    int isolated=0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    isolated=probe_isolate_devices;
#endif
    *first=isolated || shared_gpu==NULL;
    SharedGpu *s=isolated?NULL:shared_gpu;
    if(*first) {
        s=calloc(1,sizeof(*s));if(!s)return 0;
        if(!isolated)shared_gpu=s;
        s->refs=1;g->shared=s;
#ifdef NATIVE_PROBE_QUEUE_GATE
        if(!probe_gate_init(&s->queue_gate))return 0;
#endif
        s->instance=wgpuCreateInstance(NULL);if(!s->instance)return 0;
    } else {
        if(s->refs==SIZE_MAX)return 0;
        s->refs++;g->shared=s;
    }
    g->instance=s->instance;g->adapter=s->adapter;
    g->device=s->device;g->queue=s->queue;
    return 1;
}
static int share_device(Gpu *g,WGPUSurface surface) {
    WGPURequestAdapterOptions options=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;options.compatibleSurface=surface;
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(probe_use_dx12)options.backendType=WGPUBackendType_D3D12;
#else
    NativeBackend requested=native_backend_parse(SDL_getenv("NATIVE_WGPU_BACKEND"));
    if(requested==NATIVE_BACKEND_INVALID) {fprintf(stderr,"invalid NATIVE_WGPU_BACKEND (use auto or dx12)\n");return 0;}
    if(requested==NATIVE_BACKEND_DX12)options.backendType=WGPUBackendType_D3D12;
#endif
    /* Pinned wgpu-native invokes these callbacks synchronously. */
    wgpuInstanceRequestAdapter(g->instance,&options,(WGPURequestAdapterCallbackInfo){.callback=adapter_cb,.userdata1=&g->shared->adapter});
    g->adapter=g->shared->adapter;if(!g->adapter)return 0;
    WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;
    int has_info=wgpuAdapterGetInfo(g->adapter,&info)==WGPUStatus_Success;
    if(has_info) {
        fprintf(stderr,"adapter backend=%d type=%d vendor=%04x device=%04x\n",(int)info.backendType,(int)info.adapterType,info.vendorID,info.deviceID);
        g->shared->backend_type=info.backendType;g->shared->adapter_type=info.adapterType;
#ifdef NATIVE_PROBE_QUEUE_GATE
        if(info.adapterType==WGPUAdapterType_CPU)probe_software_adapter=1;
#endif
    } else fprintf(stderr,"adapter information unavailable\n");
#ifdef NATIVE_PROBE_QUEUE_GATE
    int backend_ok=has_info && (!probe_use_dx12 || info.backendType==WGPUBackendType_D3D12);
#else
    int backend_ok=requested!=NATIVE_BACKEND_DX12 || (has_info && info.backendType==WGPUBackendType_D3D12);
#endif
    if(has_info)wgpuAdapterInfoFreeMembers(info);
    if(!backend_ok){fprintf(stderr,"requested backend could not be verified\n");return 0;}
#ifdef NATIVE_PROBE_QUEUE_GATE
    WGPUDeviceDescriptor descriptor=WGPU_DEVICE_DESCRIPTOR_INIT;
    descriptor.deviceLostCallbackInfo.mode=WGPUCallbackMode_AllowSpontaneous;
    descriptor.deviceLostCallbackInfo.callback=probe_device_lost;
    descriptor.uncapturedErrorCallbackInfo.callback=probe_uncaptured_error;
    wgpuAdapterRequestDevice(g->adapter,&descriptor,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g->shared->device});
#elif defined(NATIVE_GPU_FAULT_MONITOR)
    WGPUDeviceDescriptor descriptor=WGPU_DEVICE_DESCRIPTOR_INIT;
    descriptor.deviceLostCallbackInfo.mode=WGPUCallbackMode_AllowSpontaneous;
    descriptor.deviceLostCallbackInfo.callback=native_gpu_fault_device_lost;descriptor.deviceLostCallbackInfo.userdata1=&monitored_fault;
    descriptor.uncapturedErrorCallbackInfo.callback=native_gpu_fault_uncaptured;descriptor.uncapturedErrorCallbackInfo.userdata1=&monitored_fault;
    wgpuAdapterRequestDevice(g->adapter,&descriptor,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g->shared->device});
#else
    wgpuAdapterRequestDevice(g->adapter,NULL,(WGPURequestDeviceCallbackInfo){.callback=device_cb,.userdata1=&g->shared->device});
#endif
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
    g->pipeline=wgpuDeviceCreateRenderPipeline(g->device,&pd);if(!g->pipeline)return 0;
    const char *text_code=
      "struct V { @builtin(position) p:vec4<f32>, @location(0) uv:vec2<f32> };"
      "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var smp:sampler;"
      "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) uv:vec2<f32>)->V {var o:V;o.p=vec4<f32>(p,0.,1.);o.uv=uv;return o;}"
      "@fragment fn fs(i:V)->@location(0) vec4<f32> {let c=textureSample(image,smp,i.uv);return vec4<f32>(c.rgb*c.a,c.a);}";
    wgsl.code=(WGPUStringView){text_code,WGPU_STRLEN};g->text_shader=wgpuDeviceCreateShaderModule(g->device,&sd);if(!g->text_shader)return 0;
    WGPUVertexAttribute text_attrs[2]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},
      {.format=WGPUVertexFormat_Float32x2,.offset=24,.shaderLocation=1}};
    layout.attributes=text_attrs;pd.vertex.module=g->text_shader;fragment.module=g->text_shader;
    g->text_pipeline=wgpuDeviceCreateRenderPipeline(g->device,&pd);if(!g->text_pipeline)return 0;
    g->text_layout=wgpuRenderPipelineGetBindGroupLayout(g->text_pipeline,0);if(!g->text_layout)return 0;
    WGPUSamplerDescriptor sampler=WGPU_SAMPLER_DESCRIPTOR_INIT;sampler.addressModeU=WGPUAddressMode_ClampToEdge;sampler.addressModeV=WGPUAddressMode_ClampToEdge;
    sampler.magFilter=WGPUFilterMode_Linear;sampler.minFilter=WGPUFilterMode_Linear;
    g->text_sampler=wgpuDeviceCreateSampler(g->device,&sampler);if(!g->text_sampler)return 0;
    WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=6*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
    g->text_vertices=wgpuDeviceCreateBuffer(g->device,&bd);
    g->panel_vertices=wgpuDeviceCreateBuffer(g->device,&bd);
    g->popup_vertices=wgpuDeviceCreateBuffer(g->device,&bd);return g->text_vertices!=NULL && g->panel_vertices!=NULL && g->popup_vertices!=NULL;
}
static int gpu_open(Gpu *g,SDL_Window *window) {
    if(wgpuGetVersion()!=0x1d000101u) {fprintf(stderr,"requires wgpu-native 29.0.1.1\n");return 0;}
#ifdef NATIVE_PROBE_QUEUE_GATE
    fprintf(stderr,"gpu %p: instance\n",(void*)g);
#endif
    int first=0;if(!share_acquire(g,&first))return 0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    fprintf(stderr,"gpu %p: surface\n",(void*)g);
#endif
    g->surface=surface_for(window,g->instance);if(!g->surface)return 0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    fprintf(stderr,"gpu %p: adapter/device\n",(void*)g);
#endif
    if(first && !share_device(g,g->surface))return 0;
    if(!g->adapter || !g->device || !g->queue)return 0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    fprintf(stderr,"gpu %p: surface capabilities\n",(void*)g);
#endif
    WGPUSurfaceCapabilities caps=WGPU_SURFACE_CAPABILITIES_INIT;
    if(wgpuSurfaceGetCapabilities(g->surface,g->adapter,&caps)!=WGPUStatus_Success) {
        fprintf(stderr,"surface incompatible with shared GPU adapter\n");wgpuSurfaceCapabilitiesFreeMembers(caps);return 0;
    }
    if(!caps.formatCount || !caps.alphaModeCount) {wgpuSurfaceCapabilitiesFreeMembers(caps);return 0;}
    g->format=caps.formats[0];g->alpha=caps.alphaModes[0];wgpuSurfaceCapabilitiesFreeMembers(caps);
#ifdef NATIVE_PROBE_QUEUE_GATE
    fprintf(stderr,"gpu %p: pipeline\n",(void*)g);
#endif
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
static void clear_text(Gpu *g) {
    if(g->text_group)wgpuBindGroupRelease(g->text_group);
    if(g->text_view)wgpuTextureViewRelease(g->text_view);
    if(g->text_texture)wgpuTextureRelease(g->text_texture);
    g->text_group=NULL;g->text_view=NULL;g->text_texture=NULL;g->text_width=0;g->text_height=0;
}
static void clear_panel_text(Gpu *g) {
    if(g->panel_group)wgpuBindGroupRelease(g->panel_group);
    if(g->panel_view)wgpuTextureViewRelease(g->panel_view);
    if(g->panel_texture)wgpuTextureRelease(g->panel_texture);
    g->panel_group=NULL;g->panel_view=NULL;g->panel_texture=NULL;g->panel_width=0;g->panel_height=0;
}
static void clear_popup_text(Gpu *g) {
    if(g->popup_group)wgpuBindGroupRelease(g->popup_group);
    if(g->popup_view)wgpuTextureViewRelease(g->popup_view);
    if(g->popup_texture)wgpuTextureRelease(g->popup_texture);
    g->popup_group=NULL;g->popup_view=NULL;g->popup_texture=NULL;g->popup_width=0;g->popup_height=0;
}
static int set_text_layer(Gpu *g,const uint8_t *rgba,uint32_t width,uint32_t height,int panel) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    if(!g)return 0;
    if(!width || !height){if(panel==2)clear_popup_text(g);else if(panel==1)clear_panel_text(g);else clear_text(g);return 1;}
    if(!rgba || width>UINT32_MAX/4)return 0;
    WGPULimits limits=WGPU_LIMITS_INIT;
    if(wgpuDeviceGetLimits(g->device,&limits)!=WGPUStatus_Success || width>limits.maxTextureDimension2D || height>limits.maxTextureDimension2D)return 0;
    if((uint64_t)width*height*4>SIZE_MAX)return 0;
    WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){width,height,1};td.dimension=WGPUTextureDimension_2D;
    td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
    WGPUTexture tex=wgpuDeviceCreateTexture(g->device,&td);if(!tex)return 0;
    WGPUTextureView view=wgpuTextureCreateView(tex,NULL);if(!view){wgpuTextureRelease(tex);return 0;}
    WGPUBindGroupEntry entries[2]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};
    entries[0].binding=0;entries[0].textureView=view;entries[1].binding=1;entries[1].sampler=g->text_sampler;
    WGPUBindGroupDescriptor bd=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bd.layout=g->text_layout;bd.entryCount=2;bd.entries=entries;
    WGPUBindGroup group=wgpuDeviceCreateBindGroup(g->device,&bd);
    if(!group){wgpuTextureViewRelease(view);wgpuTextureRelease(tex);return 0;}
    WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=tex;dst.aspect=WGPUTextureAspect_All;
    WGPUTexelCopyBufferLayout copy=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;copy.bytesPerRow=width*4;copy.rowsPerImage=height;
    wgpuQueueWriteTexture(g->queue,&dst,rgba,(size_t)width*height*4,&copy,&td.size);
    if(panel==2){clear_popup_text(g);g->popup_texture=tex;g->popup_view=view;g->popup_group=group;g->popup_width=width;g->popup_height=height;}
    else if(panel==1){clear_panel_text(g);g->panel_texture=tex;g->panel_view=view;g->panel_group=group;g->panel_width=width;g->panel_height=height;}
    else {clear_text(g);g->text_texture=tex;g->text_view=view;g->text_group=group;g->text_width=width;g->text_height=height;}
    return 1;
}
int surface_set_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height) {return set_text_layer(ctx,rgba,width,height,0);}
int surface_set_panel_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height) {return set_text_layer(ctx,rgba,width,height,1);}
int surface_set_popup_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height) {return set_text_layer(ctx,rgba,width,height,2);}
void surface_popup_position(void *ctx,int x,int y,int w,int h) {Gpu *g=ctx;if(g){g->popup_x=x;g->popup_y=y;g->popup_w=w;g->popup_h=h;}}
/* The built-in benchmark has exactly these 100 64x64 original PNGs. This is
 * not a limit on project textures. No atlas or user asset rewriting is used. */
/* This pipeline batches only the fixed, equal-size built-in fixture, not
 * arbitrary user projects. Every triangle in one layer uses the same image. */
static int create_fixture_pipeline(Gpu *g) {
    const char *code=
      "struct V { @builtin(position) p:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) @interpolate(flat) layer:u32 };"
      "@group(0) @binding(0) var image:texture_2d_array<f32>; @group(0) @binding(1) var smp:sampler;"
      "@group(0) @binding(2) var<uniform> transform:vec4<f32>;"
      "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) uv:vec2<f32>, @builtin(vertex_index) i:u32)->V {"
      "var o:V;o.p=vec4<f32>(p*transform.xy+transform.zw,0.,1.);o.uv=uv;o.layer=i/" STRINGIFY(FIXTURE_VERTICES_PER_TEXTURE) "u;return o;}"
      "@fragment fn fs(i:V)->@location(0) vec4<f32> {let c=textureSample(image,smp,i.uv,i32(i.layer));return vec4<f32>(c.rgb*c.a,c.a);}";
    WGPUShaderSourceWGSL wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;wgsl.code=(WGPUStringView){code,WGPU_STRLEN};
    WGPUShaderModuleDescriptor sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;sd.nextInChain=&wgsl.chain;
    g->fixture_shader=wgpuDeviceCreateShaderModule(g->device,&sd);if(!g->fixture_shader)return 0;
    WGPUVertexAttribute attrs[2]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},
      {.format=WGPUVertexFormat_Float32x2,.offset=24,.shaderLocation=1}};
    WGPUVertexBufferLayout layout=WGPU_VERTEX_BUFFER_LAYOUT_INIT;layout.arrayStride=32;layout.stepMode=WGPUVertexStepMode_Vertex;layout.attributeCount=2;layout.attributes=attrs;
    WGPUBlendState blend=WGPU_BLEND_STATE_INIT;blend.color.operation=blend.alpha.operation=WGPUBlendOperation_Add;
    blend.color.srcFactor=blend.alpha.srcFactor=WGPUBlendFactor_One;blend.color.dstFactor=blend.alpha.dstFactor=WGPUBlendFactor_OneMinusSrcAlpha;
    WGPUColorTargetState target=WGPU_COLOR_TARGET_STATE_INIT;target.format=g->format;target.blend=&blend;target.writeMask=WGPUColorWriteMask_All;
    WGPUFragmentState fragment=WGPU_FRAGMENT_STATE_INIT;fragment.module=g->fixture_shader;fragment.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};fragment.targetCount=1;fragment.targets=&target;
    WGPURenderPipelineDescriptor pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;pd.vertex.module=g->fixture_shader;pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};
    pd.vertex.bufferCount=1;pd.vertex.buffers=&layout;pd.fragment=&fragment;pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;pd.multisample.count=1;pd.multisample.mask=0xffffffff;
    g->fixture_pipeline=wgpuDeviceCreateRenderPipeline(g->device,&pd);if(!g->fixture_pipeline)return 0;
    g->fixture_layout=wgpuRenderPipelineGetBindGroupLayout(g->fixture_pipeline,0);return g->fixture_layout!=NULL;
}
int surface_fixture_textures(void *ctx,const uint8_t *rgba,size_t len,int enabled) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g)return 0;
    g->fixture_has_frame=0;
    if(!enabled){g->fixture_enabled=0;return 1;}
    const size_t image_bytes=(size_t)FIXTURE_SIDE*FIXTURE_SIDE*4;
    if(!g->shared || !rgba || len!=image_bytes*FIXTURE_TEXTURES)return 0;
    SharedGpu *s=g->shared;
    if(!s->fixture_ready) {
        WGPULimits limits=WGPU_LIMITS_INIT;
        if(wgpuDeviceGetLimits(g->device,&limits)!=WGPUStatus_Success || limits.maxTextureDimension2D<FIXTURE_SIDE || limits.maxTextureArrayLayers<FIXTURE_TEXTURES)return 0;
        WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){FIXTURE_SIDE,FIXTURE_SIDE,FIXTURE_TEXTURES};
        td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;
        td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
        s->fixture_texture=wgpuDeviceCreateTexture(g->device,&td);if(!s->fixture_texture)goto fail_shared;
        WGPUTextureViewDescriptor vd=WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;vd.dimension=WGPUTextureViewDimension_2DArray;vd.arrayLayerCount=FIXTURE_TEXTURES;vd.mipLevelCount=1;
        s->fixture_view=wgpuTextureCreateView(s->fixture_texture,&vd);if(!s->fixture_view)goto fail_shared;
        WGPUTexelCopyBufferLayout copy=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;copy.bytesPerRow=FIXTURE_SIDE*4;copy.rowsPerImage=FIXTURE_SIDE;
        WGPUExtent3D extent={FIXTURE_SIDE,FIXTURE_SIDE,1};
        for(uint32_t i=0;i<FIXTURE_TEXTURES;i++) {
            WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=s->fixture_texture;dst.aspect=WGPUTextureAspect_All;dst.origin.z=i;
            wgpuQueueWriteTexture(g->queue,&dst,rgba+(size_t)i*image_bytes,image_bytes,&copy,&extent);
        }
        s->fixture_ready=1;
    }
    if(!g->fixture_ready) {
        if(!create_fixture_pipeline(g))goto fail_window;
        WGPUBufferDescriptor ub=WGPU_BUFFER_DESCRIPTOR_INIT;ub.size=16;ub.usage=WGPUBufferUsage_Uniform|WGPUBufferUsage_CopyDst;
        g->fixture_transform=wgpuDeviceCreateBuffer(g->device,&ub);if(!g->fixture_transform)goto fail_window;
        WGPUBindGroupEntry entries[3]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};
        entries[0].binding=0;entries[0].textureView=s->fixture_view;entries[1].binding=1;entries[1].sampler=g->text_sampler;
        entries[2].binding=2;entries[2].buffer=g->fixture_transform;entries[2].size=16;
        WGPUBindGroupDescriptor bd=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bd.layout=g->fixture_layout;bd.entryCount=3;bd.entries=entries;
        g->fixture_group=wgpuDeviceCreateBindGroup(g->device,&bd);if(!g->fixture_group)goto fail_window;
        g->fixture_ready=1;
    }
    g->fixture_enabled=1;return 1;
fail_window:
    clear_fixture(g);return 0;
fail_shared:
    clear_shared_fixture(s);return 0;
}
/* The event thread submits each draw before the next frame upload. Queue writes
 * therefore cannot change geometry used by previously submitted windows. */
int surface_fixture_frame(void *ctx,const float *points,uint32_t count,uint64_t revision,const float *transform) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g || !g->shared || !g->fixture_ready || !points || !transform || !revision || count!=FIXTURE_TEXTURES*FIXTURE_VERTICES_PER_TEXTURE)return 0;
    SharedGpu *s=g->shared;
    if(!s->fixture_vertices) {
        WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=(uint64_t)count*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
        s->fixture_vertices=wgpuDeviceCreateBuffer(g->device,&bd);if(!s->fixture_vertices)return 0;
    }
    if(s->fixture_revision!=revision) {wgpuQueueWriteBuffer(g->queue,s->fixture_vertices,0,points,(size_t)count*32);s->fixture_revision=revision;}
    wgpuQueueWriteBuffer(g->queue,g->fixture_transform,0,transform,16);g->fixture_has_frame=1;return 1;
}
static int create_project_pipeline(Gpu *g) {
    const char *code=
      "struct V { @builtin(position) p:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) alpha:f32, @location(2) mask_uv:vec2<f32>, @location(3) @interpolate(flat) mode:f32 };"
      "@group(0) @binding(0) var image:texture_2d<f32>; @group(0) @binding(1) var smp:sampler; @group(0) @binding(2) var mask:texture_2d<f32>;"
      "@group(1) @binding(0) var<uniform> t:vec4<f32>;"
      "@vertex fn vs(@location(0) p:vec2<f32>, @location(1) color:vec4<f32>, @location(2) uv:vec2<f32>)->V {var o:V;o.p=vec4<f32>(p*t.xy+t.zw,0.,1.);o.uv=uv;o.alpha=color.a;o.mask_uv=color.rg;o.mode=color.b;return o;}"
      "@fragment fn fs(i:V)->@location(0) vec4<f32> {let sz=vec2<f32>(textureDimensions(image));let coverage=clamp(i.uv*sz+vec2<f32>(0.5),vec2<f32>(0.),vec2<f32>(1.))*clamp((vec2<f32>(1.)-i.uv)*sz+vec2<f32>(0.5),vec2<f32>(0.),vec2<f32>(1.));let c=textureSample(image,smp,clamp(i.uv,vec2<f32>(0.),vec2<f32>(1.)));let m0=textureSample(mask,smp,clamp(i.mask_uv,vec2<f32>(0.),vec2<f32>(1.))).a;let inside=all(i.mask_uv>=vec2<f32>(0.)) && all(i.mask_uv<vec2<f32>(1.));var m=select(0.,m0,inside);let base=c.a*i.alpha*coverage.x*coverage.y;var a=base;if(i.mode>=2.){var strength=i.mode-2.;if(i.mode>=4.){strength=i.mode-4.;m=1.-m;}strength=clamp(strength,0.,1.);let plain=base*(1.-strength);let masked=base*strength*m;a=plain+masked*(1.-plain);}else{if(i.mode>0.5){m=1.-m;}if(i.mode< -0.5){m=1.;}a=base*m;}return vec4<f32>(c.rgb*a,a);}";
    WGPUShaderSourceWGSL wgsl=WGPU_SHADER_SOURCE_WGSL_INIT;wgsl.code=(WGPUStringView){code,WGPU_STRLEN};
    WGPUShaderModuleDescriptor sd=WGPU_SHADER_MODULE_DESCRIPTOR_INIT;sd.nextInChain=&wgsl.chain;
    g->project_shader=wgpuDeviceCreateShaderModule(g->device,&sd);if(!g->project_shader)return 0;
    WGPUVertexAttribute attrs[3]={{.format=WGPUVertexFormat_Float32x2,.offset=0,.shaderLocation=0},{.format=WGPUVertexFormat_Float32x4,.offset=8,.shaderLocation=1},{.format=WGPUVertexFormat_Float32x2,.offset=24,.shaderLocation=2}};
    WGPUVertexBufferLayout layout=WGPU_VERTEX_BUFFER_LAYOUT_INIT;layout.arrayStride=32;layout.stepMode=WGPUVertexStepMode_Vertex;layout.attributeCount=3;layout.attributes=attrs;
    WGPUBlendState blend=WGPU_BLEND_STATE_INIT;blend.color.operation=blend.alpha.operation=WGPUBlendOperation_Add;blend.color.srcFactor=blend.alpha.srcFactor=WGPUBlendFactor_One;blend.color.dstFactor=blend.alpha.dstFactor=WGPUBlendFactor_OneMinusSrcAlpha;
    WGPUColorTargetState target=WGPU_COLOR_TARGET_STATE_INIT;target.format=g->format;target.blend=&blend;target.writeMask=WGPUColorWriteMask_All;
    WGPUFragmentState fs=WGPU_FRAGMENT_STATE_INIT;fs.module=g->project_shader;fs.entryPoint=(WGPUStringView){"fs",WGPU_STRLEN};fs.targetCount=1;fs.targets=&target;
    WGPURenderPipelineDescriptor pd=WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;pd.vertex.module=g->project_shader;pd.vertex.entryPoint=(WGPUStringView){"vs",WGPU_STRLEN};pd.vertex.bufferCount=1;pd.vertex.buffers=&layout;pd.fragment=&fs;pd.primitive.topology=WGPUPrimitiveTopology_TriangleList;pd.multisample.count=1;pd.multisample.mask=0xffffffff;
    g->project_pipeline=wgpuDeviceCreateRenderPipeline(g->device,&pd);if(!g->project_pipeline)return 0;
    g->project_layout=wgpuRenderPipelineGetBindGroupLayout(g->project_pipeline,0);
    g->project_transform_layout=wgpuRenderPipelineGetBindGroupLayout(g->project_pipeline,1);
    WGPUBufferDescriptor ub=WGPU_BUFFER_DESCRIPTOR_INIT;ub.size=16;ub.usage=WGPUBufferUsage_Uniform|WGPUBufferUsage_CopyDst;
    g->project_transform=wgpuDeviceCreateBuffer(g->device,&ub);
    if(!g->project_layout||!g->project_transform_layout||!g->project_transform)return 0;
    WGPUBindGroupEntry ue=WGPU_BIND_GROUP_ENTRY_INIT;ue.binding=0;ue.buffer=g->project_transform;ue.size=16;
    WGPUBindGroupDescriptor ud=WGPU_BIND_GROUP_DESCRIPTOR_INIT;ud.layout=g->project_transform_layout;ud.entryCount=1;ud.entries=&ue;
    g->project_transform_group=wgpuDeviceCreateBindGroup(g->device,&ud);return g->project_transform_group!=NULL;
}
/* Initialize only the window-local project pipeline, without publishing a
 * scene or touching existing project textures/draw pointers. */
int surface_prepare_project(void *ctx){
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g||!g->shared||!g->device||!g->queue||!g->text_sampler)return 0;
    if(g->project_layout)return g->project_transform&&g->project_transform_layout&&g->project_transform_group&&g->project_pipeline&&g->project_shader;
    if(create_project_pipeline(g))return 1;
    if(g->project_transform_group)wgpuBindGroupRelease(g->project_transform_group);
    if(g->project_transform_layout)wgpuBindGroupLayoutRelease(g->project_transform_layout);
    if(g->project_transform)wgpuBufferRelease(g->project_transform);
    if(g->project_layout)wgpuBindGroupLayoutRelease(g->project_layout);
    if(g->project_pipeline)wgpuRenderPipelineRelease(g->project_pipeline);
    if(g->project_shader)wgpuShaderModuleRelease(g->project_shader);
    g->project_transform_group=NULL;g->project_transform_layout=NULL;g->project_transform=NULL;g->project_layout=NULL;g->project_pipeline=NULL;g->project_shader=NULL;return 0;
}
#ifdef PROJECT_TEST_FAILURES
/* Test-only deterministic synchronous failure injection. Never enabled in app. */
static int project_test_fail_stage;
#endif
/* Forget all caller-owned pointers. Host invokes this on every surface after
 * cancelling its pending candidate. GPU-owned textures/buffers remain cached;
 * they contain copies and do not borrow caller memory. */
void surface_forget_project(void *ctx){
    Gpu *g=ctx;if(!g)return;
    g->project_enabled=0;g->project_has_frame=0;g->project_draws=NULL;g->project_order=NULL;g->project_draw_count=0;g->project_frame_count=0;
    if(g->shared){g->shared->project_order_source=NULL;g->shared->project_order_count=0;g->shared->project_order_revision=0;}
}
int surface_project(void *ctx,const ProjectImageInput *images,uint32_t count,uint64_t revision,const ProjectDraw *draws,uint32_t draw_count) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g)return 0;
    if(!revision){g->project_enabled=0;g->project_has_frame=0;g->project_draws=NULL;g->project_order=NULL;g->project_draw_count=0;return 1;}
    if(!g->shared || (count&&!images) || (draw_count&&!draws))return 0;
    SharedGpu *s=g->shared;
    /* Validate indices before allocating or altering a currently displayed scene. */
    for(uint32_t i=0;i<draw_count;i++)if(draws[i].image>=count || draws[i].mask>=count || draws[i].first%3 || draws[i].count%3)return 0;
    int replace_images=s->project_revision!=revision;
    int replace_groups=g->project_revision!=revision || replace_images;
    if(!replace_images && s->project_count!=count)return 0;
    if(!replace_groups && g->project_group_count!=draw_count)return 0;
    ProjectImage *next=NULL;WGPUBindGroup *groups=NULL;
    if(replace_images) {
        WGPULimits limits=WGPU_LIMITS_INIT;if(wgpuDeviceGetLimits(g->device,&limits)!=WGPUStatus_Success)return 0;
        next=count?calloc(count,sizeof(*next)):NULL;if(count&&!next)return 0;
        for(uint32_t i=0;i<count;i++) {
            uint32_t w=images[i].width,h=images[i].height;
            if(!images[i].rgba||!w||!h||w>limits.maxTextureDimension2D||h>limits.maxTextureDimension2D||w>UINT32_MAX/4||(size_t)h>SIZE_MAX/(w*4))goto fail;
            WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){w,h,1};td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
            next[i].width=w;next[i].height=h;
            next[i].texture=wgpuDeviceCreateTexture(g->device,&td);if(!next[i].texture)goto fail;
            next[i].view=wgpuTextureCreateView(next[i].texture,NULL);if(!next[i].view)goto fail;
            WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=next[i].texture;dst.aspect=WGPUTextureAspect_All;
            WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=w*4;layout.rowsPerImage=h;WGPUExtent3D extent={w,h,1};
            wgpuQueueWriteTexture(g->queue,&dst,images[i].rgba,(size_t)w*h*4,&layout,&extent);
        }
    }
#ifdef PROJECT_TEST_FAILURES
    if(project_test_fail_stage==1)goto fail;
#endif
    if(replace_groups) {
        if(!surface_prepare_project(g))goto fail;
        groups=draw_count?calloc(draw_count,sizeof(*groups)):NULL;if(draw_count&&!groups)goto fail;
        ProjectImage *candidate=replace_images?next:s->project_images;
        for(uint32_t i=0;i<draw_count;i++) {
            WGPUBindGroupEntry entries[3]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=candidate[draws[i].image].view;entries[1].binding=1;entries[1].sampler=g->text_sampler;entries[2].binding=2;entries[2].textureView=candidate[draws[i].mask].view;
            WGPUBindGroupDescriptor bd=WGPU_BIND_GROUP_DESCRIPTOR_INIT;bd.layout=g->project_layout;bd.entryCount=3;bd.entries=entries;
            groups[i]=wgpuDeviceCreateBindGroup(g->device,&bd);if(!groups[i])goto fail;
#ifdef PROJECT_TEST_FAILURES
            if(project_test_fail_stage==2)goto fail;
#endif
        }
    }
    /* Publish only once synchronous preparation has completed. Other windows
       still need their own bind groups; this is not an all-window transaction. */
    if(replace_images){release_project_images(s->project_images,s->project_count);s->project_images=next;next=NULL;s->project_count=count;s->project_revision=revision;s->project_mask_revision=0;s->project_order_revision=0;s->project_order_source=NULL;s->project_order_count=0;}
    if(replace_groups){clear_project_groups(g);g->project_groups=groups;groups=NULL;g->project_group_count=draw_count;g->project_revision=revision;g->project_frame_revision=0;}
    const float identity[4]={1.f,1.f,0.f,0.f};wgpuQueueWriteBuffer(g->queue,g->project_transform,0,identity,sizeof(identity));
    g->project_draws=draws;g->project_order=NULL;g->project_draw_count=draw_count;g->project_has_frame=0;g->project_enabled=1;return 1;
fail:
    if(groups){for(uint32_t i=0;i<draw_count;i++)if(groups[i])wgpuBindGroupRelease(groups[i]);free(groups);}
    release_project_images(next,count);return 0;
}
/* Canvas-space geometry is shared by all windows of a device. Queue ordering
 * preserves earlier submissions while later frames update the same buffer. */
int surface_project_frame(void *ctx,const float *points,uint32_t count,uint64_t revision,const float *transform) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g||!g->shared||!g->project_enabled||!points||!count||!revision||!transform||count%3)return 0;
    for(int i=0;i<4;i++)if(!isfinite(transform[i]))return 0;
    for(uint32_t i=0;i<g->project_draw_count;i++){const ProjectDraw *d=&g->project_draws[i];if(d->first>count||d->count>count-d->first)return 0;}
    /* Geometry is window-local: later screen-space mask UVs can differ by
     * viewport. Equal revision numbers across windows must not skip uploads. */
    if(!g->project_vertices||g->project_vertex_capacity<count){
        WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=(uint64_t)count*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
        WGPUBuffer next=wgpuDeviceCreateBuffer(g->device,&bd);if(!next)return 0;
        if(g->project_vertices)wgpuBufferRelease(g->project_vertices);
        g->project_vertices=next;g->project_vertex_capacity=count;g->project_frame_revision=0;
    }
    if(g->project_frame_revision!=revision){wgpuQueueWriteBuffer(g->queue,g->project_vertices,0,points,(size_t)count*32);g->project_frame_revision=revision;}
    wgpuQueueWriteBuffer(g->queue,g->project_transform,0,transform,16);g->project_frame_count=count;g->project_has_frame=1;return 1;
}
/* order borrows a complete permutation until the next draw on this window. */
int surface_project_order(void *ctx,const uint32_t *order,uint32_t count,uint64_t revision) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g||!g->shared||!g->project_enabled||!revision||count!=g->project_draw_count||(count&&!order))return 0;
    SharedGpu *s=g->shared;
    if(s->project_order_revision!=revision||s->project_order_source!=order||s->project_order_count!=count){
        uint8_t *seen=count?calloc((size_t)count,1):NULL;if(count&&!seen)return 0;
        for(uint32_t i=0;i<count;i++){if(order[i]>=count||seen[order[i]]){free(seen);return 0;}seen[order[i]]=1;}
        free(seen);s->project_order_revision=revision;s->project_order_source=order;s->project_order_count=count;
    }
    g->project_order=order;return 1;
}
/* Validate the complete update before writing any texture. As with all queue
 * writes, asynchronous device loss must still be handled by the caller. */
int surface_project_masks(void *ctx,const ProjectMaskUpdate *updates,uint32_t count,uint64_t revision) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    Gpu *g=ctx;if(!g||!g->shared||!g->project_enabled||g->project_window_images||!revision||(count&&!updates))return 0;
    SharedGpu *s=g->shared;if(s->project_mask_revision==revision)return 1;
    for(uint32_t i=0;i<count;i++){
        const ProjectMaskUpdate *u=&updates[i];if(u->index>=s->project_count||!u->rgba)return 0;
        const ProjectImage *image=&s->project_images[u->index];if(!image->texture||u->width!=image->width||u->height!=image->height)return 0;
        if(i && updates[i-1].index>=u->index)return 0; /* sorted unique indexes */
    }
    for(uint32_t i=0;i<count;i++){
        const ProjectMaskUpdate *u=&updates[i];WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=s->project_images[u->index].texture;dst.aspect=WGPUTextureAspect_All;
        WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=u->width*4;layout.rowsPerImage=u->height;WGPUExtent3D extent={u->width,u->height,1};
        wgpuQueueWriteTexture(g->queue,&dst,u->rgba,(size_t)u->width*u->height*4,&layout,&extent);
    }
    s->project_mask_revision=revision;return 1;
}
#include "project_gpu_stage.h"
#ifndef NATIVE_PROBE_QUEUE_GATE
/* Experimental staged-publication path only. Process-lifetime callback state
 * remains valid if an unexpected asynchronous callback arrives after failure.
 * Normal drawing is unchanged; scopes do not fence GPU work or device loss. */
#include "gpu_scope_barrier.h"
static NativeScopeBarrier stage_barrier;
#endif
/* Host adapter. The host owns window and borrowed array lifetimes; staging
 * must be aborted before any participating surface is destroyed. */
static void *surface_stage_project_impl(void *const *contexts,uint32_t n,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision,const ProjectWindowInput *inputs) {
    if(!contexts||!n||n>64)STAGE_REJECT();Gpu *surfaces[64];for(uint32_t i=0;i<n;i++)surfaces[i]=(Gpu*)contexts[i];
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)STAGE_REJECT();
#endif
#ifndef NATIVE_PROBE_QUEUE_GATE
    Gpu *first=surfaces[0];if(!first||!first->device||!first->instance)STAGE_REJECT();
    if(!native_scope_begin(&stage_barrier,first->device))STAGE_REJECT();
    StagedProjectGpu *candidate=stage_project_gpu_impl(surfaces,n,images,image_count,draws,order,draw_count,points,point_count,revision,frame_revision,inputs);
    /* Pinned wgpu-native 29 invokes pop callbacks synchronously. Never pump
     * events or wait inside the host's non-reentrant staging transaction; if
     * callbacks are unexpectedly deferred, poison and fail closed instead. */
    NativeScopeOutcome outcome=native_scope_finish(&stage_barrier,first->instance,first->device,0);
    if(outcome!=NATIVE_SCOPE_CLEAN){discard_staged_project(candidate);STAGE_REJECT();}
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY){discard_staged_project(candidate);STAGE_REJECT();}
#endif
    return candidate;
#else
    return stage_project_gpu_impl(surfaces,n,images,image_count,draws,order,draw_count,points,point_count,revision,frame_revision,inputs);
#endif
}
void *surface_stage_project(void *const *contexts,uint32_t n,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    return surface_stage_project_impl(contexts,n,images,image_count,draws,order,draw_count,points,point_count,revision,frame_revision,NULL);
}
/* Experimental only: callers own lifetime invalidation and CPU cache commit.
 * Per-window masks and vertices are copied; all surfaces must participate. */
void *surface_stage_project_windows(void *const *contexts,uint32_t n,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const ProjectWindowInput *inputs,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    if(!inputs||!n)return NULL;
    return surface_stage_project_impl(contexts,n,images,image_count,draws,order,draw_count,inputs[0].points,point_count,revision,frame_revision,inputs);
}
int surface_commit_staged_project(void *candidate){
#ifdef NATIVE_GPU_FAULT_MONITOR
    /* A fault can race after this observation. This is not rollback or a fence. */
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
    return commit_staged_project((StagedProjectGpu*)candidate);
}
void surface_abort_staged_project(void *candidate){discard_staged_project((StagedProjectGpu*)candidate);}
#if defined(NATIVE_GPU_FAULT_MONITOR) && defined(NATIVE_GPU_FAULT_INJECTION)
/* Diagnostic-only: deliberately trigger one unscoped validation callback on
 * the disposable test device. Never compiled into the application binary. */
int surface_test_inject_validation(void *ctx){
    Gpu *g=ctx;if(!g||!g->device||native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return 0;
    WGPUBufferDescriptor bad=WGPU_BUFFER_DESCRIPTOR_INIT;bad.size=4;bad.usage=0;
    WGPUBuffer invalid=wgpuDeviceCreateBuffer(g->device,&bad);if(invalid)wgpuBufferRelease(invalid);
    return native_gpu_fault_read(&monitored_fault)==NATIVE_GPU_UNCAPTURED_ERROR;
}
#endif
void surface_text_position(void *ctx,int x,int y,int w,int h) {
    Gpu *g=ctx;if(g){g->clip_x=x;g->clip_y=y;g->clip_w=w;g->clip_h=h;}
}
void surface_panel_position(void *ctx,int x,int y,int w,int h) {
    Gpu *g=ctx;if(g){g->panel_x=x;g->panel_y=y;g->panel_w=w;g->panel_h=h;g->panel_inset=4;}
}
void surface_panel_span_position(void *ctx,int x,int y,int w,int h) {
    Gpu *g=ctx;if(g){g->panel_x=x;g->panel_y=y;g->panel_w=w;g->panel_h=h;g->panel_inset=0;}
}
/* Separate textures and vertex buffers allow the field and list to coexist. */
static void upload_text_layer(Gpu *g,WGPUBindGroup group,WGPUBuffer buffer,uint32_t width,uint32_t height,int cx,int cy,int cw,int ch,int inset) {
    if(!group || !buffer || g->width<=0 || g->height<=0 || cw<=0 || ch<=0)return;
    float x=(float)cx+(float)inset,y=(float)cy+(float)inset;
    float l=x/g->width*2.f-1.f,r=(x+width)/g->width*2.f-1.f;
    float t=1.f-y/g->height*2.f,b=1.f-(y+height)/g->height*2.f;
    float v[6][8]={{l,t,0,0,0,0,0,0},{r,t,0,0,0,0,1,0},{r,b,0,0,0,0,1,1},
                    {l,t,0,0,0,0,0,0},{r,b,0,0,0,0,1,1},{l,b,0,0,0,0,0,1}};
    wgpuQueueWriteBuffer(g->queue,buffer,0,v,sizeof(v));
}
static int upload_text_quad(Gpu *g) {
    upload_text_layer(g,g->text_group,g->text_vertices,g->text_width,g->text_height,g->clip_x,g->clip_y,g->clip_w,g->clip_h,4);
    upload_text_layer(g,g->panel_group,g->panel_vertices,g->panel_width,g->panel_height,g->panel_x,g->panel_y,g->panel_w,g->panel_h,g->panel_inset);
    upload_text_layer(g,g->popup_group,g->popup_vertices,g->popup_width,g->popup_height,g->popup_x,g->popup_y,g->popup_w,g->popup_h,0);return 1;
}
static void encode_text_layer(Gpu *g,WGPURenderPassEncoder pass,WGPUBindGroup group,WGPUBuffer vertices,int cx,int cy,int cw,int ch) {
    if(!group || !vertices || cw<=0 || ch<=0 || g->width<=0 || g->height<=0)return;
    SceneClip clip;if(!scene_clip_rect(cx,cy,cw,ch,g->width,g->height,&clip))return;
    wgpuRenderPassEncoderSetScissorRect(pass,clip.x,clip.y,clip.w,clip.h);
    wgpuRenderPassEncoderSetPipeline(pass,g->text_pipeline);
    wgpuRenderPassEncoderSetBindGroup(pass,0,group,0,NULL);
    wgpuRenderPassEncoderSetVertexBuffer(pass,0,vertices,0,6*32);
    wgpuRenderPassEncoderDraw(pass,6,1,0,0);
}
static int encode(Gpu *g,WGPUCommandEncoder encoder,WGPUTextureView view,uint32_t count) {
    WGPURenderPassColorAttachment attachment=WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    attachment.view=view;attachment.loadOp=WGPULoadOp_Clear;attachment.storeOp=WGPUStoreOp_Store;
    attachment.clearValue=(WGPUColor){0.10,0.16,0.25,1.0};
    WGPURenderPassDescriptor desc=WGPU_RENDER_PASS_DESCRIPTOR_INIT;desc.colorAttachmentCount=1;desc.colorAttachments=&attachment;
    WGPURenderPassEncoder pass=wgpuCommandEncoderBeginRenderPass(encoder,&desc);if(!pass)return 0;
    uint32_t ui_start=0;
    if(count) {
        wgpuRenderPassEncoderSetPipeline(pass,g->pipeline);wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->vertices,0,(uint64_t)count*32);
        uint32_t scene_end;
        if(!scene_ui_vertex_ranges(count,g->scene_clip_enabled?g->scene_first:0,g->scene_clip_enabled?g->scene_overlay_count:0,g->ui_overlay_count,&scene_end,&ui_start)) {wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 0;}
        if(!g->scene_clip_enabled) {if(ui_start)wgpuRenderPassEncoderDraw(pass,ui_start,1,0,0);}
        else {
            uint32_t first=g->scene_first;
            if(first)wgpuRenderPassEncoderDraw(pass,first,1,0,0);
            SceneClip clip;
            if((first<scene_end || g->scene_overlay_count || (g->fixture_enabled && g->fixture_has_frame) || (g->project_enabled && g->project_has_frame)) && scene_clip_rect(g->scene_x,g->scene_y,g->scene_w,g->scene_h,g->width,g->height,&clip)) {
                wgpuRenderPassEncoderSetScissorRect(pass,clip.x,clip.y,clip.w,clip.h);
                if(g->fixture_enabled) {
                    if(!g->fixture_ready || !g->fixture_has_frame || first!=scene_end || !g->shared->fixture_vertices) {wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 0;}
                    wgpuRenderPassEncoderSetPipeline(pass,g->fixture_pipeline);
                    wgpuRenderPassEncoderSetBindGroup(pass,0,g->fixture_group,0,NULL);
                    wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->shared->fixture_vertices,0,(uint64_t)FIXTURE_TEXTURES*FIXTURE_VERTICES_PER_TEXTURE*32);
                    wgpuRenderPassEncoderDraw(pass,FIXTURE_TEXTURES*FIXTURE_VERTICES_PER_TEXTURE,1,0,0);
                } else if(g->project_enabled) {
                    wgpuRenderPassEncoderSetPipeline(pass,g->project_pipeline);
                    wgpuRenderPassEncoderSetBindGroup(pass,1,g->project_transform_group,0,NULL);
                    if(g->project_has_frame){if(first!=scene_end||!g->project_vertices){wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 0;}wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->project_vertices,0,(uint64_t)g->project_frame_count*32);}
                    uint32_t available=g->project_has_frame?g->project_frame_count:scene_end-first;
                    for(uint32_t i=0;i<g->project_draw_count;i++) {
                        uint32_t j=g->project_order?g->project_order[i]:i;
                        if(j>=g->project_draw_count){wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 0;}
                        const ProjectDraw *d=&g->project_draws[j];
                        if(j>=g->project_group_count || d->first>available || d->count>available-d->first || d->first%3 || d->count%3){wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 0;}
                        wgpuRenderPassEncoderSetBindGroup(pass,0,g->project_groups[j],0,NULL);
                        wgpuRenderPassEncoderDraw(pass,d->count,1,(g->project_has_frame?0:first)+d->first,0);
                    }
                } else wgpuRenderPassEncoderDraw(pass,scene_end-first,1,first,0);
                if(g->scene_overlay_count) {
                    wgpuRenderPassEncoderSetPipeline(pass,g->pipeline);
                    wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->vertices,0,(uint64_t)count*32);
                    wgpuRenderPassEncoderDraw(pass,g->scene_overlay_count,1,scene_end,0);
                }
            }
        }
    }
    // Base text must precede the opaque popup background; otherwise old list
    // labels show through it. Popup text is an independent layer above both.
    encode_text_layer(g,pass,g->text_group,g->text_vertices,g->clip_x,g->clip_y,g->clip_w,g->clip_h);
    encode_text_layer(g,pass,g->panel_group,g->panel_vertices,g->panel_x,g->panel_y,g->panel_w,g->panel_h);
    if(count && g->ui_overlay_count) {
        wgpuRenderPassEncoderSetScissorRect(pass,0,0,(uint32_t)g->width,(uint32_t)g->height);
        wgpuRenderPassEncoderSetPipeline(pass,g->pipeline);
        wgpuRenderPassEncoderSetVertexBuffer(pass,0,g->vertices,0,(uint64_t)count*32);
        wgpuRenderPassEncoderDraw(pass,g->ui_overlay_count,1,ui_start,0);
    }
    encode_text_layer(g,pass,g->popup_group,g->popup_vertices,g->popup_x,g->popup_y,g->popup_w,g->popup_h);
    wgpuRenderPassEncoderEnd(pass);wgpuRenderPassEncoderRelease(pass);return 1;
}
#ifdef NATIVE_PROBE_QUEUE_GATE
static int timed_probe_gate_enter(Gpu *g) {
    Uint64 frequency=SDL_GetPerformanceFrequency(),before=SDL_GetPerformanceCounter();
    int ok=probe_gate_enter(&g->shared->queue_gate);
    Uint64 after=SDL_GetPerformanceCounter();
    if(frequency && after>=before && g->gate_wait_wall_ms>=0)
        g->gate_wait_wall_ms+=(double)(after-before)*1000.0/(double)frequency;
    return ok;
}
#endif
/* Returns 1 on success, 0 for temporary retry on a later event, -1 on fatal error. */
static int draw_size(Gpu *g,int w,int h,const float *vertices,uint32_t count) {
    if((count && !vertices) || count%3) return -1;
    if(w<=0 || h<=0)return 0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    int trace_start=!g->probe_first_draw_started;
    g->probe_first_draw_started=1;
    if(trace_start)fprintf(stderr,"first draw %p: configure %dx%d\n",(void*)g,w,h);
#endif
    if(w!=g->width || h!=g->height) {
#ifdef NATIVE_PROBE_QUEUE_GATE
        if(!timed_probe_gate_enter(g))return -1;
#endif
#ifdef NATIVE_PROBE_QUEUE_GATE
        Uint64 cfg_frequency=SDL_GetPerformanceFrequency(),cfg_start=SDL_GetPerformanceCounter();
#endif
        configure(g,w,h);
#ifdef NATIVE_PROBE_QUEUE_GATE
        Uint64 cfg_end=SDL_GetPerformanceCounter();
        if(cfg_frequency && cfg_end>=cfg_start)g->configure_wall_ms=(double)(cfg_end-cfg_start)*1000.0/(double)cfg_frequency;
        probe_gate_leave(&g->shared->queue_gate);
#endif
    }
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(!timed_probe_gate_enter(g))return -1;
#endif
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(trace_start)fprintf(stderr,"first draw %p: upload\n",(void*)g);
#endif
    int uploaded=upload(g,vertices,count) && upload_text_quad(g);
#ifdef NATIVE_PROBE_QUEUE_GATE
    probe_gate_leave(&g->shared->queue_gate);
#endif
    if(!uploaded)return -1;
    WGPUSurfaceTexture texture=WGPU_SURFACE_TEXTURE_INIT;
    Uint64 frequency=SDL_GetPerformanceFrequency(),before=SDL_GetPerformanceCounter();
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(trace_start)fprintf(stderr,"first draw %p: acquire\n",(void*)g);
#endif
    wgpuSurfaceGetCurrentTexture(g->surface,&texture);
    Uint64 after=SDL_GetPerformanceCounter();
    if(frequency && after>=before)g->acquire_wall_ms=(double)(after-before)*1000.0/(double)frequency;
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
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(!timed_probe_gate_enter(g)) {wgpuCommandBufferRelease(commands);wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);return -1;}
#endif
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(trace_start)fprintf(stderr,"first draw %p: submit\n",(void*)g);
#endif
    wgpuQueueSubmit(g->queue,1,&commands);wgpuCommandBufferRelease(commands);
#ifdef NATIVE_PROBE_QUEUE_GATE
    probe_gate_leave(&g->shared->queue_gate);
#endif
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(trace_start)fprintf(stderr,"first draw %p: present\n",(void*)g);
#endif
    before=SDL_GetPerformanceCounter();WGPUStatus result=wgpuSurfacePresent(g->surface);after=SDL_GetPerformanceCounter();
    if(frequency && after>=before)g->present_wall_ms=(double)(after-before)*1000.0/(double)frequency;
    wgpuTextureViewRelease(view);wgpuTextureRelease(texture.texture);
    if(texture.status==WGPUSurfaceGetCurrentTextureStatus_SuccessSuboptimal)g->width=0;
#ifdef NATIVE_PROBE_QUEUE_GATE
    if(trace_start)fprintf(stderr,"first draw %p: present status %d\n",(void*)g,(int)result);
#endif
    return result==WGPUStatus_Success?1:-1;
}
static int draw(Gpu *g,SDL_Window *window,const float *vertices,uint32_t count) {
    int w,h;SDL_GetWindowSize(window,&w,&h);
    return draw_size(g,w,h,vertices,count);
}
/* The SDL window must outlive this single-thread-owned context. */
void *surface_create(SDL_Window *window) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return NULL;
#endif
    Gpu *g=calloc(1,sizeof(*g));if(!g)return NULL;
    if(!gpu_open(g,window)){gpu_close(g);free(g);return NULL;}return g;
}
int surface_draw(void *ctx,SDL_Window *window,const float *vertices,uint32_t count) {
#ifdef NATIVE_GPU_FAULT_MONITOR
    if(native_gpu_fault_read(&monitored_fault)!=NATIVE_GPU_HEALTHY)return -1;
#endif
    return ctx && window ? draw(ctx,window,vertices,count) : -1;
}
void surface_ui_overlay(void *ctx,uint32_t count) {Gpu *g=ctx;if(g)g->ui_overlay_count=count;}
void surface_scene_clip(void *ctx,uint32_t first,uint32_t overlay_count,int x,int y,int w,int h) {
    Gpu *g=ctx;if(!g)return;
    g->scene_clip_enabled=1;g->scene_first=first;g->scene_overlay_count=overlay_count;g->scene_x=x;g->scene_y=y;g->scene_w=w;g->scene_h=h;
}
void surface_reset_timings(void *ctx) {Gpu *g=ctx;if(g){g->acquire_wall_ms=-1.0;g->present_wall_ms=-1.0;}}
void surface_get_timings(void *ctx,double *acquire,double *present) {
    Gpu *g=ctx;*acquire=g?g->acquire_wall_ms:-1.0;*present=g?g->present_wall_ms:-1.0;
}
const char *surface_backend_label(void *ctx) {
    Gpu *g=ctx;if(!g || !g->shared)return "GPU unknown";
    if(g->shared->adapter_type==WGPUAdapterType_CPU)return "GPU software";
    switch(g->shared->backend_type) {
        case WGPUBackendType_D3D12:return "DX12";
        case WGPUBackendType_Vulkan:return "Vulkan";
        case WGPUBackendType_Metal:return "Metal";
        default:return "GPU other";
    }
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
