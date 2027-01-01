# engine

## 1. Role

The engine module answers, for the other modules, the engine services whose state lives in the state block: the
three random words, the allocators of the block and of the load region, the sim event queue and its radar arena,
and the `network` group, which a lockstep engine answers with a stub. It also answers the two world views, `econworld`
and `pathworld`, through which economy and pathfinding read the match: the players, the unit table, the map and the
visibility grid (section 4.9), but for three calls that stay the host's; and the text and frame parsers: the TDF reader,
the frame tables and sequence cursors of the animations, and the building of a data path (section 4.10). It implements no subsystem and plays no part
of the tick of its own. The host answers every other service (`kit:docs/module-abi.md`, section 9.3, "Who answers a
service") and the three world view calls (`kit:docs/module-abi.md`, section 9.2, "A world view answered by a module").

The module also decides the setup of a match. Its `Setup` slot reads and checks a scenario text, keeps its match keys and writes the local player; its `Next` slot then hands the host, batch by batch, the slot calls of the other modules that the setup and the match load make, with their arguments, and the host makes them (sections 4.11 and 4.12). Both slots are called by the host only.

## 2. Interface

### Slots (`kit:interfaces/engine.h`, version 1.5)

The slots are the 73 members of `EngineEntries`, in the header's order. The host calls `LoadBegin` and `LoadEnd`
itself; it defines every other slot as the answer to the import of the same name (`kit:docs/module-abi.md`,
section 19, "How the others reach it").

| Slot | Answers | Kinds |
| --- | --- | --- |
| `GameRand` | `services.GameRand` | `[int] -> int` |
| `RandomInt` | `services.RandomInt` | `[int] -> int` |
| `SimAlloc` | `services.SimAlloc`, and `services.SimAllocTagged` with its size (the tag is dropped) | `[int] -> linear` |
| `SimFree` | `services.SimFree` | `[linear] -> void` |
| `SimRealloc` | `services.SimRealloc` | `[linear, int] -> linear` |
| `LoadAlloc` | `services.LoadAlloc` | `[int] -> linear` |
| `RecordSimEvent` | `services.RecordSimEvent` | `[int, int, linear, int] -> void` |
| `SimCaptureAlloc` | `services.SimCaptureAlloc` | `[int, linear] -> linear` |
| the 22 of `NetworkSeam`, in the order of `kit:interfaces/network.h` | the `network` import of the same name | the kinds of `signatures.network` of `kit:wasm/modules.json` |
| `LoadBegin`, `LoadEnd` | no import: called by the host only | `[int] -> void` |
| the 14 of `econworld` but `Emit`, in the order of `EconomyWorldView` of `kit:interfaces/economy.h` | the `econworld` import of the same name; `Tick`, `FirstUnit`, `LastUnit` and `NextUnit` answer the `pathworld` import of the name too | the kinds of the world view rows of the table under "Slot kinds" below |
| the 12 of `pathworld` that `econworld` has not, in the order of `PathWorldView` of `kit:interfaces/pathfinding.h` | the `pathworld` import of the same name | the kinds of the world view rows of the table under "Slot kinds" below |
| the 13 parser slots, in the order of `kit:interfaces/services.h` | the `services` import of the same name | the kinds of the parser rows of the table under "Slot kinds" below |
| `Setup`, `Next` | no import: called by the host only | `[linear, int, int] -> int` and `[linear, int] -> int` |

The 22 network slots are `BroadcastPlayerInfo`, `SendNewUnit`, `SendBuilderLink`, `SendUnitKilled`, `SendUnitDamage`,
`SendAttach`, `SendOwnershipTransfer`, `SendActivateFlags`, `SendWeaponFire`, `SendWeaponFireAt`,
`SendProjectileDetonated`, `SendFeatureHit`, `SendFeatureKilled`, `SendFeatureBurning`, `SendFeatureReclaimed`,
`SendScriptCall`, `SendScriptCallByName`, `SendShareMetal`, `SendShareEnergy`, `SendShareMapInfo`,
`BroadcastPlayerEconomy` and `SendUnitStates`.

The 26 world view slots, after `LoadEnd`, are `Tick`, `Difficulty`, `SharingEnabled`, `Wind`, `Tide`, `PlayerInfo`, `Allied`,
`FirstUnit`, `LastUnit`, `NextUnit`, `UnitSlot`, `UnitInfo`, `TypeInfo`, `CellMetal` (the 14 of `econworld`), then
`SearchStepLimit`, `PlayerCount`, `IsPlaying`, `UnitsPerPlayer`, `UnitState`, `MoveClass`, `InBounds`, `Pass`, `SeenSize`,
`Seen`, `LineOfSight` and `TerrainPass` (the 12 of `pathworld`). The other four calls of `pathworld` (`Tick`, `FirstUnit`,
`LastUnit`, `NextUnit`) are the four slots both groups share. The host calls a slot of the 26 by its export name, like any
other slot: only the first 32 slots have an entry in the module's table (`kit:docs/module-abi.md`, section 2.3).

The 13 parser slots, after the world view slots, are `BuildDataPath`, `TdfFile_Construct`, `TdfFile_Destruct`, `TdfFile_LoadFile`,
`TdfFile_SelectRecord`, `TdfRecord_GetFieldInt`, `TdfRecord_GetFieldDouble`, `TdfRecord_GetFieldString`, `GetGafFrame`,
`InitGafSequence`, `StepGafSequence`, `GetGafSequenceFrame` and `TdfFile_SelectRecordAt`. A slot's arguments are those of the import of the same name
(`kit:docs/module-abi.md`, section 9.3), but that the first argument of the three `TdfRecord_*` slots is the address of the record where the import's is a
handle: the host turns the handle into the address, and the handles of a file's two record words into addresses and back, around the slot
(section 4.10, "Records and handles").

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the entry, and the module must match it exactly (ABI 9.1). In full:

- `name` `engine`, `interface` `engine`. The entry named `engine` is this module; the key `engine` of other entries
  names slots a module leaves to the host (`kit:docs/module-abi.md`, section 4.2).
- `exports`, the 73 slots of the table above in this order: `GameRand`, `RandomInt`, `SimAlloc`, `SimFree`,
  `SimRealloc`, `LoadAlloc`, `RecordSimEvent`, `SimCaptureAlloc`, the 22 network slots, `LoadBegin`, `LoadEnd`, the 26 world
  view slots in the order above, the 13 parser slots in the order above, `Setup` and `Next`.
- `data`: `g_game`, `g_simGlobals`, `g_blockBase` (ABI 8.2). No `g_extTdf`, no `g_region`.
- `majors`: `engine` 1, `engine_host` 1, `files` 3, `econworld` 5 and `pathworld` 4: a host refuses a module built for another major of any of them.
- `data_base` 163840 (0x28000) and `table_base` 16: the first entry of the manifest. `layout` 1. `blocked`: the
  repository builds no engine module, so the entry is judged by a core that embeds the module and by
  `check-module` (ABI 19, "The in-repo game").
- No `publishes`, no `engine` key, no `fuel_budget`, no `size_budget`: a blocked entry is judged without budgets
  (ABI 11.3).
- Slot kinds: for the services slots the table above; for the world view slots the nine rows of the first table below that follow the network rows (a unit, a movement class and a unit type are `int`: a block offset or a number); for the parser slots the rows of the second table below; and for the network slots, the first rows of the first table, with `block` for a `Unit*`, `Player*`, `Projectile*`, `UnitWeaponSlot*` or `WeaponDef*` argument,
  `linear` for a `Vec3*` or a text, `f32` for an amount, `int` for the rest:

| Slot | Kinds |
| --- | --- |
| `BroadcastPlayerInfo` | `[] -> void` |
| `SendNewUnit`, `SendActivateFlags`, `BroadcastPlayerEconomy`, `SendUnitStates` | `[block] -> void` |
| `SendBuilderLink`, `SendOwnershipTransfer`, `SendProjectileDetonated` | `[block, block] -> void` |
| `SendUnitKilled` | `[block, int, int, int] -> void` |
| `SendUnitDamage` | `[block, block, int, int, int] -> void` |
| `SendAttach` | `[block, block, int, int] -> void` |
| `SendWeaponFire` | `[block, block, block, linear, linear] -> void` |
| `SendWeaponFireAt` | `[int, linear, linear] -> void` |
| `SendFeatureHit`, `SendFeatureReclaimed` | `[block, int, int] -> void` |
| `SendFeatureKilled`, `SendFeatureBurning`, `SendShareMapInfo` | `[int, int] -> void` |
| `SendScriptCall` | `[block, int, int, int, int, int, int] -> int` |
| `SendScriptCallByName` | `[block, linear, int, int, int, int, int] -> int` |
| `SendShareMetal`, `SendShareEnergy` | `[int, int, f32] -> void` |
| `Tick`, `Difficulty`, `SharingEnabled`, `SearchStepLimit`, `PlayerCount`, `UnitsPerPlayer` | `[] -> int` |
| `Wind`, `Tide` | `[] -> f32` |
| `FirstUnit`, `LastUnit`, `NextUnit`, `UnitSlot`, `IsPlaying`, `MoveClass` | `[int] -> int` |
| `Allied`, `CellMetal` | `[int, int] -> int` |
| `InBounds`, `Pass`, `Seen`, `TerrainPass` | `[int, int, int] -> int` |
| `LineOfSight` | `[int, int, int, int, int] -> int` |
| `PlayerInfo`, `TypeInfo` | `[int, linear] -> void` |
| `UnitInfo`, `UnitState` | `[int, linear] -> int` |
| `SeenSize` | `[linear, linear] -> void` |

The parser slots (an address of the module's memory, of a record or of load data is `linear`; a `char*` text is `linear`):

| Slot | Kinds |
| --- | --- |
| `BuildDataPath` | `[linear, linear, linear, linear] -> linear` |
| `TdfFile_Construct`, `TdfFile_Destruct` | `[linear] -> void` |
| `TdfFile_LoadFile`, `TdfFile_SelectRecord` | `[linear, linear] -> int` |
| `TdfFile_SelectRecordAt` | `[linear, int] -> int` |
| `TdfRecord_GetFieldInt` | `[linear, linear, int] -> int` |
| `TdfRecord_GetFieldDouble` | `[linear, linear, f64] -> f64` |
| `TdfRecord_GetFieldString` | `[linear, linear, linear, int, linear] -> int` |
| `GetGafFrame` | `[linear, int] -> linear` |
| `InitGafSequence` | `[linear, linear, int] -> void` |
| `StepGafSequence` | `[linear] -> int` |
| `GetGafSequenceFrame` | `[linear] -> linear` |

- Imports of `engine_host`, every one listed and nothing else of that group (besides `env.memory`, `env.__indirect_function_table` and the two `files` imports below the table):

| Import | Kinds | Used for |
| --- | --- | --- |
| `engine_host.Fail` | `[linear, int] -> void` | ending the run with a message, given as an address and a length in bytes, no NUL |
| `engine_host.Log` | `[linear, int] -> void` | a diagnostic line, given the same way; nothing a run does depends on it |
| `engine_host.TestMode` | `[] -> int` | the mode of the run: 1 in a test-mode run, 0 in a live run, the same answer for the whole run, since a run's mode never changes (`kit:interfaces/engine.h`; `kit:docs/core-gate.md`, the `events` group, whose `mode` call a vector gives once, as its first) |

  The module imports all three (ABI 9.1: the lists are exact); what it writes with `Log`, and when, is free, and no verdict reads it. It has no `services`,
  clock, random source or network import, and of the `files` group only these two (`kit:docs/module-abi.md`, section 19, "What it imports"), which it
  makes in `TdfFile_LoadFile` alone (section 4.10) and which the host answers under the checks and with the answers it gives any module:

| Import | Kinds | Used for |
| --- | --- | --- |
| `files.LengthByName` | `[linear] -> int` | the size in bytes of the file a path names, 0 when it has none or it is empty |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` | the bytes of a file, given the path, the buffer, the position and the size, answering the buffer, or 0 when it reads none |
- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`. The
  entry has no `fuel_budget`, so the host never sets the counter (`specs/engine-core-transition.md`, section 5,
  "Fuel") and no budget is judged.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3). The only float arithmetic it does is the reading of a text as a double (section 4.10),
  and the slots that take an `f32` (the two share slots) ignore it, while `Wind` and `Tide` return one they only copy and `TdfRecord_GetFieldDouble` returns the default it is given as it got it (Unrecorded for a NaN default); its build still runs the kit's canonical-NaN pass, or one written
  from the rule, and last the pass's `--check` on the module as it ships (`specs/TEMPLATE.md`, section 2, "NaNs",
  gives the tool, its exit status and why the order of the two passes does not matter). The engine's loader refuses a
  module that breaks the rule (`specs/engine-core.md`, section 4.9).

### Arguments outside the block

- **`RecordSimEvent`'s array:** `count` unsigned 32-bit words at the address, read when `count` is above 0.
- **`SimCaptureAlloc`'s offset:** the address of one 32-bit word the call writes.
- **`SendScriptCallByName`'s text:** a NUL-terminated string the slot never reads.
- **`engine_host` messages:** `length` bytes of the module's memory with no NUL.
- **The parsers' texts:** a path, a key, a name, a default and the `dir`, `name` and `ext` of `BuildDataPath` are NUL-terminated strings of the module's memory
  (`ext` and a default may be null; a null path, key, record name, `dir` or `name` is outside the contract); the host has checked each lies in the memory, ends before its end and is at most 65536 bytes (`kit:docs/module-abi.md`, section 13).
- **A file's layout:** `TdfFileLayout` (`kit:interfaces/services.h`), three 32-bit words in the module's memory: `root` at 0, `current` at 4 and `flags` at 8. `root` and
  `current` hold the address of a record or 0.
- **`Setup`'s scenario:** `len` bytes at the address, which is the base of the scratch area (`kit:docs/module-abi.md`, section 2.1), with no NUL, read once; `len` is at most 327680 (4.11).
- **`Next`'s buffer:** `cap` bytes at the base of the scratch area: word 0 is read, the records from byte 4 are written (4.12); `cap` is from 44 to 327680.
- **`TdfRecord_GetFieldString`'s `dst`:** `size` bytes of the module's memory, `size` at least 1 (the host refuses a smaller one).
- **`BuildDataPath`'s buffer:** the first argument: room for the longest path the three strings can build (the host has checked it).
- **A GAF cursor:** 12 bytes of the module's memory at a non-null address (section 4.10, "The GAF services"); **a frame table or an animation:** an address of the load region (section 4.10).
- **The world view slots' buffers:** `PlayerInfo`, `UnitInfo`, `TypeInfo` and `UnitState` write the 36, 60, 44 and 24 bytes of
  `EconPlayerInfo`, `EconUnitInfo`, `EconTypeInfo` and `PathUnitState` at the address they are given (the headers' layouts,
  `kit:interfaces/economy.h` and `kit:interfaces/pathfinding.h`: every member a 32-bit word, but the 16-bit coordinates and
  heading of `PathUnitState`, which the interface passage of `specs/pathfinding.md` lays out, with the two bytes after the heading,
  which the slot does not write); `SeenSize` writes the two words
  its arguments point to.

### Events

None. The module records no sim event kind of its own: it stores the events other modules record
(`kit:docs/sim-events.md`, "The queue").

## 3. State

Section 12 of `kit:docs/module-abi.md` holds for the module with no exception: everything it keeps from one call to
the next is in the state block, which a capture carries. Its own memory holds no state that outlives a call.

### The block's head

