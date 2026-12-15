//! Manuscript playback engine (spec §6 execution side, §10 `play` and
//! output layout, §7 bounded batches and cleanup hooks; task T09).
//!
//! Will dispatch validated [`crate::manuscript`] actions to the existing
//! backend commands/functions — reusing upstream's injection and capture
//! implementations rather than duplicating them (§13) — enforcing at
//! runtime what the parser checks statically (held-key balance as a
//! backstop, frame bounds for window-relative coordinates), writing
//! journal records ([`crate::journal`]) and screenshots as it goes, and
//! honoring the session ownership rules of [`crate::session`]. Batches
//! are bounded and every exit path runs its cleanup hooks (§7).
//!
//! Skeleton — filled in by T09 on top of T04/T05.
