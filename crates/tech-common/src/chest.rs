//! Iron Chests tiers, slot counts, upgrade graph, GUI paging.

use serde::{Deserialize, Serialize};

use crate::stack::{Stack, insert};

/// Vanilla chest the upgrades start from (not a plugin block).
pub const WOOD: &str = "minecraft:chest";

/// Plugin namespace.
pub const NAMESPACE: &str = "ironchests";

/// NBT string field for chest JSON.
pub const NBT_FIELD: &str = "ChestData";

/// Visible GUI rows Pumpkin `Generic9xN` can show (max 6 → 54 slots).
pub const GUI_ROWS_MAX: u8 = 6;
/// Slots shown per page on chests larger than 54.
pub const PAGE_SLOTS: usize = 53;
/// Control slot on a Generic9x6 page (last cell).
pub const PAGE_CONTROL_SLOT: usize = 53;

/// Chest tier. Registration order is this enum order (append-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tier {
    /// 45 slots (5×9).
    Copper,
    /// 54 slots (6×9).
    Iron,
    /// 81 slots (9×9); paged on Generic9x6.
    Gold,
    /// 108 slots (12×9); paged.
    Diamond,
    /// 108 slots, glass-like.
    Crystal,
    /// 108 slots, blast-resistant.
    Obsidian,
}

impl Tier {
    /// All tiers in **block registration order**. Do not reorder.
    pub const ALL: [Self; 6] = [
        Self::Copper,
        Self::Iron,
        Self::Gold,
        Self::Diamond,
        Self::Crystal,
        Self::Obsidian,
    ];

    /// Path after `ironchests:`.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Copper => "copper_chest",
            Self::Iron => "iron_chest",
            Self::Gold => "gold_chest",
            Self::Diamond => "diamond_chest",
            Self::Crystal => "crystal_chest",
            Self::Obsidian => "obsidian_chest",
        }
    }

    /// Namespaced block / block-item id.
    #[must_use]
    pub const fn block_id(self) -> &'static str {
        match self {
            Self::Copper => "ironchests:copper_chest",
            Self::Iron => "ironchests:iron_chest",
            Self::Gold => "ironchests:gold_chest",
            Self::Diamond => "ironchests:diamond_chest",
            Self::Crystal => "ironchests:crystal_chest",
            Self::Obsidian => "ironchests:obsidian_chest",
        }
    }

    /// Inventory size.
    #[must_use]
    pub const fn slots(self) -> usize {
        match self {
            Self::Copper => 45,
            Self::Iron => 54,
            Self::Gold => 81,
            Self::Diamond | Self::Crystal | Self::Obsidian => 108,
        }
    }

    /// Generic9xN row count for chests that fit on one screen.
    #[must_use]
    pub const fn gui_rows(self) -> u8 {
        let rows = (self.slots().div_ceil(9)) as u8;
        if rows > GUI_ROWS_MAX {
            GUI_ROWS_MAX
        } else if rows < 1 {
            1
        } else {
            rows
        }
    }

    /// True when the GUI must page (host Generic9x6 is 54 slots).
    #[must_use]
    pub const fn paged(self) -> bool {
        self.slots() > 54
    }

    /// Number of item pages (paged chests).
    #[must_use]
    pub fn page_count(self) -> usize {
        if self.paged() {
            self.slots().div_ceil(PAGE_SLOTS)
        } else {
            1
        }
    }

    /// Display name.
    #[must_use]
    pub const fn display(self) -> &'static str {
        match self {
            Self::Copper => "Copper Chest",
            Self::Iron => "Iron Chest",
            Self::Gold => "Gold Chest",
            Self::Diamond => "Diamond Chest",
            Self::Crystal => "Crystal Chest",
            Self::Obsidian => "Obsidian Chest",
        }
    }

    /// RGB fill for generated 16×16 textures.
    #[must_use]
    pub const fn color(self) -> [u8; 3] {
        match self {
            Self::Copper => [0xC4, 0x7A, 0x3A],
            Self::Iron => [0xA8, 0xB0, 0xB8],
            Self::Gold => [0xE8, 0xC4, 0x3A],
            Self::Diamond => [0x4A, 0xE0, 0xE8],
            Self::Crystal => [0xC8, 0xF0, 0xF8],
            Self::Obsidian => [0x2A, 0x1A, 0x3A],
        }
    }

    /// Hardness / blast resistance.
    #[must_use]
    pub const fn strength(self) -> (f32, f32) {
        match self {
            Self::Obsidian => (50.0, 1200.0),
            Self::Crystal => (3.0, 3.0),
            _ => (3.0, 6.0),
        }
    }

    /// Block sound type.
    #[must_use]
    pub const fn sound(self) -> &'static str {
        match self {
            Self::Crystal => "glass",
            Self::Obsidian => "stone",
            _ => "metal",
        }
    }

    /// Parse a block id or path.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        let path = id.strip_prefix("ironchests:").unwrap_or(id);
        Self::ALL.iter().copied().find(|t| t.path() == path)
    }
}

