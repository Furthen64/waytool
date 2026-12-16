# AGENTS.md — working notes for AI agents in this repo

This checkout is **guisesh**, a private GNOME-focused fork of [waytool](https://github.com/mx-shift/waytool)
(Apache-2.0). The modification plan lives in `docs/MODIFICATIONS.md`; the work breakdown
with status, decisions and verification logs lives in `tasks/` (start at `tasks/README.md`).
Read the relevant task file before touching its area; record deviations there, not just in code.

## Build & test

- `cargo build --release`, `cargo test`, `cargo fmt --check` all work on this machine.
  CI additionally runs `cargo clippy --all-targets -- -D warnings` — clippy/rustup are NOT
  installed locally, so treat CI as the clippy gate.
- Demo apps: `example_demos/CubeDemo/build.sh` / `launch.sh` (.NET SDK 10 present).
- No daemon may be started, no input injected into the real desktop, without explicit
  per-run user authorization (spec §2, restated in every task file). Static checks
  (`validate`, unit tests, sandboxed captures) need no authorization.

## Sandbox & test processes — PID ledger

Testing GUI apps here means launching Xvfb/openbox/app instances. These sessions have
already collided once with a pre-existing display (`:97`), so follow these rules:

1. **Never assume a display number is free.** Check `/tmp/.X11-unix/X*` (and
   `pgrep -x Xvfb`) first; pick an unused one and note it.
2. **Launch tagged:** prefix background launches with `GUISESH_SANDBOX=1` so strays are
   findable later via `pgrep -f GUISESH_SANDBOX`.
3. **Record every launch** by appending one line to the runtime ledger
   `/tmp/opencode/agent-pids.log` (outside git on purpose — live PIDs must not churn the
   tree): `<epoch> <pid> <display-or-dash> <full command>`.
4. **Clean up by verification, never by bare PID** (PIDs get reused): for each ledger line,
   confirm `/proc/<pid>/cmdline` still matches the recorded command before killing; then sweep
   `pgrep -f GUISESH_SANDBOX` and re-check your display numbers. Report survivors *and whose
   they are*.
5. **Never kill or touch processes that are not in your own ledger.** The user runs their own
   sandboxes (`:96`, `:97` host a GTA1 Map Editor); those are off-limits even if they look
   like leftovers.

Example session tail:

```sh
while read -r epoch pid disp cmd; do
    [ -r "/proc/$pid/cmdline" ] || continue
    tr '\0' ' ' < "/proc/$pid/cmdline" | grep -qF "$cmd" && { echo "killing $pid ($disp)"; kill "$pid"; }
done < /tmp/opencode/agent-pids.log
pgrep -af GUISESH_SANDBOX || echo "no tagged strays"
```

## Evidence & scratch space

- Screenshots/captures from sandboxed runs land under `/tmp/guishot/…`; test scripts and
  pixel-check evidence under `/tmp/opencode/`. Both are disposable — never commit them,
  but quote their paths when reporting verification results.
- When claiming something works, attach command output or screenshot paths; compiling is
  not working (spec §2).
