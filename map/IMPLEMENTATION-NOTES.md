# map module: implementation notes

## What was built

`src/` is a `no_std` Rust crate (`cdylib`, `panic = "abort"`) that exports the 17 slots of the map manifest
entry (the linker orders the export section by symbol, not by the manifest's list; the names are what the loader reads), the four data words (`g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase`) and the two
fuel functions. `build.sh` links it at `data_base` 557056 and `table_base` 400 with a 4096-byte stack, then runs the
kit's `wasm_fuel.py` (rule v1). `ld-wrap.sh` adds `--no-stack-first` when the linker lists it, and drops the `--stack-first`, `--allow-undefined` and `__heap_base`
/`__data_end` arguments that rustc adds.

- Every block record is read through unaligned accesses at the offsets of `layout.json` (cells are 13 bytes).
- `BuildAllPassMaps` does the full build row by row (`src/passbuild.rs`) with the scratch block as a per-column count
  of open rows, so a cell costs one pass-value evaluation. `buildtest/` compares it with the spec's definition. A
  footprint of more than 13 rows, which the counts do not hold, takes the older way, `fz + 2` evaluations a cell.
- `RefreshMovedUnits` really writes `Game.ticks` into the unit's stamp for the call and restores the old stamp at
  the end, so the pass values and the synchronous subscribers see the spec's Q27 behaviour.
- The reclaim pick writes its list entries past the end of an allocation when there are more qualifying features
  than the capacity, as Q22 describes.
- The seven engine slots are not exported.

## Verdicts, in order

1. req1 (first build): `equal` on all five recordings of `tests/replay/map/` (scope `recordings`, budgets not judged).
2. req1 (after the review fixes, resubmitted as req1 in a fresh outbox): `equal` on all five recordings.
3. req1 (after merging the spec's X36 wrap text and the second review): `equal` on all five recordings.
4. req1 (kit interfaces-v69 / reference-traces-v56, after merging the spec's v69 pin and its off-map removal clause): `equal` on all five recordings.
5. req1 (kit interfaces-v72 / reference-traces-v57, after the third review): `equal` on all five recordings.

## Where the spec or kit was unclear

- No recording calls `PickRandomReclaimableResourcesInRadius`, `RefreshMovedUnits`, `RefreshUnitIfStale`,
  `MAP_RECLAIM_FOOTPRINT`, `MAP_LOAD_PATH_LOCK_STAMP`, the claim re-claim paths, the off-map bucket, the player
  visibility test or the move tests, so those were written from the text alone and are unverified by the gate.
- The `y` of a reclaim scan point (Q21) is the `y` of `pos`.
- A rebuild of a class with null `cells` writes nothing (the spec does not say; writing would hit block offset 0).
- The installed `wasm-ld` has no `--no-stack-first`; the default there already puts the stack after the data, and the
  linked `__stack_pointer` (561184) lies inside the window. `ld-wrap.sh` passes the option to a linker that has it.
- The kit has no map budgets (the entry is blocked), so fuel and size are not judged.

## Review answers

1. `--no-stack-first`: fixed in `ld-wrap.sh` (same `--help` test as the other modules).
2. Pick scan wrap: a step of 0x300000 that would pass `i32::MAX` now ends the row (or the scan) instead of wrapping
   into an endless loop. Spec X36 is silent on that case; no recording calls the pick.
3. Pick outputs: the picked entries are copied into locals before the two frees; the import order is unchanged.
4. The dead null-allocation branches are removed (`SimAlloc` never returns null, ABI 9.3).
5. Export order: the note is corrected. The linker fixes the order; the loader looks exports up by name.
6. Incremental rebuild cost: left as is. Fuel is not judged for this blocked entry, and a grown block is at most
   (fx+2)×(fz+2) cells; making it incremental would risk the recorded behaviour for no judged gain.
7. `build.sh` takes the fuel tool from `$WASM_FUEL` (default `/data/tools/wasm_fuel.py`); artifacts stay ignored.

## Second review answers

1. Pick scan wrap: the merged spec (X36) now says a position whose scan step wraps is outside the contract and a module may
   behave in any way. The module keeps its stop at the wrap (no endless scan); this is a deliberate departure from the
   wrapping text, allowed by that sentence.
2. `do_removal` now skips cells outside `0..Game.width` x `0..Game.height`, so a removal or clear of a unit with an off-map
   footprint and a null bucket cannot write outside `Game.cells`. The spec is silent; in-map cells behave as before.
3. The three dead guards on `SimAlloc` results are removed.
4. The panic handler executes `unreachable`, so a panic traps at once.

## Third review answers

1. Dead `NEVER` branch: removed. A `#[used]` static holding a function pointer keeps the table import and an element
   segment at entry 400 (inside the range), with no cost in `Apply`. The no-op entry stays: the reference `imports` check
   requires the table import (ABI 9.1) and wasm-ld drops it when nothing uses the table.
2. `rebuild` then `report` is now one helper, `rebuild_report`; behaviour and import order are unchanged.

## Update: AllocateBuckets and FreeBuckets exported (spec map-buckets)

- `AllocateBuckets` and `FreeBuckets` are now exports (17 exports, in the linker's symbol order). They follow section 4 of the spec;
  the grid is filled in place (a, then the cell maxima, then flags and b).
- `map/manifest.json` lists both slots. In the core, `AllocateBuckets` left `engine` and `signatures.map` of
  `core/manifest.json`, the native `allocate_buckets` and its tests left `eslots_misc.rs`, and `core/src/play/manifest.json`
  was regenerated with `tools/manifest.py combine`. The core's invoke falls to the module's export, so los_radar's import
  of `map.AllocateBuckets` reaches the module. Nothing in the core called `FreeBuckets`.

## Fourth review answers

1. `AllocateBuckets` treats a grid with GW or GH not above 0, or N above 0x0fffffff, as N = 0 (no grid allocated; outside the contract).
2. The worked examples are not run as host tests: the grid code reads the module's block and imports, which `buildtest/` does not model. No call site of `FreeBuckets` is in the core; the host calls module exports by name at match end (ABI 18.9).
3-5. Notes and docs corrected. 6. The off-map flags are one byte write.

## Fifth review answers

1. Kept: no `.rs` of the core calls any free slot at match end (neither `FreePassMaps`); the host calls the module's `FreeBuckets` at match end (ABI 18, match end). Not added to the core, which has no match-end path yet.
2. Fixed: the `FreePassMaps` row of `core/ENGINE-DUTIES.md` covers the pass maps only.
3. Fixed: with no grid, `width` and `height` are written 0.
4. Kept, documented in `NONCONFORMANT.md`: both-negative GW and GH allocate nothing, since a negative width cannot be indexed.
5. Fixed: `is_unit` fails closed when `unitsEnd` is below `units`.
6. Fixed: the dead `N > 0x0fffffff` test is removed.
7. Fixed: the cell pass visits only `el < GW * GH`.
8. Kept: the four passes are correct; the slot's fuel is unjudged for a blocked entry.
Verdict after the fifth review: req1 `equal` on all 14 recordings. `map/build.sh` exit 0, last line `wrapped target/map-raw.wasm: 22060 -> 22060 bytes`; `tools/manifest.py check` exit 0.

## Typed access through `btm-abi`

The module's raw addresses and its copies of the memory helpers are gone: it reads and writes the shared memory through the records of
`../abi` (`btm-abi`), so a build of `map/` needs `abi/` beside it. No behaviour changed inside the contract, and no spec.
- `src/lib.rs` has the slots, `apply.rs` the events, `block.rs` the data words and the map with its cells, units and features, `claim.rs`
  which unit holds which cell, `buckets.rs` the grid, `pass_map.rs` the pass maps and their refreshes, `build.rs` and `passbuild.rs` the
  full build, `site.rs` the placement tests and heights, `reclaim.rs` the reclaim pick, and `import.rs` the imports and effects.
- The pass values of `passbuild.rs` are an enum, `Pass`, and `buildtest/` uses it too.
- `Game`'s map fields are read once in a call of `Apply`. The old code read them again before each rebuild and report. `Emit` can
  deliver within the call, to los_radar and pathfinding only, and neither writes the map's size, its sea level, or where its cells, units and
  features are.
- Outside the contract: a structure with a null `Unit.def` holds no cells and doesn't open its yard, `CanPlaceFootprintAt` is 0 for a unit
  without a type, a holder with a null `Unit.player` isn't remote, and a unit off the map isn't filed when there is no off-map bucket. The
  module read from or wrote to the start of the block before.
- `IsPadSlotFree` walks the cargo by hand, because the iterator of the other chains costs it one more fuel a call.
- Not judged by the gate yet. It was compared with the module before the change on random calls of all 17 slots: the results, the imports
  with what they were given, the block at every `Emit` and at the end of the call are the same.