/// Upgrade item. Registration order is this array order (after block items).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Upgrade {
    /// Path after `ironchests:`.
    pub path: &'static str,
    /// Namespaced item id.
    pub id: &'static str,
    /// Chest (or vanilla wood) this upgrades.
    pub from: UpgradeFrom,
    /// Resulting plugin tier.
    pub to: Tier,
    /// Display name.
    pub display: &'static str,
    /// RGB.
    pub color: [u8; 3],
}

/// What an upgrade can be used on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpgradeFrom {
    /// Vanilla `minecraft:chest` / `minecraft:trapped_chest`.
    Wood,
    /// A plugin chest tier.
    Tier(Tier),
}

impl UpgradeFrom {
    /// True if `block_id` is a valid target.
    #[must_use]
    pub fn matches(self, block_id: &str) -> bool {
        match self {
            Self::Wood => matches!(
                block_id,
                "minecraft:chest" | "minecraft:trapped_chest" | "chest" | "trapped_chest"
            ),
            Self::Tier(t) => t.block_id() == block_id || t.path() == block_id,
        }
    }
}

/// Upgrades in **item registration order**. Do not reorder.
pub const UPGRADES: [Upgrade; 8] = [
    Upgrade {
        path: "wood_copper_upgrade",
        id: "ironchests:wood_copper_upgrade",
        from: UpgradeFrom::Wood,
        to: Tier::Copper,
        display: "Wood to Copper Chest Upgrade",
        color: [0xC4, 0x7A, 0x3A],
    },
    Upgrade {
        path: "wood_iron_upgrade",
        id: "ironchests:wood_iron_upgrade",
        from: UpgradeFrom::Wood,
        to: Tier::Iron,
        display: "Wood to Iron Chest Upgrade",
        color: [0xA8, 0xB0, 0xB8],
    },
    Upgrade {
        path: "copper_iron_upgrade",
        id: "ironchests:copper_iron_upgrade",
        from: UpgradeFrom::Tier(Tier::Copper),
        to: Tier::Iron,
        display: "Copper to Iron Chest Upgrade",
        color: [0x90, 0x98, 0xA0],
    },
    Upgrade {
        path: "iron_gold_upgrade",
        id: "ironchests:iron_gold_upgrade",
        from: UpgradeFrom::Tier(Tier::Iron),
        to: Tier::Gold,
        display: "Iron to Gold Chest Upgrade",
        color: [0xE8, 0xC4, 0x3A],
    },
    Upgrade {
        path: "gold_diamond_upgrade",
        id: "ironchests:gold_diamond_upgrade",
        from: UpgradeFrom::Tier(Tier::Gold),
        to: Tier::Diamond,
        display: "Gold to Diamond Chest Upgrade",
        color: [0x4A, 0xE0, 0xE8],
    },
    Upgrade {
        path: "diamond_crystal_upgrade",
        id: "ironchests:diamond_crystal_upgrade",
        from: UpgradeFrom::Tier(Tier::Diamond),
        to: Tier::Crystal,
        display: "Diamond to Crystal Chest Upgrade",
        color: [0xC8, 0xF0, 0xF8],
    },
    Upgrade {
        path: "diamond_obsidian_upgrade",
        id: "ironchests:diamond_obsidian_upgrade",
        from: UpgradeFrom::Tier(Tier::Diamond),
        to: Tier::Obsidian,
        display: "Diamond to Obsidian Chest Upgrade",
        color: [0x2A, 0x1A, 0x3A],
    },
    Upgrade {
        path: "copper_gold_upgrade",
        id: "ironchests:copper_gold_upgrade",
        from: UpgradeFrom::Tier(Tier::Copper),
        to: Tier::Gold,
        display: "Copper to Gold Chest Upgrade",
        color: [0xD0, 0xA0, 0x30],
    },
];

