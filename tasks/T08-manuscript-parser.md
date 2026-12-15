# T08 · Manuscript language: parser, validator, `validate` command

| | |
|---|---|
| **Spec** | §5 (manuscript language), §10 (`validate`) |
| **Priority** | Required (validation); standalone command wanted |
| **Milestone** | 1 |
| **Depends on** | T02 (skeleton modules), T03 (exit code 2, `.gui` extension). Independent of all GNOME work — good parallel track. |
| **Status** | **done** 2026-12-16 — parser, validator and `validate` implemented and verified; see Verification log. User-facing grammar docs stay with T12 as planned; T09 consumes the AST. |

## Decisions made during implementation (deviations from the spec table)

1. **SCROLL requires an explicit position**: `SCROLL <up|down|left|right> <n> AT <x> <y>`.
   The spec's illustrative `SCROLL DOWN 3` is rejected at validation with an explanation —
   scrolling without a position could hit an unrelated window (§5 safety rule won).
2. **TYPE and SCREENSHOT values must be double-quoted strings**; bare words are refused so
   shell-mangled or hand-edited input fails loudly instead of silently changing meaning.
3. **Escapes are exactly `\"`, `\\`, `\n`**; unknown escapes and raw control characters inside
   strings are errors. `\\n` means a literal backslash + n, not a newline.
4. **Held-key balance is enforced statically**: KEYUP without KEYDOWN, double KEYDOWN of the same
   keysym, and any key still held at end-of-manuscript are all validation errors (fail-closed;
   runtime cleanup in T05 remains as a second line of defense). Chords (KEY) press+release
   atomically and never affect the held set.
5. **TARGET accepts exactly one of `id=` / `app=` / `title=`** (values quoted); re-TARGET
   mid-manuscript is allowed (explicit retargeting, not a silent switch). Every action except
   WAIT and SCREENSHOT requires a prior TARGET.
6. **Limits**: 1000 actions, TYPE ≤ 64 KiB, WAIT ≤ 60 s, WAIT_PIXEL timeout ≤ 30 s, tolerance
   0–255 per channel, scroll amount 1–100, |coordinate| ≤ 1 000 000 at parse time (frame-bounds
   checking is runtime work, T04), ≤ 50 diagnostics reported per manuscript.
7. **SCREENSHOT names** must be plain filenames (no separators, no leading `.`, `.png` extension)
   and unique within the manuscript — the run-dir confinement rule from T03 applied early.
8. KEY/KEYDOWN/KEYUP names resolve through upstream's `keys::keysym_from_name` (XKB names +
   aliases + single characters), so validation matches what playback will accept. Works headless.
9. CRLF files and a leading UTF-8 BOM are tolerated; full-line `#` comments only (leading
   whitespace allowed); mid-line `#` is always data (colors survive).

## Why

The manuscript is the primary user-facing artifact: readable, editable by humans and LLMs, and
fully validated *before* any input is injected (§5, §7 "treat manuscripts as untrusted"). This
task delivers the grammar, the parser, semantic validation, and `guisesh validate`. Execution
semantics land in T09; this task only defines what a valid manuscript *is*.

## Grammar proposal (from spec §5; adapt where needed, document changes)

- UTF-8 plain text, one action/directive per line. Blank lines and full-line `#` comments ignored.
  A line starting with `#` that parses as a color (`ASSERT_PIXEL ... #FF0000 ...`) is **not** a
  comment — comments are whole-line only; never strip mid-line `#...`.
- Case-insensitive keywords; string/selector values preserve case.
- Double-quoted strings with escapes: `\"`, `\\`, `\n` (document the exact set; reject unknown
  escapes at validation).
- Durations: integer + unit (`ms`, `s`). Coordinates: integers, window-relative logical (T04
  defines the space and origin).
- No shell execution, no loops/macros/variables, no expressions (§5 initial version).

### Instructions to parse (spec table)

| Instruction | Syntax | Notes for parsing/validation |
|---|---|---|
| TARGET | `TARGET id="42"` / `TARGET app="org.gnome.Nautilus"` | exactly one of id/app/title? define; title selector allowed but discouraged in docs |
| FOCUS | `FOCUS` | |
| MOVE | `MOVE <x> <y>` | optional until T04's move/resize investigation concludes |
| RESIZE | `RESIZE <w> <h>` | same caveat |
| CLICK / RIGHTCLICK / DOUBLECLICK | `<x> <y>` | |
| DRAG | `DRAG <x1> <y1> TO <x2> <y2>` | interruptible at runtime (T09) |
| SCROLL | `SCROLL DOWN 3` (+ up/left/right) | pointer positioning must be explicit — see open questions |
| KEY | `KEY Ctrl+Shift+S` | chord syntax reuses upstream key-chord names; validate keysym names against the daemon/keymap at validation time if cheap (`src/keymap.rs`) |
| KEYDOWN / KEYUP | `KEYDOWN Shift` | track held-set balance statically: KEYUP without KEYDOWN = error |
| TYPE | `TYPE "text"` | arbitrary UTF-8 incl. Swedish chars; never silently substituted at runtime |
| WAIT | `WAIT 500ms` | bounded max (define, e.g. 60 s) |
| SCREENSHOT | `SCREENSHOT "name.png"` | name confined to run dir (T03); reject absolute paths/`..` |
| ASSERT_PIXEL | `ASSERT_PIXEL <x> <y> #RRGGBB TOLERANCE <n>` | tolerance 0–255 per channel, default exact |
| WAIT_PIXEL | `WAIT_PIXEL <x> <y> #RRGGBB TIMEOUT <d>` | same comparison; bounded timeout (e.g. ≤ 30 s) |

