# Stress fixture → Rust scene → offscreen GPU

This is a separate research executable, **not used by the app**. It loads the checked-in `benchmarks/mesh-stress-100x100.yappy.json`, compiles its `artMesh` through `rig-core::NativeMeshScene`, evaluates the rest pose in memory, expands indices to triangles and sends each object and its own texture to the offscreen GPU harness. Frames cycle through rest, a synthetic offset to `v0`, and synthetic offsets to every vertex of each object. This is not the fixture's scripted animation or the editor's continuous editing workload.

The deliberately narrow loader supports the checked-in fixture's flat sprites, base position/rotation/scale/skew, pivot, and `artPose`; it ignores scripts/states and rejects masks, parents, and non-default visibility and layer. Static opacity is experimental and has a documented parity failure below. It is **not** a general project loader. The texture preparation script only accepts this fixture's 8-bit RGBA PNGs with unfiltered rows; it is not a general PNG decoder. Generated texture data includes the exact object ID and original image string, so a stale or reordered cache is rejected. Do not use this for arbitrary user projects.

Requirements: Linux, Node, Rust/Cargo, gcc/ar and extracted `@wgpu-bun/linux-x64@29.1.0` SDK; correct Vulkan driver as in the parent README. From repository root:

```sh
export WGPU_SDK="$PWD/.cache/wgpu-probe/package"
export LD_LIBRARY_PATH="$WGPU_SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
node experiments/native-gpu/scene-probe/prepare-stress.mjs
export NATIVE_GPU_SCENE_OUTPUT="$PWD/.cache/native-gpu-probe/scene.rgba"
export NATIVE_GPU_SCENE_MOVED_OUTPUT="$PWD/.cache/native-gpu-probe/scene-moved.rgba"
export NATIVE_GPU_SCENE_FULL_OUTPUT="$PWD/.cache/native-gpu-probe/scene-full.rgba"
cargo run --release --manifest-path experiments/native-gpu/scene-probe/Cargo.toml
npx playwright test tests/e2e/native-gpu-scene-probe.spec.ts
```

The optional `NATIVE_GPU_SCENE_SIZE` (default 128, experimental maximum 2048) and `NATIVE_GPU_SCENE_FRAMES` (default 3) configure this standalone harness, not project limits. Set the same size for the Playwright comparison. The tests independently draw the fixture **rest pose**, a synthetic v0 offset, and a synthetic all-vertex offset, using the existing browser `drawArtMesh` implementation; it skips if no output path is supplied. It does not execute the app's scene compositor or runtime scripts. The output is premultiplied RGBA8.

For the checked-in 200-object fixture, pass its path and a separate texture-cache path to `prepare-stress.mjs` and the Rust executable, and set `NATIVE_GPU_SCENE_FIXTURE` to the same fixture for Playwright.

Timing reports fixture loading/mesh validation, device setup/texture writes, synthetic pose construction, geometry evaluation/expansion, GPU submission plus synchronous readback, teardown and total; total includes optional output-file writing. PNG decoding/preparation is a separate Node step and is **excluded**. Timings do not include a native window, actual input/editing, project persistence, scripting, IPC, app compositing, Tauri, OBS or game contention. SwiftShader is software Vulkan and does not measure physical GPU performance or app FPS.

To distinguish the synchronous GPU readback cost from submission plus blocking device wait, set `NATIVE_GPU_SCENE_FRAMES=10` and `NATIVE_GPU_SCENE_SKIP_INTERMEDIATE_READBACK=1`. The first three correctness frames and the last frame still read back; with resize enabled frames 4–6 also read back. Other intermediate frames submit and wait without reading. A final rest frame is checked against the first when applicable. Output reports counts and timings separately. The two categories can contain different poses and warm-up effects, so their averages are not a controlled measurement of readback overhead. The wait still serializes every frame and is not a presentation/FPS benchmark.

