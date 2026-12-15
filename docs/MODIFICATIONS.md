# guisesh — modifications to waytool

## 1. Objective

Create a private, GNOME-focused derivative of [waytool](https://github.com/mx-shift/waytool) called **guisesh**. Its purpose is to let local AI coding agents operate GUI applications through readable, editable, replayable plain-text manuscripts, observe the results through screenshots, and verify visual state through pixel assertions. Human recording is also a desired feature.

This is a personal tool, not a general-purpose Linux automation framework or a product intended for distribution. Prefer small changes to existing working code over architectural rewrites. Retain the upstream license and attribution.

### Target environment

- Ubuntu 26.04, GNOME Shell 50, native Wayland: the primary and only required target for this implementation.
- Real interactive desktop session on the user's workstation.
- XWayland applications should work where the existing GNOME backend permits; native X11 session support is not a requirement for this version.
- No requirement to support KDE, Sway, other compositors, Windows or macOS.
- No nested/headless compositor work in the initial scope.

## 2. Instructions to the coding agent

Before modifying code, inspect the actual checked-out waytool revision. Identify its CLI, daemon, session lifecycle, portal/libei integration, capture pipeline, GNOME extension, window selectors, coordinate conversion and existing tests. Do not assume that features or command names described in this document already exist upstream.

Produce a short implementation plan mapping each requirement to existing code and identifying what needs to change. Reuse working primitives; do not replace the input or capture backend merely for stylistic reasons. Preserve existing tests and add tests for the new behavior. Keep the existing backend usable throughout development. Implement in small, testable stages, and report actual test results, including limitations. Do not declare a GNOME integration feature working merely because it compiles.

Safety gates must be implemented and verified before enabling unattended live input. Use dry runs, mocks and a disposable GUI test application before operating important desktop applications. Do not inject input into the developer's desktop without explicit authorization.

## 3. Scope and priorities

| Requirement | Priority |
|---|---|
| GNOME 50 / Ubuntu 26.04 Wayland | Required |
| Enumerate and select a particular window instance | Required |
| Window-relative input coordinates | Required |
| Plain-text manuscripts and playback | Required |
| Keyboard combinations, typing, clicks, drag, scroll | Required |
| Automatic screenshots between actions | Required |
| Pixel-color assertions | Required |
| Persistent visible warning and bottom-right HUD | Required |
| Live indication of every injected input | Required |
| Emergency stop, independent of playback queue | Required |
| One active session per machine; no takeover/reconnect | Required |
| Record human interactions into manuscripts | Wanted; implement after safe playback |
| Individual-window capture | Wanted |
| Step-by-step playback | Wanted |
| Syntax validation without injection | Required for safe playback; standalone command wanted |
| Nested/headless testing | Deferred |
| Cross-desktop portability | Out of scope |

## 4. Window targeting

A window is a particular instance, not merely an application name. Two windows belonging to the same application must be distinguishable.

- Reuse waytool's GNOME Shell extension and window discovery. Expose a machine-readable list of windows with unique session-local identifiers, app IDs, titles, geometry, focus and workspace where available.
- Support selection by exact window ID and by a convenient app ID/title selector. A selector matching multiple windows must fail with candidate details rather than choose arbitrarily.
- Bind the selected instance for the session. Do not silently switch to another instance when the original window closes, changes title or disappears. IDs must not be assumed stable across restarts.
- Resolve window-relative coordinates using current geometry. Define the origin as the top-left of the window frame initially, document it, and keep screenshot and input transforms consistent. Distinguish desktop logical coordinates from captured image pixels; account for scale, monitor origin, clipping and rotation using actual backend metadata.
- Focus the target when explicitly requested or during documented session setup. Before each input operation, verify that the expected target can receive it. Check focus for keyboard input and visible/hit-testable target area for pointer input where possible. If the target is minimized, closed, obstructed, on an unexpected workspace, or cannot be verified, abort safely rather than click unrelated content.
- Revalidate geometry immediately before input. Reject stale screenshot-derived coordinates when geometry changes unexpectedly. A shared desktop is inherently subject to races; document any remaining gap rather than claim atomic targeting.
- Investigate transient dialogs, popups and menus. Initially, fail on unexpected focus changes; any supported target transitions must be explicit or narrowly scoped and verified. Do not broadly authorize every window of an application.

Window move and resize are useful for repeatable tests, but implement only where the existing extension can do so reliably.

## 5. Manuscript language

The manuscript is the primary user-facing feature. Take inspiration from AutoHotkey's readable line-oriented commands, not its full programming language. It should be easy to inspect in a text editor, generate with an LLM, and review before execution.

### Design rules

- UTF-8 plain text; one action or directive per line.
- Blank lines and full-line `#` comments supported. Do not mistake a pixel color such as `#FF0000` for a comment.
- Case-insensitive command keywords; preserve text and selector values.
- Double-quoted strings with documented escaping (including quotes, backslashes and newline escapes).
- Explicit units for durations (`ms`, `s`); integer window-relative logical coordinates in the initial version.
- Validate the complete manuscript before injecting any input. Report errors with line numbers, source text and meaningful explanations.
- No arbitrary shell execution, embedded programming language, loops, macros or variables in the initial version.
- Stop at the first failed action, failed assertion, timeout or safety violation.
- Bound action counts, delays, text size, rates and total runtime. All waiting and multi-event operations must be interruptible.

### Proposed syntax (not upstream waytool syntax)

```text
# Example: navigate a file manager
TARGET app="org.gnome.Nautilus"
FOCUS
KEY Ctrl+L
TYPE "/home/fat64/github"
KEY Return
WAIT 500ms
SCREENSHOT "repositories.png"
CLICK 240 180
DOUBLECLICK 380 210
WAIT 200ms
ASSERT_PIXEL 100 200 #FFFFFF TOLERANCE 5
SCREENSHOT "result.png"
```

This is an illustrative manuscript, not a runnable regression test: its coordinates and expected color must be obtained from the actual application.

### Initial instructions

| Instruction | Example / semantics |
|---|---|
| TARGET | `TARGET id="42"` or `TARGET app="org.gnome.Nautilus"` — bind one window before input |
| FOCUS | Focus and verify the bound window |
| MOVE | `MOVE 100 200` — optional window position in desktop logical coordinates |
| RESIZE | `RESIZE 1280 720` — optional window frame size |
| CLICK | `CLICK 200 300` — left click in window coordinates |
| RIGHTCLICK | `RIGHTCLICK 200 300` |
| DOUBLECLICK | `DOUBLECLICK 200 300` |
| DRAG | `DRAG 100 200 TO 400 500` — interruptible left-button drag |
| SCROLL | `SCROLL DOWN 3` — documented discrete scroll units; support up/down/left/right |
| KEY | `KEY Ctrl+Shift+S` — keyboard combination |
| KEYDOWN | `KEYDOWN Shift` — explicitly hold a key |
| KEYUP | `KEYUP Shift` — release a held key |
| TYPE | `TYPE "Hello world"` — desired text, not raw keycodes |
| WAIT | `WAIT 500ms` — interruptible delay |
| SCREENSHOT | `SCREENSHOT "result.png"` — save a fresh image within the run output directory |
| ASSERT_PIXEL | `ASSERT_PIXEL 100 200 #FF0000 TOLERANCE 5` |
| WAIT_PIXEL | `WAIT_PIXEL 100 200 #FF0000 TIMEOUT 5s` — poll fresh frames until match or timeout |

Syntax is a proposed starting contract; adapt where necessary after inspecting the codebase, but keep the one-line-per-action design. Document any changes. For `SCROLL`, define pointer positioning explicitly (e.g. use the last verified pointer position or add an `AT x y` option); never scroll an unrelated window. Treat `TYPE` and `KEY` separately: Swedish keyboard layout and Unicode must be considered. If arbitrary text requires clipboard paste, make that behavior explicit and document clipboard side effects and unsupported applications. Never silently substitute incorrect characters.

## 6. Capture and assertions

Reuse waytool's existing screenshot/stream infrastructure. Prefer a persistent capture stream if upstream already supports it. Do not launch an external screenshot application after every action unnecessarily.

- Acquire a baseline screenshot before the first input and automatically save a sufficiently fresh screenshot after each completed logical input action (including drag, typing and key combinations). Treat explicit `SCREENSHOT` as an additional named snapshot.
- A submitted input event is not proof the application processed or rendered it. Implement configurable post-action settling and condition-based waiting. Never claim that a timestamp alone proves application response.
- Store screenshots with sequential action numbers and associate them with the run journal. Handle capture failure by terminating live playback.
- Prefer target-window capture or a verified crop of monitor capture; identify which was used. A crop is not an unobstructed capture of a hidden window. Keep raw capture available as appropriate.
- Map window-relative logical positions to image pixels using the actual capture geometry. Out-of-bounds, unavailable or obscured sample points must fail explicitly.
- Pixel assertions use RGB values in a documented normalized color space (prefer sRGB); default to exact equality, with optional per-channel absolute tolerance of 0–255. `WAIT_PIXEL` uses the same comparison and a bounded timeout. Report actual color, expected color, coordinates and frame reference on failure.
- The HUD may appear in monitor capture. Preserve the raw image; mask or exclude HUD regions for assertions/stability checks when appropriate. Do not hide the warning to take screenshots or claim that masked pixels were verified.
- Keep screenshots and journals local. Provide clear output paths and retention controls; these artifacts may contain sensitive screen content.

## 7. Session ownership and safety

These are core requirements, not optional polish. Inspect existing waytool daemon access, authorization and reconnect behavior. Modify the actual injection authority, not just the CLI wrapper, so alternative daemon commands cannot bypass guisesh's rules during an active session.

### Lifecycle

`IDLE -> ARMING -> RUNNING -> STOPPING -> IDLE`

- Exactly one active guisesh session per machine, including playback and recording. A second start request fails without affecting the active run. A per-user lock alone does not satisfy this requirement; design a machine-wide arbitration mechanism suitable for the local installation and document its permissions and limitations. Do not broaden privileges unnecessarily.
- Require fresh, explicit local authorization to start a live run. Reuse upstream portal consent where applicable. Do not persist or restore authorization for unattended reconnects.
- Bind session ownership to a live authenticated local connection or equivalent non-transferable run-owner mechanism. A short-lived CLI process must not leave an unrestricted daemon session behind. Status and emergency stop may be separate commands, but must never grant injection ownership.
- No session takeover, reconnect, automatic reauthorization, resumption after disconnect, or silent fallback to uinput or another backend.
- Before allowing any live input, confirm that target, input authorization, capture, warning/HUD, kill switch and watchdog are operational.
- Terminate on owner disconnect, supervisor failure, capture/input authorization loss, extension disablement or loss of health, screen lock, suspend/resume, or unsafe monitor topology changes. Require a fresh session afterward.
- Track held keys and buttons. On termination, cancel queued input, release held input where supported, revoke/close the emulation session and clean up resources. Keep the warning visible until injection has actually stopped; if the HUD disappears unexpectedly, revoke input immediately.
- Use bounded event batches. Long typing, drags, waits and pixel polling must not block emergency cancellation.
- If physical user interference can be reliably detected, abort by default. Otherwise document the limitation and revalidate target before subsequent actions.
- Treat manuscripts as untrusted input. Restrict output paths to the run directory and disallow arbitrary command execution. Same-user processes may have other desktop privileges; distinguish guisesh's enforced ownership from a general OS security sandbox.

### Emergency stop

Provide all three: a configurable global shortcut (proposed `Super+F12`, check conflicts), a clickable HUD stop control, and `guisesh stop` out of band from the execution queue. Make the backend stop accepting events immediately when cancellation is latched. Already-delivered events cannot be undone. Measure stop latency under normal operation and while typing, dragging and waiting; aim for under 50 ms from delivered stop signal to cessation of new action injection, not a guarantee of absolute real-time behavior. Cleanup releases are allowed and should be logged separately.

## 8. GNOME Shell HUD

Extend waytool's existing GNOME extension rather than patching GNOME Shell or relying on a conventional always-on-top Wayland window.

- A persistent, unmistakable automation warning in the bottom-right of the primary monitor, throughout the active session including waits and capture. Display a distinct recording state during human recording.
- Show session ID, target application/window, current manuscript line and action count, current operation, recent injected input history, and emergency-stop shortcut/control.
- Every logical action and injected key/button/scroll transition must be represented in the live event stream. High-frequency motion may be summarized/coalesced visually, but retain enough information to understand what is being injected. Do not flood or block GNOME Shell.
- Distinguish pending, injected and verified actions. Redact sensitive typed content while visibly indicating typing occurred.
- Position via Shell chrome and actual primary-monitor geometry. Avoid stealing focus or intercepting clicks except on the intentional stop control. Consider the HUD footprint when targeting windows.
- Establish heartbeat/health monitoring between the extension and the injection authority. Failure must stop injection, not just remove the warning.
- Verify fullscreen windows, overview mode, notifications, fractional scaling, monitor changes, lock and extension disable/reload. If warning visibility or safety cannot be assured in a particular state, do not continue automation there.
- Keep the extension small. Parsing, journal writing and image assertions should remain outside the Shell process. Do not patch Mutter. Document the few GNOME-specific APIs used for future upgrades.

## 9. Human recording (second milestone)

Record real human keyboard and pointer interactions into the same manuscript language used for playback. The goal is to demonstrate a workflow once, then let an AI agent edit the manuscript, remove unnecessary delays and add assertions.

- Explicitly select a target window and start/stop recording locally. Recording is exclusive with playback and visibly indicated by the HUD.
- Record only interactions associated with the selected window, not arbitrary desktop-wide background activity. Stop or pause safely when focus leaves scope; do not record the emergency shortcut itself.
- Translate pointer coordinates into the same window-relative coordinate space as playback. Coalesce movement into clicks/drags where reliable, retain meaningful timing, and normalize keyboard shortcuts and scrolls.
- Combine text entry into `TYPE` where it can be reconstructed correctly; otherwise emit faithful key actions or mark unsupported input. Do not guess IME/composed text or silently lose events.
- Do not record passwords or sensitive entry by default. Where reliable detection is unavailable, explicitly warn, provide a pause control and require user review. Keep recordings private and local.
- Write an editable manuscript, optionally with screenshot references or a separate recording journal. Validate generated syntax with the same parser as playback.
- Investigate how GNOME 50 exposes physical input observation. libei injection is not a general input recorder. Prefer a narrow, explicitly enabled Shell-side observation mechanism if feasible; do not add unrestricted `/dev/input` access or global keylogging as a shortcut. Prototype and report limitations before implementing a broader capture mechanism.

## 10. CLI and output

Proposed commands, subject to reconciliation with waytool's current CLI:

| Command | Purpose |
|---|---|
| `guisesh windows` | Enumerate windows and unique IDs; support JSON |
| `guisesh validate test.gui` | Parse and validate without input |
| `guisesh play test.gui` | Authorize and execute one manuscript |
| `guisesh play test.gui --step` | Optional owner-controlled step mode |
| `guisesh record demo.gui` | Record a human demonstration |
| `guisesh inspect` | Read-only target/capture inspection within authorization |
| `guisesh status` | Report session state without granting ownership |
| `guisesh stop` | Out-of-band emergency stop |

Use concise human-readable output plus a documented machine-readable mode. Return distinct nonzero exit statuses for invalid syntax, ambiguous/missing target, session busy, authorization/safety failure, assertion failure and cancellation. Do not emit success for input merely queued when execution failed.

Suggested run output layout:

```text
runs/<run-id>/
  manuscript.gui
  journal.jsonl
  summary.json
  frames/
    000000-baseline.png
    000001.png
    000002.png
```

Each journal record should include action index, manuscript line, operation, target ID, timestamp, geometry revision, outcome, duration and screenshot reference where applicable. Assertions include measured values. Redact sensitive text; do not copy secret-bearing source text into persistent logs by default. The manuscript copy shown above is optional and must respect the same privacy policy.

## 11. Implementation sequence

1. **Audit and baseline:** identify upstream revision and existing capabilities; build and run existing tests; verify GNOME 50 compatibility on the actual machine with user authorization. List gaps and exact files to modify.
2. **Targeting and safety:** stable instance selection, coordinate validation, exclusive lifecycle, fail-closed authorization, HUD and independent emergency stop. Test using mocks before live injection.
3. **Manuscript playback:** parser, validation, action dispatch, capture and JSONL journal. Reuse backend commands/functions rather than duplicate injection implementations.
4. **Visual assertions:** coordinate mapping, pixel comparison, wait conditions and failure reporting.
5. **Recording:** prototype physical input observation and then implement manuscript generation. Add optional step mode and individual-window capture improvements as needed.
6. **Hardening:** GNOME integration tests, failure injection, privacy review and concise user documentation.

## 12. Acceptance tests

Required before considering the first live-playback milestone complete:

- On Ubuntu 26.04 / GNOME 50 Wayland, enumerate two windows of the same application and target exactly one by ID. Ambiguous selectors fail.
- Close the target or shift focus to an unrelated application during playback: the run stops without sending the next action to the wrong window. Test window movement and fractional scaling as well.
- Execute a small manuscript containing typing (including Swedish characters), shortcuts, clicks, double-click, right-click, drag, scroll and waits in a disposable test GUI. Capture a baseline and fresh post-action images.
- Verify correct and incorrect pixel assertions against a known-color test surface, including tolerance and timeout behavior. A failure prevents subsequent input.
- Invalid manuscript syntax, out-of-bounds coordinates and unsafe output paths fail without input.
- HUD remains visible, shows target and activity, and does not steal focus. Test supported fullscreen/overview states or verify playback refuses them.
- Attempt a second session and ownership takeover; both fail. Kill the owner, disable the extension, revoke authorization or disconnect capture; verify no further action injection and no automatic restart.
- Trigger emergency stop via shortcut, HUD and CLI during waits and active operations. Verify queue cancellation, release of held input and measured stop latency.
- Verify private output, sensible redaction, useful line-numbered errors and machine-readable results.

Recording milestone acceptance: record a simple human workflow, inspect the generated manuscript, validate and replay it against the same target configuration. Verify coordinate consistency, reasonable timing, visible recording indication, exclusive ownership, pause/stop behavior and handling of focus loss. Report unsupported input forms explicitly.

## 13. Non-goals and decisions still open

- Do not build a universal backend abstraction, new compositor, MCP server, general scripting language, or graphical editor for this initial version.
- Do not introduce ydotool or privileged kernel input access unless a later, explicitly approved requirement justifies it.
- Prefer the existing Rust/GJS architecture where practical; do not migrate languages for this project.
- Final manuscript command spellings, file extension, HUD layout, machine-wide locking implementation and recording observation mechanism are design proposals, not verified upstream capabilities. Resolve them after the code audit; explain deviations.
- Actual GNOME 50 behavior, window capture, input routing, capture freshness, recording feasibility and emergency-stop guarantees require runtime verification. Do not claim completion based only on documentation or compilation.
