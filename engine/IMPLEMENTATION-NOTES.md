# engine implementation notes

## What was built

`src/lib.rs`: a `no_std` Rust module following `specs/engine.md`: the 73 slots of `EngineEntries` (`GameRand`, `RandomInt`, `SimAlloc`,
`SimFree`, `SimRealloc`, `LoadAlloc`, `RecordSimEvent`, `SimCaptureAlloc`, the 22 network stubs, `LoadBegin`, `LoadEnd`, the 26 world view slots and the 13 parser slots, `TdfFile_SelectRecordAt` last, then `Setup` and `Next`), the data words
`g_game`, `g_simGlobals`, `g_blockBase`, the three `engine_host` imports (`Fail`, `Log`, `TestMode`) and the two `files` imports (`LengthByName`, `ReadAt`, made in `TdfFile_LoadFile` only). `build.sh` links at data base
163840 and table base 16 with the stack after the data, wraps the NaNs (`tools/wasm_nan.py`), meters (`tools/wasm_fuel.py`), embeds
`manifest.json` (the kit's entry named `engine` less its placement: `data_base`, `table_base`, `blocked`, which `core/manifest.json` holds
as for every module) and ends with the `--check` of the canonical-NaN pass. The module does no float arithmetic.

The module keeps everything in the block: the streams at 0x10 and 0x14 (stepped by `GameRand` only), the generator's word in
`SimGlobals.g_randomSeed`, the load words at 0x20 to 0x28, the queue and the arena at the offsets the host wrote at 0x2c and 0x30.
The sizes of the queue and the arena are the head's words 0x34 and 0x38 when they are not 0 (btm's own: `specs/engine.md`, section 3, "Larger sizes"). With an extension (word 0x3c) a chunk that is neither live nor free stands for what lies between the block and it, so the walk of `defrag` still goes from chunk to chunk.
The allocator uses the head's own words 0x00 (the bump offset, 0 until the first call), 0x04 (the head of the list of large free
chunks), 0x08 (1 after a merging pass until the next free) and 0x0c (the block offset of the first chunk), 128 lists of free chunks of
one size each (from 24 to 1040 bytes) in the 512 bytes at block offset 64, the live map after them, and a header of 16
bytes before each allocation: the chunk's size, the size last asked for, a tag that holds the chunk's address while the chunk is live,
and the next free chunk. The live map has a bit for every 8 bytes of the block (1/64 of the block size, 4 MiB of a block of
268435456 bytes), set while a live allocation's address is there. An address is live when its bit is set: `free` and `realloc` first check
that the address is 8-byte aligned, above the map and below the bump offset, and then also that the chunk's tag and size are sane, so that a
header the caller has written over is left alone. An extension has a map of its own, a bit for every 8 of the bytes after its header, at the start of those bytes; its chunks start after it (rounded up to 8), and the filler chunk before them covers it too, so `defrag` passes over it. So the map costs nothing without an extension and nothing for the gap before one, and the extension serves 1/64 less than its size (the core makes it that much larger). A bit of the extension is set only while its allocation is live, and the bump offset never goes back below the extension's first chunk once past it, so the map is 0 whenever the extension holds nothing; like the block's map it relies on the host giving zeroed memory. The chunk before the bump offset goes back
to it when freed; other free chunks stay on their lists; when a request finds no room, one pass merges every run of neighbouring free chunks (and returns the last to the bump offset) and the request is tried again; when it still finds none, it takes the smallest chunk of the 128 lists that is larger than it asks for. A realloc grows a chunk in place when it is the last one.

## The world views (section 4.9)

The 26 slots after `LoadEnd` read the block through the offsets of the table in 4.9 (constants `G_*`, `P_*`, `U_*`, `C_*` at the head of the section) and write only the buffers their arguments point to; none allocates or keeps a word; the only import called is `TestMode`, by `SharingEnabled` when the network flag is clear (specs/engine.md 4.9 says "calls no import" for the slots yet its own `SharingEnabled` text needs `TestMode`; module-abi 19 lists it as an import). A block offset is turned into an address with `g_blockBase` (`at`), the game and globals records come from `g_game` and `g_simGlobals`; floats (`Wind`, `Tide`, the ten of `TypeInfo`, `buildLeft`, `extraction`) are copied as words or loaded and returned as `f32` with no arithmetic, so the NaN pass wraps nothing in them. The slot bodies have no loop but `SharingEnabled`'s player scan, `TypeInfo`'s ten-word copy, `LineOfSight`'s and `TerrainPass`'s, so each costs the fuel prologue and a few loads.