/// Look up an upgrade item id.
#[must_use]
pub fn upgrade_by_id(id: &str) -> Option<Upgrade> {
    let id = if id.contains(':') {
        id.to_string()
    } else {
        format!("ironchests:{id}")
    };
    UPGRADES.iter().copied().find(|u| u.id == id)
}

/// Resize inventory on upgrade (append empty slots). Items are kept.
#[must_use]
pub fn resize(slots: Vec<Option<Stack>>, new_len: usize) -> Vec<Option<Stack>> {
    let mut out = slots;
    if out.len() > new_len {
        // Should not happen (we only upgrade). Truncate empties first, then keep prefix.
        while out.len() > new_len && out.last().is_some_and(Option::is_none) {
            out.pop();
        }
        if out.len() > new_len {
            let extra: Vec<_> = out.drain(new_len..).flatten().collect();
            for s in extra {
                let _ = insert(&mut out, &s);
            }
        }
    } else {
        out.resize(new_len, None);
    }
    out
}

/// Saved chest payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// Tier path (`iron_chest`).
    pub tier: String,
    /// Slot list (sparse; missing = empty).
    pub slots: Vec<Option<Stack>>,
}

impl Saved {
    /// Empty chest of `tier`.
    #[must_use]
    pub fn empty(tier: Tier) -> Self {
        Self {
            tier: tier.path().to_string(),
            slots: vec![None; tier.slots()],
        }
    }
}

/// Load persisted slots onto a chest that has not been restored yet.
///
/// `restored == true` (fresh place, or already loaded) keeps `slots`. First sight
/// after a restart (`restored == false`) takes `saved` if present.
#[must_use]
pub fn restore_slots(
    restored: bool,
    fallback: Tier,
    slots: Vec<Option<Stack>>,
    saved: Option<Saved>,
) -> (bool, Tier, Vec<Option<Stack>>) {
    if restored {
        return (true, fallback, slots);
    }
    if let Some(sv) = saved {
        let tier = Tier::parse(&sv.tier).unwrap_or(fallback);
        (true, tier, resize(sv.slots, tier.slots()))
    } else {
        (true, fallback, slots)
    }
}

/// Remaining count after consuming one item. `None` means the stack is gone.
#[must_use]
pub const fn consume_one_count(count: u8) -> Option<u8> {
    if count <= 1 { None } else { Some(count - 1) }
}

/// Where copied vanilla stacks go after a wood→tier upgrade attempt.
///
/// We clear the vanilla chest **before** replacing the block so a successful
/// swap does not also drop the host inventory. If `place_tier` fails, the
/// vanilla block is still there and the copied stacks must be written back.
///
/// Returns `(plugin_slots, vanilla_restore)`.
#[must_use]
pub fn vanilla_upgrade_destination(
    place_ok: bool,
    copied: Vec<Option<Stack>>,
) -> (Vec<Option<Stack>>, Vec<Option<Stack>>) {
    if place_ok {
        (copied, Vec::new())
    } else {
        (Vec::new(), copied)
    }
}

/// Shaped recipe: id, output, count, rows, keys.
pub type Shaped = (
    &'static str,
    &'static str,
    u8,
    &'static [&'static str],
    &'static [(char, &'static str)],
);

