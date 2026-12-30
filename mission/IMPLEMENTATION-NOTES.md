# mission module

The module of `specs/mission.md` at `interfaces-v270`: the 12 queries it had, and the seven setup slots (`SetMissionType`, `LoadCampaign`,
`LoadMissionByName`, `RefreshMapList`, `SelectMission`, `SelectSchema`, `SetMissionUnitPosition`), 19 exports in all, with the imports of the kit's entry.
The 15 engine slots stay out. `build.sh` builds it with rustc and `ld-wrap.sh`, runs the kit's canonical-NaN and fuel passes, drops the custom `name`
section (`wasm-tools strip --delete "^name$"`, the producers section stays), checks that every import survived, embeds the manifest and runs the NaN check.

## Source
- `lib.rs`: the data words, the typed queries (through `btm-abi`) and the exports; the setup exports call `setup.rs`.
- `mem.rs`, `rec.rs`: unaligned access to the block and the record's offsets (from `layout.json`), texts and the file names of the slots.
- `imp.rs`: the imports. `tdf.rs`: the TDF reading, in place on the file's buffer (comments blanked, grammar checked once, lookups by the same
  tokenizer, no tree), `atoi` and `atof`. `load.rs`: the load, the schema choice and the tables. `setup.rs`: the slots.
- Each setup slot takes one 1280-byte `SimAlloc` for its paths, `TdfFile`, params and find record (the stack is 4096 bytes) and frees it before it returns;
  the module keeps no static state.

## Verdicts, in order
1. req1: `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route, budgets not judged).
2. After the second review: see "Second review" below; verdict of its submission: req1 `equal` on both recordings (21252 bytes, sha256 b6fc4b83…deb8).

No recording holds a call of a setup slot (K1), so the verdict says nothing about them. I tested them in the core: the old native loader's unit tests
(a skirmish load of a hand-written map, a campaign load, the unnumbered start positions, a failed load) now run against the module through its slots
in `core/src/play/eslots_mission.rs`, and pass, as does a test of `RefreshMapList` and the options' players.

## Build
`sh mission/build.sh` exits 0 (checked on the last commit), last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 27572 -> 26126 bytes` (module 27684 bytes, sha256 fab1c842…). Two builds of the same
source in two directories (`/work` and a `git worktree` of the commit) are byte for byte equal. `wasm_fuel.py --check` and `wasm_nan.py --check` pass. The module is 27.7 KB against the entry's provisional
`size_budget` of 7000; the entry is blocked, so the size budget (and the fuel budget) is not judged (ABI 4.2).

## Where the spec or kit was unclear
See `NONCONFORMANT.md` for each choice. In short: K4 and K5 (the results the spec gives, which differ from the reference in the frontend scenarios), the address
kind of `Game.options` (a linear address; a table that would end outside the memory is taken as null), the schema name that is never written, and the order of file reads in a load.
The spec says `LoadMissionByName` for a name at "Loading the mission" starts `DeleteConditions` with 0 when there is no object; the module does that.

