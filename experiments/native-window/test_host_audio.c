/* SDL dummy capture exercises lifecycle, bounded snapshot and sharing only.
 * It does not test a real microphone, permissions, hardware or Windows audio. */
#include "sdl_host.c"
int main(void) {
    SDL_SetMainReady();SDL_setenv("SDL_AUDIODRIVER","dummy",1);
    if(SDL_Init(0)!=0)return 1;
    if(!host_audio_acquire()||!host_audio_acquire()){fprintf(stderr,"capture: %s\n",SDL_GetError());return 2;}
    if(host_audio_rate()<=0)return 8;
    SDL_Delay(100);
    float samples[HOST_AUDIO_WINDOW];if(!host_audio_sample(samples,HOST_AUDIO_WINDOW))return 3;
    for(unsigned i=0;i<HOST_AUDIO_WINDOW;i++)if(samples[i]!=0.0f)return 4;
    host_audio_release();if(!host_audio_sample(samples,HOST_AUDIO_WINDOW))return 5;
    host_audio_release();if(host_audio_sample(samples,HOST_AUDIO_WINDOW)||host_audio_rate()!=0)return 6;
    if(!host_audio_acquire())return 7;host_audio_release();SDL_Quit();return 0;
}
