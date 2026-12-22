#ifndef NATIVE_PROBE_MODE_H
#define NATIVE_PROBE_MODE_H
#include <string.h>
typedef enum { PROBE_INVALID, PROBE_SERIAL, PROBE_PARALLEL_ISOLATED, PROBE_PARALLEL_SHARED, PROBE_PARALLEL_DX12 } ProbeMode;
static ProbeMode probe_mode_parse(const char *arg) {
    if(!arg)return PROBE_INVALID;
    if(!strcmp(arg,"--serial"))return PROBE_SERIAL;
    if(!strcmp(arg,"--parallel"))return PROBE_PARALLEL_ISOLATED;
    if(!strcmp(arg,"--parallel-shared"))return PROBE_PARALLEL_SHARED;
    if(!strcmp(arg,"--parallel-dx12"))return PROBE_PARALLEL_DX12;
    return PROBE_INVALID;
}
static int probe_mode_parallel(ProbeMode mode) {return mode==PROBE_PARALLEL_ISOLATED || mode==PROBE_PARALLEL_SHARED || mode==PROBE_PARALLEL_DX12;}
static int probe_mode_isolated(ProbeMode mode) {return mode==PROBE_PARALLEL_ISOLATED || mode==PROBE_PARALLEL_DX12;}
static int probe_mode_dx12(ProbeMode mode) {return mode==PROBE_PARALLEL_DX12;}
#endif
