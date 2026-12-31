/* SDL2 window/event adapter for an isolated Rust UI prototype, not production. */
#include <SDL.h>
#include <SDL_ttf.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#if defined(HOST_WGPU) && defined(_WIN32)
#include <windows.h>
#include <commdlg.h>
#include <SDL_syswm.h>
#endif

typedef struct { int kind, x, y, width, height; uint32_t window_id; char text[32]; int start,length,shift; } HostEvent;
typedef struct WindowSlot {
    SDL_Window *window; SDL_Renderer *renderer; void *surface;
    SDL_Texture *text_texture; char *text_cache,*panel_cache; unsigned char *panel_spans_key,*popup_spans_key; size_t panel_spans_key_len,popup_spans_key_len;
    int text_width,text_height,panel_width,panel_height,text_mode;
    Uint32 id; int captured; struct WindowSlot *next;
} WindowSlot;
static WindowSlot *windows, *selected;
static Uint32 text_owner;static int test_fail_next_window;
static TTF_Font *font;static int ttf_initialized;static uint64_t measure_count,raster_count;
#ifdef HOST_WGPU
void *surface_create(SDL_Window *window);
int surface_draw(void *ctx, SDL_Window *window, const float *vertices, uint32_t count);
void surface_destroy(void *ctx);
const char *surface_backend_label(void *ctx);
const char *host_gpu_backend(void) {return surface_backend_label(selected?selected->surface:NULL);}
void surface_reset_timings(void *ctx);
void surface_get_timings(void *ctx,double *acquire,double *present);
void host_gpu_reset_timings(void) {if(selected)surface_reset_timings(selected->surface);}
void host_gpu_timings(double *acquire,double *present) {surface_get_timings(selected?selected->surface:NULL,acquire,present);}
int surface_set_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height);
int surface_set_panel_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height);
int surface_set_popup_text(void *ctx,const uint8_t *rgba,uint32_t width,uint32_t height);
void surface_popup_position(void *ctx,int x,int y,int w,int h);
void surface_panel_position(void *ctx,int x,int y,int w,int h);
void surface_panel_span_position(void *ctx,int x,int y,int w,int h);
void surface_text_position(void *ctx,int x,int y,int w,int h);
const char *surface_stage_reject_where(void);
/* Dialog runs only in response to explicit user input, on the SDL thread. */
int host_choose_project(char *out,int cap) {
    if(!out || cap<=0 || !selected)return -1;
#ifdef _WIN32
    WCHAR path[32768]={0};SDL_SysWMinfo info;SDL_VERSION(&info.version);
    if(!SDL_GetWindowWMInfo(selected->window,&info) || info.subsystem!=SDL_SYSWM_WINDOWS)return -1;
    OPENFILENAMEW dialog={0};dialog.lStructSize=sizeof(dialog);dialog.hwndOwner=info.info.win.window;
    dialog.lpstrFilter=L"Yappy projects (*.yappy.json)\0*.yappy.json\0JSON (*.json)\0*.json\0All files (*.*)\0*.*\0\0";
    dialog.lpstrFile=path;dialog.nMaxFile=(DWORD)(sizeof(path)/sizeof(path[0]));
    dialog.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
    if(!GetOpenFileNameW(&dialog))return CommDlgExtendedError()? -1:0;
    return WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,path,-1,out,cap,NULL,NULL)>0 ? 1:-1;
#else
    (void)cap;return -1;
#endif
}
#ifdef HOST_STAGE_RUST_TEST
static int copy_test_mode,copy_test_last_failed,copy_test_notices,copy_test_native_choice,discard_test_choice,discard_test_count;
static char copy_test_path[32768];
void test_copy_dialog(const char *path){copy_test_mode=path!=NULL;copy_test_notices=0;copy_test_last_failed=-1;if(path)SDL_strlcpy(copy_test_path,path,sizeof(copy_test_path));}
void test_copy_native_choice(int choice){copy_test_native_choice=choice;}
void test_discard_choice(int choice){discard_test_choice=choice;discard_test_count=0;}
int test_discard_count(void){return discard_test_count;}
int test_copy_last_failed(void){return copy_test_last_failed;}
int test_copy_notice_count(void){return copy_test_notices;}
#endif
/* Choose a name for a NEW copy directory; no file is opened or created here. */
int host_choose_copy_directory(char *out,int cap) {
    if(!out || cap<=0 || !selected)return -1;
#ifdef HOST_STAGE_RUST_TEST
    if(copy_test_mode){if(SDL_strlen(copy_test_path)>=(size_t)cap)return -1;SDL_strlcpy(out,copy_test_path,(size_t)cap);return 1;}
#endif
#ifdef _WIN32
    WCHAR path[32768]=L"Yappy-copy";SDL_SysWMinfo info;SDL_VERSION(&info.version);
    if(!SDL_GetWindowWMInfo(selected->window,&info) || info.subsystem!=SDL_SYSWM_WINDOWS)return -1;
    OPENFILENAMEW dialog={0};dialog.lStructSize=sizeof(dialog);dialog.hwndOwner=info.info.win.window;
    dialog.lpstrTitle=L"Выберите расположение и имя НОВОЙ папки копии";
    dialog.lpstrFilter=L"Имя новой папки (*.*)\0*.*\0\0";dialog.lpstrFile=path;dialog.nMaxFile=(DWORD)(sizeof(path)/sizeof(path[0]));
    dialog.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER;
    if(!GetSaveFileNameW(&dialog))return CommDlgExtendedError()? -1:0;
    return WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,path,-1,out,cap,NULL,NULL)>0 ? 1:-1;
#else
    (void)cap;return -1;
#endif
}
int host_confirm_native_copy(void) {
#ifdef HOST_STAGE_RUST_TEST
    if(copy_test_mode)return copy_test_native_choice;
#endif
    if(!selected)return 0;
    const SDL_MessageBoxButtonData buttons[]={
        {SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT,0,"Отмена"},
        {SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT,1,"Создать native-копию"}
    };
    const SDL_MessageBoxData data={SDL_MESSAGEBOX_WARNING,selected->window,
        "Формулы: отдельный экспериментальный формат",
        "Формулы несовместимы с прежним приложением. Создать отдельную native-копию? "
        "Старая версия WebView НЕ ОТКРОЕТ эту копию. Исходный файл не перезаписывается. "
        "Формат экспериментальный: сохраняйте исходный проект и проверяйте копию после повторного открытия.",2,buttons,NULL};
    int choice=0;return SDL_ShowMessageBox(&data,&choice)==0&&choice==1;
}
/* Overwrite of the OPEN project file (Ctrl+S). Cancel is the default; closing
   the dialog or any failure returns 0. The Rust side still checks the file. */
int host_confirm_overwrite_project(void) {
#ifdef HOST_STAGE_RUST_TEST
    if(copy_test_mode)return 0;
#endif
    if(!selected)return 0;
    const SDL_MessageBoxButtonData buttons[]={
        {SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT,0,"Отмена"},
        {SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT,1,"Перезаписать"}
    };
    const SDL_MessageBoxData data={SDL_MESSAGEBOX_WARNING,selected->window,
        "Сохранить проект",
        "Открытый файл проекта будет заменён версией с изменениями в формате, который открывает прежний WebView. "
        "Перед заменой проверяется, что файл не менялся после открытия. Продолжить?",2,buttons,NULL};
    int choice=0;return SDL_ShowMessageBox(&data,&choice)==0&&choice==1;
}
/* A copied project is separate; this confirms discarding the current session,
   not deletion of any file. Failure or closing the dialog always cancels. */