### Limits (§5 "bound everything")

Enforce at validation: max actions per manuscript (e.g. 1000), max TYPE length (e.g. 64 KiB),
max per-action delay/rate, max total runtime estimate (sum of declared waits + per-action budget).
Exact numbers are a decision — record them here.

## Tasks

- [x] Define the AST in `src/manuscript.rs`: `Manuscript { actions: Vec<Action> }`, each Action
      carrying its source line number (`line`) and raw text (`raw`) for errors/journal.
- [x] Lexer/parser: line-oriented tokenizer (quotes split tokens anywhere, so `id="42"` lexes as
      `id=` + `"42"`), quoted strings with escapes, case-insensitive keywords. Pure functions, no
      I/O — unit-tested without a desktop.
- [x] Error type `Diag { line, message }` (line 0 = file-level); all problems collected per parse
      (capped at 50), single exit code 2 from the CLI.
- [x] Semantic validation pass: keysym names via `keys::keysym_from_name`; held-key balance;
      coordinate bounds (±1e6 sanity, negatives allowed — frame-bounds is runtime/T04); SCREENSHOT
      path confinement; all limits above; TARGET required before any input action except WAIT and
      SCREENSHOT.
- [x] `validate FILE.gui [--json]` wired into `main.rs` (still under the pre-rename binary name):
      per-line diagnostics on stderr, JSON result on stdout with `--json`, exits 2 invalid / 0 clean
      / 1 unreadable file; never connects to the daemon. Runtime-only failures ("window closed")
      are documented out of scope for validate.
- [x] Golden-file corpus under `tests/data/manuscripts/{valid,invalid}/`: 6 valid + 11 invalid
      files, each invalid one with a `.err` sidecar naming a diagnostic substring it must produce;
      driven by the `golden_corpus` unit test. Tricky cases covered: mid-line `#FF0000` not a
      comment, escaped quotes/backslash/newline in TYPE, unknown escape, KEYUP-without-KEYDOWN,
      absolute SCREENSHOT path, CRLF, BOM, case-insensitive keywords/units/directions.
- [x] Grammar documented: module doc comment in `src/manuscript.rs` + decisions list at the top of
      this file. (User-facing docs land in T12.)

## Verification log

- 2026-12-16: `cargo test` → **47 passed, 0 failed, 7 ignored** (baseline was 28+7; the 19 new
  tests are all `manuscript::tests::*`, including the golden-corpus driver over 17 fixture files).
- 2026-12-16: CI-equivalent run — `cargo build --release --locked` finished clean;
  `cargo test --release --locked` → **47 passed, 0 failed, 7 ignored**. `cargo fmt --check` clean.
  Clippy unavailable on this machine (no rustup; toolchain built from source) — CI's
  `cargo clippy -D warnings` remains the gate for that one.
- 2026-12-16: CLI demo with `target/release/waytool validate`:
  - valid file → `…spec_example.gui: valid — 12 action(s) (3 keyboard, 2 pointer, …)`, exit 0
  - invalid file → line-numbered diagnostics on stderr, exit 2 (e.g. `line 2: Shift (keysym
    0xffe1) is still held at the end of the manuscript — add a KEYUP or remove the KEYDOWN`)
  - multi-error file → all three problems reported with distinct line numbers in one run
  - `--json` → `{"ok":false,"file":…,"diagnostics":[{"line":2,"message":"expected a color like
    #FF0000 (got \"FFFFFF\")"}]}`, exit 2; valid JSON mode exits 0
  - missing file → anyhow error, exit 1
  - `validate` dispatches before any daemon connection in `main()` — no socket needed, proven by
    running it with the daemon inactive and no socket present.

## Acceptance criteria

- [x] Spec §5's example manuscript parses and validates cleanly once coordinates/colors are
      replaced with real ones (`valid/spec_example.gui` + `spec_example_validates` unit test).
- [x] Every invalid-input class above produces a line-numbered error and exit 2, with no daemon
      connection attempted (golden corpus + CLI demo above).
- [x] Golden tests pass under `cargo test` (debug and release profiles).
- [x] Grammar documented; deviations from the spec table listed here with reasons (decisions 1–9).

## Open questions

- ~~SCROLL pointer positioning~~ → decided: option (a), `AT` required (decision 1 above).
- **TYPE delivery mechanism** remains a runtime concern for T09: libei text vs extension
  CommitText vs per-keysym. The parser accepts any UTF-8; whether validation should later warn
  about characters the current layout can't produce (Swedish å/ä/ö may need IME or layout switch)
  is T09's call — it would need live keymap state, which validate deliberately doesn't touch.