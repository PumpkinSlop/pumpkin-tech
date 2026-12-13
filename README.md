# pumpkin-tech

Basic tech mods for PumpkinSlop (Pumpkin server plugins): **Iron Chests** and **Pipez-style pipes**.

Each plugin is its own WASM crate with its own namespace and resource pack.

| Plugin | Crate | WASM | Namespace |
| --- | --- | --- | --- |
| Iron Chests | `plugins/iron-chests` | `iron_chests.wasm` | `ironchests` |
| Pipes | `plugins/pipes` | `pipes.wasm` | `pipez` |

The live server is the [PumpkinSlop/Pumpkin](https://github.com/PumpkinSlop/Pumpkin) fork (`d621e90ee`). This repo is **public**; it does **not** git-depend on private `PumpkinSlop/modkit`. Shared energy uses the published `modkit-energy.*` IPC contract (same approach as jack-o-storage `pf.rs`). Plugin globals use `tech_common::global_state!` (real globals on `wasm32-wasip3`; never `thread_local` there).

## Iron Chests

Tiers (registration order, append-only): copper (45), iron (54), gold (81), diamond / crystal / obsidian (108). Gold and above page on Generic9x6 (host cap 54). Right-click an upgrade on a chest (or a vanilla chest) to convert it in place.

`/ironchests kit` (op level 2) gives one of each chest and upgrade.

Hoppers cannot feed plugin blocks. Item pipes (`pipez`) insert/extract through `ironchests.inv.*` IPC.

## Build

Rust **1.100.1**, target **wasm32-wasip3**.

```
cargo test --workspace
cargo build -p iron-chests --release --target wasm32-wasip3
```

Outputs: `target/wasm32-wasip3/release/iron_chests.wasm`.

## Deploy

Copy the `.wasm` into the server plugin folder. Resource packs are built by the plugin on load (fork `resource-pack` host API) and offered on join.

| Plugin | Depends on (load beside it) |
| --- | --- |
| `iron_chests.wasm` | none |
| `pipes.wasm` (later PR) | `iron_chests.wasm`, `modkit-energy.wasm` |

`modkit-energy.wasm` comes from private PumpkinSlop/modkit (`plugins/modkit-energy`). Energy pipes need it; Iron Chests do not.

## Docs

- [`docs/PARITY.md`](docs/PARITY.md) — vs Iron Chests / Pipez, including **blocked-by-platform**
- [`docs/INTEGRATION.md`](docs/INTEGRATION.md) — hoppers, pipes, dynamo, Jack O'Storage
- [`docs/API_GAPS.md`](docs/API_GAPS.md) — pointer at modkit gaps this repo hits

Do not open PRs, issues, or comments on Pumpkin-MC upstream.
