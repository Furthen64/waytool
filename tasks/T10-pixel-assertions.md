# T10 · Pixel assertions: coordinate mapping, comparison, WAIT_PIXEL

| | |
|---|---|
| **Spec** | §6 (capture and assertions — comparison side) |
| **Priority** | Required |
| **Milestone** | 1 (completes milestone 1 together with T12's first list) |
| **Depends on** | T08 (ASSERT_PIXEL/WAIT_PIXEL parsing), T09 (frame supply, dispatch loop, journal hooks) |
| **Status** | not started |

## Why

Assertions are how an agent verifies visual state instead of guessing from timestamps. They must
be exact about *which pixels* they sample (real capture geometry, scale, clipping) and honest
about failure (actual vs expected color, coordinates, frame reference).

## Current state

- Frames are RGBA8 buffers (`CapturedFrame { width, height, rgba }`, `src/capture.rs`); the CLI
  already converts them to images (`frame_to_image`, used in `protocol.rs` tests) via the `image`
  crate. sRGB is what the compositor delivers; document that as the normalized space (§6 prefers
  sRGB — confirm no gamma conversion happens anywhere in the pipeline).
- T04 provides window-relative logical → stream-pixel mapping; T09 supplies fresh frames per
  action and records which stream/geometry each frame came from.

## Tasks

### Sampling correctness

- [ ] Assertion coordinate resolution: manuscript gives window-relative logical coords (T04 space);
      resolve against the **specific frame being asserted** using that frame's stream rect +
      monitor scale + window geometry at capture time. Out-of-bounds / point outside the captured
      region / frame from a different monitor than the target ⇒ explicit failure naming the reason
      (§6: out-of-bounds, unavailable or obscured samples must fail explicitly — never clamp,
      never wrap).
- [ ] Obscured-target honesty: a crop of a monitor capture is not an unobstructed view of a hidden
      window (§6). Record per-frame whether it was full-monitor or window-cropped (if cropping is
      implemented — decide: initial version may assert on raw monitor captures only, with the
      window's rect noted in the journal; individual-window capture is a "wanted" item, see
      T12/future). Document which mode every assertion ran in.
- [ ] HUD masking policy (§6): the HUD occupies a known bottom-right rect (T06 documents it). For
      assertions, either (a) require manuscripts to avoid sampling the HUD rect and reject
      overlaps at validation when geometry is known, or (b) mask HUD pixels and report
      "N pixels excluded". Pick one, implement, document. Never hide the warning to take clean
      screenshots, and never claim masked pixels were verified.

### Comparison

- [ ] `assert_pixel(frame, x, y, expected_rgb, tolerance) -> Result<Observed>`: exact equality by
      default; optional per-channel absolute tolerance 0–255 (`TOLERANCE n` applies per channel —
      confirm semantics in T08's grammar doc). Compare in sRGB 8-bit space as delivered.
- [ ] Failure record: actual color, expected color, per-channel deltas, coordinates (both
      manuscript-space and pixel-space), frame filename + stream/geometry reference → journal +
      human error message + exit 6 via T09's stop-on-failure rule.
- [ ] `WAIT_PIXEL`: poll fresh frames (re-capture each tick, bounded interval e.g. 250 ms) until
      match or TIMEOUT (§5/§6); every poll consults the cancellation latch (T05/T07); timeout is a
      failure with the last observed color reported. Bound total polls so it can't run forever.

### Tests

- [ ] Unit tests on synthetic RGBA buffers: exact match, off-by-one per channel, tolerance edges
      (0 and 255), out-of-bounds rejection, scale≠1 mapping (reuse T04 transform fixtures),
      WAIT_PIXEL match-after-N-polls and timeout paths with a fake clock/fake capture source.
- [ ] Live (authorized): against the disposable test app from T09 with known-color regions —
      correct assertion passes; wrong color fails with a useful report and **prevents subsequent
      input** (§12); WAIT_PIXEL succeeds when the app changes color after a delay and times out
      when it doesn't.

## Acceptance criteria

- [ ] §12 bullet verified live: "correct and incorrect pixel assertions against a known-color test
      surface, including tolerance and timeout behavior. A failure prevents subsequent input."
- [ ] Failure reports contain actual vs expected, coordinates in both spaces, frame reference.
- [ ] HUD policy implemented and documented; masked pixels never counted as verified.
- [ ] All unit tests green under `cargo test`.