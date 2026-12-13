//! World + block position keys.

use serde::{Deserialize, Serialize};

/// Six neighbour offsets: down, up, north, south, west, east.
pub const NEIGHBOURS: [(i32, i32, i32); 6] = [
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
    (-1, 0, 0),
    (1, 0, 0),
];

/// Side names matching [`NEIGHBOURS`] order.
pub const SIDES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];

/// A world id + block position.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PosKey {
    /// World key (`World::get_id()` for plugin-local maps).
    pub world: String,
    /// Block X.
    pub x: i32,
    /// Block Y.
    pub y: i32,
    /// Block Z.
    pub z: i32,
}

impl PosKey {
    /// New key.
    #[must_use]
    pub fn new(world: impl Into<String>, x: i32, y: i32, z: i32) -> Self {
        Self {
            world: world.into(),
            x,
            y,
            z,
        }
    }

    /// Neighbour on `side` (0..6, see [`NEIGHBOURS`]).
    #[must_use]
    pub fn neighbour(&self, side: usize) -> Self {
        let (dx, dy, dz) = NEIGHBOURS[side % 6];
        Self {
            world: self.world.clone(),
            x: self.x + dx,
            y: self.y + dy,
            z: self.z + dz,
        }
    }

    /// All six neighbours.
    #[must_use]
    pub fn neighbours(&self) -> [Self; 6] {
        [
            self.neighbour(0),
            self.neighbour(1),
            self.neighbour(2),
            self.neighbour(3),
            self.neighbour(4),
            self.neighbour(5),
        ]
    }

    /// Index of the side from `self` toward `other`, if they are adjacent.
    #[must_use]
    pub fn side_toward(&self, other: &Self) -> Option<usize> {
        if self.world != other.world {
            return None;
        }
        let d = (other.x - self.x, other.y - self.y, other.z - self.z);
        NEIGHBOURS.iter().position(|&n| n == d)
    }

    /// Opposite side index.
    #[must_use]
    pub const fn opposite(side: usize) -> usize {
        match side % 6 {
            0 => 1,
            1 => 0,
            2 => 3,
            3 => 2,
            4 => 5,
            _ => 4,
        }
    }
}

/// Parse a Minecraft facing / clicked-face name.
#[must_use]
pub fn side_from_name(name: &str) -> Option<usize> {
    SIDES.iter().position(|s| *s == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_adjacent() {
        let p = PosKey::new("w", 1, 2, 3);
        assert_eq!(p.neighbour(2), PosKey::new("w", 1, 2, 2));
        assert_eq!(p.side_toward(&p.neighbour(5)), Some(5));
        assert_eq!(PosKey::opposite(2), 3);
        assert_eq!(side_from_name("east"), Some(5));
    }
}
