/* Disposable-device diagnostic; never opens a project. Demonstrates one
 * validation error scope, not asynchronous device-loss recovery or completion
 * of previously submitted GPU work. The injected error is intentional. */
#define SDL_MAIN_HANDLED
#include "gpu_fault_signal.h"
#include "native_backend.h"
#include <wgpu.h>
#include <stdio.h>
static NativeGpuFaultSignal fault;
typedef struct {SDL_atomic_t done,status,type;} ScopeResult;
/* May outlive a timeout and device release; never allocate on the stack. */
static ScopeResult results[2];
static void adapter_ready(WGPURequestAdapterStatus s,WGPUAdapter a,WGPUStringView m,void *out,void *u){(void)m;(void)u;if(s==WGPURequestAdapterStatus_Success)*(WGPUAdapter*)out=a;}
static void device_ready(WGPURequestDeviceStatus s,WGPUDevice d,WGPUStringView m,void *out,void *u){(void)m;(void)u;if(s==WGPURequestDeviceStatus_Success)*(WGPUDevice*)out=d;}
static void scope_ready(WGPUPopErrorScopeStatus status,WGPUErrorType type,WGPUStringView msg,void *out,void *u){
    (void)msg;(void)u;ScopeResult *r=out;SDL_AtomicSet(&r->status,(int)status);SDL_AtomicSet(&r->type,(int)type);SDL_AtomicSet(&r->done,1);
}
static int wait_scope(WGPUInstance instance,WGPUDevice device,ScopeResult *r) {
    for(int i=0;i<200&&!SDL_AtomicGet(&r->done);i++){wgpuDevicePoll(device,0,NULL);wgpuInstanceProcessEvents(instance);SDL_Delay(10);}
    return SDL_AtomicGet(&r->done);
}
static void pop_scope(WGPUDevice device,ScopeResult *result) {
    WGPUPopErrorScopeCallbackInfo info=WGPU_POP_ERROR_SCOPE_CALLBACK_INFO_INIT;
    info.mode=WGPUCallbackMode_AllowProcessEvents;info.callback=scope_ready;info.userdata1=result;
    (void)wgpuDevicePopErrorScope(device,info);
}
int main(void) {
    int result=1;WGPUInstance instance=NULL;WGPUAdapter adapter=NULL;WGPUDevice device=NULL;
    WGPUBuffer good=NULL,bad=NULL,uncaptured=NULL;SDL_SetMainReady();if(SDL_Init(0)!=0)return 1;
    NativeBackend requested=native_backend_parse(SDL_getenv("NATIVE_WGPU_BACKEND"));
    if(requested==NATIVE_BACKEND_INVALID){fprintf(stderr,"invalid NATIVE_WGPU_BACKEND; use auto or dx12\n");goto done;}
    instance=wgpuCreateInstance(NULL);if(!instance){fprintf(stderr,"GPU instance unavailable\n");goto done;}
    WGPURequestAdapterOptions opts=WGPU_REQUEST_ADAPTER_OPTIONS_INIT;if(requested==NATIVE_BACKEND_DX12)opts.backendType=WGPUBackendType_D3D12;
    wgpuInstanceRequestAdapter(instance,&opts,(WGPURequestAdapterCallbackInfo){.callback=adapter_ready,.userdata1=&adapter});
    if(!adapter){fprintf(stderr,"requested GPU adapter unavailable\n");goto done;}
    WGPUAdapterInfo adapter_info=WGPU_ADAPTER_INFO_INIT;int has_info=wgpuAdapterGetInfo(adapter,&adapter_info)==WGPUStatus_Success;
    int backend_ok=requested!=NATIVE_BACKEND_DX12||(has_info&&adapter_info.backendType==WGPUBackendType_D3D12);
    if(has_info){fprintf(stderr,"adapter backend=%d type=%d vendor=%04x device=%04x\n",(int)adapter_info.backendType,(int)adapter_info.adapterType,adapter_info.vendorID,adapter_info.deviceID);wgpuAdapterInfoFreeMembers(adapter_info);}
    if(!backend_ok){fprintf(stderr,"requested DX12 backend could not be verified\n");goto done;}
    WGPUDeviceDescriptor desc=WGPU_DEVICE_DESCRIPTOR_INIT;
    desc.deviceLostCallbackInfo.mode=WGPUCallbackMode_AllowSpontaneous;desc.deviceLostCallbackInfo.callback=native_gpu_fault_device_lost;desc.deviceLostCallbackInfo.userdata1=&fault;
    desc.uncapturedErrorCallbackInfo.callback=native_gpu_fault_uncaptured;desc.uncapturedErrorCallbackInfo.userdata1=&fault;
    wgpuAdapterRequestDevice(adapter,&desc,(WGPURequestDeviceCallbackInfo){.callback=device_ready,.userdata1=&device});if(!device){fprintf(stderr,"GPU device unavailable\n");goto done;}
    wgpuDevicePushErrorScope(device,WGPUErrorFilter_Validation);
    WGPUBufferDescriptor valid=WGPU_BUFFER_DESCRIPTOR_INIT;valid.size=4;valid.usage=WGPUBufferUsage_CopyDst;good=wgpuDeviceCreateBuffer(device,&valid);pop_scope(device,&results[0]);
    if(!good||!wait_scope(instance,device,&results[0])||SDL_AtomicGet(&results[0].status)!=WGPUPopErrorScopeStatus_Success||SDL_AtomicGet(&results[0].type)!=WGPUErrorType_NoError||native_gpu_fault_read(&fault)!=NATIVE_GPU_HEALTHY){fprintf(stderr,"healthy validation scope failed or timed out\n");goto done;}
    fprintf(stderr,"Healthy validation scope: OK\n");
    fprintf(stderr,"Injecting expected scoped GPU validation error...\n");
    wgpuDevicePushErrorScope(device,WGPUErrorFilter_Validation);
    WGPUBufferDescriptor invalid=WGPU_BUFFER_DESCRIPTOR_INIT;invalid.size=4;invalid.usage=0;bad=wgpuDeviceCreateBuffer(device,&invalid);pop_scope(device,&results[1]);
    if(!wait_scope(instance,device,&results[1])||SDL_AtomicGet(&results[1].status)!=WGPUPopErrorScopeStatus_Success||SDL_AtomicGet(&results[1].type)!=WGPUErrorType_Validation||native_gpu_fault_read(&fault)!=NATIVE_GPU_HEALTHY){fprintf(stderr,"scoped validation error was not captured or timed out\n");goto done;}
    fprintf(stderr,"Scoped validation error captured without uncaptured fault: OK\n");
    fprintf(stderr,"Injecting expected unscoped GPU validation error...\n");
    uncaptured=wgpuDeviceCreateBuffer(device,&invalid);
    for(int i=0;i<200&&native_gpu_fault_read(&fault)==NATIVE_GPU_HEALTHY;i++){wgpuDevicePoll(device,0,NULL);wgpuInstanceProcessEvents(instance);SDL_Delay(10);}
    if(native_gpu_fault_read(&fault)!=NATIVE_GPU_UNCAPTURED_ERROR){fprintf(stderr,"uncaptured validation callback not observed\n");goto done;}
    fprintf(stderr,"Unscoped validation callback: OK\n");result=0;
done:
    if(uncaptured)wgpuBufferRelease(uncaptured);if(bad)wgpuBufferRelease(bad);if(good)wgpuBufferRelease(good);
    if(device){wgpuDeviceDestroy(device);wgpuDeviceRelease(device);}if(adapter)wgpuAdapterRelease(adapter);if(instance)wgpuInstanceRelease(instance);
    SDL_Quit();return result;
}
