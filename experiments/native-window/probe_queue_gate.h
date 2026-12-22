#ifndef NATIVE_PROBE_QUEUE_GATE_H
#define NATIVE_PROBE_QUEUE_GATE_H
/* The probe shares a device/queue. Surface reconfiguration waits for GPU idle:
 * do not let other threads enqueue or submit while that is in progress.
 * Presentation is deliberately OUTSIDE the gate so it can still overlap.
 * All callers must use this gate for every write, submit, and configure. */
#include <SDL.h>
typedef struct {SDL_mutex *mutex;} ProbeQueueGate;
static int probe_gate_init(ProbeQueueGate *g) {g->mutex=SDL_CreateMutex();return g->mutex!=NULL;}
static int probe_gate_enter(ProbeQueueGate *g) {return g && g->mutex && SDL_LockMutex(g->mutex)==0;}
static void probe_gate_leave(ProbeQueueGate *g) {if(g && g->mutex)SDL_UnlockMutex(g->mutex);}
static void probe_gate_destroy(ProbeQueueGate *g) {if(g && g->mutex){SDL_DestroyMutex(g->mutex);g->mutex=NULL;}}
#endif
