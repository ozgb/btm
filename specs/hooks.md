# hooks

This spec is part of Milestone 3 ("Mods", #1) and of the mods MVP (#251). It is behind the `mods` build
feature: a build without it has no hook, and every module plays as its own spec states (`specs/mods.md`
says what the feature covers). With it, and a mod set that has no handler, the game also plays as the
module specs state: the same traces, the same random draws and one check per unused hook.

## 1. Role

A hook is a point where a module stops at a decision or an event, asks the mods' code, and goes on with the
answer. The engine runs the *handlers* that the resolved mod set (`specs/mods.md`) puts on the hook, in a fixed
order, combines their answers by the hook's kind, and hands the result back to the module. A handler reads
state and answers at once. It changes engine data only by sending effects, which the engine applies, each
checked by the module that owns the data, when the module's run is over. Each mod also has a synced random
stream, a store that other mods can read, and a hook state record, all saved and covered by the sync hash.
This spec defines the hook kinds, how a module raises a hook, how handlers are called and combined, what
they may read and change, errors and limits, and the catalogue of hook points.

Terms used below:

- A **mod set**, **mod** and **load order** are those of `specs/mods.md`. A mod's **index** is its position in the
  load order, from 0.
- A **handler** is one entry of a mod's hook handler list (`specs/mods.md`, the mod manifest): a hook name, the
  part that answers it (a WASM module of the mod, or a Lua script that the Lua runtime runs, `specs/lua.md`), and
  for a WASM module the name of the export. A mod may have several handlers on one hook.
- The **raising module** is the module that raises a hook: a subsystem module, or the engine's native code when it
  runs a subsystem itself (a `blocked` entry, `kit:docs/module-abi.md`, section 4.2). Native code follows the same
  rules: it reads the same hook-active word and calls the same dispatch.
- A **module run** is one outermost slot call: a call the engine makes into a module that is not made while an
  import of another call runs (`specs/engine-core-transition.md`, section 4.3). Slot calls that one module makes
  of another through its imports belong to the run of the outermost one.
- A **unit number** is a unit's slot in the unit pool: the unit at block offset `Game.units` + 280 *k* has unit
  number *k* (280 is the size of `Unit`, `kit:layout.json`). No unit is −1.
- A **hooking build** of a module is its **mods build**: the module's build with btm's `mods` feature, the one that
  runs with a set other than the base set (`specs/mods.md`, section 4.5), which reads `g_modRegion` and raises the
  hooks this spec gives it. At version 1.13 those are targeting, units, scripts, orders, weapons, economy, features, players and ai. A module's spec, or this spec's
  catalogue (section 4.9), states each raise.

## 2. Interface

### Kinds of hook

| Kind | The engine's answer | A handler's answer | The result |
| --- | --- | --- | --- |
| Event | none | none | none: the handlers are told that something happened |
| Allow | allowed, refused, or refused and overrulable, per item | per item: no opinion, yes or no | per item: allowed or refused (section 4.4) |
| Value | a 32-bit value per item | per item: a 32-bit value | per item: the value the last handler left (section 4.4) |

A hook is **batched** when one raise carries a list of items, each with its own answer. A hook with no item
words (section 4.9) carries one item, the raise itself.

### The `hooks` import group, version 1.13

The group's major is 1: a module built against it lists `"hooks": 1` in its manifest entry's `majors`, as for any
other group (`kit:docs/module-abi.md`, section 10). Its signatures, as the game manifest's `signatures` table
writes them:

```
"hooks": {
  "Raise": [["int", "linear", "int", "linear"], "int"],
  "Random": [[], "int"],
  "Send": [["linear", "int"], "int"],
  "Outcome": [["int"], "int"],
  "Self": [[], "int"],
  "FindMod": [["linear"], "int"],
  "Store": [["int"], "linear"],
  "StoreSize": [["int"], "int"],
  "StoreWrite": [["int", "linear", "int"], "int"],
  "Log": [["linear", "int"], "void"]
}
```

| Import | Who may import it | Used for |
| --- | --- | --- |
| `Raise(hook, args, count, answers)` | a raising module only | raising a hook (section 4.2) |
| `Random()` | a handler module and the Lua runtime | a draw from the calling mod's script stream (section 4.7) |
| `Send(effect, size)` | a handler module and the Lua runtime | sending an effect, applied after the module run (section 4.5) |
| `Outcome(ticket)` | a handler module and the Lua runtime | whether a sent effect was applied (section 4.5) |
| `Self()` | a handler module and the Lua runtime | the calling mod's index |
| `FindMod(name)` | a handler module and the Lua runtime | the index of the mod whose manifest name is the zero-ended text at *name*, or −1 when the mod set has none |
| `Store(mod)` | a handler module and the Lua runtime | the address of mod *mod*'s store, 0 when *mod* is no index or its store has size 0 (section 4.8) |
| `StoreSize(mod)` | a handler module and the Lua runtime | the size of mod *mod*'s store in bytes, 0 when *mod* is no index |
| `StoreWrite(offset, src, size)` | a handler module and the Lua runtime | writing the calling mod's own store (section 4.8) |
| `Log(text, size)` | a handler module and the Lua runtime | a line of the calling mod's on the error stream (below) |

An import list is exact (ABI section 9.1), so a module imports only the names it uses. The loader refuses a
handler module, or the Lua runtime, that imports `Raise`, and a raising module that imports any other name of the
group (`manifest`, `kit:docs/module-abi.md`, section 5.2). Every import but `Raise` acts for the mod whose handler is
running. The Lua runtime's `Start` and `Load` calls for a mod at the match load (`specs/lua.md`, sections 4.1 and 4.2)
count as a handler of that mod running for every import but `Send`: `Random`, `Self`, `FindMod`, `Store`, `StoreSize`,
`StoreWrite`, `Outcome` and `Log` act for the mod being loaded, and `Send` refuses the call there. Called when no handler is
running, each of them refuses the call (a trap with the text of `kit:docs/module-abi.md`, section 13,
`import <name>: no handler is running`).

**`Log`** writes the `size` bytes at *text*, as UTF-8, on the error stream of the program, on every machine that plays the match: one line, with the
mod's name and the tick (`specs/mods.md`, section 4.20). A control character in it is written as a space, and a byte that isn't UTF-8 as U+FFFD. It is written at once, so
a call that fails or traps later has its lines still. Of a text only the first 1024 bytes are written, and of a mod only the first
100 lines of a tick, with one line more that says that the others are left out. It gives nothing back, changes no state, and does the same for the
caller whatever is written, so nothing in a match can depend on it. A negative `size`, or a text that runs past the module memory, refuses the call.

### A raising module's manifest entry

A hooking build's entry is the module's plain entry with these additions, and nothing else:

- `majors` has `"hooks": 1`.
- `imports` has `"hooks": {"Raise": [["int", "linear", "int", "linear"], "int"]}`.
- `data` has two more words after the module's others: `g_modRegion`, the mod region's start (`specs/mods.md`,
  section 3.1), then `g_hookWords`, the address of hook-active word 0 (section 3.1). The engine writes them before
  each slot call, as it writes the other data words (ABI section 8.2).
- `raises`: the names of the hooks the module raises, in catalogue order (section 4.9). The resolver uses it in
  section 4.10.
- `fuel_budget` and `size_budget` may be larger.

### A handler module's manifest entry

A mod's WASM module that answers hooks is a **relocatable** module of the resolved module set: one file works at any
window. It is built position-independent, as `wasm-ld --experimental-pic -shared` leaves it, without bulk memory, and
imports `env.__memory_base`, an immutable `i32` that the engine sets to its window's address (`specs/mods.md`,
section 3.4). It may also import:

- `env.__stack_pointer`, a mutable `i32`, which the engine sets to the window's end before every call of the module
  (each handler call and each relocation call below), so a trap that leaves it lowered costs nothing later;
- `env.__table_base`, an immutable `i32`, which is 0;
- `env.__indirect_function_table`, a `funcref` table of at most 1024 slots, which the engine creates for this module
  alone and never shares;
- `GOT.mem.<word>` for any of its data words: an `i32` holding that word's address.

Its data words are exported `i32` globals whose values are offsets in its window; the engine writes each word at
`__memory_base` plus its offset. If it exports `__wasm_apply_data_relocs` or `__wasm_call_ctors` (no arguments, no
result), the engine calls them, in that order, once, after instantiation and before any handler, with the module's
fuel set to its `fuel_budget`; a trap there refuses the set, with the line
`mods: <mod>: module <part> traps in <export>: <trap>`. A module may define its own table instead of importing one;
either way its table is its own, never the shared one, so an indirect call reaches only its own functions, never a
base module's, and a handler changes engine data only through `Send` (section 4.5). It has no `data_base` and no
`table_base` in any manifest. It keeps the module ABI: metered by fuel rule version 1, exporting `__fuel_set` and
`__fuel_get`, and keeping the canonical-NaN rule, version 1, which the loader judges as for every module
(`specs/engine-core.md`, section 4.9). Its entry:

- `exports`: the exports its mod's handler list names, in the order they are first named there.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase`, as every module (ABI section 8.2), then `g_modRegion`,
  the mod region's start (`specs/mods.md`, section 3.1), through which it reads its mod's settings words in the mod
  table's entry at its index (`specs/mods.md`, sections 3.4 and 4.7).
- `majors`: `"hooks": 1`.
- `imports`: names of the `hooks` group other than `Raise`, and nothing else. A handler module imports no
  `services` name and no interface group.
- `fuel_budget`: the fuel of one handler call (section 4.6), from 1 to 2147483647. It is required.
- `publishes`: none. A handler module sends through `hooks.Send`, never `services.Emit`.

Each handler export has the kinds `[["int", "linear", "int", "linear", "linear"], "int"]`:
`handler(hook, args, count, current, out)` (section 4.3).

The loader refuses a handler module (`specs/mods.md`, section 4.14) that, checked in this order:

1. doesn't import `env.__memory_base`, with the line
   `mods: <mod>: module <part> doesn't import env.__memory_base, so it isn't relocatable`;
2. has an export other than its handler exports, `__fuel_set`, `__fuel_get`, `__wasm_apply_data_relocs`,
   `__wasm_call_ctors` and its data words;
3. has a data word other than the five above, or one whose offset + 4 doesn't lie within its window;
4. has an import other than the shared memory, the relocation imports above (a table import of more than 1024 slots
   is refused) and the `hooks` names its entry lists;
5. has a data segment that is passive, or whose offset is not `__memory_base` or `__memory_base` plus a constant, or
   that doesn't lie wholly inside its window measured from `__memory_base`; or an element segment that targets a table
   other than its own, whose offset is not a constant or `__table_base` plus a constant, or that runs past the
   table's size;
6. has a memory it defines itself; a table of more than 1024 slots; a `memory.grow`; a table write (`table.set`, `table.grow`,
   `table.fill`, `table.copy` or `table.init`); a start function; a write of an imported global other than `__stack_pointer`, which the
   engine sets before each call; or a mutable global it defines other than its fuel counter, since the engine can neither reset nor
   save such a memory or global, so state outside the window and the stores would persist across matches and escape saves and
   the sync hash;
