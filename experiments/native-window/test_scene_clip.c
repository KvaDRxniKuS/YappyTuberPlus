#include <assert.h>
#include <limits.h>
#include "scene_clip.h"
int main(void) {
    SceneClip r;
    assert(scene_clip_rect(30,20,200,100,800,600,&r));
    assert(r.x==30 && r.y==20 && r.w==200 && r.h==100);
    assert(scene_clip_rect(-10,-20,100,100,80,60,&r));
    assert(r.x==0 && r.y==0 && r.w==80 && r.h==60);
    assert(scene_clip_rect(799,599,INT_MAX,INT_MAX,800,600,&r));
    assert(r.x==799 && r.y==599 && r.w==1 && r.h==1);
    assert(!scene_clip_rect(800,0,5,5,800,600,&r));
    assert(!scene_clip_rect(0,0,0,1,800,600,&r));
    assert(!scene_clip_rect(0,0,1,1,800,600,0));
    uint32_t end;
    assert(scene_vertex_ranges(18,6,6,&end) && end==12);
    assert(scene_vertex_ranges(6,6,0,&end) && end==6);
    assert(!scene_vertex_ranges(6,6,3,&end));
    assert(!scene_vertex_ranges(6,0,9,&end));
    assert(!scene_vertex_ranges(7,0,0,&end));
    assert(!scene_vertex_ranges(6,0,1,&end));
    assert(!scene_vertex_ranges(6,0,0,0));
    uint32_t ui;
    assert(scene_ui_vertex_ranges(24,6,6,6,&end,&ui) && end==12 && ui==18);
    assert(scene_ui_vertex_ranges(6,0,0,6,&end,&ui) && end==0 && ui==0);
    assert(!scene_ui_vertex_ranges(6,0,0,7,&end,&ui));
    assert(!scene_ui_vertex_ranges(6,0,0,1,&end,&ui));
    assert(!scene_ui_vertex_ranges(6,6,0,3,&end,&ui));
    return 0;
}
