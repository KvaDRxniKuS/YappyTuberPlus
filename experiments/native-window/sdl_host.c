/* SDL2 window/event adapter for an isolated Rust UI prototype, not production. */
#include <SDL.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int kind, x, y, width, height; uint32_t window_id; char text[32]; int start,length,shift; } HostEvent;
typedef struct WindowSlot {
    SDL_Window *window; SDL_Renderer *renderer; void *surface;
    Uint32 id; int captured; struct WindowSlot *next;
} WindowSlot;
static WindowSlot *windows, *selected;
static Uint32 text_owner;
#ifdef HOST_WGPU
void *surface_create(SDL_Window *window);
int surface_draw(void *ctx, SDL_Window *window, const float *vertices, uint32_t count);
void surface_destroy(void *ctx);
int host_gpu_draw(const float *vertices, uint32_t count) {return surface_draw(selected->surface,selected->window,vertices,count);}
#endif
static WindowSlot *find_window(Uint32 id) {
    for(WindowSlot *p=windows;p;p=p->next)if(p->id==id)return p;
    return NULL;
}
static void free_window(WindowSlot *p) {
#ifdef HOST_WGPU
    if(p->surface)surface_destroy(p->surface);
#endif
    if(p->renderer)SDL_DestroyRenderer(p->renderer);
    if(p->window)SDL_DestroyWindow(p->window);
    free(p);
}
static Uint32 new_window(const char *title) {
    WindowSlot *p=calloc(1,sizeof(*p));if(!p)return 0;
    p->window=SDL_CreateWindow(title,SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED,800,600,SDL_WINDOW_RESIZABLE);
    if(!p->window)goto fail;
    p->id=SDL_GetWindowID(p->window);if(!p->id)goto fail;
#ifdef HOST_WGPU
    p->surface=surface_create(p->window);
    if(!p->surface){fprintf(stderr,"wgpu surface unavailable; no automatic fallback\n");goto fail;}
#else
    p->renderer=SDL_CreateRenderer(p->window,-1,SDL_RENDERER_SOFTWARE);if(!p->renderer)goto fail;
#endif
    p->next=windows;windows=p;selected=p;return p->id;
fail:
    fprintf(stderr,"SDL window initialization: %s\n",SDL_GetError());free_window(p);return 0;
}
uint32_t host_open(void) {
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0){fprintf(stderr,"SDL initialization: %s\n",SDL_GetError());return 0;}
    return new_window("YappyTuberPlus - native UI experiment");
}
uint32_t host_open_child(void) {return new_window("YappyTuberPlus - second view experiment");}
int host_select(uint32_t id) {WindowSlot *p=find_window(id);if(!p)return 0;selected=p;return 1;}
void host_hide(void) {SDL_HideWindow(selected->window);}
void host_show(void) {SDL_ShowWindow(selected->window);SDL_RaiseWindow(selected->window);}
void host_close(void) {
    while(windows){WindowSlot *next=windows->next;free_window(windows);windows=next;}
    selected=NULL;text_owner=0;SDL_Quit();
}
void host_size(int *w,int *h) {SDL_GetWindowSize(selected->window,w,h);}
/* Events carry their window identity; routing and per-window capture live in Rust. */
int host_event(HostEvent *out,int timeout) {
    SDL_Event e;if(!SDL_WaitEventTimeout(&e,timeout))return 0;
    memset(out,0,sizeof(*out));
    if(e.type==SDL_QUIT){out->kind=1;return 1;}
    Uint32 id=0;
    if(e.type==SDL_WINDOWEVENT)id=e.window.windowID;
    else if(e.type==SDL_MOUSEBUTTONDOWN || e.type==SDL_MOUSEBUTTONUP)id=e.button.windowID;
    else if(e.type==SDL_MOUSEMOTION)id=e.motion.windowID;
    else if(e.type==SDL_KEYDOWN)id=e.key.windowID;
    else if(e.type==SDL_TEXTINPUT)id=e.text.windowID;
    else if(e.type==SDL_TEXTEDITING)id=e.edit.windowID;
    WindowSlot *p=find_window(id);if(!p)return 1;
    out->window_id=id;
    if(e.type==SDL_WINDOWEVENT) {
        if(e.window.event==SDL_WINDOWEVENT_CLOSE)out->kind=1;
        else if(e.window.event==SDL_WINDOWEVENT_SIZE_CHANGED || e.window.event==SDL_WINDOWEVENT_EXPOSED)out->kind=2;
        else if(e.window.event==SDL_WINDOWEVENT_FOCUS_LOST || (e.window.event==SDL_WINDOWEVENT_LEAVE && !p->captured))out->kind=6;
        else if(e.window.event==SDL_WINDOWEVENT_MINIMIZED)out->kind=7;
        else if(e.window.event==SDL_WINDOWEVENT_RESTORED || e.window.event==SDL_WINDOWEVENT_MAXIMIZED)out->kind=8;
    } else if(e.type==SDL_MOUSEBUTTONDOWN && e.button.button==SDL_BUTTON_LEFT) {
        out->kind=3;out->x=e.button.x;out->y=e.button.y;
    } else if(e.type==SDL_MOUSEMOTION) {
        out->kind=4;out->x=e.motion.x;out->y=e.motion.y;
    } else if(e.type==SDL_MOUSEBUTTONUP && e.button.button==SDL_BUTTON_LEFT) {
        out->kind=5;out->x=e.button.x;out->y=e.button.y;
    } else if(e.type==SDL_KEYDOWN) {
        out->shift=(e.key.keysym.mod & KMOD_SHIFT)!=0;
        if(!e.key.repeat && e.key.keysym.sym==SDLK_n && (e.key.keysym.mod & KMOD_CTRL))out->kind=9;
        else if(e.key.keysym.sym==SDLK_LEFT)out->kind=12;
        else if(e.key.keysym.sym==SDLK_RIGHT)out->kind=13;
        else if(e.key.keysym.sym==SDLK_BACKSPACE)out->kind=14;
        else if(e.key.keysym.sym==SDLK_DELETE)out->kind=15;
    } else if(e.type==SDL_TEXTINPUT) {out->kind=10;memcpy(out->text,e.text.text,sizeof(out->text));}
    else if(e.type==SDL_TEXTEDITING) {out->kind=11;memcpy(out->text,e.edit.text,sizeof(out->text));out->start=e.edit.start;out->length=e.edit.length;}
    return 1;
}
void host_text_focus(int enabled) {
    if(enabled) {SDL_Rect rect={8,8,200,32};text_owner=selected->id;SDL_SetTextInputRect(&rect);SDL_StartTextInput();}
    else if(selected && text_owner==selected->id) {SDL_StopTextInput();text_owner=0;}
}
int host_capture(int enabled) {
    if(SDL_CaptureMouse(enabled?SDL_TRUE:SDL_FALSE)==0){selected->captured=enabled;return 1;}
    selected->captured=0;if(enabled)fprintf(stderr,"SDL mouse capture unavailable: %s\n",SDL_GetError());return 0;
}
int host_begin(int w,int h) {
    if(SDL_RenderSetLogicalSize(selected->renderer,w,h)<0)return 0;
    SDL_SetRenderDrawColor(selected->renderer,30,33,40,255);return SDL_RenderClear(selected->renderer)==0;
}
int host_rect(float x,float y,float w,float h,uint8_t r,uint8_t g,uint8_t b) {
    SDL_FRect rect={x,y,w,h};SDL_SetRenderDrawColor(selected->renderer,r,g,b,255);
    return SDL_RenderFillRectF(selected->renderer,&rect)==0;
}
void host_present(void) {SDL_RenderPresent(selected->renderer);}
int host_pixel(int x,int y,uint8_t *rgba) {
    SDL_Rect area={x,y,1,1};return SDL_RenderReadPixels(selected->renderer,&area,SDL_PIXELFORMAT_RGBA32,rgba,4)==0;
}
int host_test_mouse(int kind,int x,int y) {
    SDL_Event e;SDL_zero(e);
    if(kind==4){e.type=SDL_MOUSEMOTION;e.motion.windowID=selected->id;e.motion.x=x;e.motion.y=y;}
    else {e.type=kind==3?SDL_MOUSEBUTTONDOWN:SDL_MOUSEBUTTONUP;e.button.windowID=selected->id;
        e.button.button=SDL_BUTTON_LEFT;e.button.x=x;e.button.y=y;}
    return SDL_PushEvent(&e)==1;
}
int host_test_focus_lost(void) {
    SDL_Event e;SDL_zero(e);e.type=SDL_WINDOWEVENT;e.window.windowID=selected->id;
    e.window.event=SDL_WINDOWEVENT_FOCUS_LOST;return SDL_PushEvent(&e)==1;
}
void host_test_resize(int width,int height) {SDL_SetWindowSize(selected->window,width,height);}
int host_test_key_n(void) {
    SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=SDLK_n;e.key.keysym.mod=KMOD_CTRL;
    return SDL_PushEvent(&e)==1;
}
int host_test_close(void) {
    SDL_Event e;SDL_zero(e);e.type=SDL_WINDOWEVENT;e.window.windowID=selected->id;e.window.event=SDL_WINDOWEVENT_CLOSE;
    return SDL_PushEvent(&e)==1;
}

int host_test_text(const char *text,int editing,int start,int length) {
    SDL_Event e;SDL_zero(e);
    if(editing) {e.type=SDL_TEXTEDITING;e.edit.windowID=selected->id;SDL_strlcpy(e.edit.text,text,sizeof(e.edit.text));e.edit.start=start;e.edit.length=length;}
    else {e.type=SDL_TEXTINPUT;e.text.windowID=selected->id;SDL_strlcpy(e.text.text,text,sizeof(e.text.text));}
    return SDL_PushEvent(&e)==1;
}
int host_test_backspace(void) {
    SDL_Event e;SDL_zero(e);e.type=SDL_KEYDOWN;e.key.windowID=selected->id;e.key.keysym.sym=SDLK_BACKSPACE;return SDL_PushEvent(&e)==1;
}