int host_confirm_discard_draft(void) {
#ifdef HOST_STAGE_RUST_TEST
    if(copy_test_mode){discard_test_count++;return discard_test_choice;}
#endif
    if(!selected)return 0;
    const SDL_MessageBoxButtonData buttons[]={
        {SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT|SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT,0,"Вернуться к проекту"},
        {0,1,"Закрыть без текущего черновика"}
    };
    const SDL_MessageBoxData data={SDL_MESSAGEBOX_WARNING,selected->window,
        "Изменения экспериментального инспектора",
        "Незавершённый ввод и изменения текущего сеанса могут быть потеряны. Исходный файл не перезаписывается; ранее созданные копии останутся на месте. Вернитесь и создайте копию через Ctrl+Shift+S, если изменения нужны.",2,buttons,NULL};
    int choice=0;return SDL_ShowMessageBox(&data,&choice)==0&&choice==1;
}
void host_copy_notice(int failed,const char *message) {
#ifdef HOST_STAGE_RUST_TEST
    if(copy_test_mode){copy_test_last_failed=failed;copy_test_notices++;return;}
#endif
    if(selected && message)SDL_ShowSimpleMessageBox(failed?SDL_MESSAGEBOX_ERROR:SDL_MESSAGEBOX_INFORMATION,
        failed?"Копия не создана":"Экспериментальная копия",message,selected->window);
}
/* This is consent to initiate the Twitch device flow; never accepts a token. */
int host_confirm_twitch(void) {
    if(!selected)return 0;
    const SDL_MessageBoxButtonData buttons[] = {
        {SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT,0,"Без Twitch"},
        {SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT,1,"Войти в Twitch"}
    };
    const SDL_MessageBoxData data = {SDL_MESSAGEBOX_INFORMATION,selected->window,
        "Экспериментальный Twitch",
        "Подключить Twitch для анимации? Приложение обратится к Twitch и покажет код для ввода на twitch.tv/activate. "
        "Вход и токен сохраняются только до закрытия проекта. Реальное соединение ещё не проверено. "
        "Без подключения анимация продолжится, но события Twitch поступать не будут.", 2,buttons,NULL};
    int choice=0;if(SDL_ShowMessageBox(&data,&choice)!=0)return 0;return choice==1;
}
void host_preview_notice(int failed,const char *message) {
    if(selected && message)SDL_ShowSimpleMessageBox(failed?SDL_MESSAGEBOX_ERROR:SDL_MESSAGEBOX_INFORMATION,
        failed?"Project preview unavailable":"Read-only project preview",message,selected->window);
}
/* One bounded cached RGBA text layer for a nonmodal list. No per-row GPU
 * resources; panel coordinates, hit testing and scroll remain in Rust. */
int host_panel_text(const char *text,int x,int y,int w,int h,int line_height) {
    if(!selected || !selected->surface || !font || !text || line_height<=0)return 0;
    if(w<=0 || h<=0) {surface_panel_position(selected->surface,0,0,0,0);return 1;}
    int width=w>4096?4096:w, height=h>4096?4096:h;
    if(selected->panel_spans_key || !selected->panel_cache || selected->panel_width!=width || selected->panel_height!=height || SDL_strcmp(selected->panel_cache,text)!=0) {
        char *copy=SDL_strdup(text);if(!copy)return 0;
        SDL_Surface *canvas=SDL_CreateRGBSurfaceWithFormat(0,width,height,32,SDL_PIXELFORMAT_RGBA32);
        if(!canvas){SDL_free(copy);return 0;}
        SDL_FillRect(canvas,NULL,0);const char *start=text;int line=0,ok=1;
        while(*start && line*line_height<height) {
            const char *end=strchr(start,'\n');size_t len=end?(size_t)(end-start):strlen(start);
            if(len) {
                char *part=SDL_malloc(len+1);if(!part){ok=0;break;}SDL_memcpy(part,start,len);part[len]=0;
                raster_count++;SDL_Surface *glyph=TTF_RenderUTF8_Blended(font,part,(SDL_Color){245,245,245,255});SDL_free(part);
                if(!glyph){ok=0;break;}SDL_SetSurfaceBlendMode(glyph,SDL_BLENDMODE_NONE);
                SDL_Rect dst={0,line*line_height,0,0};if(SDL_BlitSurface(glyph,NULL,canvas,&dst)!=0)ok=0;SDL_FreeSurface(glyph);if(!ok)break;
            }
            line++;if(!end)break;start=end+1;
        }
        if(!ok || canvas->pitch!=width*4 || !surface_set_panel_text(selected->surface,canvas->pixels,(uint32_t)width,(uint32_t)height)) {SDL_FreeSurface(canvas);SDL_free(copy);return 0;}
        SDL_FreeSurface(canvas);SDL_free(selected->panel_cache);selected->panel_cache=copy;selected->panel_width=width;selected->panel_height=height;
        SDL_free(selected->panel_spans_key);selected->panel_spans_key=NULL;selected->panel_spans_key_len=0;
    }
    surface_panel_position(selected->surface,x,y,w,h);return 1;
}
/* A single cached text canvas for positioned, independently clipped labels.
 * Coordinates are relative to the canvas; callers retain strings only for the
 * duration of this call. Unlike a hash, the full serialized key is compared.
 * This remains an experimental raster primitive, not an inspector or popup. */
/* dx/dy locate the glyph origin relative to the clip, so a partially
 * scrolled label is clipped rather than moved into view. */
typedef struct {const char *text;int x,y,w,h;uint8_t r,g,b,a;int dx,dy;} HostPanelSpan;
static int host_spans_layer(const HostPanelSpan *spans,uint32_t count,int x,int y,int w,int h,int popup) {
    if(!selected || !selected->surface || !font || count>256 || (count&&!spans) || w<0 || h<0 || w>4096 || h>4096)return 0;
    if(!w || !h){if(popup)surface_popup_position(selected->surface,0,0,0,0);else surface_panel_span_position(selected->surface,0,0,0,0);return 1;}
    unsigned char **old_key=popup?&selected->popup_spans_key:&selected->panel_spans_key;
    size_t *old_len=popup?&selected->popup_spans_key_len:&selected->panel_spans_key_len;
    size_t lengths[256],key_size=sizeof(int)*2;
    for(uint32_t i=0;i<count;i++) {
        const HostPanelSpan *s=&spans[i];if(!s->text || s->x < -4096 || s->x > 4096 || s->y < -4096 || s->y > 4096 || s->w<0 || s->h<0 || s->w>8192 || s->h>8192 || s->dx < -8192 || s->dx > 8192 || s->dy < -8192 || s->dy > 8192)return 0;
        size_t len=0;while(len<=4096 && s->text[len])len++;if(len>4096)return 0;lengths[i]=len;
        if(key_size>65536-(sizeof(int)*7+4+len))return 0;key_size+=sizeof(int)*7+4+len;
    }
    unsigned char *key=SDL_malloc(key_size);if(!key)return 0;unsigned char *cursor=key;
    SDL_memcpy(cursor,&w,sizeof(w));cursor+=sizeof(w);SDL_memcpy(cursor,&h,sizeof(h));cursor+=sizeof(h);
    for(uint32_t i=0;i<count;i++) {
        const HostPanelSpan *s=&spans[i];int values[7]={s->x,s->y,s->w,s->h,(int)lengths[i],s->dx,s->dy};
        SDL_memcpy(cursor,values,sizeof(values));cursor+=sizeof(values);*cursor++=s->r;*cursor++=s->g;*cursor++=s->b;*cursor++=s->a;
        SDL_memcpy(cursor,s->text,lengths[i]);cursor+=lengths[i];
    }
    if(*old_key && *old_len==key_size && SDL_memcmp(*old_key,key,key_size)==0) {
        SDL_free(key);if(popup)surface_popup_position(selected->surface,x,y,w,h);else surface_panel_span_position(selected->surface,x,y,w,h);return 1;
    }
    SDL_Surface *canvas=SDL_CreateRGBSurfaceWithFormat(0,w,h,32,SDL_PIXELFORMAT_RGBA32);if(!canvas){SDL_free(key);return 0;}
    SDL_FillRect(canvas,NULL,0);int ok=1;
    for(uint32_t i=0;i<count;i++) {
        const HostPanelSpan *s=&spans[i];if(!lengths[i]||!s->w||!s->h)continue;
        SDL_Rect clip={s->x,s->y,s->w,s->h};if(!SDL_SetClipRect(canvas,&clip))continue;
        raster_count++;SDL_Surface *glyph=TTF_RenderUTF8_Blended(font,s->text,(SDL_Color){s->r,s->g,s->b,s->a});if(!glyph){ok=0;break;}
        SDL_SetSurfaceBlendMode(glyph,SDL_BLENDMODE_NONE);SDL_Rect dest={s->x+s->dx,s->y+s->dy,0,0};if(SDL_BlitSurface(glyph,NULL,canvas,&dest)!=0)ok=0;
        SDL_FreeSurface(glyph);if(!ok)break;
    }
    if(!ok || canvas->pitch!=w*4 || !(popup?surface_set_popup_text(selected->surface,canvas->pixels,(uint32_t)w,(uint32_t)h):surface_set_panel_text(selected->surface,canvas->pixels,(uint32_t)w,(uint32_t)h))){SDL_FreeSurface(canvas);SDL_free(key);return 0;}
    SDL_FreeSurface(canvas);SDL_free(*old_key);*old_key=key;*old_len=key_size;
    if(popup)surface_popup_position(selected->surface,x,y,w,h);
    else {SDL_free(selected->panel_cache);selected->panel_cache=NULL;selected->panel_width=w;selected->panel_height=h;surface_panel_span_position(selected->surface,x,y,w,h);}
    return 1;
}
int host_panel_spans(const HostPanelSpan *spans,uint32_t count,int x,int y,int w,int h) {return host_spans_layer(spans,count,x,y,w,h,0);}
int host_popup_spans(const HostPanelSpan *spans,uint32_t count,int x,int y,int w,int h) {return host_spans_layer(spans,count,x,y,w,h,1);}
void host_popup_hide(void) {if(selected && selected->surface)surface_popup_position(selected->surface,0,0,0,0);}
void host_panel_hide(void) {if(selected && selected->surface)surface_panel_position(selected->surface,0,0,0,0);}
typedef struct {const uint8_t *rgba;uint32_t width,height;} ProjectImageInput;
typedef struct {uint32_t first,count,image,mask;} ProjectDraw;
typedef struct {uint32_t index;const uint8_t *rgba;uint32_t width,height;} ProjectMaskUpdate;
typedef struct {const ProjectMaskUpdate *masks;uint32_t mask_count;const float *points;const float *transform;} ProjectWindowInput;
/* Window IDs identify inputs independently of the linked-list ordering. Width
 * and height are SDL window coordinates, matching the current GPU surface. */
