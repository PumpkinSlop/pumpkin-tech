# API gaps this repo hits

Canonical list: private PumpkinSlop/modkit `docs/API_GAPS.md` (not cloned by public CI).

This repo does **not** add fork WIT. Features that need a new host API are **blocked-by-platform**
in [`PARITY.md`](PARITY.md).

| Id | Gap | Effect here |
| --- | --- | --- |
| C1 | Plugin blocks are not hopper-addressable containers | Iron Chests ignore hoppers; item pipes + `ironchests.inv.*` IPC |
| G6 | Generic9x6 is 54 slots | Gold/diamond/crystal/obsidian GUI pages |
| I2 | IPC / plugin stacks are id+count | No NBT/component transfer through pipes or upgrades from vanilla |
| E1 | No upstream energy registry | `modkit-core.wasm` + `tech_common::pf` (routes `modkit-energy.*`) |
| FL1 | No host fluid handler | Fluid pipes → `modkit-core` tanks + cauldrons |
| R1 (redstone) | Custom blocks cannot emit power | No comparator on chests / pipes. Pipe **input** control is done (`tech_common::redstone`) |
| F1 | Real custom ids are fork-only | Build against PumpkinSlop/Pumpkin `d621e90ee` |

`open-gui` must return a window id (fork) so click handlers can key sessions. Upstream `open-gui` is
void — that build would not load on the live fork anyway.
