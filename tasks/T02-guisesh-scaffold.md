# T02 · guisesh scaffold: fork layout, naming, module skeleton

| | |
|---|---|
| **Spec** | §1 (objective), §13 (non-goals: keep Rust/GJS architecture) |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T01 |
| **Status** | in progress 2026-12-16 — decision recorded below; code changes underway. Live GNOME steps need user action (see Blocked). |

## Decision (recorded before coding, per tasks rule)

Follows the recommendation above, with these specifics:

1. **One crate, renamed.** `[package] name = "guisesh"`, `version = "0.1.0"` with a comment that
   it forks waytool 1.0.1; Apache-2.0 license, LICENSE file and upstream attribution (`repository`
   still points at mx-shift/waytool) retained per spec §1. All upstream subcommands stay.
2. **Own daemon identity.** Socket `$XDG_RUNTIME_DIR/guisesh.sock` (`protocol::socket_path()`),
   unit `guisesh.service` (`systemd/guisesh.service.in` + adapted `make-unit.sh`). A system
   waytool can coexist: different socket, different unit, same extension (next point).
3. **Wire identifiers stay upstream.** D-Bus names `com.mxshift.Waytool.*`, object paths, the
   extension UUID `waytool@mxshift.com`, the KWin script `kwin/waytool.js` and its XDG path
   `waytool/kwin/waytool.js` are protocol identities shared with components that keep their
   names — renaming them would break compatibility for zero gain. The extension's daemon check
   accepts **both** binary basenames (`guisesh` and `waytool`) during development.
4. **Extension Quick Settings toggle controls `guisesh.service`** (`service.js` `UNIT` constant);
   this fork's install.sh installs that unit.
5. **Backend env var:** `GUISESH_BACKEND` wins if set; `WAYTOOL_BACKEND` still honored as a
   fallback so upstream docs/scripts keep working during development (§2 "keep upstream usable").
6. **Packaging neutered:** `[package.metadata.deb]` / `[package.metadata.generate-rpm]` removed
   from Cargo.toml (private tool; install by hand per the recommendation), CI deb/rpm jobs
   dropped, release job needs only lint+binary. Tarball/binary names in CI become `guisesh`.
7. **CLI shape: flat subcommands.** `validate` (T08) is the pattern; no new stubs beyond what
   compiles — `play` & co. arrive with T09. T03 settles output-contract details.
8. **Module skeletons** wired into main.rs, doc comments citing spec sections:
   `session.rs` (§4 binding + §7 ownership/safety), `journal.rs` (§10 journal records + §7
   privacy/retention), `hud.rs` (§8 HUD + §7 heartbeat-as-safety-failure), `playback.rs`
   (§6 execution side + §10 `play` + §7 bounded batches/cleanup). `manuscript.rs` already exists
   (T08, §5).
