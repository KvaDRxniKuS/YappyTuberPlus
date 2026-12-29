/* Host lifecycle test with SDL dummy windows and fake GPU stage operations.
 * It does not create a GPU or validate WebGPU asynchronous failure behavior. */
#define HOST_WGPU
#include "sdl_host.c"
#include <assert.h>
static int surfaces,stages,commits,aborts,stage_fail,commit_fail,last_count,forgotten,checking_close;
static int panel_uploads,panel_fail,panel_inside,panel_outside,popup_uploads,popup_fail;
static int text_uploads,text_lines;
static int project_order_writes,project_frame_writes,project_mask_writes;
static void *expected_window_surfaces[3];static int expected_window_count=2,window_stage_calls;
#ifdef HOST_STAGE_RUST_TEST
#include "gpu_fault_signal.h"
/* Fake-device policy only. Never reset: a real callback could arrive late. */
static NativeGpuFaultSignal fake_fault;
#endif
#ifdef HOST_STAGE_RUST_TEST
static const ProjectDraw *active_draws;
static const uint32_t *active_order;
static uint32_t active_count;
static int active_valid(void){
    if(!active_count)return 1;
    if(!active_draws||!active_order)return 0;
    for(uint32_t i=0;i<active_count;i++)if(active_order[i]>=active_count||!active_draws[i].count)return 0;
    return 1;
}
#endif
typedef struct {const ProjectDraw *draws;const uint32_t *order;uint32_t draw_count;} FakeCandidate;
void *surface_create(SDL_Window *w){(void)w;surfaces++;return malloc(1);}
void surface_destroy(void *p){assert(p);
    if(checking_close)assert(forgotten==5 && aborts==5);
#ifdef HOST_STAGE_RUST_TEST
    assert(active_valid());
#endif
    surfaces--;free(p);
#ifdef HOST_STAGE_RUST_TEST
    if(!surfaces){active_draws=NULL;active_order=NULL;active_count=0;}
#endif
}
int surface_draw(void *c,SDL_Window *w,const float *p,uint32_t n){(void)c;(void)w;(void)p;(void)n;return 1;}
const char *surface_backend_label(void *c){(void)c;return "fake";}
void surface_reset_timings(void *c){(void)c;}
void surface_get_timings(void *c,double *a,double *p){(void)c;(void)a;(void)p;}
int surface_set_text(void *c,const uint8_t *p,uint32_t w,uint32_t h){
    (void)c;text_uploads++;text_lines=0;
    if(p && w && h){for(uint32_t row=0;row<h;row+=24){int painted=0;uint32_t end=row+24<h?row+24:h;for(uint32_t y=row;y<end&&!painted;y++)for(uint32_t x=0;x<w;x++)if(p[((size_t)y*w+x)*4+3]){painted=1;break;}text_lines+=painted;}}
    return 1;
}
int surface_set_panel_text(void *c,const uint8_t *p,uint32_t w,uint32_t h){
    (void)c;panel_uploads++;if(panel_fail)return 0;panel_inside=panel_outside=0;
    for(uint32_t y=0;y<h;y++)for(uint32_t x=0;x<w;x++)if(p[((size_t)y*w+x)*4+3]){
        if((x>=5&&x<17&&y>=2&&y<22)||(x>=35&&x<45&&y>=2&&y<22))panel_inside++;
        else panel_outside++;
    }return 1;
}
int surface_set_popup_text(void *c,const uint8_t *p,uint32_t w,uint32_t h){(void)c;(void)p;(void)w;(void)h;popup_uploads++;return !popup_fail;}
void surface_popup_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
void surface_panel_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
void surface_panel_span_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
void surface_text_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
const char *surface_stage_reject_where(void){return "stub:0";}
void *surface_stage_project(void *const *contexts,uint32_t count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    last_count=(int)count;for(uint32_t i=0;i<count;i++)assert(contexts[i]);if(stage_fail)return NULL;
#ifdef HOST_STAGE_RUST_TEST
    if(native_gpu_fault_read(&fake_fault)!=NATIVE_GPU_HEALTHY)return NULL;
#endif
    if(draw_count){
        assert(images&&image_count&&draws&&order&&points&&point_count&&revision&&frame_revision);
        for(uint32_t i=0;i<image_count;i++)assert(images[i].rgba&&images[i].width&&images[i].height);
        for(uint32_t i=0;i<draw_count;i++)assert(order[i]<draw_count&&draws[i].image<image_count&&draws[i].mask<image_count&&draws[i].first+draws[i].count<=point_count);
    }
    FakeCandidate *candidate=malloc(sizeof(*candidate));assert(candidate);candidate->draws=draws;candidate->order=order;candidate->draw_count=draw_count;stages++;return candidate;
}
void *surface_stage_project_windows(void *const *contexts,uint32_t count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const ProjectWindowInput *inputs,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    assert(count==(uint32_t)expected_window_count&&count>=2&&count<=3);
    assert(inputs);for(uint32_t i=0;i<count;i++){assert(contexts[i]==expected_window_surfaces[i]&&inputs[i].points&&inputs[i].transform);}
#ifdef HOST_STAGE_RUST_TEST
    for(uint32_t i=0;i<count;i++){assert(inputs[i].mask_count==1&&inputs[i].masks);assert(inputs[0].masks[0].index==inputs[i].masks[0].index);for(uint32_t j=0;j<i;j++)assert(inputs[i].masks[0].rgba!=inputs[j].masks[0].rgba);}
#else
    assert(inputs[0].points[0]==10.f&&inputs[1].points[0]==20.f);
#endif
    window_stage_calls++;
    return surface_stage_project(contexts,count,images,image_count,draws,order,draw_count,inputs[0].points,point_count,revision,frame_revision);
}
int surface_commit_staged_project(void *p){assert(p);if(commit_fail)return 0;
#ifdef HOST_STAGE_RUST_TEST
    if(native_gpu_fault_read(&fake_fault)!=NATIVE_GPU_HEALTHY)return 0;
#endif
#ifdef HOST_STAGE_RUST_TEST
    FakeCandidate *candidate=p;assert(active_valid());active_draws=candidate->draws;active_order=candidate->order;active_count=candidate->draw_count;assert(active_valid());
#endif
    commits++;free(p);return 1;
}
void surface_abort_staged_project(void *p){assert(p);FakeCandidate *c=p;
    if(c->draw_count){assert(c->draws&&c->order);for(uint32_t i=0;i<c->draw_count;i++)assert(c->order[i]<c->draw_count&&c->draws[i].count>0);}
    aborts++;free(p);
}
void surface_forget_project(void *c){assert(c);if(checking_close)assert(aborts==5);forgotten++;
#ifdef HOST_STAGE_RUST_TEST
    assert(active_valid());active_draws=NULL;active_order=NULL;active_count=0;
#endif
}
int surface_prepare_project(void *c){return c!=NULL;}
int surface_project(void *c,const ProjectImageInput *p,uint32_t n,uint64_t r,const ProjectDraw *d,uint32_t dn){(void)c;(void)p;(void)n;(void)r;(void)d;(void)dn;return 1;}
int surface_project_order(void *c,const uint32_t *p,uint32_t n,uint64_t r){(void)c;(void)p;(void)n;(void)r;project_order_writes++;return 1;}
int surface_project_masks(void *c,const ProjectMaskUpdate *p,uint32_t n,uint64_t r){(void)c;(void)p;(void)n;(void)r;project_mask_writes++;return 1;}
int surface_project_frame(void *c,const float *p,uint32_t n,uint64_t r,const float *t){(void)c;(void)p;(void)n;(void)r;(void)t;project_frame_writes++;return 1;}
int surface_fixture_frame(void *c,const float *p,uint32_t n,uint64_t r,const float *t){(void)c;(void)p;(void)n;(void)r;(void)t;return 1;}
int surface_fixture_textures(void *c,const uint8_t *p,size_t n,int e){(void)c;(void)p;(void)n;(void)e;return 1;}
void surface_ui_overlay(void *c,uint32_t n){(void)c;(void)n;}
void surface_scene_clip(void *c,uint32_t a,uint32_t b,int x,int y,int w,int h){(void)c;(void)a;(void)b;(void)x;(void)y;(void)w;(void)h;}
#ifdef HOST_STAGE_RUST_TEST
void test_rust_reset_project_writes(void){project_order_writes=project_frame_writes=project_mask_writes=0;}
int test_rust_project_writes(void){return project_order_writes+project_frame_writes+project_mask_writes;}
int test_rust_inject_gpu_fault(void){WGPUStringView msg={0};native_gpu_fault_uncaptured(NULL,WGPUErrorType_Validation,msg,&fake_fault,NULL);return native_gpu_fault_read(&fake_fault);}
int test_rust_host_start(void){
    if(windows || surfaces)return 0;stages=commits=aborts=stage_fail=commit_fail=last_count=forgotten=checking_close=0;text_uploads=text_lines=0;
    SDL_SetMainReady();SDL_setenv("SDL_VIDEODRIVER","dummy",1);if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0)return 0;return new_window("a",0,0)&&new_window("b",0,0);
}
int test_rust_expect_window_order(uint32_t *ids){
    if(!ids||!windows||!windows->next||windows->next->next)return 0;
    ids[0]=windows->next->id;ids[1]=windows->id;expected_window_surfaces[0]=windows->next->surface;expected_window_surfaces[1]=windows->surface;expected_window_count=2;return 1;
}
int test_rust_expect_extra_window(uint32_t id){WindowSlot *w=find_window(id);if(!w||!w->surface||expected_window_count!=2)return 0;expected_window_surfaces[2]=w->surface;expected_window_count=3;return 1;}
void test_rust_reset_stage_counters(void){assert(!host_project_stage.candidate&&!active_count);stages=commits=aborts=forgotten=last_count=window_stage_calls=0;}
int test_rust_text_uploads(void){return text_uploads;}
int test_rust_text_lines(void){return text_lines;}
uint32_t test_rust_host_add(void){return new_window("c",0,0);}
uint32_t test_rust_selected_id(void){return selected?selected->id:0;}
int test_rust_panel_spans(void){
    if(!selected || font || ttf_initialized || TTF_Init()!=0)return 0;ttf_initialized=1;
    const char *windir=SDL_getenv("WINDIR");char path[1024];if(!windir || SDL_snprintf(path,sizeof(path),"%s\\Fonts\\arial.ttf",windir)<0)return 0;
    font=TTF_OpenFont(path,18);if(!font)return 0;panel_uploads=panel_fail=popup_uploads=popup_fail=0;
    HostPanelSpan spans[2]={{"MMMM",5,2,12,20,255,0,0,255,0,0},{"WWWW",35,2,10,20,0,255,0,255,0,0}};
    if(!host_panel_spans(spans,2,0,0,64,24) || panel_uploads!=1 || panel_inside<=0 || panel_outside!=0)return 0;
    if(!host_panel_spans(spans,2,3,4,64,24) || panel_uploads!=1)return 0;
    spans[0].x=6;panel_fail=1;if(host_panel_spans(spans,2,0,0,64,24) || panel_uploads!=2)return 0;
    panel_fail=0;spans[0].x=5;if(!host_panel_spans(spans,2,0,0,64,24) || panel_uploads!=2)return 0;
    spans[0].x=6;if(!host_panel_spans(spans,2,0,0,64,24) || panel_uploads!=3)return 0;
    if(host_panel_spans(spans,257,0,0,64,24) || host_panel_spans(spans,2,0,0,4097,24))return 0;
    if(!host_panel_text("legacy",0,0,64,24,20) || panel_uploads!=4)return 0;
    if(!host_panel_spans(spans,2,0,0,64,24) || panel_uploads!=5)return 0;
    if(!host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=1||panel_uploads!=5)return 0;
    if(!host_popup_spans(spans,2,1,1,64,24)||popup_uploads!=1)return 0;
    spans[0].x=7;popup_fail=1;if(host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=2)return 0;
    popup_fail=0;spans[0].x=6;if(!host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=2)return 0;
    if(!host_panel_spans(spans,2,0,0,64,24)||panel_uploads!=5)return 0;
    host_popup_hide();if(!host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=2)return 0;
    /* Origin offsets participate in the full cache key independently of the
     * clipping rectangle; reject pathological coordinates before upload. */
    spans[0].dx=-4;spans[0].dy=-3;if(!host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=3)return 0;
    if(!host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=3)return 0;
    spans[0].dx=-8193;if(host_popup_spans(spans,2,0,0,64,24)||popup_uploads!=3)return 0;
    return 1;
}
int test_rust_push_inspector_key(int enter,int repeat){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=enter?SDLK_RETURN:SDLK_ESCAPE;e.key.repeat=(Uint8)repeat;return SDL_PushEvent(&e)==1;}
int test_rust_push_inspector_clipboard(int paste){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=paste?SDLK_v:SDLK_c;e.key.keysym.mod=KMOD_CTRL;return SDL_PushEvent(&e)==1;}
int test_rust_push_inspector_history(int redo,int shift){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=redo?SDLK_y:SDLK_z;e.key.keysym.mod=(SDL_Keymod)(KMOD_CTRL|(shift?KMOD_SHIFT:0));return SDL_PushEvent(&e)==1;}
int test_rust_push_copy_key(int repeat){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=SDLK_s;e.key.keysym.mod=(SDL_Keymod)(KMOD_CTRL|KMOD_SHIFT);e.key.repeat=(Uint8)repeat;return SDL_PushEvent(&e)==1;}
int test_rust_push_inspector_navigation(int key,int shift){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=key==0?SDLK_HOME:key==1?SDLK_END:key==2?SDLK_a:key==3?SDLK_UP:SDLK_DOWN;e.key.keysym.mod=(SDL_Keymod)((shift?KMOD_SHIFT:0)|(key==2?KMOD_CTRL:0));return SDL_PushEvent(&e)==1;}
void test_rust_host_end(void){host_close();}
void test_rust_stage_fail(int fail){stage_fail=fail;}
void test_rust_commit_fail(int fail){commit_fail=fail;}
int test_rust_commit_count(void){return commits;}
int test_rust_active_valid(void){return active_valid();}
int test_rust_active_count(void){return (int)active_count;}
int test_rust_forgotten(void){return forgotten;}
int test_rust_stage_count(void){return stages;}
int test_rust_abort_count(void){return aborts;}
int test_rust_window_count(void){return last_count;}
int test_rust_surface_count(void){return surfaces;}
#else
static uint64_t stage(void){return host_stage_project_gpu(NULL,0,NULL,NULL,0,NULL,0,1,1);}
int main(void){
    SDL_SetMainReady();SDL_setenv("SDL_VIDEODRIVER","dummy",1);assert(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)==0);
    uint32_t a=new_window("a",0,0),b=new_window("b",0,0);assert(a&&b&&surfaces==2);
    /* Reverse the host list order: inputs follow explicit IDs, not SDL list
       order. Incomplete, duplicate and resized views must fail closed. */
    float pa[24]={10},pb[24]={20},transform[4]={1,1,0,0};HostWindowProjectInput views[2]={{a,800,600,{NULL,0,pa,transform}},{b,800,600,{NULL,0,pb,transform}}};
    expected_window_surfaces[0]=find_window(a)->surface;expected_window_surfaces[1]=find_window(b)->surface;
    assert(!host_stage_project_windows(NULL,0,NULL,NULL,0,views,1,3,1,1));
    views[1].id=a;assert(!host_stage_project_windows(NULL,0,NULL,NULL,0,views,2,3,1,1));views[1].id=b;
    views[1].width=799;assert(!host_stage_project_windows(NULL,0,NULL,NULL,0,views,2,3,1,1));views[1].width=800;
    assert(window_stage_calls==0);
    assert(host_prepare_project_windows());
    uint64_t q=host_stage_project_windows(NULL,0,NULL,NULL,0,views,2,3,1,1);assert(q&&window_stage_calls==1&&host_project_gpu_pending(q));assert(!host_prepare_project_windows());
    assert(!host_commit_project_gpu(q+1)&&host_project_gpu_pending(q));
    SDL_SetWindowSize(find_window(b)->window,640,480);assert(!host_commit_project_gpu(q)&&!host_project_gpu_pending(q)&&aborts==1&&commits==0);
    SDL_SetWindowSize(find_window(b)->window,800,600);
    q=host_stage_project_windows(NULL,0,NULL,NULL,0,views,2,3,1,1);assert(q&&host_commit_project_gpu(q)&&commits==1);
    q=host_stage_project_windows(NULL,0,NULL,NULL,0,views,2,3,1,1);assert(q&&host_abort_project_gpu(q)&&aborts==2);
    stages=commits=aborts=0;
    uint64_t x=stage();assert(x&&last_count==2&&stages==1);assert(!stage());assert(!host_abort_project_gpu(x+1));
    uint32_t c=new_window("c",0,0);assert(c&&aborts==1&&surfaces==3);assert(!host_commit_project_gpu(x));
    uint64_t y=stage();assert(y>x&&last_count==3);commit_fail=1;assert(!host_commit_project_gpu(y));assert(aborts==2&&!host_commit_project_gpu(y));commit_fail=0;
    uint64_t z=stage();assert(z>y&&host_commit_project_gpu(z));assert(commits==1&&!host_abort_project_gpu(z));
    stage_fail=1;assert(!stage());stage_fail=0;uint64_t k=stage();assert(k>z);host_forget_project_gpu();assert(forgotten==3&&aborts==3&&!host_commit_project_gpu(k));
    k=stage();assert(k>z);host_destroy_window(b);assert(aborts==4&&surfaces==2&&!host_commit_project_gpu(k));
    k=stage();assert(k&&last_count==2);checking_close=1;host_close();assert(forgotten==5&&aborts==5&&surfaces==0&&!host_commit_project_gpu(k));return 0;
}

