/* Separate, opt-in diagnostic: compare serial/parallel FIFO surface presents.
 * SDL windows/events stay on the main thread. Each worker owns one Gpu until
 * joined. This is NOT the editor, a GPU benchmark, or a production design. */
#define WGPU_SURFACE_LIBRARY
#define NATIVE_PROBE_QUEUE_GATE
#include "wgpu_surface.c"
#include <string.h>
#include <math.h>
#include "probe_geometry.h"
#define MAX_WINDOWS 8

typedef struct {
    SDL_Window *window; Gpu gpu; SDL_Thread *thread; SDL_mutex *mutex; Uint32 gpu_window_id;
    SDL_atomic_t width,height,active,stop;
    Uint64 frames,retries,errors; double present_sum,acquire_sum;
} Probe;
static SDL_atomic_t quit_flag;
static void tick(Probe *p) {
    if(!SDL_AtomicGet(&p->active)) {SDL_Delay(10);return;}
    int w=SDL_AtomicGet(&p->width),h=SDL_AtomicGet(&p->height);
    if(w<=0 || h<=0){SDL_Delay(10);return;}
    double seconds=(double)SDL_GetTicks64()/1000.0;
    float vertices[3][8];
    if(!probe_triangle(w,h,(float)sin(seconds*2.0),vertices))return;
    p->gpu.acquire_wall_ms=-1; p->gpu.present_wall_ms=-1;
    int result=draw_size(&p->gpu,w,h,&vertices[0][0],3);
    SDL_LockMutex(p->mutex);
    if(result>0){p->frames++;p->present_sum+=p->gpu.present_wall_ms;p->acquire_sum+=p->gpu.acquire_wall_ms;}
    else if(result==0)p->retries++;
    else {p->errors++;SDL_AtomicSet(&quit_flag,1);}
    SDL_UnlockMutex(p->mutex);
    if(result==0)SDL_Delay(1);
}
typedef struct {
    Probe *probes; int count,parallel; SDL_threadID main_thread;
    SDL_atomic_t in_callback;
} ResizeWatch;
/* Windows SDL sends EXPOSED from its modal live-resize timer, even while
 * SDL_PollEvent has not returned. Do not invoke SDL window APIs here.
 * Only the main thread may draw the serial contexts; parallel workers own
 * their contexts and observe the dimensions through atomics. */