9. **User-facing identity strings become guisesh**: log prefixes (`guisesh: …`), help text, tray
   id/title/unit, socket path in messages. Strings that name the *extension* or the KWin script
   file stay "waytool" because those components keep their names (e.g. windows.rs "GNOME with
   the waytool extension").
10. **Deferred:** README.md rewrite → T12. KDE/Plasma integration: binary invocations in
    `tests/integration/plasma.sh` renamed, but `kwin/` untouched — Plasma is not the target
    desktop and upstream KDE support keeps working through the checkout-relative script lookup.

## Why

guisesh is a derivative of waytool, not a rewrite. Decide the smallest fork shape that gives a
`guisesh` binary with its own daemon identity, keeps every upstream command working, and leaves
room for the new modules without touching the input/capture backends.

## Recommendation (decide, then record the decision here)

- **One crate, renamed.** waytool has no lib target and everything is `pub(crate)`; splitting out
  a separate guisesh crate would force an architectural refactor the spec forbids preferring
  against. Rename package/binary to `guisesh`, keep all upstream subcommands.
- **Own daemon identity.** New socket (`$XDG_RUNTIME_DIR/guisesh.sock`) and systemd unit
  (`guisesh.service`) so a guisesh session can't collide with an installed system waytool, and
  machine-wide arbitration (T05) has a clean scope. Parameterize or copy
  `systemd/make-unit.sh`.
- **Extension stays `com.mxshift.Waytool`.** Only change needed there: `DAEMON_BINARY` in
  `gnome-extension/extension.js:94` must accept `guisesh` (keep accepting `waytool` too, so an
  old daemon still works during development).
- **New code as flat modules** matching repo style: `src/manuscript.rs` (parser),
  `src/session.rs` (lifecycle/ownership), `src/journal.rs`, `src/hud.rs` (daemon side of the HUD
  bridge), `src/playback.rs`. No `mod guisesh { ... }` tree unless it clearly pays off later.
- **Packaging:** drop or neuter the deb/rpm metadata for now (private tool); install by hand
  (`cargo build --release`, symlink into `~/.local/bin`). Keep `gnome-extension/install.sh`
  working from the checkout.

## Tasks

- [x] Record the decision above (or your deviation) at the top of this file before coding.
- [x] Rename in `Cargo.toml`: package name `guisesh`, version `0.1.0` with a lineage comment
      (fork of waytool 1.0.1), description updated; Apache-2.0 license, LICENSE and upstream
      attribution (`repository`) retained (§1). deb/rpm metadata removed per decision 6.
- [x] Socket path: `protocol::socket_path()` → `$XDG_RUNTIME_DIR/guisesh.sock`; doc examples and
      every user-facing message updated (proven by `guisesh ping` error output below). D-Bus
      interface/object names deliberately unchanged (decision 3).
- [~] systemd unit: `systemd/waytool.service.in` → `guisesh.service.in` (git mv), Description and
      `make-unit.sh` adapted; generated unit verified (`Description=guisesh input/screenshot
      daemon`, `ExecStart="…/target/release/guisesh" daemon`). **Blocked:** live
      `systemctl --user start guisesh` READY-after-consent check needs install.sh run + session
      action + authorization (see Blocked below).
- [~] Extension: `DAEMON_BINARY` → `DAEMON_BINS = ['guisesh', 'waytool']` membership check in
      `callerIsDaemon`; misleading identity strings/comments fixed; `service.js` `UNIT` →
      `guisesh.service`. **Blocked:** reinstall via install.sh, log out/in, and the live window
      listing check need the user (see Blocked below).
- [x] Module skeletons wired into `main.rs` (alphabetical): `session.rs` (§4+§7), `journal.rs`
      (§10+§7), `hud.rs` (§8+§7), `playback.rs` (§6+§10+§7) — doc comments cite spec sections and
      the task that fills them; `manuscript.rs` already existed (T08). All compile warning-free.
- [x] CLI shape decided: flat subcommands (decision 7); `validate` is the pattern, no new stubs
      beyond what compiles. T03 settles output-contract details.
- [x] CI/packaging sweep: ci.yml binary/tarball names → guisesh, install wildcards → `*/guisesh`,
      deb+rpm jobs removed with a pointer comment, release job needs `[lint, binary]`; tray
      id/title/unit/context strings, autostart file (`autostart/guisesh-tray.desktop`, git mv),
      integration scripts (`waytool …` invocations → `guisesh …`, pkill patterns), log prefixes in
      src/, notification app_id, libei handshake name, memfd labels. Strings naming the
      *extension* or KWin script file stay "waytool" (decision 9); `kwin.rs` plugin-name prefix
      left paired with the untouched script (decision 10). README.md deferred to T12.
- [~] Regression: local `cargo fmt --check`, debug+release builds and `cargo test` green (log
      below); **blocked:** upstream commands against the renamed daemon on GNOME 50 need the live
      setup above plus per-run authorization.

## Verification log

- 2026-12-16: `cargo fmt --check` clean; `cargo build` compiles as **guisesh v0.1.0**; Cargo.lock
  diff is exactly the renamed package entry.
- 2026-12-16: `cargo test` → **47 passed, 0 failed, 7 ignored** (unchanged from T08 baseline).
- 2026-12-16: identity proof without a daemon — `target/debug/guisesh ping` →
  `Error: connecting to /run/user/1000/guisesh.sock — is \`guisesh daemon\` running?`;
  `guisesh validate tests/data/manuscripts/valid/spec_example.gui` → valid, exit 0;
  `--help` names the waytool *extension* correctly while all command examples say guisesh.
- 2026-12-16: `systemd/make-unit.sh "$PWD/target/release/guisesh"` emits
  `Description=guisesh input/screenshot daemon` + absolute-path ExecStart; `sh -n` / `bash -n`
  pass on make-unit.sh, install.sh and all four integration scripts (no shellcheck on this box;
  CI's shellcheck job remains the gate).
- 2026-12-16: JS checks at CI parity — `node --check` (ESM) passes on extension.js and service.js;
  `npx eslint@10.12.0 gnome-extension kwin` clean.
- Repo sweep: no unintended `waytool` strings left outside README/docs/tasks, D-Bus+UUID wire
  identities, extension/KWin-script references and attribution comments (grep evidence in session).

## Blocked — needs user action / authorization

1. `gnome-extension/install.sh` (installs updated extension files + `~/.config/systemd/user/
   guisesh.service` pointing at this checkout's release binary), then **log out and back in** so
   gnome-shell loads the changed extension code.
2. Enable via Quick Settings toggle → portal consent dialog → unit reaches READY (`Type=notify`).
3. Then the live regression: `guisesh windows`, `key`, `screenshot`, `type-in` through the renamed
   daemon, and the extension's callerIsDaemon accepting the `guisesh` basename. Injection tests
   need explicit per-run authorization (§2).
4. Note: an old `target/release/waytool` binary may still exist from pre-rename builds; harmless,
   delete at will. Nothing is committed yet — renames are staged (`git mv`), edits unstaged.

## Acceptance criteria

- [ ] `guisesh daemon` runs as `guisesh.service`, consent dialog appears once, socket is
      `guisesh.sock`. — *code done + socket path proven locally; live run blocked (see above)*
- [ ] All upstream waytool commands still function through the guisesh daemon. — *blocked: needs
      live setup*
- [ ] Extension window/focus/text calls succeed with the renamed binary (callerIsDaemon passes).
      — *code done (DAEMON_BINS); blocked: needs extension reinstall + logout/login*
- [x] Decision recorded; license/attribution intact.

## Open questions

- If the user also runs a system-installed waytool daemon, both would talk to the same extension
  object. FocusWindow from two sources could race. Document "don't run both during development"
  or add a caller/source field later — decide in T05 when designing ownership.