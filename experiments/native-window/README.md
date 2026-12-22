# Native-window vertical experiment

This is an isolated SDL2 + Rust + `wgpu-native` experiment, **not** the
YappyTuberPlus application or a replacement for it. It has a software SDL mode
and a separate experimental GPU-surface mode. SDL2 is a candidate low-level
window/event library, not a UI framework. The current WebView product and
project files are unaffected.

The prototype includes clipped split panels and divider drag, additional views
(`Ctrl+N`), a shared synthetic `rig-core` animation and a basic single-line text
field owned by its tab. Child close hides the view without resetting its split
or the text-tab draft. The demo
rig is hard-coded and does not load a project or render a real model. The GPU
path shares an instance, adapter, device and queue across windows but keeps
per-window surfaces, pipelines and buffers; an unsupported additional surface
fails without closing the owner. It has **not** been tested on real surfaces.

Text rasterization uses SDL2_ttf, FreeType and HarfBuzz, plus
`unicode-segmentation` for grapheme movement/deletion. The field displays the
committed string, preedit, a simple selection and caret; SDL receives an IME
candidate rectangle. Text is cached when unchanged. This is not a finished text
editor: pointer selection, horizontal scrolling, undo, clipboard, accessibility,
bidi and contextual caret positioning are missing. Prefix measurement does
not correctly locate a caret for all shaped scripts. SDL preedit indices are
interpreted as Unicode scalar positions and must be checked against actual IMEs.
The chosen font comes from `NATIVE_UI_FONT`, not a production font-selection
mechanism. No real OS input, Russian IME, font fallback or Windows behavior has
been verified.

## Prerequisites and local tests

Linux scripts require Rust/Cargo, GCC, `ar`, SDL2 with `sdl2-config`, SDL2_ttf,
FreeType and HarfBuzz development libraries. Set `SDL_CONFIG` to `sdl2-config`,
`TEXT_SDK` to a prefix containing `include/SDL2/SDL_ttf.h` and
`lib/libSDL2_ttf` plus linkable FreeType/HarfBuzz libraries, and
`NATIVE_UI_FONT` to a readable Unicode font file. Use an SDL2_ttf build with
HarfBuzz enabled. Cargo dependencies are required; an optional local-only
`RIG_DEMO_OFFLINE_CONFIG` can provide an offline path-patch configuration.
The isolated demo Cargo package does not share the application's lockfile and
is not a reproducible release build. Scripts do not download dependencies.

The sandbox used SDL 2.32.10, SDL2_ttf 2.22.0 built with HarfBuzz 7.0.0 and
FreeType 2.13.2, DejaVu Sans, and a dummy SDL video driver. Its SDL build had
X11, Wayland, KMS and Vulkan video backends disabled, so no real OS window was
created. With local SDKs already prepared:

```sh
export SDL_CONFIG="$PWD/.cache/sdl-research/build/install/bin/sdl2-config"
export TEXT_SDK="$PWD/.cache/text-sdk"
export NATIVE_UI_FONT=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf
export SDL_VIDEODRIVER=dummy
bash experiments/native-window/run-rig-demo-test.sh
bash experiments/native-window/run-linux.sh --smoke
bash experiments/native-window/run-linux.sh --multi-smoke
```

The dummy tests inject SDL events, verify Unicode input/preedit, check software
pixels and exercise independent routing and child hide/reopen. They do not
validate physical input, OS capture, IME, real monitors or GPU presentation.

`run-pipeline-smoke-linux.sh` additionally requires `WGPU_SDK` pointing to the
pinned `@wgpu-bun/linux-x64@29.1.0` SDK. With a working Vulkan ICD it tests the
actual surface pipeline offscreen: split drag, synthetic rig poses, GPU resource
sharing/release, alpha, scissor clipping and a Cyrillic SDL2_ttf raster. One
local SwiftShader-only example (paths are ephemeral, not installation steps):

```sh
export WGPU_SDK="$PWD/.cache/wgpu-probe/package"
export VK_ICD_FILENAMES=/tmp/vk_swiftshader_icd.json
export LD_LIBRARY_PATH="$PWD/.cache/xvfb-sdk/package/lib/linux/poppler-24.08-xvfb/lib:/tmp"
export LP_NUM_THREADS=2
bash experiments/native-window/run-pipeline-smoke-linux.sh
```

