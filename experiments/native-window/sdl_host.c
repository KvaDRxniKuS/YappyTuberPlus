/* SDL2 window/event adapter for an isolated Rust UI prototype, not production. */
#include <SDL.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>

typedef struct { int kind, x, y, width, height; } HostEvent;
static SDL_Window *window;
static SDL_Renderer *renderer;
static Uint32 window_id;
static int mouse_captured;
#ifdef HOST_WGPU
static void *surface;
void *surface_create(SDL_Window *window);
int surface_draw(void *ctx, SDL_Window *window, const float *vertices, uint32_t count);
void surface_destroy(void *ctx);
int host_gpu_draw(const float *vertices, uint32_t count) {return surface_draw(surface,window,vertices,count);}
#endif

int host_open(void) {
    if (SDL_Init(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0) goto fail;
    window = SDL_CreateWindow("YappyTuberPlus - native UI experiment", SDL_WINDOWPOS_CENTERED,
        SDL_WINDOWPOS_CENTERED, 800, 600, SDL_WINDOW_RESIZABLE);
    if (!window) goto fail;
    window_id = SDL_GetWindowID(window);
#ifdef HOST_WGPU
    surface=surface_create(window);
    if (!surface) { fprintf(stderr, "wgpu surface unavailable; no automatic fallback\n"); goto fail; }
#else
    renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE);
    if (!renderer) goto fail;
#endif
    return 1;
fail:
    fprintf(stderr, "SDL initialization: %s\n", SDL_GetError());
    return 0;
}
void host_close(void) {
#ifdef HOST_WGPU
    surface_destroy(surface);surface=NULL;
#endif
    if (renderer) SDL_DestroyRenderer(renderer);
    if (window) SDL_DestroyWindow(window);
    renderer = NULL; window = NULL; SDL_Quit();
}
void host_size(int *w, int *h) { SDL_GetWindowSize(window, w, h); }
/* Wait instead of polling a busy frame loop. 0 timeout drains queued events. */
int host_event(HostEvent *out, int timeout) {
    SDL_Event e;
    if (!SDL_WaitEventTimeout(&e, timeout)) return 0;
    memset(out, 0, sizeof(*out));
    if (e.type == SDL_QUIT) out->kind = 1;
    else if (e.type == SDL_WINDOWEVENT && e.window.windowID == window_id) {
        if (e.window.event == SDL_WINDOWEVENT_CLOSE) out->kind = 1;
        else if (e.window.event == SDL_WINDOWEVENT_SIZE_CHANGED || e.window.event == SDL_WINDOWEVENT_EXPOSED) out->kind = 2;
        else if (e.window.event == SDL_WINDOWEVENT_FOCUS_LOST ||
                 (e.window.event == SDL_WINDOWEVENT_LEAVE && !mouse_captured)) out->kind = 6;
        else if (e.window.event == SDL_WINDOWEVENT_MINIMIZED) out->kind = 7;
        else if (e.window.event == SDL_WINDOWEVENT_RESTORED || e.window.event == SDL_WINDOWEVENT_MAXIMIZED) out->kind = 8;
    } else if (e.type == SDL_MOUSEBUTTONDOWN && e.button.windowID == window_id && e.button.button == SDL_BUTTON_LEFT) {
        out->kind = 3; out->x = e.button.x; out->y = e.button.y;
    } else if (e.type == SDL_MOUSEMOTION && e.motion.windowID == window_id) {
        out->kind = 4; out->x = e.motion.x; out->y = e.motion.y;
    } else if (e.type == SDL_MOUSEBUTTONUP && e.button.windowID == window_id && e.button.button == SDL_BUTTON_LEFT) {
        out->kind = 5; out->x = e.button.x; out->y = e.button.y;
    }
    return 1;
}
int host_capture(int enabled) {
    if (SDL_CaptureMouse(enabled ? SDL_TRUE : SDL_FALSE) == 0) {mouse_captured=enabled;return 1;}
    mouse_captured=0;
    /* The dummy backend and some real backends cannot grant OS capture. */
    if (enabled) fprintf(stderr, "SDL mouse capture unavailable: %s\n", SDL_GetError());
    return 0;
}
int host_begin(int w, int h) {
    if (SDL_RenderSetLogicalSize(renderer, w, h) < 0) return 0;
    SDL_SetRenderDrawColor(renderer, 30, 33, 40, 255);
    return SDL_RenderClear(renderer) == 0;
}
int host_rect(float x, float y, float w, float h, uint8_t r, uint8_t g, uint8_t b) {
    SDL_FRect rect = {x, y, w, h};
    SDL_SetRenderDrawColor(renderer, r, g, b, 255);
    return SDL_RenderFillRectF(renderer, &rect) == 0;
}
void host_present(void) { SDL_RenderPresent(renderer); }
/* Read before present, used only by the synthetic dummy-driver smoke test. */
int host_pixel(int x, int y, uint8_t *rgba) {
    SDL_Rect area = {x, y, 1, 1};
    return SDL_RenderReadPixels(renderer, &area, SDL_PIXELFORMAT_RGBA32, rgba, 4) == 0;
}
int host_test_mouse(int kind, int x, int y) {
    SDL_Event e; SDL_zero(e);
    if (kind == 4) { e.type = SDL_MOUSEMOTION; e.motion.windowID = window_id; e.motion.x = x; e.motion.y = y; }
    else { e.type = kind == 3 ? SDL_MOUSEBUTTONDOWN : SDL_MOUSEBUTTONUP; e.button.windowID = window_id;
        e.button.button = SDL_BUTTON_LEFT; e.button.x = x; e.button.y = y; }
    return SDL_PushEvent(&e) == 1;
}

int host_test_focus_lost(void) {
    SDL_Event e; SDL_zero(e); e.type = SDL_WINDOWEVENT; e.window.windowID = window_id;
    e.window.event = SDL_WINDOWEVENT_FOCUS_LOST; return SDL_PushEvent(&e) == 1;
}
void host_test_resize(int width, int height) { SDL_SetWindowSize(window, width, height); }