To test an actual offscreen resource resize while retaining the same device, textures and mesh scene, set `NATIVE_GPU_SCENE_FRAMES=4`, `NATIVE_GPU_SCENE_RESIZE_SIZE=256` and `NATIVE_GPU_SCENE_RESIZED_OUTPUT` to an output file. After the first three poses the context resizes and renders a rest frame; the fourth Playwright case compares that file at the resized dimensions. This is not window/surface resizing or DPI handling. The resize timing only covers the API call, not necessarily deferred GPU allocation or the subsequent frame.

With `NATIVE_GPU_SCENE_FRAMES=6`, also set `NATIVE_GPU_SCENE_RESIZED_MOVED_OUTPUT` and `NATIVE_GPU_SCENE_RESIZED_FULL_OUTPUT` to compare both changed poses after the resize.

To reproduce a synthetic fixture with static rotation, nonuniform scale and skew, run `node experiments/native-gpu/scene-probe/prepare-transforms.mjs`, pass `.cache/native-gpu-probe/stress-transforms.json` as the Rust fixture argument, and set `NATIVE_GPU_SCENE_FIXTURE` to that same path for Playwright. It shares the original fixture texture data. Dynamic transform scripts and hierarchy are not evaluated.

## Known overlap mismatch

`node experiments/native-gpu/scene-probe/prepare-transforms.mjs` followed by `node experiments/native-gpu/scene-probe/prepare-opacity.mjs` produces a synthetic overlapping fixture with static opacity. Pass `.cache/native-gpu-probe/stress-opacity.json` to the Rust executable, set `NATIVE_GPU_SCENE_FIXTURE` to the same path and `NATIVE_GPU_SCENE_SIZE=256` for both, then compare the three output files as above. On Linux SwiftShader, rest and the single-vertex pose have 10 channels >3/255, maximum 12/255; the all-vertex pose had none. Default parity tests intentionally fail for those two cases. For a diagnostic run that **asserts the known mismatch** instead, set `NATIVE_GPU_SCENE_EXPECT_OVERLAP_FAILURE=1` for Playwright only; it does not suppress other test errors. Set `NATIVE_GPU_OPAQUE=1` when generating a different output file to reproduce the related fully opaque overlapping case (20 channels >3/255, max 16/255 in the same environment). The common cause is not established; this prevents claiming general overlap/opacity parity or enabling a native renderer.

The mismatch also reproduces with a single opaque sprite (`detail_18`): after generating `stress-transforms.json`, run `NATIVE_GPU_OPAQUE=1 node experiments/native-gpu/scene-probe/prepare-opacity.mjs .cache/native-gpu-probe/stress-transforms.json .cache/native-gpu-probe/stress-overlap.json`, then `node experiments/native-gpu/scene-probe/prepare-isolated.mjs` and `node experiments/native-gpu/scene-probe/prepare-stress.mjs .cache/native-gpu-probe/stress-one.json .cache/native-gpu-probe/stress-one.bin`. Run the probe with these last two files, `NATIVE_GPU_SCENE_SIZE=256`, `NATIVE_GPU_SCENE_FRAMES=1`, and an output file. Compare only `--grep 'fixture rest'` with the same fixture and size; the diagnostic flag asserts a mismatch. The synthetic movement may not change visible pixels for this single small sprite, so one frame avoids the probe's movement assertion. This narrows the issue beyond inter-object blending but does not establish its cause.

`NATIVE_GPU_SCENE_FIXTURE` plus `NATIVE_GPU_SCENE_TEXTURES` also enable `tests/e2e/native-gpu-fixture-textures.spec.ts`: it independently uploads each PNG via browser WebGL with premultiplication and compares the uploaded texture bytes to the prepared cache. Exact comparison is a test of this environment, not a guarantee across all browser/driver combinations. Use the isolated fixture when debugging a single sprite.

`node experiments/native-gpu/scene-probe/prepare-solid.mjs` creates a copy of the isolated fixture with a solid white 64×64 PNG; prepare a new YTX2 file for it. At 256×256 the selected Linux SwiftShader run matched WebGL exactly. It is a diagnostic control, not a replacement for the original texture or a general parity fix.

