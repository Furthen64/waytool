# T05 · Session ownership, lifecycle, and enforcement in the daemon

| | |
|---|---|
| **Spec** | §7 (session ownership and safety) except emergency stop (T07) and HUD heartbeat (T06) |
| **Priority** | Required — core, not polish |
| **Milestone** | 1 |
| **Depends on** | T02 (daemon identity), T03 (`status`, exit codes 4/5/7) |
| **Status** | not started |

## Why

Upstream's daemon accepts any same-user connection and injects immediately. Spec §7 requires
changing the **injection authority itself**, so that while a guisesh session is active, no other
path (including plain `guisesh key ...` / upstream commands through the same socket) can inject,
and no short-lived CLI can leave an unrestricted session behind.

## Current state

- Any process as the user connects to `$XDG_RUNTIME_DIR/*.sock` and every input method works
  (`src/protocol.rs`, `src/daemon.rs`). Requests serialize behind an input lock; re-establishment
  waits on consent.
- Screen-lock detection exists (`screen_locked()` via logind LockedHint) but only gates requests
  at call time; there's no watch that *aborts* work in progress.
- Portal-session end is detected by `spawn_session_watcher` → daemon shuts down (or re-establishes
  after unlock). Display topology changes go through `spawn_display_watcher` + `session_survives`.
- The extension already demonstrates non-transferable caller binding: bus credentials + pidfd-pinned
  `/proc/<pid>/exe` check (`gnome-extension/extension.js:219 callerIsDaemon`). Reuse this pattern
  for run ownership.

## Design decisions to make first (record here)

1. **Where sessions live:** extend the existing `Daemon` struct with a `Session` field
   (recommended — single injection authority, minimal change) vs. a second daemon process.
2. **Machine-wide arbitration:** spec says a per-user lock alone doesn't satisfy "one active
   session per machine". Proposal: `flock` on `/run/lock/guisesh.lock` (or
   `/run/user/$UID/guisesh-session.lock` if we document single-user-workstation scope as the
   accepted limitation — decide and write down permissions/limitations either way; do not add
   setuid or system services).
3. **Gating upstream commands while RUNNING:** while a session holds the daemon, all input/capture
   methods from *other* connections fail with exit-4-style errors; the owner connection may call
   only through the session API (playback dispatch), never raw `key`/`click`. This is an
   intentional behavior change to Daemon1 semantics — document it in the interface docs comment.

## Tasks

### Lifecycle state machine

- [ ] `enum SessionState { Idle, Arming, Running, Stopping }` in `src/session.rs`; transitions
      `IDLE → ARMING → RUNNING → STOPPING → IDLE` per §7; every transition logged to the journal.
- [ ] New daemon D-Bus methods (additive to `Daemon1`, or bump to `Daemon2` if you also change
      gating semantics for existing methods — your call, document): `BeginSession(owner params)`,
      `SessionStatus()`, `EndSession(reason)`, plus whatever playback needs (`ExecuteAction`).
- [ ] `ARMING` preflight before any live input (§7): target resolvable+verified (T04), portal
      consent alive, capture works (one test frame), HUD armed and heartbeat healthy (T06), kill
      switch registered (T07), watchdog running. Any failure → back to IDLE, exit 5, nothing
      injected.
- [ ] Fresh explicit authorization per run: interactive confirm on the owner's TTY (or
      `--yes` only with a documented local-attestation equivalent); never persisted, never
      auto-restored after disconnect (§7). Portal consent itself stays as upstream (once per
      daemon start).

### Ownership binding

- [ ] Owner = the live UnixStream connection that called `BeginSession`. Bind it via bus
      credentials + pidfd (copy the extension's `callerIsDaemon` technique daemon-side) so the
      identity can't be handed over; store pid + start time for the journal.
- [ ] Owner disconnect ⇒ session terminates (STOPPING → cleanup → IDLE). No takeover, no reconnect,
      no resume (§7). A second `BeginSession` while RUNNING fails immediately without disturbing
      the active run (exit 4).
- [ ] `status` and `stop` are separate connections that **never** grant ownership (`stop` is the
      one exception by design — T07 defines its narrow authority: latch cancellation, nothing else).
- [ ] Machine-wide lock per decision above; document who can contend with it and what happens.

### Termination conditions (all → STOPPING, then cleanup)

- [ ] Wire each into the daemon and test each fires: owner disconnect; supervisor/CLI failure
      (owner process dies — pidfd watch); capture or input authorization loss (existing session
      watcher path); extension disabled or heartbeat lost (T06 signal); screen lock (extend
      `screen_locked` into an active watch during sessions, not just request-time gating);
      suspend/resume (logind `PrepareForSleep`); unsafe monitor topology change (hook
      `spawn_display_watcher`'s re-establish path — a session must NOT survive re-consent).
- [ ] Cleanup on termination (§7): cancel queued work; release every held key/button tracked in
      the session (backend has `key_up`/`button_up`; track the held set as actions execute);
      close/revoke the emulation session via existing backend `close()`; log cleanup steps
      separately from injection stop. Warning/HUD stays visible until injection actually stopped
      (coordinate with T06/T07 ordering).

### Bounded execution primitives

- [ ] Action dispatch API takes one logical action per call (or bounded batches) and checks a
      cancellation latch between events; long TYPE loops, DRAG interpolation, WAIT and pixel
      polling all consult the latch per character/step/tick so emergency stop can't be blocked
      (§7 "bounded event batches"). Implement the latch here (`AtomicBool` + notify), T07 wires
      the triggers.
- [ ] Physical-interference detection: investigate whether GNOME 50 exposes anything reliable
      (e.g. focus changes are detectable via extension; raw device activity is not). Expected
      outcome: document the limitation and rely on per-action target revalidation (T04).

## Acceptance criteria

- [ ] Second concurrent `play` fails with exit 4 and the first run is unaffected (test with two
      terminals).
- [ ] Killing the owner process mid-run stops injection within the watchdog interval; no new
      session can take over; state returns to IDLE only after cleanup completes.
- [ ] Screen lock / suspend during a run aborts it; held keys released (verify with a key-down
      test manuscript against a keyboard-state viewer).
- [ ] While RUNNING, raw input methods from a second connection are refused (exit 4); after the
      session ends they work again for the owner-less daemon (upstream behavior restored).
- [ ] All termination conditions above have at least one automated or scripted test each.