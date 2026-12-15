# Workspace follow-up roadmap

> Следующий этап по результатам нативной проверки и уточнениям пользователя:
> [Роадмап непрерывной работы](NATIVE_FEEDBACK_ROADMAP.md).
> История завершённых шагов и проверок этого этапа сохранена ниже.

Agreed Windows feedback and subsequent discussion; implementation proceeds in
this order. Each successfully tested step is committed and pushed on the session
branch. Browser tests do not certify native Windows behavior.

## 1. Reliability (in progress)
- Prevent Tauri event self-echo/rebroadcast loops; bound/clean transport state.
- Tab drag must not insert text in CodeMirror. Clear drag/preview on every end.
- Atomic owner-controlled transfers: flush, acknowledge, move membership, close
  only empty host. Check external-to-external and detach from external hosts.
- Closing an already destroyed native window is idempotent. Keep OS close button.
- Profile frame delivery/serialization/rendering in linked Scene/Physics views.
- Route external Undo/Redo to owner history (preserve text editing shortcuts).
- One preview owner: switching States takes ownership, interacting with Scene
  retains key-edit context. Switching/hiding controlling tab clears preview.
  Independent per-layer timeline positions in each view.

## 2. Docking
- Compute preview and commit from the same post-removal tree, including dividers.
- Reorder tabs by insertion position in headers; scroll wheel and edge autoscroll.
- Only hovered destination window shows a preview.

## 3. View menu and profiles
- View button between logo/project name; separate application Settings.
- No Auto badge; keep pinned badge. Tab context menu: duplicate/detach; retain
  group detach button. Short object context menu item titles.
- Panel blocks with Auto/Pinned toggles and respective duplicate actions. Include
  all hosts. Whole block hides all, remembers exactly that batch and restores it
  on next click. Preserve target/view/placement. New pinned target = selection or
  empty selector. Individual toggles independent from remembered whole batch.
- Immutable Standard profile; + copies current as New layout [N], editable name
  renames, trash deletes. Auto-update user profiles; edits to Standard become
  Modified until explicitly copied. Never overwrite/delete/rename Standard.

## 4. Artmesh
- Clear Generator action label, descendants tab inside generator.
- Remove redundant RMB/Esc hints; move documentation to scene help.
- Selected object name in Objects heading, not tool pane.
- Audit Copy versus Copy points before removing any distinct operation.
- Separate constrained-edge creation tool from point multiselection.

## 5. Settings and presentation
- Animations tab: enable/speed, state applies before presentation, interruptible.
  Modern tabs/dialog, rounded animated destination preview and smooth tab moves.
- File autosave on by default, 5 minutes; choices 1/3/5/10/15/30/60. Owner only,
  flush before write, no overlapping writes. Unsaved-path projects keep recovery
  without recurring Save As prompts. Error dialog, deduplicate repeated errors.
- Warn on close if file is dirty: Save and exit / Exit without file save / Cancel.
  Enabled by default, independently disableable. Flush first, errors prevent exit.
  Session recovery never implies file saved and is retained on exit-without-save.

## 6. Verification
- Targeted regression per step, full suite then Windows build/checklist.
- Keep native runtime and prebuilt WASM limitations explicit; do not bypass checks.
- No AI work in this roadmap.

## Checkpoint: reliability/docking foundations

Implemented and pushed (each checkpoint tested independently):
- Per-endpoint self-echo suppression for the native event bus, also tested with
  broadcast-to-everyone delivery (the behavior that differs from browser IPC).
- Non-text dock payloads and capture-phase drop interception before CodeMirror.
- Idempotent native destruction, preserving errors if a live window really
  cannot close. The native close button remains available.
- Owner Undo/Redo from linked non-text contexts.
- Explicit States preview ownership, no fallback to old previews; per-layer
  timeline/cursor state. Browser handoff between owner and child plus interaction
  with Scene tested; existing mesh-key recording/preview-clear tests pass.
- Collapsed-target resolution within the original subtree and geometry preview
  projected from the same removal/insertion model as commit.
- Header insertion positions, markers, strip wheel scroll/edge drag scroll;
  drag-leave preview cleanup and protection from a previous drag-end timeout.
- Snapshot deduplication, independent frame stream (no frame embedded in each
  serialized ref), callbacks/views cleaned when panels leave. Reconnection of a
  host with a new endpoint invalidates cached snapshots; heartbeat remains active.

Combined core regression: **41 passed**, no retries. Additional state preview /
mesh key regression: **3 passed**; explicit cross-window preview handoff: **1
passed**. These do not constitute full-suite or native Windows validation.

Still pending: measure native performance after fixing self-echo, broaden stress
coverage of simultaneous external transfers; finish all View/profile changes,
context-menu redesign, artmesh UI/tool changes, Settings/autosave/dirty-file exit
warning, animations and final full regression. No additional product agreement
has been required so far. The above items are foundations, not completion of the
entire roadmap.

### Settings/file-flow and generator checkpoint
- View/profile and tab-menu redesign integrated; last-hidden family batches include
  linked windows. Standard remains immutable; named layouts track user edits.
