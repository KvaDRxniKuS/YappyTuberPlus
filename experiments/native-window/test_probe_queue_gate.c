/* Deterministic stress for the scheduling primitive, no window or GPU. */
#include <SDL.h>
#include <stdio.h>
#include "probe_queue_gate.h"
typedef struct {ProbeQueueGate gate; SDL_atomic_t active,violations,completed;} State;
static int worker(void *arg) {
    State *s=arg;
    for(int i=0;i<20000;i++) {
        if(!probe_gate_enter(&s->gate))return 1;
        if(SDL_AtomicAdd(&s->active,1)!=0)SDL_AtomicAdd(&s->violations,1);
        if((i%19)==0)SDL_Delay(0);
        if(SDL_AtomicAdd(&s->active,-1)!=1)SDL_AtomicAdd(&s->violations,1);
        SDL_AtomicAdd(&s->completed,1);
        probe_gate_leave(&s->gate);
    }
    return 0;
}
int main(void) {
    State state={0};SDL_Thread *threads[4]={0};int count=0,result=1;
    SDL_SetMainReady();
    if(SDL_Init(SDL_INIT_TIMER)!=0)return 1;
    if(!probe_gate_init(&state.gate))goto done;
    for(int i=0;i<4;i++) {threads[i]=SDL_CreateThread(worker,"gate-test",&state);if(!threads[i])goto join;count++;}
    result=0;
join:
    for(int i=0;i<count;i++) {int code=1;SDL_WaitThread(threads[i],&code);if(code)result=1;}
    if(SDL_AtomicGet(&state.violations)!=0 || SDL_AtomicGet(&state.completed)!=80000 || SDL_AtomicGet(&state.active)!=0)result=1;
    probe_gate_destroy(&state.gate);
done:
    SDL_Quit();if(result)fprintf(stderr,"queue gate test failed\n");return result;
}
