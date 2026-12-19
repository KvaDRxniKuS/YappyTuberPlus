#!/usr/bin/env bash
# Standalone prototype only. Requires extracted @wgpu-bun/linux-x64 29.1.0 in
# WGPU_SDK, rustc, gcc and a working Vulkan ICD. No app files are modified.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDK=${WGPU_SDK:?Set WGPU_SDK to the extracted package directory}
OUT="$ROOT/.cache/native-gpu-probe"; mkdir -p "$OUT"
gcc -std=c11 -O2 -I"$SDK/include" -c "$ROOT/experiments/native-gpu/offscreen_bridge.c" -o "$OUT/bridge.o"
ar rcs "$OUT/libnative_gpu_bridge.a" "$OUT/bridge.o"
rustc --edition=2021 -O "$ROOT/experiments/native-gpu/main.rs" -L "native=$OUT" -L "native=$SDK/lib" -l static=native_gpu_bridge -l dylib=wgpu_native -o "$OUT/probe"
export LD_LIBRARY_PATH="$SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$OUT/probe"
