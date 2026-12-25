#ifndef NATIVE_GPU_FAULT_SIGNAL_H
#define NATIVE_GPU_FAULT_SIGNAL_H
/* Experimental callback-to-event-thread signal; NOT connected to production.
 * The object supplied as userdata must have process lifetime: callbacks may
 * execute on arbitrary threads and can arrive after device/surface release.
 * Do not reset or reuse it for a later device; a delayed callback could then
 * poison or be mistaken for the newer device's state. This deliberately
 * chooses a sticky fail-closed signal rather than unsafe automatic recovery.
 * Intentional destruction and callback cancellation also poison the signal:
 * neither is a reliable proof that a device remains usable.
 *
 * A read is only an observation: faults can arrive immediately after it. It
 * does not make GPU submit/commit atomic, roll back a published CPU draft,
 * establish completion of work, or replace device/error scopes. */
#include <SDL.h>
#include <webgpu.h>

typedef struct NativeGpuFaultSignal { SDL_atomic_t value; } NativeGpuFaultSignal;
enum { NATIVE_GPU_HEALTHY=0, NATIVE_GPU_DEVICE_LOST=1, NATIVE_GPU_UNCAPTURED_ERROR=2 };

static int native_gpu_fault_read(NativeGpuFaultSignal *signal) {
    return SDL_AtomicGet(&signal->value);
}
static void native_gpu_fault_set(NativeGpuFaultSignal *signal,int reason) {
    if(signal) SDL_AtomicCAS(&signal->value,NATIVE_GPU_HEALTHY,reason);
}
/* Only atomics in callbacks: no I/O, borrowed message, WebGPU, window, Rust,
 * allocation, locks, or potentially dead callback userdata. */
static void native_gpu_fault_device_lost(WGPUDevice const *device,WGPUDeviceLostReason reason,WGPUStringView message,void *userdata1,void *userdata2) {
    /* In pinned wgpu-native 29, ErrorSinkRaw::handle_error reports an actual
     * DeviceLost as Destroyed too. CallbackCancelled is also ambiguous without
     * a proven teardown protocol. Conservatively poison for every reason,
     * including callbacks caused by intentional destruction. Do not reuse this
     * signal to reopen a device in the same process. */
    (void)device;(void)reason;(void)message;(void)userdata2;
    native_gpu_fault_set((NativeGpuFaultSignal*)userdata1,NATIVE_GPU_DEVICE_LOST);
}
static void native_gpu_fault_uncaptured(WGPUDevice const *device,WGPUErrorType type,WGPUStringView message,void *userdata1,void *userdata2) {
    (void)device;(void)type;(void)message;(void)userdata2;
    native_gpu_fault_set((NativeGpuFaultSignal*)userdata1,NATIVE_GPU_UNCAPTURED_ERROR);
}
#endif
