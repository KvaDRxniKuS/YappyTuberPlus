#ifndef NATIVE_GPU_SCOPE_BARRIER_H
#define NATIVE_GPU_SCOPE_BARRIER_H
/* Experimental staging barrier; not connected to editor publication.
 * Pinned wgpu-native 29 supports Validation and OutOfMemory only; passing the
 * WebGPU header's Internal filter aborts the process. Internal/device-lost
 * failures are NOT captured by these scopes and need a separate fault policy.
 * Scope results are NOT a GPU completion fence and do not prevent subsequent
 * device loss, uncaptured errors, or errors from another thread. The caller
 * must separately observe device faults and keep all resources alive.
 *
 * For the host staging transaction pass timeout_ms=0, which never pumps
 * callbacks or waits: pinned wgpu-native 29 currently calls pop synchronously.
 * Any unexpected deferral permanently poisons this barrier and fails closed.
 * A nonzero timeout is for isolated diagnostics only and can dispatch callbacks.
 * State MUST have process lifetime: even after timeout, callbacks may arrive.
 * begin/end run on the same event thread, with no intervening event dispatch,
 * nested scopes, device replacement or calls by any other device user on that
 * thread. One state is single-flight. On timeout or callback failure it is
 * permanently poisoned and must never be reused. A captured error closes all
 * scopes before return and permits another attempt. No callback holds a stack
 * pointer or writes to a resource owned by an attempt. */
#include <SDL.h>
#include <webgpu.h>
#include <wgpu.h>

typedef struct NativeScopeResult {SDL_atomic_t done,status,type;} NativeScopeResult;
typedef struct NativeScopeBarrier {NativeScopeResult slots[2];int active,poisoned;} NativeScopeBarrier;
typedef enum NativeScopeOutcome {NATIVE_SCOPE_CLEAN,NATIVE_SCOPE_CAPTURED,NATIVE_SCOPE_FAILED,NATIVE_SCOPE_TIMEOUT,NATIVE_SCOPE_BUSY} NativeScopeOutcome;
static void native_scope_result(WGPUPopErrorScopeStatus status,WGPUErrorType type,WGPUStringView message,void *out,void *unused) {
    (void)message;(void)unused;NativeScopeResult *r=out;
    SDL_AtomicSet(&r->status,(int)status);SDL_AtomicSet(&r->type,(int)type);SDL_AtomicSet(&r->done,1);
}
static int native_scope_begin(NativeScopeBarrier *b,WGPUDevice device) {
    if(!b||!device||b->active||b->poisoned)return 0;
    b->active=1;
    for(int i=0;i<2;i++){SDL_AtomicSet(&b->slots[i].done,0);SDL_AtomicSet(&b->slots[i].status,0);SDL_AtomicSet(&b->slots[i].type,0);}
    wgpuDevicePushErrorScope(device,WGPUErrorFilter_OutOfMemory);
    wgpuDevicePushErrorScope(device,WGPUErrorFilter_Validation);
    return 1;
}
static NativeScopeOutcome native_scope_finish(NativeScopeBarrier *b,WGPUInstance instance,WGPUDevice device,Uint32 timeout_ms) {
    if(!b||!b->active||!instance||!device)return NATIVE_SCOPE_BUSY;
    for(int i=0;i<2;i++){
        WGPUPopErrorScopeCallbackInfo info=WGPU_POP_ERROR_SCOPE_CALLBACK_INFO_INIT;
        info.mode=WGPUCallbackMode_AllowProcessEvents;info.callback=native_scope_result;info.userdata1=&b->slots[i];
        (void)wgpuDevicePopErrorScope(device,info);
    }
    Uint64 start=SDL_GetTicks64();
    int done=SDL_AtomicGet(&b->slots[0].done)&&SDL_AtomicGet(&b->slots[1].done);
    while(!done && SDL_GetTicks64()-start<timeout_ms) {
        wgpuDevicePoll(device,0,NULL);wgpuInstanceProcessEvents(instance);
        done=SDL_AtomicGet(&b->slots[0].done)&&SDL_AtomicGet(&b->slots[1].done);
        if(!done)SDL_Delay(1);
    }
    if(!done){b->poisoned=1;b->active=0;return NATIVE_SCOPE_TIMEOUT;}
    int captured=0;
    for(int i=0;i<2;i++){
        if(SDL_AtomicGet(&b->slots[i].status)!=WGPUPopErrorScopeStatus_Success){b->poisoned=1;b->active=0;return NATIVE_SCOPE_FAILED;}
        int type=SDL_AtomicGet(&b->slots[i].type);
        int expected=i==0?WGPUErrorType_Validation:WGPUErrorType_OutOfMemory;
        if(type!=WGPUErrorType_NoError && type!=expected){b->poisoned=1;b->active=0;return NATIVE_SCOPE_FAILED;}
        if(type==expected)captured=1;
    }
    b->active=0;return captured?NATIVE_SCOPE_CAPTURED:NATIVE_SCOPE_CLEAN;
}
#endif