/// Survival recipes (8-around-chest / 8-around-previous, Iron Chests-style).
pub const RECIPES: &[Shaped] = &[
    (
        "ironchests:copper_chest",
        "ironchests:copper_chest",
        1,
        &["CCC", "CWC", "CCC"],
        &[('C', "minecraft:copper_ingot"), ('W', WOOD)],
    ),
    (
        "ironchests:iron_chest",
        "ironchests:iron_chest",
        1,
        &["III", "IWI", "III"],
        &[('I', "minecraft:iron_ingot"), ('W', WOOD)],
    ),
    (
        "ironchests:gold_chest",
        "ironchests:gold_chest",
        1,
        &["GGG", "GIG", "GGG"],
        &[
            ('G', "minecraft:gold_ingot"),
            ('I', "ironchests:iron_chest"),
        ],
    ),
    (
        "ironchests:diamond_chest",
        "ironchests:diamond_chest",
        1,
        &["GGG", "GDG", "GGG"],
        &[('G', "minecraft:glass"), ('D', "ironchests:gold_chest")],
    ),
    (
        "ironchests:crystal_chest",
        "ironchests:crystal_chest",
        1,
        &["GGG", "GDG", "GGG"],
        &[
            ('G', "minecraft:glass_pane"),
            ('D', "ironchests:diamond_chest"),
        ],
    ),
    (
        "ironchests:obsidian_chest",
        "ironchests:obsidian_chest",
        1,
        &["OOO", "ODO", "OOO"],
        &[
            ('O', "minecraft:obsidian"),
            ('D', "ironchests:diamond_chest"),
        ],
    ),
    (
        "ironchests:wood_copper_upgrade",
        "ironchests:wood_copper_upgrade",
        1,
        &["CCC", "CPC", "CCC"],
        &[
            ('C', "minecraft:copper_ingot"),
            ('P', "minecraft:oak_planks"),
        ],
    ),
    (
        "ironchests:wood_iron_upgrade",
        "ironchests:wood_iron_upgrade",
        1,
        &["III", "IPI", "III"],
        &[('I', "minecraft:iron_ingot"), ('P', "minecraft:oak_planks")],
    ),
    (
        "ironchests:copper_iron_upgrade",
        "ironchests:copper_iron_upgrade",
        1,
        &["III", "ICI", "III"],
        &[
            ('I', "minecraft:iron_ingot"),
            ('C', "minecraft:copper_ingot"),
        ],
    ),
    (
        "ironchests:iron_gold_upgrade",
        "ironchests:iron_gold_upgrade",
        1,
        &["GGG", "GIG", "GGG"],
        &[('G', "minecraft:gold_ingot"), ('I', "minecraft:iron_ingot")],
    ),
    (
        "ironchests:gold_diamond_upgrade",
        "ironchests:gold_diamond_upgrade",
        1,
        &["GGG", "GDG", "GGG"],
        &[('G', "minecraft:glass"), ('D', "minecraft:gold_ingot")],
    ),
    (
        "ironchests:diamond_crystal_upgrade",
        "ironchests:diamond_crystal_upgrade",
        1,
        &["GGG", "GDG", "GGG"],
        &[('G', "minecraft:glass_pane"), ('D', "minecraft:diamond")],
    ),
    (
        "ironchests:diamond_obsidian_upgrade",
        "ironchests:diamond_obsidian_upgrade",
        1,
        &["OOO", "ODO", "OOO"],
        &[('O', "minecraft:obsidian"), ('D', "minecraft:diamond")],
    ),
    (
        "ironchests:copper_gold_upgrade",
        "ironchests:copper_gold_upgrade",
        1,
        &["GGG", "GCG", "GGG"],
        &[
            ('G', "minecraft:gold_ingot"),
            ('C', "minecraft:copper_ingot"),
        ],
    ),
];

/// Horizontal facing values, **registration order**. Do not reorder.
pub const FACINGS: [&str; 4] = ["north", "south", "east", "west"];

/// Lid blockstate property (appended after `facing`).
pub const OPEN_PROP: &str = "open";

/// Offset of `facing` then `open` (last property changes fastest).
///
/// Host bool packing: `true` is 0, `false` is 1. Default `open=false` is therefore
/// offset `facing*2+1`. Placement must list `open=false` in `default_state`.
#[must_use]
pub const fn state_offset(facing: usize, open: bool) -> u32 {
    let facing = (facing as u32) % 4;
    let open = if open { 0 } else { 1 };
    facing * 2 + open
}

/// Facing index from a chest state offset.
#[must_use]
pub const fn facing_from_offset(offset: u32) -> usize {
    ((offset / 2) % 4) as usize
}

/// Whether `open` is true on a chest state offset. Missing / unknown → closed.
#[must_use]
pub fn open_from_props<'a>(props: impl IntoIterator<Item = &'a (String, String)>) -> bool {
    props
        .into_iter()
        .find(|(k, _)| k == OPEN_PROP)
        .is_some_and(|(_, v)| v == "true")
}

/// Lid should be open while at least one viewer remains.
#[must_use]
pub const fn lid_open(viewer_count: usize) -> bool {
    viewer_count > 0
}

