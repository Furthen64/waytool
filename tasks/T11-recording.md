# T11 · Human recording into manuscripts (milestone 2)

| | |
|---|---|
| **Spec** | §9 (human recording), §3 row "record human interactions" (wanted) |
| **Priority** | Wanted — implement only after safe playback (milestone 1) is accepted |
| **Milestone** | 2 |
| **Depends on** | T04–T10 all done (recording reuses targeting, session ownership, HUD states, manuscript format, journal) |
| **Status** | not started |

## Why

Record a workflow once with real input, emit an editable manuscript in the same language playback
consumes, then let an agent tighten it (remove delays, add assertions). libei injection is *not*
an input recorder (§9), so this needs a genuine observation mechanism — prototyped and its
limitations reported before building anything broad.

## Current state / constraints

- Nothing upstream records input. GNOME 50 physical-input observation options to investigate:
  - Shell-side: `Meta`/Clutter event delivery, or the extension observing focused-window events —
    §9 prefers a narrow, explicitly enabled Shell-side mechanism over `/dev/input` or global
    keylogging.
  - `libei` has an *emulator passivity* concept but that's for emulating, not sniffing others.
  - X11 apps under XWayland won't be visible to Shell-level per-window observation the same way —
    document coverage limits.
- The HUD already has a RECORDING visual state reserved (T06); recording must be exclusive with
  playback (T05 session model covers exclusivity — recording takes the same session lock).
- The emergency shortcut must never be recorded (§9) — T07's handler runs in the extension; make
  recording observe around it explicitly.

## Tasks

### Prototype first (report before implementing broadly)

- [ ] Spike: what can a gnome-shell extension actually see about input aimed at one window on
      GNOME 50? Check Clutter event propagation to window actors, `Meta.Window` event masks, and
      whether key text arrives pre-composed (IME) or as raw keysyms/keycodes. Write findings +
      limitations into this file. **Go/no-go decision recorded here.**
- [ ] If Shell-side observation proves insufficient, evaluate the narrowest acceptable fallback
      and get explicit user sign-off before touching `/dev/input` (spec discourages it; any such
      step needs a new approved requirement per §13).

### Recorder design (after go)

- [ ] `guisesh record OUT.gui [--target id/app]`: binds target like playback (T04), takes the
      session (T05 ownership — recording is exclusive with playback), arms HUD RECORDING state
      (T06), requires fresh local authorization to start.
- [ ] Scope: only events associated with the selected window. Focus leaving scope ⇒ pause safely
      (document what "pause" means for in-flight composed text); resume only when focus returns or
      user restarts. Never record desktop-wide background activity.
- [ ] Translation to manuscript actions:
  - pointer motion coalesced into CLICK/DOUBLECLICK/DRAG where reliable (decide thresholds:
    movement radius, press duration); retain meaningful timing as WAIT directives (bounded).
  - keyboard: normalize chords to KEY; combine consecutive printable input into TYPE **only when
    reconstruction is certain** (no IME composition guessing, no silent loss — §9); otherwise emit
    faithful KEYDOWN/KEYUP sequences or mark unsupported.
  - scroll normalized to SCROLL with explicit positioning per T08's decision.
  - coordinates converted into the same window-relative space as playback (T04 transform, inverse
    direction) — unit-test round-trip: record → manuscript → replay lands on the same pixels.
- [ ] Password/sensitive-entry handling (§9): detect password fields best-effort (AT-SPI2 role via
      upstream `ui_tree`? focused-widget hints?) — where detection is unreliable, warn visibly in
      HUD, provide a pause control, and require user review of the generated manuscript before it
      can be played. Recordings stay private/local like run artifacts (T03 retention rules).
- [ ] Output: valid manuscript parseable by T08's parser (validate automatically at end of
      recording); optional screenshot references / separate recording journal alongside.
- [ ] Stop/pause controls: emergency stop still works during recording (T07 triggers); recording
      end writes the manuscript atomically (never leave a half-written .gui presented as valid).

### Tests

- [ ] Unit: event-sequence → manuscript translation fixtures (clicks, drags, chords, typed text,
      scroll), coordinate round-trip, coalescing thresholds, focus-loss pausing.
- [ ] Live (authorized): record a simple workflow in the disposable test app; inspect generated
      manuscript; validate; replay against the same target config; verify §12's recording
      acceptance list (coordinate consistency, timing sanity, visible indication, exclusivity,
      pause/stop, focus-loss handling, unsupported-input reporting).

## Acceptance criteria

- [ ] Prototype findings + go/no-go recorded **before** implementation started.
- [ ] Recorded manuscript validates with the playback parser and replays to the same effect.
- [ ] Recording is exclusive with playback, visibly indicated, stops safely on focus loss, and
      never captures the emergency shortcut.
- [ ] Sensitive-entry policy implemented or its limits explicitly documented with warnings.