typedef struct {uint32_t id;int width,height;ProjectWindowInput input;} HostWindowProjectInput;
static WindowSlot *find_window(Uint32 id);
#include "host_stage_slot.h"
static HostStageSlot host_project_stage;
static struct {uint32_t count;struct {uint32_t id;int width,height;} windows[64];} host_stage_view;
void *surface_stage_project_windows(void *const *contexts,uint32_t count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const ProjectWindowInput *inputs,uint32_t point_count,uint64_t revision,uint64_t frame_revision);
void *surface_stage_project(void *const *contexts,uint32_t count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision);
int surface_commit_staged_project(void *candidate);
void surface_abort_staged_project(void *candidate);
static void host_cancel_project_stage(void){void *p=host_stage_take_any(&host_project_stage);host_stage_view.count=0;if(p)surface_abort_staged_project(p);}
/* Diagnostic reason for the most recent staging rejection. Read on the event
 * thread immediately after a 0 token; never used for control flow. */
static char host_stage_reason_text[160];
static const char *host_stage_reason="ok";
static uint64_t host_stage_fail(const char *why){host_stage_reason=why;return 0;}
static uint64_t host_stage_fail_surface(void){snprintf(host_stage_reason_text,sizeof(host_stage_reason_text),"surface rejected at %s",surface_stage_reject_where());host_stage_reason=host_stage_reason_text;return 0;}
const char *host_stage_failure_text(void){return host_stage_reason;}
/* Draw/order arrays must remain immutable and alive through commit and as long
 * as the published scene uses them. CPU project epoch is checked by caller. */
uint64_t host_stage_project_gpu(const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    host_stage_reason="ok";
    if(host_project_stage.candidate)return host_stage_fail("previous candidate still staged");
    if(host_project_stage.next==UINT64_MAX)return host_stage_fail("token counter exhausted");
    void *surfaces[64];uint32_t count=0;for(WindowSlot *w=windows;w;w=w->next){if(!w->surface||count==64)return host_stage_fail("window without surface or more than 64 windows");surfaces[count++]=w->surface;}
    if(!count)return host_stage_fail("no windows");
    void *candidate=surface_stage_project(surfaces,count,images,image_count,draws,order,draw_count,points,point_count,revision,frame_revision);if(!candidate)return host_stage_fail_surface();
    uint64_t token=host_stage_install(&host_project_stage,candidate);if(!token){surface_abort_staged_project(candidate);return host_stage_fail("candidate install failed");}return token;
}
int surface_prepare_project(void *ctx);
/* Allocate only missing per-window pipelines. An error leaves every current
 * project frame alone; already initialized windows remain initialized. */
int host_prepare_project_windows(void){
    if(host_project_stage.candidate)return 0;uint32_t count=0;
    for(WindowSlot *w=windows;w;w=w->next){if(!w->surface||++count>64||!surface_prepare_project(w->surface))return 0;}
    return count!=0;
}
/* Stage an exact set of live windows; never rely on linked-list order. The
 * caller must retain immutable draws/order after commit and independently
 * guard project epoch, CPU masks, camera/clip and asynchronous device loss.
 * No SDL events are pumped during stage/commit. */
uint64_t host_stage_project_windows(const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const HostWindowProjectInput *views,uint32_t count,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    host_stage_reason="ok";
    if(host_project_stage.candidate)return host_stage_fail("previous candidate still staged");
    if(host_project_stage.next==UINT64_MAX)return host_stage_fail("token counter exhausted");
    if(!views||!count||count>64)return host_stage_fail("invalid view set");
    uint32_t live=0;for(WindowSlot *w=windows;w;w=w->next)live++;if(live!=count)return host_stage_fail("live window count differs from view set");
    void *surfaces[64];ProjectWindowInput inputs[64];
    for(uint32_t i=0;i<count;i++){
        WindowSlot *w=find_window(views[i].id);int width=0,height=0;
        if(!w||!w->surface||!w->window||views[i].width<=0||views[i].height<=0)return host_stage_fail("view window missing or invalid size");
        for(uint32_t j=0;j<i;j++)if(views[j].id==views[i].id)return host_stage_fail("duplicate view id");
        SDL_GetWindowSize(w->window,&width,&height);if(width!=views[i].width||height!=views[i].height)return host_stage_fail("window size differs from view");
        surfaces[i]=w->surface;inputs[i]=views[i].input;
    }
    void *candidate=surface_stage_project_windows(surfaces,count,images,image_count,draws,order,draw_count,inputs,point_count,revision,frame_revision);if(!candidate)return host_stage_fail_surface();
    uint64_t token=host_stage_install(&host_project_stage,candidate);if(!token){surface_abort_staged_project(candidate);return host_stage_fail("candidate install failed");}
    host_stage_view.count=count;for(uint32_t i=0;i<count;i++){host_stage_view.windows[i].id=views[i].id;host_stage_view.windows[i].width=views[i].width;host_stage_view.windows[i].height=views[i].height;}
    return token;
}
/* Event-thread query of the host slot only. This cannot detect GPU device loss
 * or validate CPU state, external events, or asynchronous backend errors. */
