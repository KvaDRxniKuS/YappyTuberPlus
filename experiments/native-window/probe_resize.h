#ifndef NATIVE_PROBE_RESIZE_H
#define NATIVE_PROBE_RESIZE_H
#include <SDL.h>
/* SDL width and height form one event. Publish/read them as a pair rather
 * than observing width from one event and height from another. */
static int probe_size_set(SDL_mutex *lock,int *width,int *height,Uint64 *changed_at,int w,int h,Uint64 now) {
    if(SDL_LockMutex(lock)!=0)return 0;
    if(*width!=w || *height!=h)*changed_at=now;
    *width=w;*height=h;SDL_UnlockMutex(lock);return 1;
}
static int probe_size_get(SDL_mutex *lock,const int *width,const int *height,const Uint64 *changed_at,int *w,int *h,Uint64 *at) {
    if(SDL_LockMutex(lock)!=0)return 0;
    *w=*width;*h=*height;*at=*changed_at;SDL_UnlockMutex(lock);return 1;
}
/* Experimental trailing debounce: pause only this window after its latest
 * actual size change. Initial configure is never delayed. Time underflow is
 * treated as no delay rather than suspending rendering indefinitely. */
static int probe_resize_quiet_defer(int enabled,int configured,Uint64 now,Uint64 changed_at) {
    return enabled && configured && now>=changed_at && now-changed_at<150;
}
/* Optional resize coalescing: no throttle on initial configuration or when the
 * size is stable. After a prior configuration, skip rendering this one window
 * until the interval after the prior configuring frame finishes is over,
 * then configure at the most recent size. Presentation may be less frequent. */
static int probe_resize_defer(int enabled,int configured,int changed,Uint64 now,Uint64 last_start) {
    return enabled && configured && changed && now>=last_start && now-last_start<33;
}
#endif
