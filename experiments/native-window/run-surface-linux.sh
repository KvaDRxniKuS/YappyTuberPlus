#!/usr/bin/env bash
# Experimental surface probe; exits with an error if no native backend/GPU.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDL_CONFIG=${SDL_CONFIG:?Set SDL_CONFIG to the SDL2 installation sdl2-config}
SDK=${WGPU_SDK:?Set WGPU_SDK to the pinned wgpu-native SDK}
OUT="$ROOT/.cache/native-window"
mkdir -p "$OUT"
read -r -a cflags <<<"$("$SDL_CONFIG" --cflags)"
read -r -a libs <<<"$("$SDL_CONFIG" --static-libs)"
gcc -std=c11 -Wall -Wextra -O2 "${cflags[@]}" -I"$SDK/include" "$ROOT/experiments/native-window/wgpu_surface.c" -L"$SDK/lib" -lwgpu_native "${libs[@]}" -o "$OUT/surface-probe"
export LD_LIBRARY_PATH="$SDK/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
"$OUT/surface-probe"