int host_project_gpu_pending(uint64_t token){return host_stage_contains(&host_project_stage,token);}
int host_commit_project_gpu(uint64_t token){
    void *candidate=host_stage_take(&host_project_stage,token);if(!candidate)return 0;
    int valid=1;for(uint32_t i=0;i<host_stage_view.count;i++){
        WindowSlot *w=find_window(host_stage_view.windows[i].id);int width=0,height=0;
        if(!w||!w->surface||!w->window){valid=0;break;}
        SDL_GetWindowSize(w->window,&width,&height);if(width!=host_stage_view.windows[i].width||height!=host_stage_view.windows[i].height){valid=0;break;}
    }
    host_stage_view.count=0;
    if(valid&&surface_commit_staged_project(candidate))return 1;
    surface_abort_staged_project(candidate);return 0;
}
int host_abort_project_gpu(uint64_t token){void *p=host_stage_take(&host_project_stage,token);if(!p)return 0;host_stage_view.count=0;surface_abort_staged_project(p);return 1;}
// Event-thread-only teardown for the future editor publication owner. Abort
// any pending transaction first, then clear borrowed project pointers on every
// surface, including hidden windows, before the owner may be released. This
// does not wait for or recover from asynchronous device errors.
void surface_forget_project(void *ctx);
void host_forget_project_gpu(void){
    host_cancel_project_stage();
    for(WindowSlot *w=windows;w;w=w->next)if(w->surface)surface_forget_project(w->surface);
}
int surface_project(void *ctx,const ProjectImageInput *images,uint32_t count,uint64_t revision,const ProjectDraw *draws,uint32_t draw_count);
int host_gpu_project(const ProjectImageInput *images,uint32_t count,uint64_t revision,const ProjectDraw *draws,uint32_t draw_count){return selected?surface_project(selected->surface,images,count,revision,draws,draw_count):0;}
int surface_project_order(void *ctx,const uint32_t *order,uint32_t count,uint64_t revision);
int host_gpu_project_order(const uint32_t *order,uint32_t count,uint64_t revision) {return selected?surface_project_order(selected->surface,order,count,revision):0;}
int surface_project_masks(void *ctx,const ProjectMaskUpdate *updates,uint32_t count,uint64_t revision);
int host_gpu_project_masks(const ProjectMaskUpdate *updates,uint32_t count,uint64_t revision) {return selected?surface_project_masks(selected->surface,updates,count,revision):0;}
int surface_project_frame(void *ctx,const float *points,uint32_t count,uint64_t revision,const float *transform);
int host_gpu_project_frame(const float *points,uint32_t count,uint64_t revision,const float *transform) {return selected?surface_project_frame(selected->surface,points,count,revision,transform):0;}
int surface_fixture_frame(void *ctx,const float *points,uint32_t count,uint64_t revision,const float *transform);
int host_gpu_fixture_frame(const float *points,uint32_t count,uint64_t revision,const float *transform) {return selected?surface_fixture_frame(selected->surface,points,count,revision,transform):0;}
int surface_fixture_textures(void *ctx,const uint8_t *rgba,size_t len,int enabled);
int host_gpu_fixture_textures(const uint8_t *rgba,size_t len,int enabled) {return selected?surface_fixture_textures(selected->surface,rgba,len,enabled):0;}
void surface_scene_clip(void *ctx,uint32_t first,uint32_t overlay_count,int x,int y,int w,int h);
void surface_ui_overlay(void *ctx,uint32_t count);
void host_gpu_ui_overlay(uint32_t count) {if(selected)surface_ui_overlay(selected->surface,count);}
void host_gpu_scene_clip(uint32_t first,uint32_t overlay_count,int x,int y,int w,int h) {if(selected)surface_scene_clip(selected->surface,first,overlay_count,x,y,w,h);}
int host_gpu_draw(const float *vertices, uint32_t count) {return surface_draw(selected->surface,selected->window,vertices,count);}
#ifdef NATIVE_GPU_FAULT_INJECTION
int surface_test_inject_validation(void *ctx);
int host_test_inject_gpu_validation(void){return selected&&selected->surface?surface_test_inject_validation(selected->surface):0;}
#endif
#endif
/* One shared bounded microphone ring for all views and all loudness modules.
 * SDL calls the callback under the device lock; snapshot uses the same lock.
 * No audio samples leave the process or touch project files. */
#define HOST_AUDIO_WINDOW 1024
static SDL_AudioDeviceID audio_device;
static unsigned audio_users, audio_pos, audio_count;static int audio_rate;
static float audio_ring[HOST_AUDIO_WINDOW];
static Uint64 audio_started, audio_last;
static void SDLCALL host_audio_callback(void *userdata,Uint8 *stream,int bytes) {
    (void)userdata;
    for(int i=0;i+(int)sizeof(float)<=bytes;i+=(int)sizeof(float)) {
        float sample;memcpy(&sample,stream+i,sizeof(sample));
        audio_ring[audio_pos]=sample;audio_pos=(audio_pos+1)%HOST_AUDIO_WINDOW;
        if(audio_count<HOST_AUDIO_WINDOW)audio_count++;
    }
    audio_last=SDL_GetTicks64();
}
int host_audio_acquire(void) {
    if(audio_users){audio_users++;return 1;}
    if(SDL_InitSubSystem(SDL_INIT_AUDIO)!=0)return 0;
    SDL_AudioSpec want,have;SDL_zero(want);SDL_zero(have);
    want.freq=48000;want.format=AUDIO_F32SYS;want.channels=1;want.samples=1024;want.callback=host_audio_callback;
    memset(audio_ring,0,sizeof(audio_ring));audio_pos=audio_count=0;audio_last=0;
    audio_device=SDL_OpenAudioDevice(NULL,1,&want,&have,SDL_AUDIO_ALLOW_FREQUENCY_CHANGE);
    if(!audio_device){SDL_QuitSubSystem(SDL_INIT_AUDIO);return 0;}
    audio_rate=have.freq;audio_users=1;audio_started=SDL_GetTicks64();SDL_PauseAudioDevice(audio_device,0);return 1;
}
void host_audio_release(void) {
    if(!audio_users)return;
    if(--audio_users)return;
    SDL_CloseAudioDevice(audio_device);audio_device=0;audio_rate=0;SDL_QuitSubSystem(SDL_INIT_AUDIO);
    memset(audio_ring,0,sizeof(audio_ring));audio_pos=audio_count=0;audio_last=0;
}
/* Returns a fixed zero-padded oldest-to-newest snapshot. Silence is valid;
 * a stalled or closed device is not silently mistaken for silence. */
int host_audio_sample(float *out,int count) {
    if(!out || count!=HOST_AUDIO_WINDOW || !audio_device || SDL_GetAudioDeviceStatus(audio_device)!=SDL_AUDIO_PLAYING)return 0;
    SDL_LockAudioDevice(audio_device);
    Uint64 last=audio_last;unsigned used=audio_count,pos=audio_pos;
    memset(out,0,HOST_AUDIO_WINDOW*sizeof(*out));
    for(unsigned i=0;i<used;i++)out[HOST_AUDIO_WINDOW-used+i]=audio_ring[(pos+HOST_AUDIO_WINDOW-used+i)%HOST_AUDIO_WINDOW];
    SDL_UnlockAudioDevice(audio_device);
    Uint64 now=SDL_GetTicks64();if(now-(last?last:audio_started)>2000)return 0;
    return 1;
}
int host_audio_rate(void) {return audio_device?audio_rate:0;}
const char *host_audio_error(void) {return SDL_GetError();}
/* Global mouse input belongs to the main simulation, not individual windows.
 * On Windows the low-level hook observes wheel events without consuming them;
 * cursor/buttons are sampled on the SDL thread. Unsupported hosts fail closed. */
