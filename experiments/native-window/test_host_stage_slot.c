#include <assert.h>
#include "host_stage_slot.h"
int main(void){
    HostStageSlot s={0};int a,b;assert(!host_stage_install(&s,NULL));
    uint64_t x=host_stage_install(&s,&a);assert(x==1);assert(!host_stage_install(&s,&b));
    assert(!host_stage_take(&s,x+1));assert(s.candidate==&a);assert(host_stage_take_any(&s)==&a);
    uint64_t y=host_stage_install(&s,&b);assert(y>x);assert(!host_stage_take(&s,x));assert(host_stage_take(&s,y)==&b);
    assert(!host_stage_take(&s,y));s.next=UINT64_MAX;assert(!host_stage_install(&s,&a));return 0;
}
