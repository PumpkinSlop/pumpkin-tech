# Parity vs Iron Chests and Pipez

Status:

| Status | Meaning |
| --- | --- |
| **done** | Close enough to use. |
| **partial** | Present, missing rules or host wiring. |
| **missing** | Not implemented. |
| **blocked-by-platform** | Needs a Pumpkin host API that is fork-only or absent. See PumpkinSlop/modkit `docs/API_GAPS.md`. Do **not** invent new fork WIT/host APIs. |

Do not file Pumpkin-MC/Pumpkin issues from this work.

Platform notes:

- **F1** custom block/item ids, `block-content` / `item-content` / `plugin-block-entity` / `resource-pack` builder / `open-gui` → `u8` — fork-only. This repo targets the PumpkinSlop fork (`d621e90ee`).
- **C1** plugin blocks have **no container interface**. Vanilla hoppers / droppers cannot insert or extract. Pipes are the workaround (`ironchests.inv.*` IPC).
- **G6** plugin screens max out at Generic9x6 (54 slots). Gold (81) / diamond / crystal / obsidian (108) **page**.
- **I2** IPC stacks are `item id + count` only. Components / NBT are dropped.
- **E1** no upstream energy registry — `modkit-core.wasm` + IPC (`crates/tech-common/src/pf.rs`; routes stay `modkit-energy.*`).
- **FL1** no host fluid API — `modkit-core` tanks (`crates/tech-common/src/tanks.rs`) plus vanilla cauldrons.

## Iron Chests ([ProgWML6/IronChests](https://github.com/ProgWML6/IronChests) / [progwml6/ironchest](https://github.com/progwml6/ironchest))

| Iron Chests | pumpkin-tech | Status | Notes |
| --- | --- | --- | --- |
| Copper chest 45 | `ironchests:copper_chest` | done | Generic9x5 |
| Iron chest 54 | `ironchests:iron_chest` | done | Generic9x6 |
| Gold chest 81 | `ironchests:gold_chest` | partial | 81 slots internally; GUI pages (G6) |
| Diamond chest 108 | `ironchests:diamond_chest` | partial | 108 slots; GUI pages |
| Crystal chest 108 | `ironchests:crystal_chest` | partial | Glass sound, no occlude; not actually transparent (no TESR) — **blocked-by-platform** for see-through models |
| Obsidian chest 108 | `ironchests:obsidian_chest` | partial | hardness 50 / blast 1200; GUI pages |
| Silver / dirt / netherite | — | missing | Not in the requested set |
| Wood → copper / iron upgrades | items + use-on-chest | done | Reads vanilla chest inventory, replaces block |
| Copper → iron / gold | items | done | |
| Iron → gold | item | done | |
| Gold → diamond | item | done | |
| Diamond → crystal / obsidian | items | done | |
| Shulker-box upgrades | — | missing | |
| Sorting / comparator | — | **blocked-by-platform** | No container interface (C1); no comparator output from plugin blocks |
| Hopper IO | — | **blocked-by-platform** (C1) | Use item pipes |
| Chest NBT / components in slots | id + count | partial | I2 |
| JEI / creative tabs | `/ironchests kit` | partial | No creative tab host API |

## Pipez ([henkelmax/pipez](https://github.com/henkelmax/pipez))

| Pipez | pumpkin-tech | Status | Notes |
| --- | --- | --- | --- |
| Item / fluid / energy pipes | `pipez:item_pipe` / `fluid_pipe` / `energy_pipe` | done | Separate kinds; visual 6-bool sides |
| Per-side extract / insert / disabled | wrench on clicked face | done | Stored on the block entity, not block states (would be 4^6 states) |
| Filters | sneak-open Generic9x3 | partial | id-only (I2); allow/block; 9 ghost slots |
| Speed upgrade | `pipez:speed_upgrade` | done | 0..=3, rate `1<<n` |
| Stack upgrade | `pipez:stack_upgrade` | done | Item pipes: ×64 |
| Energy upgrade | `pipez:energy_upgrade` | done | Energy pipes: ×4 PF |
| Default insert on connected inventories | item / energy | done | Connected inserts into inventories / PF buffers; air is skipped |
| Rendered pipe items in transit | — | **blocked-by-platform** | No display-entity helper wired |
| Fluid machines | `modkit-core` tanks + cauldrons | **partial** (FL1) | 4-bucket leader tank; no mixing; cauldron water levels via `resolve-block-state` |
| Energy through pipes | `modkit-core` extract/insert (`modkit-energy.*`) | done | Dynamo push into neighbours already works without pipes; pipes move PF over distance |
| Redstone control | Ignore / Off when powered / On when powered | **partial** | Input via neighbour states (`tech_common::redstone`). Custom-block **output** (comparator on chests / pipes emitting) still **blocked-by-platform** (R1) |
| Round-robin distribution | item inserts | done | Cached network `rr` |
| Gas / heat pipes | — | missing | Not requested |

## Host / packaging

| Topic | Status | Notes |
| --- | --- | --- |
| WASM plugin v0.2, `wasm32-wasip3` | done | |
| Plugin globals | done | `global_state!`, not `thread_local` on wasm |
| Append-only block/item order | done | Documented in `tech_common::chest::{Tier, UPGRADES}` |
| Resource pack | done | Server-built zip, original 16×16 art |
| Public CI without private modkit | done | Local `pf` / `tanks` / `redstone` / `ipc` / `global` copies |
| Client e2e / screenshots | — | Not in CI |