#if defined(HOST_WGPU) && defined(_WIN32)
static SDL_Thread *mouse_thread;static SDL_sem *mouse_ready;static DWORD mouse_thread_id;
static HHOOK mouse_hook;static unsigned mouse_users;static volatile LONG mouse_wheel;
static LRESULT CALLBACK global_mouse_proc(int code,WPARAM message,LPARAM data) {
    if(code==HC_ACTION && message==WM_MOUSEWHEEL) {
        const MSLLHOOKSTRUCT *event=(const MSLLHOOKSTRUCT *)data;
        InterlockedExchangeAdd(&mouse_wheel,(SHORT)HIWORD(event->mouseData));
    }
    return CallNextHookEx(NULL,code,message,data);
}
static int SDLCALL global_mouse_thread(void *unused) {
    (void)unused;MSG event;mouse_thread_id=GetCurrentThreadId();
    PeekMessageW(&event,NULL,WM_USER,WM_USER,PM_NOREMOVE);
    mouse_hook=SetWindowsHookExW(WH_MOUSE_LL,global_mouse_proc,GetModuleHandleW(NULL),0);
    SDL_SemPost(mouse_ready);if(!mouse_hook)return 1;
    while(GetMessageW(&event,NULL,0,0)>0){TranslateMessage(&event);DispatchMessageW(&event);}
    UnhookWindowsHookEx(mouse_hook);mouse_hook=NULL;return 0;
}
int host_mouse_acquire(void) {
    if(mouse_users){mouse_users++;return 1;}
    mouse_ready=SDL_CreateSemaphore(0);if(!mouse_ready)return 0;
    mouse_thread_id=0;mouse_hook=NULL;InterlockedExchange(&mouse_wheel,0);
    mouse_thread=SDL_CreateThread(global_mouse_thread,"yappy-mouse",NULL);
    if(!mouse_thread){SDL_DestroySemaphore(mouse_ready);mouse_ready=NULL;return 0;}
    if(SDL_SemWait(mouse_ready)!=0){PostThreadMessageW(mouse_thread_id,WM_QUIT,0,0);SDL_WaitThread(mouse_thread,NULL);SDL_DestroySemaphore(mouse_ready);mouse_ready=NULL;mouse_thread=NULL;return 0;}
    SDL_DestroySemaphore(mouse_ready);mouse_ready=NULL;
    if(!mouse_hook){SDL_WaitThread(mouse_thread,NULL);mouse_thread=NULL;SDL_SetError("Windows global mouse hook unavailable");return 0;}
    mouse_users=1;return 1;
}
void host_mouse_release(void) {
    if(!mouse_users || --mouse_users)return;
    if(!PostThreadMessageW(mouse_thread_id,WM_QUIT,0,0)){SDL_DetachThread(mouse_thread);fprintf(stderr,"global mouse hook could not be stopped cleanly\n");}
    else SDL_WaitThread(mouse_thread,NULL);
    mouse_thread=NULL;mouse_thread_id=0;InterlockedExchange(&mouse_wheel,0);
}
int host_mouse_sample(int *x,int *y,unsigned *buttons,int *wheel) {
    if(!mouse_users || !x || !y || !buttons || !wheel)return 0;POINT p;
    if(!GetCursorPos(&p))return 0;*x=(int)p.x;*y=(int)p.y;*buttons=0;
    if(GetAsyncKeyState(VK_LBUTTON)&0x8000)*buttons|=1;
    if(GetAsyncKeyState(VK_RBUTTON)&0x8000)*buttons|=2;
    if(GetAsyncKeyState(VK_MBUTTON)&0x8000)*buttons|=4;
    if(GetAsyncKeyState(VK_XBUTTON1)&0x8000)*buttons|=8;
    if(GetAsyncKeyState(VK_XBUTTON2)&0x8000)*buttons|=16;
    *wheel=(int)InterlockedExchange(&mouse_wheel,0);return 1;
}
typedef struct {int target,count,found,x,y,w,h,primary;} HostMonitorQuery;
static BOOL CALLBACK global_mouse_monitor(HMONITOR monitor,HDC dc,LPRECT rect,LPARAM data) {
    (void)dc;(void)rect;HostMonitorQuery *q=(HostMonitorQuery *)data;
    if(q->count++!=q->target)return TRUE;MONITORINFO info={0};info.cbSize=sizeof(info);
    if(!GetMonitorInfoW(monitor,&info))return FALSE;
    q->x=info.rcMonitor.left;q->y=info.rcMonitor.top;q->w=info.rcMonitor.right-info.rcMonitor.left;q->h=info.rcMonitor.bottom-info.rcMonitor.top;
    q->primary=(info.dwFlags&MONITORINFOF_PRIMARY)!=0;q->found=1;return TRUE;
}
int host_mouse_monitor_count(void) {HostMonitorQuery q={0};q.target=-1;if(!EnumDisplayMonitors(NULL,NULL,global_mouse_monitor,(LPARAM)&q))return -1;return q.count;}
int host_mouse_monitor(int index,int *x,int *y,int *w,int *h,int *primary) {
    if(index<0||!x||!y||!w||!h||!primary)return 0;HostMonitorQuery q={0};q.target=index;
    if(!EnumDisplayMonitors(NULL,NULL,global_mouse_monitor,(LPARAM)&q)||!q.found)return 0;
    *x=q.x;*y=q.y;*w=q.w;*h=q.h;*primary=q.primary;return 1;
}
#else
int host_mouse_acquire(void){SDL_SetError("global mouse input not available on this platform");return 0;}
void host_mouse_release(void){}
int host_mouse_sample(int *x,int *y,unsigned *buttons,int *wheel){(void)x;(void)y;(void)buttons;(void)wheel;return 0;}
int host_mouse_monitor_count(void){return -1;}
int host_mouse_monitor(int index,int *x,int *y,int *w,int *h,int *primary){(void)index;(void)x;(void)y;(void)w;(void)h;(void)primary;return 0;}
#endif
const char *host_mouse_error(void){return SDL_GetError();}
static WindowSlot *find_window(Uint32 id) {
    for(WindowSlot *p=windows;p;p=p->next)if(p->id==id)return p;
    return NULL;
}
int host_mouse_client(uint32_t id,int *x,int *y,int *w,int *h) {
#if defined(HOST_WGPU) && defined(_WIN32)
    WindowSlot *p=find_window(id);if(!p||!x||!y||!w||!h)return 0;
    SDL_SysWMinfo info;SDL_VERSION(&info.version);if(!SDL_GetWindowWMInfo(p->window,&info)||info.subsystem!=SDL_SYSWM_WINDOWS)return 0;
    RECT rect;POINT origin={0,0};if(!GetClientRect(info.info.win.window,&rect)||!ClientToScreen(info.info.win.window,&origin))return 0;
    *x=origin.x;*y=origin.y;*w=rect.right-rect.left;*h=rect.bottom-rect.top;return *w>0&&*h>0;
#else
    (void)id;(void)x;(void)y;(void)w;(void)h;return 0;
#endif
}
static void free_window(WindowSlot *p) {
#ifdef HOST_WGPU
    host_cancel_project_stage();
    if(p->surface)surface_destroy(p->surface);
#endif
    if(p->text_texture)SDL_DestroyTexture(p->text_texture);
    SDL_free(p->text_cache);SDL_free(p->panel_cache);SDL_free(p->panel_spans_key);SDL_free(p->popup_spans_key);
    if(p->renderer)SDL_DestroyRenderer(p->renderer);
    if(p->window)SDL_DestroyWindow(p->window);
    free(p);
}
static Uint32 new_window(const char *title,int x,int y) {
    if(test_fail_next_window){test_fail_next_window=0;return 0;}
    WindowSlot *p=calloc(1,sizeof(*p));if(!p)return 0;
    p->window=SDL_CreateWindow(title,x,y,800,600,SDL_WINDOW_RESIZABLE);
    if(!p->window)goto fail;
    p->id=SDL_GetWindowID(p->window);if(!p->id)goto fail;
#ifdef HOST_WGPU
    p->surface=surface_create(p->window);
    if(!p->surface){fprintf(stderr,"wgpu surface unavailable; no automatic fallback\n");goto fail;}
#else
    p->renderer=SDL_CreateRenderer(p->window,-1,SDL_RENDERER_SOFTWARE);if(!p->renderer)goto fail;
#endif
#ifdef HOST_WGPU
    host_cancel_project_stage();
#endif
    p->next=windows;windows=p;selected=p;return p->id;
fail:
    fprintf(stderr,"SDL window initialization: %s\n",SDL_GetError());free_window(p);return 0;
}
uint32_t host_open(void) {
    /* Rust supplies main(), so SDL's SDL_main shim is not called. */
    SDL_SetMainReady();
    /* The click that activates an unfocused window must also reach the UI. */
    if(!SDL_SetHintWithPriority(SDL_HINT_MOUSE_FOCUS_CLICKTHROUGH,"1",SDL_HINT_OVERRIDE)) {
        fprintf(stderr,"could not enable mouse focus click-through\n");return 0;
    }
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0){fprintf(stderr,"SDL initialization: %s\n",SDL_GetError());return 0;}
    if(TTF_Init()!=0){fprintf(stderr,"SDL_ttf initialization: %s\n",TTF_GetError());return 0;}
    ttf_initialized=1;const char *font_path=SDL_getenv("NATIVE_UI_FONT");
    if(!font_path || !*font_path){fprintf(stderr,"set NATIVE_UI_FONT to a readable Unicode font file\n");return 0;}
    font=TTF_OpenFont(font_path,18);if(!font){fprintf(stderr,"font: %s\n",TTF_GetError());return 0;}
    return new_window("YappyTuberPlus - native UI experiment",SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED);
}
uint32_t host_open_child(void) {return new_window("YappyTuberPlus - second view experiment",SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED);}
uint32_t host_open_child_at(uint32_t source,int x,int y) {
    WindowSlot *p=find_window(source);if(!p)return 0;
    int px,py;SDL_GetWindowPosition(p->window,&px,&py);
    int64_t gx=(int64_t)px+x,gy=(int64_t)py+y;
    if(gx<INT32_MIN || gx>INT32_MAX || gy<INT32_MIN || gy>INT32_MAX)return 0;
    return new_window("YappyTuberPlus - detached tab experiment",(int)gx,(int)gy);
}
void host_destroy_window(uint32_t id) {
    WindowSlot **link=&windows;
    while(*link && (*link)->id!=id)link=&(*link)->next;
    if(!*link)return;
    WindowSlot *p=*link;*link=p->next;
    if(selected==p)selected=windows;
    if(text_owner==id){SDL_StopTextInput();text_owner=0;}
    free_window(p);
}
int host_select(uint32_t id) {WindowSlot *p=find_window(id);if(!p)return 0;selected=p;return 1;}
void host_hide(void) {SDL_HideWindow(selected->window);}
void host_show(void) {SDL_ShowWindow(selected->window);SDL_RaiseWindow(selected->window);}
void host_close(void) {
#ifdef HOST_WGPU
    /* Also cover early Rust errors: cancel staged GPU work and remove borrowed
       project pointers from every surface before any window is destroyed.
       The caller must still keep payload owners alive until host_close returns. */
    host_forget_project_gpu();
#endif
    while(audio_users)host_audio_release();
#if defined(HOST_WGPU) && defined(_WIN32)
    while(mouse_users)host_mouse_release();
#endif
    while(windows){WindowSlot *next=windows->next;free_window(windows);windows=next;}
    selected=NULL;text_owner=0;if(font){TTF_CloseFont(font);font=NULL;}if(ttf_initialized){TTF_Quit();ttf_initialized=0;}SDL_Quit();
}
void host_size(int *w,int *h) {SDL_GetWindowSize(selected->window,w,h);}
void host_set_title(const char *title) {if(selected && title) SDL_SetWindowTitle(selected->window,title);}
/* Watch only while host_event is on the main thread's stack. SDL invokes event
 * watches under its watcher lock, including from other threads. Never render
 * off-thread or recursively, never poll events from this callback. */