`node experiments/native-gpu/scene-probe/prepare-quad.mjs` creates another control from the isolated fixture, retaining the original image and four outer corner vertices but replacing the 162 regular faces with two. Prepare a separate texture cache and compare its rest frame. In the chosen Linux SwiftShader run the two-face control had max 1/255 and no channels above 3/255; the original mesh differed. This is not a general topology simplification: it cannot preserve arbitrary deformations or holes.

For the isolated 64×64-texture fixture, `NATIVE_GPU_SCENE_VISUALIZE_UV=1` on both the native run and Playwright replaces texture output with `fract(uv * 64)` in their shaders. Playwright patches only the served test response; application source is unchanged. Supply a separate RGBA output and use `NATIVE_GPU_SCENE_EXPECT_OVERLAP_FAILURE=1` with the isolated rest case to assert the observed discrepancy. This diagnostic is specific to 64×64 textures; wraparound makes numerical pixel differences discontinuous, and it is not image parity or a production rendering mode.

For investigation only, `NATIVE_GPU_SCENE_PRETRANSFORM_REF=1` makes the browser test pretransform positions using the probe's CPU/Float32 path. Use it only with `NATIVE_GPU_SCENE_VISUALIZE_UV=1`, the isolated 256px fixture and `--grep 'fixture rest'`. This changes the reference, so its result must never be presented as application parity. In the selected SwiftShader run the diagnostic count dropped from 19 to 1 channel above 3/255; a `fract` discontinuity makes the remaining maximum misleading.

### One-face diagnostic

The original mismatch at `(225,31)` can be reproduced with face 33
`[v17,v28,v27]` alone, while **retaining all 100 vertices**. This matters:
the browser computes mesh bounds over the vertices, including unused ones, and
changing them changes its local offscreen viewport. Removing faces can introduce
new edges, so the diagnostic assertion specifically checks the alpha difference
at the original pixel, not merely any newly introduced difference.

After preparing `stress-one.json` and `stress-one.bin` as described above:

```sh
node experiments/native-gpu/scene-probe/prepare-triangle.mjs
export NATIVE_GPU_SCENE_FIXTURE="$PWD/.cache/native-gpu-probe/stress-one-triangle.json"
export NATIVE_GPU_SCENE_OUTPUT="$PWD/.cache/native-gpu-probe/scene-one-triangle.rgba"
export NATIVE_GPU_SCENE_SIZE=256 NATIVE_GPU_SCENE_FRAMES=1
cargo run --release --manifest-path experiments/native-gpu/scene-probe/Cargo.toml -- "$NATIVE_GPU_SCENE_FIXTURE" .cache/native-gpu-probe/stress-one.bin
NATIVE_GPU_SCENE_EXPECT_TRIANGLE_MISMATCH=1 NATIVE_GPU_SCENE_PIXEL_DETAILS=1 npx playwright test tests/e2e/native-gpu-scene-probe.spec.ts --grep 'fixture rest'
```

The texture cache is reusable because object ID and source image are unchanged.
On the selected Linux SwiftShader run, native alpha at `(225,31)` was 188 and
browser alpha was 204, the same difference as the original fixture; four channels
were >3/255 and the maximum was 16/255. This mode **asserts a known failure**, not
parity. A separate copy of the one-face fixture with a solid white texture and
newly prepared texture cache matched exactly (max 0) on that setup. This narrows
the repro to sampling/interpolation or an interaction with the textured pixel,
but does not establish the root cause or rule out coverage-related interaction.

With those generated files, `node experiments/native-gpu/scene-probe/analyze-triangle.mjs`
computes a simplified CPU barycentric interpolation at pixel center and a
bilinear sample from the prepared texture. It assumes opaque output, full
sample coverage, no border/clamp and LOD 0; it does not model float rounding,
MSAA, implementation-specific rasterization or the browser Canvas copy. In the
selected run its estimated `[105.81,82.14,104.33,188.69]` was close to native
`[106,82,104,188]`; subtracting 0.001 from **u only** in the calculation gave
`[114.97,89.24,113.36,205.01]`, numerically close to the browser's premultiplied
pixel `[114.4,88.8,112.8,204]`. The white-texture native control at the pixel
was fully opaque. This is evidence consistent with a small coordinate/sampling
difference, not a measurement of the browser's actual UV or a valid fixed bias.
Never apply that trial offset as a fix; it was chosen only to illustrate sensitivity.

