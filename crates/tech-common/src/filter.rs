//! Allow/block item filters (Pipez / Iron Chests upgrade GUI).

use serde::{Deserialize, Serialize};

/// Allow-list vs block-list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FilterMode {
    /// Only listed resources pass.
    Allow,
    /// Listed resources are rejected; everything else passes.
    #[default]
    Block,
}

impl FilterMode {
    /// Cycle allow ↔ block.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Block => Self::Allow,
            Self::Allow => Self::Block,
        }
    }

    /// Stable token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Block => "block",
        }
    }

    /// Parse [`Self::as_str`]; unknown → block (empty = all).
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s {
            "allow" => Self::Allow,
            _ => Self::Block,
        }
    }
}

/// Empty block-list = all; empty allow-list = none.
#[must_use]
pub fn allows(filters: &[String], mode: FilterMode, resource: &str) -> bool {
    let listed = filters.iter().any(|f| f == resource);
    match mode {
        FilterMode::Block => !listed,
        FilterMode::Allow => listed,
    }
}

/// Drop empty ghost slots.
#[must_use]
pub fn compact(slots: &[Option<String>]) -> Vec<String> {
    slots.iter().filter_map(Clone::clone).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_block_list_allows_all() {
        assert!(allows(&[], FilterMode::Block, "minecraft:dirt"));
        assert!(!allows(&[], FilterMode::Allow, "minecraft:dirt"));
        assert!(allows(
            &["minecraft:stone".into()],
            FilterMode::Allow,
            "minecraft:stone"
        ));
        assert!(!allows(
            &["minecraft:stone".into()],
            FilterMode::Block,
            "minecraft:stone"
        ));
    }
}