/// Slot range of `page` (0-based) for a paged chest.
#[must_use]
pub fn page_range(tier: Tier, page: usize) -> (usize, usize) {
    if !tier.paged() {
        return (0, tier.slots());
    }
    let start = page.saturating_mul(PAGE_SLOTS);
    let end = (start + PAGE_SLOTS).min(tier.slots());
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_order_is_stable() {
        let paths: Vec<_> = Tier::ALL.iter().map(|t| t.path()).collect();
        assert_eq!(
            paths,
            [
                "copper_chest",
                "iron_chest",
                "gold_chest",
                "diamond_chest",
                "crystal_chest",
                "obsidian_chest"
            ]
        );
        assert_eq!(UPGRADES[0].path, "wood_copper_upgrade");
        assert_eq!(UPGRADES[7].path, "copper_gold_upgrade");
    }

    #[test]
    fn gold_and_diamond_page() {
        assert!(!Tier::Iron.paged());
        assert!(Tier::Gold.paged());
        assert_eq!(Tier::Gold.page_count(), 2);
        assert_eq!(page_range(Tier::Gold, 0), (0, 53));
        assert_eq!(page_range(Tier::Gold, 1), (53, 81));
        assert_eq!(page_range(Tier::Diamond, 2), (106, 108));
    }

    #[test]
    fn resize_keeps_items() {
        let mut slots = vec![Some(Stack::new("minecraft:dirt", 8))];
        slots = resize(slots, 54);
        assert_eq!(slots.len(), 54);
        assert_eq!(slots[0].as_ref().unwrap().count, 8);
    }

    #[test]
    fn recipes_are_well_formed() {
        for (id, _, _, rows, keys) in RECIPES {
            let w = rows[0].len();
            for row in *rows {
                assert_eq!(row.len(), w, "{id}");
                for c in row.chars() {
                    assert!(c == ' ' || keys.iter().any(|(k, _)| *k == c), "{id} {c}");
                }
            }
        }
    }

    #[test]
    fn upgrade_matches_wood_and_tier() {
        let u = upgrade_by_id("wood_iron_upgrade").unwrap();
        assert!(u.from.matches("minecraft:chest"));
        assert!(!u.from.matches("ironchests:iron_chest"));
        let u = upgrade_by_id("ironchests:iron_gold_upgrade").unwrap();
        assert!(u.from.matches("ironchests:iron_chest"));
    }

    #[test]
    fn first_sight_loads_saved_slots() {
        let saved = Saved {
            tier: "iron_chest".into(),
            slots: vec![Some(Stack::new("minecraft:dirt", 8))],
        };
        let empty = vec![None; Tier::Iron.slots()];
        let (restored, tier, slots) =
            restore_slots(false, Tier::Iron, empty.clone(), Some(saved.clone()));
        assert!(restored);
        assert_eq!(tier, Tier::Iron);
        assert_eq!(slots[0].as_ref().unwrap().count, 8);
        let (restored, _, slots) = restore_slots(true, Tier::Iron, empty, Some(saved));
        assert!(restored);
        assert!(
            slots[0].is_none(),
            "already-restored must not overwrite live"
        );
    }

    #[test]
    fn consume_one_count_clears_last_item() {
        assert_eq!(consume_one_count(1), None);
        assert_eq!(consume_one_count(4), Some(3));
    }

    #[test]
    fn open_defaults_closed_and_packs_after_facing() {
        assert_eq!(state_offset(0, false), 1, "north closed");
        assert_eq!(state_offset(0, true), 0, "north open (bool true is first)");
        assert_eq!(state_offset(1, false), 3);
        assert_eq!(facing_from_offset(3), 1);
        assert!(!lid_open(0));
        assert!(lid_open(1));
        let closed = vec![("facing".into(), "north".into())];
        assert!(
            !open_from_props(&closed),
            "old states without open load closed"
        );
        let open = vec![
            ("facing".into(), "west".into()),
            ("open".into(), "true".into()),
        ];
        assert!(open_from_props(&open));
    }

    #[test]
    fn saved_json_without_open_still_loads() {
        let v: Saved = serde_json::from_str(r#"{"tier":"iron_chest","slots":[]}"#).unwrap();
        assert_eq!(v.tier, "iron_chest");
        assert!(v.slots.is_empty());
    }

    #[test]
    fn failed_vanilla_upgrade_restores_items() {
        let copied = vec![Some(Stack::new("minecraft:dirt", 8))];
        let (plugin, vanilla) = vanilla_upgrade_destination(false, copied.clone());
        assert!(plugin.is_empty(), "place fail must not keep a plugin copy");
        assert_eq!(vanilla[0].as_ref().unwrap().count, 8);
        let (plugin, vanilla) = vanilla_upgrade_destination(true, copied);
        assert_eq!(plugin[0].as_ref().unwrap().count, 8);
        assert!(vanilla.is_empty(), "place ok: vanilla stays empty");
    }
}
