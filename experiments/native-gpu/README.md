# Native offscreen rendering probe

Standalone research harness, **not used by the application**. Rust builds triangle scenes; the C bridge submits a wgpu-native render pass and reads a small offscreen texture back. It checks premultiplied alpha, texture UVs and transparent borders, order, moving geometry, invalid input, and 100 separate 10×10 grids. The texture input must already be premultiplied RGBA8; conversion from application images is not implemented. The grid scene expands indices into triangles. An experimental single-thread-owned context retains its device, pipeline, fixed-capacity buffers and multiple separately bound textures across frame calls. Ordered draw ranges are validated before rendering and each is separately MSAA-resolved and composited; treating multiple objects as one range is not equivalent at overlapping antialiased edges. Rust owns texture handles and drops them before the context. Each frame waits for completion, with optional synchronous CPU readback. Its Rust wrapper rejects empty or oversized scenes and invalid output buffers; capacity is a property of this probe, not a project limit. The fixed-size texture contents, including retained layer and raster-mask textures, can be replaced in place; invalid byte counts or dimensions are rejected without modifying it. The offscreen target can be resized by recreating size-dependent resources, with invalid sizes rejected. This does not resize a window. Replacing the dimensions of an existing texture, removing textures before context teardown, device-loss recovery and a window are not implemented. The original prepacked test helper still creates and destroys a context per invocation. This is not an interactive rendering loop.

Linux x86-64 requirements: rustc, gcc, ar, a working Vulkan implementation, and the extracted npm package `@wgpu-bun/linux-x64@29.1.0` (wgpu-native **v29.0.1.1**). This exact version is required: the bridge relies on its synchronous adapter/device callbacks and `wgpuDevicePoll` for mapping; `wgpuInstanceWaitAny` is unimplemented in that version. Do not substitute a different WebGPU implementation. Example:

```sh
npm pack @wgpu-bun/linux-x64@29.1.0
mkdir -p .cache/wgpu-probe
tar -xzf wgpu-bun-linux-x64-29.1.0.tgz -C .cache/wgpu-probe
WGPU_SDK="$PWD/.cache/wgpu-probe/package" bash experiments/native-gpu/run-linux.sh
```

To compare one 2×2 textured rectangle against the current browser renderer, first save the probe's premultiplied output, then run the optional Playwright test (requires a working browser and application dev-server dependencies):

```sh
export NATIVE_GPU_TEXTURE_OUTPUT="$PWD/.cache/native-gpu-probe/texture.rgba"
export NATIVE_GPU_ROTATED_OUTPUT="$PWD/.cache/native-gpu-probe/rotated.rgba"
export NATIVE_GPU_LAYERS_OUTPUT="$PWD/.cache/native-gpu-probe/layers.rgba"
export NATIVE_GPU_ROTATED_LAYERS_OUTPUT="$PWD/.cache/native-gpu-probe/rotated-layers.rgba"
export NATIVE_GPU_COINCIDENT_LAYERS_OUTPUT="$PWD/.cache/native-gpu-probe/coincident.rgba"
export NATIVE_GPU_MASK_OUTPUT="$PWD/.cache/native-gpu-probe/mask.rgba"
export NATIVE_GPU_MASK_INVERSE_OUTPUT="$PWD/.cache/native-gpu-probe/mask-inverse.rgba"
export NATIVE_GPU_MASK_HALF_OUTPUT="$PWD/.cache/native-gpu-probe/mask-half.rgba"
export NATIVE_GPU_MASK_HALF_INVERSE_OUTPUT="$PWD/.cache/native-gpu-probe/mask-half-inverse.rgba"
export NATIVE_GPU_MASK_ROTATED_OUTPUT="$PWD/.cache/native-gpu-probe/mask-rotated.rgba"
export NATIVE_GPU_MASK_BLUR_05_OUTPUT="$PWD/.cache/native-gpu-probe/blur05.rgba"
export NATIVE_GPU_MASK_BLUR_1_OUTPUT="$PWD/.cache/native-gpu-probe/blur1.rgba"
export NATIVE_GPU_MASK_BLUR_OUTPUT="$PWD/.cache/native-gpu-probe/blur2.rgba"
export NATIVE_GPU_MASK_BLUR_4_OUTPUT="$PWD/.cache/native-gpu-probe/blur4.rgba"
export NATIVE_GPU_MASK_BLUR_8_OUTPUT="$PWD/.cache/native-gpu-probe/blur8.rgba"
export NATIVE_GPU_MASK_BLUR_INVERSE_OUTPUT="$PWD/.cache/native-gpu-probe/blur-inverse.rgba"
WGPU_SDK="$PWD/.cache/wgpu-probe/package" bash experiments/native-gpu/run-linux.sh
npx playwright test tests/e2e/native-gpu-texture-parity.spec.ts
```

