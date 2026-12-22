/* Separate, opt-in diagnostic: compare serial/parallel FIFO surface presents.
 * SDL windows/events stay on the main thread. Each worker owns one Gpu until
 * joined. This is NOT the editor, a GPU benchmark, or a production design. */
#define WGPU_SURFACE_LIBRARY
#define NATIVE_PROBE_QUEUE_GATE
#include "wgpu_surface.c"
#include <string.h>
#include <math.h>
#ifdef _WIN32
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#endif
#include "probe_geometry.h"
#include "probe_mode.h"
#include "probe_metrics.h"
#include "probe_resize.h"
#define MAX_WINDOWS 8

/* Capture startup milestones and native stderr even if the child process aborts.
 * A unique CREATE_NEW file is used; never overwrite an existing user file. */
static void start_diagnostic_log(void) {
#ifdef _WIN32
    wchar_t dir[MAX_PATH],path[MAX_PATH];
    DWORD n=GetTempPathW(MAX_PATH,dir);
    if(!n || n>=MAX_PATH)return;
    FILETIME ft;GetSystemTimeAsFileTime(&ft);
    if(swprintf_s(path,MAX_PATH,L"%lsYappyTuberPlus-probe-%lu-%08lx%08lx.log",dir,
                  (unsigned long)GetCurrentProcessId(),(unsigned long)ft.dwHighDateTime,(unsigned long)ft.dwLowDateTime)<0)return;
    HANDLE h=CreateFileW(path,GENERIC_WRITE,FILE_SHARE_READ,NULL,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,NULL);
    if(h==INVALID_HANDLE_VALUE)return;
    int fd=_open_osfhandle((intptr_t)h,_O_WRONLY|_O_TEXT);
    if(fd<0){CloseHandle(h);return;}
    if(_dup2(fd,2)!=0){_close(fd);return;}
    if(fd!=2)_close(fd);
    SetStdHandle(STD_ERROR_HANDLE,(HANDLE)_get_osfhandle(2));
    setvbuf(stderr,NULL,_IONBF,0);
#endif
}
typedef struct {
    SDL_Window *window; Gpu gpu; SDL_Thread *thread; SDL_mutex *mutex; Uint32 gpu_window_id;
    int width,height; Uint64 size_changed_at; SDL_atomic_t active,stop;
    ProbeMetrics metrics,last_resize,last_gap_resize;
    Uint64 last_resize_at,last_gap_resize_at,last_config_finish,last_present_counter;
    double last_gap_resize_rate;
} Probe;
static SDL_atomic_t quit_flag,fatal_flag,coalesce_resize,quiet_resize,show_intervals,resize_event_pending;
static void tick(Probe *p) {
    if(SDL_AtomicGet(&probe_gpu_error)){SDL_AtomicSet(&fatal_flag,1);SDL_AtomicSet(&quit_flag,1);return;}
    if(!SDL_AtomicGet(&p->active)) {p->last_present_counter=0;SDL_Delay(10);return;}
    int w,h;Uint64 changed_at;
    if(!probe_size_get(p->mutex,&p->width,&p->height,&p->size_changed_at,&w,&h,&changed_at)) {SDL_AtomicSet(&fatal_flag,1);SDL_AtomicSet(&quit_flag,1);return;}
    if(w<=0 || h<=0){p->last_present_counter=0;SDL_Delay(10);return;}
    Uint64 now=SDL_GetTicks64();
    if(probe_resize_quiet_defer(SDL_AtomicGet(&quiet_resize),p->gpu.configured,now,changed_at)) {SDL_Delay(2);return;}
    if(probe_resize_defer(SDL_AtomicGet(&coalesce_resize),p->gpu.configured,
            w!=p->gpu.width || h!=p->gpu.height,now,p->last_config_finish)) {SDL_Delay(2);return;}
    double seconds=(double)now/1000.0;
    float vertices[3][8];
    if(!probe_triangle(w,h,(float)sin(seconds*2.0),vertices))return;
    p->gpu.acquire_wall_ms=-1; p->gpu.present_wall_ms=-1;
    p->gpu.gate_wait_wall_ms=SDL_GetPerformanceFrequency()?0:-1; p->gpu.configure_wall_ms=-1;
    int result=draw_size(&p->gpu,w,h,&vertices[0][0],3);
    if(p->gpu.configure_wall_ms>=0)p->last_config_finish=SDL_GetTicks64();
    double gap=-1;
    if(result>0) {
        Uint64 frequency=SDL_GetPerformanceFrequency(),end=SDL_GetPerformanceCounter();
        if(frequency && p->last_present_counter && end>=p->last_present_counter)
            gap=(double)(end-p->last_present_counter)*1000.0/(double)frequency;
        p->last_present_counter=end;
    }
    SDL_LockMutex(p->mutex);
    probe_metrics_record(&p->metrics,result,p->gpu.acquire_wall_ms,p->gpu.present_wall_ms,p->gpu.gate_wait_wall_ms,p->gpu.configure_wall_ms);
    probe_metrics_gap(&p->metrics,gap);
    if(result<0 || SDL_AtomicGet(&probe_gpu_error)){SDL_AtomicSet(&fatal_flag,1);SDL_AtomicSet(&quit_flag,1);}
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
 * their contexts and observe each consistent size pair through a mutex. */
static int SDLCALL resize_watch(void *userdata,SDL_Event *event) {
    ResizeWatch *watch=userdata;
    if(event->type!=SDL_WINDOWEVENT || SDL_ThreadID()!=watch->main_thread)return 1;
    int kind=event->window.event;
    if(kind!=SDL_WINDOWEVENT_RESIZED && kind!=SDL_WINDOWEVENT_SIZE_CHANGED && kind!=SDL_WINDOWEVENT_EXPOSED)return 1;
    for(int i=0;i<watch->count;i++)if(event->window.windowID==watch->probes[i].gpu_window_id) {
        if(kind==SDL_WINDOWEVENT_RESIZED || kind==SDL_WINDOWEVENT_SIZE_CHANGED) {
            SDL_AtomicSet(&resize_event_pending,1);
            if(!probe_size_set(watch->probes[i].mutex,&watch->probes[i].width,&watch->probes[i].height,&watch->probes[i].size_changed_at,event->window.data1,event->window.data2,SDL_GetTicks64())) {
                SDL_AtomicSet(&fatal_flag,1);SDL_AtomicSet(&quit_flag,1);
            }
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
    puts("present-probe.exe --serial|--parallel|--parallel-shared|--parallel-dx12 [1-8]\n"
         "Standalone FIFO diagnostic; close any window to exit.\n"
         "Compare the same count, monitor and window arrangement in both modes.");
}
int main(int argc,char **argv) {
    if(argc==2 && !strcmp(argv[1],"--help")){usage();return 0;}
    if(argc==2 && !strcmp(argv[1],"--diagnostic-log-test")){
        start_diagnostic_log();fprintf(stderr,"diagnostic log test\n");return 0;
    }
    ProbeMode mode=argc>=2?probe_mode_parse(argv[1]):PROBE_INVALID;
    if(argc<2 || argc>3 || mode==PROBE_INVALID){usage();return 2;}
    char *end=NULL;long count=argc==3?strtol(argv[2],&end,10):4;
    if((argc==3 && (!*argv[2] || *end)) || count<1 || count>MAX_WINDOWS){usage();return 2;}
    int parallel=probe_mode_parallel(mode),rc=1,initialized=0,restart_backend=0;
    probe_isolate_devices=probe_mode_isolated(mode);probe_use_dx12=probe_mode_dx12(mode);
    Probe p[MAX_WINDOWS]={0};
    start_diagnostic_log();
    fprintf(stderr,"present probe mode=%s windows=%ld devices=%s\n",argv[1],count,probe_isolate_devices?"isolated":"shared");
    SDL_SetMainReady();
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS|SDL_INIT_TIMER)!=0){fprintf(stderr,"SDL: %s\n",SDL_GetError());return 1;}
    for(int i=0;i<count;i++) {
        fprintf(stderr,"window %d: create\n",i+1);
        p[i].window=SDL_CreateWindow("FIFO present diagnostic",80+i*65,80+i*45,480,320,SDL_WINDOW_RESIZABLE|SDL_WINDOW_ALLOW_HIGHDPI);
        if(!p[i].window){fprintf(stderr,"window: %s\n",SDL_GetError());goto done;}
        p[i].mutex=SDL_CreateMutex();if(!p[i].mutex)goto done;
        fprintf(stderr,"window %d gpu=%p: opening instance, surface, adapter, device and pipeline\n",i+1,(void*)&p[i].gpu);
        if(!gpu_open(&p[i].gpu,p[i].window) || SDL_AtomicGet(&probe_gpu_error)){
            fprintf(stderr,"GPU initialization failed\n");SDL_AtomicSet(&fatal_flag,1);goto done;
        }
        fprintf(stderr,"window %d: GPU initialized\n",i+1);
        int w,h;SDL_GetWindowSize(p[i].window,&w,&h);
        if(!probe_size_set(p[i].mutex,&p[i].width,&p[i].height,&p[i].size_changed_at,w,h,SDL_GetTicks64()))goto done;
        SDL_AtomicSet(&p[i].active,1);
        p[i].gpu_window_id=SDL_GetWindowID(p[i].window);
        initialized++;
    }
    ResizeWatch watch={.probes=p,.count=(int)count,.parallel=parallel,.main_thread=SDL_ThreadID()};
    SDL_AddEventWatch(resize_watch,&watch);
    /* Candidate mitigation: avoid configuring several independent devices at
     * once at startup. After each has presented one frame, transfer ownership
     * to the workers; the normal parallel loop and resize remain unchanged. */
    if(probe_isolate_devices)for(int i=0;i<count;i++) {
        Uint64 start=SDL_GetTicks64();
        fprintf(stderr,"window %d: initial serial frame\n",i+1);
        while(!p[i].metrics.frames && !SDL_AtomicGet(&quit_flag) && SDL_GetTicks64()-start<5000)tick(&p[i]);
        if(!p[i].metrics.frames || SDL_AtomicGet(&quit_flag)) {
            fprintf(stderr,"window %d: initial frame failed or timed out\n",i+1);
            SDL_AtomicSet(&fatal_flag,1);goto done;
        }
    }
    if(parallel)for(int i=0;i<count;i++) {
        fprintf(stderr,"window %d: create worker\n",i+1);
        p[i].thread=SDL_CreateThread(worker,"present-probe",&p[i]);
        if(!p[i].thread){fprintf(stderr,"thread: %s\n",SDL_GetError());goto done;}
    }
    Uint64 last=SDL_GetTicks64();
    while(!SDL_AtomicGet(&quit_flag)) {
        SDL_Event e;
        while(SDL_PollEvent(&e)) {
            if(e.type==SDL_QUIT)SDL_AtomicSet(&quit_flag,1);
            if(e.type==SDL_KEYDOWN && !e.key.repeat) {
                if(parallel && e.key.keysym.sym==SDLK_F2) {
                    SDL_AtomicSet(&quiet_resize,0);
                    SDL_AtomicSet(&coalesce_resize,!SDL_AtomicGet(&coalesce_resize));
                }
                if(parallel && e.key.keysym.sym==SDLK_F3) {
                    SDL_AtomicSet(&coalesce_resize,0);
                    SDL_AtomicSet(&quiet_resize,!SDL_AtomicGet(&quiet_resize));
                }
                if(e.key.keysym.sym==SDLK_F4)SDL_AtomicSet(&show_intervals,!SDL_AtomicGet(&show_intervals));
#ifdef _WIN32
                /* Restart only after this process has released its GPU contexts. */
                if(parallel && e.key.keysym.sym==SDLK_F5){restart_backend=probe_use_dx12?1:2;SDL_AtomicSet(&quit_flag,1);}
#endif
            }
            if(e.type==SDL_WINDOWEVENT)for(int i=0;i<count;i++)if(e.window.windowID==SDL_GetWindowID(p[i].window)) {
                if(e.window.event==SDL_WINDOWEVENT_CLOSE)SDL_AtomicSet(&quit_flag,1);
                if(e.window.event==SDL_WINDOWEVENT_MINIMIZED)SDL_AtomicSet(&p[i].active,0);
                if(e.window.event==SDL_WINDOWEVENT_RESTORED || e.window.event==SDL_WINDOWEVENT_MAXIMIZED)SDL_AtomicSet(&p[i].active,1);
                int w,h;SDL_GetWindowSize(p[i].window,&w,&h);
                if(!probe_size_set(p[i].mutex,&p[i].width,&p[i].height,&p[i].size_changed_at,w,h,SDL_GetTicks64())){SDL_AtomicSet(&fatal_flag,1);SDL_AtomicSet(&quit_flag,1);}
            }
        }
        if(!parallel)for(int i=0;i<count && !SDL_AtomicGet(&quit_flag);i++)tick(&p[i]);
        Uint64 now=SDL_GetTicks64();
        if(now-last>=1000) {
            int saw_resize=SDL_AtomicSet(&resize_event_pending,0);
            for(int i=0;i<count;i++) {
                SDL_LockMutex(p[i].mutex);
                ProbeMetrics m=p[i].metrics;p[i].metrics=(ProbeMetrics){0};
                SDL_UnlockMutex(p[i].mutex);
                if(m.cfg_count){p[i].last_resize=m;p[i].last_resize_at=now;}
                const ProbeMetrics *resize=(p[i].last_resize_at && now-p[i].last_resize_at<=30000)?&p[i].last_resize:NULL;
                char info[96];
                if(resize)snprintf(info,sizeof(info),"RG%.1f C%.1f/%.1fx%llu",
                    resize->gate_max,resize->cfg_sum/(double)resize->cfg_count,resize->cfg_max,resize->cfg_count);
                else snprintf(info,sizeof(info),"R--");
                char title[256];const char *mode=parallel?(probe_use_dx12?(probe_software_adapter?"DCPU":SDL_AtomicGet(&quiet_resize)?"DD":SDL_AtomicGet(&coalesce_resize)?"DT":"D"):(probe_isolate_devices?(SDL_AtomicGet(&quiet_resize)?"ID":SDL_AtomicGet(&coalesce_resize)?"IT":"I"):(SDL_AtomicGet(&quiet_resize)?"PD":SDL_AtomicGet(&coalesce_resize)?"PT":"P"))):"S";
                double rate=(double)m.frames*1000.0/(double)(now-last);
                if(saw_resize) {
                    if(m.gap_count) {p[i].last_gap_resize=m;p[i].last_gap_resize_at=now;p[i].last_gap_resize_rate=rate;}
                    else p[i].last_gap_resize_at=0;
                }
                if(SDL_AtomicGet(&show_intervals)) {
                    int held=p[i].last_gap_resize_at && now-p[i].last_gap_resize_at<=30000;
                    const ProbeMetrics *gaps=held?&p[i].last_gap_resize:&m;
                    double displayed_rate=held?p[i].last_gap_resize_rate:rate;
                    double p95=probe_gap_p95_upper(gaps);char pct[24];
                    if(p95==-2)snprintf(pct,sizeof(pct),">=127.5");
                    else if(p95<0)snprintf(pct,sizeof(pct),"n/a");
                    else snprintf(pct,sizeof(pct),"<%.1f",p95);
                    if(gaps->gap_count)snprintf(title,sizeof(title),"%s%d %.1f/s gap%s avg/p95/max %.1f/%s/%.1fms n%llu R%llu E%llu",
                        mode,i+1,displayed_rate,held?"R":"",gaps->gap_sum/(double)gaps->gap_count,pct,gaps->gap_max,gaps->gap_count,gaps->retries,gaps->errors);
                    else snprintf(title,sizeof(title),"%s%d %.1f/s gap n/a R%llu E%llu",mode,i+1,rate,gaps->retries,gaps->errors);
                } else snprintf(title,sizeof(title),"%s%d %.1f/s A%.1f P%.1f G%.1f/%.1f %s R%llu E%llu",
                    mode,i+1,rate,m.acq_count?m.acq_sum/(double)m.acq_count:0.,m.pres_count?m.pres_sum/(double)m.pres_count:0.,
                    m.gate_count?m.gate_sum/(double)m.gate_count:0.,m.gate_max,info,m.retries,m.errors);
                SDL_SetWindowTitle(p[i].window,title);
            }
            last=now;
        }
        if(parallel)SDL_Delay(1);
    }
    rc=0;
done:
    if(initialized==(int)count) SDL_DelEventWatch(resize_watch,&watch);
    for(int i=0;i<initialized;i++)SDL_AtomicSet(&p[i].stop,1);
    for(int i=0;i<initialized;i++)if(p[i].thread)SDL_WaitThread(p[i].thread,NULL);
    if(SDL_AtomicGet(&fatal_flag))rc=1;
    for(int i=0;i<MAX_WINDOWS;i++) {
        gpu_close(&p[i].gpu);
        if(p[i].mutex)SDL_DestroyMutex(p[i].mutex);
        if(p[i].window)SDL_DestroyWindow(p[i].window);
    }
#ifdef _WIN32
    if(restart_backend && !SDL_AtomicGet(&fatal_flag)) {
        wchar_t exe[MAX_PATH],command[MAX_PATH+64];
        DWORD len=GetModuleFileNameW(NULL,exe,MAX_PATH);
        STARTUPINFOW si={0};PROCESS_INFORMATION pi={0};si.cb=sizeof(si);
        int n=(len && len<MAX_PATH)?swprintf_s(command,MAX_PATH+64,L"\"%ls\" %ls %ld",exe,restart_backend==2?L"--parallel-dx12":L"--parallel",count):-1;
        if(n<0 || !CreateProcessW(exe,command,NULL,NULL,FALSE,0,NULL,NULL,&si,&pi)) {
            fprintf(stderr,"backend restart failed: %lu\n",(unsigned long)GetLastError());
            SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR,"Present probe","Could not restart the test with the other backend.",NULL);rc=1;
        } else {CloseHandle(pi.hThread);CloseHandle(pi.hProcess);}
    }
#else
    (void)restart_backend;
#endif
    fprintf(stderr,"probe exit: %d\n",rc);
    SDL_Quit();return rc;
}
