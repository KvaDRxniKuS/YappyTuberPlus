/* Experimental two-phase GPU resource preparation. Included from
 * wgpu_surface.c after Gpu/SharedGpu are defined. Not wired to the host.
 * Single event thread only; all surface handles, draws and order arrays must
 * remain alive and unchanged until abort/commit, and the caller must include
 * EVERY surface sharing the device. No async GPU error/device-loss guarantee. */
/* Diagnostic-only: records the first rejecting check so the host can report a
 * precise reason. Single event thread; the value is overwritten by every reject. */
static const char *stage_reject_file="none";
static int stage_reject_line=0;
#define STAGE_REJECT() return (stage_reject_file=__FILE__,stage_reject_line=__LINE__,NULL)
#define STAGE_FAIL() do{stage_reject_file=__FILE__;stage_reject_line=__LINE__;goto fail;}while(0)
static char stage_reject_text[64];
const char *surface_stage_reject_where(void){snprintf(stage_reject_text,sizeof(stage_reject_text),"%s:%d",stage_reject_file,stage_reject_line);return stage_reject_text;}
typedef struct {
    Gpu *gpu;uint64_t revision;WGPUBindGroup *before_groups;const ProjectDraw *before_draws;const uint32_t *before_order;
    uint32_t before_draw_count,before_frame_count,before_group_count;int before_enabled,before_has_frame;
    WGPUDevice before_device;WGPUBindGroupLayout before_layout,before_transform_layout;WGPUBuffer before_transform,transform;WGPUBindGroup before_transform_group,transform_group;WGPUSampler before_sampler;
    WGPUBuffer before_vertices,vertices;uint32_t before_vertex_capacity;uint64_t before_frame_revision;
    WGPUBindGroup *groups;
    ProjectImage *window_images,*before_window_images;uint32_t before_window_image_count;
} StagedProjectWindow;
typedef struct {
    SharedGpu *shared;uint64_t before_revision,before_masks,before_order;
    ProjectImage *before_images;const uint32_t *before_order_source;uint32_t before_order_count,before_image_count;
    WGPUDevice before_device;WGPUQueue before_queue;
    ProjectImage *images;uint32_t image_count,vertex_count;
    StagedProjectWindow *windows;uint32_t window_count;
    const ProjectDraw *draws;const uint32_t *order;uint32_t draw_count;
    uint64_t revision,frame_revision;
} StagedProjectGpu;
static void discard_staged_project(StagedProjectGpu *p) {
    if(!p)return;
    if(p->windows){for(uint32_t i=0;i<p->window_count;i++){
        if(p->windows[i].groups){for(uint32_t j=0;j<p->draw_count;j++)if(p->windows[i].groups[j])wgpuBindGroupRelease(p->windows[i].groups[j]);free(p->windows[i].groups);}
        if(p->windows[i].vertices)wgpuBufferRelease(p->windows[i].vertices);
        if(p->windows[i].transform_group)wgpuBindGroupRelease(p->windows[i].transform_group);
        if(p->windows[i].transform)wgpuBufferRelease(p->windows[i].transform);
        release_project_images(p->windows[i].window_images,p->image_count);
    }free(p->windows);}
    release_project_images(p->images,p->image_count);free(p);
}
/* Returns NULL on failure with all currently active resources unchanged. */
static StagedProjectGpu *stage_project_gpu_impl(Gpu *const *windows,uint32_t window_count,
    const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,
    const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,
    uint64_t revision,uint64_t frame_revision,const ProjectWindowInput *window_inputs) {
    if(!windows||!window_count||window_count>64||!images||!image_count||!draws||!order||!draw_count||!points||!point_count||point_count%3||!revision||!frame_revision)STAGE_REJECT();
    if((uint64_t)window_count*draw_count>1000000u || (uint64_t)point_count*32>SIZE_MAX || (uint64_t)point_count*32*window_count>512u*1024u*1024u)STAGE_REJECT();
    Gpu *g=windows[0];if(!g||!g->shared||!g->device||!g->queue||revision==g->shared->project_revision)STAGE_REJECT();
    SharedGpu *shared=g->shared;
    for(uint32_t i=0;i<window_count;i++){
        Gpu *w=windows[i];if(!w||w->shared!=shared||w->device!=g->device||!w->project_layout||!w->project_transform||!w->text_sampler)STAGE_REJECT();
        for(uint32_t j=0;j<i;j++)if(windows[j]==w)STAGE_REJECT();
    }
    uint8_t *seen=calloc(draw_count,1);if(!seen)STAGE_REJECT();
    for(uint32_t i=0;i<draw_count;i++){
        if(order[i]>=draw_count||seen[order[i]]||draws[i].image>=image_count||draws[i].mask>=image_count||draws[i].first%3||draws[i].count%3||draws[i].first>point_count||draws[i].count>point_count-draws[i].first){free(seen);STAGE_REJECT();}seen[order[i]]=1;
    }free(seen);
    for(size_t i=0;i<(size_t)point_count*8;i++)if(!isfinite(points[i]))STAGE_REJECT();
    WGPULimits limits=WGPU_LIMITS_INIT;if(wgpuDeviceGetLimits(g->device,&limits)!=WGPUStatus_Success||(uint64_t)point_count*32>limits.maxBufferSize)STAGE_REJECT();
    /* All per-window data is preflighted before the first allocation/upload.
     * Overrides are exclusively mask slots, never ordinary image slots. */
    uint64_t mask_bytes=0;
    if(window_inputs){
        if((uint64_t)image_count*window_count>1000000u)STAGE_REJECT();
        for(uint32_t i=0;i<window_count;i++){
            const ProjectWindowInput *in=&window_inputs[i];
            if(!in->points||!in->transform||!windows[i]->project_transform_layout||!windows[i]->project_transform_group||(in->mask_count&&!in->masks)||in->mask_count>image_count)STAGE_REJECT();
            for(int k=0;k<4;k++)if(!isfinite(in->transform[k]))STAGE_REJECT();
            for(size_t j=0;j<(size_t)point_count*8;j++)if(!isfinite(in->points[j]))STAGE_REJECT();
            for(uint32_t j=0;j<in->mask_count;j++){
                const ProjectMaskUpdate *m=&in->masks[j];
                if(m->index>=image_count||!m->rgba||!m->width||!m->height||m->width>limits.maxTextureDimension2D||m->height>limits.maxTextureDimension2D||m->width>UINT32_MAX/4||(size_t)m->height>SIZE_MAX/(m->width*4)||(j&&in->masks[j-1].index>=m->index))STAGE_REJECT();
                int used=0;for(uint32_t k=0;k<draw_count;k++){if(draws[k].image==m->index)STAGE_REJECT();if(draws[k].mask==m->index)used=1;}if(!used)STAGE_REJECT();
                uint64_t bytes=(uint64_t)m->width*m->height*4;if(bytes>128u*1024u*1024u-mask_bytes)STAGE_REJECT();mask_bytes+=bytes;
            }
        }
    }
    StagedProjectGpu *p=calloc(1,sizeof(*p));if(!p)STAGE_REJECT();
    p->shared=shared;p->before_revision=shared->project_revision;p->before_masks=shared->project_mask_revision;p->before_order=shared->project_order_revision;
    p->before_images=shared->project_images;p->before_order_source=shared->project_order_source;p->before_order_count=shared->project_order_count;p->before_image_count=shared->project_count;p->before_device=shared->device;p->before_queue=shared->queue;
    p->image_count=image_count;p->window_count=window_count;p->draw_count=draw_count;p->vertex_count=point_count;p->revision=revision;p->frame_revision=frame_revision;p->draws=draws;p->order=order;
    p->images=calloc(image_count,sizeof(*p->images));p->windows=calloc(window_count,sizeof(*p->windows));if(!p->images||!p->windows)STAGE_FAIL();
    for(uint32_t i=0;i<image_count;i++){
        uint32_t w=images[i].width,h=images[i].height;
        if(!images[i].rgba||!w||!h||w>limits.maxTextureDimension2D||h>limits.maxTextureDimension2D||w>UINT32_MAX/4||(size_t)h>SIZE_MAX/(w*4))STAGE_FAIL();
        WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){w,h,1};td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
        p->images[i].width=w;p->images[i].height=h;p->images[i].texture=wgpuDeviceCreateTexture(g->device,&td);if(!p->images[i].texture)STAGE_FAIL();
        p->images[i].view=wgpuTextureCreateView(p->images[i].texture,NULL);if(!p->images[i].view)STAGE_FAIL();
        WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=p->images[i].texture;dst.aspect=WGPUTextureAspect_All;
        WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=w*4;layout.rowsPerImage=h;WGPUExtent3D extent={w,h,1};
        wgpuQueueWriteTexture(g->queue,&dst,images[i].rgba,(size_t)w*h*4,&layout,&extent);
    }
    for(uint32_t i=0;i<window_count;i++){
        Gpu *w=windows[i];StagedProjectWindow *slot=&p->windows[i];slot->gpu=w;slot->revision=w->project_revision;slot->before_groups=w->project_groups;slot->before_draws=w->project_draws;slot->before_order=w->project_order;
        slot->before_draw_count=w->project_draw_count;slot->before_frame_count=w->project_frame_count;slot->before_group_count=w->project_group_count;slot->before_enabled=w->project_enabled;slot->before_has_frame=w->project_has_frame;
        slot->before_device=w->device;slot->before_layout=w->project_layout;slot->before_transform=w->project_transform;slot->before_transform_layout=w->project_transform_layout;slot->before_transform_group=w->project_transform_group;slot->before_sampler=w->text_sampler;
        slot->before_vertices=w->project_vertices;slot->before_vertex_capacity=w->project_vertex_capacity;slot->before_frame_revision=w->project_frame_revision;
        slot->before_window_images=w->project_window_images;slot->before_window_image_count=w->project_window_image_count;
        if(window_inputs){
            WGPUBufferDescriptor ub=WGPU_BUFFER_DESCRIPTOR_INIT;ub.size=16;ub.usage=WGPUBufferUsage_Uniform|WGPUBufferUsage_CopyDst;
            slot->transform=wgpuDeviceCreateBuffer(g->device,&ub);if(!slot->transform)STAGE_FAIL();
            wgpuQueueWriteBuffer(g->queue,slot->transform,0,window_inputs[i].transform,16);
            WGPUBindGroupEntry entry=WGPU_BIND_GROUP_ENTRY_INIT;entry.binding=0;entry.buffer=slot->transform;entry.size=16;
            WGPUBindGroupDescriptor desc=WGPU_BIND_GROUP_DESCRIPTOR_INIT;desc.layout=w->project_transform_layout;desc.entryCount=1;desc.entries=&entry;
            slot->transform_group=wgpuDeviceCreateBindGroup(w->device,&desc);if(!slot->transform_group)STAGE_FAIL();
        }
        if(window_inputs&&window_inputs[i].mask_count){
            slot->window_images=calloc(image_count,sizeof(*slot->window_images));if(!slot->window_images)STAGE_FAIL();
            for(uint32_t j=0;j<window_inputs[i].mask_count;j++){
                const ProjectMaskUpdate *m=&window_inputs[i].masks[j];ProjectImage *image=&slot->window_images[m->index];
                WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){m->width,m->height,1};td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
                image->width=m->width;image->height=m->height;image->texture=wgpuDeviceCreateTexture(g->device,&td);if(!image->texture)STAGE_FAIL();
                image->view=wgpuTextureCreateView(image->texture,NULL);if(!image->view)STAGE_FAIL();
                WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=image->texture;dst.aspect=WGPUTextureAspect_All;
                WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=m->width*4;layout.rowsPerImage=m->height;WGPUExtent3D extent={m->width,m->height,1};
                wgpuQueueWriteTexture(g->queue,&dst,m->rgba,(size_t)m->width*m->height*4,&layout,&extent);
            }
        }
        WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=(uint64_t)point_count*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
        slot->vertices=wgpuDeviceCreateBuffer(g->device,&bd);if(!slot->vertices)STAGE_FAIL();wgpuQueueWriteBuffer(g->queue,slot->vertices,0,window_inputs?window_inputs[i].points:points,(size_t)point_count*32);