- `UnitState` writes `PathUnitState` as 6 fields: the heading as 16 bits, not the two bytes after it. `player` is the player's index from `Unit.player`'s block offset, 0 when it is 0.
- `IsPlaying` and `Seen` and `InBounds` and `Pass` follow 4.9 to the letter, `Seen` and `Pass` reading no bound (their cells are in the contract).
- `MoveClass`: 0 when the index is outside 0 to 31 or the record's `name` word is 0.
- `LineOfSight`: both end cells and every cell crossed must be in the class's pass map and have a value of at least 1; the crossings are decided with integers (the k-th column line at t = (2k - 1) / (2 nx), the j-th row line at (2j - 1) / (2 ny)), a tie being the corner, where the two side cells are tested and the walk goes on diagonally.
- `TerrainPass`: the footprint value of `specs/map.md` with the cell's pass value taken from the terrain and the features alone (`Cell.feature` rules of "The feature tests", sea level and the class's `PassMap` limits, slope `(high - low) mod 256`). The class's footprint is the `PassMap`'s `footprintX`/`footprintZ`, its limits the record's own bytes.

## Setup and Next (engine.md 4.11, 4.12)

- `src/scenario.rs`: the reader and checker of parts P1 to P9, pure (no import, no allocation); it fills a `State` of plain numbers that lives in the
  block at `alloc::SETUP_AT` (see `NONCONFORMANT.md`). Whole-file checks (P7) run over the line numbers and the few facts the script lines leave in fixed arrays.
- `src/plan.rs`: `Next`, pure over an `Env` (allocation, writes, `Game.width/height/poolCount`). It numbers the rows of N3, writes batches as N4 says,
  reads word 0 at the start of a call and keeps the class count, the running count of classes present, the four region sizes and its allocations in
  `State.plan`. The entry and slot positions are hard-coded from `kit:wasm/modules.json` (the native test checks them by name).
- `src/setup.rs`: the two slots, the seat written to `Game.localPlayer` and `Game.playerIndex`, the refusal word at the scratch base.
- `TdfFile_SelectRecordAt` in `tdf.rs`.
- `hosttest/` (not part of the module's build; it has its own `Cargo.toml` and `Cargo.lock` copied from core's): `cargo run --offline --release` runs the
  reader and the plan over every `parse`, `plan`, `plan-list` call of `reference/core/engine_setup.json` (573 calls), the plan with caps 44, 100, 484 and 327680.
  Result on the last commit: `ok 573 bad 0`.

## Build

`sh build.sh` in /work/engine: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 62300 -> 60670 bytes`
(the `--check` that follows it prints nothing when the file keeps the rule). The manifest is the kit's entry less `data_base`, `table_base` and `blocked`.

## Unclear in specs/engine.md

- Where the game record lies. The spec gives the globals record, the queue and the arena to the host's `SimAlloc` calls, and says the
  module's allocator owns every address of the block above the head, so the game record (which `g_game` names and which is in the
  block) can only be one more `SimAlloc` of the host. The core allocates it first.
- The 128 lists of free chunks, the live map and the block's first bytes: the spec says the space above the head is the allocator's, and the
  words 0x00 to 0x0c are its own. The module takes the first 512 bytes above the head for its lists and 1/64 of the block for its map, which is
  capacity that "a size from 0 to the block's size" does not count; no size is given as the largest that must fit.
- Liveness is "a fact about the calls the module has answered, not about the bytes at the address": the module keeps it in the live map, which
  no caller writes. (It was in the tag of the chunk's header alone, which the bytes of an allocation can imitate.)
- `RecordSimEvent` with `kind` 0: queued like any kind of 1 to 35 (4.6 and `record_event_kind_zero`); round 5 removed the early return the first rounds had (review finding 1). Only 24 and above 35 are ignored.
- A `Fail` message of the load region: `load_data: the region is full` and `load_data: LoadAlloc outside a load`, from the text of
  section 13; the spec says the kit's `host` vectors judge them.

## After the review of the first session

- Fragmentation (review 4): `alloc` runs `defrag` once when no free chunk and no bump space holds a request; a block with room in pieces now holds what it has room for. Other calls are as before. The large list is still scanned linearly per miss (first fit); that cost is the module's own and not judged.
- `LoadBegin`'s volatile read of `KEEP` (review 11) kept the table import and the element segment that ABI 9.1 requires. The `#[used]` static `TABLE_IMPORT` in `lib.rs` does so now, with no read in a slot; the built module has both, and the fuel pass takes it.

