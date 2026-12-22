#ifndef NATIVE_WINDOW_BACKEND_H
#define NATIVE_WINDOW_BACKEND_H
#include <string.h>
typedef enum { NATIVE_BACKEND_INVALID=-1, NATIVE_BACKEND_AUTO, NATIVE_BACKEND_DX12 } NativeBackend;
/* An explicit choice never silently falls back to another backend. */
static NativeBackend native_backend_parse(const char *value) {
    if(!value || !*value || !strcmp(value,"auto"))return NATIVE_BACKEND_AUTO;
    if(!strcmp(value,"dx12"))return NATIVE_BACKEND_DX12;
    return NATIVE_BACKEND_INVALID;
}
#endif
