# guisesh tasks

Task breakdown of the [guisesh specification](../README.md#specification): a private,
GNOME-focused derivative of waytool that lets AI agents drive GUIs through plain-text
manuscripts. Each file is one work package sized for a single focused session.

## Conventions

- **Status** lives in each file's metadata table: `not started` → `in progress` → `blocked` /
  `done`. Update it when you start and finish; leave a short note in the file when something
  deviates from the plan.
- Checkboxes are the unit of work. A task file is done when every required checkbox and every
  acceptance criterion is checked, or the deviation is documented.
- File references (`src/daemon.rs`, `gnome-extension/extension.js`) were verified against the
  checkout at commit `25d2161`. Re-verify before trusting them after big changes.
- Spec section numbers (§) refer to the [Specification](../README.md#specification)
  section of `README.md`.

## Dependency graph

```text
T01 audit ──► T02 scaffold ──► T03 CLI/output contract
                     │
        ┌────────────┼──────────────┐
        ▼            ▼              ▼
  T04 targeting   T05 session    T08 parser   ← independent of GNOME work,
        │       ┌───┴────┐       (do anytime)   good parallel track
        │       ▼        ▼           │
        │    T06 HUD   T07 estop     │
        │       └───┬────┘           │
        ├───────────┼────────────────┤
        ▼           ▼                ▼
             T09 playback engine ◄───┘
                   │
                   ▼
            T10 pixel assertions      ← milestone 1 complete after T12
                   │
                   ▼
             T11 recording            ← milestone 2
                   │
                   ▼
             T12 hardening + acceptance tests
```

## Milestones

| Milestone | Tasks | Spec reference |
|---|---|---|
| 1. Safe live playback on GNOME 50 | T01–T10, then T12's first acceptance list | §11 steps 1–4, §12 first list |
| 2. Human recording | T11, then T12's second acceptance list | §11 step 5, §12 second paragraph |

## Standing safety rules (from spec §2 — apply to every task)

- No input injection into the developer's desktop without explicit authorization per run.
- Build and verify against mocks/dry runs and a disposable test GUI before any live use.
- Never mark a GNOME integration feature "working" because it compiles; runtime verification
  on the real machine is part of done.
- Keep upstream waytool commands and backends usable throughout development.