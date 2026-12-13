# Integration

Pumpkin plugin blocks **do not implement a container interface**. Vanilla hoppers, droppers, and
minecarts cannot insert into or extract from Iron Chests (or pipes, dynamos, Jack O'Storage
machines). This is host-side (`API_GAPS` / PARITY **C1**). Do not invent a new fork WIT for it.

## What works now

| From | To | How |
| --- | --- | --- |
| Player | Iron Chest | GUI (click / shift-click) |
| Vanilla chest | Iron Chest | Wood-to-tier upgrade item (copies stacks, id+count) |
| Iron Chest | Iron Chest | Upgrade in place (keeps stacks) |
| Vanilla container | Vanilla container / Iron Chest | Item pipe (Extract on source, Connected/Insert on dest) |
| Iron Chest | Vanilla container / Iron Chest | Item pipe + `ironchests.inv.*` |
| Water/lava cauldron | Cauldron | Fluid pipe (Extract / Insert) |
| Stirling Dynamo | Neighbouring `modkit-energy` buffer | Dynamo `push_to_neighbours` (Jack O'Storage Controller is a receiver) |
| Stirling Dynamo (or any PF buffer) | Distant receiver | Energy pipe: Extract on source, **Insert** on dest |

## Item pipes

Item pipes in `plugins/pipes` move items between:

1. **Vanilla containers** — `World::get_block_entity` → `Chest` / `Hopper` / `Furnace` / `Barrel` /
   `Dispenser` / `Dropper` / `ShulkerBox` inventories (same pattern as jos importer/exporter).
2. **Iron Chests** — `ironchests.inv.peek` / `insert` / `extract` IPC (this plugin).
   Envelope: `{ "v": 1, "route": "...", "body": ... }` like `modkit-energy`.
   World key is `World::get_uuid()` (hyphenated), same as energy.

Air neighbours are skipped (no IPC). Iron Chest IPC only runs when `block_name` starts with
`ironchests:`.

Pipes list `ironchests` in `metadata.dependencies` so the chest plugin is loaded first. A missing
route is a no-op (not a crash).

## Energy pipes

Energy pipes move PF between **existing** `modkit-energy` buffers (extract + insert). They do not
own a buffer on the pipe block.

- Stirling Dynamo (`pumpkin_dynamics`) already **pushes** into neighbouring receivers.
- Jack O'Storage Controller **receives** (`max_insert = capacity`).
- Pipes are for **distance**: wrench a side to Extract on the dynamo (or any buffer). Connected and
  Insert sides push into receivers (Jack O'Storage Controller). Air neighbours are skipped.

Deploy `modkit-energy.wasm` next to `pipes.wasm`. Iron Chests do not need it.

## Later: fuel the dynamo / feed JOS from pipes

Not in this repo yet. Needs an **IPC inventory route on the other plugin**, not a new host API.

| Goal | What that plugin would add | What pipes would call |
| --- | --- | --- |
| Pipe fuel into Stirling Dynamo | `pumpkin_dynamics.inv.insert` (fuel slot only) / `extract` | Same as iron chests |
| Pipe items into JOS network | `jos.inv.insert` at importer / interface / controller | Same |
| Pipe items out of JOS | `jos.inv.extract` | Same |

Suggested body (keep aligned with `tech_common::ipc::{InvInsert, InvExtract}`):

```json
{ "at": { "world": "<uuid>", "x": 0, "y": 0, "z": 0 }, "item": "minecraft:coal", "count": 64 }
```

Until those routes exist, fuel the dynamo by its 5-slot screen; feed JOS with the importer facing a
**vanilla** chest (jos already reads vanilla inventories). An Iron Chest facing a jos importer still
does nothing (C1) — use item pipes into the chest, or a vanilla chest as the jos IO buffer.

## Fluids

No host fluid handler. Fluid pipes only talk to **cauldrons** (`water_cauldron`,
`lava_cauldron`, empty `cauldron`). Partial water uses `resolve-block-state` + `level`.
Machine tanks are **blocked-by-platform**.
