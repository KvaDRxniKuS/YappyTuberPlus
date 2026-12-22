#include <SDL.h>
#include "probe_resize.h"
typedef struct {SDL_mutex *mutex;int width,height;Uint64 changed_at;SDL_atomic_t bad;} Pair;
static int writer(void *ptr) {
    Pair *p=ptr;
    for(int i=0;i<30000;i++)if(!probe_size_set(p->mutex,&p->width,&p->height,&p->changed_at,i,i*3,(Uint64)i))return 1;
    return 0;
}
static int reader(void *ptr) {
    Pair *p=ptr;
    for(int i=0;i<30000;i++){int w,h;Uint64 at;if(!probe_size_get(p->mutex,&p->width,&p->height,&p->changed_at,&w,&h,&at))return 1;if(h!=w*3 || at!=(Uint64)w)SDL_AtomicSet(&p->bad,1);}
    return 0;
}
int main(void) {
    if(probe_resize_defer(0,1,1,110,100) || probe_resize_defer(1,0,1,110,100) || probe_resize_defer(1,1,0,110,100) ||
       !probe_resize_defer(1,1,1,132,100) || probe_resize_defer(1,1,1,133,100) || probe_resize_defer(1,1,1,99,100))return 1;
    if(probe_resize_quiet_defer(0,1,110,100) || probe_resize_quiet_defer(1,0,110,100) ||
       !probe_resize_quiet_defer(1,1,249,100) || probe_resize_quiet_defer(1,1,250,100) ||
       probe_resize_quiet_defer(1,1,99,100))return 1;
    SDL_SetMainReady();if(SDL_Init(SDL_INIT_TIMER)!=0)return 1;
    Pair p={0};p.mutex=SDL_CreateMutex();if(!p.mutex){SDL_Quit();return 1;}
    SDL_Thread *a=SDL_CreateThread(writer,"pair-writer",&p),*b=SDL_CreateThread(reader,"pair-reader",&p);
    int ac=1,bc=1;if(a)SDL_WaitThread(a,&ac);if(b)SDL_WaitThread(b,&bc);
    int w,h;Uint64 at;
    if(!probe_size_set(p.mutex,&p.width,&p.height,&p.changed_at,50,150,1000) ||
       !probe_size_set(p.mutex,&p.width,&p.height,&p.changed_at,50,150,1050) ||
       !probe_size_get(p.mutex,&p.width,&p.height,&p.changed_at,&w,&h,&at) || at!=1000 ||
       !probe_size_set(p.mutex,&p.width,&p.height,&p.changed_at,51,153,1060) ||
       !probe_size_get(p.mutex,&p.width,&p.height,&p.changed_at,&w,&h,&at) || at!=1060 ||
       !probe_resize_quiet_defer(1,1,1209,at) || probe_resize_quiet_defer(1,1,1210,at))ac=1;
    SDL_DestroyMutex(p.mutex);SDL_Quit();return ac || bc || SDL_AtomicGet(&p.bad);
}
