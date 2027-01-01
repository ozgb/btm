# pathfinding implementation notes

## What was built
`pathfinding/` is a `no_std` Rust cdylib (`src/lib.rs`), built by `pathfinding/build.sh`:
- `ld-wrap.sh` removes rustc's `--stack-first`, `--allow-undefined` and the `__heap_base`/`__data_end` exports from the
  link line, and adds `--no-stack-first` when the linker's help lists it (ABI 3.1; btm#211). Link options: data base
  327680, table base 176, stack 4096, imported memory and table, `--gc-sections`.
- Fuel metering is added by the kit's `tools/wasm_fuel.py` as the last build step.
- Flags: `target-cpu=mvp` with sign-ext and bulk-memory. The module has no float code.
- The region is read and written in place at the offsets of spec section 3 (unaligned loads and stores); nothing is
  kept in statics. The five data words start at 1 so that they sit in the data segment and the module has no start
  function.
- The three imports no slot calls (`MoveClass`, `LineOfSight`, `TerrainPass`) are called behind a volatile test of a
  static that is 0, so that they are imported. The same block calls a function through a one-entry static table, which
  keeps the table import (the element segment is the one at table entry 176). A first version put the three imports
  themselves in the element segment, and the gate then wrote no result at all.
- `tools/pfreplay.js` is a local replayer for the recordings (node): it answers the imports from the recording and
  compares the region after every call. All five recordings are equal locally.

## Verdicts, in order
1. req1, req2, req3: no result (the gate exited 2 before a result; the element segment listed imported functions).
2. req4: `failed` on all five recordings, no detail.
3. req5 (Init takes the region from `g_region`): `failed`.
4. req6 (diagnostic: the same module with Init/Submit/Cancel/Step as no-ops): `failed`, so the failure does not depend on
   the slots' logic.
5. req7 (diagnostic: the old wind_meteors module under `wind_meteors`): `refused`, as its interface moved on.
6. req8 (data words in the data segment, no start function): `failed`.

7. req9 (req8 with the custom sections stripped): `failed`.

req1 to req9 were caused by a fault on the gate host, not by the module (operator's note).

8. req10 (same module, gate fixed): `equal` on all five recordings. Q-gate-1 is resolved.

9. req11 (review fixes, same logic): `equal` on all five recordings.

## Review answers
- Probe loop (risk 1): a spec gap; written as Q-probe-1 in SPEC-QUESTIONS.md. No guard, as it would change `steps`.
- Init with Game.width x Game.height above the map's cells (risk 2): outside the contract (spec section 4 `Init`: they
  are equal); a partial clamp would still leave `width`/`height` indexing past the cells, so none is added.
- `RegionSize` loop on a huge `unitSlots` (nit 3): bounded now. Dead code and warnings (nit 4): removed.
- Notes of wind_meteors (nit 5): kept in that module's own history; this file is pathfinding's.
- SPEC-QUESTIONS.md (nit 6): the resolved gate entry is dropped (it was a gate-host fault); it now holds Q-probe-1.
- build.sh (nit 7): intermediate file moved under target/, path quoted. The CI workflow is not changed here.
- pfreplay.js (nit 8): a local aid only, left as is.

## Unclear points
- A `failed` verdict has no message; the earlier ones were a gate host fault (Q-gate-1, resolved).
- `--no-stack-first` was not in the linker's help where the module was first built (LLD 20.1.8), whose default places the
  stack after the data, so `ld-wrap.sh` did not pass it. Newer linkers (LLD 22.1.8 of the gate, LLD 23.1.1) default to
  `--stack-first`: the stack took 0..0x1000 (`__stack_pointer` 4096), outside the window 0x50000..0x58000, and the gate
  refused the module at its file check (btm#211). `ld-wrap.sh` now adds `--no-stack-first` when the linker lists it, as
  the other modules' wrappers do; with LLD 23.1.1 `__stack_pointer` is 331872 (0x51060), the data and stack spanning
  0x50000..0x51060. The deepest call chain uses 672 bytes of the 4096 (`presentation/tools/stack_depth.py`).
- Spec section 4 is otherwise sufficient: the five recordings replay equal locally from it. Not in any recording and
  written from the text alone: Shutdown, CellsChanged, PROGRESS, FAILED/PARTIAL outcomes, ring goals, Q5, Q6, event
  dropping in Cancel, Submit replacing an entry.

## Spec update (merged from spec-pathfinding)
The spec now states the probe's endless walk (section 7, "Edges") and puts the case outside the contract, so
Q-probe-1 is resolved and removed. The module's logic is unchanged; the last verdict (req11) is `equal`.

## Second review answers
- CI build (risk 1): `.github/workflows/module.yml` is shared repository infrastructure, not part of this crate; it knows
  only `wind_meteors`. `pathfinding/build.sh` is the build used for the gate (base 327680, table 176, checked with
  wasm-tools). Extending the workflow's `case` is left to its owner.
- `unitSlots` near 2^31 (nit 2): outside the contract (the recordings use 2501; the spec gives no range). Not guarded.
- `let _ = n;` (nit 3): removed; the warning is silenced with `#[allow(unused_assignments)]` on `goal_cells`.

10. req12 (after these changes, same logic): `equal` on all five recordings.

## Third review answers
- Nit 1 (`#[allow(unused_assignments)]` in `goal_cells`): kept. The counter is shared by the early-return check of the
  macro, and the allow is scoped to that one function. Rewriting the loops would change a verified-equal module for no
  behavioural gain.
- Nit 2 (pool and items offsets hard-coded): kept. Spec section 3 fixes both by formula from *N* and the head's
  `pool`/`items` references are computed from them. The settings words 260 and 264 hold the same values, so the two
  styles agree on every input of the contract. The module is unchanged since req12, whose verdict is `equal`.

## SetSearchScale change (spec at interfaces-v268)
- Added the ninth export `SetSearchScale(scale: i32)`: when `Game.pathfinder` is 0 nothing happens, else `baseScale` (header +84) at
  `g_blockBase` + `Game.pathfinder` is set to `scale`. It never reads `g_region`. `manifest.json` lists it in `exports` and `slots`.
- build.sh: exit status 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`. module.wasm is 19553 bytes (budget 38000);
  its exports and imports match the kit's entry.
- Local replay (tools/pfreplay.js): all five recordings equal.
- Verdicts: req1, req2, req3: no result, `host-runtime` ("wine or the wasmtime runtime did not start (a fault of the host)").
  There is no gate verdict on this change yet, so no hand-over bundle was made.
- req4, req5 (same module.wasm, build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`): again `host-runtime`
  (wine or wasmtime did not start). Still no gate verdict; not handed over.
