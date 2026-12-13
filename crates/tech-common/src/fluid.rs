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
}