## Second review (answers)
1. Fixed: `options_table` treats a value whose table (10 slots of 24 bytes from `base + v`) would end beyond the memory (`memory.size`) as null: no trap. Recorded in NONCONFORMANT.md.
2. Fixed: `each_schema` walks the header once, taking `Schema 0`, `Schema 1`, ... as they come; a record met before its turn (out of order) makes one more pass, so a header in order costs one pass per name (at most 4), linear. No storage, no cap on the count.
3. Not changed. The spec (section 5) points to `files-gate.md` for `atof`, and the module's reading is exact for every short decimal (up to 19 digits and a power of ten to 22), which is what a map holds; no kit data holds a map, so it is unproven. Porting the vectors' scanner needs the 80-bit power tables, which this round was told not to touch ("change nothing else"). Differences are only for 16 or more significant digits or a power of ten above 22.
4. Fixed: the redundant `fill` after `SimAlloc` of the record and the dead null checks of `SimAlloc` results are gone (the `fill`s of a record that is loaded again stay: the memory isn't fresh then).
5. Fixed: the sizes and hashes above.
6. Fixed in the core: `free_tables` frees only the units table; the strings are inside it (spec, "Loading the mission", "Units").
Checks: `build.sh` exit 0 (last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21043 -> 19865 bytes`); two builds in two directories are byte for byte equal; `tools/manifest.py check` exit 0; core clippy with -D warnings clean; core unit tests pass (151 passed, 0 failed).

## Update to the v270 spec (this round)
- `spec-mission` (the v270 pin) is merged into `impl/mission`; `origin/main` was already an ancestor (the remote path isn't reachable from here, so it could not be fetched again).
- `LoadCampaign` loads the campaign file into the record's `list` with `TdfFile_LoadFile` (after `TdfFile_Destruct` of the old one when `campaign` isn't empty) and leaves it; `SetMissionType`'s freeing destroys it. `SelectMission` and the type-1 loads read mission record *n* with a write of 0 into `list`'s current word, `TdfFile_SelectRecord` of `MISSION<n>` and `TdfRecord_GetFieldString`; the module no longer reads the campaign file itself.
- `SelectSchema` on a caller's file (`load.rs`, `choose_schema_parsed`): reads `type`, the `specials` children (`TdfFile_SelectRecordAt`) and `specialwhat` through the imports, writes `Schema <n>` into `schema`, and leaves the chosen record current (0 for none).
- `Game.options` is read as a linear address. Manifest: `fuel_budget` 4000000 and the two new imports; `build.sh` checks that they survive.
- Build: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 22025 -> 20729 bytes` (module 22065 bytes, sha256 ca769c9b…eec9b6). Two builds in two directories (`/tmp/r1`, `/tmp/r2`) are byte for byte equal.
- Verdict: req1 `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route; budgets, scenarios not judged). No recording holds a setup slot, so the new paths are tested only by the core's unit tests (`eslots_mission`).

## Third review (answers) and the phase 1 spec commit
`spec-mission` (answers a phase 1 review: K11 to K13, the search calls, the schema step sequence, unit `y`) is merged; `origin/main` is an ancestor. The spec's diff changes nothing the module did not already do (`FindFirst` recursive flag 1, `FindNext` stops after -1, `mapList` holds the first name and `mapCount` 1, the first `GetMissionUnit` read holds the unsnapped `y`).
1. Fixed. `each_schema` is gone. One walk of the header (`Doc::header_walk`) keeps a table of `Schema 0` to `Schema 31` (the first record of each number); both `choose_schema` (own reading) and `choose_schema_parsed` stop at the first missing number. `[1]` gives 0 and `[0,2]` uses `Schema 0` only. The limit of 32 schemas is in NONCONFORMANT.md.
2. Fixed. Fuel is 1 per function entry and per loop iteration, so the cost was byte-at-a-time loops repeated in about 20 passes. Now: comments blanked and the text scanned eight bytes a step (`find`), `GlobalHeader` found during the validation pass, one walk of the header gives the header keys and, per schema, its `type` and the bodies of `specials`, `units` and `features`, and the selection reads the table instead of walking again. Measured with `__fuel_get` on synthetic maps of 210 KB (4 or 7 schemas, 150-byte units, and dense 10-byte units): `LoadMissionByName` 5.58 M before, now 1.06 to 1.46 M; `RefreshMapList` 6.88 M before, now 1.66 to 2.18 M (budget 4000000). Differential test of the old and the new module on 2400 mutated small maps (both `LoadMissionByName` and `RefreshMapList`): identical record, tables, names and imports, but for the maps where the old one never ended.
3. Left, as directed (players module and spec change in their own pull requests). The two core tests that fail here, `skirmish_setup` and `the_same_events_well_formed_are_taken`, are the same two as before (147 passed, 2 failed); they pass on main.
4. Done where the spec allows: the weighing selects `GlobalHeader` once and writes its handle at the start of later steps (one handle saved per step; NONCONFORMANT.md). What remains: a Network schema costs 1 + 1 (`specials`) + one per child of `specials`, so a map whose Network schemas hold more than about 30 `specials` children in all (e.g. three schemas of 10 start positions) passes 32 in the weighing of a caller's file, and the type-1 `LoadMissionByName` walk holds `n + 3` handles (K12: at most 29 missions). Both are K7 and need an ABI change (a call that frees a handle).
5. Fixed: the load's `TdfFile` is a 12-byte array on the module's stack.
6. Fixed: `SelectMission` and `LoadMissionByName` return 0 before any import for a record with no campaign or not of type 1 (K7 says "no import", not "no `TdfFile_*` import").
7. Fixed in the core (`machine.rs`): the caller's file of `SelectSchema` is adopted also when the module is already on the stack.
8. Fixed in the core: an engine call that fails in `with_list_record` and `list_string` now sets the run's fatal error instead of reading as a missing record. The re-select from the root for each index is the spec's own way to read mission record *n* ("To read mission record *n*"), so `campaign_count` is O(n²) in lookups; a campaign has at most 25 missions. Not changed.
9. Answered: the entry is blocked, its `size_budget` of 7000 is provisional and not judged (ABI 4.2); the module is 23 KB.

Checks on the last commit: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 23183 -> 21893 bytes`; two builds in two directories (`/work` and a `git worktree` of the commit) are byte for byte equal (sha256 f9f77453…8576); `python3 -I tools/manifest.py check` exit 0; core `cargo clippy --target x86_64-unknown-linux-musl --locked --all-targets -- -D warnings` clean; core unit tests 147 passed, 2 failed (the two above, finding 3).
Verdict: req2 `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route; budgets and scenarios not judged).

## Fourth review (answers)
1. Fixed. No cap on the schema count: `Schemas::new` counts the `Schema <n>` records of the header (`Doc::count_schemas`) and allocates a table of that many entries (an allocation of the block, freed before the slot returns); the run 0, 1, 2, ... cannot be longer than the count. Both the own reading and the caller's file take every schema; a test in `tools/hosttest/fuel.js` loads a map whose `Network 1` is `Schema 40` (result 1).
2. Fixed. `num.rs` is the kit's rule for `atof` (25 digits, 80-bit products, the tables of `bitexact_tables.py` in `pow10.rs`, rule R rounding, denormals); `atoi_core.rs` is `atoi`. `tools/hosttest` (`cargo run --release -- /data/runtime/vectors`) compiles both files unchanged and runs every record: `double_text.bin` 3203 records, 0 differing; `atoi.bin` 6703 records, 0 differing.
3. Fixed. Each step of the choice on a caller's file writes 0, selects `GlobalHeader`, then `Schema <n>`, as the spec lists; the saved handle is gone.
4. Fixed as far as the spec allows. `RefreshMapList` already stops at the first usable map, but it must read and check as TDF every map before it (a file that doesn't parse ends the game, and the module cannot know that without reading it). The schema pass of a map is now skipped when a cheap test finds no text `network ` in the header (same result). Fuel of the walk (`tools/hosttest/fuel.js`, node host, synthetic 210 KB maps with 9-byte unit lines): 649,017 for each map passed over (787,000 without the cheap test); with one usable 210 KB map after 0, 1, 2 and 3 such maps passed over, `RefreshMapList` costs 2.23 M, 2.87 M, 3.52 M and 4.17 M. Three maps of that size ahead of a large usable one pass the 4 M budget; the budget is not judged for the blocked entry. `size_budget` is not judged either (module 27684 bytes against 7000).
5. Fixed: the pattern is `Maps\*.ota`.
6. Fixed: `NO_HEADER` is shared, one `write_numbered` writes `Schema <n>` and `MISSION<n>`, and `outweighs` holds the weighing test.
7. Fixed: the stale notes are updated (the 32-schema limit, the offset of `Game.options` and the old sizes are gone).

Verdict: req1 `equal` on both recordings (sha256 fab1c842…, 27684 bytes; recordings route, budgets, digest and scenarios not judged). Two builds in two directories are byte for byte equal.

Checks: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 27572 -> 26126 bytes`; `python3 -I tools/manifest.py check` exit 0; core `cargo clippy --target x86_64-unknown-linux-musl --locked --all-targets -- -D warnings` clean; core unit tests 147 passed, 2 failed (`eslots_players::tests::skirmish_setup`, `malformed_test::the_same_events_well_formed_are_taken`; the merge of `origin/main` brought `specs/players.md` only, and these two fail in this checkout with the module just built).
