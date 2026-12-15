//! The run journal (spec §10 record layout, §7 privacy; task T03).
//!
//! Will write `journal.jsonl` next to a run's screenshots: one record
//! per executed action with action index, manuscript line, operation,
//! target ID, timestamp, geometry revision, outcome, duration and
//! screenshot reference; assertions carry their measured values.
//! Sensitive typed text is redacted by default — secret-bearing source
//! text never lands in persistent logs unbidden (§7).
//!
//! Skeleton — filled in by T03 (writer + exit-code contract) and consumed
//! by T09 (playback records as it executes).
