#!/usr/bin/env bash
# SDL2 must be built for the intended platform; no dependencies are downloaded.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SDL_CONFIG=${SDL_CONFIG:?Set SDL_CONFIG to the SDL2 installation sdl2-config}
TEXT_SDK=${TEXT_SDK:?Set TEXT_SDK to the SDL2_ttf development prefix}
OUT="$ROOT/.cache/native-window"
mkdir -p "$OUT"
# sdl2-config is a trusted local SDK command; its output is compiler flags.
read -r -a cflags <<<"$("$SDL_CONFIG" --cflags)"
read -r -a libs <<<"$("$SDL_CONFIG" --static-libs)"
gcc -std=c11 -O2 "${cflags[@]}" -I"$TEXT_SDK/include/SDL2" -c "$ROOT/experiments/native-window/sdl_host.c" -o "$OUT/sdl_host.o"
ar rcs "$OUT/libhost.a" "$OUT/sdl_host.o"
export CARGO_TARGET_DIR="$ROOT/.cache/native-rig-demo"
args=()
if [[ -n "${RIG_DEMO_OFFLINE_CONFIG:-}" ]]; then args+=(--offline --config "$RIG_DEMO_OFFLINE_CONFIG"); fi
cargo build --manifest-path "$ROOT/experiments/native-window/rig-demo/Cargo.toml" "${args[@]}"
rustc --edition=2021 --crate-name native_ui_core --crate-type rlib "$ROOT/crates/native-ui-core/src/lib.rs" -o "$OUT/libnative_ui_core.rlib"
link_args=(-C "link-arg=-L$TEXT_SDK/lib" -C link-arg=-lSDL2_ttf -C link-arg=-lfreetype -C link-arg=-lharfbuzz)
for arg in "${libs[@]}"; do link_args+=(-C "link-arg=$arg"); done
rustc --edition=2021 "$ROOT/experiments/native-window/main.rs" --extern "native_ui_core=$OUT/libnative_ui_core.rlib" --extern "native_window_rig_demo=$CARGO_TARGET_DIR/debug/libnative_window_rig_demo.rlib" -L "dependency=$CARGO_TARGET_DIR/debug/deps" -L "native=$OUT" -l static=host "${link_args[@]}" -C link-arg=-lc -o "$OUT/native-window"
"$OUT/native-window" "$@"