#ifdef PROJECT_TEST_FAILURES
        if(project_test_fail_stage==3)STAGE_FAIL();
#ifdef NATIVE_GPU_SCOPED_STAGE
        /* Validation failure injection remains within the enclosing scope. */
        if(project_test_fail_stage==5){WGPUBufferDescriptor bad=WGPU_BUFFER_DESCRIPTOR_INIT;bad.size=4;bad.usage=0;WGPUBuffer invalid=wgpuDeviceCreateBuffer(g->device,&bad);if(invalid)wgpuBufferRelease(invalid);}
#endif
#endif
        slot->groups=calloc(draw_count,sizeof(*slot->groups));if(!slot->groups)STAGE_FAIL();
        for(uint32_t j=0;j<draw_count;j++){
            WGPUBindGroupEntry entries[3]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=p->images[draws[j].image].view;entries[1].binding=1;entries[1].sampler=w->text_sampler;entries[2].binding=2;entries[2].textureView=slot->window_images&&slot->window_images[draws[j].mask].view?slot->window_images[draws[j].mask].view:p->images[draws[j].mask].view;
            WGPUBindGroupDescriptor desc=WGPU_BIND_GROUP_DESCRIPTOR_INIT;desc.layout=w->project_layout;desc.entryCount=3;desc.entries=entries;
            slot->groups[j]=wgpuDeviceCreateBindGroup(w->device,&desc);if(!slot->groups[j])STAGE_FAIL();
#ifdef PROJECT_TEST_FAILURES
            if(project_test_fail_stage==4 || (project_test_fail_stage==6 && i==1))STAGE_FAIL();
#endif
        }
    }
    return p;
