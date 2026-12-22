# SDL2 native-window experiment

This is an **isolated vertical step**, not the YappyTuberPlus application. SDL2
is a candidate low-level window/event library, not a UI framework. A small C
adapter uses its public API; Rust owns the split geometry, hit testing and
pointer routing from `native-ui-core`. A resizable window draws two clipped
panels and a draggable divider using **SDL's software renderer**, redraws on
change, and waits for OS events while idle. Focus loss cancels the gesture.
If OS mouse capture is unavailable a warning is printed; dragging outside the
window is then not guaranteed.

It does **not** use a wgpu surface, render a model, open projects, handle text,
IME, pen, multiple windows, high-DPI/multi-monitor transitions, device loss,
OBS or persistence. It is not an MVP, a production fallback, a benchmark or a
platform-library decision. The existing WebView application is unchanged.
The software renderer is deliberately a temporary way to exercise the window
and event boundary independently of GPU surface work; it must not be used to
infer GPU parity or performance.

## Linux local smoke

Requires Rust, GCC, `ar`, a compatible SDL2 development installation with
`sdl2-config` and static libraries. SDL 2.32.10 (zlib license) was used in this
sandbox; its sources are available from the official SDL GitHub repository.
The existing SDL build used for this smoke had all display backends disabled,
so its dummy video driver creates **no visible native OS window**. For example,
after extracting `release-2.32.10` into `.cache/sdl-research/SDL-release-2.32.10`:

```sh
mkdir -p .cache/sdl-research/build
cd .cache/sdl-research/build
../SDL-release-2.32.10/configure --prefix="$PWD/install" --disable-shared --enable-static \
  --disable-audio --disable-joystick --disable-haptic --disable-sensor \
  --disable-video-x11 --disable-video-wayland --disable-video-kmsdrm \
  --disable-video-opengl --disable-video-vulkan --disable-pulseaudio --disable-alsa
make -j4 && make install
cd ../../..
SDL_VIDEODRIVER=dummy SDL_CONFIG="$PWD/.cache/sdl-research/build/install/bin/sdl2-config" \
  bash experiments/native-window/run-linux.sh --smoke
```

The smoke pushes synthetic SDL events into the normal event queue and checks
software pixels, drag, focus-loss cancellation and resize. It does not verify
real device input or presentation. A separately installed SDL with a functioning
video backend and display may be passed to `SDL_CONFIG` and run without
`--smoke` for manual exploration, but this has **not** been tested here. The
script is Linux-only; no Windows build recipe or Windows result is claimed.
Artifacts stay in `.cache/native-window` and the script downloads nothing.

## Separate `wgpu` surface probe

`wgpu_surface.c` is a separate, preliminary SDL + `wgpu-native` surface
experiment. It creates a window, requests an adapter compatible with its native
surface, selects a reported format and alpha mode, clears and presents on expose
or resize, and waits for events while idle. It is **not connected** to the Rust
UI experiment above, and draws no UI or model. It has no device-loss recovery,
DPI scaling, animations, multiwindow, or production error handling. A lost
surface is fatal; timeout/outdated acquisition is retried. There is no automatic
fallback. Never use it to replace the existing application.

For a Linux system with a real SDL X11 or Wayland development build, a display,
a supported GPU driver and the `@wgpu-bun/linux-x64@29.1.0` SDK:

```sh
SDL_CONFIG=/path/to/sdl2-config WGPU_SDK=/path/to/sdk \
  bash experiments/native-window/run-surface-linux.sh
```

The current sandbox has no working native display or surface-capable software
ICD. The file compiles against the dummy SDL SDK and the pinned Linux wgpu SDK;
the dummy backend correctly fails with an unsupported native-handle error.
Conditional X11, Wayland and Windows branches received a synthetic-header C
syntax check only; **none has been built with its real platform headers or run**.
The Windows branch is preparation, not a Windows build or test. Actual surface
creation, present, resize, visual output, DPI, device-loss and cleanup remain
unverified. No inference about GPU performance or OBS is possible.
