/* SDL dummy tests actual watch registration, main-thread filtering and recursion.
 * This does not simulate the Windows modal loop or create a GPU surface. */
#include "sdl_host.c"
int main(void) {
    SDL_SetMainReady();SDL_setenv("SDL_VIDEODRIVER","dummy",1);
    if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_EVENTS)!=0)return 1;
    WindowSlot slot={0};
    slot.window=SDL_CreateWindow("watch-test",0,0,64,64,SDL_WINDOW_HIDDEN);
    if(!slot.window){SDL_Quit();return 1;}
    slot.id=SDL_GetWindowID(slot.window);windows=selected=&slot;
    int ok=slot.id && host_test_live_watch();
    selected=windows=NULL;SDL_DestroyWindow(slot.window);SDL_Quit();return ok?0:1;
}