7. has fuel metering other than rule version 1's (ABI section 11): `__fuel_get` and `__fuel_set` must be exactly a
   read and a write of one mutable `i64` global that the module defines; every other function must take the rule's
   step at its entry and at the top of every loop; no other instruction may write that global; and nothing in the module
   may reach `__fuel_set`, which is the engine's to call: no function calls it (`call` or `return_call`) or takes a
   reference to it (`ref.func`), and no element segment of any kind, global or table starts with one. A function that
   does is the one the line names; for a reference held outside the functions the line names `__fuel_set`.

But for item 1, the line names the mod, the part and the first such item: `mods: <mod>: module <part> has <item>, which
its entry doesn't allow`, where *item* is `export <name>`, `data word <name>`, `import <module>.<name>`, `data segment
<index>`, `element segment <index>`, `memory <index>`, `table <index>`, `memory.grow in function <index>`, `a write of an imported global in function <index>`, `mutable global <index>`, `table write in function <index>`, `a start
function`, or `fuel metering in function <index>`, function, memory and table indices counted as the module's own index spaces
count them. The `__wasm_apply_data_relocs` and `__wasm_call_ctors` calls come after these checks.

### Events

None. No sim event kind is recorded by the hook dispatch. A handler's effects are events of the modules that
own them (section 4.5), and those modules record whatever their specs say.

### Fuel and NaNs

The dispatch is the engine's and burns no module fuel. A raising module's `Raise` call is an import, so the
raising module burns nothing for the handlers' work; building the argument list burns its own fuel by rule
version 1. Handler fuel is section 4.6. Every module this spec names keeps the canonical-NaN rule, version 1
(`specs/TEMPLATE.md`, section 2, "NaNs").

## 3. State

### 3.1 The hook-active words

The hook-active words are 32-bit little-endian words in the mod region (`specs/mods.md`), fixed when the mod set
is resolved and never written during a match:

| Word | Value |
| --- | --- |
| 0 | the number *N* of hook ids of the `hooks` version the engine implements: 38 at version 1.13 |
| *h*, for 1 ≤ *h* ≤ *N* | the number of handlers, over every mod of the set, on the hook whose id is *h* (section 4.9); 0 when it has none |
| *N* + *h*, for 1 ≤ *h* ≤ *N* | the address of hook *h*'s interest bitset (section 3.5), or 0 when word *h* is 0 |

A hook is **unused** when its word is 0. The words keep their values when a mod is dropped (section 4.6). With a mod
set that has no handler, *N* is still 38 and every other word is 0. Words *N* + 1 to 2*N* are written when the
region is laid out, and the bitsets they point at as section 3.5 says. Their values follow from the mod set alone,
which the mod-set digest covers; whether the sync hash reads them as well is `specs/mods.md`'s.

### 3.2 A mod's hook state record

Each mod of the set has one hook state record, 1048 bytes, in the mod region (`specs/mods.md` places it), zero
at the start of a match except as stated:

| Bytes | Field | Type | Meaning |
| --- | --- | --- | --- |
| 0 to 3 | `status` | unsigned 32-bit | 0 while the mod runs; 1 once it is dropped (section 4.6) |
| 4 to 7 | `sent` | unsigned 32-bit | the number of tickets issued in the match (section 4.5) |
| 8 to 15 | `stream` | unsigned 64-bit | the mod's script stream (section 4.7); set at the match load |
| 16 to 19 | `tickFirst` | unsigned 32-bit | `sent` as it was when the current tick began |
| 20 to 23 | `storeMarked` | unsigned 32-bit | 1 when `StoreWrite` has written the mod's store since its store digest was last made, else 0 (`specs/mods.md`, section 3.5) |
| 24 to 1047 | `outcomes` | 1024 bytes | ticket *t*'s outcome at byte 24 + (*t* − 1) mod 1024: 0 refused, 1 applied, 2 waiting |

### 3.3 A mod's store

Each mod has a store of the size its manifest gives (`specs/mods.md`), from 0 to 1048576 bytes, in the mod region,
zero at the start of a match. Only the mod's own handlers write it (section 4.8).

### 3.4 What is kept between ticks

The hook-active words, every mod's hook state record and store, and the state the Lua runtime keeps for each mod
(`specs/lua.md`). The records, the stores and the Lua state affect the simulation, so saved games cover all three.
The sync hash, on the sync ticks, covers the records, the stores' digests, made again after a tick that wrote them,
and each mod's Lua arena's digest, which changes only through its mod's calls and is made again once in every 30 ticks,
the mods taking turns (`specs/mods.md`, section 3.5, places them and gives the hash and save). Nothing else of the dispatch lasts past a
module run: the hook buffer (section 4.3) and the queue of sent effects (section 4.5) are empty when each module
run ends. A handler module keeps nothing of its own between calls: its statics are checked as every module's
are (ABI section 12).

### 3.5 Subjects and filters

Each hook has a **subject**, one of its fixed words (section 4.9), with a **range** of 0 to *R* − 1:

| Hook | Subject | *R* |
| --- | --- | --- |
| `CanTarget` | the weapon's ID, fixed word 3 | 256 |
| `CobGetValue` | the value number, fixed word 2 | 65536 |
| `CobSetValue` | the value number, fixed word 2 | 65536 |
| `UnitCreated` | the new unit's type, its `unitDefIndex`, fixed word 2 | 65536 |
| `AllowReclaim` | the reclaiming unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `CanFire` | the weapon's ID, fixed word 3 | 256 |
| `CanReachOutOfWater` | the weapon's ID, fixed word 3 | 256 |
| `ProjectileLeavesWater` | the weapon's ID, fixed word 2 | 256 |
| `VeterancyLevel` | the unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `DeathWeapon` | the dying unit's type, its `unitDefIndex`, fixed word 4 | 65536 |
| `GameFrame` | the tick's phase, fixed word 2; it is never 30 or 31 | 32 |
| `UnitFinished`, `UnitDestroyed`, `UnitTransfer`, `UnitDamaged`, `DamageAmount` | the unit's type, its `unitDefIndex`, fixed word 2 | 65536 |
| `WeaponFired` | the weapon's ID, fixed word 3 | 256 |
| `WeaponSlotsForOrder` | the unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `ResourceIncome`, `PlayerDefeated`, `MatchResult`, `PlayerLeft`, `MatchEnded` | the player's number, fixed word 1 | 32 |
| `GameStart` | the game type, fixed word 1; it is 1, 2 or 3 | 32 |
| `FeatureDestroyed` | the feature type's number, fixed word 1 | 65536 |
| `AllowCommand` | the command, fixed word 2; it is 1 to 7 | 32 |
| `AllowBuild` | the type of the unit to be built, its `unitDefIndex`, fixed word 3 | 65536 |
| `AllowPatrolWork`, `AllowGuardMove` | the patrolling or guarding unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `AllowSiteClearing` | the type of the unit to be built, its `unitDefIndex`, fixed word 3 | 65536 |
| `ProjectileHit`, `ProjectileCreated` | the weapon's ID, fixed word 2 | 256 |
| `WorkAmount` | the working unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `AIBuildRating` | the type that is rated, its `unitDefIndex`, fixed word 3 | 65536 |
| `AIBuilderLimit`, `AllowComputerPlay`, `ComputerTurn` | the player's number, fixed word 1 | 32 |
| `AIStockpile` | the unit's type, its `unitDefIndex`, fixed word 3 | 65536 |

A subject below 0 or at or above *R* is **out of range**.

A handler's **filter** is the set of subjects it is called for:

- **every subject**, when the handler gives no filter or a list of subjects that is empty: no guard;
- **the listed subjects**, when it gives a list that is not empty, each in the hook's range;
- **a key**, for a hook whose subject is a weapon ID or a unit type: every subject whose custom-key list holds that key,
  whatever its value (`specs/units.md` and `specs/weapons.md`, "The custom keys"). This set may be empty, and then the
  handler is never called: an empty key filter is not "no guard".

An out-of-range subject is in a filter of every subject and in no other. A WASM handler's filter is the `filter` of its
handler object (`specs/mods.md`, the mod manifest), and a Lua handler's is the one its script registers (`specs/lua.md`,
`Mod.on`).

**The handler filters** keep every handler's filter, one record per handler in the hook handler order (`specs/mods.md`
places them in the mod region, section id 19), each at a multiple of 64:

| Bytes | Field | Meaning |
| --- | --- | --- |
| 0 to 3 | `hook` | the hook's id |
| 4 to 7 | `mod` | the handler's mod's index |
| 8 to 11 | `kind` | 0 every subject, 1 the subjects whose bits are set (none, for an empty set), 2 a key |
| 12 to 15 | `keyLength` | the key's length in bytes for kind 2, else 0 |
| 16 to 79 | `key` | the key, in lower case as custom-key names are, then 0 bytes |
| 80 on | `subjects` | *R* / 8 bytes: subject *s* is in the filter when bit *s* mod 8 of byte 80 + *s* div 8 is 1; every bit 0 for kind 0 |

**The interest bitsets** (`specs/mods.md` places them, section id 18) hold, for each hook that has at least one
handler, in increasing order of id, *R* / 8 bytes at a multiple of 64: bit *s* mod 8 of byte *s* div 8 is 1 when *s* is
in the filter of any handler on the hook, of any mod. Hook-active word *N* + *h* is the address of hook *h*'s bitset,
or 0 when the hook has no handler (section 3.1).

