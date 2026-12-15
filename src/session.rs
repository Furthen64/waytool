//! Run session: lifecycle, ownership and target binding (spec §4 and §7;
//! tasks T04/T05).
//!
//! Will hold what a guisesh run owns beyond upstream's daemon session:
//! the manuscript's bound window instance (`{window_id, app_id at bind
//! time}`, re-resolved per action so a closed window fails loudly instead
//! of silently retargeting), run authorization state (§2: nothing is
//! injected without explicit per-run consent), and the machine-wide
//! arbitration that keeps two runs from fighting over the pointer.
//!
//! Skeleton — filled in by T04 (target binding) and T05 (ownership).