The test compares premultiplied RGBA with tolerance 3/255, since Canvas `getImageData` returns straight alpha. It skips without the environment variable. A second test compares a rotated, fractional-position rectangle with UVs outside the image and 0.75 opacity. The probe reflects clip-space Y and reverses the resolved image in a second GPU pass to investigate MSAA sample orientation differences with WebGL; CPU readback no longer reverses rows. On the tested SwiftShader setup both comparisons pass; this is not a presentation solution or permission to enable the native path. Test results depend on the adapters; inspect the logged differences. A third test checks two aligned translucent meshes with different textures against the existing separately composited browser meshes. A fourth checks two overlapping rotated translucent meshes at fractional coordinates; a fifth checks coincident antialiased edges. Four further tests compare screen-sized raster alpha masks, their inverse and full/half strength to Canvas destination-in/out and sequential source-over. A final test checks a rotated half-strength masked mesh over a translucent layer. Six tests compare a Gaussian raster feather at selected radii (including one inverted half-strength case) against Canvas blur. All sixteen tests skip independently without their output environment variables. They do not establish general pixel parity. 

To run an optional synthetic timing including scene generation, device setup and 30 synchronously read-back frames:

```sh
NATIVE_GPU_BENCH=1 WGPU_SDK="$PWD/.cache/wgpu-probe/package" bash experiments/native-gpu/run-linux.sh
```

It builds all 30 expanded-vertex frames in memory first (about 47 MB of vertex data), uses one 1×1 texture and a 64×64 offscreen target with 4× MSAA and a GPU flip pass, and alternates vertex positions. The prepacked timing includes setup and readback; scene construction is timed separately. Additional timings measure uploads, draws and completion waits on an existing context without readback, including 100 separately resolved/composited layers. The one-draw benchmark groups the entire synthetic scene into one range and is not visually equivalent for overlapping objects. Neither includes a window, presentation or real scene evaluation. It is not representative of real application rendering, GPU timing, display presentation, IPC, or FPS; results from software Vulkan are not hardware results.

Output identifies the adapter and backend; SwiftShader is software rendering, not evidence of a physical GPU test. This deliberately does not implement general Canvas/WebGL parity, application mask generation, transforms or feather, blend modes beyond source-over, clipping, texture cache eviction and full application resource management, native window presentation, loss recovery, application fallback, Windows, IPC, or OBS. No user-facing native viewport has been implemented. Never enable this probe in production.

The mask experiment uses a separable Gaussian (horizontal GPU pass and vertical sampling during composite) with an extra full-target RGBA8 intermediate. The radius is limited to 8 pixels **in the probe only**, not a product setting or project limit. Only selected scenarios have been compared; broader parity and full-resolution memory/performance testing are needed. It accepts a pre-rasterized, top-down alpha texture exactly the target size and supports normal/inverted compositing and fractional strength for the supplied raster. It does not rasterize project mask shapes or files, apply mask transforms, cache mask bind groups, or automatically regenerate masks on target resize. It is not the application mask implementation.

For an in-process `rig-core` geometry test using the repository's synthetic stress project and its textures, see [`scene-probe/README.md`](scene-probe/README.md). It is still separate from the application and only supports a narrow rest-pose fixture.