Both are written by the engine at the **mods' load point** of the match load: after row 13 of the load's table in
`specs/engine-play.md`, section 4.3, and before row 14, the start units. That is after the load slots that write the
custom keys (`weapons.LoadWeaponTypes` in row 5 and `units.LoadUnitTypes` in row 7), and no row before it reaches a
hook point. When the set has the Lua module, the Lua runtime's `Start` and `Load` calls (`specs/lua.md`) run there
first, and both are written after the last of them. The engine writes bytes 0 to 7 of every record and the whole
record of each WASM handler. For each Lua handler of the manifest whose mod is not dropped (its hook state record's `status` is 0), in the hook
handler order, it calls the Lua runtime's `Filter` export (`specs/lua.md`), which writes the record's bytes 8 on, filling a key filter's subject bits from
the custom-key tables, and returns 0; when `Filter` returns 1 it has written nothing, and the engine writes `kind` 1
with every `subjects` bit 0 (below). For a Lua handler of a dropped mod (`status` 1) it doesn't call `Filter`, and
writes `kind` 1 with every `subjects` bit 0 itself. The bitsets are written last, from the records. So the units the match load creates, the start units of row 14
and a mission's units of row 16, raise `UnitCreated` as a unit created during a tick does. Custom keys don't change after the match load, a reload of a unit type included (`specs/units.md`, K8), so neither do
the handler filters and the interest bitsets. A dropped mod's handlers stay in them, as in the hook-active words. They follow from the
resolved set and the game's data, so the sync hash doesn't read them (`specs/mods.md`, section 3.5).

A Lua handler of the manifest whose script never registers it with `Mod.on` (the script doesn't, or stops at an error
before it does), for which `Filter` returns 1, and a Lua handler of a dropped mod, for which the engine doesn't call
`Filter`, have the empty set as their filter: each one's record has
`kind` 1 with every `subjects` bit 0, it adds no bit to the hook's bitset, and it is never called.

### 3.6 The mods that play computer players

The match text can give a computer player to an AI of a mod, one of the mod's `computers` (`specs/mods.md`, sections 2 and 4.8). The mod region holds
which, in a section of its own (id 20, alignment 64, not hashed) that is there exactly when a mod of the set has a handler of `ComputerTurn`, whether or
not the match gives a player to one. It is 160 bytes, an entry of four words for each player number 0 to 9:

| Bytes | Meaning |
| --- | --- |
| 0 to 3 | the offset, from the region's start, of the hook state record of the mod that plays the player; 0 when none does |
| 4 to 7 | the mod's index |
| 8 to 11 | the AI's index in the mod's `computers`, from 0 |
| 12 to 15 | 0 |

An entry with no mod is all 0. The engine writes the section at the match load, before any module's load slot, and nothing writes it after that. It
follows from the match text, which every machine and the record have, so the sync hash doesn't read it.

**A mod plays the player** *p* while *p*'s entry names one and that mod isn't dropped (`status` 0, section 3.2).

## 4. Behaviour

Within one module run only the order of import calls, handler calls and the deliveries of sent effects is
observable. A raise makes the order of a module's block writes observable to handlers: each hook point says which
writes of the raising call are made before the raise (section 4.9), and no other write of that call is.

### 4.1 The module's test before a raise

At each hook point a hooking build reads the hook-active word of the hook's id *h*, at `g_hookWords` + 4 × *h*. When
it is 0 it does nothing more for the hook. Otherwise it takes the raise's subject *s* (section 3.5) and, when *s* is
in range, reads bit *s* mod 8 of the byte at the address in word *N* + *h* (`g_hookWords` + 4 × (*N* + *h*), *N* being
word 0) plus *s* div 8; when that bit is 0 it does nothing more for the hook either. Doing nothing more means it builds
no argument list, calls no import and makes no other read, write or draw for the hook, and goes on with the engine's
answer. Only when the word is not 0 and the subject's bit is 1, or the subject is out of range, does it call
`hooks.Raise`.

### 4.2 `Raise(hook, args, count, answers)`

The arguments, all in the raising module's memory:

- `hook`: the hook id (section 4.9).
- `args`: the address of the argument list, 32-bit little-endian words: the hook's *F* fixed words, then `count`
  items of *I* words each, in the order the catalogue gives (section 4.9). For a hook with *I* = 0, `count` is 1.
- `count`: the number of items, from 0 to 8192.
- `answers`: for an Allow or Value hook, the address of `count` 32-bit little-endian answer words, which the raising
  module fills with the engine's answer before the call: for Allow, 1 allowed, 0 refused, 2 refused and
  overrulable; for Value, the engine's value. For an Event hook it is not read and may be 0.

The result, and what is written:

| Case | Handlers called | Written | Result |
| --- | --- | --- | --- |
| `hook` is not 1 to *N*, or is not in the module's `raises`, or `count` is outside 0 to 8192, or is not 1 for a hook with *I* = 0, or an Allow answer word is not 0, 1 or 2, or `args` or `answers` runs past the module memory | none | nothing | the import refuses the call (a trap, `import hooks.Raise: ` and the cause) |
| the argument list has more than 8208 words, *F* + `count` × *I*, so that the hook buffer (section 4.3) can't hold it | none | nothing | the same |
| `count` is 0 | none | nothing | 0 |
| otherwise | the hook's handlers that are not of a dropped mod and whose filter holds the raise's subject (section 3.5), in order (section 4.3); for `ComputerTurn` only those of the mod that plays the player (section 3.6) | for Allow and Value, each answer word becomes the item's result (section 4.4): for Allow, 1 allowed or 0 refused; for Event, nothing | the number of items whose result differs from the engine's answer, an overrulable refusal (2) that stays refused counting as unchanged; 0 for Event |

`Raise` reads the argument list and the answer words once, when it is called, and writes the answer words once,
after the last handler; the effects the handlers sent are applied after the module run (section 4.5), not before
`Raise` returns. `Raise` draws from no random stream and records no sim event. A raising module takes each item's
result from its answer word as `Raise` wrote it back, never from `Raise`'s result, which only counts the items that
changed.

**A raise by the engine.** Some decisions are made and some events happen in the engine's own code and not in a module: the commands 3 to 7 of
`AllowCommand`, `PlayerLeft`, and in a match between people `MatchResult` and `MatchEnded` (section 4.9). The engine raises the hook there itself, by the same rules: the test of section 4.1 first, except that
the handlers of a dropped mod don't count in it, then the calls of section 4.3 with one item, and its result by section 4.4.
No module's `Raise` is called and no module is running, so the effects the handlers sent are applied when the decision has
been carried out (section 4.5). For `PlayerLeft`, `MatchResult` and `MatchEnded` they are applied when the hook's last handler has returned, for
`MatchResult` after the last player asked about. In a match between people the engine's raises of `MatchResult` and `MatchEnded` are the only ones: a module's `Raise` of
either calls no handler there and returns 0.

### 4.3 Calling the handlers

The handlers of a hook run in the load order of their mods, and those of one mod in the order of its handler list.
WASM and Lua handlers are called alike, from the same list. A handler of a dropped mod is skipped, and so is a handler
whose filter doesn't hold the raise's subject (section 3.5, read from the handler filters). For `ComputerTurn` a handler of any other mod than the
one that plays the player (section 3.6) is skipped too, and with no such mod every handler is.

Before the first handler, the engine copies the argument list into the **hook buffer**: the 126976 bytes from address
69632 to 196607, after the zero area at 65536 and before the first module window, wind_meteors' at its `data_base` 196608 in `kit:wasm/modules.json` (`specs/mods.md`, section 3.1), which the engine owns and no module writes but
through a handler's `out`. It holds an argument list of 8208 words, 16 fixed words and 8192 items of one word, and the `current`
and `out` of 8192 items, in 98368 bytes. The raising module's own `args` and `answers` stay in its memory (section 4.2). For each handler it then fills two arrays of `count` words in the hook buffer:

- `current`: each item's answer so far (section 4.4): for Allow, 1 allowed, 0 refused, 2 refused and overrulable;
  for Value, the value so far.
- `out`: for Allow, every word 0; for Value, a copy of `current`.

A WASM handler is the call `handler(hook, args, count, current, out)` of its export, with the addresses in the
hook buffer, and a Lua handler is the Lua runtime's entry for the hook's kind with the same five values and the
handler's mod and script (`specs/lua.md`). For an Event hook `current` and `out` are 0. The handler reads
`args` and `current` and writes its answers to `out`:

- Allow: per item 0 no opinion, 1 yes, 2 no.
- Value: per item the value it gives; a word left as it is keeps the value.

The handler **succeeds** when it returns 0, and for Allow every word of `out` is 0, 1 or 2. Otherwise it
**fails**. Section 4.6 gives every other way a handler fails. A handler that fails gives no opinion and no value
on any item of the raise, and every effect it sent during the call is discarded (section 4.5). Writes it made to
its own store during the call stay.

### 4.4 Combining the answers

**Allow.** Each item's answer starts as the engine's: allowed, refused, or refused and overrulable. Each handler
that succeeds then changes it, item by item:

| Answer so far | No opinion | Yes | No |
| --- | --- | --- | --- |
| allowed | allowed | allowed | refused |
| refused and overrulable | refused and overrulable | allowed | refused |
| refused | refused | refused | refused |

So the hook receives the engine's answer, no opinion keeps it, a yes overrules a refusal that the hook marks
overrulable, and a no from any handler refuses whatever the others say: once a handler says no, the answer is
refused, which no later yes changes. A refusal the raising module marks 0 is never overruled. The item's result is
allowed when its answer after the last handler is allowed, and refused otherwise.

**Value.** Each item's value starts as the engine's. After each handler that succeeds, the value becomes the
handler's `out` word. The result is the value after the last handler.

**Event.** Nothing is combined. Every handler is called, in order.

### 4.5 Changes as effects

A handler changes engine data only by sending an effect with `Send(effect, size)`. The effect is `size` bytes at
`effect`, a payload of the kind in its first 32-bit word, laid out as the interface that handles that kind states
it: an inbox kind of a subsystem's `Apply` (the module specs list each kind and its payload size).

| Case | Queued | Result |
| --- | --- | --- |
| no handler is running, or a Lua `Start` or `Load` call is (section 2) | | the import refuses the call |
| `effect` runs past the module memory | | the import refuses the call |
| the kind is not in the mod's `sends` list (`specs/mods.md`), or its module's `Apply` doesn't handle it, or `size` is not its payload size | no | 0 |
| the mod has sent 1024 effects in the current tick (`sent` − `tickFirst` is 1024) | no | 0 |
| otherwise | yes | the new ticket: `sent` is incremented, and its value is the ticket *t*; outcome byte of *t* becomes 2 |

A refused `Send` changes no state and issues no ticket.

**btm's own kinds.** The kinds from 65536 on are no kit's: this spec gives them, and the mods build of the module that the name begins with takes
them in its `Apply`. A `sends` list names them like any other. Every field is a 32-bit word, in this order after the kind:

| Kind | Name | Fields | What it does |
| --- | --- | --- | --- |
| 65536 | `PLAYERS_SET_ALLIED` | `unit` (not read), `from`, `to`, `allied` | whether player `from` holds player `to` an ally, 1 or 0 (`specs/players.md`, "The hooks"). An alliance is two of them, one each way |
| 65537 | `WEAPONS_SET_PROJECTILE` | `unit` (not read), `shot`, `what`, `x`, `y`, `z`, `vx`, `vy`, `vz`, `target`, `tx`, `ty`, `tz`, `ticks`, `owner` | sets parts of the projectile with the number `shot`: its place, its velocity, its target, its time or whose it is (`specs/weapons.md`, "The hooks") |
| 65538 | `WEAPONS_END_PROJECTILE` | `unit` (not read), `shot`, `explode` | ends the projectile with the number `shot`; with `explode` 1 it goes off first (`specs/weapons.md`, "The hooks") |
| 65539 | `LOS_RADAR_SET_FULL_SENSORS` | `unit` (not read), `player`, `on` | whether every unit is on the radar and the sonar of player `player`, 1 or 0 (`specs/los_radar.md`, "The mods build") |
| 65540 | `LOS_RADAR_SET_SEE_CLOAKED` | `unit` (not read), `player`, `on` | whether player `player` sees cloaked units, 1 or 0 (`specs/los_radar.md`, "The mods build") |

**Applying.** When a module run ends, the engine applies the queued effects, oldest first, before it makes its next
call: each effect is delivered to the `Apply` slot of **its kind's module**, the module whose name, in capitals, begins
the kind's name as the module's interface header in the kit declares it (`TARGETING_RESET`, of targeting's
`TargetingEventKind`, goes to targeting's `Apply`; `WIND_METEORS_` kinds to wind_meteors'), as an event of its kind and size, in a call of its own (a module run). The effect's ticket outcome becomes 1 when `Apply`
returns a value other than 0, or when that subsystem's `Apply` returns nothing, and 0 when it returns 0. The
receiving `Apply` checks the effect against the state as it is when it is applied, as for any event of its kind
(#21): two handlers that each send a reset of the same target have the first applied and the second refused
(section 7, example 3). Sent effects take no route of the route table and do not pass through an inbox; they reach only the one
`Apply`.

**When that is in the tick.** Each phase of a tick is a module run of its own (`specs/engine-play.md`), and what happens inside the phase is part
of that run: the orders, unit scripts, movement and fire of every unit are inside the units pass, and so are the events it
delivers. An event that a phase leaves in an inbox, and that is delivered after it, is a run of its own. So a sent effect is applied:

| Its hook is raised by | Among them | Applied |
| --- | --- | --- |
| the units pass | `GameStart`, `GameFrame`, and what a unit's own turn raises: `CanTarget`, `CanFire`, `WeaponFired`, `CobGetValue`, `CobSetValue`, `AllowReclaim`, `UnitFinished` | in the same tick, after the last unit's turn and before the projectiles move |
| the projectiles' or the explosions' pass | what a projectile and its hit raise: `ProjectileLeavesWater`, `DamageAmount`, `UnitDamaged` | in the same tick, right after that pass |
| the players' pass | `ResourceIncome` of a settlement, and what the computer players' turns raise: `AllowComputerPlay`, `ComputerTurn`, `AIBuildRating`, `AIBuilderLimit`, `AIStockpile` | in the same tick, right after that pass |
| the features' pass | `FeatureDestroyed` of a feature that has burnt out | in the same tick, right after that pass |
| an event delivered between two phases, or a console's or scenario's command | whatever the event does, as the death of a unit | right after that `Apply` |
| an effect of a mod that is being applied | whatever it does, as `UnitCreated` for `UNITS_CREATE` | in the same delivery, after every effect queued before it (Recursion, below) |
| a slot of the match load | `UnitCreated` of the start units | right after that slot, before the first tick |

A hook that is raised in more than one place, as `UnitDamaged` and `UnitDestroyed` are, follows the place it was raised in. No effect waits for
another tick, and effects sent in one run are applied in the order they were sent, whatever their kinds. For the rest of its call, a handler
sees the match without what it sent.

**A refusal** is learned through `Outcome(ticket)`: 1 applied, 0 refused, 2 not yet applied. It gives −1 for a
ticket that is 0, above `sent`, or more than 1024 below `sent` + 1 (its byte has been reused). A handler's effects
are applied after the run of the module that raised the hook, so the handler learns the outcome in a later call.
An effect discarded because its handler failed (section 4.3) has outcome 0. That is every effect the failed call sent, those before the failure
included; what other calls sent, in the same run too, stays queued. The discarded sends keep their tickets and count towards the tick's 1024.

**Recursion.** Applying an effect is a module run, and it may raise hooks. Effects their handlers send join the end
of the same queue, and are applied in the same delivery, after every effect queued before them. A hook raised
again while its own effects are applied is raised as any other time. The 1024 sends a mod may make in a tick bound
the delivery.

When the tick counter is incremented (`specs/engine-core.md`, section 4.2, step 1), `tickFirst` of every mod becomes
its `sent`.

### 4.6 Errors and limits

| What happens in a handler call | The handler | The mod |
| --- | --- | --- |
| it returns a value other than 0, or (Allow) writes an `out` word other than 0, 1 or 2 | fails | runs on |
| a Lua handler raises a Lua error, reaches its instruction limit or its memory limit (`specs/lua.md`) | fails | runs on |
| the handler module traps: an `unreachable`, a fault, its fuel run out, or an import's refusal | fails | dropped |
| the Lua runtime traps while it runs the handler, its fuel run out among the causes | fails | dropped |

**Handler fuel.** Before each call of a WASM handler, the engine sets its module's fuel to the entry's
`fuel_budget` through `__fuel_set`. The Lua runtime's fuel is set before each Lua handler call to the fuel that
`specs/lua.md` gives. Running out is a trap.

**A dropped mod.** `status` of its hook state record becomes 1, for the rest of the match, saved and hashed with
the record. None of its handlers is called again. Its store stays as it is and stays readable. A trap inside the Lua
runtime drops only the mod whose handler ran; the Lua runtime keeps running the other mods' handlers
(`specs/lua.md`). A trap in a handler never ends the match: it is not the fatal error of `specs/engine-core.md`,
section 4.8. A trap of the raising module, `Raise`'s refusals among them, is.

The Lua runtime also drops a mod at the match load, before the first tick, when its `Start` or a `Load` for the mod
fails or traps (`specs/lua.md`, sections 4.1, 4.2 and 4.6). It is then dropped as above, and none of its handlers is
ever called.

Every case above follows from the module bytes, the state and the fuel rule, so it happens at the same call on
every machine.

### 4.7 The script streams

Each mod has its own synced random stream, its *script stream*: the 64-bit `stream` field of its hook state record.
The engine's streams (`specs/engine-core.md`, section 4.4) are never drawn from for a hook: neither a raise, nor
a handler, nor the Lua runtime draws from `GameRand` or `RandomInt`, and none of them imports `services`.

- **Seeding**, at the match load, before any module's load slot: let *s* = `game_seed` (`kit:docs/scenario-format.md`,
  section 3.1), zero-extended to 64 bits, XOR the first 8 bytes of the mod-set digest (`specs/mods.md`) read as a
  little-endian unsigned 64-bit number. Then for each mod in load order, `stream` is the next output of the
  generator below run on *s*: the first mod gets the first output, the second the second.
- **A draw**, `Random()`: the next output of the generator run on the calling mod's `stream`, which keeps the
  new state; the result is the output's high 32 bits, read as a signed 32-bit value.
- **The Lua runtime** seeds Lua's `math.random` for a mod from draws of that mod's stream (`specs/lua.md` says
  which and when); `math.random` never seeds from anything else.

The generator (section 5) is SplitMix64.

**The engine's draws when a hook changes a decision.** A raise adds no draw to any engine stream. After the raise
the module makes the draws its spec gives for the decision as the hook answered it, so a handler's answer can
change the engine's later draws in the same way that the engine's own rules would. With every hook unused, the
draws are exactly those of the module specs.

### 4.8 The script store

- **Names.** A store belongs to a mod and is named by the mod's index; `FindMod` turns a mod's manifest name into
  its index, and `Self` gives the caller's own. What a store's bytes mean is the mod's.
- **Reading.** Any mod's handlers may read any store, at the address `Store(mod)` gives, for `StoreSize(mod)`
  bytes. Only `StoreWrite` writes a store: a write through that address is outside these rules, and the sync hash,
  which reads each store's digest, doesn't see it, since a digest changes only after a `StoreWrite` to its store
  (`specs/mods.md`, section 3.5). A mod's client scripts read its own store, and no other (`specs/client-lua.md`, section 4.5).
- **Writing.** `StoreWrite(offset, src, size)` copies `size` bytes from `src` to the calling mod's store at
  `offset`, and returns 1, when `offset` and `size` are not negative and `offset` + `size` is at most the store's
  size; otherwise it writes nothing and returns 0. When `src` runs past the module memory the import refuses the
  call. The write is seen at once by every later read, the same handler's and the other handlers' of the same raise
  included. A write that returns 1 sets the mod's `storeMarked` to 1 (section 3.2), so its store's digest is made
  again at the end of the next tick that is not a sync tick (`specs/mods.md`, section 3.5). Nothing else writes a
  store.
- **Size, hash and save.** Section 3.3 and `specs/mods.md`.

From Lua, a mod reaches its store and others' through the API of `specs/lua.md`. A Lua script's other data is
private to its mod's Lua state (`specs/lua.md`).

### 4.9 The catalogue of hook points

Version 1.13 of the group has these hooks; version 1.12 had the first thirty-seven, version 1.11 had the first thirty-six, and version 1.10 the same without the import `Log`; version 1.9 had the first thirty-three, version 1.8 had the first thirty, version 1.7 had the first twenty-nine, version 1.6 the first twenty-six, version 1.5 the first twenty-four, version 1.4 the first twenty-two, version 1.3 the first nineteen, version 1.2 the first seventeen, version 1.1 the first ten, and version 1.0 the first five, `CanTarget` raised by targeting only. *F* is the number of fixed words and *I* the number of words per item.
Every word is a signed 32-bit value unless a row says otherwise.

| Id | Hook | Kind | Fixed words | Item words | Raised by |
| --- | --- | --- | --- | --- | --- |
| 1 | `CanTarget` | Allow, batched | 3: shooter's unit number, weapon slot (0 to 2), the weapon's ID (its index in `Game.weapons`, `kit:layout.json`) | 1: the candidate's unit number | targeting, orders, weapons |
| 2 | `CobGetValue` | Value | 6: the script's unit number (−1 when the script has no unit, as a feature's script), the value number, the four arguments *a*, *b*, *c*, *d* | 0 | scripts |
| 3 | `CobSetValue` | Event | 3: the script's unit number (−1 when the script has no unit), the value number, the value | 0 | scripts |
| 4 | `UnitCreated` | Event | 3: the new unit's unit number, its `unitDefIndex`, its `playerIndex` | 0 | units |
| 5 | `AllowReclaim` | Allow | 3: the reclaiming unit's unit number, the target's unit number, the reclaiming unit's `unitDefIndex` | 0 | units |
| 6 | `CanFire` | Allow | 4: the unit's unit number, weapon slot (0 to 2), the weapon's ID, the target's unit number (−1 when the slot aims at a ground position) | 0 | weapons |
| 7 | `CanReachOutOfWater` | Allow | 4: the shooter's unit number, weapon slot, the weapon's ID, the target's unit number | 0 | weapons, orders |
| 8 | `ProjectileLeavesWater` | Allow | 3: the unit number of the unit that fired it (−1 none), the weapon's ID, the target's unit number (−1 none) | 0 | weapons |
| 9 | `VeterancyLevel` | Value | 3: the unit's unit number, the use (0 to 6), its `unitDefIndex` | 0 | weapons, targeting, orders |
| 10 | `DeathWeapon` | Value | 4: the dying unit's unit number, 1 for a self-destruction else 0, 1 when it is carried else 0, its `unitDefIndex` | 0 | units |
| 11 | `GameFrame` | Event | 2: the tick (`Game.ticks`), its phase, the tick modulo 30 | 0 | units |
| 12 | `UnitFinished` | Event | 4: the finished unit's unit number, its `unitDefIndex`, its `playerIndex`, the builder's unit number | 0 | units |
| 13 | `UnitDestroyed` | Event | 5: the dying unit's unit number, its `unitDefIndex`, its `playerIndex`, its attacker's unit number (−1 none), the kill type | 0 | units |
| 14 | `UnitTransfer` | Event | 5: the new unit's unit number, its `unitDefIndex`, its `playerIndex`, the old unit's unit number, the old unit's `playerIndex` | 0 | units |
| 15 | `UnitDamaged` | Event | 5: the unit's unit number, its `unitDefIndex`, the amount, the attacker's unit number (−1 none), the damage kind | 0 | weapons |
| 16 | `DamageAmount` | Value | 4: the unit's unit number, its `unitDefIndex`, the attacker's unit number (−1 none), the damage kind | 0 | weapons |
| 17 | `WeaponFired` | Event | 4: the unit's unit number, weapon slot (0 to 2), the weapon's ID, the target's unit number (−1 when the slot aims at a ground position) | 0 | weapons |
| 18 | `WeaponSlotsForOrder` | Allow | 3: the unit's unit number, the order's kind (`specs/orders.md`), the unit's `unitDefIndex` | 0 | orders |
| 19 | `ResourceIncome` | Value | 3: the player's number, its `controller`, the match's difficulty (`econworld.Difficulty`) | 0 | economy |
| 20 | `GameStart` | Event | 1: the game type (`mission.GetGameType`: 1 campaign, 2 skirmish, 3 multiplayer) | 0 | units |
| 21 | `PlayerDefeated` | Event | 1: the player's number | 0 | units |
| 22 | `FeatureDestroyed` | Event | 6: the feature type's number (its index in `Game.features`), the column and the row of the feature's origin cell, the cause (below), the weapon's ID (−1 none), the reclaiming unit's unit number (−1 none) | 0 | features |
| 23 | `AllowCommand` | Allow, batched | 8: the player's number, the command (1 to 7, below), a place's *x* and *z* in whole world units (−1 and −1 none), the target (−1 none), what the command is about (−1 nothing), an amount, 1 when the orders are queued behind the unit's others else 0 | 2: the unit's unit number (−1 none), the order's kind (`specs/orders.md`; 0 none) | orders, the engine |
| 24 | `AllowBuild` | Allow | 5: the player's number, the builder's unit number, the `unitDefIndex` of the unit to be built, the *x* and *z* of its place in whole world units | 0 | orders |
| 25 | `ProjectileHit` | Allow | 9: the unit number of the unit that fired it (−1 none), the weapon's ID, the unit number of the unit it met (−1 none), the cause (0 to 6, below), the projectile's *x*, *y* and *z* in whole world units, the number of the player it belongs to, the projectile's number | 0 | weapons |
| 26 | `WorkAmount` | Value | 4: the working unit's unit number, the unit number of the unit it works on, the working unit's `unitDefIndex`, the work: 0 to build, 1 to repair, 2 when a unit heals itself | 0 | units |
| 27 | `MatchResult` | Value | 1: the player's number | 0 | players, the engine |
| 28 | `PlayerLeft` | Event | 1: the player's number | 0 | the engine |
| 29 | `MatchEnded` | Event | 2: the player's number, the result: 1 won, 2 lost | 0 | players, the engine |
| 30 | `ProjectileCreated` | Event | 8: the unit number of the unit that fired it (−1 none), the weapon's ID, the unit number of its target unit (−1 none), the projectile's number, its *x*, *y* and *z* in whole world units, the number of the player it belongs to (10 for nobody) | 0 | weapons |
| 31 | `AIBuildRating` | Value | 3: the player's number, the builder's unit number, the `unitDefIndex` of the type that is rated | 0 | ai |
| 32 | `AIBuilderLimit` | Value | 2: the player's number, its number of units that build | 0 | ai |
| 33 | `AIStockpile` | Value | 5: the player's number, the unit's unit number, its `unitDefIndex`, weapon slot (0 to 2), the rounds it holds | 0 | ai |
| 34 | `AllowPatrolWork` | Allow | 4: the patrolling unit's unit number, the work (1 to 3, below), its `unitDefIndex`, its movement stance (0 to 3) | 0 | orders |
| 35 | `AllowGuardMove` | Allow | 4: the guarding unit's unit number, the guarded unit's unit number, the guarding unit's `unitDefIndex`, 1 when the guard order has given it work else 0 | 0 | orders |
| 36 | `AllowSiteClearing` | Allow | 7: the player's number, the builder's unit number, the `unitDefIndex` of the unit to be built, the *x* and *z* of its place in whole world units, the unit number of the unit on the site, the blocked tries before this one | 0 | orders |
| 37 | `AllowComputerPlay` | Allow | 1: the player's number | 0 | ai |
| 38 | `ComputerTurn` | Event | 2: the player's number, the AI's index in its mod's `computers` (`specs/mods.md`, section 2), from 0 | 0 | ai |

