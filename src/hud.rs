//! On-screen HUD bridge, daemon side (spec §8 and the §7 heartbeat
//! requirement; task T06).
//!
//! Will show run state (playing / paused / stopped, current action,
//! elapsed) outside the Shell process — parsing and drawing logic stays
//! out of gnome-shell (§13 non-goals) — and will beat a heartbeat that
//! the HUD mirrors. Per spec §8 a dead or unreachable HUD is treated as
//! a safety failure, not a cosmetic one: playback stops rather than
//! continue unseen. Emergency stop interplay lives in T07.
//!
//! Skeleton — filled in by T06.
