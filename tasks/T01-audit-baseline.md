# T01 · Audit and baseline

| | |
|---|---|
| **Spec** | §2 (instructions), §11 step 1 |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | — |
| **Status** | in progress (code audit done 2026-12-15; machine verification pending) |

## Why

The spec forbids assuming upstream features exist as described. This task pins down what the
checked-out waytool actually does, records it here so later tasks don't re-audit, and verifies
the build/test baseline on the target machine.

## Baseline notes (audited from commit `25d2161`)

### CLI (`src/main.rs`, clap derive)

Subcommands: `daemon`, `tray`, `key`, `key-chord`, `key-code`, `key-down`, `key-up`, `type`,
`move`, `move-global`, `move-rel`, `click`, `button-down`, `button-up`, `click-at`,
`click-global`, `screenshot`, `stream-at`, `window`, `focus`, `find-window`, `click-in`,
`type-in`, `ui-tree`, `ui-find`. Dispatch at `main.rs:423+`; client commands connect to the
daemon, none of them execute input locally.

### Wire protocol (`src/protocol.rs`)

D-Bus spoken peer-to-peer over `$XDG_RUNTIME_DIR/waytool.sock` (no bus in the middle; access is
the socket's filesystem permission inside the 0700 runtime dir). Interface
`com.mxshift.Waytool.Daemon1` at `/com/mxshift/Waytool/Daemon`; incompatible changes are meant
to bump the interface name (`Daemon2`). Methods cover all input primitives (incl. held
`key_down`/`key_up`, `button_down`/`button_up`, `type_text(text, delay_ms, hold_ms)`), pointer
moves in stream pixels or global logical coords, `streams()`/`stream_at()`/`screenshot()`, and
the extension-backed window methods (`windows`, `window(id)`, `focus(id)`, `monitors`,
`find_window(pattern, all)`, `click_in`, `type_in`, `ui_tree`, `ui_find`). Frames arrive as
memfd RGBA8 (`Frame { width, height, rgba }`). Unit-test pattern worth copying: a stub
interface served over a `UnixStream::pair` (`protocol.rs` tests).

### Daemon lifecycle (`src/daemon.rs`)

- Holds one backend session (`Arc<Backend>`), swapped wholesale on display reconfiguration.
- Refuses input while logind says the screen is locked (`screen_locked()`, ~1 s grace via
  `locks_soon()`); portal sessions that end because of a lock are re-established after unlock
  with a fresh consent dialog (`spawn_session_watcher`, `reestablish`).
- `session_survives()` keeps the session when a monitor change doesn't invalidate it; otherwise
  re-consent. `sd_notify(READY)` only once consent is done and the socket listens.
- **No notion of clients-with-ownership**: any process running as the user can connect and
  inject. This is the main thing T05 must change (spec §7: modify the injection authority, not
  just a CLI wrapper).

### Backends (`src/backend.rs`, `portal.rs`, `eis.rs`, `wayland.rs`, `wlr_*.rs`)

Choice between portal/libei (ashpd RemoteDesktop + ScreenCast portals, reis for libei, PipeWire
capture) and native Wayland protocols (virtual keyboard/pointer + capture protocols). Both
expose the same primitives: `type_utf8`, `keysym(press)`, `button`, `click`, `move_rel`,
`move_to_pixel(stream, x, y)`, `move_to_global`, `streams()`, `capture()`. GNOME uses the
portal backend in practice.

### Capture (`src/capture.rs`)

`pipewire_capture_frames(fd, node_ids)` opens a **fresh PipeWire connection per capture**, grabs
one frame per stream, closes everything on return; 10 s watchdog. So there is **no persistent
capture stream upstream** — spec §6's "prefer a persistent stream if upstream supports it"
resolves to: keep per-action captures, but reuse one daemon-side portal fd/session (already the
case) rather than re-consenting.

### Windows (`src/windows.rs`, `gnome-extension/extension.js`)

Per-desktop providers; GNOME goes through the extension's D-Bus object on gnome-shell's own
connection (`org.gnome.Shell`, `/com/mxshift/Waytool`, interface `com.mxshift.Waytool`:
`GetWindows`, `GetWindow`, `FocusWindow`, `CanCommitText`, `CommitText`, `ForwardKey`). Every
call is gated by `callerIsDaemon()` — bus credentials + pidfd-pinned `/proc/<pid>/exe` whose
basename must equal `DAEMON_BINARY = 'waytool'` (`extension.js:94,242`).

Window dict fields (from `windowToDict`, `extension.js:128`): `id` (Meta window id — session-
local, not stable across restarts), `title`, `wm_class`, `app_id`, `pid`, `monitor` (connector
name), `is_x11`, `frame_x/y/w/h`, `client_x/y/w/h`, `focused`, `minimized`, `maximized`,
`fullscreen`, `on_all_workspaces`, `workspace`, `on_active_workspace`. **No per-window scale**;
scale comes from `monitors()`.

Selector resolution (`windows.rs:794+`): a string that parses as u64 AND names an existing id
wins; otherwise it's a case-insensitive substring pattern over wm_class/app_id/title that must
match exactly one window. Multiple matches → loud error listing candidates. This already
satisfies much of spec §4's "ambiguous selector fails".

### Extension extras

`gnome-extension/service.js` tracks the systemd user unit over D-Bus and is deliberately
shell-import-free so plain `gjs -m` can exercise it — the pattern to follow for testable HUD
logic in T06. The extension also provides a Quick Settings toggle and tray indicator.

### Tests

Unit tests inline in `src/` (`cargo test`). Integration: `tests/integration/{sway,niri,labwc}.sh`
run in CI containers; `plasma.sh` runs inside a Plasma session. **No GNOME integration tests**
— acceptance on GNOME 50 must be scripted/manual on the real machine (T12).

## Tasks

- [x] Read the codebase; record baseline notes above (done 2026-12-15).
- [x] Build baseline (done 2026-12-15): Ubuntu 26.04.1 LTS, rustc/cargo 1.93.1, GNOME Shell
      50.1, `XDG_CURRENT_DESKTOP=ubuntu:GNOME`. `cargo build --release` finished clean in 5m38s
      (no errors; tree was pristine at `25d2161` apart from untracked `tasks/`, `TECH_TERMS.md`).
- [x] Test baseline (done 2026-12-15): `cargo test` → **28 passed, 0 failed, 7 ignored**
      (35 unit tests; no Rust integration tests — `tests/integration/*.sh` are compositor scripts).
- Machine state noted 2026-12-16: this checkout *is* on the target desktop (Ubuntu 26.04.1,
  GNOME Shell 50.1), but `waytool.service` is inactive, no daemon socket exists, and the waytool
  gnome-shell extension is **not enabled** — the live checks below need the extension installed +
  a logout/login (or `gnome-extensions enable`) first, plus user authorization per run. Also:
  no rustup/clippy on this machine (source-built toolchain), so CI's clippy gate can't be run
  locally.
- [ ] On the target machine (Ubuntu 26.04 / GNOME 50), **with explicit user authorization**,
      verify upstream behavior end-to-end and note deviations from the table in README.md:
      - [ ] daemon starts, consent dialog appears once, socket comes up
      - [ ] `screenshot`, `click-at`, `type-in`, `key`, `windows`, `focus`, `find-window` work
      - [ ] extension toggle starts/stops the unit; behavior after screen lock/unlock
      - [ ] two windows of one app are distinguishable by id via `window <id>`
- [ ] Confirm this task breakdown still matches reality; adjust other files' "current state"
      sections if the audit missed something.

## Acceptance criteria

- [ ] Baseline notes reviewed and corrected against the real machine.
- [ ] `cargo build --release` and `cargo test` results recorded here.
- [ ] Any gap between spec assumptions and upstream reality written down where later tasks will
      see it.