A separately installed SDL with a real X11/Wayland backend, a display and a
surface-capable GPU may run the experimental `run-ui-surface-linux.sh` with the
same SDL, text and wgpu environment. There is no automatic software fallback.
`run-surface-linux.sh` is a separate clear-only SDL/`wgpu` surface probe and
does not require the text SDK. Conditional X11, Wayland and Windows source paths
were syntax-checked with artificial headers only, not built with actual platform
headers. With SDL dummy, surface initialization correctly fails because there
is no native window handle; this is **not** a successful surface test.

No real surface creation/present, device-loss recovery, mixed DPI, multi-monitor
or hardware GPU behavior has been tested. The synthetic rig pauses only when
all experiment views are hidden/minimized; this is not the production scheduler
or independent scene simulation. Tab detachment, docking, textures for real
models, project editing/persistence, OBS and production error handling remain
unimplemented. First-surface format/color management and multi-GPU compatibility
also remain open. Nothing here establishes parity, performance or Windows/OBS
readiness. Generated artifacts stay in `.cache`.

### Tab-transfer prototype

Three colored tab identities in the main window can be dragged within or
between views. One owns the experimental text field/draft; the other two are
placeholders. During a drag only the hovered target shows an insertion
hint; order and ownership change atomically on drop, or remain unchanged on
cancel/invalid target. The tab membership model is independent of OS windows; a single owner retains
the synthetic text draft across transfers and clears preedit on ownership change.
The rig view is not a tab. Existing application panels, projects and editor
state are not transferred by this prototype.

Captured pointer coordinates are translated using SDL window rectangles; when
multiple visible rectangles overlap the target is ambiguous and is rejected
rather than guessed. SDL platforms differ in capture, focus, window coordinates
and z-order, so real cross-window dragging and mixed DPI are unverified. After drop, placeholder tabs and their neighbors interpolate from their old to
new positions; starting another drag resets the transition. The moving tab is
clipped to its destination panel, and source-window disappearance is still
immediate. Dropping outside all visible window rectangles attempts to create a new window;
if creation fails the tab remains in its source. This gesture has only been
exercised with synthetic SDL dummy events. Nested docking, group transfer and a
full detach animation remain unimplemented. A dummy multiwindow test sends synthetic drag/drop events to move
a tab to another view and back, checks hint-only behavior, detach and simulated
window-creation rollback, and is not an OS drag test.

## Windows cross-build experiment

`build-windows-cross.sh` builds the GPU prototype for `x86_64-pc-windows-gnu`
using local SDKs; it does not download or package dependencies. Install that
Rust target and supply absolute paths via `WINDOWS_CC`, `WINDOWS_AR`,
`SDL_INCLUDE` (SDL2 and SDL_ttf headers), `SDL_LIB`, `SDL_TTF_LIB`,
`WGPU_INCLUDE`, and `WGPU_LIB` (matching import library). Cargo needs its normal
dependencies; the optional `RIG_DEMO_OFFLINE_CONFIG` is for local offline
patches. Output is `.cache/native-window-windows/ui-surface.exe`.

One Linux cross-link succeeded with Rust 1.88, Zig 0.14 dev, SDL 2.26.5 /
SDL_ttf 2.20.2 and wgpu-native from `@wgpu-bun/win32-x64` 29.1.0. That
local Zig setup needed a wrapper translating Rust's GNU linker flags, using
Zig's CRT and `-lunwind`, and a generated import library for wgpu exports; it
is not a supported or reproducible distribution toolchain as-is. Zig warned
about a deprecated 3DNow header. The resulting PE imports SDL2, SDL2_ttf,
wgpu-native and Windows system libraries. It was **not run on Windows**; link
success does not verify ABI, text, GPU presentation, multiwindow, IME or
licensing/redistribution. Before any test distribution, select and verify
compatible official SDKs, runtime DLLs and licenses, and provide a font via
`NATIVE_UI_FONT`. The executable is only the synthetic demo, not the product.

## Per-window diagnostics

In GPU mode each visible window updates its title roughly once a second with
its own successful surface `present` calls per second, average/maximum wall time
of the draw call, and temporary acquire retries. Wall time includes CPU work
and any blocking; it is neither GPU execution time nor physical display FPS.
The simulation targets roughly 60 ticks/s; the counter is not a benchmark or an
OBS measurement. Counters reset after hide/minimize/restore. Compare windows
without assuming RTSS reports each surface separately.

