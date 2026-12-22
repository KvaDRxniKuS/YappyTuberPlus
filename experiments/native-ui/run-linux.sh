#!/usr/bin/env bash
# Isolated smoke probe. Requires the pinned wgpu-native SDK and a Vulkan ICD.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDK=${WGPU_SDK:?Set WGPU_SDK to extracted @wgpu-bun/linux-x64@29.1.0 package}
OUT="$ROOT/.cache/native-ui-probe"
mkdir -p "$OUT"
unset NATIVE_GPU_SCENE_VISUALIZE_UV NATIVE_GPU_SCENE_PACK_UV
gcc -std=c11 -O2 -I"$SDK/include" -c "$ROOT/experiments/native-gpu/offscreen_bridge.c" -o "$OUT/bridge.o"
ar rcs "$OUT/libnative_gpu_bridge.a" "$OUT/bridge.o"
rustc --edition=2021 --crate-name native_ui_core --crate-type rlib "$ROOT/crates/native-ui-core/src/lib.rs" -o "$OUT/libnative_ui_core.rlib"
rustc --edition=2021 "$ROOT/experiments/native-ui/offscreen.rs" --extern "native_ui_core=$OUT/libnative_ui_core.rlib" -L "native=$OUT" -L "native=$SDK/lib" -l static=native_gpu_bridge -l dylib=wgpu_native -o "$OUT/probe"
export LD_LIBRARY_PATH="$SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$OUT/probe"
