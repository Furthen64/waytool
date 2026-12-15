# T07 · Emergency stop: shortcut, HUD button, out-of-band CLI, latency measurement

| | |
|---|---|
| **Spec** | §7 "Emergency stop" subsection |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T05 (cancellation latch, STOPPING state), T06 (HUD stop control) |
| **Status** | not started |

## Why

Three independent ways to halt a running session, all of which must work even while the playback
queue is busy with a long TYPE, DRAG, WAIT or pixel poll. Already-delivered events can't be
undone — the goal is cessation of *new* injection fast (§7 target: < 50 ms from delivered stop
signal under normal operation; measure, don't promise real-time).

## Current state

- T05 introduces the cancellation latch (`AtomicBool` + notify) consulted between events by all
  long-running primitives. This task adds the three triggers and measures what actually happens.
- Upstream has no global-shortcut mechanism; GNOME shortcuts live in gsettings
  (`org.gnome.shell.keybindings` / custom-schema keybindings) or via the extension's
  `Main.overview`/actor key handling. The extension already runs inside gnome-shell, so a Shell
  side key handler is the natural place for the shortcut.

## Tasks

### Trigger 1 — global shortcut (proposed `Super+F12`)

- [ ] Check conflicts on the target machine: `gsettings list-recursively org.gnome.mutter | grep -i f12`,
      default GNOME bindings, and any accessibility features using Super+F12. Record findings;
      pick a fallback (e.g. `Super+Shift+Escape`) if it collides.
- [ ] Implement in the extension: capture the combo at the Shell level while a session is active
      (register only during ARMING/RUNNING to minimize intrusion; unregister otherwise), then call
      the daemon's stop path. Must work when focus is in any app, including fullscreen.
- [ ] Verify the shortcut itself is never recorded by T11's recorder (§9) and never injected.

### Trigger 2 — HUD stop control

- [ ] Wire the clickable region built in T06 to the same stop path as trigger 1. It must not grant
      ownership or inject anything — latch cancellation only.
- [ ] Confirm clicks on it don't fall through to the window underneath, and that it remains
      hittable while the Shell is in overview (or document the state where it isn't and rely on
      triggers 1/3 there).

### Trigger 3 — out-of-band CLI

- [ ] `guisesh stop`: connects to the daemon socket, calls `StopSession(reason)`; daemon accepts
      it from **any** local connection (it cannot make things worse — worst case it stops a run
      early), latches cancellation immediately, returns once STOPPING is entered. Never grants
      injection rights (T05 rule). Exit codes per T03 (0 = stopped or already idle? define: 0 if
      a session was stopped, 0 with note if none active — pick one and document).
- [ ] Works while the owner CLI is hung/killed (independent process, independent connection).

### Backend immediacy

- [ ] When the latch trips: playback loop stops dispatching new actions at the next check point;
      in-flight single events finish (unavoidable); held keys/buttons released via T05 cleanup;
      queued work dropped. Verify TYPE-with-delay, DRAG interpolation, WAIT, and WAIT_PIXEL all
      observe the latch within their per-step interval (choose step sizes ≤ ~20 ms for waits so
      the < 50 ms goal is reachable; document the chosen granularity).
- [ ] HUD transitions to STOPPING and stays until the daemon confirms cleanup finished (§7: keep
      the warning visible until injection actually stopped).

### Measurement

- [ ] Instrument stop latency: timestamp when each trigger's signal reaches the daemon vs when the
      last injected event was emitted. Measure under: idle-wait, fast typing (delay 0 and 25 ms),
      mid-drag, mid-WAIT_PIXEL poll. Record numbers in this file (table), on the real machine.
- [ ] If > 50 ms anywhere in normal operation, find the blocking step and fix or document why it
      can't be fixed without violating another rule.

## Acceptance criteria

- [ ] All three triggers verified live during waits, active typing, dragging, and pixel polling.
- [ ] Queue cancellation + held-input release observed (test manuscript holds a key, stop fires,
      keyboard-state viewer shows release).
- [ ] Latency table recorded with methodology; goal met or deviation explained.
- [ ] `guisesh stop` from a second terminal works while owner is alive, hung, or dead.
- [ ] Stop path provably cannot inject or grant ownership (code review note + test that a stop
      caller gets no input methods).