Kill types and damage kinds are those of `kit:docs/sim-events.md`, Terms.

Each hook's subject, one of these fixed words, is section 3.5's.

#### `CanTarget`

May this weapon pick, or keep, this unit as its target on its own? One raise covers a candidate list.

- **The engine's answer** is allowed for every candidate: the engine's own rules stay where its
  module specs put them, and `CanTarget` adds a test beside them. So a yes changes nothing, and a no removes the
  candidate.
- **Where it is raised.** At every place where the engine chooses or keeps a unit as a weapon's target without a
  player's order naming that unit:
  - the target search of targeting (`FindWeaponTarget` and `FindBestTargetIfFireAtWill`): in each search, over
    the whole candidate list, in the list's order, after the candidates are listed and before the first pick, as
    consecutive raises of at most 64 candidates each (`specs/targeting.md`), each a raise of its own; a
    candidate whose result is refused is not eligible (`specs/targeting.md` states the point);
  - retaliation, when a unit that is attacked takes its attacker as a target: before the attack order it gives itself,
    with its first slot that has a weapon, and before each free weapon takes the attacker, with that weapon's slot (`specs/orders.md`, "The hooks");
  - guarding, when a guarding unit takes the attacker of the unit it guards as a target: at the same two places
    (`specs/orders.md`, "The hooks");
  - chasing, when a weapon that no order holds keeps a unit target that its unit's attack order doesn't aim it at: each tick that the weapon is ready
    (`specs/weapons.md`, "The hooks"). A weapon that is reloading keeps its target unasked, and can't fire at it;
  - a unit's own attack order, for as long as it lasts: each tick that a weapon the order aims is ready, with that weapon's slot
    (`specs/weapons.md`, "The hooks"), and each tick the order is the unit's first, with the unit's first slot that has a weapon
    (`specs/orders.md`, "The hooks"). Refused, the weapon doesn't fire, and the order ends.

  The module spec that owns each place states the exact point and what a refusal does there, which is what the
  engine's own refusal of that unit does at that point. Each place but the search raises with one candidate.
