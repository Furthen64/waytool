# T06 · GNOME Shell HUD and extension↔daemon heartbeat

| | |
|---|---|
| **Spec** | §8 (GNOME Shell HUD), §7 heartbeat requirement |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T02 (extension naming), T05 (session states to display; heartbeat consumed by T05's termination logic) |
| **Status** | not started |

## Why

The user must always be able to see that automation is running, what it is doing, and how to stop
it — and the daemon must treat a dead HUD as a safety failure, not a cosmetic one. Spec §8 says
extend the existing waytool extension; keep parsing/journaling/image work out of the Shell process.

## Current state

- `gnome-extension/extension.js` exports `com.mxshift.Waytool` on gnome-shell's session bus with
  six methods, all gated by `callerIsDaemon`. It already builds shell chrome: `AgentToggle`
  (Quick Settings `QuickToggle`) and `AgentIndicator` (`SystemIndicator`).
- `gnome-extension/service.js` is deliberately free of gnome-shell imports so plain `gjs -m` can
  test it — follow this pattern for HUD state logic.
- Daemon→extension direction doesn't exist yet: today only the daemon calls in. The HUD needs
  daemon-pushed updates (or extension polling); decide below.

## Design decisions (record here)

1. **Push vs poll:** recommend daemon pushes via new extension D-Bus methods
   (`HudUpdate(dict)`, `HudClear()`) called from the session loop; extension never polls. Keeps
   latency low and Shell idle when no session runs.
2. **Actor placement:** a Clutter actor added to the background/overlay group of the primary
   monitor's work area? Spec wants bottom-right of the *primary monitor*, must not steal focus or
   intercept clicks except the stop button, and must survive overview/fullscreen as well as
   possible. Investigate `global.get_window_actor()` overlay vs panel box; document what GNOME 50
   actually allows (fullscreen apps may cover normal actors — §8 says if visibility can't be
   assured in a state, playback must refuse that state; wire that check into T05 ARMING/T04).
3. **Event volume:** coalesce high-frequency pointer motion visually (e.g. "drag →(x,y)"), one
   line per logical action plus injected key/button transitions; cap history length (ring buffer
   of ~20 entries). Never block the Shell main thread: updates are small dicts, applied on the
   bus message handler directly.

## Tasks

### Extension side (GJS)

- [ ] HUD module with pure state logic separated from Clutter (service.js pattern): given an
      update dict, produce the display model (session id, target app/window title, current
      manuscript line + action count, current operation, recent event list, recording-vs-playing
      badge, stop-button affordance). Unit-testable under `gjs -m`.
- [ ] D-Bus methods `HudUpdate`/`HudClear` gated by `callerIsDaemon` like existing ones; apply to
      a persistent actor anchored bottom-right of the primary monitor using real monitor geometry
      (`global.display.get_monitor_geometry(primary)`), repositioned on monitor changes.
- [ ] Distinct visual states: idle-hidden, ARMING (warning only), RUNNING, RECORDING (§9 will
      reuse it), STOPPING ("stopping…" until daemon confirms cleanup done — coordinate ordering
      with T05/T07 so the warning never disappears before injection stops).
- [ ] Event rendering: pending / injected / verified markers per action (§8); TYPE content shown
      as "typed N chars" (redacted) while the journal keeps its own redaction policy (T03).
- [ ] Stop control: clickable region on the HUD that calls a narrow extension→daemon path or
      directly triggers the kill switch (decide in T07; HUD must not itself be able to inject or
      grant ownership). It is the only interactive element; everything else
      `reactive = false` / passes clicks through.
- [ ] Heartbeat: daemon sends periodic `HudPing(seq)` during a session (or extension answers
      `HudAlive` on demand — pick one direction and implement the *daemon-side* watchdog in T05's
      termination list). Extension disable/reload ⇒ daemon notices within the heartbeat interval
      and aborts the session.

### Daemon side (`src/hud.rs`)

- [ ] HUD client: send state updates at each lifecycle transition and per action (batched where
      cheap); handle extension-gone errors as safety failures (feed T05).
- [ ] Respect §8: no parsing/assertions/image work in Shell; dicts stay small; document every
      GNOME-specific API used (Clutter actor groups, monitor geometry, input-method APIs already
      documented upstream) for future GNOME upgrades.

## Verification tasks (real machine, authorized)

- [ ] HUD visible during waits, typing, dragging, capture; does not steal focus; stop button is
      the only clickable part.
- [ ] Fullscreen window on target monitor: verify whether HUD is covered; if yes, playback must
      refuse fullscreen targets (or use an overlay that survives — investigate `Meta` overlay
      layers) — record the outcome and wire the check.
- [ ] Overview mode, notifications, fractional scaling, monitor hot-plug, screen lock (extension
      gets disabled → session aborts via heartbeat), extension reload mid-session.
- [ ] HUD footprint considered when targeting windows near bottom-right (§8): document the rect so
      manuscripts can avoid clicking it.

## Acceptance criteria

- [ ] Warning + status HUD present for the whole active session including waits/capture; removed
      only after injection confirmed stopped.
- [ ] Every logical action and key/button/scroll transition appears in the live stream (motion may
      coalesce); Shell stays responsive (no main-thread stalls observed while typing fast).
- [ ] Heartbeat loss (disable extension mid-run) aborts the session within one interval.
- [ ] Focus never moves because of the HUD; clicks pass through except the stop control.
- [ ] GNOME-API usage documented for upgrade path.