#endif

/* Queue duplicate close notifications and an unrelated event to check the
 * cancelled confirmation removes only the former. */
int test_rust_queue_duplicate_close(void){
    SDL_Event e;SDL_zero(e);e.type=SDL_QUIT;if(SDL_PushEvent(&e)!=1)return 0;
    SDL_zero(e);e.type=SDL_WINDOWEVENT;e.window.windowID=selected->id;e.window.event=SDL_WINDOWEVENT_CLOSE;if(SDL_PushEvent(&e)!=1)return 0;
    SDL_zero(e);e.type=SDL_USEREVENT;return SDL_PushEvent(&e)==1;
}
int test_rust_close_queue_filtered(void){
    SDL_Event events[128];int n=SDL_PeepEvents(events,128,SDL_PEEKEVENT,SDL_WINDOWEVENT,SDL_WINDOWEVENT);
    int ok=n>=0&&!SDL_HasEvent(SDL_QUIT)&&SDL_HasEvent(SDL_USEREVENT);
    for(int i=0;i<n;i++)if(events[i].window.event==SDL_WINDOWEVENT_CLOSE&&events[i].window.windowID==selected->id)ok=0;
    SDL_FlushEvent(SDL_USEREVENT);return ok;
}
int test_rust_push_focus_event(int which){
    SDL_Event e;SDL_zero(e);e.type=SDL_WINDOWEVENT;e.window.windowID=selected->id;
    e.window.event=which==0?SDL_WINDOWEVENT_FOCUS_LOST:which==1?SDL_WINDOWEVENT_FOCUS_GAINED:SDL_WINDOWEVENT_LEAVE;
    return SDL_PushEvent(&e)==1;
}
int test_rust_push_manual_key(int which,int shift,int ctrl,int repeat){
    SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;
    e.key.keysym.sym=which==3?SDLK_F3:which==4?SDLK_F4:(which==0||which==1)?SDLK_PAGEUP:SDLK_PAGEDOWN;
    e.key.keysym.mod=(SDL_Keymod)((shift?KMOD_SHIFT:0)|(ctrl?KMOD_CTRL:0));e.key.repeat=(Uint8)repeat;
    return SDL_PushEvent(&e)==1;
}

int test_rust_push_manual_panel(void){SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=SDLK_m;e.key.keysym.mod=KMOD_CTRL;return SDL_PushEvent(&e)==1;}
