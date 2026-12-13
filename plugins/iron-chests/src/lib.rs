//! Iron Chests: copper / iron / gold / diamond / crystal / obsidian chests for Pumpkin.
//!
//! Hoppers cannot feed plugin blocks (no container interface). Item pipes in `pipes`
//! talk to these chests over `ironchests.inv.*` IPC. See `docs/INTEGRATION.md`.

#![deny(missing_docs)]

pub mod pack;

mod plugin;

/// Plugin crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
