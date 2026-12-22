#!/usr/bin/env bash
# Experimental Rust UI + SDL2 + wgpu surface; no automatic fallback.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDL_CONFIG=${SDL_CONFIG:?Set SDL_CONFIG to the SDL2 installation sdl2-config}
SDK=${WGPU_SDK:?Set WGPU_SDK to the pinned wgpu-native SDK}
TEXT_SDK=${TEXT_SDK:?Set TEXT_SDK to the SDL2_ttf development prefix}
OUT="$ROOT/.cache/native-window"
mkdir -p "$OUT"
read -r -a cflags <<<"$("$SDL_CONFIG" --cflags)"
read -r -a libs <<<"$("$SDL_CONFIG" --static-libs)"
gcc -std=c11 -Wall -Wextra -O2 "${cflags[@]}" -I"$TEXT_SDK/include/SDL2" -DHOST_WGPU -c "$ROOT/experiments/native-window/sdl_host.c" -o "$OUT/sdl_gpu_host.o"
gcc -std=c11 -Wall -Wextra -O2 "${cflags[@]}" -I"$SDK/include" -DWGPU_SURFACE_LIBRARY -c "$ROOT/experiments/native-window/wgpu_surface.c" -o "$OUT/wgpu_surface.o"
ar rcs "$OUT/libgpu_host.a" "$OUT/sdl_gpu_host.o" "$OUT/wgpu_surface.o"
export CARGO_TARGET_DIR="$ROOT/.cache/native-rig-demo"
args=()
if [[ -n "${RIG_DEMO_OFFLINE_CONFIG:-}" ]]; then args+=(--offline --config "$RIG_DEMO_OFFLINE_CONFIG"); fi
cargo build --manifest-path "$ROOT/experiments/native-window/rig-demo/Cargo.toml" "${args[@]}"
rustc --edition=2021 --crate-name native_ui_core --crate-type rlib "$ROOT/crates/native-ui-core/src/lib.rs" -o "$OUT/libnative_ui_core.rlib"
link_args=(-C "link-arg=-L$TEXT_SDK/lib" -C link-arg=-lSDL2_ttf -C link-arg=-lfreetype -C link-arg=-lharfbuzz)
for arg in "${libs[@]}"; do link_args+=(-C "link-arg=$arg"); done
rustc --edition=2021 --cfg surface -A dead_code "$ROOT/experiments/native-window/main.rs" --extern "native_ui_core=$OUT/libnative_ui_core.rlib" --extern "native_window_rig_demo=$CARGO_TARGET_DIR/debug/libnative_window_rig_demo.rlib" -L "dependency=$CARGO_TARGET_DIR/debug/deps" -L "native=$OUT" -L "native=$SDK/lib" -l static=gpu_host -l dylib=wgpu_native "${link_args[@]}" -C link-arg=-lc -o "$OUT/ui-surface"
export LD_LIBRARY_PATH="$SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$OUT/ui-surface" "$@"
