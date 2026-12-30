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
`sh mission/build.sh` exits 0 (checked on the last commit), last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21043 -> 19865 bytes`. Two builds of the same
source in two directories (`/tmp/r1`, `/tmp/r2`, each with `abi/`, `tools/` and `core/src/play/routes_gen.rs` beside the crate) are byte for byte equal
(sha256 b6fc4b83…deb8, 21252 bytes, the module of the second review's submission). `wasm_fuel.py --check` and `wasm_nan.py --check` pass. The module is 21 KB against the entry's provisional
7000 (K9, not judged).

## Where the spec or kit was unclear
See `NONCONFORMANT.md` for each choice. In short: K4 and K5 (the results the spec gives, which differ from the reference in the frontend scenarios), the address
kind of `Game.options` (the core stores a block offset; the module takes a value as one, and a table that would end outside the memory as null), the schema name that is never written, the
16-schema limit, and the order of file reads in a load.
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
