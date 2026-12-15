# T12 · Hardening, acceptance tests, and documentation

| | |
|---|---|
| **Spec** | §11 step 6, §12 (acceptance tests), §6 privacy, §2 reporting rules |
| **Priority** | Required |
| **Milestone** | 1 close-out (first list) + milestone 2 close-out (second paragraph) |
| **Depends on** | Everything before it (milestone-1 list after T10; recording list after T11) |
| **Status** | not started |

## Why

The spec's acceptance lists are the definition of done, and several items span multiple tasks
(races, failure injection, privacy). This task runs them as one scripted pass on the real machine,
fixes what falls over, and writes the user documentation. **All live testing here needs explicit
user authorization per session.**

## Tasks

### Acceptance run — milestone 1 (§12 first list)

Work through each bullet, checking it off with a note of how it was verified (script output,
observation):

- [ ] Two windows of one app: enumerate, target exactly one by id; ambiguous selector fails.
- [ ] Close the target mid-playback / shift focus to an unrelated app: run stops without sending
      the next action elsewhere. Repeat with window moved mid-run and under fractional scaling.
- [ ] Small manuscript exercising typing (incl. Swedish characters), shortcuts, click,
      double-click, right-click, drag, scroll, waits in the disposable test GUI; baseline + fresh
      post-action images exist for each.
- [ ] Pixel assertions correct/incorrect against known-color surfaces, tolerance + timeout
      behavior; assertion failure prevents subsequent input.
- [ ] Invalid syntax, out-of-bounds coordinates, unsafe output paths all fail without injecting.
- [ ] HUD visible, shows target and activity, never steals focus; fullscreen/overview states
      either supported or playback refuses them (per T06's finding).
- [ ] Second session attempt fails; ownership takeover fails; killing the owner, disabling the
      extension, revoking authorization, or dropping capture each stop injection with no automatic
      restart.
- [ ] Emergency stop via shortcut, HUD, and CLI during waits and active operations; queue
      cancelled; held input released; latency numbers from T07 still hold.
- [ ] Output private, redaction sensible, errors line-numbered, machine-readable results present.

### Failure injection & robustness pass

- [ ] Script the repeatable ones (owner kill, extension disable via `gnome-extensions disable`,
      socket removal, monitor hot-plug if available on the workstation) so future changes can
      re-run them; note which need manual steps.
- [ ] Decide what stays in CI: upstream compositor integration tests (`tests/integration/*.sh`)
      should still pass — they guard the shared backend code guisesh didn't rewrite. GNOME-side
      acceptance stays scripted-manual (no headless GNOME per spec scope); document how to run it.

### Privacy review (§6, §7)

- [ ] Audit everything a run writes: journal, summary, frames, manuscript copy, HUD history,
      error messages, logs (daemon stderr, tray). Confirm TYPE content is redacted by default
      everywhere persistent; confirm out-dir confinement holds under symlink tricks; confirm no
      secret-bearing source text leaks into journals when redaction is off-but-available.
- [ ] Retention controls documented (where runs live, how to delete, recommended cleanup).

### Documentation

- [ ] User docs (replace/extend README for the fork): install from checkout, GNOME extension
      setup, daemon unit, every CLI command with examples, manuscript grammar reference (from
      T08), coordinate-space explanation (T04), exit codes + JSON modes (T03), safety model and
      its limits (what guisesh enforces vs. what same-user OS privileges still allow — §7's
      distinction), known limitations collected from every task file.
- [ ] Upgrade notes: GNOME-specific APIs used (extension D-Bus surface, Clutter actors, input
      method calls, logind signals) gathered in one place for future GNOME releases.
- [ ] Final report per spec §2: actual test results including limitations; nothing declared
      working on compile-success alone.

## Acceptance criteria

- [ ] Every §12 milestone-1 bullet checked with verification evidence attached or linked.
- [ ] Failure-injection scripts committed and passing (or manual steps documented precisely).
- [ ] Privacy audit findings resolved or explicitly accepted.
- [ ] Docs complete enough that a fresh checkout → working guisesh session is followable without
      reading this repo's task files.