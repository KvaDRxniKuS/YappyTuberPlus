/* Single-threaded ownership slot. A token is never reused across cancel,
 * commit, project reload or SDL shutdown. Zero is an invalid token. */
#ifndef HOST_STAGE_SLOT_H
#define HOST_STAGE_SLOT_H
#include <stdint.h>
#include <stddef.h>
typedef struct {void *candidate;uint64_t token,next;} HostStageSlot;
static uint64_t host_stage_install(HostStageSlot *slot,void *candidate) {
    if(!slot||!candidate||slot->candidate||slot->next==UINT64_MAX)return 0;
    slot->token=++slot->next;slot->candidate=candidate;return slot->token;
}
static int host_stage_contains(const HostStageSlot *slot,uint64_t token) {
    return slot && token && token==slot->token && slot->candidate!=NULL;
}
static void *host_stage_take(HostStageSlot *slot,uint64_t token) {
    if(!host_stage_contains(slot,token))return NULL;
    void *candidate=slot->candidate;slot->candidate=NULL;slot->token=0;return candidate;
}
static void *host_stage_take_any(HostStageSlot *slot) {
    return slot?host_stage_take(slot,slot->token):NULL;
}
#endif