- **A player's explicit order.** A target that a player's attack order names is not a candidate: `CanTarget` is not
  raised for it, and the order is obeyed whatever a handler would answer. An attack order that a unit gave itself, in
  retaliation, in guarding or from a target its own search found (standing by or on patrol), carries a mark that tells it from a
  player's (`specs/orders.md`, "`Order.flags_42`"), and its target is a candidate while the order lasts. Every other order counts as a player's: a computer
  player's commands and the orders of a mission too.
- **Up to date.** The search writes nothing before the raise. The shooter is as its slot call found it; other units
  are as the tick's order has left them (`kit:docs/schedule.md`, "Passes"), so some may have been updated in this
  tick and others not.

#### `CobGetValue`

A unit script reads a unit value that is not built in.

- **Raised** by scripts for a GET_UNIT_VALUE or GET_UNIT_VALUE_4 whose value number is not 1 to 20 and not in a
  built-in value set that the mod set's options record turns on (`specs/scripts.md`, `specs/mods.md`). Values 1 to
  20 are never raised, so a mod cannot replace them.
- **The engine's answer** is 0, the value the read pushes without a handler. The read pushes the answer word `Raise` wrote back.
- **Up to date.** The unit's fields as the module has left them; the script's own state (its stack and threads) is
  not defined during the raise.
- Two mods answering the same number: both run, in load order, and the later one's value is the result; a handler
  that does not know a number leaves its `out` word as it is.

#### `CobSetValue`

A unit script sets a unit value that is not built in.

