//! Shared helpers for PumpkinSlop tech plugins.
//!
//! This crate is public. It does **not** git-depend on private `PumpkinSlop/modkit`.
//! Energy IPC copies the published `modkit-energy.*` JSON contract used by
//! jack-o-storage (`pf.rs`); the recipient plugin is `modkit-core`. Fluid tanks
//! and redstone input are local copies of the same contracts. Plugin globals use
//! [`global_state!`] (real globals on `wasm32-wasip3`; `thread_local!` is wrong there).

#![deny(missing_docs)]

#[macro_use]
pub mod global;
pub mod chest;
pub mod filter;
pub mod fluid;
pub mod host;
pub mod ipc;
pub mod nbt;
pub mod pf;
pub mod pipe;
pub mod png;
pub mod pos;
pub mod redstone;
pub mod stack;
pub mod tanks;