## Unclear in specs/engine.md (the world views)

- `SharingEnabled` in a replay: 4.9 and `world_scalars` give 0 with a type 3 player in a replay, which holds only when `TestMode` answers 0 there; the spec does not say what the mode of a recording's replay is. The core answers 0 for the world view fixtures.
- Which `Player.type` a "remote slot" is: 3, as the spec says, whether or not the slot is active (the spec marks it Unrecorded).
- Whether `IsPlaying` and `PlayerInfo` take a player of 10 (the eleven allied bytes include 10): both are given 0 to 9 only.
- `UnitState`'s two bytes after the heading: "which the slot does not write", so the slot writes two bytes there not at all; the native code wrote a whole word.
- `MoveClass`'s "unused" (a `name` of 0) and the exact reading of `LineOfSight`'s corner rule and `TerrainPass`'s feature test have no vector; see the core's NONCONFORMANT.md.
- 4.9 says the walk and `UnitSlot` take a unit that is a record of the table; `NextUnit(0)` is 280 here (no test against 0), where the old native walk kept 0 at 0.

## Round 3

`terrain_cell` reads `seaLevel` as a byte; `pass_map` answers 0 for a class outside the 32 records (`InBounds`, `Pass`, `LineOfSight`, `TerrainPass` then answer 0); `TerrainPass` reads only the footprint once a cell is not open. `sh build.sh` exits 0 (last line: `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 13805 -> 13805 bytes`).

Round 4: `sh build.sh` exits 0 on the last commit; its last line is `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 13805 -> 13805 bytes`. Unclear in the spec: 4.9 says the slots call no import while `SharingEnabled` needs `TestMode`.

## The parsers (section 4.10, round 1)

The 12 slots after the world views: `BuildDataPath`, the four `TdfFile_*`, the three `TdfRecord_*` and the four GAF slots. The module keeps nothing between calls but the block.

- **Records.** A TDF record is one allocation of the block (`alloc`): first child (word 0), next sibling (4), first field (8), parent (12), last child (16), name length (20), then the name and a 0.
  A field is an allocation of its own: next field, name length, value length, then the two texts each with a 0. The parent and last-child words only serve the reading (the reading is a loop, not a
  recursion, so a deep file costs no stack) and the free (`free_tree` walks down to a leaf, frees its fields and itself and goes on to the next sibling or back up). A file's bytes are one allocation, freed
  when the parse is over. **The core reads words 0 and 4 of a record** (and nothing else): the replay of the `host` group numbers the records of a parse (`rec#N`, the order of the file) by walking
  first child and next sibling from the new root, since a value must name them as the reference does. No answer depends on it.
- **Fields.** `keep_field` follows the rule of 4.10: the fields are kept in a list; a name with no field of its name without case is appended; the same spelling as the first field of its group replaces that
  field (a new node in the same place, the old freed); another spelling is put before the first of the group. A lookup takes the first field of the list whose name equals the key without case, which is the first of its group.
