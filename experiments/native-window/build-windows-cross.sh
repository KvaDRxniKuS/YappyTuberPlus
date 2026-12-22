#!/usr/bin/env bash
# Experimental Windows GNU cross-build. SDKs and the linker must be supplied locally.
# Does not download, package, or run third-party binaries.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
: "${WINDOWS_CC:?Set WINDOWS_CC to a Windows GNU C compiler/linker}"
: "${WINDOWS_AR:?Set WINDOWS_AR to its archiver}"
: "${SDL_INCLUDE:?Set SDL_INCLUDE to the directory containing SDL.h and SDL_ttf.h}"
: "${SDL_LIB:?Set SDL_LIB to the SDL2 import library}"
: "${SDL_TTF_LIB:?Set SDL_TTF_LIB to the SDL2_ttf import library}"
: "${WGPU_INCLUDE:?Set WGPU_INCLUDE to the wgpu-native header directory}"
: "${WGPU_LIB:?Set WGPU_LIB to the wgpu-native import library}"
TARGET=x86_64-pc-windows-gnu
OUT="$ROOT/.cache/native-window-windows"
mkdir -p "$OUT"
"$WINDOWS_CC" -std=c11 -O2 -DHOST_WGPU -I"$SDL_INCLUDE" -c "$ROOT/experiments/native-window/sdl_host.c" -o "$OUT/sdl_host.o"
"$WINDOWS_CC" -std=c11 -O2 -DWGPU_SURFACE_LIBRARY -I"$SDL_INCLUDE" -I"$WGPU_INCLUDE" -c "$ROOT/experiments/native-window/wgpu_surface.c" -o "$OUT/wgpu_surface.o"
"$WINDOWS_AR" rcs "$OUT/libnative_host.a" "$OUT/sdl_host.o" "$OUT/wgpu_surface.o"
export CARGO_TARGET_DIR="$OUT/cargo"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$WINDOWS_CC"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_AR="$WINDOWS_AR"
args=()
if [[ -n "${RIG_DEMO_OFFLINE_CONFIG:-}" ]]; then args+=(--offline --config "$RIG_DEMO_OFFLINE_CONFIG"); fi
cargo build --manifest-path "$ROOT/experiments/native-window/rig-demo/Cargo.toml" --target "$TARGET" "${args[@]}"
rustc --target "$TARGET" --edition=2021 --crate-name native_ui_core --crate-type rlib "$ROOT/crates/native-ui-core/src/lib.rs" -o "$OUT/libnative_ui_core.rlib"
rustc --target "$TARGET" --edition=2021 --cfg surface -A dead_code "$ROOT/experiments/native-window/main.rs" \
  --extern "native_ui_core=$OUT/libnative_ui_core.rlib" \
  --extern "native_window_rig_demo=$CARGO_TARGET_DIR/$TARGET/debug/libnative_window_rig_demo.rlib" \
  -L "dependency=$CARGO_TARGET_DIR/$TARGET/debug/deps" -L "dependency=$CARGO_TARGET_DIR/debug/deps" \
  -L "native=$OUT" -l static=native_host -l user32 -C "linker=$WINDOWS_CC" \
  -C "link-arg=$WGPU_LIB" -C "link-arg=$SDL_LIB" -C "link-arg=$SDL_TTF_LIB" \
  -o "$OUT/ui-surface.exe"
printf 'Built %s (Windows execution not tested)\n' "$OUT/ui-surface.exe"
