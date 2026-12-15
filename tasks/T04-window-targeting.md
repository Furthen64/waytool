# T04 · Window targeting: instance binding, verification, coordinate transform

| | |
|---|---|
| **Spec** | §4 (window targeting), §3 rows "enumerate/select window instance", "window-relative coordinates" |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T02, T03 (`windows --json`, exit code 3) |
| **Status** | not started |

## Why

A manuscript must drive *one specific window instance*, never whatever happens to match an app
name at execution time. Upstream already has most primitives; guisesh needs session-bound
selection, pre-action verification, and one canonical coordinate transform.

## Current state (see T01 for detail)

- Extension `GetWindows`/`GetWindow(id)` return dicts with `id`, `title`, `app_id`, `wm_class`,
  `pid`, `monitor`, `frame_*`, `client_*`, `focused`, `minimized`, `maximized`, `fullscreen`,
  `workspace`, `on_active_workspace`. No per-window scale — use `monitors()`.
- Daemon methods `windows()`, `window(id)`, `focus(id)`, `find_window(pattern, all)` exist;
  selector rule (u64 id wins, else exactly-one substring pattern, loud error otherwise) is in
  `src/windows.rs:794+`.
- `click_in` / `type_in` focus-then-act inside the daemon and convert frame-relative coords to a
  global point; backend also has `move_to_pixel(stream, x, y)` + `click_at` for stream-pixel
  targeting.
- Window `id` is a Meta window id: unique within the session, **not** stable across restarts or
  necessarily across title changes — fine for binding, must never be re-resolved by name.

## Tasks

### Selection and binding

- [ ] `guisesh windows [--json]`: full dict per window (id, app_id, wm_class, title, pid,
      monitor, geometry, focused, minimized, workspace), JSON mode per T03. Exit 3 on no match
      when a selector is given elsewhere.
- [ ] Session target binding lives in `src/session.rs`: store `{window_id, app_id at bind time}`;
      every action re-fetches by **id only**. If the id is gone → abort with exit 5/3 semantics
      (define which; recommend: target lost = safety failure, exit 5). Never fall back to
      app-name matching after binding (§4: do not silently switch instances).
- [ ] Selector resolution for `TARGET id="N"` / `TARGET app="..."` / title patterns: reuse
      upstream's exactly-one rule; on multiple matches print candidates (id, title, app_id,
      geometry) and exit 3.
- [ ] Investigate which Meta window types `allWindows()` lists (dialogs, transient popups,
      override-redirect menus?). Write down the policy: unexpected focus changes abort; supported
      transitions must be explicit manuscript directives later (§4 last paragraph).

### Verification before input

- [ ] Daemon-side helper `verify_target(window_id) -> TargetStatus`: window exists; not
      minimized; on active workspace (or `on_all_workspaces`); `focused == true` for keyboard
      actions; frame rect sane (nonzero, on a known monitor). Return structured reasons for
      failure so the journal can record them.
- [ ] Call `verify_target` before every injected action in playback (T09 wires this in); FOCUS
      action = `focus(id)` + verify focused within a short bounded retry.
- [ ] Geometry revision: compute a cheap hash of `(frame_x, frame_y, frame_w, frame_h, monitor,
      scale)` per verification; store it as the journal's "geometry revision" (T03 schema).
      Re-validate immediately before pointer actions; reject stale screenshot-derived coordinates
      when the revision changed mid-action (§4 races paragraph — document the residual gap, don't
      claim atomicity).
- [ ] Pointer hit-testability: best effort only (window visible, point inside frame, not
      fullscreen-blocked by shell chrome?). Document what cannot be verified on GNOME 50.

### Coordinate transform

- [ ] One canonical function, unit-tested: **window-relative logical (x, y) → stream pixel** and
      → global logical, using window frame origin, monitor scale from `monitors()`, stream rect
      from `streams()`/`StreamDesc.position/size`. Decide the manuscript coordinate space per §5
      (initial version: integer window-relative *logical* coords) and document the origin:
      top-left of the window **frame** (§4 says define it; upstream `click_in` has a `client`
      variant — pick one default, expose the other as an option if cheap).
- [ ] Handle: point outside the window frame (reject at validation or runtime? recommend runtime
      reject with clear error), fractional scale rounding (document direction), multi-monitor
      windows (which stream owns the point — use `stream_at(global)`), rotation (GNOME/Mutter:
      verify whether rotation exists at all; document N/A rather than build for it).
- [ ] Keep screenshot-pixel mode available (`--stream-pixels` or manuscript directive later) so
      scripts can click exactly what they see in a saved frame; both modes must agree on the same
      transform code path.

### Move / resize (optional, only if reliable)

- [ ] Investigate adding `MoveWindow(id, x, y)` / `ResizeWindow(id, w, h)` to the extension using
      `Meta.Window.move_frame` / unmaximize+resize. If flaky across states (maximized, tiled,
      snap zones), skip and record why — spec §4 allows deferring. Manuscript `MOVE`/`RESIZE`
      then fail with "unsupported" until implemented.

## Acceptance criteria

- [ ] Two windows of one app: bind by id, act on exactly that one; closing it mid-run aborts
      without touching the other (§12 first bullet).
- [ ] Ambiguous selector exits 3 listing candidates.
- [ ] Transform unit tests cover scale ≠ 1, secondary monitor, negative origins, out-of-frame.
- [ ] Verification failures produce structured journal records (wired in T09).
- [ ] Documented: origin definition, residual races, unverifiable hit-test cases, window-type
      policy.