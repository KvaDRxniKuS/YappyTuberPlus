/* Exercise fixture resource sharing and failure cleanup without GPU hardware. */
#define wgpuDeviceCreateTexture mock_create_texture
#define wgpuTextureCreateView mock_create_view
#define wgpuDeviceCreateBindGroup mock_create_group
#define wgpuQueueWriteTexture mock_write_texture
#define wgpuBindGroupRelease mock_release_group
#define wgpuTextureViewRelease mock_release_view
#define wgpuTextureRelease mock_release_texture
#define WGPU_SURFACE_LIBRARY
#include "wgpu_surface.c"
#include <assert.h>
#include <stdint.h>
static int textures,views,groups,writes,freed_textures,freed_views,freed_groups,fail_group_at,fail_texture_at;
WGPUTexture mock_create_texture(WGPUDevice d,const WGPUTextureDescriptor *desc) {
    (void)d;assert(desc->size.width==64 && desc->size.height==64);textures++;
    return textures==fail_texture_at ? NULL:(WGPUTexture)(uintptr_t)(textures+1);
}
WGPUTextureView mock_create_view(WGPUTexture t,const WGPUTextureViewDescriptor *desc) {
    (void)desc;assert(t);views++;return (WGPUTextureView)(uintptr_t)(views+1);
}
WGPUBindGroup mock_create_group(WGPUDevice d,const WGPUBindGroupDescriptor *desc) {
    (void)d;assert(desc->entryCount==2 && desc->entries[0].textureView);groups++;
    return groups==fail_group_at ? NULL:(WGPUBindGroup)(uintptr_t)(groups+1);
}
void mock_write_texture(WGPUQueue q,const WGPUTexelCopyTextureInfo *dst,const void *data,size_t size,const WGPUTexelCopyBufferLayout *layout,const WGPUExtent3D *extent) {
    (void)q;assert(dst->texture && data && size==64*64*4 && layout->bytesPerRow==256 && extent->depthOrArrayLayers==1);writes++;
}
void mock_release_group(WGPUBindGroup v) {assert(v);freed_groups++;}
void mock_release_view(WGPUTextureView v) {assert(v);freed_views++;}
void mock_release_texture(WGPUTexture v) {assert(v);freed_textures++;}
int main(void) {
    static uint8_t pixels[FIXTURE_TEXTURES*FIXTURE_SIDE*FIXTURE_SIDE*4];
    SharedGpu shared={0};Gpu a={0},b={0},c={0};a.shared=b.shared=c.shared=&shared;
    assert(surface_fixture_textures(&a,pixels,sizeof(pixels),1));
    assert(textures==100 && views==100 && writes==100 && groups==100);
    assert(surface_fixture_textures(&b,pixels,sizeof(pixels),1));
    assert(textures==100 && views==100 && writes==100 && groups==200);
    clear_fixture(&a);assert(freed_groups==100 && freed_textures==0 && freed_views==0 && shared.fixture_ready);
    assert(surface_fixture_textures(&b,pixels,sizeof(pixels),1));assert(groups==200);
    fail_group_at=groups+4;
    assert(!surface_fixture_textures(&c,pixels,sizeof(pixels),1));
    assert(!c.fixture_ready && shared.fixture_ready && freed_groups==103 && freed_textures==0);
    clear_fixture(&b);clear_shared_fixture(&shared);
    assert(freed_groups==203 && freed_textures==100 && freed_views==100);
    fail_group_at=0;fail_texture_at=textures+4;
    assert(!surface_fixture_textures(&a,pixels,sizeof(pixels),1));
    assert(!shared.fixture_ready && !a.fixture_ready && freed_textures==103 && freed_views==103);
    fail_texture_at=0;assert(surface_fixture_textures(&a,pixels,sizeof(pixels),1));
    clear_fixture(&a);clear_shared_fixture(&shared);
    assert(freed_textures==203 && freed_views==203 && freed_groups==303);
    return 0;
}
