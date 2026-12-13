//! Vanilla-style **redstone input** from neighbour block states.
//!
//! Local copy of `pumpkin_modkit::redstone`. Custom-block **output** (a plugin
//! block emitting a signal) needs a host API and is out of scope.
//!
//! Re-check when neighbours change: on the PumpkinSlop fork,
//! [`install_neighbor_hook`] listens for `plugin-block-neighbor-update`.

use pumpkin_plugin_api::Context;
use pumpkin_plugin_api::events::{EventHandler, PluginBlockNeighborUpdateEvent};
use pumpkin_plugin_api::host::event::EventPriority;
use pumpkin_plugin_api::world::{BlockPos, World};

/// A cardinal face (the six neighbours).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Negative Y.
    Down,
    /// Positive Y.
    Up,
    /// Negative Z.
    North,
    /// Positive Z.
    South,
    /// Negative X.
    West,
    /// Positive X.
    East,
}

impl Face {
    /// All six faces, matching energy/fluid neighbour order (D, U, N, S, W, E).
    pub const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];

    /// Offset from a block toward this face.
    #[must_use]
    pub const fn offset(self) -> (i32, i32, i32) {
        match self {
            Self::Down => (0, -1, 0),
            Self::Up => (0, 1, 0),
            Self::North => (0, 0, -1),
            Self::South => (0, 0, 1),
            Self::West => (-1, 0, 0),
            Self::East => (1, 0, 0),
        }
    }

    /// Opposite face.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// Minecraft `facing` / direction name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::North => "north",
            Self::South => "south",
            Self::West => "west",
            Self::East => "east",
        }
    }

    /// Parse a facing property (`north`, …).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "down" => Some(Self::Down),
            "up" => Some(Self::Up),
            "north" => Some(Self::North),
            "south" => Some(Self::South),
            "west" => Some(Self::West),
            "east" => Some(Self::East),
            _ => None,
        }
    }
}

/// Neighbour block state used by [`emitted_power`] (name + properties only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeighborState {
    /// Namespaced or bare block id (`minecraft:lever`, `lever`).
    pub name: String,
    /// Block-state properties (`powered=true`, `facing=north`, `power=12`, …).
    pub properties: Vec<(String, String)>,
}

impl NeighborState {
    /// Convenience constructor.
    #[must_use]
    pub fn new(name: impl Into<String>, properties: Vec<(String, String)>) -> Self {
        Self {
            name: name.into(),
            properties,
        }
    }

    fn bare(&self) -> &str {
        self.name.strip_prefix("minecraft:").unwrap_or(&self.name)
    }