- Settings now rendered separately from View. File autosave is native-owner-only,
  defaults to five minutes and skips pathless projects/browser downloads. Manual,
  Save As and timed writes share a non-overlapping gate and flush linked drafts.
  Only the snapshot actually written is acknowledged as saved.
- Native close flushes before deciding, offers save/exit without file save/cancel,
  retains recovery independently and keeps the owner open on errors. Late edits
  from the final flush prevent Save-and-exit from discarding changes. Browser
  unload uses the browser's generic warning (custom native flow requires Tauri).
- Motion preferences drive tab/preview transitions and can disable presentation
  animations without delaying model mutations. Smooth tab reordering is still
  outstanding; this is not a full motion milestone.
- Generator action renamed; object/descendant tabs share draft controls inside
  the generator. Batch application and Undo retain existing semantics.
- Verification: settings browser persistence 1 passed; file-flow/preferences,
  window-close, visibility/profile and mesh routing regression 10 passed;
  generator application/descendant browser checks 2 passed; TypeScript and Vite
  build passed. No fresh full-suite or native Windows certification.
- `npm run build` remains blocked at the existing WASM gate: cargo unavailable,
  prebuilt core reports unknown versus required 36. The guard was not bypassed;
  standalone Vite compilation does not certify the WASM/runtime artifact.

### Artmesh workflow checkpoint
- Selected object name (and additional selected count) lives in the Objects
  heading; the mesh toolbar has a stable short title rather than duplicating it.
- Clipboard audit: full-mesh copy includes the complete mesh/pose, while point
  copy extracts only the induced selected subgraph/pose. Both operations remain,
  with explicit visible labels; regression checks four versus one copied vertex.
- Added independent constrained-edge tool: sequential vertex clicks create manual
  priority edges without changing point selection or dragging points. Empty clicks
  end the chain without inserting points. Escape returns to point editing without
  leaving mesh mode. Existing Ctrl-series shortcut and Undo/Redo remain supported.
- Moved workflow documentation from the crowded toolbar into the existing Scene
  keyboard guide, including generation/descendants, autolines, edge tool, shared
  clipboard, repeated placement and cancellation.
- Full `art-mesh-browser.spec.ts`: **47 passed (4.4 minutes)**, including state
  preview ownership, topology, brush/symmetry, clipboard, descendant generation,
  undo and the new workflow checks. TypeScript passed before this run. No native
  runtime certification is implied. Remaining presentation and native/WASM gates
  are unchanged.

### Dock motion and linked settings checkpoint
- Added presentation-only FLIP tab movement after committed order/membership
  changes. No delayed layout/history updates, editor remounts or transfer locks.
  New moves cancel old animations and start from their current visual positions;
  completed/cancelled handles and unmounted observers are released.
- Motion duration follows Settings. Disable and reduced-motion changes cancel
  running animations immediately. Header scrolling is accounted for when finding
  prior visual positions, avoiding a false displacement during tab overflow.
- Detached hosts now observe owner settings and apply them before paint without
  writing preferences themselves. Changes propagate live and survive reload.
- Browser regression: workspace 22, motion 3 and settings 1 have each passed
  (**26 distinct checks**). Combined run: 22 passed / 4 Chromium context-setup
  failures; reruns: 3 passed / 1 context-setup failure, then final isolated check
  passed. This is not a single clean full-suite run. Earlier child-settings reload
  check also needed an isolated rerun after an editor-visibility timeout; bringing
  the reloaded child to the foreground is now explicit in that test.
- TypeScript and standalone Vite build passed. Native Windows performance,
  native save/exit validation and required WASM core build remain release gates.

### Serialized file commands and full-suite checkpoint
- Distinct Save As commands now queue behind an active save instead of adopting
  its result. Adjacent duplicate requests coalesce, timed writes skip a busy
  queue, and failed writes do not poison subsequent operations. Queued Save reads
  the current path at execution, including an immediately preceding Save As.
- Closing waits for queued writes before flushing/deciding. An initially clean
  project that becomes dirty in the final child flush now asks for a decision
  rather than exiting automatically. Explicit discard still retains recovery.
- File-flow/close targeted regression: **9 passed**. Browser integration verifies
  the actual downloaded JSON includes a focused linked CodeMirror draft before
  normal debounce/blur; the child editor remains intact.
- Fresh full suite, 901 tests, one retry allowed: **891 passed, 9 flaky, 1 skipped**
  in 25.9 minutes; no final failures. Eight flaky tests failed while creating the
  Chromium context, before executing the scenario. The remaining FPS test measured
  26 against the lower bound 27 on first attempt and passed on retry. This is not
  a clean no-retry run or native reliability certification.
- The one skipped object-data test still requires current WASM text/locals/watch.
  Required core 36 remains unverified in the bundled artifact; Cargo is absent.
  TypeScript and standalone Vite build passed after the full suite. Native build,
  save/exit behavior, interwindow resource use and Windows checklist remain gates.