fail:discard_staged_project(p);return NULL;
}
/* Original entry point keeps the existing shared-image staging contract. */
static StagedProjectGpu *stage_project_gpu(Gpu *const *windows,uint32_t window_count,const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,uint64_t revision,uint64_t frame_revision){
    return stage_project_gpu_impl(windows,window_count,images,image_count,draws,order,draw_count,points,point_count,revision,frame_revision,NULL);
}
/* Caller must verify project epoch and CPU plan immediately before this call.
 * A stale result keeps both the active scene and candidate intact. On success
 * consumes p; all involved window handles must still be alive. */
static int commit_staged_project(StagedProjectGpu *p) {
    if(!p||!p->shared)return 0;SharedGpu *s=p->shared;
    if(s->project_revision!=p->before_revision||s->project_mask_revision!=p->before_masks||s->project_order_revision!=p->before_order||s->project_images!=p->before_images||s->project_order_source!=p->before_order_source||s->project_order_count!=p->before_order_count||s->project_count!=p->before_image_count||s->device!=p->before_device||s->queue!=p->before_queue)return 0;
    for(uint32_t i=0;i<p->window_count;i++){
        StagedProjectWindow *slot=&p->windows[i];Gpu *g=slot->gpu;
        if(!g||g->shared!=s||g->project_revision!=slot->revision||g->project_window_images!=slot->before_window_images||g->project_window_image_count!=slot->before_window_image_count||g->project_vertices!=slot->before_vertices||g->project_vertex_capacity!=slot->before_vertex_capacity||g->project_frame_revision!=slot->before_frame_revision||g->project_groups!=slot->before_groups||g->project_draws!=slot->before_draws||g->project_order!=slot->before_order||g->project_draw_count!=slot->before_draw_count||g->project_frame_count!=slot->before_frame_count||g->project_group_count!=slot->before_group_count||g->device!=slot->before_device||g->project_layout!=slot->before_layout||g->project_transform!=slot->before_transform||g->project_transform_layout!=slot->before_transform_layout||g->project_transform_group!=slot->before_transform_group||g->text_sampler!=slot->before_sampler||g->project_enabled!=slot->before_enabled||g->project_has_frame!=slot->before_has_frame)return 0;
    }
    /* Only non-failing ownership transfers occur after validation. */
    for(uint32_t i=0;i<p->window_count;i++){
        StagedProjectWindow *slot=&p->windows[i];Gpu *g=slot->gpu;clear_project_groups(g);
        if(slot->transform){if(g->project_transform_group)wgpuBindGroupRelease(g->project_transform_group);if(g->project_transform)wgpuBufferRelease(g->project_transform);g->project_transform=slot->transform;slot->transform=NULL;g->project_transform_group=slot->transform_group;slot->transform_group=NULL;}
        g->project_window_images=slot->window_images;slot->window_images=NULL;g->project_window_image_count=g->project_window_images?p->image_count:0;
        g->project_groups=slot->groups;slot->groups=NULL;g->project_group_count=p->draw_count;g->project_revision=p->revision;
        if(g->project_vertices)wgpuBufferRelease(g->project_vertices);g->project_vertices=slot->vertices;slot->vertices=NULL;g->project_vertex_capacity=p->vertex_count;g->project_frame_revision=p->frame_revision;
        g->project_draws=p->draws;g->project_order=p->order;g->project_draw_count=p->draw_count;g->project_frame_count=p->vertex_count;g->project_has_frame=1;g->project_enabled=1;
    }
    release_project_images(s->project_images,s->project_count);s->project_images=p->images;p->images=NULL;s->project_count=p->image_count;s->project_revision=p->revision;
    s->project_mask_revision=p->frame_revision;s->project_order_revision=p->frame_revision;s->project_order_source=p->order;s->project_order_count=p->draw_count;
    discard_staged_project(p);return 1;
}
