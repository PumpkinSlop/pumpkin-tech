//! Cauldron fluid ids (no host fluid API).

/// Water.
pub const WATER: &str = "minecraft:water";
/// Lava.
pub const LAVA: &str = "minecraft:lava";
/// One bucket / full cauldron, in millibuckets.
pub const BUCKET_MB: i64 = 1000;
/// One water-cauldron level (⅓ bucket). Inserts/extracts use whole levels only.
pub const WATER_LEVEL_MB: i64 = BUCKET_MB / 3;
/// Small in-pipe tank (4 buckets). The network leader holds this.
pub const PIPE_TANK_MB: i64 = BUCKET_MB * 4;

fn water_mb(level: i32) -> i64 {
    match level.clamp(1, 3) {
        3 => BUCKET_MB,
        n => i64::from(n) * WATER_LEVEL_MB,
    }
}

/// Fluid at a vanilla cauldron, if any.
#[must_use]
pub fn from_cauldron(block_name: &str, level: i32) -> Option<(&'static str, i64)> {
    let name = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    match name {
        "water_cauldron" => Some((WATER, water_mb(level))),
        "lava_cauldron" => Some((LAVA, BUCKET_MB)),
        _ => None,
    }
}

/// Block to place after inserting `mb` of `fluid` into an empty or matching cauldron.
/// `None` if it cannot fit.
#[must_use]
pub fn insert_cauldron(
    block_name: &str,
    level: i32,
    fluid: &str,
    mb: i64,
) -> Option<(&'static str, i32, i64)> {
    if mb <= 0 {
        return None;
    }
    let name = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    let want = if fluid == WATER || fluid == "water" {
        WATER
    } else if fluid == LAVA || fluid == "lava" {
        LAVA
    } else {
        return None;
    };
    match (name, want) {
        ("cauldron", WATER) => {
            if mb >= BUCKET_MB {
                Some(("minecraft:water_cauldron", 3, BUCKET_MB))
            } else {
                let add = (mb / WATER_LEVEL_MB) as i32;
                if add < 1 {
                    None
                } else {
                    let add = add.min(2);
                    Some((
                        "minecraft:water_cauldron",
                        add,
                        i64::from(add) * WATER_LEVEL_MB,
                    ))
                }
            }
        }
        ("cauldron", LAVA) if mb >= BUCKET_MB => Some(("minecraft:lava_cauldron", 0, BUCKET_MB)),
        ("water_cauldron", WATER) if level < 3 => {
            let room = 3 - level;
            let add = (mb / WATER_LEVEL_MB).min(i64::from(room)) as i32;
            if add < 1 {
                None
            } else {
                Some((
                    "minecraft:water_cauldron",
                    level + add,
                    i64::from(add) * WATER_LEVEL_MB,
                ))
            }
        }
        _ => None,
    }
}

/// After extracting `want` mB from a cauldron.
#[must_use]
pub fn extract_cauldron(
    block_name: &str,
    level: i32,
    want: i64,
) -> Option<(&'static str, i32, i64)> {
    let (fluid, have) = from_cauldron(block_name, level)?;
    let _ = fluid;
    let take = want.min(have);
    if take <= 0 {
        return None;
    }
    let name = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    match name {
        "lava_cauldron" if take >= BUCKET_MB => Some(("minecraft:cauldron", 0, BUCKET_MB)),
        "water_cauldron" => {
            let have = water_mb(level);
            if take >= have {
                Some(("minecraft:cauldron", 0, have))
            } else {
                let steps = (take / WATER_LEVEL_MB).min(i64::from(level) - 1);
                if steps < 1 {
                    None
                } else {
                    let steps = steps as i32;
                    Some((
                        "minecraft:water_cauldron",
                        level - steps,
                        i64::from(steps) * WATER_LEVEL_MB,
                    ))
                }
            }
        }
        _ => None,
    }
}

/// mB of a reverse insert that was not taken. An IPC error means nothing was taken.
#[must_use]
pub fn unaccepted(leftover: i64, accepted: &Result<i64, String>) -> i64 {
    let took = accepted
        .as_ref()
        .map_or(0, |a| (*a).clamp(0, leftover.max(0)));
    (leftover - took).max(0)
}

