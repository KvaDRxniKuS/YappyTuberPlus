/* Exercise the actual probe ownership path without windows, adapters or devices. */
#define WGPU_SURFACE_LIBRARY
#define NATIVE_PROBE_QUEUE_GATE
#include "wgpu_surface.c"
#include <assert.h>
int main(void) {
    SDL_SetMainReady();
    if(SDL_Init(SDL_INIT_TIMER)!=0)return 1;
    WGPUStringView message={"test error",10};
    probe_uncaptured_error(NULL,WGPUErrorType_Validation,message,NULL,NULL);
    assert(SDL_AtomicGet(&probe_gpu_error));SDL_AtomicSet(&probe_gpu_error,0);
    probe_device_lost(NULL,WGPUDeviceLostReason_Destroyed,message,NULL,NULL);
    assert(!SDL_AtomicGet(&probe_gpu_error));
    probe_device_lost(NULL,WGPUDeviceLostReason_FailedCreation,message,NULL,NULL);
    assert(SDL_AtomicGet(&probe_gpu_error));SDL_AtomicSet(&probe_gpu_error,0);
    Gpu a={0},b={0},c={0};int first=0;
    probe_isolate_devices=0;
    assert(share_acquire(&a,&first) && first);
    assert(share_acquire(&b,&first) && !first);
    assert(a.shared==b.shared && a.shared->refs==2 && shared_gpu==a.shared);
    gpu_close(&a);assert(shared_gpu==b.shared && b.shared->refs==1);
    gpu_close(&b);assert(shared_gpu==NULL);
    probe_isolate_devices=1;
    assert(share_acquire(&a,&first) && first);
    assert(share_acquire(&b,&first) && first);
    assert(share_acquire(&c,&first) && first);
    assert(a.shared!=b.shared && a.shared!=c.shared && b.shared!=c.shared);
    assert(a.instance!=b.instance && a.instance!=c.instance && b.instance!=c.instance);
    assert(!shared_gpu && a.shared->refs==1 && b.shared->refs==1 && c.shared->refs==1);
    gpu_close(&b);assert(!shared_gpu && a.shared->refs==1 && c.shared->refs==1);
    gpu_close(&a);gpu_close(&c);assert(!shared_gpu);
    SDL_Quit();return 0;
}
