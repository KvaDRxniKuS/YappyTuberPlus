#ifndef YAPPY_SCENE_CLIP_H
#define YAPPY_SCENE_CLIP_H
#include <stdint.h>
typedef struct {uint32_t x,y,w,h;} SceneClip;
/* Intersect logical canvas coordinates with the current framebuffer dimensions. */
static int scene_clip_rect(int x,int y,int w,int h,int width,int height,SceneClip *out) {
    if(!out || w<=0 || h<=0 || width<=0 || height<=0)return 0;
    int64_t left=x,top=y,right=(int64_t)x+w,bottom=(int64_t)y+h;
    if(left<0)left=0;
    if(top<0)top=0;
    if(right>width)right=width;
    if(bottom>height)bottom=height;
    if(right<=left || bottom<=top)return 0;
    out->x=(uint32_t)left;out->y=(uint32_t)top;out->w=(uint32_t)(right-left);out->h=(uint32_t)(bottom-top);return 1;
}
/* UI vertices, scene vertices (if not shared), then a scene-clipped overlay. */
static int scene_vertex_ranges(uint32_t count,uint32_t first,uint32_t overlay,uint32_t *scene_end) {
    if(!scene_end || count%3 || first%3 || overlay%3 || overlay>count || first>count-overlay)return 0;
    *scene_end=count-overlay;return 1;
}
/* Vertices may additionally end with a full-window UI overlay, painted after
 * the clipped scene/selection. All boundaries must remain triangle-aligned. */
static int scene_ui_vertex_ranges(uint32_t count,uint32_t first,uint32_t scene_overlay,uint32_t ui_overlay,uint32_t *scene_end,uint32_t *ui_start) {
    if(!scene_end || !ui_start || ui_overlay%3 || ui_overlay>count)return 0;
    *ui_start=count-ui_overlay;return scene_vertex_ranges(*ui_start,first,scene_overlay,scene_end);
}
#endif
