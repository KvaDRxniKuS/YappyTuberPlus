/* Standalone diagnostic: intentionally create an invalid GPU buffer and check
 * the uncaptured-error callback on a disposable device. No project files or
 * application state. Requires a real/software adapter and pinned wgpu-native.
 * It does NOT test spontaneous device loss, CPU/GPU rollback or recovery. */
#define SDL_MAIN_HANDLED
#include "gpu_fault_signal.h"
#include <wgpu.h>
#include <stdio.h>

/* Callback state has process lifetime, including during device teardown. */
static NativeGpuFaultSignal fault;
static void adapter_ready(WGPURequestAdapterStatus status,WGPUAdapter adapter,WGPUStringView message,void *out,void *unused) {
    (void)message;(void)unused;if(status==WGPURequestAdapterStatus_Success)*(WGPUAdapter*)out=adapter;
}
static void device_ready(WGPURequestDeviceStatus status,WGPUDevice device,WGPUStringView message,void *out,void *unused) {
    (void)message;(void)unused;if(status==WGPURequestDeviceStatus_Success)*(WGPUDevice*)out=device;
}
int main(void) {
    int result=1;WGPUInstance instance=NULL;WGPUAdapter adapter=NULL;WGPUDevice device=NULL;WGPUBuffer invalid=NULL;
    SDL_SetMainReady();if(SDL_Init(0)!=0){fprintf(stderr,"SDL initialization failed\n");return 1;}
    instance=wgpuCreateInstance(NULL);if(!instance){fprintf(stderr,"GPU instance unavailable\n");goto done;}
    /* The application already depends on the pinned implementation invoking
     * request callbacks synchronously; a different SDK is not supported. */
    wgpuInstanceRequestAdapter(instance,NULL,(WGPURequestAdapterCallbackInfo){.callback=adapter_ready,.userdata1=&adapter});
    if(!adapter){fprintf(stderr,"GPU adapter unavailable\n");goto done;}
    WGPUAdapterInfo info=WGPU_ADAPTER_INFO_INIT;
    if(wgpuAdapterGetInfo(adapter,&info)==WGPUStatus_Success){
        fprintf(stderr,"adapter backend=%d type=%d vendor=%04x device=%04x\n",(int)info.backendType,(int)info.adapterType,info.vendorID,info.deviceID);
        wgpuAdapterInfoFreeMembers(info);
    }
    WGPUDeviceDescriptor desc=WGPU_DEVICE_DESCRIPTOR_INIT;
    desc.deviceLostCallbackInfo.mode=WGPUCallbackMode_AllowSpontaneous;
    desc.deviceLostCallbackInfo.callback=native_gpu_fault_device_lost;desc.deviceLostCallbackInfo.userdata1=&fault;
    desc.uncapturedErrorCallbackInfo.callback=native_gpu_fault_uncaptured;desc.uncapturedErrorCallbackInfo.userdata1=&fault;
    wgpuAdapterRequestDevice(adapter,&desc,(WGPURequestDeviceCallbackInfo){.callback=device_ready,.userdata1=&device});
    if(!device){fprintf(stderr,"GPU device unavailable\n");goto done;}
    if(native_gpu_fault_read(&fault)!=NATIVE_GPU_HEALTHY){fprintf(stderr,"GPU reported a fault before injection\n");goto done;}
    fprintf(stderr,"Injecting expected GPU validation error (buffer with zero usage)...\n");
    WGPUBufferDescriptor bad=WGPU_BUFFER_DESCRIPTOR_INIT;bad.size=4;bad.usage=0;
    invalid=wgpuDeviceCreateBuffer(device,&bad);
    for(int i=0;i<200 && native_gpu_fault_read(&fault)==NATIVE_GPU_HEALTHY;i++) {
        wgpuDevicePoll(device,0,NULL);wgpuInstanceProcessEvents(instance);SDL_Delay(10);
    }
    if(native_gpu_fault_read(&fault)!=NATIVE_GPU_UNCAPTURED_ERROR){fprintf(stderr,"Expected validation callback was not observed\n");goto done;}
    fprintf(stderr,"GPU uncaptured validation callback signal: OK\n");result=0;
done:
    if(invalid)wgpuBufferRelease(invalid);
    if(device){wgpuDeviceDestroy(device);wgpuDeviceRelease(device);}
    if(adapter)wgpuAdapterRelease(adapter);if(instance)wgpuInstanceRelease(instance);
    SDL_Quit();return result;
}
