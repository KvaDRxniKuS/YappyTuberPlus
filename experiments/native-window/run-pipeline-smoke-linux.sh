#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDL_CONFIG=${SDL_CONFIG:?Set SDL_CONFIG to the SDL2 installation sdl2-config}
SDK=${WGPU_SDK:?Set WGPU_SDK to the pinned wgpu-native SDK}
OUT="$ROOT/.cache/native-window"
mkdir -p "$OUT"
read -r -a cflags <<<"$("$SDL_CONFIG" --cflags)"
read -r -a libs <<<"$("$SDL_CONFIG" --static-libs)"
gcc -std=c11 -O2 "${cflags[@]}" -I"$SDK/include" -c "$ROOT/experiments/native-window/gpu_pipeline_smoke.c" -o "$OUT/gpu_pipeline_smoke.o"
ar rcs "$OUT/libpipeline_smoke.a" "$OUT/gpu_pipeline_smoke.o"
rustc --edition=2021 --crate-name native_ui_core --crate-type rlib "$ROOT/crates/native-ui-core/src/lib.rs" -o "$OUT/libnative_ui_core.rlib"
link_args=();for arg in "${libs[@]}"; do link_args+=(-C "link-arg=$arg");done
rustc --edition=2021 "$ROOT/experiments/native-window/gpu_pipeline_smoke.rs" --extern "native_ui_core=$OUT/libnative_ui_core.rlib" -L "native=$OUT" -L "native=$SDK/lib" -l static=pipeline_smoke -l dylib=wgpu_native "${link_args[@]}" -C link-arg=-lc -o "$OUT/pipeline-smoke"
export LD_LIBRARY_PATH="$SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$OUT/pipeline-smoke"
