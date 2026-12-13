//! Host event-dispatch quirks (PumpkinSlop/Pumpkin).
//!
//! `pumpkin-core` `EventPriority` (Ord by discriminant):
//! `Highest` (0) → `High` → `Normal` → `Low` → `Lowest` (4).
//! Docs: "Events with lower priority values are executed first, allowing higher
//! priority events to override their changes." So **Highest runs first**,
//! **Lowest runs last**. Teams / modkit-protect cancel `BlockBreakEvent` at
//! `High`. Break handlers that drop contents must register at `Lowest` so they
//! see `cancelled`.

/// Rank of `EventPriority::Highest` — runs first.
pub const PRIORITY_HIGHEST: u8 = 0;
/// Rank of `EventPriority::High` — protection plugins cancel here.
pub const PRIORITY_HIGH: u8 = 1;
/// Rank of `EventPriority::Lowest` — runs last. Break drops use this.
pub const PRIORITY_LOWEST: u8 = 4;

/// Whether a `BlockBreakEvent` actually removes the block.
///
/// The fork fires the event **before** its cancel check (`world/mod.rs` ~6795)
/// and returns early if cancelled. Dropping contents on a cancelled break
/// duplicates them: the block stays and reloads the same NBT.
#[must_use]
pub fn break_committed(cancelled: bool) -> bool {
    !cancelled
}

/// Take `stored` only when the break is committed. Cancelled → `None` (keep).
#[must_use]
pub fn take_on_break<T>(cancelled: bool, stored: T) -> Option<T> {
    if break_committed(cancelled) {
        Some(stored)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stack::Stack;

    #[test]
    fn cancelled_break_keeps_contents() {
        let slots = vec![Some(Stack::new("minecraft:dirt", 8))];
        assert!(
            take_on_break(true, slots.clone()).is_none(),
            "cancelled must not drop"
        );
        let taken = take_on_break(false, slots).expect("committed drops");
        assert_eq!(taken[0].as_ref().unwrap().count, 8);
    }

    #[test]
    fn lowest_runs_after_protect_high() {
        const {
            assert!(PRIORITY_HIGHEST < PRIORITY_HIGH);
            assert!(PRIORITY_HIGH < PRIORITY_LOWEST);
        }
    }
}