    fn prop(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn powered(&self) -> bool {
        matches!(self.prop("powered"), Some("true"))
    }

    fn lit(&self) -> bool {
        match self.prop("lit") {
            Some("false") => false,
            Some("true") => true,
            // Standing/wall torches default to lit when the property is missing.
            None => true,
            _ => false,
        }
    }

    fn power_level(&self) -> u8 {
        self.prop("power")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
            .min(15)
    }

    fn facing(&self) -> Option<Face> {
        self.prop("facing").and_then(Face::from_name)
    }
}

/// Power (0–15) a neighbour at `from` emits **toward** the receiving block.
///
/// `from` is the direction from the receiver to this neighbour.
#[must_use]
pub fn emitted_power(neighbor: &NeighborState, from: Face) -> u8 {
    let name = neighbor.bare();
    match name {
        "redstone_wire" => wire_power(neighbor, from),
        "redstone_block" => 15,
        "lever" => u8::from(neighbor.powered()) * 15,
        "redstone_torch" => {
            if from == Face::Up {
                0
            } else if neighbor.lit() {
                15
            } else {
                0
            }
        }
        "redstone_wall_torch" => {
            if neighbor.facing() == Some(from) {
                0
            } else if neighbor.lit() {
                15
            } else {
                0
            }
        }
        "repeater" => {
            if neighbor.powered() && neighbor.facing() == Some(from) {
                15
            } else {
                0
            }
        }
        "comparator" => {
            if neighbor.powered() && neighbor.facing() == Some(from) {
                15
            } else {
                0
            }
        }
        "observer" => {
            if neighbor.powered() && neighbor.facing() == Some(from) {
                15
            } else {
                0
            }
        }
        "target" | "daylight_detector" | "sculk_sensor" | "calibrated_sculk_sensor" => {
            neighbor.power_level()
        }
        "tripwire_hook" | "detector_rail" | "lectern" => u8::from(neighbor.powered()) * 15,
        "trapped_chest" => 0,
        n if n.ends_with("_button") || n == "button" => u8::from(neighbor.powered()) * 15,
        n if n.ends_with("_pressure_plate") || n.ends_with("weighted_pressure_plate") => {
            if n.contains("weighted") {
                neighbor.power_level()
            } else {
                u8::from(neighbor.powered()) * 15
            }
        }
        _ => 0,
    }
}

fn wire_power(neighbor: &NeighborState, from: Face) -> u8 {
    match from {
        Face::Down => 0,
        Face::Up => neighbor.power_level(),
        side => match neighbor.prop(side.opposite().as_str()) {
            Some("none") | None => 0,
            Some(_) => neighbor.power_level(),
        },
    }
}

/// Max power from the six neighbours (vanilla `getReceivedRedstonePower` shape).
#[must_use]
pub fn received_power_from(neighbors: &[(Face, NeighborState)]) -> u8 {
    neighbors
        .iter()
        .map(|(face, state)| emitted_power(state, *face))
        .max()
        .unwrap_or(0)
        .min(15)
}

/// True when [`received_power_from`] is non-zero.
#[must_use]
pub fn is_powered_from(neighbors: &[(Face, NeighborState)]) -> bool {
    received_power_from(neighbors) > 0
}

/// Reads the six neighbours via `world.get-block-state` and returns received power 0–15.
#[must_use]
pub fn received_power(world: &World, pos: BlockPos) -> u8 {
    received_power_from(&read_neighbors(world, pos))
}

/// True when [`received_power`] is non-zero.
#[must_use]
pub fn is_powered(world: &World, pos: BlockPos) -> bool {
    received_power(world, pos) > 0
}

/// Six neighbour states around `pos`.
#[must_use]
pub fn read_neighbors(world: &World, pos: BlockPos) -> Vec<(Face, NeighborState)> {
    Face::ALL
        .iter()
        .map(|face| {
            let (dx, dy, dz) = face.offset();
            let np = BlockPos {
                x: pos.x + dx,
                y: pos.y + dy,
                z: pos.z + dz,
            };
            let state = world.get_block_state(np);
            (
                *face,
                NeighborState {
                    name: state.block_name,
                    properties: state.properties,
                },
            )
        })
        .collect()
}

/// Fork-only: on `plugin-block-neighbor-update`, call `handler` at Normal, non-blocking.
///
/// The handler should re-read [`received_power`] (or the plugin's own cache) for that block.
pub fn install_neighbor_hook<H>(ctx: &Context, handler: H)
where
    H: EventHandler<PluginBlockNeighborUpdateEvent>,
{
    ctx.register_event_handler(handler, EventPriority::Normal, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(name: &str, props: &[(&str, &str)]) -> NeighborState {
        NeighborState::new(
            name,
            props
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        )
    }

    #[test]
    fn wire_and_block() {
        assert_eq!(
            emitted_power(
                &st("minecraft:redstone_wire", &[("power", "15")]),
                Face::Down
            ),
            0
        );
        assert_eq!(
            emitted_power(&st("minecraft:redstone_wire", &[("power", "12")]), Face::Up),
            12
        );
        assert_eq!(
            emitted_power(
                &st(
                    "minecraft:redstone_wire",
                    &[("power", "12"), ("south", "side")]
                ),
                Face::North
            ),
            12
        );
        assert_eq!(
            emitted_power(
                &st(
                    "minecraft:redstone_wire",
                    &[("power", "12"), ("south", "up")]
                ),
                Face::North
            ),
            12
        );
        assert_eq!(
            emitted_power(
                &st(
                    "minecraft:redstone_wire",
                    &[("power", "12"), ("south", "none")]
                ),
                Face::North
            ),
            0
        );
        assert_eq!(
            emitted_power(
                &st("minecraft:redstone_wire", &[("power", "12")]),
                Face::North
            ),
            0
        );
        assert_eq!(emitted_power(&st("redstone_block", &[]), Face::Down), 15);
        assert_eq!(emitted_power(&st("minecraft:stone", &[]), Face::North), 0);
    }

    #[test]
    fn lever_button_plate() {
        assert_eq!(
            emitted_power(&st("lever", &[("powered", "true")]), Face::West),
            15
        );
        assert_eq!(
            emitted_power(&st("lever", &[("powered", "false")]), Face::West),
            0
        );
        assert_eq!(
            emitted_power(&st("oak_button", &[("powered", "true")]), Face::South),
            15
        );
        assert_eq!(
            emitted_power(
                &st("stone_pressure_plate", &[("powered", "true")]),
                Face::Up
            ),
            15
        );
        assert_eq!(
            emitted_power(
                &st("light_weighted_pressure_plate", &[("power", "7")]),
                Face::Up
            ),
            7
        );
    }

    #[test]
    fn torches() {
        assert_eq!(
            emitted_power(&st("redstone_torch", &[("lit", "true")]), Face::North),
            15
        );
        assert_eq!(
            emitted_power(&st("redstone_torch", &[("lit", "true")]), Face::Up),
            0
        );
        assert_eq!(
            emitted_power(
                &st(
                    "redstone_wall_torch",
                    &[("lit", "true"), ("facing", "north")]
                ),
                Face::North
            ),
            0
        );
        assert_eq!(
            emitted_power(
                &st(
                    "redstone_wall_torch",
                    &[("lit", "true"), ("facing", "north")]
                ),
                Face::South
            ),
            15
        );
        assert_eq!(
            emitted_power(&st("redstone_torch", &[("lit", "false")]), Face::East),
            0
        );
    }

    #[test]
    fn repeater_comparator_observer() {
        assert_eq!(
            emitted_power(
                &st("repeater", &[("powered", "true"), ("facing", "east")]),
                Face::East
            ),
            15
        );
        assert_eq!(
            emitted_power(
                &st("repeater", &[("powered", "true"), ("facing", "west")]),
                Face::East
            ),
            0
        );
        assert_eq!(
            emitted_power(
                &st("comparator", &[("powered", "true"), ("facing", "east")]),
                Face::East
            ),
            15
        );
        assert_eq!(
            emitted_power(
                &st("observer", &[("powered", "true"), ("facing", "east")]),
                Face::East
            ),
            15
        );
        assert_eq!(
            emitted_power(
                &st("observer", &[("powered", "true"), ("facing", "west")]),
                Face::East
            ),
            0
        );
    }

    #[test]
    fn extra_sources() {
        assert_eq!(
            emitted_power(&st("tripwire_hook", &[("powered", "true")]), Face::North),
            15
        );
        assert_eq!(
            emitted_power(&st("detector_rail", &[("powered", "true")]), Face::Up),
            15
        );
        assert_eq!(
            emitted_power(&st("lectern", &[("powered", "true")]), Face::North),
            15
        );
        assert_eq!(
            emitted_power(&st("sculk_sensor", &[("power", "8")]), Face::North),
            8
        );
        assert_eq!(
            emitted_power(&st("trapped_chest", &[("facing", "north")]), Face::North),
            0
        );
        assert_eq!(
            emitted_power(&st("daylight_detector", &[("power", "15")]), Face::Up),
            15
        );
        assert_eq!(
            emitted_power(
                &st("calibrated_sculk_sensor", &[("power", "11")]),
                Face::North
            ),
            11
        );
        assert_eq!(
            emitted_power(&st("target", &[("power", "4")]), Face::North),
            4
        );
    }

    #[test]
    fn received_is_max() {
        let n = vec![
            (
                Face::North,
                st("redstone_wire", &[("power", "3"), ("south", "side")]),
            ),
            (Face::South, st("lever", &[("powered", "true")])),
            (Face::East, st("stone", &[])),
        ];
        assert_eq!(received_power_from(&n), 15);
        assert!(is_powered_from(&n));
        assert_eq!(received_power_from(&[]), 0);
        assert!(!is_powered_from(&[]));
    }
}