The head is the first 64 bytes of the block, and `kit:docs/module-abi.md`, section 19, "The block's head", gives every
word of it: the word of the main stream at 0x10 and of the load stream at 0x14 (the host seeds them, `GameRand` steps them),
the block size at 0x18 (the host writes it, "The block size" there), the load words at 0x20, 0x24 and 0x28, and the block
offsets of the queue and the arena at 0x2c and 0x30 (the host writes them). The module reads the words the host writes and
never writes them; it never seeds or resets a stream word; it never writes 0x1c, and reads it only to answer `SearchStepLimit`
(4.9; `kit:docs/module-abi.md`, section 19, the row of 0x1c). The words 0x00 to 0x0c are its
own, and a new block starts with them at 0. The three load words are the module's, and a host that loads the module keeps
them through the drop of a match's block (section 19, "What it keeps").

The word of the generator of `RandomInt` is `SimGlobals.g_randomSeed` (`kit:layout.json`, offset 48172 of the record whose
address the 4-byte location of the data word `g_simGlobals` holds, `kit:docs/module-abi.md`, section 8.2), not a word of the head;
a call of `RandomInt` with that address 0 is outside the contract.

### The queue and the arena

The host allocates both in each block through the module's `SimAlloc` and writes their block offsets at 0x2c and 0x30
before the first call that can record an event or take a snapshot (`kit:docs/module-abi.md`, section 19, "The queue and
the arena"). The module never allocates, moves or frees them, and a call of `SimFree` or `SimRealloc` with the address of either is outside the contract. While a word is 0 the block has none (4.6 and 4.7).

- **The queue** is the layout of section 19 and `kit:docs/sim-events.md`, "The queue": `head`, `tail`, `dropped` and `reserved`
  as four 32-bit words, then the ring of 4096 `SimEvent` records of 32 bytes. The module writes records, `tail` and `dropped`,
  and never `head` or `reserved`.
- **The arena** is the layout of section 19: a header of four words, `used` and `dropped` the first two, then 2097152 bytes.
  An offset `SimCaptureAlloc` writes counts from the first byte after the header. The module writes the header and the
  snapshot bytes. The host empties the arena as section 19 says.

### Larger sizes (btm's own)

Three head words that the kit leaves unused let the host give a match a larger queue and arena, and a block that goes on elsewhere (`specs/engine-play.md`, section 4.14). The host
writes them, and the module only reads them:

| Word | Holds | 0 means |
| --- | --- | --- |
| 0x34 | the queue's records, a power of two | 4096 |
| 0x38 | the arena's bytes after its header, a multiple of 8 | 2097152 |
| 0x3c | the block offset of the block's extension, a multiple of 16 at or above the word at 0x18 | no extension |

Where this spec says 4096 records or 2097152 bytes of the arena, a word that is not 0 takes that number's place, in the ring's indices too. The
offsets at 0x2c and 0x30 may then name memory after the block. The host leaves the three words 0 in every match without a mod that raises the unit
limit, so the module there does what the kit says.

**The extension** is memory after the block that `SimAlloc` and `SimRealloc` take from when the block has no room. Its first 16 bytes are a header
whose first word, which the host writes, is the number of bytes after it. An allocation lies wholly in the block or wholly in the extension, and its
offset still counts from the block's base. How much of the extension the module takes for records of its own, as of the block (4.3), is the
module's own; the host's header word counts all of it. With an extension:

- a request fails (4.3) only when neither can hold it, and a size up to the larger of the two is in the contract;
- the last 16 bytes of the block's size may stay unused;
- an address in the extension after its header is inside the block for `SimFree` and `SimRealloc`, and one between the block and the extension is not;
- the message of a request that fails names the block's own size, as without one;
- where the spec of any module says that a record lies inside the block, or tests an offset against `block_max`, a record that lies wholly in the
  extension after its header is inside too. A match plays the same whichever of the two holds a record.

### The tick counter

A record carries the tick counter, `Game.ticks` (`kit:layout.json`, offset 232007 of the game record, a 32-bit word at an
odd offset): the record whose address the 4-byte location of the data word `g_game` holds, read at the moment of the call. When that
address is 0 the counter reads 0.

### The load region

The region is `load_data` of the manifest: base 269484032 (0x10100000) and 67108864 bytes (`kit:docs/module-abi.md`,
section 2.1). The module reads and writes its bytes by address; it keeps no state of it but the three load words.

### The setup

`Setup` keeps the match keys of 4.11 (part P9) in the block, in words of the module's own part of the block (it allocates nothing, and no page of the kit gives an offset or a size for them; whether the block's hash rows see them is a gap of the kit, so where they lie and how many bytes they take are the module's), and writes `Game.localPlayer` and `Game.playerIndex` (`kit:layout.json`: the 8-bit fields at offsets 10818 and 10819 of the game record, the record whose address the 4-byte location of the data word `g_game` holds). `Next` keeps how far the plan has gone, the results it was given (the class count, the count of the movement classes present, the four region sizes) and the allocations it made for the plan (4.12), in the block. Nothing is kept outside the block, so a capture of the block carries the setup (section 12 of the ABI holds).

### Parsed files

The records of a TDF file, and the text of a file while it is being read, are allocations of the block, made and freed as `SimAlloc` and `SimFree` do
(4.3 and 4.4: where they lie, how many there are, how much space they take and which free space serves them are the module's own and are not judged; the outcome of a block that cannot hold a large file is Unrecorded). They stay until a `TdfFile_Destruct` or a later
`TdfFile_LoadFile` of the same file frees them, across calls and ticks, and a capture of the block carries them. The module keeps nothing else of a file: the layout is the caller's, and a
record is known by its address. A file that no `TdfFile_Destruct` unloads leaves its records allocated, which nothing judges
(`kit:docs/module-abi.md`, section 9.3, "The parsers in the engine module"). The frame tables and cursors of the GAF slots are not the module's state: the tables are load data, and a
cursor is 12 bytes of the caller's memory.

## 4. Behaviour

Within one call only the order of import calls is observable. The block writes are compared at the end of the call, so
the order they are listed in carries no meaning. The module makes no import call except `engine_host.Fail`,
`Log` and `TestMode`, and, in `TdfFile_LoadFile` only, `files.LengthByName` and `files.ReadAt` (4.10; their order and number of calls are Unrecorded). A call that ends the run with `Fail` does not return to the module; what the module wrote before
it is not judged.

Every size, count and address argument is an unsigned 32-bit value unless a slot says otherwise. In `LoadAlloc` a size is rounded up to a multiple of 8 as a
number, not in 32 bits: the rounding does not wrap, so a size near 4294967295 stays above any region. The ranges below are the
contract: an argument outside a range a slot states is outside it, and no module and no vector passes one.

### 4.1 `GameRand(stream)`

`stream` is 0 (the main stream, `RAND_STREAM_MAIN`) or 1 (the load stream). The word of the stream at the head (0x10 or
0x14) becomes the next word of section 5, and the result is the draw of section 5.

The shuffle of a range (`specs/engine-core.md`, section 5) is the core's: each of its draws is a `GameRand` draw of section 5
of this spec, and the module has no shuffle slot.

Any other `stream` is a malformed argument (`kit:docs/module-abi.md`, section 9.3): the result is 0 and no word changes.
No module and no vector passes one.

### 4.2 `RandomInt(range)`

`range` is a signed 32-bit value. With a range below 2 the result is 0 and the generator's word is left as it is.
Otherwise the word `SimGlobals.g_randomSeed` becomes the next word of section 5 and the result is the draw of section 5,
which is below `range`.

### 4.3 `SimAlloc(size)`

The result is the address (the block's base, the data word `g_blockBase`, plus a block offset) of `size` bytes of the
block, 8-byte aligned and all 0, which no other live allocation overlaps and which stay until they are freed, across
ticks. A size of 0 is allocated like any small size: it returns a new address that is never null, which `SimFree` takes
back. Which free space of the block serves the call is the module's own (`specs/engine-core.md`, section 3, "Pointers are IDs").

**Capacity.** The block's space for allocations is the space inside the block above its head (the first 64 bytes), up to the block's size
(the word at 0x18). A size from 0 to the block's size is in the contract. How much space an allocation takes besides its size, which
free space serves a call and where an allocation lies are the module's own and are not judged, as the allocator's words at 0x00 to 0x0c
are not. A request the block cannot hold ends the run without a trap:
`Fail` with the message of `kit:docs/module-abi.md`, section 13, "The sim block runs out", whose `size` is the word at 0x18 and
whose `ceiling` is `block_max` of the manifest, 268435456; both are printed in decimal.

### 4.4 `SimFree(address)`

- A null address changes nothing.
- An address inside the block that is not a live allocation (never returned by `SimAlloc` or `SimRealloc`, or already
  returned) changes nothing and does not trap. Live is a fact about the calls the module has answered, not about the
  bytes at the address, which are the caller's.
- An address that is not null and not inside the block (below the block's base or at or above its base plus its size) is
  refused: `Fail` with the text of section 13 for `SimFree`'s pointer outside the sim block, the whole text from `import SimFree: ` on.
- Otherwise the allocation is returned to the block. Its bytes are free to be reused; the next allocation of them is zeroed
  again.

### 4.5 `SimRealloc(address, size)`

| `address` | `size` | Result |
| --- | --- | --- |
| null | any | as `SimAlloc(size)` (4.3), a size of 0 included |
| not null, outside the block | any | `Fail` with the text of section 13 for `SimRealloc`'s pointer outside the sim block, from `import SimRealloc: ` on |
| inside the block, not live | any | 0, and nothing changes (`kit:docs/module-abi.md`, section 9.3, "A malformed argument") |
| live | 0 | the allocation is freed as `SimFree` frees it (4.4); the result is 0 |
| live | above 0 | the address of the resized allocation, 8-byte aligned, which may differ from `address` |

For a live allocation and a size above 0: the bytes up to the smaller of the old and the new size are kept; those past the
old size (the size the allocation was last asked for, not the space it holds) are 0; and when the result differs from
`address`, `address` is returned to the block as `SimFree` returns it. The new size is then the size the allocation
holds for a later call. A size from 0 to the block's size, as in 4.3, is in the contract; one of those the block cannot hold ends the run as in 4.3.

### 4.6 `RecordSimEvent(kind, flags, args, count)`

The call changes nothing, and the host never sees an event, in these cases:

- `kind` (unsigned, so 4294967295 is above 35) is 24 or above 35, which are no `SimEventKind` of `kit:interfaces/sim_events.h` (`record_event_kind`, `record_event_kind_24`);
- `count` is above 0 and `args` is null.

A kind of 1 to 23 or of 25 to 35 and kind 0 (`SIM_EVENT_NONE`) are queued alike (`record_event_kind_zero`: kind 0 with one argument, 5, is recorded as any kind is).

When the word at 0x2c is 0 the block has no queue: in a test-mode run (`engine_host.TestMode`) the call ends the run with
`Fail` and the message of section 19, "What each slot does", for a block with no queue; in a live run it returns at once and
counts nothing.

`count` from 0 to 12 is in the contract (an event of 12 arguments is two records). The event is recorded as `kit:docs/sim-events.md`, "The record" and "The queue", say, and as section 5 states it:
it needs `max(1, ceil(count / 6))` records. When the queue has room (`tail` - `head` + the records the event needs is at most
4096) the records are written at ring indices `tail` mod 4096 and the next ones, and `tail` grows by the number of records.
When it has not, nothing of the event is written and the call asks `engine_host.TestMode`:

| Mode | Result |
| --- | --- |
| test (1) | `Fail` with the message section 19 gives for a full queue |
| live (0) | `dropped` grows by 1 and the call returns |

The buffer's size is checked by the host before the call (`kit:docs/module-abi.md`, section 13, "the buffer runs past the
module memory").

### 4.7 `SimCaptureAlloc(bytes, offset)`

`bytes` from 0 to 2097152 is in the contract.

- A null `offset` gives the result 0 and writes nothing; this is checked first, before the arena's word.
- When the word at 0x30 is 0 the block has no arena: in a test-mode run the call ends the run with `Fail` and the message of
  section 19 for a block with no arena; in a live run it returns 0 and writes nothing.
- Otherwise the size is `bytes` rounded up to a multiple of 8. When `used` plus that size is at most 2097152, the call zeroes
  the size's bytes at the arena's offset `used`, writes `used` to the word at `offset`, adds the size to `used`, and returns the
  address of the first of those bytes: the block's base plus the arena's block offset plus 16 plus the old `used`. The arena's
  third and fourth header words are the module's own (section 19), and the head words 0x34 to 0x3c are left as they are ("Larger sizes" of section 3 reads them).
- When it does not fit, nothing is reserved and the call asks `engine_host.TestMode`: in a test-mode run it ends the run with
  `Fail` and the message section 19 gives for a full arena; in a live run it adds 1 to the arena's `dropped`, writes nothing and
  returns 0.

A size of 0 reserves nothing and returns the address at `used`.

### 4.8 The load: `LoadBegin`, `LoadEnd`, `LoadAlloc`

`LoadBegin(kind)` and `LoadEnd(kind)` take an `EngineLoadKind` (`kit:interfaces/engine.h`): 0 the process-start load, 1 a match load,
2 a reload. The host calls them where `kit:docs/module-abi.md`, section 18.4, opens and closes a bracket.

- `LoadBegin(kind)`: when the depth word is 0, `kind` is 1 and the mark is above 0 (a process-start load has closed), the fill mark
  takes the mark's value; with a mark of 0 it is left as it is. Then the depth grows by 1.
- `LoadEnd(kind)`: the depth falls by 1; when it has become 0 and `kind` is 0, the mark takes the fill mark's value. A call at
  depth 0 changes nothing.
- `LoadAlloc(size)`: at depth 0 it ends the run with `Fail` and the text of section 13 for a `LoadAlloc` outside a load. Otherwise the allocation's
  size is `size` rounded up to a multiple of 8, and 8 when that is 0. When the fill mark plus that size exceeds 67108864, the call ends
  the run with `Fail` and the text of section 13 for a full region. Otherwise it zeroes the allocation's bytes at the region's offset equal to
  the fill mark, adds the size to the fill mark and returns the region's base plus the old fill mark. The bytes of the region the
  module has not allocated are not touched. Any `size` from 0 to 4294967295 is in the contract (the kit's vectors give 2147483647 and 4294967295, which the region
  cannot hold): a size the region cannot hold, 4294967295 included, is full.

Each time the outermost bracket of kind 0 closes the mark is taken again; `LoadEnd` acts on the `kind` it is given, and a `kind` different
from its `LoadBegin`'s, or a `kind` other than 0, 1 or 2, is outside the contract. The module reads the load words from the block at each call, so a block restored from a
capture holds whatever those words were in the capture. The fill mark starts at 0, so the first allocation of a process, the class word table the host writes through this slot inside a
bracket it opened before, lies at the region's base (`kit:docs/module-abi.md`, section 18.4). Brackets of different kinds nest in any
order.

### 4.9 The world views

The 26 world view slots of section 2 answer the imports of the same name of the two world views of the kit: `econworld`,
the `EconomyWorldView` of `kit:interfaces/economy.h` (major 5), and `pathworld`, the `PathWorldView` of
`kit:interfaces/pathfinding.h` (major 4), in the sense of `kit:docs/module-abi.md`, sections 4.2, 9.2 ("A world view answered
by a module") and 19. Economy and pathfinding call them; to those modules nothing changes but who answers.

Three calls are not the module's: `econworld.Emit`, which publishes through the routes, and `pathworld.BeginSearch` and
`pathworld.EndSearch`, which deliver a pending inbox and call the map module. The host answers them, and the module has no slot
of those names. `Tick`, `FirstUnit`, `LastUnit` and `NextUnit` are calls of both groups with the same kinds and the same
behaviour, so each is one slot that answers both. A later major of either header that changes one of the four splits its slot
into two (`kit:docs/module-abi.md`, section 19); this spec is written for the majors of section 8.

**What every one of the 26 slots does.** It reads the state block, writes nothing but what its arguments point to (the buffers
of section 2), keeps nothing from one call to the next, calls no import and never refuses or ends the run: the host's checks of an
argument come before the slot runs (`kit:docs/module-abi.md`, section 9.2). An argument outside the ranges the importing modules
use (`specs/economy.md`, `specs/pathfinding.md`) is outside the contract: a player outside 0 to 9 for a call that takes
one, a unit that is not the block offset of a record of the unit table, a class that is not the block offset of one of the 32
movement class records, a cell a call does not say it takes, a class index below 0 or above 31, a `Seen` cell outside the visibility grid, a `UnitInfo` or `UnitState` of the record one past the unit table (what `NextUnit` of the last player's last slot gives). The slots read the records below, as `kit:layout.json` places
them (a field's offset in its record, and for a bit its place in the word):

| Record | Field | Offset | Type |
| --- | --- | --- | --- |
| `Game` | `players` (10 `Player` records of 331 bytes) | 7011 | |
| | `numPlayers` | 10812 | u16 |
| | `netGameFlags` | 10820 | u8 |
| | `width`, `height` | 82483, 82487 | i32 |
| | `tidal` | 82535 | f32 |
| | `visibilityMask` | 82547 | block offset of u16 entries |
| | `cells` | 82567 | block offset of `Cell` records of 13 bytes |
| | `unitsPerPlayer` | 82767 | u16 |
| | `units` | 82775 | block offset of the first `Unit` record |
| | `unitDefCount` | 82831 | i32 |
| | `defs` | 82843 | block offset of `UnitDef` records of 585 bytes |
| | `windStrength` | 229086 | f32 |
| | `difficulty` | 229102 | i32 |
| | `ticks` | 232007 | i32 |
| `Player` | `active` | 0 | i32 |
| | `info` | 39 | block offset of a `PlayerInfo` |
| | `unitsBegin`, `unitsEnd` | 103, 107 | block offsets of `Unit` records |
| | `type`, `index` | 115, 326 | u8 |
| | `allied` | 264 | 11 bytes |
| | `unitsCreated` | 320 | i32 |
| | `unitCount` | 324 | u16 |
| | `flags` | 329 | u16 |
| `PlayerInfo` | `kind` | 148 | u8 |
| | `shareMetal`, `shareEnergy`, `shareMapping` | 151, bits 1, 2 and 5 | |
| `Unit` (280 bytes) | `motion` | 0 | block offset of a `UnitMotion` |
| | `extraction` | 88 | 32 bits |
| | `heading` | 102 | i16 |
| | `cell`, `footprint` | 118, 126 | two i16 (x, y) |
| | `player` | 150 | block offset of a `Player` |
| | `script` | 154 | block offset, 0 for none |
| | `unitDefIndex` | 166 | u16 |
| | `workTime` | 176 | i32 |
| | `playerIndex` | 255 | u8 |
| | `buildLeft` | 260 | 32 bits |
| | `activateFlags` | 270 | u8 |
| | `flags` | 272 | u32 |
| `UnitMotion` | `movementClass` | 4 | block offset of a movement class record |
| `UnitDef` | `energymake`, `energyuse`, `metalmake`, `extractsMetal`, `windgenerator`, `tidalgenerator`, `cloakcost`, `cloakcostmoving`, `energystorage`, `metalstorage` | 450 to 486, 4 apart | f32 |
| | `makesMetal` | 557 | u8 |
| `Cell` | `metal` | 7 | u8 |
| `MovementClass` (16 bytes) | `name` | 0 | 32 bits |
| | `footprintX`, `footprintZ` | 4, 6 | i16 |
| `SimGlobals` | `g_movementClasses` (32 `MovementClass` records) | 676 | |
| | `g_passMaps` (32 `PassMap` records of 32 bytes: `width` at 16, `height` at 20, `cells` at 24, a block offset of u32 words) | 48188 | |

`Game` is the record `g_game` addresses and `SimGlobals` the one `g_simGlobals` addresses (section 3): those two data words hold linear addresses.
Every other reference between records (a `Ref` field, a unit, a class) is a block offset, counted from the block's base, the data word `g_blockBase`
(`kit:docs/module-abi.md`, section 8.2), so reading one means adding the base. A "unit" the world view
passes and returns is the block offset of its `Unit` record, 0 for none; slot *k* of the table is the record at `Game.units` +
280 *k*, slot 0 included. A movement class is the block offset of its `MovementClass` record, and its *index* is that offset minus
the block offset of the first record of `g_movementClasses`, divided by 16; the class's pass map is record *index* of `g_passMaps`.

**The unit walk: `FirstUnit(player)`, `LastUnit(player)`, `NextUnit(unit)`** (both groups). `FirstUnit` returns `Player.unitsBegin`
and `LastUnit` `Player.unitsEnd` of player `player`, each as it is: the offsets of the player's first and last slot, both
slots of the player's range (`specs/players.md`). `NextUnit` returns `unit` + 280, the record after it in the table, with no test
against the end of the player's range: after a player's last slot it is the next player's first, which the walk neither skips nor
wraps. A caller that walks stops when it has seen `LastUnit`. A unit removed between two calls changes nothing of what `NextUnit` gives, and
`UnitInfo` of its slot answers 0 (below).

**`econworld`.**

- **`Tick()`** returns `Game.ticks` as an unsigned word, for `pathworld.Tick` too.
- **`Difficulty()`** returns `Game.difficulty`. **`Wind()`** returns `Game.windStrength` and **`Tide()`** `Game.tidal`, each as the
  float it holds, bit for bit. (Every recording holds +0.0 for both; the vector `world_scalars` judges nonzero words.)
- **`SharingEnabled()`** returns 1 when bit 0 of `Game.netGameFlags` is set, or when the run is a test-mode run (`engine_host.TestMode`
  returns 1) whose scenario has a remote slot (`kit:docs/scenario-format.md`, section 3.4), and 0 otherwise. The reading here is that a remote slot is one of the ten player records with `Player.type` 3, active or not; the kit does not say it (Unrecorded). A live run with a remote player and bit 0 clear is Unrecorded (a test-mode run with a remote slot is judged by the `play` traces of the scenarios with one); the vector `world_scalars` judges a replay with bit 0 clear, which gives 0.
- **`PlayerInfo(player, out)`** fills `EconPlayerInfo` from the record of the player: `active` is `Player.active` as it is, `controller`
  `Player.type` and `index` `Player.index`. With *i* the record `Player.info` names (0 for none, which makes the next four 0):
  `human` is 1 when `PlayerInfo.kind` of *i* is 1; `shareMetal`, `shareEnergy` and `shareMapping` are its bits 1, 2 and 5 of the byte at 151.
  `inGame` is 1 when `Player.unitCount` is not 0 or `Player.unitsCreated` is 0, and 0 otherwise; `storage` is bit 0 of `Player.flags`.
- **`Allied(from, to)`** returns 1 when byte `to` (0 to 10, the eleven bytes of the field) of `Player.allied` of player `from` is not 0, else 0.
- **`UnitSlot(unit)`** returns (`unit` − `Game.units`) divided by 280, as a signed int, and −1 when that isn't a whole number, so an offset
  inside a record is no unit's slot (ozgb/btm#25; economy refuses it: `specs/economy.md`, "Refused events"). No recording has such an offset.
- **`UnitInfo(unit, out)`** fills `EconUnitInfo` from the record, whether or not the unit is in play: `player` is `Unit.playerIndex`; `type`
  `Unit.unitDefIndex`; `structure` bit 29 of `Unit.flags`; `active` bit 0 of `Unit.activateFlags`; `cloakOn` bit 11 of `Unit.flags` (the bit
  that `Unit.cloakOn` is); `cloakBlocked` bit 12; `moving` 1 when bit 2 or bit 3 of `Unit.flags` is set (`kit:layout.json` names those two bits `unknown_110_2`, so the kit does not define them; the vector `world_unit_info` judges the reading, bit 2 alone and bit 3 alone; the bit 16 that the layout calls `moved` is not read); `workTime` `Unit.workTime` read as unsigned; `buildLeft` and `extraction` the two words as they are;
  `cellX`, `cellY`, `footprintX` and `footprintY` the four 16-bit values of `Unit.cell` and `Unit.footprint`, sign-extended;
  `hasScript` 1 when `Unit.script` is not 0. It returns 1 when bit 28 of `Unit.flags` is set (the unit is in play) and 0 otherwise. A
  slot no unit occupies has `Unit.flags` 0 and every field but `playerIndex` 0, and the recordings show it: result 0, `player` the
  slot's and every other member 0 (`i econworld.UnitInfo Unit#254 = 0`, then `o uinfo (1,0,0,0,0,0,0,0,f32:0x00000000,f32:0x00000000,0,0,0,0,0)`).
  The vector `world_unit_info` judges every member of the answer for a unit no longer in play: the words are filled though the result is 0.
- **`TypeInfo(type, out)`** fills `EconTypeInfo` with the ten floats of element `type` of `Game.defs` (`energymake`, `energyuse`, `metalmake`,
  `extractsMetal`, `windgenerator`, `tidalgenerator`, `cloakcost`, `cloakcostmoving`, `energystorage`, `metalstorage`, in that order), as they
  are, then `makesMetal` as an int. A `type` from 0 to `Game.unitDefCount` − 1 is the contract.
- **`CellMetal(x, y)`** returns `Cell.metal` of cell *y* × `Game.width` + *x* of `Game.cells`, as an unsigned byte, when 0 ≤ *x* < `Game.width` and
  0 ≤ *y* < `Game.height`, and −1 otherwise (`specs/los_radar.md`, `GetMapCell`).

**`pathworld`.**

- **`SearchStepLimit()`** returns the word at 0x1c of the block's head, unsigned: the search steps per tick the match sets
  (`kit:docs/scenario-format.md`, the key `search_steps` and the `search` console command, which the host writes there whenever the setup or the
  command sets it; the slot reads the word at each call), or 0 for none. Every recording holds 0, and the vector `path_search_steps` judges a nonzero word.
- **`PlayerCount()`** returns `Game.numPlayers` and **`UnitsPerPlayer()`** `Game.unitsPerPlayer`, each as an unsigned 16-bit value.
- **`IsPlaying(player)`** says whether the player is in the match and plays: it returns 1 when 0 ≤ `player` < 10 (signed), `Player.active` is not 0, `Player.type` is 1, 2 or 3 and `Player.index` is not
  10, and 0 otherwise, for any `player`.
- **`UnitState(unit, out)`** answers whether the slot's unit has a movement class, from its definition, motion and class alone, not from bit 28 of
  `Unit.flags` as `UnitInfo` does (a removed unit that keeps them gives 1: `path_unit_state` judges it). It returns 0, writing nothing, when `Unit.unitDefIndex` is 0, or `Unit.motion` is 0, or the
  `UnitMotion.movementClass` of its record is 0. Otherwise it writes `PathUnitState` and returns 1: `player` is the index in `Game.players` of the
  record `Unit.player` names (its block offset minus the block offset of the first record of `Game.players`, divided by 331; 0 when `Unit.player` is 0); `cell` the two 16-bit values
  of `Unit.cell`; `heading` `Unit.heading` as unsigned 16 bits; `moveClass` the `UnitMotion.movementClass` offset; `footprintX` and
  `footprintY` the `MovementClass.footprintX` and `footprintZ` of that class, sign-extended to 32-bit words (half cells).
- **`MoveClass(index)`** returns the block offset of record `index` (0 to 31) of `g_movementClasses`, or 0 when the number is unused: the kit does not
  say what unused is, and the reading here is that the record's `name` word is 0 (Unrecorded).
  (The pathfinding module never calls it, and no vector judges it: its one reader is the HPA* pathfinder demo.)
- **`InBounds(class, x, y)`** and **`Pass(class, x, y)`** answer from the pass map of the class's index (the pass map words of `specs/map.md`): `InBounds` is 1 when *x* < `width` and *y* < `height` of that pass map, both compared as unsigned, and 0 otherwise; `Pass` is the 2-bit
  value of word `width` × ⌊*y* / 16⌋ + *x* of the map's `cells`, at bit 2 × (*y* mod 16), a result 0 to 3 (2 is never stored). Neither looks at
  the map's `defined`, and `Pass` is asked only for a cell inside the map.
- **`SeenSize(width, height)`** writes `Game.width` shifted right by 1 (arithmetic) to the word `width` points to and `Game.height` shifted
  right by 1 to the word `height` points to.
- **`Seen(player, x, y)`** returns 1 when bit `player` of u16 entry *y* × (`Game.width` >> 1) + *x* of `Game.visibilityMask` is set, else 0.
- **`LineOfSight`**, given a class and two cells (*x0*, *y0*) and (*x1*, *y1*), returns 1 when every cell the straight segment between the
  centres of the two cells crosses, both ends included, has a pass value of at least 1 (the 2-bit value of the map's words, as for `Pass`), and 0 otherwise; two equal cells make a segment
  of that one cell. Which cells the segment enters is decided exactly, with no rounding; a call with an end cell outside the class's pass map answers 0. Where it passes
  exactly through the corner shared by four cells, the two cells beside the corner that it does not enter must also have a pass value of at least 1, and the segment then goes on into the cell diagonally across, one of the cells it crosses. (The pathfinding module never calls it; the vector `path_los` judges it (`kit:docs/core-gate.md`, "The line of sight and terrain vectors"), and its one reader in the game is the HPA* pathfinder demo.)
- **`TerrainPass(class, x, y)`** returns 0 when the cell is outside the class's pass map (its *x* not below `width` or its *y* not below `height`, both unsigned), and otherwise the footprint value of the class at (*x*, *y*) as `specs/map.md`
  gives it, from the terrain and the features alone: each cell's pass value without its condition on a unit standing on the cell, from the cell,
  feature and class fields that `specs/map.md` names there (`Cell.high` at 5, `Cell.low` at 6, `Cell.feature` at 8, `Cell.offsetY` at 10 and
  `Cell.offsetX` at 11; `Game.features` at 82543, records of 256 bytes with the flags byte at 254, `Game.featureCount` at 82515 and `Game.seaLevel` at 82559; the
  class's limits in its `PassMap` record, `specs/map.md`), and bounded by `Game.width` and `Game.height` as that footprint value is. (The pathfinding
  module never calls it; the vector `path_terrain` judges it (`kit:docs/core-gate.md`, "The line of sight and terrain vectors"), and its one reader in the game is the HPA* pathfinder demo.)

### 4.10 The parsers

The 13 parser slots of section 2 answer the `services` imports of the same name (`kit:interfaces/services.h`), as `kit:docs/module-abi.md`, section 9.3,
"The parsers in the engine module", and section 19 say: the importers see the same names, kinds, majors and refusal texts whichever answers. The modules that import them are listed in `kit:wasm/modules.json`: `wind_meteors` (`BuildDataPath` and the seven TDF services), `weapons`, `features`, `los_radar`, and, for some of the TDF services, `players` and `mission`. The host's own checks of an import's arguments come before the slot (`kit:docs/module-abi.md`, section 19,
"How the others reach it"), so a slot never sees a string that runs past the memory, a buffer that does not fit or a cursor that runs past the end of the memory.
No parser slot calls an import but `files.LengthByName`, `files.ReadAt` and `engine_host.Fail`, and `Fail` only for the refusals named below.

**Records and handles.** A record, for the module, is the address of an allocation of the block that is not null; two live records have two addresses. The
host keeps the handles of `kit:docs/module-abi.md`, section 8.1: before a `TdfRecord_*` slot it checks the handle and passes the record's address as the first argument;
before `TdfFile_Destruct`, `TdfFile_LoadFile`, `TdfFile_SelectRecord` and `TdfFile_SelectRecordAt` it turns the handles in the layout's `root` and `current` words into addresses (`TdfFile_Construct` reads neither word), and after each of the four `TdfFile_*` slots it turns the addresses the slot left there into
handles; at `TdfFile_Destruct` it releases the handles of the file's records. So the module reads and writes addresses only, and a handle's number, the
table's size of 32 and the refusals of an unknown, a null and a stale handle (frozen `host` vectors `import_unknown_handle`, `import_null_handle`, `import_stale_handle`,
`handles_32` and `handles_full`) are the host's, and so is the refusal of a word of the layout that names no handle of the call: a `root` or `current` word that the module wrote (read as unsigned, and not 0, which is no root or no current record and is never refused) is refused by the slot it is given to, `TdfFile_Destruct`, `TdfFile_LoadFile`, `TdfFile_SelectRecord` or `TdfFile_SelectRecordAt`, as `unknown handle <n>` with n unsigned (`root` is checked before `current`, and the first refused word ends the call with its own number; the first of the four slots that a call gives a file of the engine's own leaves its words as they are, which `kit:docs/module-abi.md`, section 8.1, says of a 0 written in `current` and no vector judges for another word, and no vector judges the refusal at `TdfFile_Destruct` or two bad words; `tdf_root_unknown` for `TdfFile_SelectRecord`, `tdf_current_unknown` for `TdfFile_SelectRecordAt` and `tdf_load_root_unknown` for `TdfFile_LoadFile`, each with -3, which is `unknown handle 4294967293`). A `TdfRecord_*` slot is called with the address of a live record only: a read through the handle of a record of a destroyed file is refused by the host (`tdf_destruct`), and a read through the handle of a record that a second `TdfFile_LoadFile` freed is outside the contract (no module and no vector does it). A select
or a read on a file that has no root (never loaded, or unloaded) is outside the contract: no module and no vector does it.

#### `BuildDataPath(buffer, dir, name, ext)`

Writes into the buffer, with a 0 byte after it, the text `dir`, a backslash and `name`; then, when `ext` is neither null nor empty, cuts that text at its last full stop (when it has
one, whether it lies in `dir` or in `name`) and appends a full stop and `ext`. It returns `buffer`, and writes nothing past the 0 byte. A null `dir` or `name` is outside the contract (Unrecorded: no recording or vector passes one). No language directory is tried: the path is
the plain one in every run (`kit:docs/module-abi.md`, section 18.3, "The data language directory"). The calls never fail.

#### `TdfFile_Construct(file)`

Writes 0 to `root`, `current` and `flags` of the layout (the vectors write the words after it, not before: what a layout that held other words gets is Unrecorded).

#### `TdfFile_Destruct(file)`

Frees every record of the file (the root and all records inside it; only that freeing is judged; the allocation for the bytes `TdfFile_LoadFile` reads is not, and it is freed no later than this call), and writes 0 to `root`, `current` and `flags`. With a root of 0 it frees nothing and writes the same (Unrecorded: no vector destroys a file that was never loaded).

#### `TdfFile_LoadFile(file, path)`

1. Asks `files.LengthByName` for the size of the file `path` names, and returns 0, changing nothing of the file, when the size is 0 (no file has that name, or it is empty).
2. Otherwise reads the whole file with a `files.ReadAt` of that size from position 0 into a buffer it allocates (that it is one call is Unrecorded). When the read gives no buffer, the call returns 0 and changes nothing of the
   file (Unrecorded: no vector or recording has a file that has a size and cannot be read).
3. Reads the bytes as a TDF text (below). When it parses, the file's old records, if it had any, are freed, `root` becomes the address of the new root record, `current` becomes 0, `flags`
   becomes 0, and the call returns 1. `flags` is 0: no module reads that word (`kit:docs/module-abi.md`, section 9.3).
4. When it does not parse, the call ends the run with `Fail` and the text below.

Whatever the call allocates for the bytes is freed no later than the file's `TdfFile_Destruct` (`kit:docs/module-abi.md`, section 9.3); when, and how many allocations there are, is not judged. Only the freeing of the file's records is judged. A file the block cannot hold (the bytes, then the records) ends the run as 4.3 says for an allocation the block cannot hold.
A path is read as it is given (the `files` service resolves the backslashes, the case and the archives: `kit:docs/files-gate.md`); the module does not change it.

**The TDF text.** The text is the bytes read, up to the first 0 byte if the file has one (Unrecorded: no fixture has a 0 byte).
Every comment is blanked before any item is read, and the rest is read as items, as follows.

*Comments.* First every comment is blanked, in one pass from the start of the text and wherever a comment mark lies, a name or a value included (the text `a//b` has a comment from its first `/`): a `//` and the rest of its line, up to
but not including the line's line feed, becomes spaces, and so does a `/*` and everything up to and including the first `*/` after it, line feeds included (what a `/*` with no `*/` after it blanks is Unrecorded). The star of the opening `/*` is not the star of a `*/`: `/*/` does not close a comment, `/**/` does. A `/` that opens no comment is kept. The fixtures record a `//` line and a block comment that spans lines and ends before a field; the other cases of this passage (a mark inside a name or a value, `/*/`, `/**/`, a lone `/`) are Unrecorded.

*Records.* The root record has the name `root`, and a record's body is a run of items, each after any run of spaces, tabs, carriage returns and line feeds:

| The next character | The item |
| --- | --- |
| `[` | a record: its name is the text between the `[` and the first `]` that follows it anywhere in the text, trimmed (below); after the `]`, spaces and the like may come, and then a `{` is required; the text after the `{` is the body of the new record, a child of this one, in file order, which ends at its `}`; reading goes on after that `}` |
| `}` | the end of this record's body; in the root it ends the whole reading, and whatever follows is not read (Unrecorded: no fixture has a `}` outside a record) |
| the end of the text | the end of the body; in the root it ends the reading, and inside a record it is a parse error (below) |
| anything else | a field: its name is the trimmed text from here up to the first `=` that follows anywhere in the text, its value the trimmed text after that `=` up to the first `;` that follows it anywhere in the text; reading goes on after the `;` |

Trimmed text is the text without the spaces, tabs, carriage returns and line feeds at either end; text with nothing else is empty. A name and a value keep every other
byte, a space inside them included (`Spaced key` is a name, `a = b` a value: `kit:reference/files/formats.json`, vector `tdf`). The `=`, `;`, `]` searches are over the rest of the text, not the line
or the record, so a `;` or `=` that lies after a `}` is the one a field before it takes (Unrecorded beyond the fixtures below).

*What a record keeps.* A record keeps its records in file order, and its fields so that a lookup finds what this rule gives (only lookups observe them). Reading a field *n* = *v* into a record that has fields already:
let *G* be the fields already kept whose names equal *n* when ASCII letters are compared without case, in list order. When *G* is empty the field is kept. When the first of *G* has exactly the name *n*, case
included, its value becomes *v*. Otherwise the field is kept as a new one placed before the first of *G*. So `Name`, `name`, `Name` keep three fields, the last `Name` first,
and a name read again with the case of the first of its group replaces that field's value (`kit:docs/files-gate.md`, "The TDF reading": the same rule, as the sorted list the file reading shows). A lookup of a key takes the first field of its *G*.

*Errors.* A text that fails ends the run (`Fail`) with `Parse error in .TDF File! ` and the cause, then ` - name = '` and the name of the record being read when it failed (`root` for the root, the trimmed name for another), `' from file ` and the path as it was
given to the slot. The causes are a field with no `=` after it, whose cause text is `Data field - '=' not found` (judged by `tdf_parse_error`: `Parse error in .TDF File! Data field - '=' not found - name = 'Meteor' from file gamedata\bad.tdf`); a field with no `;` after its `=`; a `[` with no `]` after it; a `]` not followed by a `{`; and the end of the text inside a record. For each of the last four the run ends the same way with a cause text of its own, which is Unrecorded: the kit stores only the first cause's text, so a module's text for the others is not judged.

#### `TdfFile_SelectRecord(file, name)`

Looks for the first record, in file order, whose name equals `name` ignoring ASCII case, among the records of the record `current` holds, or of the root when `current` is 0. When it finds one, `current`
becomes its address and the result is 1; when it finds none, `current` becomes 0 and the result is 0, A select never changes `root` or `flags`.

#### `TdfFile_SelectRecordAt(file, index)`

Selects the child at `index` (counted from 0, in file order) of the record `current` holds, or of the root when `current` is 0, and the result is 1: `current` becomes its address. When there is none (an index below 0 or past the last child) `current` becomes 0 and the result is 0. A select never changes `root` or `flags`. The host turns the handles of `root` and `current` into addresses before the slot and back after it, as for `TdfFile_SelectRecord`; a file that lies in the block and that a module loaded keeps its records after the outermost call, and a module may write 0 or a handle of one of the file's records into `current` of a file its caller parsed (`kit:docs/module-abi.md`, section 8.1): both are the host's, and the module sees addresses only (`kit:reference/core/host.json`, vector `tdf_select_at`: the nine results of the selects a module makes accumulate into the output the core gate judges).

#### `TdfRecord_GetFieldInt(record, key, default)`

When the record has a field for `key` (the lookup of "What a record keeps"), the result is its value read as a C integer: after any leading white space, an optional sign and the decimal digits that follow, whatever follows the digits ignored, and 0 when there are no digits (`0x10` reads 0, `42abc` 42, an empty value 0:
`kit:docs/files-gate.md`, "The TDF reading"). Otherwise it is `default`. A field that is present with an empty value gives 0, not the default. A value above the 32-bit range is Unrecorded.

#### `TdfRecord_GetFieldDouble(record, key, default)`

The same with the value read as a C double: after any leading white space, an optional sign, the digits with an optional fraction and exponent, whatever follows ignored, 0 when it starts with no number (`42abc` 42, `0x10` 0, a word 0, `1.5`, `7.25`, `0.15`: the nearest double
of the text for the values the kit stores in `kit:reference/files/formats.json`, vector `tdf`, which gives the 64 bits of each). The read of an exponent, of more than 17 digits, of a word such as `inf` or `nan` and of a field that is not a number but starts with a sign or a point is Unrecorded. A missing field gives `default`, as it was passed.

#### `TdfRecord_GetFieldString(record, dst, key, size, default)`

When the record has a field for `key`, the call writes at `dst` the value cut to its first `size` - 1 bytes and a 0 byte, and returns 1. What the call writes after that 0 byte, up to `size`, is Unrecorded
(no vector reads it). When there is none, it returns 0: with a `default` that is not null it writes that text whole, with its 0 byte, whatever `size` is (the host has checked that it fits the memory, not `dst`'s `size`: `import_default_past`), and with a null `default`
it writes nothing.

#### The GAF services

A **frame table**, or **animation**, is load data: an address of the load region (`kit:docs/module-abi.md`, section 2.1 and 7.1). Its bytes: a 16-bit frame count at offset 0; at offset 2 the loop byte, 0 for an animation that does not loop; and for frame *i*, from the offset 40 + 8*i*, a 32-bit address (the frame, in the same region or 0)
then a 16-bit duration in ticks (the other two bytes of the second word are not read). No other byte of a table is read. A **cursor** is 12 bytes of the caller's memory: the frame index (16 bits) at 0, the ticks left (16 bits) at 2, the loop byte at 4, the
address of the animation (32 bits, 0 for none) at 8; the bytes 5 to 7 are not read or written.

**Load addresses.** A frame table, an animation (an argument or the one a cursor holds) and a frame address a table gives that is not 0 must lie in the used part of the load region, from its base to its base plus the fill mark (the word at 0x24 of the head). One that does not ends the run with `Fail`
and `load_data: ` followed by the address in lower-case hexadecimal, with no prefix or leading zeros, and ` is not a load address` (`kit:docs/module-abi.md`, sections 9.3 and 13; vector `gaf_not_load_address`: `load_data: 14000000 is not a load address`, an address past the fill mark; an address exactly at the fill mark, or one just past it, is Unrecorded). The check is on the
address alone, not on the frame count or the entries: an address inside the used part that lies in no allocation or copy is outside the contract (no module and no vector passes one), and so is a table whose count or entries run past its allocation. A 0 address is never refused. An address below the region's base is refused with the same text. The animation of `InitGafSequence`, of `StepGafSequence` (the one its cursor holds) and of `GetGafSequenceFrame` is checked the same way as a table.

- **`GetGafFrame(table, index)`**: with a null table the result is 0 and nothing else happens. Otherwise the table is checked first, even when the index is out of range (Unrecorded); then, for an index that is negative or not below the frame count, the result is 0; else the result is the frame address in entry *index*,
  after the check of a frame address that is not 0 (a frame address that is 0 gives 0). It changes nothing. (Judged: `gaf_frame_null_table`; and the recordings of `weapons` and `los_radar`.)
- **`InitGafSequence(cursor, animation, index)`**: with a null cursor, a null animation or a negative index nothing happens (`gaf_init_null_animation`). Otherwise, after the check of the animation, the cursor's frame index becomes `index` when it is below the animation's frame count and 0 when it is not (so an index not below the count starts the first frame), its ticks left
  becomes the duration of that frame, the cursor's loop byte (at 4) becomes the animation's loop byte (at 2), and its animation address becomes `animation`. An animation with a count of 0 is outside the contract.
- **`StepGafSequence(cursor)`**: with a null cursor the result is 0 and nothing happens (`gaf_step_null_cursor`). With a cursor whose animation is 0 the result is 0 and the cursor stays. Otherwise, after the check of the animation: with 2 or more ticks left, the ticks left falls by 1 and the result is 0; with 0 or 1 left the frame index grows by 1 and the result is 1,
  and then: when the new index is below the frame count, the ticks left becomes that frame's duration; when it is not and the cursor's loop byte is not 0, the index becomes 0 and the ticks left the first frame's duration; when it is not and the cursor's loop byte is 0, the animation address becomes 0 (the cursor keeps the
  ticks it had, and its index is the frame count: Unrecorded).
- **`GetGafSequenceFrame(cursor)`**: with a null cursor, or a cursor whose animation is 0, the result is 0 (`gaf_sequence_frame_null_cursor`); otherwise, after the check of the animation, the result is 0 when the cursor's frame index is not below the animation's frame count, and else the frame address in the entry of the cursor's index, after the check of a frame address that is not 0.
  It changes nothing.

The cursor's frame index and ticks left are 16-bit words and the frame count is read as an unsigned 16-bit word.

### 4.11 `Setup(scenario, len, seat)`

The host calls it once for the scenario file of a run, and again for each match that the menus start later in the same run (a skirmish, or a mission of a campaign). Each call comes after the module is loaded and before any bracket of the load of the match it sets up opens. The text and the `seat` of a call after the first are the host's own and are not judged: the module treats the text as it treats any file (it is accepted when it passes the checks of part P7) and the `seat` as the argument says. No vector holds a second call. A call begins afresh: a plan after it is the same as the plan of a first call on the same text, whatever calls came before, and the keys of an earlier text have no effect after it (part P9 gives what a call keeps). A call that writes neither seat field (an accepted `frontend 1` or `load` file, and a refusal) does not touch them. After a refused text the host refuses `Next` (part N6). The memory that an earlier plan took in the block (4.12) stays allocated: what else a second call does is not judged. The module reads the `len` bytes at `scenario` and nothing else of the scratch area; it keeps no address. A `len` above 327680 ends the run with `Fail` and the text that `kit:docs/module-abi.md` section 19, "Setup", gives; it is outside every scenario of the kit. The result is 0 for an accepted file and 2 for a refused one; for a refusal it also writes a 32-bit little-endian word at the first word of the scratch area (after it has read the text): the number of the line the refusal names, or 0. The wording of a refusal is the module's own and is not judged. It calls no import but `Fail` and `Log`, draws no random number and writes nothing of `Game` but the two fields of the seat (part P9). The core gate's `engine_setup` group judges the result, the line and the local player: the 178 stored scenarios (accepted) and 172 files of `kit:reference/core/engine_setup/`.


`Setup(scenario, len, seat)` (`kit:docs/module-abi.md` section 19, "Setup") on a scenario text. This part states, for any text, whether it is accepted (0) or refused (2), the line a refusal names, the local player, and the match keys kept. The meaning of each key at play time is in `kit:docs/scenario-format.md` and is not repeated. Where that page and this part differ on what is checked at Setup, this part is the contract of Setup. Evidence is the vectors of `kit:docs/core-gate.md`, "engine_setup" (`kit:reference/core/engine_setup.json`): the 178 stored scenarios and the 172 files of `kit:reference/core/engine_setup/`, 350 `parse` calls in all. No vector reaches: the line caps of the script keys (256, 256, 256 and 1024 lines), a `side` over 63 bytes, a negative number or an overflow in a number, a quirk word with a flag, an accepted `quirks_reach`, `record` with `phase`, a `roundtrip` past `ticks` in a `frontend 1` file, `frontend 0x1`, a cut batch, and two whole-file checks together: all are the reference's behaviour and unjudged (gaps of the kit).

##### P1. The text and its lines

**Reading.** The text is bytes. Each CR byte directly before an LF byte is dropped. A byte 0x1A ends the text: it and every byte after it are ignored. The rest is cut into lines: a line ends after an LF byte, and a line is also cut after 511 bytes (counted after the CR drops), so a longer line is read as several lines, each counted, and an LF that follows a cut at exactly 511 bytes is a line of its own (blank). The last line needs no LF. An empty text has no lines. Within a line the bytes from the first NUL on are ignored; the line still counts. Line numbers count from 1 over these lines, blank and comment lines included. A lone CR that is not before an LF stays in the line and counts as white space (below). The vectors hold no CR, no 0x1A, no NUL and no line over 496 bytes; this paragraph is the behaviour of the reference reader for them, not judged by a vector.

**White space** (for trimming and for ending a key) is space, TAB, LF, VT, FF and CR. **Blanks** are space and TAB alone; the words of the script lines, and the numbers of a `frames` or `screen` value, are split at blanks only.

**A line** is read like this:

1. Skip blanks. If nothing is left, or the next byte is `#`, LF or CR, the line is ignored (blank or comment). A `#` anywhere else starts nothing: it is part of a value.
2. The key is the bytes up to the first white-space byte. If a byte follows, it is skipped whatever it is. Then blanks are skipped, and the value is the rest with its trailing white space removed.
3. An empty value refuses the line (a key with no value, including a line that starts with VT or FF, whose key is empty).
4. The key is matched whole and in lower case only: `TICKS 10` is an unknown key, and so is `ticks10`. A key that is none of those of parts P3 to P5 refuses the line.

A value may hold spaces (a map name does). A line that is refused ends the reading: the refusal names it, and no later line is read (so `difficulty 9` on line 5 and `ticks x` on line 6 name line 5: vector `two_errors_first_named`).

**The load-ahead rule.** Before the first line is read, the lines (cut as above) are scanned once: the file is *load-ahead* when some line, after its leading blanks, starts with `load` followed by a space, a TAB, a CR, an LF or the end of the line. (A key spelled `load` and followed by VT or FF is a `load` line for part P3 but does not make the file load-ahead.) In a load-ahead file the keys of the *decided list* are not read at all (the empty-value rule of step 3 comes first: a decided key with no value refuses its line there too, and no vector holds one): no value is checked and nothing is kept, but each still counts as a line that names the key for part P7. The decided list is `game_type`, `campaign`, `map`, `difficulty`, `commander_death`, `mapping`, `line_of_sight`, `los_type`, `start_positions`, `local_player`, `player_slots`, `block_bytes`, `search_steps`, `save`, `spawn`, `order`, `console` and every key `player<N>.<anything>` (N a digit, a dot right after it). The *decided line* is the first line, in file order and in any file, whose key is in that list; the *menu line* is the first whose key is in that list but is not `console`. Both are remembered whatever the value. (In a file that is not load-ahead these keys are read and checked like any other.)

##### P2. Numbers

A **number** is read as the C runtime's integer conversion with base 0 does, and the whole value must be used:

- white space may come first, then an optional `+` or `-`;
- then `0x` or `0X` followed by at least one hex digit (hexadecimal), else a leading `0` (octal, digits 0 to 7), else decimal digits;
- at least one digit must be read and nothing may follow the digits. So `12x`, `08`, `0x`, `0xg`, `+`, an empty text and `1 2` are refused; `010` is 8, `0x10` is 16, `0X1f` is 31, `+7` is 7, `0` is 0.
- the value is 32 bits unsigned. `-` negates modulo 2^32 (`-1` is 4294967295). A magnitude above 4294967295 reads as 4294967295, whatever its sign, and the sign then negates nothing (`-99999999999` is 4294967295). Ranges below compare this unsigned value, so a negative number is above every maximum and is refused by any ranged key; it is accepted, as its 32 bits, by the keys that take "any number".

"Range a to b" below means the number is read, then must lie in a to b. A number that fails the reading or the range refuses the line.

The **decimal reader** is used for the coordinates of `order` and `spawn` lines and for the count of a unit selector only: white space, an optional sign, then decimal digits only (a leading zero is only a zero digit: `007` is 7, `0x5` is refused), and nothing after. `-0` is 0. A value beyond a 32-bit signed range is above every maximum used (they are refused).

##### P3. The keys

"One line only" means a second line with the key refuses the second line (the check comes before that line's value is read). Otherwise a later line replaces the earlier one entirely. "Mission line" means the key's last line is remembered for part P7 even when its value is the default.

| Key | Value | Notes |
| --- | --- | --- |
| `game_seed`, `crt_seed`, `view_seed`, `fpu_control_word`, `quirks_tamper` | any number | `quirks_tamper` 0 is accepted. |
| `ticks` | number, 1 to 4294967295 | A later line replaces; `ticks 0` refuses its line even after a good one. |
| `steps_per_frame` | number, 1 to 8 | |
| `game_type` | number, 1 to 3 | One line only. |
| `campaign` | text of at most 255 bytes | If it has 2 or more bytes and begins and ends with `"`, the quotes are removed and the inside is kept exactly (spaces included); exactly `""` refuses the line; any other value (`"` alone included) is kept as read. 256 bytes or more refuse the line, the length counted with the quotes still on. Mission line. |
| `map` | text of at most 255 bytes | 256 bytes or more refuse. Not checked against the game data. |
| `difficulty`, `commander_death` | number, 0 to 2 | `commander_death` is a mission line; it is accepted under every game type here. |
| `mapping`, `line_of_sight`, `los_type` | number, 0 to 1 | Mission lines. |
| `start_positions` | the word `fixed` or `random` | Mission line (remembered before the value is checked). |
| `player_slots` | number, 2 to 10 | One line only. Mission line. |
| `local_player` | number, 0 to 9 | The last line is the key; its line is remembered. |
| `frontend` | number, 0 to 1 | One line only (`frontend 0` twice is refused). |
| `after_end` | number, 1 to 1000 | One line only. |
| `save` | number from 1 | One line only. |
| `load` | 1 to 63 bytes, each an ASCII letter, digit, `-` or `_` | One line only. A value with a blank or dot is refused. |
| `screen` | two numbers split at blanks | One line only; the pair must be one of 640 480, 800 600, 1024 768, 1280 1024, 1600 1200; one number, three numbers, or another pair refuse the line. |
| `frames` | one or more numbers split at blanks | One line only. Each number from 1, each above the one before, at most 64 numbers (the 65th refuses the line). |
| `debug_keys` | number, 0 to 1 | |
| `pathfinder` | `default` or `hpa` | One line only. Exact words. |
| `ai` | `default` or `idle` | One line only. Exact words. |
| `block_bytes` | number: 0, or a multiple of 65536 from 33554432 to 268435456 | |
| `search_steps` | number, 0 to 2147483647 | |
| `quirks` | a quirk spec (below) | A later line replaces. |
| `quirks_reach` | below | |
| `roundtrip` | number from 1 | Up to 16 lines: the 17th refuses its line, whatever its value. Equal ticks are allowed. |
| `record` | below | |
| `order`, `spawn`, `console`, `input` | script lines, part P5 | At most 256, 256, 256 and 1024 lines; the next one refuses its line, whatever it holds. |
| `player<N>.<field>` | part P4 | |

Every other key is refused. The keys `ticks`, `map`, `order`... are all lower case; none has an alias.

**Quirk spec** (the value of `quirks`). Split the value at white space. The first word must be `3.1c` or `recommended`. Every later word is `+` or `-` and then a flag name of the kit (`kit:interfaces/quirks.h`): `units.ignore-null-death-record`, `ai.patrol-null-enemy-skip`, `units.skip-empty-yardmap`, `util.bound-language-copy`, `units.render-pose-reads`, `units.hover-bob-wall-clock`, `frontend.bound-logo-select`, `players.rank-compaction-per-tick`, `units.initial-order-missing-field-zero`. Anything else refuses the line (an unknown preset, a word with no sign, an unknown or empty name). Words longer than 95 bytes are cut to 95 before they are compared. The words joined by single spaces must be at most 511 bytes, else the line is refused. The kept spec is those words joined by single spaces (default `3.1c`).

**`quirks_reach`.** The value is read as: an optional sign and decimal digits (no `0x`, no octal: `010` is ten), then white space or nothing, then a word of non-white-space bytes (at most the first 63 are read; the rest of the value is ignored). No digits or no word refuses the line. The tick (32 bits; `-` negates modulo 2^32) must not be 0. The word must be `units.ignore-null-death-record`, `ai.patrol-null-enemy-skip` or `units.skip-empty-yardmap`; the tick and word are then kept. A word that is none of the three refuses the line unless an earlier `quirks_reach` line in the file already named one of the three (then the line is accepted and keeps nothing; the earlier tick and word stay). So `5units.skip-empty-yardmap` is tick 5 and that flag. Vectors: `quirks_reach_no_guard`, `quirks_reach_tick_0`, `quirks_reach_missing_flag`.

**`record`.** `<subsystem> [<first> <last>] [phase] [load]`, the words split at white space, in that order only. `<subsystem>` is one of the 17 subsystem names of `kit:data/replay_schema.json` other than `econworld` and `pathworld` (`wind_meteors`, `economy`, `features`, `ai`, `pathfinding`, `weapons`, `targeting`, `los_radar`, `orders`, `units`, `players`, `map`, `scripts`, `movement`, `mission`, `files`, `network`); a first word longer than 31 bytes is cut at 31 and so is refused. `<first>` and `<last>` are two numbers of decimal digits with an optional sign (read as 32 bits unsigned, `-` negating; no hex or octal), both present or both absent; `<last>` must not be below `<first>` (`<first>` 0 is accepted). `phase` is allowed for `features`, `units` and `players` only (`kit:docs/replay-format.md`, "The phase driver"). `load` may follow. Nothing may remain. The line is refused for a missing or unknown subsystem, a window that does not read as two numbers, a backward window, `phase` on another subsystem, any extra word, and a subsystem that an earlier `record` line of the file already named. The ticks of a window are not compared with `ticks`. Vectors: `record_bad_subsystem`, `record_window_backwards`, `record_subsystem_twice`, `ok_record_quirks`.

##### P4. The per-player keys

A key is `player`, one digit N, a dot, and a field. `player10.controller`, `player0` (no dot) and `player0.` are unknown keys. Reading any `player<N>.<field>` line makes slot N *named* (whatever the field's value, as long as the line is accepted). A slot no accepted line names is open. A later line for the same field replaces the earlier one.

| Field | Value | Default | Line remembered |
| --- | --- | --- | --- |
| `controller` | the word `ai` or `human` (exact) | `ai` | no |
| `side` | text, at most 63 bytes | none (kept as written, not checked against the game's sides) | no |
| `team` | number, 0 to 5 | 5 | no |
| `color` | number, 0 to 9 | N | no |
| `metal`, `energy` | any number | 1000 | yes |
| `remote` | number, 0 to 1 | 0 | yes |
| `metal_storage`, `energy_storage` | any number | none | yes |
| `share_metal`, `share_energy` | any number | none | yes |
| `share_mapping` | number, 0 to 1 | none | yes |

Any other field refuses the line. "Line remembered" is the line of the last accepted line of that field, kept even when its value is 0; part P7 names it. A slot is *human* when its last `controller` line says `human`, and *remote* when its last `remote` line says 1.

##### P5. The script lines

Words are split at blanks. A "tick" is a number (part P2); "slot" is one digit.

**`order <tick> <selector> <kind> <target...>`.** The tick is at least 1. A selector is `<d>:all` or `<d>:<type>:<n>`: `d` one digit, a colon right after it; `<type>` 1 to 39 bytes with no blank and no colon (any characters, any case; `all` is the word only when it is the whole rest after the first colon, so `0:all:3` is type `all`, n 3); `<n>` by the decimal reader from 1 to 4000 (with nothing missing: `0:armcom:` is refused). A `+` may precede the kind and is dropped. The kinds, exact lower case: `move`, `attack`, `build`, `patrol`, `guard`, `reclaim`, `dgun`, `unload`, `load`, `repair`, `teleport`, `capture`, `stop`, `cloak`, `activate`, `deactivate`, `movestate`, `firestate`, `selfdestruct`, `qbuild`; another word (a bare `+` too) refuses the line. After the kind:

- `stop`, `activate`, `deactivate`, `selfdestruct`: no more words.
- `cloak`: one word, `on` or `off`, then no more.
- `movestate`, `firestate`: one word, one byte `0`, `1` or `2`, then no more.
- `qbuild`: a unit type word of at most 39 bytes, then optionally a count (a number, part P2, from 1 to 99, so `0x10` is 16), then no more.
- `build`: a unit type word of at most 39 bytes, then two coordinates.
- every other kind: a target, either two coordinates or one selector. The target is a selector when its first word contains a colon (for `build` it never is). A target selector must not be `<d>:all`. Nothing may follow.
- A *coordinate* is by the decimal reader, from 0 to 65535 (`-1`, `65536` and a missing second coordinate are refused; `+5` and `-0` are accepted).

Every kind takes either target form here (a selector for `dgun` or `teleport` is accepted); the unit type names, the unit counts and what a unit can do are not checked.

**`spawn <tick> <slot> <unit type> <x> <z>`.** Exactly five words. Tick at least 1; slot one digit 0 to 9 (so `10` is refused); the unit type any word of at most 39 bytes; two coordinates as above.

**`console <tick> +<command> [arguments]`.** After the tick word (number, at least 1) and any blanks the next byte must be `+`. The rest of the value from that `+` is at most 79 bytes. After the `+`, blanks are skipped and the command word (up to the next blank) must have 1 to 39 bytes: `console 2 +` is refused. The command is not looked up: an unknown command is accepted at Setup. Tick word attached to the `+` (`5+give`) is refused.

**`input <tick> <event>`** or **`input <tick>.<frame> <event>`.** A word with a dot: the frame is the part after the first dot and is a number from 1 (its text may not hold another dot), the tick the part before it, a number. Tick is at least 1, or 0 when a frame is given (the frontend check of part P7 decides whether 0 may stay). At least two words are needed. The event:

- `key down <key>` or `key up <key>`. `<key>` is one of `shift`, `ctrl`, `alt`, `esc`; or `f` followed by one or two digits whose value is 1 to 12 (`f1`, `f12`, `f01`; `f13` and `f012` are refused here and then fail as numbers); or one ASCII letter (any case) or one digit; or a number from 1 to 255. `input 2 key down 300` is refused; `Shift` is read as a number and refused.
- `char <c>`: one byte of any value (letters, digits, symbols, high bytes), or a number from 1 to 255 (`256` and `0` are refused).
- `mouse move <x> <y>`, `mouse left down <x> <y>`, `mouse left up <x> <y>`, `mouse right down <x> <y>`, `mouse right up <x> <y>`. `x` and `y` are numbers (part P2) up to 2147483647. Whether they lie in the window is a check of part P7.
- Anything else (a word other than `key`, `char`, `mouse`, a missing word, a missing position, an extra word) refuses the line. The 1025th `input` line is refused, whatever it holds.

##### P6. What the script lines are checked for here and not

Not checked at Setup: that a map, campaign, side, unit type, console command or a selector names anything in the game data or at its tick; that an `order` target slot is human; that `commander_death` is set only under a game type that allows it. The vectors accept `order 7 0:armcom:1 build armsolr 200 200` and `game_type 1` with `campaign "Arm"` and `map Training` (kit file `ok_orders_spawns_console`, `ok_game_type_1`).

##### P7. The checks across lines, in order

A file whose lines were all read is checked as follows. The first check that fails ends it; a check that names a line names the line given; a check that names no line is refusal with line 0. The "last line" of a key is its last accepted line.

**A. Whatever the file.**
1. `after_end` present and `steps_per_frame` (last value, default 1) not 1: the `after_end` line.
2. `screen` present and `frontend` 1: the `screen` line.
3. `screen` present and a `load` line present: the `screen` line.
4. An `input` mouse line (any of the five) with `x` at or above the screen width or `y` at or above its height (640 by 480 unless a `screen` line gives another): the first such line in file order. Applies to frontend and load files too.

Then one of three branches, chosen by the last `frontend` line being 1, else by a `load` line being present, else the third.

**B. `frontend 1`.**
1. A `load` line: its line (the last accepted one is the only one, `load` takes one line).
2. The menu line, if any: its line (vector `frontend_order_ignored_line`, `check_frontend_with_map`).
3. No `ticks` line: line 0.
4. Frames check (branch E).
5. Inputs check (branch E).
6. Console check (branch E).
7. A `roundtrip` tick above `ticks`: line 0.

**C. A `load` line present (and not `frontend 1`).**
1. The decided line, if any: its line.
2. No `ticks` line: line 0.
3. Frames check (branch E).
Nothing else is checked: input and `roundtrip` ticks past `ticks`, the input rules and the `record` windows are not (the lines were read in full only for the keys not in the decided list).

**D. Otherwise (the match is set up by the file).**
1. Fewer than two named slots: line 0.
2. `player_slots` present and some slot from that value to 9 named: the `player_slots` line (the lowest such slot is the one meant; the line is the same).
3. No `ticks` line: line 0.
4. No `map` line: line 0.
5. Frames check (branch E).
6. Game type (the last `game_type`, default 2):
   - 1: no `campaign` line: line 0. Then the first of these that was given, in this order, names its last line: `commander_death`, `mapping`, `line_of_sight`, `los_type`, `start_positions`, `player_slots`; then for slot 0 up to 9 each slot's `metal` line and then its `energy` line.
   - other than 1: a `campaign` line: that line.
7. Remote slots, for slot 0 to 9 in order, each slot's checks in the order listed:
   - not remote: a `metal_storage` line, then an `energy_storage` line: that line.
   - remote: if the slot is not human, or the game type is not 3, or the slot is the `local_player` value (no slot is, when there is no `local_player` line): the slot's last `remote` line; when none of those holds, then its `share_metal`, `share_energy`, `share_mapping` lines in that order: the first that is there names its line.
   After all slots, if no slot is remote: every slot's `share_metal`, `share_energy`, `share_mapping` lines in slot order, each of the three in that order: that line. If some slot is remote, there is no `local_player` line and the default local player (part P9) is a remote slot: line 0.
8. Orders, in file order, each: a slot in its selector or target that is not named (the selector's first, then the target's); the order's slot not human; the order's slot remote; the order's tick above `ticks`. The line of that order.
9. Spawns, in file order, each: the slot not named; the slot remote; the tick above `ticks`. That line.
10. Consoles (branch E).
11. Inputs (branch E).
12. `save` above `ticks`: the `save` line.
13. A `roundtrip` tick above `ticks`: line 0.
14. A `local_player` line whose slot is not named: the `local_player` line.

**E. The shared checks.**
- frames: refused when the largest `frames` tick is at least `ticks`; the line named is the `frames` line.
- consoles: refused at the first `console` line, in file order, whose tick is above `ticks`; that is the line named.
- inputs: for each `input` line in file order: tick above `ticks`; or a frame given, tick equal to `ticks` and no `after_end` line; or tick 0 and not `frontend 1`; or an earlier `input` line with the same tick, the same frame (0 when none) and the same class (mouse lines against mouse lines, key and char lines against key and char lines): that line. Then, for each release line (`mouse left up`, `mouse right up`) in file order: the press is the `mouse left down` (`mouse right down` for a right release) line with the highest tick not above the release's tick (the first in file order among equal ticks); with no press, or the ticks at most 1 apart, the release is fine; otherwise some `mouse move` line with a tick strictly between the two ticks and `x` or `y` at least 32 away from the press's position must exist (frames are not compared), else the release line is refused. Last: any input line present and `steps_per_frame` not 1: the first `input` line in file order.

Evidence: vectors `check_*`, `input_*`, `order_*`, `spawn_*`, `console_*`, `whole_*`.

##### P8. The result

`Setup` returns 0 for a file that passes every check, and 2 otherwise; for 2 the line word is the line the first failing step names (part P1 for a line that could not be read, part P7 else), or 0 (the order among the checks of part P7 is the reference's: no vector combines two whole-file checks, a gap of `kit:docs/core-gate.md`). A line that cannot be read always comes before every check of part P7: "when a file has a wrong line the refusal names the first one and no whole-file check runs". Among the checks of part P7 the order above holds, and a check that names line 0 ends the checks like any other (the later ones do not run, so a file with a roundtrip past `ticks` and a `local_player` that is not named gives line 0). The vectors never combine two whole-file checks, so only the order above, from the reference, says which comes first.

##### P9. What it keeps, and the seat

Kept for the later slots (`kit:docs/module-abi.md` section 19, "Setup": the match keys of `kit:docs/scenario-format.md` sections 3.1 to 3.4 and 3.7), with the value that the last accepted line gives, else the default. In a load-ahead file the keys of the decided list are not kept; in a `frontend 1` file the menu line refuses them, so none is kept.

| Key | Kept as | Default |
| --- | --- | --- |
| `game_seed`, `crt_seed`, `view_seed` | 32 bits | 1 |
| `fpu_control_word` | 32 bits | 0x9001F |
| `ticks` | 32 bits, at least 1 | none (required) |
| `steps_per_frame` | 1 to 8 | 1 |
| `game_type` | 1 to 3 | 2 |
| `campaign` | text (quotes removed as in part P3) | none |
| `map` | text | none (required, except `frontend 1` and `load` files) |
| `difficulty` | 0 to 2 | 1 |
| `commander_death` | 0 to 2 | 1 |
| `mapping`, `line_of_sight`, `los_type` | 0 or 1 | 1 |
| `start_positions` | `fixed` or `random` | `fixed` |
| `player_slots` | 2 to 10 | absent: the highest named slot plus one |
| `local_player` | 0 to 9 | absent (see the seat) |
| `frontend` | 0 or 1 | 0 |
| `after_end` | 1 to 1000 | absent |
| `screen` | width, height | 640 480 |
| `frames` | up to 64 ticks, ascending | none |
| `quirks` | the spec, normalised | `3.1c` |
| `debug_keys` | 0 or 1 | 0 |
| `pathfinder` | `default` or `hpa` | `default` |
| `ai` | `default` or `idle` | `default` |
| `block_bytes` | 32 bits | 0 |
| `search_steps` | 0 to 2147483647 | 0 |
| `quirks_tamper` | 32-bit tick | absent |
| `quirks_reach` | tick and flag | absent |
| `player<N>.controller` | `ai` or `human` | `ai` (slot open unless named) |
| `player<N>.side` | text | none (the game gives side N mod 2) |
| `player<N>.team` | 0 to 5 | 5 |
| `player<N>.color` | 0 to 9 | N |
| `player<N>.metal`, `.energy` | 32 bits | 1000 |
| `player<N>.remote` | 0 or 1 | 0 |
| `player<N>.metal_storage`, `.energy_storage`, `.share_metal`, `.share_energy` | 32 bits | absent |
| `player<N>.share_mapping` | 0 or 1 | absent |

Which slots are named is kept too. Not kept: the lines of `order`, `spawn`, `console`, `input`, `record`, `roundtrip`, `save` and `load` (checked and dropped).

**The seat.** `seat` -1 gives the `local_player` value when the file has that line, else the lowest slot that is named, human and not remote, else 0. A `seat` from 0 to 7 replaces that value (the checks above never use `seat`: they use the `local_player` line only). The seat is written to `Game.localPlayer` and `Game.playerIndex` only for an accepted file with no `frontend 1` (an absent `frontend` line or `frontend 0`) and no `load` line; the vectors' `local` is that value for seat -1. For an accepted `frontend 1` file or `load` file, and for any refusal, neither field is written and a vector has no `local`.

Examples of the default (vectors): slots 0 and 1 ai and slot 2 human gives 2; slots 3 and 5 both ai gives 0; slot 0 human and remote with slot 1 human gives 1; `local_player 1` gives 1.

##### P10. Accepted though odd, and not judged

Accepted, with vector evidence: `roundtrip 3` twice; `save 4` with `frames 2 5` and `steps_per_frame 2`; a second `ticks` or `map` or `difficulty` line that replaces (`dup_ticks_replaces`, `ok_later_line_replaces`); numbers in hex and octal (`ok_numbers_hex_octal`); `player9.controller ai` with no `player_slots`; `local_player` naming an `ai` slot; a `load` file with only `ticks` and `load` (`ok_load`); a `frontend 1` file with `input 0.1 key down a`; a release after a drag of 32 or more units (`input_release_with_drag`).

Refused although it looks harmless (vectors): `frontend 0` twice; `map` in a file with `frontend 1` (line of the `map` line, `check_frontend_with_map`) or with a `load` line (`check_load_with_map`, line 2, the first decided line); `player0.controller robot` in a file with `load` is accepted by value checking but refused as decided (`load_ignores_player_keys`, line 3).

Outside the contract (no vector, not judged): the `Setup` result for a `len` above 327680; every byte-level detail of part P1 (CR, 0x1A, NUL, cuts at 511 bytes); numbers beyond 32 bits; a quirk spec above 511 bytes; `quirks_reach` forms other than the plain `<tick> <flag>`; `record` words other than the plain forms; any seat other than -1 or 0 to 7; the wording of refusals.

### 4.12 `Next(out, cap)`

The host calls it after `Setup` returned 0, until it returns 0 (`kit:docs/module-abi.md`, section 19, "Next", which gives the buffer, the record's words and the refusals; they are not repeated here). It calls no import but `Fail` and `Log`, draws no random number, and changes the block only as 4.12's kept words and allocations say (the plan's progress; the texts, records, output records and regions of the plan). A `Next` before `Setup` returned 0, after the load is done, or with a batch past `cap`, and the other refusals of the kit, end the run as the kit says.



##### N1. What the module reads

From the match keys that `Setup` kept (`kit:docs/scenario-format.md` sections 3.1 to 3.4 and 3.7), and from the block as the earlier batches leave it:

| Value | Where it comes from |
| --- | --- |
| frontend | the key `frontend` (0 when there is no line): 1 means no plan |
| a saved game | whether the file has a `load` line: it means no plan |
| the game type | the key `game_type` (2 when there is no line): 1, 2 or 3 |
| the campaign name | the key `campaign`, `game_type` 1 only (`Setup` has refused a `game_type` 1 file with none, and a `campaign` line in any other game type) |
| the map name | the key `map`: under `game_type` 1, the mission's name in the campaign |
| the seat | not read by `Next`: `Setup` has written it to `Game.localPlayer` and `Game.playerIndex` (part N7) |
| the map size | `Game.width` and `Game.height` (4-byte `int` words: the fields of those names, not the `mapWidth` and `mapHeight` pair of `kit:layout.json`; no vector separates them, a gap of the kit), read when the batch of `pathfinding.RegionSize` is written; `los_radar.LoadTntMap` has set them |
| the unit slots | `Game.poolCount` (a 2-byte unsigned word, read as its value), read at the same point; `units.AllocateUnitMemory` has set it (`kit:docs/schedule.md`, "The load", step 9: 10 times the units a player may have, and one more) |
| the players | the player count (the module reads and writes neither `Game.numPlayers` nor `Game.playerCount` for it): it is the number of slots that some `player<N>.*` key names (`kit:docs/scenario-format.md` section 3.2): open slots below `player_slots` do not count: in `view-acid-plants` (`player_slots 6`, slots 0 and 5 named) the count is 2. The kit page says the player count is `player_slots` or the highest named slot plus one; for this word the count of named slots is what the `plan-list` vectors show, and only `view-acid-plants` tells it from the other readings (a gap of that page) |
| the class count | the result of `units.GetMovementLimits`, from the result word |
| the movement classes present | the 32 results of `engine.MoveClass`, each from the result word |
| the region sizes | the results of the four `RegionSize` records, each from the result word |

Nothing else varies. The class count is 15 in every vector and the classes 0 to 14 are present (the rest are not), as the game data decides it, not the scenario; the module takes both from the results and states no 15 itself.

##### N2. When there is no plan

`Next` returns 0 at its first call, writing nothing, when the file has `frontend 1` (the value is read as a number, so `0x1` counts) or has a `load` line. 15 of the 178 stored scenarios are so: 11 with `frontend 1`, 4 with `load`. Any other accepted file has the plan of part N3, 163 of the stored scenarios: 133 of `game_type` 2 (the default), 17 of `game_type` 1, 13 of `game_type` 3.

##### N3. The records, in order

A record is the 10 words of `kit:docs/module-abi.md` section 19. Word 2 is 0 except where the table gives it, word 3 is the argument count in bits 0 to 3 with the kind of each argument (0 `int`, 1 `block offset`) from bit 4 on, two bits each; words 4 to 9 are the arguments, unused words 0. The slots are `entry.Slot`.

| # | Slot | Arguments | Flags (word 2) | Word 3 | Condition |
| --- | --- | --- | --- | --- | --- |
| 1 | `units.RefreshUnitInfo` | none | 0 | 0 | always |
| 2 | `mission.SetMissionType` | the game type (`int`) | 0 | 1 | always |
| 3 | `mission.LoadCampaign` | the campaign name (`block offset` of a text) | 0 | 17 | `game_type` 1 only |
| 4 | `mission.LoadMissionByName` | the map name (`block offset` of a text) | 0 | 17 | always |
| 5 | `features.LoadFeatureFileList` | none | 17 (bit 0, kind 1) | 0 | always |
| 6 to 15 | `units.InitUnitCategories`, `features.NopAfterFeatureEnum`, `weapons.AllocWeaponArray`, `weapons.LoadWeaponTypes`, `los_radar.LoadTntMap`, `units.LoadUnitTypes`, `units.LoadDownloadMenus`, `units.AllocateUnitMemory`, `features.ResolveFeatureLinks`, `features.FreeFeatureFileList` | none | 0 | 0 | always, in this order |
| 16 | `units.GetMovementLimits` | the output records (`block offset`), 32 (`int`) | 0 | 18 | always |
| 17 | `map.BuildAllPassMaps` | the same output records (`block offset`), the class count (`int`) | 0 | 18 | always |
| 18 | `wind_meteors.Apply` | the event (`block offset`), 4 (`int`) | 0 | 18 | always |
| 19 | `wind_meteors.UpdateWind` | 1 (`int`) | 0 | 1 | always |
| 20 | `wind_meteors.InitMeteors` | none | 0 | 0 | always |
| 21 | `los_radar.InitRadar` | none | 0 | 0 | always |
| 22 to 53 | `engine.MoveClass` | the class number, 0 to 31 in order (`int`) | 0 | 1 | always, all 32 whatever the class count |
| 54 | `pathfinding.RegionSize` | the PathMapInfo record (`block offset`) | 0 | 17 | always |
| 55 | `economy.RegionSize` | the EconMapInfo record | 0 | 17 | always |
| 56 | `players.RegionSize` | the PlayersMapInfo record | 0 | 17 | always |
| 57 | `los_radar.RegionSize` | the LosRadarMapInfo record | 0 | 17 | always |
| 58 | `economy.Init` | the EconMapInfo record, the economy region (`block offset`s), the economy size (`int`) | 0 | 83 | always |
| 59 | `los_radar.Init` | the LosRadarMapInfo record, the los_radar region, the los_radar size | 0 | 83 | always |
| 60 | `players.Init` | the PlayersMapInfo record, the players region, the players size | 0 | 83 | always |
| 61 | `players.InitPlayers` | none | 0 | 0 | always |
| 62 | `pathfinding.Init` | the PathMapInfo record, the pathfinding region, the pathfinding size | 0 | 83 | always |
| 63 | `weapons.InitExplosions` | none | 0 | 0 | always |
| 64 | `players.InitPlayerResources` | none | 0 | 0 | `game_type` 2 only |
| 65 | `players.UpdatePlayersOnStream` | 1 (`int`) | 18 (bit 1, kind 1) | 1 | always |
| 66 | `players.InitPlayerResources` | none | 0 | 0 | always |
| 67 | `players.RebuildAIFeatureCells` | none | 0 | 0 | always |

(The table numbers every row, so no plan holds all 67; a plan without a row skips its number.) A plan has 66 records for `game_type` 1 (row 3 in, row 64 out) and for `game_type` 2 (row 3 out, row 64 in), and 65 for `game_type` 3 (both out). Their rendered lines are those plus the two lines of part N7: 68, 68 and 67, the call counts of the vectors. The flag word 17 is on exactly one record and 18 on exactly one: the bracket opens at the first slot of the 27 steps and closes at the last record of the players phase on the load stream (`kit:docs/module-abi.md` section 18.4). `LoadBegin`, `LoadEnd` and the class word table are the host's and never records. The variations between the three game types are exactly row 3 (`game_type` 1), row 64 (`game_type` 2) and the integer of row 2; no other key (players, map, size, difficulty, quirks, seeds, `screen`, `block_bytes`) changes a record's slot or argument kind, and only the words of part N5 change a record's value.

##### N4. Batches

The module ends a batch after each record whose result part N6 says is read, and after `weapons.InitExplosions`, which carries no result but sits before the host's start units. A call of `Next` writes one batch and returns its count; the host makes the calls, writes the last record's result into word 0 of the buffer, and calls again. The batches are:

1. rows 1 to 4 (3 or 4 records), ended by `mission.LoadMissionByName`;
2. rows 5 to 16 (12 records), ended by `units.GetMovementLimits`;
3. rows 17 to 21 and `engine.MoveClass(0)` (6 records);
4. `engine.MoveClass(1)` to `engine.MoveClass(31)`, one record each (31 batches);
5. each of the four `RegionSize` records alone (4 batches);
6. rows 58 to 63 (6 records), ended by `weapons.InitExplosions`: the host makes the start units after it and before the next call;
7. rows 64 to 67 (3 or 4 records).

A call after batch 7 returns 0 and writes nothing. In all, 40 calls return records (the same 40 for every scenario that has a plan, for a `cap` of 484 or more) and the 41st returns 0; a smaller `cap` cuts batches as below and gives more calls. A batch holds at most (`cap` - 4) / 40 records: with the smallest `cap`, 44, one. A batch that would hold more is cut at that count, and the records after it start the next batch; the result word then carries the cut record's result, 0 for a slot that returns nothing. A cut falls only inside a run of records that read no result, so the module never needs the result of a cut record.

##### N5. The arguments

- **Texts.** The text of a name is the bytes of the `map` value, or of the `campaign` value, with no NUL, and a NUL after it, written by the module in a block allocation of its own (`SimAlloc`, size the length plus 1) before the batch that names it; the argument is its block offset. The map name is the `map` line's value as `kit:docs/scenario-format.md` section 1 gives a value (the rest of the line with its leading and trailing blanks removed), unchanged in case and inner spacing; under `game_type` 1 it is the mission's name (`1: The Commander Reactivated...`). The campaign name is the `campaign` line's value likewise, except that a value of 2 bytes or more that starts and ends with a double quote is the bytes between the two quotes exactly, a trailing space included (`campaign "Core Campaign - Core Contingency "` gives `Core Campaign - Core Contingency `, with its space) and a value with no quotes has its trailing blanks removed as any value does (`Core Campaign`). A later `map` or `campaign` line replaces an earlier one (`kit:docs/scenario-format.md` section 1), so the last is the name. `Setup` refuses an empty quoted name, and a value of 256 bytes or more (the kit states neither in the format page).
- **The output records of `units.GetMovementLimits`.** 32 MapMoveLimits records of `kit:interfaces/map.h` (16 bytes each, 512 bytes), in a block allocation of the module's own, zeroed (`SimAlloc`), which the slot fills for as many classes as there are and leaves the rest of zero. Rows 16 and 17 name the same allocation. Row 17's count is the result of row 16, read from the result word at the start of batch 3, in decimal in the line.
- **The wind event.** A block allocation of 4 bytes holding the word 69 (`WIND_METEORS_RESET`, `kit:interfaces/wind_meteors.h`): a WindMeteorsEventHeader with its `kind` and nothing after it. Row 18's size argument is 4.
- **The map info records.** Written by the module before the batch that names them, in block allocations (`SimAlloc`), each field a 4-byte little-endian `int` in the order of the kit's header, and the same allocation named by the `RegionSize` and the `Init` of its entry:
  - PathMapInfo (16 bytes, `kit:interfaces/pathfinding.h`): `width` = `Game.width`, `height` = `Game.height`, `unitSlots` = `Game.poolCount`, `moveClassCount` = the number of the 32 `engine.MoveClass` results that were not 0 (the result word's value, tested against 0, one per record). It is not the result of `units.GetMovementLimits`; the two are equal in every vector;
  - EconMapInfo (8 bytes, `kit:interfaces/economy.h`): `unitSlots` = `Game.poolCount`, `playerCount` = the player count;
  - PlayersMapInfo (4 bytes, `kit:interfaces/players.h`): `playerCount` = the player count;
  - LosRadarMapInfo (4 bytes, `kit:interfaces/los_radar.h`): `unitSlots` = `Game.poolCount`.
  The four are read from the block when batch 5 of each is written: `Game.width`, `Game.height` and `Game.poolCount` do not change between the first `RegionSize` and the last, and the PathMapInfo needs the 32nd `MoveClass` result.
- **The regions.** Each `Init` takes a region of the size of its own `RegionSize` result, which the module takes with `SimAlloc` (zeroed) just before the batch that names it, in the order economy, los_radar, players, pathfinding; the region's argument is its block offset and the size argument (`int`) the result, unchanged. The module makes no other region and picks no size of its own: a `RegionSize` result of 0 gives a region of `SimAlloc(0)` and a size 0. The names of the lines (`Economy region`, `LosRadar region`, `Players region`, `AISearch region`) are labels of the plan lines only; they are not in a record, and `SimAllocTagged` with them or `SimAlloc` without is not seen. Where the allocations of this part lie, and the order they are made in, are not judged by the group: no plan line holds an offset, only the sizes and texts above; none is given back before the match ends, and an allocation that gives 0 is outside the contract. They are made by the module's own `SimAlloc` slot, not by a call of an import, so the statement of `kit:docs/module-abi.md` section 19 that `Next` changes the block only to keep its progress is a wording gap of the kit: these allocations are part of what `Next` does. The regions are allocated after the PathMapInfo, EconMapInfo, PlayersMapInfo and LosRadarMapInfo and the output records, and each stays until the match ends (`kit:docs/module-abi.md` section 12 holds for the progress the module keeps: the four results and the running class count are in the block).
- **The seat and the start units are not records** (part N7).

##### N6. The result word

The module reads word 0 at the start of a call, before it writes anything, and uses it only after a record that ends a batch for a result: `mission.LoadMissionByName` (1 loaded, 0 not), `units.GetMovementLimits` (the class count, 0 to 32), `engine.MoveClass` (0 for no class, else not 0; the line's 1 is the test "not 0"), and each of the four `RegionSize` (the size in bytes). It keeps in the block what a later call still needs: the class count, the running count of present classes, and the four sizes. The result of any other record is 0 or ignored. The refusals of a `Next` call (after the load is done, a `Next` after a refused `Setup`, a `cap` outside 44 to 327680) are the host's, as `kit:docs/module-abi.md` section 19 gives them, and the module's behaviour there is outside the contract. A `mission.LoadMissionByName` result of 0 is outside the contract: no vector holds one (the reference run ends there with `Fail`). The class count is passed on as it is, whatever it is from 0 to 32 (it is the argument of the line that follows `units.GetMovementLimits`); the `moveClassCount` of the PathMapInfo is the count of nonzero `engine.MoveClass` results alone, so the two need not be equal. The first call of the load sees word 0 as 0.

##### N7. The seat and the start units

- `Setup` (not `Next`) decides the seat: `Game.localPlayer` and `Game.playerIndex` take the `seat` argument when it is 0 to 7, else the `local_player` key, else the lowest-numbered slot that a `player<N>.*` key names whose `controller` is `human` (the controller is `ai` when no key says) and whose `remote` is not 1, else 0 (`kit:docs/module-abi.md` section 19, "Setup"; `kit:reference/core/engine_setup.json` `parse` results show it as `local`). A file with `frontend 1` or a `load` line leaves them unwritten. The plan's `seat N` line is that value, written between the records of rows 4 and 5, and is not a record.
- The line `start units` sits after row 63 and before row 64 (or 65): it marks where the host makes the start units (a skirmish's commanders; the campaign's units). It is not a record and has no argument. The plan lists none of the calls that make them: how they are made is for a later step of the specs, and this one states only where they come.

##### N8. Rendering for the core gate

Each record is a line `entry.Slot(args)`, the arguments joined by `, `: an `int` in decimal; a text as `block text "T"`; the output records `block limits`; the event `block event WIND_METEORS_RESET`; a map info record of a `RegionSize` as `block NAME{w1,w2,...}` with its fields in decimal, and of an `Init` as `block NAME`; a region as `block region "TAG"` followed by the argument `size`. A result shows as ` = R` after the arguments for `mission.LoadMissionByName` (1 or 0), `units.GetMovementLimits` (the count) and `engine.MoveClass` (1 or 0). `[open 1] ` starts the line of row 5 and ` [close 1]` ends that of row 65. A line of the plan is then, for example (`game_type` 2, the map "The Pass"): `pathfinding.RegionSize(block PathMapInfo{224,102,2501,15})`. `kit:reference/core/engine_setup.json` has the `plan-list` lists and the `plan` digests (one for each stored scenario that has a plan, and one for the same scenario under another seat) that follow from this section and from the values of the run that the records take: `Game.width`, `Game.height`, `Game.poolCount`, the class count and the 32 `engine.MoveClass` results.

The map name, the number of players and a unit-slot count of 2001 for the mission "1: The Commander Reactivated..." of the campaign "Core Campaign" (every other scenario 2501) are the only per-scenario values that reach a record's words.

## 5. Exactness

- **A stream** (main at 0x10, load at 0x14) is one word *w*. A draw sets *w* = *w* × 214013 + 2531011 modulo 2^32 and
  returns (*w* >> 16) AND 0x7fff.
- **The generator of `RandomInt`**: *g* = `SimGlobals.g_randomSeed`; *q* = *g* div 127773 (unsigned), *t* = *g* × 16807 −
  *q* × 2147483647 modulo 2^32; when *t* read as signed is 0 or below, *t* becomes *t* + 2147483647 modulo 2^32; then *g* = *t*
  and the result is *t* mod `range`, both unsigned. The host seeds it with *s*: *g* = (*s* XOR 0x66e29572) OR 1.
  (`specs/engine-core.md`, section 5, "The random streams", gives the same.)
- **Records.** An event of up to six arguments is one record; of seven to twelve, two; in general one per six arguments, at
  least one. Record *r* (from 0) has `kind` the low 16 bits of the call's `kind`; `flags` the low 16 bits of the call's `flags`, kept as given including bit 15 (the core gate's vectors pass 32768 and 65535),
  for *r* = 0 and, for the others, those bits with 0x8000 set; `tick` as section 3 states; and arguments *6r* to *6r*+5,
  each 0 past `count`.
- **Ring indices** are `tail` mod 4096; the counters are 32-bit and only grow.
- **Sizes of the arena and the load region** are rounded up to a multiple of 8.
- **Texts** (observable): the messages of the full queue, the full arena and the absent queue and arena are those of
  `kit:docs/module-abi.md`, section 19, "What each slot does"; the two `load_data:` texts of `LoadAlloc` are section 13's.
- **Network stubs.** Each network slot sends nothing and writes nothing; `SendScriptCall` and `SendScriptCallByName` return 0.
- **Parsers.** The text of a TDF file is read as 4.10 states, the comments first; a field's name and value are trimmed of spaces, tabs, carriage returns and line feeds only. A lookup compares names with ASCII letters folded and no other byte folded (Unrecorded for bytes above 127). A text reads as an integer
  or a double as a C `atoi` and `atof` read it, to the digits that make a number. The default of `TdfRecord_GetFieldDouble` is returned as it was passed (Unrecorded for a NaN default).
- **GAF.** A table's count, a cursor's index and ticks left and a frame's duration are unsigned 16-bit words, a frame address and an animation address 32-bit words, all little-endian; the offsets are those of 4.10. The text of a refused address is `load_data: ` and the address in lower-case hexadecimal, with no prefix or leading zeros.
- **Paths.** `BuildDataPath` writes `dir` + `\` + `name`, and with an extension the path cut at its last `.` + `.` + `ext`: `gamedata\meteor` with `tdf` is `gamedata\meteor.tdf`.
- **The world views** (4.9) copy words: the floats `Wind`, `Tide`, the ten floats of `TypeInfo`, and `buildLeft` and `extraction` of `UnitInfo` are
  written with the bits they have in the block, with no arithmetic on them.

## 6. Quirks

- **Q1.** A size of 0 is a size like any other for `SimAlloc`, `SimRealloc` of null and `LoadAlloc`: each returns a new
  address that is not null, and `LoadAlloc` advances by 8.
- **Q2.** Seeding the generator of `RandomInt` sets the lowest bit of its word, so two seeds that differ only there give the
  same generator (`specs/engine-core.md`, Q2).
- **Q3.** `SimRealloc` zeroes the bytes past the size the allocation was last asked for, not past the space it holds: an allocation
  shrunk and grown again reads 0 where it grew.
- **Q4.** The kinds that `RecordSimEvent` ignores are 24 (a gap in the numbering) and everything above 35.
- **Q5.** A match load that opens before any process-start load has closed leaves the fill mark as it is.
- **Q6.** `NextUnit` of a player's last slot is not 0 and not the player's first slot: it is the record after the last, the first of the next
  player's, and for the last player one past its range (`walk_end`).
- **Q7.** `UnitInfo` answers 0 for a unit no longer in play but still fills `EconUnitInfo` from its record, so a caller that ignores the result
  reads what that record holds, which `world_unit_info` judges.
- **Q8.** `pathworld.UnitState` takes `footprintX` and `footprintY` from the movement class and not from the unit's own footprint.
- **Q9.** Of two fields of a record that differ only in the case of their names, both are kept, and a lookup finds the one placed first by the rule of 4.10 (the one most recently kept as new), not the first in the file: `Name=first; name=second;` reads `second` (vector `tdf_values`).
- **Q10.** A field with no value reads as 0 as an integer and a double and as the empty text as a string, and does not take the default; `0x10` reads 0 and `42abc` reads 42.
- **Q11.** A comment mark blanks a comment wherever it lies, in a value too, before any field is read, so a `//` in a value ends it at the line's end.
- **Q12.** `TdfFile_SelectRecord` that finds nothing leaves no record current, and the select after it looks in the root.
- **Q13.** A second `TdfFile_LoadFile` into a file frees the first load's records and leaves no record current; a load of a missing or empty file changes nothing (`tdf_reload`, `tdf_not_read`).
- **Q14.** `StepGafSequence` of a cursor that is on its last tick on a frame that is not followed by one, in an animation that does not loop, gives up the animation (its address becomes 0) and returns 1; the cursor then shows no frame.
- **Q15.** `InitGafSequence` with an index not below the frame count starts the first frame, not the last.

## 7. Examples

Examples 1 to 4 and 13 to 20 are vectors of the kit's core gate that run the module's slots through the host; the rest are its recordings.

1. **A stream.** `kit:reference/core/rand.json`, `main-seed-1`: the host seeds the word at 0x10 with 1. The first `GameRand(0)`
   sets it to 1 × 214013 + 2531011 = 2745024 and returns 2745024 >> 16 = 41; the eighth leaves 1924036713. `load-seed-1`
   does the same at 0x14.
2. **The generator.** `int-seed-1`: seed 1 gives *g* = (1 XOR 0x66e29572) OR 1 = 1726125427. `RandomInt(0)` and `RandomInt(1)` give 0 and
   leave it. `RandomInt(2)`: *q* = 13509, *t* = 633464266, result 0; the next `RandomInt(2)` gives 1 and leaves 1557480483.
3. **Two records.** `kit:reference/core/events.json`, `two-record`: at tick 9 (`Game.ticks` 9), an event of kind 3, flags 1 and
   seven arguments leaves `tail` 2 and the records `[3, 1, 9, [18953, ...]]` and `[3, 32769, 9, [68075, 0, 0, 0, 0, 0]]`.
4. **A full queue.** `test-overflow`: 4095 one-record events and then one more leave `tail` 4096; the next call, in test mode, ends the run
   with the queue's text; in `play-overflow` it leaves `dropped` 1, then 2.
5. **The load region.** `kit:reference/core/host/`, vectors `load_alloc_exact` and `load_alloc_full_by_one`: the host's class
   word table (196 bytes, 200 rounded) takes the first 200 bytes, `LoadAlloc(62914560)` the next, and `LoadAlloc(4194104)`
   ends at 200 + 62914560 + 4194104 = 67108864 and is allocated; `LoadAlloc(4194105)` rounds to 4194112 and 67108872 exceeds the region,
   so it ends the run with `load_data: the region is full`. `load_alloc_full_unsigned`: `LoadAlloc(-1)` is the size 4294967295, which the region cannot hold.
6. **The mark.** `load_alloc_again`: the first match's `InitMeteors` allocates 24 and 40 bytes; the second match's load begins
   with the fill mark back at the mark, so it gets the same two addresses, in zeroed bytes.
7. **Allocation.** `alloc_zero`: `SimAlloc(0)` is not null; `free_twice`: a second `SimFree` of an address already returned
   does nothing.
8. **Ignored events.** `record_event_kind`: kind 36 changes nothing; `record_event_null_array`: kind 1 with a null array and
   count 3 changes nothing; `record_event_kind_24`: kind 24 changes nothing; `record_event_kind_zero`: kind 0 with one argument, 5, is queued;
   `capture_null_offset`: `SimCaptureAlloc(8, 0)` returns 0.
9. **A snapshot.** `kit:tests/replay/los_radar/ai-antinuke-intercept.txt`, `i services.SimCaptureAlloc 104 = snapshot#1` at the start
   of a drain interval: `used` is 0, so the offset is 0 and `used` becomes 104.
10. **The walk.** `kit:reference/core/host.json`, vectors `walk_empty`, `walk_end` and `walk_removed`: an economy fixture walks player 0's slots
    `Unit#1` to `Unit#3` with `FirstUnit`, `LastUnit`, `NextUnit` and `UnitInfo`, then calls `UnitInfo` on the slot after the last, and
    returns the slots it visited, plus 100 for each unit in play, plus 10000 when the slot after the last holds a unit in play. With no unit in
    play the result is 3; with `Unit#1` to `Unit#4` in play, 3 + 300 + 10000 = 10303 (`NextUnit` of `Unit#3` is `Unit#4`, not 0 and not
    `Unit#1`); with `Unit#2` removed (`flags` 0x221), 3 + 200 = 203 (the walk goes on past it, and `UnitInfo` answers 0 for it).
11. **A unit's state.** `kit:tests/replay/pathfinding/orders-move-attack.txt`, the call due at tick 181: `i pathworld.UnitState 3385864 = 1`,
    `o out (1,(210,87),1030,780,2,2)`: player 1, cell (210, 87), heading 1030, class 780 and footprint (2, 2). Then `i pathworld.SeenSize` gives
    `o width 112` and `o height 51` on a map of 224 by 102 cells, and `i pathworld.Seen 1 105 43 = 1` reads bit 1 of entry 43 × 112 + 105.
12. **A player's info.** `kit:tests/replay/economy/console-economy.txt`, `i econworld.PlayerInfo 0 = (1,1,0,1,0,0,0,1,1)`: active, controlled
    locally (1), index 0, human, sharing nothing, in the game, storage on. `kit:tests/replay/economy/edges-economy-targeting.txt`, the call
    at tick 5 of `UpdateMetalExtraction(Unit#2)`: `CellMetal(-1, -1)` is −1 (off the map), and a cell inside gives 3.
13. **A TDF read.** `kit:reference/core/host/tdf/gamedata/walk.tdf.txt` (read by `tdf_walk` and the vectors after it, the text of `walk.tdf`): `TdfFile_LoadFile` of `gamedata\walk.tdf` gives 1 and `TdfFile_SelectRecord` of `meteor` finds
    `[Meteor]`. `Weapon` reads `Hailstone` and gives 1, `Radius` (written `  250 `) reads 250, `Density` 1.5, and a missing field gives its default: `Absent` as a double with the default 2.5 gives 2.5 and as an integer with 7 gives 7.
14. **Two names of one spelling but the case, and the readings of a text.** The same record has `Name=first;` then `name=second;`: the string read of `NAME` gives `second`. `Trail=42abc;` reads 42 as an integer and 42 as a double, `Hex=0x10;` reads 0 and 0, `Weapon=Hailstone;`
    reads 0 and 0, and `Radius` as a double gives 250 (`tdf_values`; `kit:reference/files/formats.json`, vector `tdf`, gives the other values of this kind with their bits).
15. **A cut string.** `tdf_string`: `Weapon` read with `size` 5 and the default `dflt` copies `Hail` and gives 1; `Absent` with the default `dflt` copies `dflt` and gives 0; `Absent` with a null default copies nothing and gives 0.
16. **Selecting.** `tdf_select`: from the root, `Meteor` is found (1); then `INNER` finds `[Inner]`, the first of the two records named so in file order (1), whose `Duration` is 7.25 and `Label` is `inner text`; `Missing` finds none (0) and leaves no record current; `Other`
    is then looked for in the root (1) and its `Radius` is 3; `Meteor` inside `Other` finds none (0), and `Meteor` again, in the root, finds one (1): the six results read 1, 1, 0, 1, 0, 1. The root has no fields: its `Radius` is the default (the module reads the root through the layout's `root` word, since a select never makes it current).
17. **A reload and a file that is not read.** `tdf_reload`: `walk.tdf` loaded twice into one file; after the second load no record is current, so `Inner` is not found (it is inside `Meteor`) while `Other` is, and the reads answer from the second load's records (`Weapon` `Hailstone`, `Radius` 250 of
    `Meteor`, 3 of `Other`). `tdf_not_read`: the load of a file no archive or directory has, and of the empty `empty.tdf`, each gives 0 and leaves the file's three words 0.
18. **A parse error.** `tdf_parse_error`, the text of `bad.tdf` (`[Meteor]`, `{`, `Weapon Hailstone;`, `}`): the run ends with `Parse error in .TDF File! Data field - '=' not found - name = 'Meteor' from file gamedata\bad.tdf`.
19. **A path.** `build_data_path`: `BuildDataPath` of `gamedata`, `meteor.old` and `tdf` gives `gamedata\meteor.tdf`; with an empty extension or a null one, `gamedata\meteor.old`; of `game.data`, `meteor` and `tdf` gives `game.tdf`.
20. **A sequence.** `gaf_own` (a table of three frames made with `LoadAlloc`, durations 2, 1 and 3, the loop byte 1): `GetGafFrame` of index 2 gives the third frame's address, and of 3 and -1 gives 0; `InitGafSequence` at index 1 leaves the cursor at index 1 with 1 tick left; four
    `StepGafSequence` calls give 1, 0, 0 and 1 (the first moves to index 2 with 3 ticks, the next two count them down, the last wraps to index 0 with 2 ticks) and `GetGafSequenceFrame` gives the first frame. `gaf_not_load_address`: a table whose first frame address is 0x14000000, past the fill mark, ends the run at
    `GetGafFrame` of index 0 with `load_data: 14000000 is not a load address`.
21. **Recorded reads.** `kit:tests/replay/wind_meteors/meteors-hailstorm.txt`: `BuildDataPath "gamedata" "meteor" "tdf" = "gamedata\\meteor.tdf"`, `TdfFile_LoadFile` of that path gives 1, `TdfFile_SelectRecord` of `Default` gives 1, and `TdfRecord_GetFieldInt` of `MeteorRadius` with the default 0 gives 300 (the replayer
    answers them; the host vectors above make the module do it).

22. **A refusal.** `kit:docs/core-gate.md`, "engine_setup": a file that gives `difficulty 3` on its fifth line gives `{"status": 2, "line": 5}`; one with no `ticks` line gives `{"status": 2, "line": 0}`. Two wrong lines give the first (vector `two_errors_first_named`).
23. **The local player.** A file whose slots 0 and 1 are `ai` and slot 2 `human` gives `{"status": 0, "local": 2}`; slots 3 and 5 both `ai` give `local` 0; slot 0 `human` and `remote` with slot 1 `human` gives 1; a `local_player 1` line gives 1 (vectors of `parse_accepted`). A `frontend 1` file gives `{"status": 0}` with no `local`.
24. **A plan.** `kit:reference/core/engine_setup.json`, `plan-list` of `duel-great-divide`: 68 lines, from `units.RefreshUnitInfo()`, `mission.SetMissionType(2)`, `mission.LoadMissionByName(block text "Great Divide") = 1` and `seat 0` to `players.RebuildAIFeatureCells()`; `[open 1]` starts the line of `features.LoadFeatureFileList()`, the 32 `engine.MoveClass` lines read 1 for classes 0 to 14 and 0 for the rest, and the same scenario with the seat 1 (`plan_seat`) differs in its `seat 1` line alone.

The recordings do call `SimAllocTagged`, `SimRealloc` of a live address, 13 of the 22 network slots and `SendScriptCall*` (which return 0), but the
replayer answers those calls, so they do not judge the module. The parser slots are judged the same way: by a core that embeds the module, by the kit's TDF fixtures (`kit:reference/core/host/tdf/`) through the `host` vectors of examples 13 to 20, and by what the recordings of `wind_meteors`, `weapons`, `features` and `los_radar` carry of their answers. The world view slots are judged by a core that embeds this module and plays a scenario, and by what the recordings and the core gate's `host` vectors carry of their answers: the walk vectors (example 10) and the query vectors judge every world view answer that a module of the reference reads, and the kit's replay core answers each world view call but `econworld.Emit`, `pathworld.BeginSearch`, `pathworld.EndSearch` and `MoveClass` once a recording's lines have run out (`kit:docs/core-gate.md`, "The world view vectors"). A nonzero `SearchStepLimit` is judged by the vector `path_search_steps`, and `SharingEnabled` of a test-mode run whose scenario has a remote slot by the `play` traces of the scenarios that have one. Unrecorded, so unjudged: `MoveClass`, which has one reader, the HPA* pathfinder demo, and which no vector judges (`kit:docs/module-abi.md`, section 19, "What no vector judges"; `LineOfSight` and `TerrainPass` are judged by `path_los` and `path_terrain`), and `PathUnitState.player`, which `UnitState` fills and which 3.1c's pathfinder never reads. Still judged by no recording or vector
(`kit:docs/core-gate.md`, "Known limits", is the kit's own list): the point at which a block runs out (only a request larger than the block, `alloc_past_block`, and a free chunk that serves a request, `free_chunk_reused`, are judged), a long churn of mixed sizes in a nearly full block, the 22 network stubs (only the check of their pointer arguments is judged, `weapon_fire_origin` and the other refusal vectors), the capture and restore of a block (`alloc_dirty_again` judges what a restore must keep true of the allocator), and what `LoadEnd` at depth 0 does to the mark (`load-end-at-depth-0` leaves it unjudged).

Unrecorded, so unjudged, for the parsers: a field read straight into the root, and an empty select name, key or record name; the depth of nesting and the time a large file takes; the white-space characters that precede a number beyond space, tab and line break; the reading of a double to the last bit, beyond the values the kit stores; a `BuildDataPath` call of `weapons`, and the calls of `players`, `mission`, `features`, `weapons` and `los_radar` with a file or table the module itself made, which no recording of a module run shows; what happens to the handles of the records a second load freed: whether and when the host releases them, and whether they count towards the 32, is the host's and Unrecorded (`kit:docs/module-abi.md`, section 8.1); a text that fails to parse in any way but a field with no `=` (the texts of the other four causes; a `;`, `]` or `=` that lies past a `}`, a `[`, or a line end); a `}` in the root; a 0 byte in a file; a file that has a size and cannot be read; a name or key with a byte above 127;
an integer above the 32-bit range, a double with an exponent, more than 17 digits, a leading point, `inf` or `nan`; the bytes `TdfRecord_GetFieldString` writes after the value's first 0 byte; a field with an empty name; a frame table's address that fails the load address check when the index is also out of range; a frame
address of `GetGafSequenceFrame` that is not a load address; the index a cursor holds after its animation is dropped; an animation with a frame count of 0; and the module's reading of the game's own TDF files, which the recordings show answered by the replayer and not by the module.

## 8. Kit version

Kit `interfaces-v276` and `reference-traces-v133`. The interface is `kit:interfaces/engine.h`, version 1.5, and the contract
of the module is `kit:docs/module-abi.md`, section 19. `services` 4.8, `network` 2, `sim_events` 1.0, `rand_stream` 1.0.
`econworld` 5 and `pathworld` 4 (the majors of `kit:interfaces/economy.h` and `kit:interfaces/pathfinding.h`) are those of the world views of section 4.9, which was written at this pair from `kit:layout.json`, the two
headers and the recordings it names. `files` 3 (`kit:interfaces/files.h`) is the major of the two calls of the module's `files` imports. The parsers of section 4.10 were written at this pair from `kit:interfaces/services.h`, `kit:docs/module-abi.md`, sections 9.3 and 19,
`kit:docs/files-gate.md` and the `host` vectors of `kit:reference/core/host.json` that `kit:docs/core-gate.md`, "The parser vectors", lists. The refusal of a handle word of a layout and the record numbering over a replay of section 4.10 are stated at `interfaces-v283` and `reference-traces-v139`.