A transferred tab now leaves a non-interactive animated visual ghost in its
source panel while the remaining tabs move to their new positions; the target
continues its own transition. Both are clipped to existing windows, so there is
still no continuous desktop-spanning drag overlay or full detach animation.
Only synthetic dummy input has tested this addition, not OS windowing or DPI.

## Read-only JSON inspection (not model loading)

`ui-surface.exe --inspect-project path/to/project.yappy.json` reads at most
64 MiB, reports structural counts without displaying file contents and exits
without initializing SDL or a GPU. It does not open assets, normalize the
project, evaluate modules, render, save or establish compatibility. Unknown
fields remain in the in-memory JSON; there is deliberately no save function.
Do not use this as a replacement for the current application. The included
100-object project fixture has been inspected by a unit test, not rendered.

For an opt-in CSV, supply `--metrics-csv path/to/new-file.csv` to the GPU
executable. The file must not already exist; it contains only elapsed seconds,
window ID, successful present calls/s, draw wall mean/max and acquire retries.
No project names, paths, image content or OBS data are recorded. Writing/flushing
it has overhead, and it is not a measurement of GPU execution, actual displayed
frames, capture latency or OBS output. Stop with the main window close. Compare
with the same prototype and scene under identical capture settings; use OBS's
own statistics independently and record its source type and configuration.

For two separately recorded CSVs, `python compare_metrics.py without.csv
with.csv` prints JSON summaries for each run and each window. IDs are not
matched across runs. Reported p50/p95 are of interval-level summaries, **not**
per-frame latency quantiles. Neither the CSV nor this script reads OBS stats;
collect those independently. The script only reads inputs and prints to stdout.

`--inspect-meshes path/to/project.yappy.json` additionally compiles every
present schema-1 art-mesh topology in isolation, rejects unsupported schemas or
invalid/duplicate topology without returning a partial result, and reports the
count of meshless objects it skipped. It does not apply artPose, states,
transforms, scripts or assets and does not render. It is not a compatibility
check. The checked-in 100-object synthetic fixture has 10,000 vertices and
16,200 triangles; compiling it is not a benchmark or an object limit.

The window title additionally shows mean CPU wall time inside surface acquire
and inside present separately (`acquire` and `present` in milliseconds). An
unobserved call is `n/a`; acquire timeouts count as acquire observations but
not as present observations. These averages are not GPU execution time and do
not establish why a call blocks. They are currently shown only in the title,
not in the optional CSV.

## Windows prototype updater

`UPDATE-NATIVE-TEST.bat` uses the bundled `native-test-manager.exe` and Windows
PowerShell to find the latest archive in the current experimental branch,
download it and verify its SHA-256 against the accompanying manifest. This is an integrity check from the same GitHub repository,
not a signature, independent verification or malware scan. No token, Git, Node,
PowerShell policy change or disabling of Windows protection is required.

Each update is unpacked into a fresh, dedicated `.yappytuber-native-test/versions`
directory. The active pointer changes only after validation; old versions,
project files, CSVs and the original extraction are not overwritten. An existing
unrecognized updater directory is left alone and causes an error. The launcher
`START-NATIVE-TEST.bat` opens the selected version; close older running windows
before testing an update. Downloaded executable files retain an Internet-zone
mark and Windows applies its usual protections. A malicious or damaged archive
is never automatically executed. If security software blocks a file, do not
bypass it. Builds use the experimental branch only and are not releases of the
WebView product. `app-update.bat` in the repository updates the working tree;
it is not the updater for these independent binaries.

### Experimental read-only sidecar inspection

`ui-surface.exe --inspect-sidecar <project.yappy.json>` reads the project and
version-1 `<project>.assets/index.json` using the existing desktop application's
folder naming rule, then checks metadata for referenced safe filenames. It
reports conservative candidate `asset:` IDs from all object fields, missing index
entries, absent files and size mismatches; unknown fields may contain references
that the current product does not actively use. Unreferenced index entries are
counted but not opened or checked on disk. Missing index is not itself an error.
Files are never written and asset bytes are not opened. Matching size is not a
content integrity check or evidence that the model can open or render.

Malformed/unsupported manifests, duplicate IDs or case-insensitive file names,
unsafe filenames, and symlink/reparse points encountered for the sidecar,
manifest or checked asset are reported as errors instead of guessed or repaired.
This is diagnostic code for a user-selected project in a trusted local folder;
metadata checks are not an atomic sandbox against concurrent filesystem changes.
The existing 64 MiB bounded JSON read applies to both project and index.
