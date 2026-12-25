/* Deterministic fake WebGPU callbacks. No GPU or project is opened. */
#define SDL_MAIN_HANDLED
#define wgpuDevicePushErrorScope fake_push_scope
#define wgpuDevicePopErrorScope fake_pop_scope
#define wgpuDevicePoll fake_device_poll
#define wgpuInstanceProcessEvents fake_process_events
#include "gpu_scope_barrier.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
static NativeScopeBarrier reusable,failed,timeout,unexpected;
static WGPUErrorFilter pushed[2];static int n_push,n_pop,deliver,mode;
static WGPUPopErrorScopeCallbackInfo callbacks[2];
void fake_push_scope(WGPUDevice device,WGPUErrorFilter filter){(void)device;assert(filter==WGPUErrorFilter_Validation||filter==WGPUErrorFilter_OutOfMemory);assert(n_push<2);pushed[n_push++]=filter;}
WGPUFuture fake_pop_scope(WGPUDevice device,WGPUPopErrorScopeCallbackInfo info){(void)device;assert(n_pop<2);callbacks[n_pop++]=info;if(mode==4){WGPUStringView msg={0};info.callback(WGPUPopErrorScopeStatus_Success,WGPUErrorType_NoError,msg,info.userdata1,info.userdata2);}return (WGPUFuture){0};}
WGPUBool fake_device_poll(WGPUDevice device,WGPUBool wait,WGPUSubmissionIndex const *index){(void)device;(void)wait;(void)index;return 1;}
void fake_process_events(WGPUInstance instance){
    (void)instance;if(!deliver)return;deliver=0;
    for(int i=0;i<2;i++){
        WGPUStringView msg={0};WGPUPopErrorScopeStatus status=(mode==2&&i==1)?WGPUPopErrorScopeStatus_CallbackCancelled:WGPUPopErrorScopeStatus_Success;
        WGPUErrorType type=(mode==1&&i==0)?WGPUErrorType_Validation:(mode==3&&i==0)?WGPUErrorType_Internal:WGPUErrorType_NoError;
        callbacks[i].callback(status,type,msg,callbacks[i].userdata1,callbacks[i].userdata2);
    }
}
static void reset_fake(int new_mode,int should_deliver){n_push=0;n_pop=0;mode=new_mode;deliver=should_deliver;}
int main(void){
    SDL_SetMainReady();assert(SDL_Init(0)==0);WGPUDevice d=(WGPUDevice)(uintptr_t)1;WGPUInstance i=(WGPUInstance)(uintptr_t)1;
    reset_fake(0,1);assert(native_scope_begin(&reusable,d));assert(!native_scope_begin(&reusable,d));
    assert(pushed[0]==WGPUErrorFilter_OutOfMemory&&pushed[1]==WGPUErrorFilter_Validation);
    assert(native_scope_finish(&reusable,i,d,10)==NATIVE_SCOPE_CLEAN);assert(n_pop==2);
    reset_fake(4,0);assert(native_scope_begin(&reusable,d));assert(native_scope_finish(&reusable,i,d,0)==NATIVE_SCOPE_CLEAN);assert(n_pop==2);
    reset_fake(1,1);assert(native_scope_begin(&reusable,d));assert(native_scope_finish(&reusable,i,d,10)==NATIVE_SCOPE_CAPTURED);
    reset_fake(0,1);assert(native_scope_begin(&reusable,d));assert(native_scope_finish(&reusable,i,d,10)==NATIVE_SCOPE_CLEAN);
    reset_fake(2,1);assert(native_scope_begin(&failed,d));assert(native_scope_finish(&failed,i,d,10)==NATIVE_SCOPE_FAILED);assert(!native_scope_begin(&failed,d));
    reset_fake(3,1);assert(native_scope_begin(&unexpected,d));assert(native_scope_finish(&unexpected,i,d,10)==NATIVE_SCOPE_FAILED);assert(!native_scope_begin(&unexpected,d));
    reset_fake(0,0);assert(native_scope_begin(&timeout,d));assert(native_scope_finish(&timeout,i,d,1)==NATIVE_SCOPE_TIMEOUT);assert(!native_scope_begin(&timeout,d));
    deliver=1;fake_process_events(i);assert(!native_scope_begin(&timeout,d)); /* late callbacks cannot resurrect it */
    assert(native_scope_finish(&timeout,i,d,0)==NATIVE_SCOPE_BUSY);
    SDL_Quit();puts("GPU scope barrier fake callback test: OK");return 0;
}
