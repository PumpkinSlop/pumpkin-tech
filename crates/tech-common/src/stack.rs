//! Host-free item stack lists (chest contents, pipe transfers).

use serde::{Deserialize, Serialize};

/// One stack: registry key + count. Components / NBT are dropped (no host stack codec).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack {
    /// Namespaced item id (`minecraft:dirt`).
    pub item: String,
    /// Count, 1..=64.
    pub count: u8,
}

impl Stack {
    /// New stack. `count` of 0 is empty (callers should use `None`).
    #[must_use]
    pub fn new(item: impl Into<String>, count: u8) -> Self {
        Self {
            item: normalize(&item.into()),
            count,
        }
    }
}

/// Strip a missing `minecraft:` prefix. Plugin ids keep their namespace.
#[must_use]
pub fn normalize(item: &str) -> String {
    if item.is_empty() || item == "air" || item == "minecraft:air" {
        return String::new();
    }
    if item.contains(':') {
        item.to_string()
    } else {
        format!("minecraft:{item}")
    }
}

/// Default max stack (tools/armour are still 64 here; see PARITY.md).
#[must_use]
pub const fn stack_limit(_item: &str) -> u8 {
    64
}

/// Insert `stack` into `slots` (merge then first empty). Returns leftover count.
pub fn insert(slots: &mut [Option<Stack>], stack: &Stack) -> u8 {
    if stack.item.is_empty() || stack.count == 0 {
        return 0;
    }
    let limit = stack_limit(&stack.item);
    let mut left = stack.count;
    for cell in slots.iter_mut() {
        if let Some(have) = cell
            && have.item == stack.item
            && have.count < limit
        {
            let room = limit - have.count;
            let n = left.min(room);
            have.count += n;
            left -= n;
            if left == 0 {
                return 0;
            }
        }
    }
    for cell in slots.iter_mut() {
        if cell.is_none() {
            let n = left.min(limit);
            *cell = Some(Stack::new(&stack.item, n));
            left -= n;
            if left == 0 {
                return 0;
            }
        }
    }
    left
}

/// Take up to `want` of `item` (or any if `item` is `None`). Returns what was taken.
pub fn extract(slots: &mut [Option<Stack>], item: Option<&str>, want: u8) -> Option<Stack> {
    if want == 0 {
        return None;
    }
    let want_item = item.map(normalize).filter(|s| !s.is_empty());
    let mut got_item = want_item.clone().unwrap_or_default();
    let mut got = 0u8;
    for cell in slots.iter_mut() {
        if got == want {
            break;
        }
        let Some(have) = cell else {
            continue;
        };
        if let Some(ref id) = want_item {
            if have.item != *id {
                continue;
            }
        } else if got == 0 {
            got_item = have.item.clone();
        } else if have.item != got_item {
            continue;
        }
        let n = (want - got).min(have.count);
        have.count -= n;
        got += n;
        if have.count == 0 {
            *cell = None;
        }
    }
    (got > 0).then(|| Stack::new(got_item, got))
}

/// First occupied slot's item id.
#[must_use]
pub fn first_item(slots: &[Option<Stack>]) -> Option<&str> {
    slots
        .iter()
        .find_map(|s| s.as_ref().map(|s| s.item.as_str()))
}

/// How many of `item` fit (merge + empty).
#[must_use]
pub fn room_for(slots: &[Option<Stack>], item: &str, count: u8) -> u8 {
    let item = normalize(item);
    let limit = stack_limit(&item);
    let mut room = 0u8;
    for cell in slots {
        match cell {
            Some(have) if have.item == item => room = room.saturating_add(limit - have.count),
            None => room = room.saturating_add(limit),
            _ => {}
        }
        if room >= count {
            return count;
        }
    }
    room.min(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_merges_then_fills() {
        let mut slots = vec![
            Some(Stack::new("minecraft:dirt", 60)),
            None,
            Some(Stack::new("minecraft:stone", 8)),
        ];
        assert_eq!(insert(&mut slots, &Stack::new("dirt", 10)), 0);
        assert_eq!(slots[0].as_ref().unwrap().count, 64);
        assert_eq!(slots[1].as_ref().unwrap().count, 6);
        let took = extract(&mut slots, Some("minecraft:dirt"), 70).unwrap();
        assert_eq!(took.count, 70);
        assert!(slots[0].is_none());
        assert!(slots[1].is_none());
    }

    #[test]
    fn extract_any_takes_first_kind_only() {
        let mut slots = vec![
            Some(Stack::new("minecraft:dirt", 4)),
            Some(Stack::new("minecraft:stone", 8)),
        ];
        let took = extract(&mut slots, None, 16).unwrap();
        assert_eq!(took.item, "minecraft:dirt");
        assert_eq!(took.count, 4);
        assert_eq!(slots[1].as_ref().unwrap().item, "minecraft:stone");
    }
}
