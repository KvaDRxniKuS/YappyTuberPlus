/* Host lifecycle test with SDL dummy windows and fake GPU stage operations.
 * It does not create a GPU or validate WebGPU asynchronous failure behavior. */
#define HOST_WGPU
#include "sdl_host.c"
#include <assert.h>
static int surfaces,stages,commits,aborts,stage_fail,commit_fail,last_count;
void *surface_create(SDL_Window *w){(void)w;surfaces++;return malloc(1);}
void surface_destroy(void *p){assert(p);surfaces--;free(p);}
int surface_draw(void *c,SDL_Window *w,const float *p,uint32_t n){(void)c;(void)w;(void)p;(void)n;return 1;}
const char *surface_backend_label(void *c){(void)c;return "fake";}
void surface_reset_timings(void *c){(void)c;}
void surface_get_timings(void *c,double *a,double *p){(void)c;(void)a;(void)p;}
int surface_set_text(void *c,const uint8_t *p,uint32_t w,uint32_t h){(void)c;(void)p;(void)w;(void)h;return 1;}
int surface_set_panel_text(void *c,const uint8_t *p,uint32_t w,uint32_t h){(void)c;(void)p;(void)w;(void)h;return 1;}
void surface_panel_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
void surface_text_position(void *c,int x,int y,int w,int h){(void)c;(void)x;(void)y;(void)w;(void)h;}
void *surface_stage_project(void *const *contexts,uint32_t count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    (void)images;(void)image_count;(void)draws;(void)order;(void)draw_count;(void)points;(void)point_count;(void)revision;(void)frame_revision;
    last_count=(int)count;for(uint32_t i=0;i<count;i++)assert(contexts[i]);if(stage_fail)return NULL;stages++;return malloc(1);
}
int surface_commit_staged_project(void *p){assert(p);if(commit_fail)return 0;commits++;free(p);return 1;}
void surface_abort_staged_project(void *p){assert(p);aborts++;free(p);}
int surface_project(void *c,const ProjectImageInput *p,uint32_t n,uint64_t r,const ProjectDraw *d,uint32_t dn){(void)c;(void)p;(void)n;(void)r;(void)d;(void)dn;return 1;}
int surface_project_order(void *c,const uint32_t *p,uint32_t n,uint64_t r){(void)c;(void)p;(void)n;(void)r;return 1;}
int surface_project_masks(void *c,const ProjectMaskUpdate *p,uint32_t n,uint64_t r){(void)c;(void)p;(void)n;(void)r;return 1;}
int surface_project_frame(void *c,const float *p,uint32_t n,uint64_t r,const float *t){(void)c;(void)p;(void)n;(void)r;(void)t;return 1;}
int surface_fixture_frame(void *c,const float *p,uint32_t n,uint64_t r,const float *t){(void)c;(void)p;(void)n;(void)r;(void)t;return 1;}
int surface_fixture_textures(void *c,const uint8_t *p,size_t n,int e){(void)c;(void)p;(void)n;(void)e;return 1;}
void surface_scene_clip(void *c,uint32_t a,uint32_t b,int x,int y,int w,int h){(void)c;(void)a;(void)b;(void)x;(void)y;(void)w;(void)h;}
static uint64_t stage(void){return host_stage_project_gpu(NULL,0,NULL,NULL,0,NULL,0,1,1);}
int main(void){
    SDL_SetMainReady();SDL_setenv("SDL_VIDEODRIVER","dummy",1);assert(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)==0);
    uint32_t a=new_window("a",0,0),b=new_window("b",0,0);assert(a&&b&&surfaces==2);
    uint64_t x=stage();assert(x&&last_count==2&&stages==1);assert(!stage());assert(!host_abort_project_gpu(x+1));
    uint32_t c=new_window("c",0,0);assert(c&&aborts==1&&surfaces==3);assert(!host_commit_project_gpu(x));
    uint64_t y=stage();assert(y>x&&last_count==3);commit_fail=1;assert(!host_commit_project_gpu(y));assert(aborts==2&&!host_commit_project_gpu(y));commit_fail=0;
    uint64_t z=stage();assert(z>y&&host_commit_project_gpu(z));assert(commits==1&&!host_abort_project_gpu(z));
    stage_fail=1;assert(!stage());stage_fail=0;uint64_t k=stage();assert(k>z);host_destroy_window(b);assert(aborts==3&&surfaces==2&&!host_commit_project_gpu(k));
    k=stage();assert(k&&last_count==2);host_close();assert(aborts==4&&surfaces==0&&!host_commit_project_gpu(k));return 0;
}