- **The text.** Comments are blanked in place first (`//` to the line feed, `/* ... */` with its line feeds, an unclosed `/*` to the end), then the items are read as the table says. A `}` in the root and the end of the
  text in the root end the reading. Errors: the four causes of 4.10 whose text the kit does not store are `Record name - ']' not found`, `Record - '{' not found`, `Data field - ';' not found` and `Unexpected end of file`
  (the first, `Data field - '=' not found`, is the kit's). The message is built in an allocation (a path can be 65536 bytes).
- **Numbers.** `atoi` wraps in 32 bits. The double is read as the nearest of the text when the digits (19 at most) fit 53 bits and the power of ten is at most 22 (both factors exact, one rounding), which holds
  for every value the kit stores; beyond that the powers are applied one step at a time (Unrecorded, not the nearest). The exponent is read; `inf` and `nan` are words, 0.
- **GAF.** `load_check` refuses an address that is not 0 and not in `[base, base + fill)` with `load_data: <hex> is not a load address`, the fill mark being the head's word at 0x24. A cursor whose animation is dropped
  keeps its frame index (the spec says it is the frame count: Unrecorded; the index is kept as the host's earlier native code kept it, so no trace changes).

## Build (parsers)

`sh build.sh` in /work/engine on the last commit: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 24711 -> 24161 bytes` (the `--check` prints nothing).
The module is 70 exports; `manifest.json` is the kit's entry less its placement (`python3 -I ../tools/manifest.py compare /data/wasm/modules.json` shows no difference of the `engine` entry).

## Unclear in specs/engine.md (the parsers)

- The index of a cursor whose animation was dropped (Q14 says "Unrecorded"): kept.
- An address exactly at the fill mark: refused (`a >= base + fill`), as the text "from its base to its base plus the fill mark" reads.
- The four parse errors whose cause text is Unrecorded: chosen as above.
- 4.10 says the slots call no import but `files.*` and `Fail`, yet `Log` is called with every `Fail` as before (a diagnostic).
- How the host numbers a replay's records (`rec#N`) from the module's records: the spec leaves the record's layout to the module, and the core gate's value names records by file order, so the host must walk the tree;
  see "Records" above and `core/SPEC-QUESTIONS.md`.

## Round 2

`keep_field` links through `link` in all three branches and links nothing when `alloc` gives 0 (review finding 6; the answers do not change: `alloc` ends the run first). `sh build.sh` in /work/engine on the last commit: exit status 0, last line
`wrapped target/wasm32-unknown-unknown/release/engine.wasm: 24711 -> 24161 bytes`.

## Round 3

`keep_field`: the dead `new != 0` guards are removed (review finding 6; `alloc` ends the run first). `sh build.sh` in /work/engine on the last commit: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 24708 -> 24158 bytes`.

Round 4: the module is unchanged. `sh build.sh` in /work/engine on the last commit: exit 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 24708 -> 24158 bytes`. Nothing new was unclear in specs/engine.md.

## Typed access through `btm-abi`

The module's raw addresses and its copies of the memory helpers are gone: it reads and writes the shared memory through the records of
`../abi` (`btm-abi`), so a build of `engine/` needs `abi/` beside it. The sections above name functions and constants of the module as it
was before (`G_*`, `at`, `defrag`, `keep_field`, `free_tree`); what they say of the behaviour and of the bytes in the block still holds.

- `src/lib.rs` has the panic handler and the table import, `block.rs` the data words and the block's head, `alloc.rs` the allocator
  (`defrag` is `merge_free`), `random.rs`, `load.rs`, `events.rs` and `network.rs` the slots of 4.1, 4.2 and 4.6 to 4.8, `fail.rs` the end of
  a run, `world.rs` and `sight.rs` the world views, `text.rs`, `tdf.rs`, `number.rs` and `gaf.rs` the parsers.
- The records of a parse are linked by linear addresses (`Link`), not by block offsets, as the host reads them.
- `fail` never returns: the code after a `Fail`, which the host never came back to, is gone, and a trap stands in its place.
- No behaviour changed inside the contract, and no spec. Outside it: `Allied` answers 0 for a `to` above 10, where it read the byte after
  the array before, and a panic traps, where it looped for ever.
- Not judged by the gate yet. It was compared with the module before the change on 400,000 random slot calls: the results, the imports
  with what they were given, the messages of `Fail`, the shared memory at each `Fail` and `ReadAt` and at the end of the call, and the first and
  last bytes of the load region are the same. An allocator call came after up to 50 random calls, and a parser call after the parse of a random text.

- 4.11 does not say whether the 511-byte line cut counts the LF, whether `char 0` is a byte or a refused number, or what an `F1` key is: see `NONCONFORMANT.md`.
- 4.12 N5 names no place for the module's own state in the block; and 4.12's "changes the block only to keep how far the plan has gone" is narrower than the
  allocations N5 asks for (the kit's wording gap that N5 itself notes).
- The head's words 0x40 to 0x23f are the allocator's free lists; the setup area follows them (`NONCONFORMANT.md`).

## Round 2

`sh build.sh` in /work/engine on the last commit: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 62300 -> 60670 bytes`.
`hosttest/Cargo.toml` has `license = "MIT"` now (the licence job refused it).

## Round 3 (third session)

- The module gate cannot judge the engine module alone: ozgb/byte-tactics-moddable#2036.

## Round 4

`sh build.sh` in /work/engine: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 62300 -> 60670 bytes`. The module is unchanged. Review finding 9 (`player0.` with an empty field falls to the unknown-key arm) is answered: `Setup` stays as it is; the line is unjudged.

## Round 5
No change to the engine module. `sh build.sh`: exit 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 62300 -> 60670 bytes`.