static int SDLCALL resize_watch(void *userdata,SDL_Event *event) {
    ResizeWatch *watch=userdata;
    if(event->type!=SDL_WINDOWEVENT || SDL_ThreadID()!=watch->main_thread)return 1;
    int kind=event->window.event;
    if(kind!=SDL_WINDOWEVENT_RESIZED && kind!=SDL_WINDOWEVENT_SIZE_CHANGED && kind!=SDL_WINDOWEVENT_EXPOSED)return 1;
    for(int i=0;i<watch->count;i++)if(event->window.windowID==watch->probes[i].gpu_window_id) {
        if(kind==SDL_WINDOWEVENT_RESIZED || kind==SDL_WINDOWEVENT_SIZE_CHANGED) {
            SDL_AtomicSet(&watch->probes[i].width,event->window.data1);
            SDL_AtomicSet(&watch->probes[i].height,event->window.data2);
        }
        if(!watch->parallel && kind==SDL_WINDOWEVENT_EXPOSED && SDL_AtomicCAS(&watch->in_callback,0,1)) {
            for(int j=0;j<watch->count && !SDL_AtomicGet(&quit_flag);j++)tick(&watch->probes[j]);
            SDL_AtomicSet(&watch->in_callback,0);
        }
        break;
    }
    return 1;
}
static int worker(void *arg) {
    Probe *p=arg;
    while(!SDL_AtomicGet(&p->stop) && !SDL_AtomicGet(&quit_flag))tick(p);
    return 0;
}
static void usage(void) {
    puts("present-probe.exe --serial|--parallel [1-8]\n"
         "Standalone FIFO diagnostic; close any window to exit.\n"
         "Compare the same count, monitor and window arrangement in both modes.");
}
int main(int argc,char **argv) {
    if(argc==2 && !strcmp(argv[1],"--help")){usage();return 0;}
    if(argc<2 || argc>3 || (strcmp(argv[1],"--serial") && strcmp(argv[1],"--parallel"))){usage();return 2;}
    char *end=NULL;long count=argc==3?strtol(argv[2],&end,10):4;
    if((argc==3 && (!*argv[2] || *end)) || count<1 || count>MAX_WINDOWS){usage();return 2;}
    int parallel=!strcmp(argv[1],"--parallel"),rc=1,initialized=0;
    Probe p[MAX_WINDOWS]={0};
    SDL_SetMainReady();
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS|SDL_INIT_TIMER)!=0){fprintf(stderr,"SDL: %s\n",SDL_GetError());return 1;}
    for(int i=0;i<count;i++) {
        p[i].window=SDL_CreateWindow("FIFO present diagnostic",80+i*65,80+i*45,480,320,SDL_WINDOW_RESIZABLE|SDL_WINDOW_ALLOW_HIGHDPI);
        if(!p[i].window){fprintf(stderr,"window: %s\n",SDL_GetError());goto done;}
        p[i].mutex=SDL_CreateMutex();if(!p[i].mutex)goto done;
        if(!gpu_open(&p[i].gpu,p[i].window)){fprintf(stderr,"GPU initialization failed\n");goto done;}
        int w,h;SDL_GetWindowSize(p[i].window,&w,&h);SDL_AtomicSet(&p[i].width,w);SDL_AtomicSet(&p[i].height,h);SDL_AtomicSet(&p[i].active,1);
        p[i].gpu_window_id=SDL_GetWindowID(p[i].window);
        initialized++;
    }
    ResizeWatch watch={.probes=p,.count=(int)count,.parallel=parallel,.main_thread=SDL_ThreadID()};
    SDL_AddEventWatch(resize_watch,&watch);
    if(parallel)for(int i=0;i<count;i++) {
        p[i].thread=SDL_CreateThread(worker,"present-probe",&p[i]);
        if(!p[i].thread){fprintf(stderr,"thread: %s\n",SDL_GetError());goto done;}
    }
    Uint64 last=SDL_GetTicks64();
    while(!SDL_AtomicGet(&quit_flag)) {
        SDL_Event e;
        while(SDL_PollEvent(&e)) {
            if(e.type==SDL_QUIT)SDL_AtomicSet(&quit_flag,1);
            if(e.type==SDL_WINDOWEVENT)for(int i=0;i<count;i++)if(e.window.windowID==SDL_GetWindowID(p[i].window)) {
                if(e.window.event==SDL_WINDOWEVENT_CLOSE)SDL_AtomicSet(&quit_flag,1);
                if(e.window.event==SDL_WINDOWEVENT_MINIMIZED)SDL_AtomicSet(&p[i].active,0);
                if(e.window.event==SDL_WINDOWEVENT_RESTORED || e.window.event==SDL_WINDOWEVENT_MAXIMIZED)SDL_AtomicSet(&p[i].active,1);
                int w,h;SDL_GetWindowSize(p[i].window,&w,&h);SDL_AtomicSet(&p[i].width,w);SDL_AtomicSet(&p[i].height,h);
            }
        }
        if(!parallel)for(int i=0;i<count && !SDL_AtomicGet(&quit_flag);i++)tick(&p[i]);
        Uint64 now=SDL_GetTicks64();
        if(now-last>=1000) {
            for(int i=0;i<count;i++) {
                SDL_LockMutex(p[i].mutex);
                Uint64 frames=p[i].frames,retries=p[i].retries,errors=p[i].errors;
                double present=p[i].present_sum,acquire=p[i].acquire_sum;
                p[i].frames=p[i].retries=p[i].errors=0;p[i].present_sum=p[i].acquire_sum=0;
                SDL_UnlockMutex(p[i].mutex);
                char title[256];snprintf(title,sizeof(title),"FIFO %s %d | present %.1f/s | acquire %.2f ms | present %.2f ms | retries %llu errors %llu",
                    parallel?"parallel":"serial",i+1,(double)frames*1000.0/(double)(now-last),frames?acquire/frames:0.,frames?present/frames:0.,(unsigned long long)retries,(unsigned long long)errors);
                SDL_SetWindowTitle(p[i].window,title);
            }
            last=now;
        }
        if(parallel)SDL_Delay(1);
    }
    rc=0;
    for(int i=0;i<initialized;i++) {SDL_LockMutex(p[i].mutex);if(p[i].errors)rc=1;SDL_UnlockMutex(p[i].mutex);}
done:
    if(initialized==(int)count) SDL_DelEventWatch(resize_watch,&watch);
    for(int i=0;i<initialized;i++)SDL_AtomicSet(&p[i].stop,1);
    for(int i=0;i<initialized;i++)if(p[i].thread)SDL_WaitThread(p[i].thread,NULL);
    for(int i=0;i<MAX_WINDOWS;i++) {
        gpu_close(&p[i].gpu);
        if(p[i].mutex)SDL_DestroyMutex(p[i].mutex);
        if(p[i].window)SDL_DestroyWindow(p[i].window);
    }
    SDL_Quit();return rc;
}