typedef void (*HostLiveCallback)(void *userdata, uint32_t window_id);
typedef struct {HostLiveCallback callback;void *userdata;SDL_threadID thread;int in_callback;} HostLiveWatch;
static int SDLCALL host_live_watch(void *userdata,SDL_Event *event) {
    HostLiveWatch *watch=userdata;
    if(SDL_ThreadID()!=watch->thread || watch->in_callback || event->type!=SDL_WINDOWEVENT ||
       event->window.event!=SDL_WINDOWEVENT_EXPOSED || !find_window(event->window.windowID))return 1;
    watch->in_callback=1;watch->callback(watch->userdata,event->window.windowID);watch->in_callback=0;
    return 1;
}
/* Events carry their window identity; routing and per-window capture live in Rust. */
int host_event(HostEvent *out,int timeout) {
    SDL_Event e;if(!SDL_WaitEventTimeout(&e,timeout))return 0;
    memset(out,0,sizeof(*out));
    if(e.type==SDL_QUIT){out->kind=1;return 1;}
    Uint32 id=0;
    if(e.type==SDL_WINDOWEVENT)id=e.window.windowID;
    else if(e.type==SDL_MOUSEBUTTONDOWN || e.type==SDL_MOUSEBUTTONUP)id=e.button.windowID;
    else if(e.type==SDL_MOUSEMOTION)id=e.motion.windowID;
    else if(e.type==SDL_MOUSEWHEEL)id=e.wheel.windowID;
    else if(e.type==SDL_KEYDOWN)id=e.key.windowID;
    else if(e.type==SDL_TEXTINPUT)id=e.text.windowID;
    else if(e.type==SDL_TEXTEDITING)id=e.edit.windowID;
    WindowSlot *p=find_window(id);if(!p)return 1;
    out->window_id=id;
    if(e.type==SDL_WINDOWEVENT) {
        if(e.window.event==SDL_WINDOWEVENT_CLOSE)out->kind=1;
        else if(e.window.event==SDL_WINDOWEVENT_SIZE_CHANGED || e.window.event==SDL_WINDOWEVENT_EXPOSED)out->kind=2;
        else if(e.window.event==SDL_WINDOWEVENT_FOCUS_LOST)out->kind=6;
        else if(e.window.event==SDL_WINDOWEVENT_FOCUS_GAINED)out->kind=37;
        else if(e.window.event==SDL_WINDOWEVENT_LEAVE && !p->captured)out->kind=38;
        else if(e.window.event==SDL_WINDOWEVENT_MINIMIZED)out->kind=7;
        else if(e.window.event==SDL_WINDOWEVENT_RESTORED || e.window.event==SDL_WINDOWEVENT_MAXIMIZED)out->kind=8;
    } else if(e.type==SDL_MOUSEBUTTONDOWN && e.button.button==SDL_BUTTON_LEFT) {
        out->kind=3;out->x=e.button.x;out->y=e.button.y;out->start=(SDL_GetModState() & KMOD_CTRL)!=0;out->shift=(SDL_GetModState() & KMOD_SHIFT)!=0;out->length=e.button.clicks;
    } else if(e.type==SDL_MOUSEMOTION) {
        out->kind=4;out->x=e.motion.x;out->y=e.motion.y;
    } else if(e.type==SDL_MOUSEBUTTONUP && e.button.button==SDL_BUTTON_LEFT) {
        out->kind=5;out->x=e.button.x;out->y=e.button.y;
    } else if(e.type==SDL_MOUSEWHEEL) {
        if(SDL_GetMouseFocus()==p->window) {out->kind=24;SDL_GetMouseState(&out->x,&out->y);out->start=e.wheel.direction==SDL_MOUSEWHEEL_FLIPPED?-e.wheel.y:e.wheel.y;}
    } else if(e.type==SDL_KEYDOWN) {
        out->shift=(e.key.keysym.mod & KMOD_SHIFT)!=0;
        if(!e.key.repeat && e.key.keysym.sym==SDLK_n && (e.key.keysym.mod & KMOD_CTRL))out->kind=9;
        else if(e.key.keysym.sym==SDLK_LEFT)out->kind=12;
        else if(e.key.keysym.sym==SDLK_RIGHT)out->kind=13;
        else if(e.key.keysym.sym==SDLK_BACKSPACE)out->kind=14;
        else if(e.key.keysym.sym==SDLK_DELETE)out->kind=15;
        /* Reserved for a future text inspector: key repeats are ignored.
         * They do not commit anything unless an explicit UI session handles them. */
        else if(!e.key.repeat && (e.key.keysym.sym==SDLK_RETURN || e.key.keysym.sym==SDLK_KP_ENTER))out->kind=25;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_ESCAPE)out->kind=26;
        else if(e.key.keysym.sym==SDLK_HOME)out->kind=27;
        else if(e.key.keysym.sym==SDLK_END)out->kind=28;
        /* Distinct arrows let ParamPicker navigate its choices. The existing
         * test field retains its up/home and down/end behavior in Rust. */
        else if(e.key.keysym.sym==SDLK_UP)out->kind=30;
        else if(e.key.keysym.sym==SDLK_DOWN)out->kind=31;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_a && (e.key.keysym.mod & KMOD_CTRL))out->kind=29;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_c && (e.key.keysym.mod & KMOD_CTRL))out->kind=34;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_v && (e.key.keysym.mod & KMOD_CTRL))out->kind=35;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_x && (e.key.keysym.mod & KMOD_CTRL))out->kind=46;
#ifdef HOST_WGPU
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_z && (e.key.keysym.mod & KMOD_CTRL))out->kind=(e.key.keysym.mod & KMOD_SHIFT)?33:32;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_y && (e.key.keysym.mod & KMOD_CTRL))out->kind=33;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_s && (e.key.keysym.mod & KMOD_CTRL) && (e.key.keysym.mod & KMOD_SHIFT))out->kind=36;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_s && (e.key.keysym.mod & KMOD_CTRL) && !(e.key.keysym.mod & (KMOD_SHIFT|KMOD_ALT|KMOD_GUI)))out->kind=47;
#endif
#ifdef HOST_WGPU
        else if(!(e.key.keysym.mod & (KMOD_ALT|KMOD_GUI|KMOD_SHIFT)) && (e.key.keysym.mod & KMOD_CTRL) && !e.key.repeat && e.key.keysym.sym==SDLK_m)out->kind=45;
        else if(!(e.key.keysym.mod & (KMOD_ALT|KMOD_GUI)) && (e.key.keysym.mod & KMOD_CTRL) && !e.key.repeat && e.key.keysym.sym==SDLK_PAGEUP && !(e.key.keysym.mod & KMOD_SHIFT))out->kind=40;
        else if(!(e.key.keysym.mod & (KMOD_ALT|KMOD_GUI)) && (e.key.keysym.mod & KMOD_CTRL) && !e.key.repeat && e.key.keysym.sym==SDLK_PAGEDOWN)out->kind=(e.key.keysym.mod & KMOD_SHIFT)?43:44;
        else if(!(e.key.keysym.mod & (KMOD_CTRL|KMOD_ALT|KMOD_GUI)) && e.key.keysym.sym==SDLK_PAGEUP)out->kind=41;
        else if(!(e.key.keysym.mod & (KMOD_CTRL|KMOD_ALT|KMOD_GUI)) && e.key.keysym.sym==SDLK_PAGEDOWN)out->kind=42;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F6)out->kind=16;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_o && (e.key.keysym.mod & KMOD_CTRL))out->kind=17;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F7)out->kind=18;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F8)out->kind=19;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F9)out->kind=20;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F10)out->kind=21;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F11)out->kind=22;
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F12)out->kind=23;
        /* F3/F4 are reserved user keys (test_project_animation: they must produce no event). */
        else if(!e.key.repeat && e.key.keysym.sym==SDLK_F5)out->kind=49;
