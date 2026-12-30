# mission module

The module of `specs/mission.md` at `interfaces-v268`: the 12 queries it had, and the seven setup slots (`SetMissionType`, `LoadCampaign`,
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
1. req1: `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route, budgets not judged). 21440 bytes.

No recording holds a call of a setup slot (K1), so the verdict says nothing about them. I tested them in the core: the old native loader's unit tests
(a skirmish load of a hand-written map, a campaign load, the unnumbered start positions, a failed load) now run against the module through its slots
in `core/src/play/eslots_mission.rs`, and pass, as does a test of `RefreshMapList` and the options' players.

## Build
`sh mission/build.sh` exits 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21182 -> 20006 bytes`. Two builds of the same
source in two directories (`/tmp/r1`, `/tmp/r2`, each with `abi/`, `tools/` and `core/src/play/routes_gen.rs` beside the crate) are byte for byte equal
(sha256 385992e6…8279, the module submitted as req1). `wasm_fuel.py --check` and `wasm_nan.py --check` pass. The module is 21 KB against the entry's provisional
7000 (K9, not judged).

## Where the spec or kit was unclear
See `NONCONFORMANT.md` for each choice. In short: K4 and K5 (the results the spec gives, which differ from the reference in the frontend scenarios), the address
kind of `Game.options` (the core stores a block offset; the module takes a value below the block base as one), the schema name that is never written, the
16-schema limit, and the order of file reads in a load.
The spec says `LoadMissionByName` for a name at "Loading the mission" starts `DeleteConditions` with 0 when there is no object; the module does that.
