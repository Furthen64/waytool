# T03 · CLI surface and output contract

| | |
|---|---|
| **Spec** | §10 (CLI and output), §7 (output-path restriction), §5 (file format hints) |
| **Priority** | Required |
| **Milestone** | 1 |
| **Depends on** | T02 |
| **Status** | not started — partially pre-empted by T08 (2026-12-16): the `validate` command
already implements the exit-code-2-on-invalid-syntax rule with `--json`, and the contract proposal
below is what T08 built against. Remaining: full exit-code module, run-dir helper, journal writer,
remaining command stubs. |

## Why

Every later task implements against one agreed command surface, exit-code scheme, machine-readable
mode, and run-directory layout. Fixing the contract first keeps parser/playback/assertion tasks
from inventing incompatible interfaces. This task is mostly writing the contract down plus the
shared Rust types; commands themselves land in their own tasks.

## Contract proposal (adjust after review, then implement)

### Commands

| Command | Purpose | Implemented by |
|---|---|---|
| `guisesh windows [--json]` | Enumerate windows with unique ids; app/title/geometry/focus/workspace | T04 |
| `guisesh validate FILE.gui` | Parse + validate without any input | T08 |
| `guisesh play FILE.gui [--step] [--out-dir DIR]` | Authorize and execute one manuscript | T09 |
| `guisesh record OUT.gui [--target ...]` | Record a human demonstration | T11 |
| `guisesh inspect [...]` | Read-only target/capture inspection within authorization | T04/T09 |
| `guisesh status [--json]` | Session state; never grants ownership | T05 |
| `guisesh stop` | Out-of-band emergency stop | T07 |

Manuscript file extension: `.gui`.

### Exit statuses (distinct nonzero per spec §10)

Proposed constants in a shared module (`src/session.rs` or `src/cli_exit.rs`):

| Code | Meaning |
|---|---|
| 0 | success |
| 2 | invalid manuscript syntax (clap's own usage errors also use 2 — acceptable overlap, document) |
| 3 | ambiguous or missing window target |
| 4 | session busy / not owner |
| 5 | authorization or safety failure (consent lost, HUD dead, lock, topology) |
| 6 | assertion failure |
| 7 | cancelled (emergency stop, owner disconnect) |
| 1 | any other failure |

Rule from spec: never exit 0 for input merely queued when execution failed.

### Machine-readable mode

- `--json` on `windows`, `status`, `inspect`; `play` writes `summary.json` regardless and prints
  a one-line human summary (or JSON with `--json`).
- `journal.jsonl` is the machine-readable run record (schema below); stdout stays human-first.

### Run output layout

```text
<out-dir>/<run-id>/            # default out-dir: ~/.local/state/guisesh/runs/ (XDG state)
  manuscript.gui               # copy of the source (respect redaction policy)
  journal.jsonl
  summary.json
  frames/
    000000-baseline.png
    000001.png
    ...
```

- `run-id`: timestamp + short random suffix; document format.
- Manuscripts are untrusted (§7): all paths written by a run must resolve inside the run dir;
  reject absolute paths and `..` escapes in `SCREENSHOT "..."` arguments at validation time.
- Retention: keep last N runs or provide `guisesh clean`; artifacts may contain sensitive screen
  content — say so in help text. Document where they live.

### Journal record schema (proposal)

One JSON object per line: action index, manuscript line number + source text (redacted for
TYPE), operation, target window id, timestamp, geometry revision (T04 defines it), outcome
(ok/fail/aborted), duration ms, screenshot filename when captured. Assertion records include
expected color, measured color, coordinates, frame reference. Held-key/button events recorded on
release-or-abort with enough detail to reconstruct cleanup.

## Tasks

- [ ] Review/adjust the proposals above against spec §10; write the settled contract into this
      file (and later into user docs in T12).
- [ ] Implement exit-code constants + mapping from internal error kinds (anyhow context tags or
      an enum) in one place; wire `main.rs` to use them.
- [ ] Add `--json` plumbing convention (serde structs shared between daemon replies and CLI
      output; reuse `protocol::WindowDict` rendering where possible).
- [ ] Run-directory helper: create `<out-dir>/<run-id>/frames/`, resolve-and-confine output
      paths, run-id generation; unit-test path confinement (escape attempts rejected).
- [ ] Journal writer skeleton (`src/journal.rs`): append-only JSONL, fsync policy documented,
      redaction hook (TYPE text replaced by `<redacted:N chars>` unless opted out).
- [ ] Stub the new subcommands so they compile and print "not implemented" with the right exit
      code until their tasks land.

## Acceptance criteria

- [ ] Contract written down and referenced by T04–T11 task files.
- [ ] Exit codes distinct per spec list; verified by stub commands.
- [ ] Path-confinement unit tests pass; journal writer round-trips a record in a test.