#endif
    } else if(e.type==SDL_TEXTINPUT) {out->kind=10;memcpy(out->text,e.text.text,sizeof(out->text));}
    else if(e.type==SDL_TEXTEDITING) {out->kind=11;memcpy(out->text,e.edit.text,sizeof(out->text));out->start=e.edit.start;out->length=e.edit.length;}
    return 1;
}
/* A single OS close gesture can queue both WINDOWEVENT_CLOSE and SDL_QUIT,
 * including while the modal confirmation is up. On cancellation, discard
 * only queued duplicates for that operation; preserve other windows/events.
 * A later, newly generated request is never blocked by a timer/debounce. */
typedef struct {Uint32 window;int action;} CancelledAction;
static int SDLCALL keep_unrelated_action(void *userdata,SDL_Event *event) {
    const CancelledAction *cancelled=userdata;
    if(cancelled->action==1 && event->type==SDL_QUIT)return 0;
    if((cancelled->action==1 || cancelled->action==39) && event->type==SDL_WINDOWEVENT && event->window.event==SDL_WINDOWEVENT_CLOSE && event->window.windowID==cancelled->window)return 0;
    if(event->type==SDL_KEYDOWN && event->key.windowID==cancelled->window) {
        if(cancelled->action==18 && event->key.keysym.sym==SDLK_F7)return 0;
        if(cancelled->action==17 && event->key.keysym.sym==SDLK_o && (event->key.keysym.mod & KMOD_CTRL))return 0;
    }
    return 1;
}
void host_discard_queued_action(Uint32 window,int action) {
    CancelledAction cancelled={window,action};SDL_PumpEvents();SDL_FilterEvents(keep_unrelated_action,&cancelled);
}
/* Stack-owned callback state is registered for the duration of the wait only.
 * SDL_DelEventWatch synchronizes with the watcher dispatch lock. */
int host_event_live(HostEvent *out,int timeout,HostLiveCallback callback,void *userdata) {
    if(!callback)return host_event(out,timeout);
    HostLiveWatch watch={callback,userdata,SDL_ThreadID(),0};
    SDL_AddEventWatch(host_live_watch,&watch);
    int result=host_event(out,timeout);
    SDL_DelEventWatch(host_live_watch,&watch);
    return result;
}
/* Directly test the same guard, including recursive and off-thread delivery. */
typedef struct {HostLiveWatch *watch;SDL_Event event;int calls;} HostLiveTest;
static void host_live_test_callback(void *userdata,uint32_t id) {
    HostLiveTest *test=userdata;(void)id;test->calls++;
    host_live_watch(test->watch,&test->event);
}
static int host_live_test_thread(void *userdata) {
    HostLiveTest *test=userdata;return SDL_PushEvent(&test->event)<0;
}
int host_test_live_watch(void) {
    if(!selected)return 0;
    HostLiveTest test={0};HostLiveWatch watch={host_live_test_callback,&test,SDL_ThreadID(),0};
    test.watch=&watch;test.event.type=SDL_WINDOWEVENT;test.event.window.windowID=selected->id;test.event.window.event=SDL_WINDOWEVENT_EXPOSED;
    SDL_AddEventWatch(host_live_watch,&watch);
    int ok=SDL_PushEvent(&test.event)>0 && test.calls==1 && !watch.in_callback;
    SDL_Thread *thread=ok?SDL_CreateThread(host_live_test_thread,"watch-test",&test):NULL;
    int code=1;if(thread)SDL_WaitThread(thread,&code);
    ok=ok && thread && !code && test.calls==1;
    if(ok)ok=SDL_PushEvent(&test.event)>0 && test.calls==2 && !watch.in_callback;
    SDL_DelEventWatch(host_live_watch,&watch);
    if(ok)ok=SDL_PushEvent(&test.event)>0 && test.calls==2;
    return ok;
}
int host_text_measure(const char *text) {
    if(!font || !text)return -1;
    if(!*text)return 0;
    measure_count++;int width=0,height=0;return TTF_SizeUTF8(font,text,&width,&height)==0?width:-1;
}
void host_ime_rect(int x,int y,int w,int h) {
    if(selected && text_owner==selected->id){SDL_Rect r={x,y,w,h};SDL_SetTextInputRect(&r);}
}
/* Clipboard contents stay on the event thread. Reject oversized pastes rather
 * than truncating UTF-8 or silently replacing a user's selection. */
int host_clipboard_get(char *out,int cap) {
    if(!out || cap<=0)return -1;
    char *text=SDL_GetClipboardText();if(!text)return -1;
    size_t len=SDL_strlen(text);if(len>=(size_t)cap){SDL_free(text);return -1;}
    SDL_memcpy(out,text,len+1);SDL_free(text);return (int)len;
}
int host_clipboard_set(const char *text) {return text && SDL_SetClipboardText(text)==0;}
void host_text_focus(int enabled) {
    if(enabled) {SDL_Rect rect={8,8,200,32};text_owner=selected->id;SDL_SetTextInputRect(&rect);SDL_StartTextInput();}
    else if(selected && text_owner==selected->id) {SDL_StopTextInput();text_owner=0;}
}
int host_capture(int enabled) {
    int ok=SDL_CaptureMouse(enabled?SDL_TRUE:SDL_FALSE)==0;
    for(WindowSlot *p=windows;p;p=p->next)p->captured=0;
    if(ok && enabled)selected->captured=1;
    if(!ok && enabled)fprintf(stderr,"SDL mouse capture unavailable: %s\n",SDL_GetError());
    return ok;
}
/* Translate captured coordinates to a unique visible window. SDL does not
 * expose z-order: overlapping candidates are rejected rather than guessed. */