- **Raised** by scripts for a SET_UNIT_VALUE whose value number is not 1 to 20 and not settable in a built-in value
  set that the options record turns on, after the effects the set publishes (`specs/scripts.md`, "Setting a unit
  value"). Whether those effects are applied by then follows their routes.
- **Up to date.** As `CobGetValue`.

#### `UnitCreated`

- **Raised** by units' `CreateUnit` when it returns a unit (not null), after every other import of the call and with
  every write of the call made, during the match load too (section 3.5, the mods' load point); and by units' `Apply`
  of a CREATE event (the scenario's and the console's spawns) when it makes a unit, at the same point of that event
  (`specs/units.md`). A unit that changes owner by capture is not created, and `UnitCreated` is not raised for it.
- **Up to date.** The new unit's every field that `CreateUnit`, or the CREATE event, writes.

#### `AllowReclaim`

May this unit reclaim this unit? A simple Allow hook, overrulable in part.

- **Raised** by units' `CanReclaim(unit, target)` at the end of the call, when *target* is not null. The slot returns
  the answer word `Raise` wrote back, 1 allowed or 0 refused, in place of the engine's answer (`specs/units.md`, `CanReclaim`).
- **The engine's answer**, with *d* the unit's definition, *t* the target and *e* its definition: refused (0) when
  `t.flags & 3` is 2; otherwise refused and overrulable (2) when *d*.`flags2` lacks 0x400 or *e*.`flags2` has 0x1000;
  otherwise allowed (1). So a yes lets a unit reclaim that its type, or the target's, forbids, and never a target that
  the first test refuses.
- **Up to date.** `CanReclaim` writes nothing.

#### `CanFire`

May this weapon act now? It covers a player's order too: a no stops every use of the weapon while it lasts.

- **Raised** by weapons' `UpdateUnitWeapons`, for each slot whose weapon has a target and is ready, each tick, before the
  weapon aims (`specs/weapons.md`, "The hooks"). Refused, the slot keeps its target and does nothing more in
  the tick but to say, as ever, when that target is out of its reach, so an attack order still follows it.
- **The engine's answer** is allowed. Its later tests, of reach, cost and aim, stay.
- **Up to date.** The unit as its `UpdateUnitWeapons` call found it, its earlier slots done.

#### `CanReachOutOfWater`

May this water weapon take a target that is above the water?

- **Raised** by weapons' `WeaponCanReachUnit` for a `waterWeapon` when either of its tests for a target above the water
  refuses (`specs/weapons.md`). One yes answers both tests, and the range test still follows. Every caller of the slot gets the
  answer: the target search, retaliation, guarding and a player's order. Also by orders' `GetOrderType`, where it refuses an attack
  on a unit above the water to a hovering unit for its water weapon in slot 0 or 1 (`specs/orders.md`, "The hooks").
- **The engine's answer** is refused and overrulable (2).
- **Up to date.** Neither slot writes anything.

#### `ProjectileLeavesWater`

Does this water weapon's projectile keep its propulsion above the water?

- **Raised** by weapons' `UpdateProjectiles`, each tick, for each projectile of a `selfProp` `waterWeapon` that is at or above
  sea level and has flight time left (`specs/weapons.md`). Allowed, the projectile speeds up, steers and moves in that tick as one of
  a weapon that is no `waterWeapon`; refused, it falls.
- **The engine's answer** is refused and overrulable (2).
- **Up to date.** The projectiles before it in the table have moved in this tick, and it and those after it have not.

#### `VeterancyLevel`

How veteran is this unit, for this use? Kills are the unit's `killCount`, read unsigned, and every division drops the remainder.

| Use | The level is | The engine's value | Raised by | Bounds |
| --- | --- | --- | --- | --- |
| 0 | the damage the unit deals: (level × 6 + 100)% | kills ÷ 5, at most 5 | weapons | 0 to 1000 |
| 1 | the damage it takes: (25 − level) × 4% | kills ÷ 5, at most 5 | weapons | 0 to 25 |
| 2 | its reload: (100 − level × 6)% | kills ÷ 5, at most 5 | weapons | 0 to 16 |
| 3 | its accuracy: a level above 1 divides the spread | kills ÷ 12 | weapons | 0 to 65535 |
| 4 | aiming ahead of a moving target: a level above 0 leads | 1 when kills > 5, else 0 | targeting | none |
| 5 | the time its capture takes, of the unit being captured: (level + 10) × 10% | kills ÷ 5 | orders | 0 to 1000 |
| 6 | its reclaim pulse: a factor of level + 1 | kills ÷ 5 | orders | 0 to 1000 |

- **Raised** where the raising module's spec reads the level, once for each reading. A result outside the bounds becomes the
  nearest one. For use 0 the level is also held to the highest whose damage, before the game's double and half damage options, is at most 14999, or to
  the engine's value when that is higher: a doubled damage of 30000 or more would skip the armour, and one past 32767 would wrap the health. For use 1 nothing is raised for a damage of 30000 or more, which is a death the engine orders.
- **The engine's answer** is the engine's value of the table.
- **Up to date.** The kills count every death before this point of the tick.

#### `DeathWeapon`

Which weapon does a dying unit set off?

- **Raised** by units in Death, step 9, and in `Apply`'s KILL with `selfDestruct` 1, in place of each DETONATE
  (`specs/units.md`, "The `DeathWeapon` hook"). A unit whose death sets nothing off, such as one still being built, raises nothing.
- **The engine's answer** is the ID of the unit type's `selfdestructas` weapon for a self-destruction and of its `explodeas`
  weapon otherwise, −1 for none.
- **The result.** −1 sets nothing off; 0 to 255 sets off that weapon; any other value leaves the engine's.
- **Carried** is 1 for a unit that a transport holds, and for the cargo that a dying transport takes with it, cargo that was dying already included.
- **Up to date.** The unit is off the map, and is already let go by its transport, when Death raises it.

#### `GameFrame`

- **Raised** by units' `UpdateAllUnits`, once a tick, before everything else of the call, so before any unit is updated.
- The phase makes a slow clock cheap: a handler whose filter is `{0}` is called once every 30 ticks, and nothing is
  called in the ticks between.
- **Up to date.** The match as the tick before left it, with this tick's number.

#### `UnitFinished`

- **Raised** by units' Finish, after its writes and imports (`specs/units.md`, "The event hooks"). A unit that is made whole,
  as the start units, a scenario's spawns and a captured unit are, is not finished by a builder, and raises nothing.
- **Up to date.** The finished unit's `buildLeft` is 0.0.

#### `UnitDestroyed`

- **Raised** by units' Death, before everything else of it, for every kill type: a unit that is captured or reclaimed
  dies too, and a handler tells these apart by the kill type.
- **Up to date.** The unit is whole: on the map, with its cargo, its transport and its orders. The kill counts don't have
  this death yet.

#### `UnitTransfer`

A unit changes owner. The engine makes a new unit for the new owner, and the old one dies.

- **Raised** by units' `Apply` of a CAPTURE event that makes a unit, after its other imports and writes. `UnitCreated` is not
  raised for the new unit. The old unit's `UnitDestroyed`, of kill type 4, comes later.
- **Up to date.** The new unit has the old one's health, build state and heading; both units are in the pool.

#### `UnitDamaged`

- **Raised** by weapons' damage rule when it takes an amount from a unit, before its other imports: for every damage kind
  but 10, which gives health. A dying unit is not damaged. The amount is what the unit takes, after its armour and
  `DamageAmount`; it may be 0, and more than the unit has left. A damage the engine orders to end a unit has 30000.
- **Up to date.** The unit's health doesn't have this damage yet.

#### `DamageAmount`

How much health does this hit take?

- **Raised** by weapons' damage rule after the unit's armour, for every damage kind but 10, and only when the amount given to
  the rule is below 30000, as for `VeterancyLevel`'s use 1, and the unit is alive and not dying.
- **The engine's answer** is the amount after the armour.
- **The result**, when it isn't the engine's, is held to 0 to 29999. A paralysing hit (kind 2) takes no health: its amount is the
  paralysis.
- **Up to date.** As `UnitDamaged`.

#### `WeaponFired`

- **Raised** by weapons' `UpdateUnitWeapons`, for each slot that fires, after the projectile is made and before the shot is
  paid for and the reload begins (`specs/weapons.md`, "The hooks"). A weapon that a death sets off is not fired.
- **Up to date.** The unit as its `UpdateUnitWeapons` call has left it so far.

#### `WeaponSlotsForOrder`

May this order, by which a unit works on something, hold the unit's weapons? A weapon that an order holds picks no target of its own.

- **Raised** by orders where a unit begins to capture, to build, to help build, to reclaim a unit or to repair one, in place of
  the claim of all three slots (`specs/orders.md`, "The hooks"). Orders that aim the weapons themselves, and orders of an
  aircraft's flight, raise nothing. Reclaiming a feature holds no weapon.
- **The engine's answer** is allowed. Refused, the three slots are released, so each picks targets as an idle unit's does. The order
  goes on either way.
- **Up to date.** As the order's run found the unit.

#### `ResourceIncome`

What share of its income does this player get, in thousandths?

- **Raised** by economy wherever it reads a player's handicap, for an active player (`specs/economy.md`, "The hook"): once in a
  settlement for each run of units of one owner, and once for each INCOME event, such as a reclaimed feature's.
- **The engine's answer** is 500 for a computer player at difficulty 0, 700 at difficulty 1, and 1000 otherwise.
- **The result**, when it isn't the engine's, is held to 0 to 1000000, and the handicap is that number ÷ 1000.
- **Up to date.** The units settled before this one have been.

#### `GameStart`

The match begins.

- **Raised** by units' `UpdateAllUnits` in the match's first tick, the one whose number (`Game.ticks`) is 1, before everything else of the
  call and so before that tick's `GameFrame`. It is raised once in a match: a saved game goes on from its own tick.
- It is not the first call a mod gets. A script's `Load` runs before the start units are made (section 3.5), and the units the match load
  creates raise `UnitCreated`; `GameStart` is the first point at which every start unit exists and a handler may send effects for them. A command
  given before the first tick may also raise hooks earlier.
- **Up to date.** The match as its load left it, with the tick's number.

#### `PlayerDefeated`

A player has lost its last unit.

- **Raised** by units' Death, at its end, when the dying unit was the last its player had (`unitCount` is now 0) and the player *plays*
  (`specs/players.md`, section 3, "Words used here"). So it is told of the player who is from then on no longer *still in*, by the rule the
  players module has for every player. That module's own defeat, with its countdown, watch mode and respawn, is for the local player alone, who
  differs from machine to machine: `MatchResult` and `MatchEnded` are of it.
- It follows the units, whatever takes the last one: a kill, a capture, a commander's death that takes its player's units with it, or a player who
  leaves a network match, whose units are destroyed. A player that gets units again, by a respawn or a gift, is still in again, and is defeated again
  when it loses them.
- In a campaign mission it says only that the player has no unit left: the mission's own conditions decide who wins it.
- It is not raised when a match that is over is removed: every unit left is killed then (`specs/engine-play.md`, 4.8), its `UnitDestroyed`
  raised, and whoever was still in has not been defeated.
- The last unit's `UnitDestroyed` comes before it. The match goes on, for some seconds at least.
- **Up to date.** The unit is gone, and the player's counts have its death.

#### `FeatureDestroyed`

A feature (a tree, a rock, a wreck) is destroyed.

- **Raised** by features when it is certain that the feature goes, before anything of that is written (`specs/features.md`, "The hook"), once for each
  feature. A tree that falls or fades in an animation is raised when the animation begins.

| Cause | The feature | Weapon | Unit |
| --- | --- | --- | --- |
| 0 | has taken all the damage it stands, by a hit of the weapon | the weapon's ID | −1 |
| 1 | has burnt out. A fire that is lit raises nothing | −1 | −1 |
| 2 | is reclaimed by the unit | −1 | the unit |

- It is not raised for a feature that is taken away without being destroyed: one that another feature is placed over, a wreck that
  is resurrected, and the console's removals. Nor for an indestructible one, which stays.
- What the feature leaves (its type's `featuredead`, `featureburnt` or `featurereclamate`) is a feature too, and is raised for
  when it is destroyed in turn. A type may leave itself, as the game's scorch marks do: each hit on one is then a raise.
- What the feature leaves behind, as a wreck its heap, is a new feature with a type of its own, and is destroyed in its turn.
- The cell is in the map's cells of 16 units: column × 16 and row × 16 are the *x* and *z* of `Unit.position` (`specs/lua.md`).
- **Up to date.** The feature is still on the map. A reclaim's energy and metal are on their way.

#### `AllowCommand`

May this player give this command? Batched: for an order to a group, each unit has an answer of its own.

- **Raised** when a player's command is carried out, on every machine in the same tick, before anything of it is done but the finding of each unit's order. The
  commands, and the words that say more of each:

| Command | It is | Target | What | Amount | Order |
| --- | --- | --- | --- | --- | --- |
| 1 | an order to units | the unit it is about | the mode: 1 a click with no order picked, 2 move, 3 attack, 4 D-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 10 stop, 11 teleport, 12 reclaim, 13 capture; 0 an order given by its kind, as a stance or a self-destruction | the order's first parameter, as a stance's number | the kind of the order that this unit gets, which one mode makes different for different units |
| 2 | to build at a place | −1 | the `unitDefIndex` of the building | 1 | `MobileBuild` (25), `VTOL_MobileBuild` (54) for an aircraft |
| 3 | to change what a factory is to build | −1 | the `unitDefIndex`, −1 for a stockpiled weapon | how many more; fewer when below 0 | `BuildingBuild` (12), `BuildWeapon` (13) for a stockpiled weapon, `MobileBuild` (25) for a unit that moves |
| 4 | to cancel an order | as for 1 and 2 | −1 | 0 | the kind that is taken out |
| 5 | to give a unit away | the receiving player's number | −1 | 0 | 0 |
| 6 | to give a resource away | the receiving player's number | 0 energy, 1 metal | how much, in whole units | 0 |
| 7 | to share the map | the receiving player's number | −1 | 0 | 0 |

- The place is a command's of 1 and 2 that has one. The target is a unit number for command 1, and the unit of the item is −1 for 6 and 7. The
  *player* is the unit's, or the one that gives.
- An order that a player gives a second time while queueing takes the first one out (`specs/orders.md`, "The command rule"). For the units that lose an order so, it is
  a command 4 and not a 1 or 2: with its place and target, and 1 for queued. The interface's own cancel has none of these.
- Orders raises 1 and 2, and 4 for them, in `ExpandGroupCommand` (`specs/orders.md`, "The hooks"): one raise for the units that would get an order, and one for those that
  would lose one. A command names units of 512 slots, so an order to more is several commands. The engine raises 3 to 7 (section 4.2, "A raise by the
  engine"), before it publishes the event: ORDERS_QUEUE_BUILD, ORDERS_CANCEL, PLAYERS_GIVE_UNIT, PLAYERS_TRANSFER and LOS_RADAR_SHARE_MAP. It
  raises nothing when the event names no unit where it needs one, or a unit type that isn't there: such a command does nothing.
- Every unit of an item is there. One that died between the command and its tick is left out.
- **The engine's answer** is allowed, for each item. Refused, a unit of 1 or 2 gets no order and keeps those it has, and one of 3 to 7 is
  dropped whole. Nothing on the screen says so; the order panel shows what the units really have.
- It is not raised for what is no player's command: a computer player's orders, the orders that units give themselves, the effects of mods, a mission's
  initial orders, and the share of its income that a player passes on to its allies. Nor for a player's squads, a pause, the speed or leaving the match. The
  scripted commands of a scenario file count as a player's.
- **Up to date.** The match as the commands before this one, of the same tick, have left it.

#### `AllowBuild`

May this unit start to build this one? A yes or no of the moment, unlike `AllowCommand`: it is asked when the building would begin, for every
builder, a computer player's too.

- **Raised** by orders before each `units.CreateUnit` (`specs/orders.md`, "The hooks"): by a factory, a builder on the ground or in the air, and a
  unit that brings a wreck back to life. The place has been found free. It is asked once for each unit, and again only when
  the unit couldn't be made, as at the unit limit, and the order tries again: not while it is being built, nor of the units that help. The start units, those of a mission and those a unit's transfer makes aren't built, and raise nothing.
- **The engine's answer** is allowed. Refused, the builder says that it can't, and the order ends, as one that is impossible does; a factory's order
  ends with all that it still had to build of that type. The unit goes on to its next order.
- **Up to date.** As the order's run found the unit. Nothing is paid yet.

#### `AllowPatrolWork`

May this patrolling unit look for this kind of work?

| Work | It is | A patrol does it |
| --- | --- | --- |
| 1 | to repair a finished unit | while its player's energy is at 20% of its room or more |
| 2 | to help to build an unfinished unit | the same |
| 3 | to reclaim a feature | on the ground while energy or metal is below 20% of its room and it has found nothing to repair; in the air whenever it has found nothing to repair |

- **Raised** by orders in the state 1 run of `RepairPatrol` and `VTOL_RepairPatrol` (`specs/orders.md`, "The hooks"), in each run that would look for the work, computer
  players' units too: 1 then 2, together, before the search for a unit, and 3 before the search for a feature. A patrol that wouldn't look, for the last column above, doesn't ask.
- **The movement stance** is bits 18 and 19 of `Unit.flags`: 0 hold position, 1 maneuver, 2 roam. No function gives a script a unit's stance, so the raise carries it.
- **The engine's answer** is allowed. Refused, the patrol doesn't see that work and goes on. With 1 or 2 refused, the unit to work on is drawn from the rest; with both
  refused no search is made.
- **Draws.** Allowed, the draws are those of the base set. A refusal changes them: with one of 1 and 2 refused the draw is over a shorter list, or isn't made when the list
  is empty; with both refused it isn't made; with 3 refused map's draws of the reclaim pick aren't made.
- **Up to date.** The order's run so far: the patrol has its movement goal.

#### `AllowGuardMove`

May this guarding unit take up its place beside the unit it guards?

- **Raised** by orders in `Follow_Ground`, before the approach goal that takes the unit to its place beside the guarded one, and in `VTOL_Follow`, before the circle's move
  goal (`specs/orders.md`, "The hooks"): in each run that has found nothing to attack, repair or help with, about once a second, computer players' units too. Every
  guard asks, a builder or not.
- **The last word** is 1 when this guard order has at some time given the unit work: a repair, a build to help with, or a copy of the guarded unit's order. It is kept only
  while this hook has a handler.
- **The engine's answer** is allowed. Refused, the unit stays where it is (on the ground it drops the goal it has from the order; an aircraft, which flies on without a goal, is given the place
  where it is, and may drift a little), and the order goes on as ever: it still defends, repairs and
  helps, and a build takes the unit as near as it needs.
- **Draws.** `VTOL_Follow`'s draw for the next point of the circle isn't made when refused. `Follow_Ground` draws nothing here.
- **Up to date.** As the order's run found the units.

#### `AllowSiteClearing`

A builder finds its building site blocked. Shall this unit, one of its player's own that stands on the site with nothing to do, be sent off it?

- **Raised** by orders in `MobileBuild` and `VTOL_MobileBuild`, each time the footprint test refuses the site, but not on the try that gives up, computer players' builders too (`specs/orders.md`, "The hooks"):
  once for each unit that a cell of the site holds and that is of the builder's player, is not the builder, is finished, moves, and is idle: it has no order, or its first
  order has `ORDER_FLAG_IDLE`. A site refused for another reason, with no such unit on it, raises nothing.
- **The engine's answer** is no (2, which a yes overrules), and yes (1) under the set's option `build_over_own_units` (`specs/mods.md`, section 4.6), when the units
  are sent off with no handler too. Allowed, the unit gets a move order, as a player's move without queueing, to a place straight along x or z
  where it stands a cell clear of the site, when there is one on the map: the nearest one, and after each try that has failed the next one. The builder waits and tries again as ever, and gives up after the same number of tries.
- **Draws.** The hook makes none. A unit that was sent off runs its move order, which draws as any move does.
- **Up to date.** As the footprint test saw the site. The units asked about before have their orders.

#### `ProjectileHit`

Does this projectile go off now?

- **Raised** by weapons' projectile update, right before a projectile would go off (`specs/weapons.md`, "The hooks"). The causes, and what a refusal does:

| Cause | It would go off | Refused |
| --- | --- | --- |
| 0 | on the unit it met | it flies on through the unit |
| 1 | at the ground | it is gone, without going off |
| 2 | at a feature | it flies on through the feature |
| 3 | at the sea | it goes on under the water |
| 4 | because its time is over | it is gone, without going off |
| 5 | because it can't turn to what it follows | it flies on |
| 6 | near the projectile it was sent to stop | it flies on |

- A projectile that flies on is asked about again in the next tick that has a reason: a unit it passes through is several ticks long. A
  projectile whose weapon has `noExplode` goes off and flies on as it is, so it is asked about each time, and a refusal of causes 1 and 4 doesn't end it.
- It is not raised for a projectile that ends without going off (one with no `burnBlow` whose time is over, or that leaves the map), for one that
  bounces off the ground, for one that another's blast sets off, for the units a blast reaches, or for the weapon a death sets off.
- **The engine's answer** is allowed. The place is where the projectile is, which for cause 0 is inside the unit.
- **Up to date.** The projectiles before this one, in the order of the table, have made their step of the tick, and their damage is done.

#### `ProjectileCreated`

A projectile begins its flight.

- **Raised** by weapons when a projectile has all that it starts with (`specs/weapons.md`, "The hooks"): by a unit's shot, by each shot of a burst, and by SPAWN. The entry
  that a burst's shots come from stands still at the gun and isn't told of.
- **The number** is the projectile's own from its start to its end. They are given from 1 up in each match, and none is given twice. `ProjectileHit` has it, and the
  changes `WEAPONS_SET_PROJECTILE` and `WEAPONS_END_PROJECTILE` take it.
- What a handler sends for it is applied before the projectile makes its first step, but for a shot of a burst, which is made while the projectiles make theirs and takes its first in the next tick.
- For the first shot of a unit's weapon it comes before `WeaponFired`.
- **Up to date.** As the unit's update has it: the weapon isn't reloading yet.

#### `WorkAmount`

How fast does this unit do its work? A unit that builds or repairs makes a step in each tick, and one that heals itself in each eighth.

- **Raised** by units' building and repair (`specs/units.md`, "The `WorkAmount` hook"), before the step is paid for: for a builder, a factory and each
  unit that helps, for repairs by a unit or a repair pad, and for a unit that heals itself, one that is still being built included. Not for a step on a unit that needs no more, for
  a building that decays because its builder has gone, or for reclaiming and capturing.
- **The engine's answer** is 1000, one step. **The result** is in thousandths of a step and held to 0 to 1000000. Whole steps are made, by the tick's number: 500 makes
  one in every second tick, 1500 one and two in turn, 2000 two in each. Each step costs what it does without the hook, so the whole costs the same. With 0 no step is
  made and nothing is asked for: the unit keeps its order and asks again in the next tick, as when resources run out.
- **Up to date.** The match as the orders and units before this one, of the same tick, have left it.

#### `MatchResult`

What has the match come to for this player: 0 it goes on, 1 the player has won, 2 the player has lost?

- **In a match with a local player**, a skirmish or a campaign mission, players raises it at each of the local player's checks from tick 1 on, every 30 ticks, and for no other player (`specs/players.md`, "The hooks").
  The engine's answer is 1 or 2 when its own victory or defeat check is met, else 0.
- **In a match between people** the engine raises it itself, for each player that plays, a computer player too, in slot order, after the logic of tick 1, of each tick divisible by 30, of the
  scenario's last tick, and of a tick in which the engine's answer for some player has changed (`specs/engine-play.md`, 4.8, "A match between people"). The engine's answer is 2 for a player that is out, 1 for the others when the match is decided, and else 0.
- **The result** is 0, 1 or 2, and any other value counts as 0. The match ends by the countdown that the engine's own end has, so some seconds after the answer. In a match between people that is when no
  player's result is 0, and with these results. Where a handler's result is 0 and the match isn't decided, the countdown is taken back, so a wait that is broken off starts anew.
- In a match with a local player a 2 where the engine's answer isn't 2 ends the match, too, where a player who loses its last unit would get a new commander or watch on.
- An answer doesn't change what the player has or may do: one who has lost by it and still has units plays on until the match ends.
- **Up to date.** In a match between people the tick is complete. In one with a local player, as the players pass has left it.

#### `PlayerLeft`

A player leaves a match between people, or the connection to it is lost.

- **Raised** by the engine, for a player that plays, when it delivers the player's first `Leave`, before the tick of the command. The player's units are destroyed right after, so what the
  handlers send comes first: a unit given to another player stays.
- It is not raised in a match with a local player, whose end it would be, nor when the host's leaving breaks the session off.
- **Up to date.** The match as the commands before this one, of the same tick, have left it.

#### `MatchEnded`

The match ends, with this result for the player: 1 won, 2 lost.

- **In a match with a local player**, players raises it for the local player when it ends the match: by the countdown, after a defeat that no watch mode follows, or by a
  `PLAYERS_END_GAME`. It comes before the end is written, and once: not when `endGameFlags` has bit 2 already.
- **In a match between people** the engine raises it for each player that plays, in slot order, after the logic of the tick the match ends at, before that tick is hashed.
- It is not raised when the player leaves the match, when a session breaks off, or when the host leaves while the end is awaited. A `PLAYERS_END_GAME` ends no match between people, and
  raises nothing there.
- **Up to date.** The match's last tick, complete.

#### `AIBuildRating`

How much does a computer player want this type next?

- **Raised** by ai in the build choice (`specs/ai.md`, "The hooks"): for each entry of a factory's or a building unit's build list, when the choice is made.
- **The engine's answer** is the type's build rating, 0 when the player is short of energy or metal or has as many as its profile allows.
- **The result.** Above 0 the type is a candidate, and its chance is the result against the others' ratings; 0 leaves it out. A result that isn't the engine's is held
  to 0 to 1000000. A type of another side than the builder's is still dropped.
- **Draws.** The choice draws `RandomInt` once for each candidate, so an answer that makes a type a candidate, or takes one out, adds or takes away a draw, and one that
  changes a rating changes the ranges of this draw and the later ones of the same choice.
- **Up to date.** The player's resources and unit counts as `UpdatePlayerAI` and the match left them.

#### `AIBuilderLimit`

A computer player's commander, the unit whose definition can capture, builds while the player has fewer than this many units that can build. From that many on, it builds no more and moves
with the scout squad.

- **Raised** by ai at the start of each run of a player's `ScoutTimer`, every 90 ticks, whether or not the squad has such a unit. One answer serves the whole run.
- **The engine's answer** is 5.
- **Draws.** A commander that builds makes the build choice and the search for a place, with their draws, and one that moves may draw a direction. So another answer can change the draws of
  the run.

#### `AIStockpile`

How many more rounds does a computer player order for this weapon? By its own rules it orders none for the launchers of the game's data: it orders only unit types that a unit's build list holds, and those launchers have no list. So its
nuclear missile and anti-missile launchers never fire unless a mod has it order rounds.

- **Raised** by ai in the assignment pass, every 30 ticks, for each finished unit of a computer player that may be selected and each of its weapon slots whose weapon has `stockpile`
  and has no order to make rounds (`specs/ai.md`, "The hooks"). While such an order lasts it isn't raised for the slot.
- **The engine's answer** is 0, none.
- **The result** is held to 0 to 200. Above 0, ai gives the unit an order for that many rounds, `BuildWeapon` (`specs/orders.md`), which makes them one after another and charges the
  player as a person's does. The handler is told the rounds held, so one that answers *most* − held, at 0 or more, keeps about *most* at hand: a round fired while the order lasts
  is made up by the next order.
- **Draws.** None: the order draws nothing from any stream when it is added.
- **Firing** needs no hook: a computer player's armed units fire at will and are given targets as `specs/ai.md`, "Retargeting one slot", says, stockpiled weapons among them.
- **Building** the launcher is another matter. A stock profile sets the launchers' limit to 0, which a mod changes in its data or overrules with `AIBuildRating`.

#### `AllowComputerPlay`

Does the game play for this computer player? With a no its units are left to the mod, which gives them their orders and queues their builds with `Send`.

- **Raised** by ai (`specs/ai.md`, "The hooks") for an active player of type 2 that has a squad manager: in each players' pass, before anything of the player's squads
  is done, which is once a tick and once at the end of the match load; and each time a unit of the player whose definition can capture, its commander, is attacked, before ai stops it.
- **The engine's answer** is allowed.
- **Refused in the players' pass**, `UpdateSquads` does for the player what it does for a person's: it only finds new targets for the weapons of units that fire at will, but not for those that
  fire by command, such as a D-gun. So for that tick ai sets no unit's stances, puts none in a squad, runs no squad timer, and so chooses no build and gives no order. `AIBuildRating`, `AIBuilderLimit` and `AIStockpile`, which are
  asked in what is left out, aren't raised.
- **Refused at an attack**, the unit keeps its orders. Allowed, ai publishes its STOP, and gives the commander nothing to build for the next 30 to 329 ticks.
- **What goes on.** A no takes back nothing: orders, builds and squads stay as they are. The player's unit counts and base position are kept up to date. `Player.type` is still 2, so the match,
  its result and every other module treat the player as a computer player. The orders that units give themselves, as in retaliation, are not ai's.
- **A yes after a no.** The timers whose tick has passed all run in that tick, and a unit made meanwhile joins a squad in the next assignment pass.
- **Draws.** What isn't run draws nothing, so a no changes the later draws of `RandomInt`, which are every computer player's.
- **Up to date.** In the players' pass, the match as the units, projectiles and explosions of the tick have left it. At an attack, the hit is still being applied (`specs/weapons.md`, "The application"): the unit's health, its last
  attacker and the kind of its last damage are those from before the hit.

Not asked about a player that a mod plays (section 3.6): no handler of any mod has a say in it.

#### `ComputerTurn`

This mod's AI has a turn for a computer player that it plays (section 3.6).

- **Raised** by ai (`specs/ai.md`, "The hooks") in each players' pass, where `AllowComputerPlay` would be, once a tick for each active player of type 2 that has a squad manager and that a mod
  plays. It is not raised at the end of the match load, so the first is in the first tick.
- **The handlers called** are the assigned mod's alone (section 4.3), in the order of its `hooks`. One player's turn is one raise, and the players have theirs in the order of the pass.
- **What the game leaves out.** ai does for the player what it does after a refused `AllowComputerPlay`, in the pass and at an attack on its commander, whatever the handlers do and even when their
  filters don't hold the player. `AllowComputerPlay`, `AIBuildRating`, `AIBuilderLimit` and `AIStockpile` aren't raised for the player. A handler that fails gives up that turn only.
- **When the mod is dropped** the player is the game's from its next turn on, as after a yes that follows a no, and those four hooks are raised for it again. No other mod takes it.
- **Effects** are applied right after the players' pass (section 4.5). `Send` doesn't look at whose units an effect is about: the assignment keeps other mods from being asked about the player, not from
  ordering its units.
- **Draws.** None, and what the game leaves out draws nothing, as for `AllowComputerPlay`.
- **Up to date.** The match as the units, projectiles and explosions of the tick have left it. The turns of the players before this one are done, but the effects they sent aren't applied yet.

#### Deferred points

These are named by #199, #196 or the kit's interface headers and are not in version 1.13. Each gets an id, its words and
its raise when its spec is written:

- Does this unit give sight.
- The other decisions of computer players than `AIBuildRating`, `AIBuilderLimit`, `AIStockpile`, `AllowComputerPlay` and `ComputerTurn`.
- `UnitWaterState`.
- `AllowCloak`, `StatsAccumulate`,
  `AircraftSeekRepair`, `IdleBuilderAction`, `WeaponSpread`, `ProjectileExpired`.
- `GuardResponse` and other points whose answer is richer than the three kinds, such as a chosen action.
- Hooks that do not affect the simulation, such as the interface's, are not of this spec: `specs/client-lua.md` has them.

### 4.10 Checks when the mod set is resolved

The resolver (`specs/mods.md`) refuses a mod set, naming the first mod in load order that fails, when:

- a handler names a hook that is not 1 to *N* of this build's version;
- a handler names a hook that no module of the resolved set lists in its `raises`, so a fork that stops raising a
  hook is found before the match. `PlayerLeft`, which only the engine raises, is in no such list and is not refused;
- a handler names a WASM export its module's entry does not list, or a Lua script the mod does not have;
- a module lists a hook in `raises` and does not import `hooks.Raise`;
- a WASM handler's `filter` lists a subject outside its hook's range, or gives a key for a hook whose subject has no
  custom keys (a COB value number, a tick's phase, a player's number, a game type, a feature type, a command).

Unsynced code (`specs/mods.md`, section 4.16) is never a handler: no hook of this spec calls it, and it can't call `Send`
or `StoreWrite`. It runs as `specs/client-lua.md` says, with callbacks of its own, and of the stores it reads only its own
mod's.

### 4.11 The questions of #199

| Question | Where it is answered |
| --- | --- |
| What state a handler sees | section 4.9, "Up to date", for each hook; section 4.8 for stores |
| The shared store | sections 3.3 and 4.8 |
| Refused changes | section 4.5, `Outcome` |
| Recursion | section 4.5, "Recursion" |
| Random numbers, and the engine's draws | section 4.7 |
| Calls inside a module | every hook is raised from inside the module that owns the decision (section 4.9); no hook is raised by wrapping a slot |
| Forked modules | section 4.10 |
| Errors and limits | section 4.6 |
| WASM handlers | sections 2 and 4.3 |
| Cost | deferred: the budget is set from the measurement of `nottoair` in a large battle (#196) |
| The oracle kit | the `hooks` group is btm's own (section 8); naming new points in the kit's headers is a kit request, which btm does not wait for |

## 5. Exactness

- **Words.** Every word of an argument list, of `current`, `out` and `answers`, and of the hook-active words is a
  32-bit little-endian value. Unit numbers, weapon slots, weapon IDs and value numbers are signed; an Allow word is
  read unsigned and must be 0, 1 or 2.
- **Counts.** `Raise`'s result counts items, from 0 to `count`. A Value item's result differs from the engine's when
  the 32 bits differ.
- **SplitMix64.** The state is an unsigned 64-bit word *x*; every sum and product wraps modulo 2^64. The next output:
  *x* becomes *x* + 0x9e3779b97f4a7c15; then *z* = *x*; *z* = (*z* XOR (*z* >> 30)) × 0xbf58476d1ce4e5b9;
  *z* = (*z* XOR (*z* >> 27)) × 0x94d049bb133111eb; the output is *z* XOR (*z* >> 31). The shifts are logical.
- **Tickets** are unsigned 32-bit; a match never issues 2^32 of them for one mod. `Outcome`'s argument is read signed:
  0 or below is no ticket.
- **Order.** Handler calls, sent-effect deliveries and the store writes of handlers happen in the order section 4
  gives, which is the same on every machine.

## 6. Quirks

None. This spec states btm's own behaviour: no recording of 3.1c has a hook.

## 7. Examples

No recording of the kit raises a hook. These are worked from this spec's own definitions.

1. **A batched `CanTarget`.** Shooter unit number 251, weapon slot 0, weapon ID 16, candidates 2, 3 and 4.
   `CanTarget`'s word (`g_hookWords` + 4) is 1, and its handler has no filter, so bit 0 of byte 2 of the hook's
   interest bitset (subject 16) is 1. The argument list is the six words 251, 0, 16, 2, 3, 4, `count` 3,
   and the answers 1, 1, 1. One handler answers no for candidate 3 (`out` 0, 2, 0). The answers become 1, 0, 1 and
   `Raise` returns 1: candidate 3 is not eligible, and the search makes no distance draw for it.
2. **A yes that overrules, and a no that wins.** `AllowReclaim` for a unit whose type lacks 0x400 in `flags2` and a
   target whose `flags & 3` is 0: the engine's answer is 2. Mod 0's handler answers yes: the answer becomes allowed,
   and mod 1's handler sees `current` 1. If mod 1 answers no, the result is refused (0) and `Raise` returns 0; if it
   gives no opinion, the result is allowed (1) and `Raise` returns 1. With `t.flags & 3` equal to 2 the engine's
   answer is 0, and mod 0's yes leaves it refused.
3. **The same reset twice.** A mod whose `sends` is `[99]`: in one module run, two of its handlers each send a
   `TARGETING_RESET` (99, 12 bytes: the kind, the unit's block offset, weapon 0) for the same unit, whose weapon 0 has
   a unit target: tickets 1 and 2, outcomes 2 and 2. After the run the first is applied: targeting's `Apply` clears
   the target and returns 1 (outcome 1). The second finds the slot with no target, and `Apply` returns 0 (outcome 0,
   `specs/targeting.md`). In a later call, `Outcome(2)` gives 0.
4. **Seeding.** With `game_seed` 1 and a mod-set digest whose first 8 bytes are 0, *s* = 1. The first mod's `stream`
   is 0x910a2dec89025cc1 and the second's 0xbeeb8da1658eec67. The first mod's first `Random()` takes its stream to
   0x2f41a7a6084cd8d6, outputs 0x5e41ab087439611e and gives 1581361928; its second outputs 0xf18d6ce93d6cf1ee and
   gives −242389783.
5. **An unused hook.** With a mod set whose handlers are all on `CanTarget`, units reads word 4 (`UnitCreated`) in
   each `CreateUnit` that returns a unit, finds 0, and calls nothing: the call's imports, writes and draws are those
   of `specs/units.md`.

**Not covered:** every behaviour of this spec is new to btm, so the kit's gate judges none of it. The mods MVP's tests
(#199, "Done when") cover it.

## 8. Kit version

Kit `interfaces-v239` and `reference-traces-v116`, for the kit's names this spec uses: the module ABI, `kit:layout.json`,
`kit:docs/schedule.md` and `kit:docs/scenario-format.md`. The `hooks` group, version 1.13, is btm's own and is not in the
kit: the kit's interface headers name hook points ("Hooks:" lines, ABI section 6) and define no way to raise one.