For a more direct diagnostic of the U varying in the fully covered pixel,
set `NATIVE_GPU_SCENE_PACK_UV=1` for **both** the native probe and the browser
comparison, use the one-face fixture and a separate output file, then run the
`fixture rest` test. The diagnostic shaders encode `floor(u*256)` and
`fract(u*256)` in R and G; the test verifies alpha 255 and decodes only pixel
`(225,31)`. This packing is not valid for partially covered pixels, out-of-range
U, or as a general image error metric. It replaces the normal fragment shader
and therefore measures the diagnostic shader's interpolant rather than proving
identical interpolation in the unmodified program. At the selected SwiftShader
setup the encoded samples were native `[211,12,251,255]` and browser
`[210,205,2,255]`, giving U ≈ 0.824403 versus 0.823453 (difference ≈ 0.000950;
8-bit quantization applies). This supports a differing interpolant in this
experiment, but does not identify whether the cause is coordinate transforms,
rasterization, interpolation rules, or an implementation-specific difference.
Do not apply a fixed offset to production rendering.

To compare that packed-U diagnostic against the intentionally modified browser
reference, also set `NATIVE_GPU_SCENE_PRETRANSFORM_REF=1` for Playwright. On the
selected SwiftShader run, the focus pixel encoded the same `[211,12,251,255]`
on both sides (difference 0 at this encoding's precision), instead of the
~0.000950 difference with the normal reference. This is a controlled diagnostic
showing dependence on the vertex transformation path, **not** a production
parity pass or proof of a particular arithmetic/rasterization cause.

To investigate **why** those transformed paths differ, set
`NATIVE_GPU_TRANSFORM_DIAG=1` with the one-face `NATIVE_GPU_SCENE_FIXTURE` and
run `npx playwright test tests/e2e/native-gpu-transform-diagnostic.spec.ts`.
The test records the real browser draw's matrix, input positions and viewport;
a separate WebGL transform-feedback program evaluates the same vertex-matrix
expression. It compares these outputs with a CPU/Float32 reconstruction of the
native probe transform. On the selected SwiftShader run, v27's X was about
224.4062557 in the browser reconstruction and 224.4062424 in the native
reconstruction. These straddle 224.40625, the midpoint between two 1/16-pixel
positions. A hypothetical nearest-1/16 quantization of all three vertices gives
U values 0.823454 and 0.824407 at the focus pixel, close to the independently
packed-shader estimates 0.823453 and 0.824403. This is a **specific, testable
hypothesis**, not proof that either driver actually snaps interpolation that way:
the transform-feedback program is separate from the original shader, and the
quantization is an assumed model. It explains why a tiny transform difference
could be amplified, but does not establish general parity or justify snapping
vertices or inserting a bias. Confirm the mechanism under controlled perturbation
and on other drivers before choosing a fix.

For a controlled perturbation, run `prepare-triangle-perturb.mjs minus` and
`prepare-triangle-perturb.mjs plus`; each changes only v27's local X by −0.01 or
+0.01 respectively. Use the generated fixture for both probe and browser, the
same original texture cache, size 256 and one rest frame. Run the normal image
comparison without a mismatch-expectation flag; run the transform test with
`NATIVE_GPU_TRANSFORM_DIAG=1 NATIVE_GPU_TRANSFORM_AWAY=1`. In the selected
SwiftShader run both directions moved the two reconstructed v27 positions to
the same side of the midpoint; the 1/16 model then predicted equal U, and the
normal image comparisons had zero channels >3/255 (max 0.224/255 and 0.4/255).
These modified fixtures are controls, not a fix for the original fixture or
proof of driver-internal rounding. Cross-driver tests remain necessary.
