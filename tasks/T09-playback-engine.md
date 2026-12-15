# T09 · Playback engine: dispatch, screenshots, journal, run directory

| | |
|---|---|
| **Spec** | §6 (capture and assertions — execution side), §10 (`play`, output layout), §7 (bounded batches, cleanup hooks) |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T04 (targeting/verification/transform), T05 (session lifecycle, latch, ownership), T06 (HUD updates), T08 (parser AST) |
| **Status** | not started |

## Why

This is the executor: it walks a validated manuscript inside an owned session, reusing upstream's
backend primitives for every injection (spec: reuse working primitives, don't duplicate input
implementations), captures frames around actions, and writes the journal. Pixel *comparison*
lives in T10; this task provides fresh frames and the hook points.

## Update 2026-12-16 (T08 landed)

The parser exists: `src/manuscript.rs` exposes `validate(&str) -> Result<Manuscript, Vec<Diag>>`,
with `Action { line, raw, kind }` and a `Kind` enum covering every instruction (KEY chords are
already resolved to keysym vectors; SCROLL requires an explicit `AT x y`; TYPE/SCREENSHOT values
are unescaped strings). Playback dispatches on `Kind`, uses `action.line`/`action.raw` for journal
records, and must re-run nothing — only validated manuscripts reach it. Held-key tracking in the
session (T05) should mirror the parser's static balance check as a runtime backstop.

## Current state / primitives to reuse

- Input: backend `type_utf8` / `keysym(press)` / `button(code, press)` / `click` / `move_to_pixel`
  / `move_to_global` / `move_rel`; daemon methods already wrap these (`key_chord`, `type_text`
  with delay/hold, `click_at`, ...). Playback should call **daemon-side functions**, not re-implement
  per-backend logic — likely new internal APIs next to the existing D-Bus method handlers.
- Capture: `screenshot()` → one RGBA frame per stream via fresh PipeWire connection per capture
  (T01 notes: no persistent stream exists; that's fine — capture per action, keep the portal fd).
- Windows: T04's `verify_target` + geometry revision; extension `GetWindow(id)`.
- Text delivery decision needed (§5 note): TYPE can go through libei text (portal backend), or on
  GNOME through the extension's `CommitText` for characters the layout lacks (upstream `type-in`
  already mixes both — check how `src/daemon.rs` type_text chooses). Swedish å/ä/ö and arbitrary
  Unicode must not be silently mangled; if clipboard paste is ever used as fallback, make it
  explicit in docs (clipboard side effects!). Record the chosen mechanism here.

## Tasks

### Run setup

- [ ] `guisesh play FILE.gui [--step] [--out-dir DIR]`: validate first (T08), then ARMING preflight
      via T05 (target verified, consent alive, test capture OK, HUD armed, kill switch ready),
      create run dir (`<out-dir>/<run-id>/`, T03 layout), copy manuscript in, open journal.
- [ ] Baseline screenshot before the first input action → `frames/000000-baseline.png`; record its
      stream/geometry metadata in the journal (which monitor/stream it came from — §6 "identify
      which was used").
- [ ] Capture failure during a run ⇒ terminate live playback (§6); map to exit 5 with journal entry.

### Action dispatch loop

- [ ] One iteration per AST action: verify target + geometry revision (T04) → inject via backend
      primitive → post-action settle (configurable delay; default small, e.g. 100 ms — document
      that submission ≠ rendered response, §6) → fresh screenshot after every completed logical
      input action (CLICK, DOUBLECLICK, RIGHTCLICK, DRAG, SCROLL, KEY, TYPE, FOCUS-with-effect?)
      numbered sequentially into `frames/`. Explicit SCREENSHOT actions save an *additional* named
      snapshot (§6).
- [ ] Per-instruction execution:
  - CLICK/RIGHTCLICK/DOUBLECLICK: transform window-relative coords (T04), move+button via backend;
    double-click = two presses within a bounded interval (decide ms; document).
  - DRAG: button_down → interpolated moves (step ≤ ~20 ms so T07's latch is observed) → button_up;
    interruptible mid-drag; on abort, release the button (T05 cleanup covers it).
  - SCROLL: position pointer per T08's decision (recommend explicit AT), then axis/discrete steps;
    define what "3" means in evdev/libei terms and document units.
  - KEY / KEYDOWN / KEYUP: chord parsing reuses upstream key-chord logic; maintain the session's
    held-key set for cleanup.
  - TYPE: chunked delivery with per-chunk latch checks; delay/hold options if cheap to expose as
    manuscript directives later (upstream has `--delay`/`--hold`; consider optional per-action
    params — decide, document). Redact content in journal/HUD (T03/T06).
  - WAIT: interruptible sleep honoring the latch (§7).
  - SCREENSHOT: named snapshot into frames/, confined path.
  - ASSERT_PIXEL / WAIT_PIXEL: delegate to T10's comparator; failure stops the run (exit 6).
- [ ] Stop at first failed action/assertion/timeout/safety violation (§5); write outcome + reason
      to journal and summary; exit code per T03 mapping. Never exit 0 when execution failed.

### Step mode (`--step`, wanted)

- [ ] Owner-controlled: after each action, pause and wait for owner input (stdin `y/n/q` or a D-Bus
      method on the owner connection); every step still verified, journaled, and stoppable via all
      three emergency triggers. Keep it minimal — no editing mid-run.

### Journal and summary

- [ ] Emit T03's journal schema per action: index, line, operation, target id, timestamp, geometry
      revision, outcome, duration, frame reference; assertion records carry measured values (T10).
- [ ] `summary.json` at end: manuscript path+hash, run-id, target binding, action counts by
      outcome, total duration, stop reason if aborted, frames count.
- [ ] Privacy: artifacts stay local under out-dir; help text warns they may contain screen content;
      redaction policy applied consistently (journal, HUD, summary).

### Tests

- [ ] Unit tests with a **mock backend** (stub the injection/capture layer like `protocol.rs`'s
      stub test): dispatch order, settle behavior, screenshot numbering, abort-on-failure, latch
      responsiveness, held-key cleanup, journal contents. No desktop needed.
- [ ] Disposable GUI test app script (a small GTK or SDL window with known colors and a click
      counter) for live verification — build it here so T10/T12 reuse it. **Run live tests only
      with explicit user authorization.**

## Acceptance criteria

- [ ] Mock-backend tests cover every instruction's happy path + one failure path each.
- [ ] Live (authorized): the spec §5 example manuscript runs against the disposable app; baseline
      + post-action frames exist and are numbered; journal/summary match reality; killing mid-run
      releases held input.
- [ ] TYPE of Swedish characters lands correctly in the test app (or the documented limitation is
      hit explicitly, never silent substitution).
- [ ] Capture failure and target-lost both terminate the run with correct exit codes.