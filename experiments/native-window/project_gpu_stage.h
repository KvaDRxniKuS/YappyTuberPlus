/* Experimental two-phase GPU resource preparation. Included from
 * wgpu_surface.c after Gpu/SharedGpu are defined. Not wired to the host.
 * Single event thread only; all surface handles, draws and order arrays must
 * remain alive and unchanged until abort/commit, and the caller must include
 * EVERY surface sharing the device. No async GPU error/device-loss guarantee. */
typedef struct {
    Gpu *gpu;uint64_t revision;WGPUBindGroup *before_groups;const ProjectDraw *before_draws;const uint32_t *before_order;
    uint32_t before_draw_count,before_frame_count,before_group_count;int before_enabled,before_has_frame;
    WGPUDevice before_device;WGPUBindGroupLayout before_layout;WGPUBuffer before_transform;WGPUSampler before_sampler;
    WGPUBuffer before_vertices,vertices;uint32_t before_vertex_capacity;uint64_t before_frame_revision;
    WGPUBindGroup *groups;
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
    }free(p->windows);}
    release_project_images(p->images,p->image_count);free(p);
}
/* Returns NULL on failure with all currently active resources unchanged. */
static StagedProjectGpu *stage_project_gpu(Gpu *const *windows,uint32_t window_count,
    const ProjectImageInput *images,uint32_t image_count,const ProjectDraw *draws,
    const uint32_t *order,uint32_t draw_count,const float *points,uint32_t point_count,
    uint64_t revision,uint64_t frame_revision) {
    if(!windows||!window_count||window_count>64||!images||!image_count||!draws||!order||!draw_count||!points||!point_count||point_count%3||!revision||!frame_revision)return NULL;
    if((uint64_t)window_count*draw_count>1000000u || (uint64_t)point_count*32>SIZE_MAX || (uint64_t)point_count*32*window_count>512u*1024u*1024u)return NULL;
    Gpu *g=windows[0];if(!g||!g->shared||!g->device||!g->queue||revision==g->shared->project_revision)return NULL;
    SharedGpu *shared=g->shared;
    for(uint32_t i=0;i<window_count;i++){
        Gpu *w=windows[i];if(!w||w->shared!=shared||w->device!=g->device||!w->project_layout||!w->project_transform||!w->text_sampler)return NULL;
        for(uint32_t j=0;j<i;j++)if(windows[j]==w)return NULL;
    }
    uint8_t *seen=calloc(draw_count,1);if(!seen)return NULL;
    for(uint32_t i=0;i<draw_count;i++){
        if(order[i]>=draw_count||seen[order[i]]||draws[i].image>=image_count||draws[i].mask>=image_count||draws[i].first%3||draws[i].count%3||draws[i].first>point_count||draws[i].count>point_count-draws[i].first){free(seen);return NULL;}seen[order[i]]=1;
    }free(seen);
    for(size_t i=0;i<(size_t)point_count*8;i++)if(!isfinite(points[i]))return NULL;
    WGPULimits limits=WGPU_LIMITS_INIT;if(wgpuDeviceGetLimits(g->device,&limits)!=WGPUStatus_Success||(uint64_t)point_count*32>limits.maxBufferSize)return NULL;
    StagedProjectGpu *p=calloc(1,sizeof(*p));if(!p)return NULL;
    p->shared=shared;p->before_revision=shared->project_revision;p->before_masks=shared->project_mask_revision;p->before_order=shared->project_order_revision;
    p->before_images=shared->project_images;p->before_order_source=shared->project_order_source;p->before_order_count=shared->project_order_count;p->before_image_count=shared->project_count;p->before_device=shared->device;p->before_queue=shared->queue;
    p->image_count=image_count;p->window_count=window_count;p->draw_count=draw_count;p->vertex_count=point_count;p->revision=revision;p->frame_revision=frame_revision;p->draws=draws;p->order=order;
    p->images=calloc(image_count,sizeof(*p->images));p->windows=calloc(window_count,sizeof(*p->windows));if(!p->images||!p->windows)goto fail;
    for(uint32_t i=0;i<image_count;i++){
        uint32_t w=images[i].width,h=images[i].height;
        if(!images[i].rgba||!w||!h||w>limits.maxTextureDimension2D||h>limits.maxTextureDimension2D||w>UINT32_MAX/4||(size_t)h>SIZE_MAX/(w*4))goto fail;
        WGPUTextureDescriptor td=WGPU_TEXTURE_DESCRIPTOR_INIT;td.size=(WGPUExtent3D){w,h,1};td.dimension=WGPUTextureDimension_2D;td.format=WGPUTextureFormat_RGBA8Unorm;td.mipLevelCount=1;td.sampleCount=1;td.usage=WGPUTextureUsage_TextureBinding|WGPUTextureUsage_CopyDst;
        p->images[i].width=w;p->images[i].height=h;p->images[i].texture=wgpuDeviceCreateTexture(g->device,&td);if(!p->images[i].texture)goto fail;
        p->images[i].view=wgpuTextureCreateView(p->images[i].texture,NULL);if(!p->images[i].view)goto fail;
        WGPUTexelCopyTextureInfo dst=WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;dst.texture=p->images[i].texture;dst.aspect=WGPUTextureAspect_All;
        WGPUTexelCopyBufferLayout layout=WGPU_TEXEL_COPY_BUFFER_LAYOUT_INIT;layout.bytesPerRow=w*4;layout.rowsPerImage=h;WGPUExtent3D extent={w,h,1};
        wgpuQueueWriteTexture(g->queue,&dst,images[i].rgba,(size_t)w*h*4,&layout,&extent);
    }
    for(uint32_t i=0;i<window_count;i++){
        Gpu *w=windows[i];StagedProjectWindow *slot=&p->windows[i];slot->gpu=w;slot->revision=w->project_revision;slot->before_groups=w->project_groups;slot->before_draws=w->project_draws;slot->before_order=w->project_order;
        slot->before_draw_count=w->project_draw_count;slot->before_frame_count=w->project_frame_count;slot->before_group_count=w->project_group_count;slot->before_enabled=w->project_enabled;slot->before_has_frame=w->project_has_frame;
        slot->before_device=w->device;slot->before_layout=w->project_layout;slot->before_transform=w->project_transform;slot->before_sampler=w->text_sampler;
        slot->before_vertices=w->project_vertices;slot->before_vertex_capacity=w->project_vertex_capacity;slot->before_frame_revision=w->project_frame_revision;
        WGPUBufferDescriptor bd=WGPU_BUFFER_DESCRIPTOR_INIT;bd.size=(uint64_t)point_count*32;bd.usage=WGPUBufferUsage_Vertex|WGPUBufferUsage_CopyDst;
        slot->vertices=wgpuDeviceCreateBuffer(g->device,&bd);if(!slot->vertices)goto fail;wgpuQueueWriteBuffer(g->queue,slot->vertices,0,points,(size_t)point_count*32);
#ifdef PROJECT_TEST_FAILURES
        if(project_test_fail_stage==3)goto fail;
#ifdef NATIVE_GPU_SCOPED_STAGE
        /* Validation failure injection remains within the enclosing scope. */
        if(project_test_fail_stage==5){WGPUBufferDescriptor bad=WGPU_BUFFER_DESCRIPTOR_INIT;bad.size=4;bad.usage=0;WGPUBuffer invalid=wgpuDeviceCreateBuffer(g->device,&bad);if(invalid)wgpuBufferRelease(invalid);}
#endif
#endif
        slot->groups=calloc(draw_count,sizeof(*slot->groups));if(!slot->groups)goto fail;
        for(uint32_t j=0;j<draw_count;j++){
            WGPUBindGroupEntry entries[3]={WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT,WGPU_BIND_GROUP_ENTRY_INIT};entries[0].binding=0;entries[0].textureView=p->images[draws[j].image].view;entries[1].binding=1;entries[1].sampler=w->text_sampler;entries[2].binding=2;entries[2].textureView=p->images[draws[j].mask].view;
            WGPUBindGroupDescriptor desc=WGPU_BIND_GROUP_DESCRIPTOR_INIT;desc.layout=w->project_layout;desc.entryCount=3;desc.entries=entries;
            slot->groups[j]=wgpuDeviceCreateBindGroup(w->device,&desc);if(!slot->groups[j])goto fail;
#ifdef PROJECT_TEST_FAILURES
            if(project_test_fail_stage==4 || (project_test_fail_stage==6 && i==1))goto fail;
#endif
        }
    }
    return p;
fail:discard_staged_project(p);return NULL;
}
/* Caller must verify project epoch and CPU plan immediately before this call.
 * A stale result keeps both the active scene and candidate intact. On success
 * consumes p; all involved window handles must still be alive. */
