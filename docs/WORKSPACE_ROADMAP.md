# Workspace follow-up roadmap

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
