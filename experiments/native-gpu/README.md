# Native offscreen rendering probe

Standalone research harness, **not used by the application**. Rust builds triangle scenes; the C bridge submits a wgpu-native render pass and reads a small offscreen texture back. It checks premultiplied alpha, order, moving geometry, invalid input, and 100 separate 10×10 grids. The latter expands indices into triangles and is a correctness smoke test, not a representative benchmark. Every invocation recreates the device and waits for readback.

Linux x86-64 requirements: rustc, gcc, ar, a working Vulkan implementation, and the extracted npm package `@wgpu-bun/linux-x64@29.1.0` (wgpu-native **v29.0.1.1**). This exact version is required: the bridge relies on its synchronous adapter/device callbacks and `wgpuDevicePoll` for mapping; `wgpuInstanceWaitAny` is unimplemented in that version. Do not substitute a different WebGPU implementation. Example:

```sh
npm pack @wgpu-bun/linux-x64@29.1.0
mkdir -p .cache/wgpu-probe
tar -xzf wgpu-bun-linux-x64-29.1.0.tgz -C .cache/wgpu-probe
WGPU_SDK="$PWD/.cache/wgpu-probe/package" bash experiments/native-gpu/run-linux.sh
```

Output identifies the adapter and backend; SwiftShader is software rendering, not evidence of a physical GPU test. This deliberately does not implement textured meshes, Canvas/WebGL parity, masks, blend modes beyond source-over, clipping, persistent resources, native window presentation, loss recovery, application fallback, Windows, IPC, or OBS. No user-facing native viewport has been implemented. Never enable this probe in production.
