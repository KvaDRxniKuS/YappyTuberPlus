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
real IME, pen, real high-DPI/multi-monitor transitions, device loss,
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
or resize, and waits for events while idle. The standalone clear-only probe remains separate; an additional experimental
executable connects the same surface implementation to Rust UI rectangles and
the SDL input loop and a synthetic animated rig-core square, but no real project. It has no device-loss recovery,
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

## Rust UI with the experimental `wgpu` surface

`run-ui-surface-linux.sh` builds a separate executable combining SDL events,
Rust split layout and pointer routing, `native-ui-core` rectangle vertices,
and the surface pipeline. It intentionally does **not** silently fall back to
software if surface initialization fails. It is untested with a real surface:
only compilation and the expected failure on SDL dummy have been checked.
The GPU path has no device-loss recovery, DPI handling, text, real-model renderer, docking,
or product integration. Its multiwindow path remains untested on a real surface. The first surface format is used without
color-management comparison. It must not be presented as a usable application.

```sh
SDL_CONFIG=/path/to/sdl2-config WGPU_SDK=/path/to/sdk \
  bash experiments/native-window/run-ui-surface-linux.sh
```

The exact pipeline's shader, vertex upload, draw encoding and alpha blending
are tested offscreen with synthetic Rust layout/input, but not with SDL window
presentation. The following sandbox example passed on software SwiftShader:

```sh
SDL_CONFIG="$PWD/.cache/sdl-research/build/install/bin/sdl2-config" \
WGPU_SDK="$PWD/.cache/wgpu-probe/package" \
VK_ICD_FILENAMES=/tmp/vk_swiftshader_icd.json LD_LIBRARY_PATH=/tmp LP_NUM_THREADS=2 \
  bash experiments/native-window/run-pipeline-smoke-linux.sh
```

These paths are examples for the ephemeral sandbox, not installation commands.
The offscreen test is not a performance, real GPU, surface or Windows test.

### Synthetic animated rig

The surface executable now constructs one hard-coded rig with the existing
`rig-core` and a `sin(time * 2)` script. Its computed X pose moves a colored
square clipped to the right panel. It is only a placeholder for the stage-1
vertical probe: no project, sprite, texture, mesh, media, editable scene or
model rendering is supported. The frame loop drops missed frames rather than
queueing them; the single demo pauses on minimize and resumes using the
experimental instance clock's rebase. This is not the production scheduler or
a claim about physics behavior across independent views. Real minimize and
resume events are not verified here.

The same demo rig is exercised through the GPU pipeline's offscreen readback:
its pose moves the expected pixel between frames on SwiftShader. Local Rust
tests also check clock and pause/resume behavior. The standalone demo Cargo
package deliberately does not share the application's workspace or lockfile;
it requires Cargo dependencies to be available. In this sandbox the optional
`RIG_DEMO_OFFLINE_CONFIG` was set to a local path-patch config. This is not a
reproducible release build and is not a Windows verification.

### Experimental multiple views

Press `Ctrl+N` in a visible experiment window to open an additional view, or reuse a
previously closed (hidden) view. Each has its own split and pointer router;
closing a child hides it and preserves its split for reopening, while closing
the first window exits the experiment. The synthetic rig belongs to the one
owner and is shared among visible views. It pauses only when all views are
hidden or minimized. This is not tab detachment, docking, project ownership,
independent simulations or the application's window model.

The SDL dummy smoke `bash experiments/native-window/run-linux.sh --multi-smoke`
checks synthetic interleaved pointer events, state isolation, hide/reopen and
creation of an additional child. It does not test real OS focus, capture or
monitors. The experimental GPU path now shares one instance, adapter, device and queue
across windows; per-window surfaces, pipelines and buffers remain separate.
If the adapter chosen for the first surface cannot support a later one, opening
that view fails without replacing the owner. The shared context lives until the
last surface is destroyed. A headless GPU test renders with two users, closes
one and continues with the other, and simulates a failed third initialization.
No real multiple surfaces have been created or measured here. Multiwindow GPU
lifecycle, cross-adapter displays, device loss and memory still require testing;
no performance claim is made.

### Text input preparation — not yet a usable field

A field now receives SDL UTF-8 text and composition events and keeps a separate
preedit from committed text. Cursor movement and deletion use the established
`unicode-segmentation` crate (MIT/Apache-2.0), not byte-wise deletion. Focus
loss cancels preedit and ignores late text; each view has its own committed text.
The field background is drawn but **the characters, selection, caret and IME
candidate placement are not yet rendered correctly**. Do not use this field for
real editing. Clipboard, undo, selection by mouse, bidi, accessibility, script
editor features and actual platform IME behavior are not implemented/tested.

The SDL dummy smoke injects Cyrillic preedit/commit and focus-loss events into
the normal queue. Rust tests cover Unicode grapheme and emoji editing. These are
synthetic events, not evidence of real Russian keyboard/IME support. The local
offline config used for this step additionally points to a temporary checkout of
`unicode-segmentation` 1.12.0; the normal Cargo dependency is pinned to that
version. Scripts compiling either window mode now also need Cargo dependencies.