/// Put leftover mB back into a cauldron (levels are whole 1/3 buckets). Returns the
/// block change to apply (if any) and the mB the cauldron could not take.
#[must_use]
pub fn reverse_into_cauldron(
    block_name: &str,
    level: i32,
    fluid: &str,
    leftover: i64,
) -> (Option<(&'static str, i32)>, i64) {
    if leftover <= 0 {
        return (None, 0);
    }
    match insert_cauldron(block_name, level, fluid, leftover) {
        Some((block, lvl, used)) => (Some((block, lvl)), (leftover - used).max(0)),
        None => (None, leftover),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_cauldron_round_trip() {
        let (f, mb) = from_cauldron("minecraft:water_cauldron", 3).unwrap();
        assert_eq!(f, WATER);
        assert_eq!(mb, BUCKET_MB);
        let (block, level, used) = extract_cauldron("water_cauldron", 3, 1000).unwrap();
        assert_eq!(block, "minecraft:cauldron");
        assert_eq!(level, 0);
        assert_eq!(used, BUCKET_MB);
        let (block, level, used) = insert_cauldron("minecraft:cauldron", 0, WATER, 1000).unwrap();
        assert_eq!(block, "minecraft:water_cauldron");
        assert_eq!(level, 3);
        assert_eq!(used, BUCKET_MB);
    }

    #[test]
    fn lava_is_all_or_nothing() {
        assert!(insert_cauldron("cauldron", 0, LAVA, 500).is_none());
        let (b, _, used) = insert_cauldron("cauldron", 0, LAVA, 1000).unwrap();
        assert_eq!(b, "minecraft:lava_cauldron");
        assert_eq!(used, 1000);
    }

    #[test]
    fn insert_does_not_create_fluid() {
        assert!(
            insert_cauldron("cauldron", 0, WATER, 100).is_none(),
            "100 mB is less than one level"
        );
        let (_, level, used) = insert_cauldron("cauldron", 0, WATER, 333).unwrap();
        assert_eq!(level, 1);
        assert_eq!(used, WATER_LEVEL_MB);
        assert!(insert_cauldron("water_cauldron", 2, WATER, 100).is_none());
    }

    #[test]
    fn reverse_into_cauldron_partial_and_full() {
        // empty cauldron takes a whole bucket back
        let (change, rest) = reverse_into_cauldron("minecraft:cauldron", 0, WATER, 1000);
        assert_eq!(change, Some(("minecraft:water_cauldron", 3)));
        assert_eq!(rest, 0);
        // cauldron refilled meanwhile: full, takes nothing
        let (change, rest) = reverse_into_cauldron("minecraft:water_cauldron", 3, WATER, 333);
        assert!(change.is_none());
        assert_eq!(rest, 333);
        // level 2 takes one level of 1000 mB, rest stays with the caller
        let (change, rest) = reverse_into_cauldron("minecraft:water_cauldron", 2, WATER, 1000);
        assert_eq!(change, Some(("minecraft:water_cauldron", 3)));
        assert_eq!(rest, 1000 - WATER_LEVEL_MB);
        // replaced by lava: water does not mix
        let (change, rest) = reverse_into_cauldron("minecraft:lava_cauldron", 0, WATER, 333);
        assert!(change.is_none());
        assert_eq!(rest, 333);
        // lava needs a whole bucket
        let (change, rest) = reverse_into_cauldron("minecraft:cauldron", 0, LAVA, 500);
        assert!(change.is_none());
        assert_eq!(rest, 500);
    }

    #[test]
    fn unaccepted_handles_partial_error_and_overreport() {
        assert_eq!(unaccepted(500, &Ok(500)), 0);
        assert_eq!(unaccepted(500, &Ok(200)), 300);
        assert_eq!(unaccepted(500, &Ok(0)), 500);
        assert_eq!(unaccepted(500, &Err("gone".into())), 500);
        assert_eq!(unaccepted(500, &Ok(9999)), 0);
        assert_eq!(unaccepted(500, &Ok(-5)), 500);
    }
}