static int commit_staged_project(StagedProjectGpu *p) {
    if(!p||!p->shared)return 0;SharedGpu *s=p->shared;
    if(s->project_revision!=p->before_revision||s->project_mask_revision!=p->before_masks||s->project_order_revision!=p->before_order||s->project_images!=p->before_images||s->project_order_source!=p->before_order_source||s->project_order_count!=p->before_order_count||s->project_count!=p->before_image_count||s->device!=p->before_device||s->queue!=p->before_queue)return 0;
    for(uint32_t i=0;i<p->window_count;i++){
        StagedProjectWindow *slot=&p->windows[i];Gpu *g=slot->gpu;
        if(!g||g->shared!=s||g->project_revision!=slot->revision||g->project_vertices!=slot->before_vertices||g->project_vertex_capacity!=slot->before_vertex_capacity||g->project_frame_revision!=slot->before_frame_revision||g->project_groups!=slot->before_groups||g->project_draws!=slot->before_draws||g->project_order!=slot->before_order||g->project_draw_count!=slot->before_draw_count||g->project_frame_count!=slot->before_frame_count||g->project_group_count!=slot->before_group_count||g->device!=slot->before_device||g->project_layout!=slot->before_layout||g->project_transform!=slot->before_transform||g->text_sampler!=slot->before_sampler||g->project_enabled!=slot->before_enabled||g->project_has_frame!=slot->before_has_frame)return 0;
    }
    /* Only non-failing ownership transfers occur after validation. */
    for(uint32_t i=0;i<p->window_count;i++){
        StagedProjectWindow *slot=&p->windows[i];Gpu *g=slot->gpu;clear_project_groups(g);
        g->project_groups=slot->groups;slot->groups=NULL;g->project_group_count=p->draw_count;g->project_revision=p->revision;
        if(g->project_vertices)wgpuBufferRelease(g->project_vertices);g->project_vertices=slot->vertices;slot->vertices=NULL;g->project_vertex_capacity=p->vertex_count;g->project_frame_revision=p->frame_revision;
        g->project_draws=p->draws;g->project_order=p->order;g->project_draw_count=p->draw_count;g->project_frame_count=p->vertex_count;g->project_has_frame=1;g->project_enabled=1;
    }
    release_project_images(s->project_images,s->project_count);s->project_images=p->images;p->images=NULL;s->project_count=p->image_count;s->project_revision=p->revision;
    s->project_mask_revision=p->frame_revision;s->project_order_revision=p->frame_revision;s->project_order_source=p->order;s->project_order_count=p->draw_count;
    discard_staged_project(p);return 1;
}
