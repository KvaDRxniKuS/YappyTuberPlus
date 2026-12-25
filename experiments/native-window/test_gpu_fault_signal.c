/* CPU-only callback injection; no device, GPU API calls, or recovery test. */
#define SDL_MAIN_HANDLED
#include "gpu_fault_signal.h"
#include <assert.h>
#include <stdio.h>
/* Separate process-lifetime objects let tests start healthy without ever
 * resetting an object that a callback could still reference. */
static NativeGpuFaultSignal destroyed,cancelled,failed_creation,uncaptured,concurrent;
static int thread_error(void *arg) {
    NativeGpuFaultSignal *s=arg;WGPUStringView message={0};
    for(int i=0;i<10000;i++)native_gpu_fault_uncaptured(NULL,WGPUErrorType_Validation,message,s,NULL);
    return 0;
}
static int thread_lost(void *arg) {
    NativeGpuFaultSignal *s=arg;WGPUStringView message={0};
    for(int i=0;i<10000;i++)native_gpu_fault_device_lost(NULL,WGPUDeviceLostReason_FailedCreation,message,s,NULL);
    return 0;
}
int main(void) {
    WGPUStringView message={0};assert(SDL_Init(0)==0);
    assert(native_gpu_fault_read(&destroyed)==NATIVE_GPU_HEALTHY);
    /* wgpu-native 29 uses Destroyed for errors too; never ignore it. */
    WGPUDevice live_device=(WGPUDevice)(uintptr_t)1;
    native_gpu_fault_device_lost(&live_device,WGPUDeviceLostReason_Destroyed,message,&destroyed,NULL);
    assert(native_gpu_fault_read(&destroyed)==NATIVE_GPU_DEVICE_LOST);
    native_gpu_fault_device_lost(NULL,WGPUDeviceLostReason_CallbackCancelled,message,&cancelled,NULL);
    assert(native_gpu_fault_read(&cancelled)==NATIVE_GPU_DEVICE_LOST);
    native_gpu_fault_device_lost(NULL,WGPUDeviceLostReason_FailedCreation,message,&failed_creation,NULL);
    assert(native_gpu_fault_read(&failed_creation)==NATIVE_GPU_DEVICE_LOST);
    native_gpu_fault_uncaptured(NULL,WGPUErrorType_Validation,message,&failed_creation,NULL);
    assert(native_gpu_fault_read(&failed_creation)==NATIVE_GPU_DEVICE_LOST); /* first is sticky */
    native_gpu_fault_uncaptured(NULL,WGPUErrorType_Validation,message,&uncaptured,NULL);
    assert(native_gpu_fault_read(&uncaptured)==NATIVE_GPU_UNCAPTURED_ERROR);
    SDL_Thread *a=SDL_CreateThread(thread_error,"fault-error",&concurrent);
    SDL_Thread *b=SDL_CreateThread(thread_lost,"fault-loss",&concurrent);
    assert(a&&b);SDL_WaitThread(a,NULL);SDL_WaitThread(b,NULL);
    int result=native_gpu_fault_read(&concurrent);
    assert(result==NATIVE_GPU_DEVICE_LOST||result==NATIVE_GPU_UNCAPTURED_ERROR);
    native_gpu_fault_set(&concurrent,NATIVE_GPU_UNCAPTURED_ERROR);assert(native_gpu_fault_read(&concurrent)==result);
    SDL_Quit();puts("GPU callback sticky signal CPU test: OK");return 0;
}
