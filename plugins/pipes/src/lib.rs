//! Pipez-style item, fluid and energy pipes.
//!
//! Per-side extract/insert lives on the block entity (not block states). Networks
//! are cached and ticked from one leader pipe. Energy uses `modkit-energy` IPC;
//! Iron Chests use `ironchests.inv.*` IPC. Fluids are cauldrons only.

#![deny(missing_docs)]

pub mod pack;

mod plugin;

/// Plugin crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
