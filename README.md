# pumpkin-tech

Basic tech mods for PumpkinSlop (Pumpkin server plugins): **Iron Chests** and **Pipez-style pipes**.

Each plugin is its own WASM crate with its own namespace and resource pack.

| Plugin | Crate | WASM | Namespace |
| --- | --- | --- | --- |
| Iron Chests | `plugins/iron-chests` | `iron_chests.wasm` | `ironchests` |
| Pipes | `plugins/pipes` | `pipes.wasm` | `pipez` |

The live server is the [PumpkinSlop/Pumpkin](https://github.com/PumpkinSlop/Pumpkin) fork (`d621e90ee`). This repo is **public**; it does **not** git-depend on private `PumpkinSlop/modkit`. Shared energy uses the published `modkit-energy.*` IPC contract against recipient `modkit-core` (same approach as jack-o-storage `pf.rs`). Fluid tanks use `modkit-core.fluid.*`. Plugin globals use `tech_common::global_state!` (real globals on `wasm32-wasip3`; never `thread_local` there).

## Iron Chests

Tiers (registration order, append-only): copper (45), iron (54), gold (81), diamond / crystal / obsidian (108). Gold and above page on Generic9x6 (host cap 54). Right-click an upgrade on a chest (or a vanilla chest) to convert it in place.

`/ironchests kit` (op level 2) gives one of each chest and upgrade.

Hoppers cannot feed plugin blocks. Item pipes (`pipez`) insert/extract through `ironchests.inv.*` IPC.

## Pipes

Item, fluid, and energy pipes. Wrench a face: disabled → connected → extract → insert. Sneak-right-click (or a filter item) opens the 9-slot filter GUI. Speed / stack / energy upgrades right-click onto a pipe.

- **Item** — vanilla containers + Iron Chests (`ironchests.inv.*`). Connected sides insert; wrench Extract on the source.
- **Fluid** — cauldrons (`water_cauldron` / `lava_cauldron` / empty `cauldron`) and any `modkit-core` tank (e.g. pumpkin-dynamics Magmatic/Compression dynamos). Leader holds a 4-bucket tank. No mixing fluids.
- **Energy** — `modkit-core` IPC (`modkit-energy.*` routes). Wrench Extract toward a buffer (Stirling Dynamo). Connected and Insert sides push into receivers (JOS Controller). Air neighbours are skipped.
- **Redstone** — extracting pipe: Ignore / Off when powered (default) / On when powered. Cycle in the filter GUI (redstone torch slot).

Networks are BFS-cached; only the leader pipe (min position) transfers each tick. `/pipez kit` (op 2).

## Build

Rust **1.100.1**, target **wasm32-wasip3**.

```
cargo test --workspace
cargo build -p iron-chests -p pipes --release --target wasm32-wasip3
```

Outputs: `target/wasm32-wasip3/release/iron_chests.wasm`, `pipes.wasm`.

## Deploy

Copy the `.wasm` into the server plugin folder. Resource packs are built by the plugin on load (fork `resource-pack` host API) and offered on join.

| Plugin | Depends on (load beside it) |
| --- | --- |
| `iron_chests.wasm` | none |
| `pipes.wasm` | `iron_chests.wasm`, `modkit-core.wasm` |

`modkit-core.wasm` comes from private PumpkinSlop/modkit (`plugins/modkit-core`). Energy and fluid-tank pipes need it; Iron Chests do not. Load order: `modkit-core` → `iron_chests` → `pipes`.

## Docs

- [`docs/PARITY.md`](docs/PARITY.md) — vs Iron Chests / Pipez, including **blocked-by-platform**
- [`docs/INTEGRATION.md`](docs/INTEGRATION.md) — hoppers, pipes, dynamo, Jack O'Storage
- [`docs/API_GAPS.md`](docs/API_GAPS.md) — pointer at modkit gaps this repo hits

Do not open PRs, issues, or comments on Pumpkin-MC upstream.