int host_tab_target(uint32_t *id,int *x,int *y) {
    WindowSlot *source=find_window(*id);if(!source)return 0;
    int sx,sy;SDL_GetWindowPosition(source->window,&sx,&sy);
    int64_t gx=(int64_t)sx+*x,gy=(int64_t)sy+*y;WindowSlot *target=NULL;int tx=0,ty=0;
    for(WindowSlot *p=windows;p;p=p->next) {
        Uint32 flags=SDL_GetWindowFlags(p->window);
        if(!(flags&SDL_WINDOW_SHOWN) || (flags&SDL_WINDOW_MINIMIZED))continue;
        int px,py,w,h;SDL_GetWindowPosition(p->window,&px,&py);SDL_GetWindowSize(p->window,&w,&h);
        int64_t local_x=gx-px,local_y=gy-py;
        if(local_x>=0 && local_y>=0 && local_x<w && local_y<h) {
            if(target)return 0;
            target=p;tx=(int)local_x;ty=(int)local_y;
        }
    }
    if(!target)return 0;
    *id=target->id;*x=tx;*y=ty;return 1;
}
/* True only when the translated point is outside every visible window. */
int host_drop_outside(uint32_t id,int x,int y) {
    WindowSlot *source=find_window(id);if(!source)return 0;
    int sx,sy;SDL_GetWindowPosition(source->window,&sx,&sy);
    int64_t gx=(int64_t)sx+x,gy=(int64_t)sy+y;
    for(WindowSlot *p=windows;p;p=p->next) {
        Uint32 flags=SDL_GetWindowFlags(p->window);if(!(flags&SDL_WINDOW_SHOWN) || (flags&SDL_WINDOW_MINIMIZED))continue;
        int px,py,w,h;SDL_GetWindowPosition(p->window,&px,&py);SDL_GetWindowSize(p->window,&w,&h);
        if(gx>=px && gy>=py && gx<(int64_t)px+w && gy<(int64_t)py+h)return 0;
    }
    return 1;
}
int host_begin(int w,int h) {
    if(SDL_RenderSetLogicalSize(selected->renderer,w,h)<0)return 0;
    SDL_SetRenderDrawColor(selected->renderer,30,33,40,255);return SDL_RenderClear(selected->renderer)==0;
}
int host_rect(float x,float y,float w,float h,uint8_t r,uint8_t g,uint8_t b) {
    SDL_FRect rect={x,y,w,h};SDL_SetRenderDrawColor(selected->renderer,r,g,b,255);
    return SDL_RenderFillRectF(selected->renderer,&rect)==0;
}
int host_text(const char *text,int clip_x,int clip_y,int clip_w,int clip_h) {
#ifndef HOST_WGPU
    if(!selected || !selected->renderer || !font || !text)return 0;
    if(selected->text_mode!=0 || !selected->text_cache || SDL_strcmp(selected->text_cache,text)!=0) {
        SDL_Surface *image=NULL;SDL_Texture *texture=NULL;
        if(*text) {
            raster_count++;image=TTF_RenderUTF8_Blended(font,text,(SDL_Color){245,245,245,255});
            if(!image){fprintf(stderr,"text raster: %s\n",TTF_GetError());return 0;}
            texture=SDL_CreateTextureFromSurface(selected->renderer,image);
            if(!texture){SDL_FreeSurface(image);return 0;}
        }
        char *copy=SDL_strdup(text);if(!copy){if(texture)SDL_DestroyTexture(texture);if(image)SDL_FreeSurface(image);return 0;}
        if(selected->text_texture)SDL_DestroyTexture(selected->text_texture);
        SDL_free(selected->text_cache);
        selected->text_texture=texture;selected->text_cache=copy;selected->text_mode=0;
        selected->text_width=image?image->w:0;selected->text_height=image?image->h:0;if(image)SDL_FreeSurface(image);
    }
    if(!selected->text_texture || clip_w<=0 || clip_h<=0)return 1;
    SDL_Rect clip={clip_x,clip_y,clip_w,clip_h};SDL_Rect dest={clip_x+4,clip_y+4,selected->text_width,selected->text_height};
    if(SDL_RenderSetClipRect(selected->renderer,&clip)<0)return 0;
    int ok=SDL_RenderCopy(selected->renderer,selected->text_texture,NULL,&dest)==0;
    if(SDL_RenderSetClipRect(selected->renderer,NULL)<0)return 0;
    return ok;
#else
    if(!selected || !selected->surface || !font || !text)return 0;
    if(selected->text_mode!=0 || !selected->text_cache || SDL_strcmp(selected->text_cache,text)!=0) {
        SDL_Surface *image=NULL,*rgba=NULL;char *copy=SDL_strdup(text);if(!copy)return 0;
        if(*text) {
            raster_count++;image=TTF_RenderUTF8_Blended(font,text,(SDL_Color){245,245,245,255});
            if(!image){SDL_free(copy);fprintf(stderr,"text raster: %s\n",TTF_GetError());return 0;}
            rgba=SDL_ConvertSurfaceFormat(image,SDL_PIXELFORMAT_RGBA32,0);SDL_FreeSurface(image);
            if(!rgba){SDL_free(copy);return 0;}
            if(rgba->w<=0 || rgba->h<=0 || rgba->w>INT32_MAX/4 || rgba->pitch!=rgba->w*4 ||
               !surface_set_text(selected->surface,rgba->pixels,(uint32_t)rgba->w,(uint32_t)rgba->h)) {
                SDL_FreeSurface(rgba);SDL_free(copy);fprintf(stderr,"wgpu text upload failed\n");return 0;
            }
            SDL_FreeSurface(rgba);
        } else if(!surface_set_text(selected->surface,NULL,0,0)){SDL_free(copy);return 0;}
        SDL_free(selected->text_cache);selected->text_cache=copy;selected->text_mode=0;
    }
    surface_text_position(selected->surface,clip_x,clip_y,clip_w,clip_h);return 1;
#endif
}
/* Visual wrapped lines, already measured and selected by Rust. The canvas is
 * bounded to the padded field and may be positioned independently per window.
 * The newline separators are layout metadata, never committed user input. */
int host_wrapped_text(const char *lines,int clip_x,int clip_y,int clip_w,int clip_h) {
    if(!selected || !font || !lines || clip_w<=8 || clip_h<=8)return 0;
#ifndef HOST_WGPU
    if(!selected->renderer)return 0;
#else
    if(!selected->surface)return 0;
#endif
    int width=clip_w-8,height=clip_h-8;if(width>4096)width=4096;if(height>4096)height=4096;
    size_t len=strlen(lines);if(len>65536)return 0;
    char header[64];int n=SDL_snprintf(header,sizeof(header),"%d,%d:",width,height);if(n<0 || (size_t)n>=sizeof(header))return 0;
    char *key=SDL_malloc((size_t)n+len+1);if(!key)return 0;SDL_memcpy(key,header,(size_t)n);SDL_memcpy(key+n,lines,len+1);
    if(selected->text_mode!=1 || !selected->text_cache || SDL_strcmp(selected->text_cache,key)!=0) {
        SDL_Surface *canvas=SDL_CreateRGBSurfaceWithFormat(0,width,height,32,SDL_PIXELFORMAT_RGBA32);if(!canvas){SDL_free(key);return 0;}
        SDL_FillRect(canvas,NULL,0);const char *start=lines;int row=0,ok=1;
        while(*start && row*24<height) {
            const char *end=strchr(start,'\n');size_t size=end?(size_t)(end-start):strlen(start);
            if(size) {
                char *part=SDL_malloc(size+1);if(!part){ok=0;break;}SDL_memcpy(part,start,size);part[size]=0;
                raster_count++;SDL_Surface *glyph=TTF_RenderUTF8_Blended(font,part,(SDL_Color){245,245,245,255});SDL_free(part);
                if(!glyph){ok=0;break;}SDL_SetSurfaceBlendMode(glyph,SDL_BLENDMODE_NONE);
                SDL_Rect dest={0,row*24,0,0};if(SDL_BlitSurface(glyph,NULL,canvas,&dest)!=0)ok=0;SDL_FreeSurface(glyph);if(!ok)break;
            }
            row++;if(!end)break;start=end+1;
        }
        if(!ok || canvas->pitch!=width*4){SDL_FreeSurface(canvas);SDL_free(key);return 0;}
#ifndef HOST_WGPU
        SDL_Texture *texture=SDL_CreateTextureFromSurface(selected->renderer,canvas);if(!texture){SDL_FreeSurface(canvas);SDL_free(key);return 0;}
        if(selected->text_texture)SDL_DestroyTexture(selected->text_texture);selected->text_texture=texture;
        selected->text_width=width;selected->text_height=height;
#else
        if(!surface_set_text(selected->surface,canvas->pixels,(uint32_t)width,(uint32_t)height)){SDL_FreeSurface(canvas);SDL_free(key);return 0;}
#endif
        SDL_FreeSurface(canvas);SDL_free(selected->text_cache);selected->text_cache=key;selected->text_mode=1;
    } else SDL_free(key);
#ifndef HOST_WGPU
    SDL_Rect clip={clip_x,clip_y,clip_w,clip_h},dest={clip_x+4,clip_y+4,selected->text_width,selected->text_height};
    if(SDL_RenderSetClipRect(selected->renderer,&clip)<0)return 0;
    int ok=SDL_RenderCopy(selected->renderer,selected->text_texture,NULL,&dest)==0;
    if(SDL_RenderSetClipRect(selected->renderer,NULL)<0)return 0;return ok;
#else
    surface_text_position(selected->surface,clip_x,clip_y,clip_w,clip_h);return 1;
#endif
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
int host_test_mouse_clicks(int x,int y,int clicks) {
    SDL_Event e;SDL_zero(e);e.type=SDL_MOUSEBUTTONDOWN;e.button.windowID=selected->id;
    e.button.button=SDL_BUTTON_LEFT;e.button.x=x;e.button.y=y;e.button.clicks=(Uint8)clicks;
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
/* Software test only: count bright text pixels inside the field. */
int host_test_text_pixels(void) {
    SDL_Rect area={12,12,180,24};uint8_t pixels[180*24*4];int count=0;
    if(SDL_RenderReadPixels(selected->renderer,&area,SDL_PIXELFORMAT_RGBA32,pixels,180*4)!=0)return -1;
    for(size_t i=0;i<sizeof(pixels);i+=4)if(pixels[i]>180 && pixels[i+1]>180 && pixels[i+2]>180)count++;
    return count;
}

uint64_t host_test_measure_count(void) {return measure_count;}
uint64_t host_test_raster_count(void) {return raster_count;}

void host_test_position(int x,int y) {SDL_SetWindowPosition(selected->window,x,y);}
int host_window_position(uint32_t id,int *x,int *y) {
    WindowSlot *p=find_window(id);if(!p)return 0;SDL_GetWindowPosition(p->window,x,y);return 1;
}

void host_test_fail_window(void) {test_fail_next_window=1;}

/* Checks configuration only; real focus-click delivery needs a window-system test. */
int host_test_focus_clickthrough(void) {return SDL_GetHintBoolean(SDL_HINT_MOUSE_FOCUS_CLICKTHROUGH,SDL_FALSE)==SDL_TRUE;}