- req6 (same module.wasm, host directory fixed): `equal` on all five recordings (orders-air, orders-factory, orders-move-attack,
  orders-tier2-core, skirmish2). build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`. Handed over.

## Round 2: code review
- Findings 1 and 2 (core): `SetSearchScale` is no longer a core engine slot (removed from `core/manifest.json` and `eslots_misc.rs`; ENGINE-DUTIES updated); the SET_SEARCH handler (`pathfinding_event`) calls the module's export when `hasScale` is nonzero and the module has the slot. `tools/manifest.py combine` regenerated the combined manifest; `check` exits 0. `cargo test` in /work/core could not run: no offline `blake3` crate, so the core change is not compiled or tested here (reviewed by hand against `invoke` and `routes::field`; the unit-test lines that called the removed native slot were removed).
- Finding 3: the entry about the scale moved here. `SetSearchScale` writes the unclamped 32-bit scale at `Game.pathfinder` + 84 and does nothing when `Game.pathfinder` is 0, as spec section 4 says; no recording tells it from a no-op (spec section 7).
- Finding 4: no vector or test exercises non-0x18000 values; the module is unchanged and I added none (no_std crate without a harness here). Open.
- build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`.
- Verdict: req8 `equal` on all five recordings (same module as req7).

## Typed access through `btm-abi`
The module's raw addresses and its copies of the memory helpers are gone: it reads and writes the shared memory through the records of
`../abi` (`btm-abi`), so a build of `pathfinding/` needs `abi/` beside it. No behaviour changed, and no spec.
- `src/lib.rs` has the slots and the region's layout, `region.rs` the region's record, `import.rs` the world view, `goal.rs` the goal area,
  `grid.rs` the cells and directions, `open_list.rs`, `probe.rs` and `requests.rs` what their names say, `events.rs` the path events, and
  `search.rs` the turns, the start of a search, the expansion and the route.
- The items are found by the settings' offset, where the module computed it from the *node limit*: the two are equal in every region
  that `Init` made.
- The three imports no slot calls are held by function pointers, as in economy, instead of a call behind a test that never holds. So
  the element segment has these three, and the table import comes with them.
- Outside the contract: a head's `player` above 9 counts modulo 10 at a turn with no search, or traps after a turn, where the module
  read past the ten banks before.
- After a push into a full pool (Q6), lowering node 0 while it is free reads item -1, which the spec doesn't describe. The module does there
  what it did before.
- Fuel: the search is at 0.98 of what it was. `Probe::advance` and `Walker::face_open` are `inline(always)` for it.
- Not judged by the gate yet, and not replayed on the recordings, which aren't in this repository. It was compared with the module
  before the change on 360,000 random matches of a few calls each: the results, the imports with their arguments, the head and the settings at
  every import, the whole region at `BeginSearch` and `EndSearch`, and the region and the buffers at the end are the same.

## Values read once a turn
A probe and a turn of a search look up thousands of cells, and an import call lies between two of them. The compiler can't know that the
import leaves the region alone, so the module read the grid's size, the class, the footprint, the player, the goal and the weight again for
every cell. `grid.rs` now holds them in `Look`, which is read at the start of the probe and of each turn. Nothing writes those fields until
the turn ends, and the imports only read the block. No behaviour changed, and no spec.
- The imports, their order and arguments, and the module's writes are the same. The fuel was the same too in the 60 worlds where it was counted.
- `Region::node_at` still rounds a reference down to a node for every item. It looks as if only item -1 needs that (Q6), but it doesn't: once
  the pool was full, the write to item -1 and to the node that it seems to refer to can spoil the pool and the items, and then any item may hold
  a reference that isn't a node's. Without the rounding the module gave other results there, or trapped.
- Not judged by the gate yet, and not replayed on the recordings, which aren't in this repository. It was compared with the module before the
  change on 1,318 random worlds of up to 59 ticks, with 3.6 billion import calls: the imports with their arguments, the whole region after each
  `Step`, and the events are the same. In about half of 665 of them the pool was made small enough to fill, and
  it was full at the end of 6,107 ticks.
