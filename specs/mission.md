# mission

## 1. Role

The mission is the match's description as the menus and the load of a match see it: the game type
(campaign, skirmish or multiplayer), the campaign file and which of its missions is current, the files
the mission names (the terrain, the briefing, the narration, the AI profile and others), the map's
figures that the simulation reads (wind limits, gravity, tides, sea damage, score multipliers, start
resources, surface metal), the start positions, and the units and features the mission places at the
start of a match. The block holds one mission record. The slots that load or replace it run outside
the tick, from the menus, the load of a match and the saved game; the queries read it, some of them
inside the tick, and nothing in the tick writes it.

The module also builds the record. Its seven setup slots (`kit:docs/module-abi.md`, section 18.9) make an empty record
of a game type, load a campaign, a map or a mission of a campaign from the game's files, pick the schema of a map
file for the players of the match, build the list of maps and place a start unit. For that the module reads the files
itself, through the files service, and parses the map files as TDF text; it makes the mission file it hands to players' conditions with
the TDF services, loads the campaign file into the record's `list` with them and reads a file the caller parsed through them (section 2, "Kit gaps", K5). Nothing it does runs in a
tick, and it keeps nothing between calls outside the block.

## 2. Interface

### Slots (`kit:interfaces/mission.h`, version 2.0)

The header's slots. Fifteen of them stay in the engine (see the manifest entry): the host calls their native default,
and the module does not export them. The other nineteen are the module's own exports, and seven of those are setup slots (ABI section 18.9, "The setup slots"),
called outside any tick.

| Slot | When the engine calls it |
| --- | --- |
| `GetGameType` | whenever a caller needs the game type, inside the tick and out |
| `GetNameSlot` | when a caller needs one of the mission's file names (an AI's load, the use-only list, the terrain) |
| `SetMissionType` | a setup slot: from the scenario setup of test mode (with the scenario's game type), the start-up settings load, the menus and the lobby, before a mission is loaded |
| `FreeOtaEnumCacheAndMission` | an engine slot: when the game shuts down |
| `AdvanceMission` | an engine slot: when a campaign mission is won and the game is saved |
| `GetCampaignName` | an engine slot: from the menus and the saved game |
| `GetMissionIndex`, `GetMissionName`, `HasMissionName` | from the menus and the saved game |
| `GetStartPosition`, `CountStartPositions` | at the load of a match, and for the camera |
| `LoadCampaign`, `LoadMissionByName`, `SelectMission`, `RefreshMapList` | setup slots: from the menus and the saved game, to pick the mission; `LoadCampaign` and `LoadMissionByName` also from the scenario setup of test mode (the scenario's campaign, and its map or mission name; `kit:docs/scenario-format.md`), and `RefreshMapList` from the start-up settings load |
| `MissionExists` | an engine slot: from the menus |
| `ComputeMapChecksum`, `GetTerrainLength`, `GetTerrainSizeTier` | engine slots: the lobby's map check |
| `CountMissions`, `GetCampaignMissionName` | engine slots: the campaign menus' list of missions |
| `GetBriefing`, `GetDescription`, `GetPlanet`, `GetTranslatedName`, `GetMemory`, `GetNumPlayers` | engine slots: the menus' map and mission screens |
| `SelectSchema` | a setup slot: the engine's list of maps (the skirmish selector and the lobby), with a map file it has parsed (section 4, "`SelectSchema`") |
| `GetMissionParams` | whenever a subsystem needs the map's figures, inside the tick and out |
| `CountMissionUnits`, `GetMissionUnit` | at the load of a match, to create the mission's units; units' lookup of a mission unit |
| `SetMissionUnitPosition` | a setup slot: after the steps of the load, once for each unit the load places, with the position snapped to the unit's footprint |
| `CountMissionFeatures`, `GetMissionFeature` | at the load of a match, to place the mission's features |

`kit:docs/schedule.md` gives the order of the load of a match; the mission is loaded before it starts, and no scenario
changes the game type or loads a mission from inside the tick.

### The engine's slots

The kit's manifest entry for mission (`kit:wasm/modules.json`, `modules`, the entry named `mission`) lists 15 slots
under `engine`. By ABI section 6, "Engine slots", each stays in the engine: the host calls the engine's native slot,
the module does not export it, and the module reads what it builds in the block. They are `FreeOtaEnumCacheAndMission`
(the entry's reason: "engine free: frees the cache of map names and the mission, which the engine keeps"),
`AdvanceMission` ("engine load: moves a campaign on to its next mission after a won mission, which no scenario
reaches"), and 13 queries: twelve with the entry's reason "a query no match makes: it serves the menus and the map list", and `MissionExists` ("a campaign query no match makes: it reads the campaign file"). They are `GetCampaignName`, `MissionExists`,
`ComputeMapChecksum`, `GetTerrainLength`, `CountMissions`, `GetCampaignMissionName`, `GetBriefing`, `GetDescription`,
`GetPlanet`, `GetTerrainSizeTier`, `GetTranslatedName`, `GetMemory` and `GetNumPlayers`. ABI section 9.3, "What stays in
the engine", names `GetCampaignMissionName` among them: its localised key needs the translation table's language prefix,
which no import gives. ozgb/btm#43 moves the engine's slots into the modules later. Before `interfaces-v266` (#1966) the
seven setup slots were in `engine` too.

Section 4 still states what each engine slot does, since that is the block data the module's slots write and read, and the
scenario traces judge it (section 3).

### The manifest entry

The kit's entry for mission is the module's entry, and this spec follows it exactly:

- `name` and `interface`: `mission`.
- `majors`: `mission` 2, `files` 3, `players` 5, `wind_meteors` 3, `services` 4.
- `layout` 1 (ABI section 4.3).
- `exports`, in this order: `GetGameType`, `GetNameSlot`, `SetMissionType`, `GetMissionIndex`, `GetMissionName`,
  `GetStartPosition`, `LoadCampaign`, `LoadMissionByName`, `RefreshMapList`, `SelectMission`, `CountStartPositions`,
  `HasMissionName`, `SelectSchema`, `GetMissionParams`, `CountMissionUnits`, `GetMissionUnit`,
  `SetMissionUnitPosition`, `CountMissionFeatures`, `GetMissionFeature`: 19 slots, within the 32 of the table range.
  The seven setup slots, `SetMissionType`, `LoadCampaign`, `LoadMissionByName`, `RefreshMapList`, `SelectMission`,
  `SelectSchema` and `SetMissionUnitPosition`, are exports of the module (ABI 18.9); a module that lacks one is refused
  (ABI 18.9, "Which kit a module is judged at").
- `engine`: `FreeOtaEnumCacheAndMission`, `AdvanceMission`, `GetCampaignName`, `MissionExists`, `ComputeMapChecksum`,
  `GetTerrainLength`, `CountMissions`, `GetCampaignMissionName`, `GetBriefing`, `GetDescription`, `GetPlanet`,
  `GetTerrainSizeTier`, `GetTranslatedName`, `GetMemory`, `GetNumPlayers`, each with the entry's reason (the section
  above); the module exports none of them.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI 8.2). The module uses `g_game` and
  `g_blockBase` only.
- `data_base` 655360 and `table_base` 496: the module's window is the `window` bytes (32768, the manifest's top-level
  `window`) from 655360, and its table range the 32 entries (`table_slots`) from 496 (ABI 2).
- Slot kinds (the entry's `slots`, also `signatures.mission`):

| Slot | Kinds |
| --- | --- |
| `GetGameType`, `GetMissionIndex`, `CountStartPositions`, `HasMissionName`, `CountMissionUnits`, `CountMissionFeatures` | `[] -> int` |
| `GetNameSlot` | `[int] -> linear` |
| `GetMissionName` | `[] -> linear` |
| `SetMissionType`, `RefreshMapList` | `[int] -> void` |
| `GetStartPosition` | `[linear, int] -> int` (the `Vec3` out, the id) |
| `LoadCampaign` | `[linear] -> void` (the campaign file's name) |
| `LoadMissionByName` | `[linear] -> int` (the map's or mission's name) |
| `SelectMission` | `[int] -> int` |
| `SelectSchema` | `[int, linear, linear] -> int` (the game type, the parsed file, the buffer for the schema's name) |
| `GetMissionParams` | `[linear] -> void` |
| `GetMissionUnit`, `GetMissionFeature` | `[int, linear] -> int` |
| `SetMissionUnitPosition` | `[int, linear] -> void` (the index, the `Vec3`) |

A text a slot returns points into the record, in the block: a `linear` address, the record's address plus the
field's offset, or 0 for "none". `HasMissionName` returns 0 or 1.

- `imports`, every one listed and nothing else (ABI 9.1), in the entry's order:

| Import | Kinds | Used for |
| --- | --- | --- |
| `files.LengthByName` | `[linear] -> int` | the size of every file the module reads itself (a map file, the briefing), and the terrain file's size for `exists` (section 4, "File names" for `exists`, "Reading a file" for the others) |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` | the bytes of those files, from position 0, into a buffer of the module's own |
| `files.FindFirst` | `[linear, linear, int, int] -> int` | `RefreshMapList`: the search of `Maps\*.ota` (the find record of a 280-byte buffer of the module's own) |
| `files.FindNext` | `[int, linear] -> int` | `RefreshMapList`: each entry after the first |
| `files.FindClose` | `[int] -> int` | `RefreshMapList`: the end of the search |
| `players.RegisterConditions` | `[linear, linear] -> void` | a load: the conditions of the mission file, with the object `NewConditions` made and the `TdfFile` of that file |
| `players.DeleteConditions` | `[linear] -> void` | a load: the conditions of the previous mission, which it frees with the object; `SetMissionType`: those of the record it frees |
| `players.NewConditions` | `[] -> linear` | a load: the new conditions object |
| `wind_meteors.LoadMeteorDefaults` | `[linear] -> void` | a load: the meteor shower's figures when the schema gives none or an incomplete set |
| `services.FatalError` | `[linear] -> void` | the choice of a schema in a file that has no `GlobalHeader`; a file that can't be parsed (section 4, "Reading a file") |
| `services.TdfFile_Construct` | `[linear] -> void` | a load: the `TdfFile` of the mission file, a 12-byte object of the module's own memory |
| `services.TdfFile_Destruct` | `[linear] -> void` | a load: the end of that file; `LoadCampaign` and the freeing of the record: the campaign file of `list` |
| `services.TdfFile_LoadFile` | `[linear, linear] -> int` | a load: the mission file, for `players.RegisterConditions` alone; `LoadCampaign`: the campaign file, into the record's `list` |
| `services.TdfFile_SelectRecord` | `[linear, linear] -> int` | a load: the header record of the mission file, selected before `players.RegisterConditions`; the campaign file's mission records in `list`; the records of a caller's file in `SelectSchema` |
| `services.TdfRecord_GetFieldString` | `[handle, linear, linear, int, linear] -> int` | the text keys of a mission record of `list` (`missionname`, `missionfile`), and the keys `type` and `specialwhat` of a caller's file in `SelectSchema` (record, destination, key, size, default) |
| `services.SimAlloc` | `[int] -> linear` | the record, the tables of a load, the briefing, the list of maps, and the buffers a file is read into |
| `services.SimFree` | `[linear] -> void` | what a load or `SetMissionType` replaces, and the buffers of a read |
| `services.TdfFile_SelectRecordAt` | `[linear, int] -> int` | `SelectSchema`: the sub-records of a `specials` record of a caller's file, by index |
| `services.Emit` | `[linear, int] -> void` | a load: the three wind_meteors events (`publishes`) |

  The calls, their order in each slot and their arguments are in section 4. A recording shows a publish (`services.Emit`) as a line with
  the effect's fields, and the calls of `files.LengthByName` and `files.ReadAt` are not lines of a recording
  (`kit:docs/replay-format.md`, "The imports of a load"). No recording holds a setup slot, so the order is the
  reference's and the entry's, not a recording's (section 2, "Kit gaps", K1). The module makes no `LoadAlloc` (ABI 18.2: a setup slot keeps what it keeps in the
  block). The table import every module has (`env.__indirect_function_table`, `kit:docs/module-abi.md`) is not an
  entry of `imports`.
- `publishes`: `{"64": 4, "65": 4, "66": 52}`, the kinds and sizes `Emit` takes: WIND_METEORS_ENABLE (64) and
  WIND_METEORS_DISABLE (65), which are the header (4 bytes), and WIND_METEORS_PARAMS (66), the header and a
  `MeteorShowerParams` (4 + 48 = 52 bytes). The module has no outbox of its own: its `Emit` in a setup slot is judged and
  delivered as the engine's publish of the same bytes (ABI 18.3, "Publishes", "An entry with no outbox of its own"), and an
  `Emit` of any other kind is refused. The module publishes them only in a load (section 4, "The meteor shower").
- `fuel_budget` 4000000 and `size_budget` 7000 (ABI 11.3). The `fuel_budget` is sized by the largest map file a load of the module parses, not by the scenarios (ABI 11.3), and both are provisional for a blocked entry: the gate does not judge them.
- `blocked`: `true` in the kit's entry (ABI 4.2). The gate judges a module of it on the recordings route, without budgets (ABI
  section 15, "A blocked entry is judged without budgets"): every recording of `kit:tests/replay/mission/`, with
  `budgets: not_judged`. The seven setup slots have no recording (section 2, "Kit gaps", K1), so that route never calls
  them, and a core that plays a match with the module judges them by the traces. A module built from this spec still
  meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`. The load slots burn from the
  load window of ABI 11.3, one window for every call before tick 1.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3, in the kit from `interfaces-v237`). Its
  build runs the kit's canonical-NaN pass, or one written from the rule, on the linked module, before or after the
  fuel pass, and last the kit pass's `--check` on the module as it ships, which must exit 0 (`specs/TEMPLATE.md`,
  section 2, "NaNs", gives the tool, its exit status and why the order does not matter). The engine's loader refuses a
  module that breaks the rule, and the module cannot count on the engine to rewrite it at load
  (`specs/engine-core.md`, section 4.9).
- Hooks: every slot of `kit:interfaces/mission.h` says "Hooks: none", so the module raises none.

### What the engine's slots need

The engine's slots reach these engine calls, which no import of the module's entry offers. The list is for ozgb/btm#43, which moves the
slots into the module: the module of this spec exports none of them.

1. **The parser's records:** the campaign file, which the module loads into the record's `list` and the host keeps for the engine's slots (ABI 8.1, "A file the engine keeps"), the count of its mission records and a mission record's text keys, which the engine's slots read from it; and the checksum the parser keeps for a record's text, which
   the module writes into `headerChecksum` itself (section 4, "The header").
2. **The language:** the player's preferred language, the language prefix the translation table uses for localised keys, the
   translation of a key, and the key whose translation equals a text. The module has none of them (K2).
3. **A message** the engine shows for a failed load. The module has no import for it (K3).
4. **The engine's list of map names** and its release (`FreeOtaEnumCacheAndMission`).

### Kit gaps

At `interfaces-v270` the kit and its recordings leave these open; each is stated below as the spec treats it. The numbers are this spec's own. The kit settles, at `interfaces-v270`, the campaign file the engine's slots read in the record's `list` (ABI 8.1, "A file the engine keeps"), `SelectSchema` for a file the caller parsed (ABI 8.1, "A file the caller parsed"), the `fuel_budget` (ABI 11.3) and the address kind of the pointer fields `Game.options` and `Mission.mapList` (ABI 7.1, "A raw pointer field of the block is a linear address"); each is stated where it is used.

- **K1, no recording holds a call of the seven setup slots.** The kit's schema marks each `record: false` (ABI 18.9), `kit:tests/replay/loads.json`
  has no recording of mission, and a search of `kit:tests/replay/` finds no call line and no import line of `SetMissionType`, `LoadCampaign`,
  `LoadMissionByName`, `SelectMission`, `SelectSchema`, `RefreshMapList` or `SetMissionUnitPosition`. The two recordings of mission
  (`console-ilose` and `long/mission-build-unit`) start after the load, and the blocked entry's recordings route plays no scenario (ABI 15). Only a
  core that plays a match with the module judges the slots, by the traces (`kit:docs/core-gate.md`, "What judges a load"). Tick 1 hashes the fields of
  section 3, "Between ticks", and nothing else of the record. The other fields, the texts among them, are read by other modules through the queries
  (`GetNameSlot` of slots 1, 6 and 7 gives the terrain file, the use-only list and the AI profile, and what those load is judged) or by the menus, and
  this spec states them from the reference; no gate compares the rest. Each subsection of section 4 says which recorded field confirms what.
- **K2, the language.** ABI 18.3, "The data language directory", puts the player's language outside the contract: no import gives it. The game's preferred language is English, and nothing changes because of the data: no translation table holds an English entry, and no campaign, map or header file holds a language-prefixed key. So the module builds each file name in the plain directory, reads a localised key as the key itself, and takes a text as its own translation; no text is the key of a translation (section 4, "File names", "Reading a file"). A game with another language or a table of translations is outside the contract.
- **K3, the messages.** The entry has no import that shows a message box, and `services.FatalError` ends the game. The module shows no message for a failed load: it ends the load with the result and the writes that section 4 gives for the failure. No stored scenario reaches a failed load (a name the game data does not hold exits the scenario with status 2, `kit:docs/scenario-format.md`), so no gate sees a message.
- **K4, the list of maps.** `RefreshMapList` leaves in the record's `mapList` the first usable map's name only and in `mapCount` 1 (0 when no map is usable), whatever `multiplayer` is (section 4, "RefreshMapList"); `kit:interfaces/mission.h` says it builds the list of maps, and the module's list is that one name. It builds it again in each call that needs one. The first map of the list is what the load takes from it, and the trace hashes `multi`, not the list or `mapCount`, so the list beyond its first usable name is not judged. The order of the host's listing (`kit:docs/files-gate.md`, "The order of a disk listing", for the disk, and each archive's own order after it) gives the first map, and the first map of that listing is `Canal Crossing`, the one both recordings read first. The kit holds no game data, so the order of the listing cannot be checked from the kit; what the kit shows is that name read at tick 0, not which slot made it. The reference's `RefreshMapList` also fills the engine's cache of the map names and sets the busy cursor while it lists; the module can do neither (the entry has no import for either), so the engine makes its list at the selector with `SelectSchema`. The cursor line of the display logs of the frontend scenarios is for the maintainer to check. Which maps are usable does not depend on `Game.numPlayers` or `table_2c28`: the choice for the list is the type 3 choice, which those do not enter.
- **K5, the TDF services in the load slots, and the mission file read twice.** ABI 18.3 says a `TdfFile_*` or `TdfRecord_*` call is a fault in a load slot, that the one file read through them is the mission file passed to `players.RegisterConditions`, and that no other setup or load slot reads a file through them. At `interfaces-v270` the entry imports `services.TdfRecord_GetFieldString` and `services.TdfFile_SelectRecordAt`, and ABI 8.1 ("A file the engine keeps", "A file the caller parsed") gives the module the campaign file in `list` and the file of a `SelectSchema` caller. This spec follows the entry and ABI 8.1: `LoadCampaign` calls `services.TdfFile_LoadFile` on the campaign file, `LoadCampaign`, `SelectMission` and `LoadMissionByName` (type 1) read it with `services.TdfFile_SelectRecord` and `services.TdfRecord_GetFieldString`, and `SelectSchema` reads the caller's file the same way. ABI 18.3 says otherwise; which text moves is for the maintainer to decide. The mission file passed to `players.RegisterConditions`
  is the map's or mission's own. The module reads and parses that file itself for the keys of its header and its schema, and also makes it with `TdfFile_Construct`, `TdfFile_LoadFile` and `TdfFile_SelectRecord` for the
  conditions (section 4, "Loading the mission"). The two readings give the same file, since both read the same path. The entry has `services.TdfRecord_GetFieldString` and `services.TdfFile_SelectRecordAt` and no import that reads an int or a double key, and they serve the campaign file and a caller's file only.
- **K6, the order of the imports and of the allocations.** No recording holds a setup slot. What a core can observe, and so what is required: the calls of `players` (`DeleteConditions` of the old object before the record's frees, `NewConditions` before `RegisterConditions`, which comes between `waterdamage` and `killmul` of the header), the three publishes (kinds, sizes and the order of section 4, "The meteor shower", delivered at once in the order of the calls), and what the calls leave in the record and in the `Game` fields. The kit does not say that a core judges the order of the `SimAlloc` and `SimFree` calls of a setup slot (`kit:docs/replay-format.md` compares them in order for a recorded slot). The module may choose the order and timing of the file reads, the sizes and order of its `SimAlloc` and `SimFree` calls, the buffers it reads files into and the order of the writes that no import call lies between: the trace hashes no address, so no gate sees the sizes or the offsets of the block's allocations (`kit:docs/trace-format.md`, section 8.20). Where section 4 states an order of allocations, it is the reference's where it has one, and is a suggestion, not a requirement.
- **K7, outside the contract.** No recording holds it, so no gate reaches it, and `kit:interfaces/mission.h` states nothing for it: a text of 256
  bytes or more where a slot takes a name; `SelectMission` or `LoadCampaign` on a record that is not of type 1 (or with no campaign); a file that can't be
  parsed as TDF text, and a schema choice in a file with no `GlobalHeader` (the module ends the game with `services.FatalError`, whose text no
  gate compares); a number in a `specialwhat` beyond the int range; a `SetMissionUnitPosition` with a null `pos`; a campaign of more than 29 missions (K12); and the weighing form of `SelectSchema` on a caller's file for a map with many `Network` schemas (it keeps a handle for each schema, its `specials` record and every child, past 32 on the largest maps). A record with no campaign calls no import in `SelectMission` and `LoadMissionByName`. A null `parser` of `SelectSchema` is outside the contract too.

- **K8, the callers of the setup slots.** The ABI 18.9 row of `LoadMissionByName` says it is judged by tick 1 of every scenario that is not a campaign's. This spec reads the campaign scenarios as callers of it too: `kit:docs/scenario-format.md` says `map` is the mission's name in the campaign under game type 1, and the campaign scenarios load their mission through `LoadCampaign` and then `LoadMissionByName` with that name (and the menus through `SelectMission`). The spec differs from the ABI row there; the spec's reading is the one the reference's flow gives.
- **K9, the results of `SelectMission`, `LoadMissionByName` and `SelectSchema`.** `kit:interfaces/mission.h` says the first two return 1 "when it exists" and the third 1 when the map has a schema. Where a load fails after the mission exists, the header does not say what they return. This spec's decision: `SelectMission` and `LoadMissionByName` return the load's own result (0 for a failed load, whether or not the mission exists), as the reference does. `AdvanceMission` (the engine's) returns 1 when the next mission exists whatever its load gives (Q9). No recording or gate holds any of these.
- **K10, `mapList` and ABI 7.1.** ABI 7.1 says a module "never writes" a raw pointer field of the block and names `Mission.mapList` among the two it reads. This spec has the module write `mapList`: the address `services.SimAlloc` gave for the buffer that holds the first usable map's name, which the engine frees by that address (section 4, "`RefreshMapList`"). The spec takes this option because the record's `mapList` and `mapCount` are the reference's. No gate reads `mapList` or `mapCount` (the trace hashes `multi`, not them). Which text moves, or whether the module is to leave `mapList` 0, is for the maintainer to decide.
- **K11, the current word of the file the engine keeps.** ABI 8.1 ("A file the engine keeps") says that at its next call a module reads the engine's words of the file as handles again "through any TDF import given the file's address", and names a write of 0 or a handle into the current word only for a file the caller parsed. This spec has the module write 0 into the current word of `list` before each select of mission record *n*, the engine's slots clear the current record before each select. The spec relies on this: the host turns the file's root and current words into handles at the first TDF import given its address in the call; a 0 written before that import stays 0 (no record current) and one written after it is the null handle; a select with no record current looks in the root. The module never reads those words in a later call. It does not call `services.TdfFile_Construct` on `list`: the zeroed record `services.SimAlloc` gives is an empty file (all three words 0), an all-zero `list` is an empty file. The kit does not say that a write before the first import survives, so this is the spec's reading of 8.1, for the maintainer to confirm. `TdfFile_LoadFile` that gives 0 "changes nothing" (ABI 9.3), so `list` is empty after a failed load only because `LoadCampaign`'s first step destroyed the file it held (or it was empty already).
- **K12, the handle count of a walk over `list`.** ABI 8.1 limits a call to 32 handles and says a walk over more than 31 missions (`CountMissions` and `MissionExists`: the root and one for each record) is for the engine's slots, "so no module makes it yet". The module's `LoadMissionByName` of type 1 makes a walk of its own in one call: the root of `list` (1), a handle for each mission record it selects (*n*), and the mission file's root and header (2) make *n* + 3, so a campaign of at most 29 missions fits; the largest campaign of the game has 25. The kit does not say how many handles `TdfFile_LoadFile` takes beyond the root, so the count is the spec's.
- **K13, kit text the entry has left behind.** `kit:docs/replay-format.md` still lists the seven setup slots among the slots that are `engine load`, which the manifest and ABI 18.9 no longer say. ABI 18.9's list of the mission module's imports names only four `TdfFile_*` calls, for the file passed to `players.RegisterConditions`, where the entry has `services.TdfRecord_GetFieldString` and `services.TdfFile_SelectRecordAt` too.

### Arguments outside the block

- **`MissionParams`** (`GetMissionParams`): the struct of `kit:interfaces/mission.h`, 124 bytes: eleven 32-bit fields
  (`surfaceMetal`, `minWindSpeed`, `maxWindSpeed`, `gravity` as int, `tidalStrength` as float, `lavaWorld`,
  `noSeaLevelTrigger`, `waterDoesDamage`, `waterDamage` as int, `killMul`, `timeMul` as float), then
  `startMetal[10]` and `startEnergy[10]` (floats). The caller owns it.
- **`MissionUnitInfo`** (`GetMissionUnit`): 36 bytes, the same layout as the record `MissionUnit` of `kit:layout.json`,
  but `name`, `ident` and `initialMission` are linear addresses (0 for none), not block offsets.
- **`MissionFeatureInfo`** (`GetMissionFeature`): 12 bytes: `name` (a linear address), `x`, `y` (int).
- **`Vec3`** (`GetStartPosition`, `SetMissionUnitPosition`): `kit:layout.json` record `Vec3`, three ints.
- **The options table** (`Game.options`) is a raw pointer field of the block and holds a linear address, 0 for null (`kit:docs/module-abi.md`, section 7.1, "A raw pointer field of the block is a linear address"; the field is not a `Ref`). It is the `SkirmishOptionsTable` of `kit:layout.json`, 556 bytes: 11 entries of 24 bytes (`SkirmishPlayer`: six 32-bit ints, the controller, the side, the ally group, the metal, the energy and the colour), then the mission option flags, the fixed locations flag, the map name, the gadget count, the current entry and the difficulty. The module reads the controller of the entry of player *p*, for *p* from 0 to 9, at 24 × *p*, and never writes the table. A null table in a skirmish has no defined result: it is outside the contract (K7). On the game's start-up path (`SetMissionType` 2, `RefreshMapList`, the load of the first map) the table exists: the settings load has already written into it. `Mission.mapList` is a raw pointer field too and holds a linear address (the same rule): the module writes the address `services.SimAlloc` gave, 0 for none (K10: ABI 7.1 says a module never writes it).
- **Texts** given to a slot (`LoadCampaign`, `LoadMissionByName`) are NUL-terminated strings in shared memory.
- **The parsed file of `SelectSchema`** is the caller's `TdfFile` (ABI 8.1, "A file the caller parsed"); section 4, "`SelectSchema`", says what the slot does with it. Its `schema` argument is a
  buffer the slot writes the chosen schema's record name to, or 0; the header's "by name when schema is given" means the weighing of section 4
  runs only when it is given, for types 2 and 3.
- **What the module builds for an import** lives on its stack or in its window, or is a buffer of `services.SimAlloc` that it frees before the
  slot returns: the `TdfFile` of `TdfFile_Construct` (`kit:layout.json` record `TdfFile`, 12 bytes: the root record's handle at 0, the current
  record's handle at 4, flags at 8, which the module never reads or writes itself), the path buffers (at most 255 bytes and a NUL), the `MeteorShowerParams` of
  `wind_meteors.LoadMeteorDefaults` (48 bytes: `weapon` 32 bytes, then `radius`, `density`, `duration`, `interval`), the
  events given to `Emit` (section 4, "The meteor shower") and the 280-byte find record of `files.FindFirst` (ABI 17, "The find record").
  The buffers a file is read into are of `SimAlloc`.

### Events

None. No slot of this module records a sim event (kinds are listed in `kit:docs/sim-events.md`; the terms this spec
uses for the game types, 0 none, 1 campaign, 2 skirmish and 3 multiplayer, are those of the Terms section of that page,
"`docs/sim-events.md`, Terms"). The module publishes three wind_meteors events with `services.Emit` in a load, which are not sim events:
section 2, "The manifest entry", `publishes`.

## 3. State

### Owned

- **`Game.net`**, a `Ref<Mission>`: the record, or null before `SetMissionType` (the module's) first makes one and
  after `FreeOtaEnumCacheAndMission` (the engine's). The engine makes a record before it calls any other slot of the module,
  and calls them only while there is one, so the module's slots but `SetMissionType` never see a null `Game.net`. "The record"
  below is the `Mission` it points at. The module writes `Game.net` as a block offset (the address `SimAlloc` gave less `g_blockBase`).
- **`Mission`** (`kit:layout.json`, 3780 bytes). Its fields, with what the slots of section 4 make of them:

| Field | Type | Meaning |
| --- | --- | --- |
| `type` | int | the game type: 0 none, 1 campaign, 2 skirmish, 3 multiplayer |
| `campaign` | char[256] | the campaign file's name as given, or empty |
| `names` | char[9][256] | the file names by slot (below), each empty for none |
| `exists` | int | the length in bytes of the file `names[1]` names, 0 for none or a missing file |
| `list` | `TdfFile` | the campaign file, a `TdfFile` of 12 bytes (the root record's word at 0, the current record's at 4, flags at 8: the engine's records between calls, handles only inside a call) that lies in the block at offset 2568 of the record. `LoadCampaign` loads it with `services.TdfFile_LoadFile`, and it is the engine's own file, which the host keeps after the call for the engine's campaign slots (ABI 8.1, "A file the engine keeps"); zero in a new record, and empty after `LoadCampaign` with an empty name or a file that doesn't load |
| `missionName` | char[256] | the mission's name |
| `text_b14` | char[256] | the map's name in the player's language |
| `briefing` | `Ref<char>` | the briefing's text, NUL-terminated, or null |
| `missionIndex` | int | the index of the campaign's current mission |
| `tntChecksum` | int | the terrain file's checksum, 0 while not computed |
| `headerChecksum` | int | the checksum the parser keeps for the map file's `GlobalHeader` record |
| `description`, `planet` | char[128] | the map's description and planet |
| `mapList`, `mapCount` | `char *`, int | the list of maps and its length (`mapList` is a raw pointer, not a `Ref`: the module writes the linear address of a `SimAlloc` buffer of the names, each NUL-terminated, one after the other, and a last empty name; 0 for none (K10: ABI 7.1)) |
| `multi` | int | the list of maps is for multiplayer |
| `surfaceMetal`, `minWindSpeed`, `maxWindSpeed`, `gravity` | int | the map's figures; −1 for "the terrain file's" |
| `tidalStrength` | float | the tidal strength; −1.0 for "the terrain file's" |
| `lavaWorld`, `noSeaLevelTrigger`, `waterDoesDamage`, `waterDamage` | int | the sea's behaviour |
| `killMul`, `timeMul` | float | the score multipliers |
| `startMetal`, `startEnergy` | float[10] | the start resources by player |
| `units`, `unitCount` | `Ref<MissionUnit>`, int | the mission's units |
| `rules`, `ruleCount` | `Ref<MissionRule>`, int | the start position rules |
| `features`, `featureCount` | `Ref<MissionFeature>`, int | the mission's features |
| `memory`, `numPlayers` | char[128] | the map's `memory` and `numplayers` texts |

The file name slots: 0 the campaign file, 1 the terrain file, 2 the briefing, 3 the narration, 4 the mission
hint, 5 the glamour picture, 6 the use-only unit list, 7 the AI profile, 8 the glamour sound. The comment of
`GetNameSlot` in `kit:interfaces/mission.h` names slots 0 to 2 only; `GetNameSlot` serves all nine.

- **`MissionRule`** (12 bytes): `type` (1 a start position, 0 anything else), `id` (the player the start position
  is for, from 0), `x`, `z` (short, in world units, as the map file gives them).
- **`MissionUnit`** (36 bytes): `name`, `ident`, `initialMission` (`Ref<char>`, each to a NUL-terminated string in
  the block, or null), `x`, `y`, `z` (16.16 fixed point), `angle`, `health` (short), `creationCountdown` (int),
  `buildPriority` (short), `player` (unsigned char), `flags` (unsigned char: bits 0 to 3 `initialGroup`, bit 4
  `missionCritical`, bit 5 `aiIgnore`, bit 6 `aiPriorityTarget`, bit 7 `immunity`).
- **`MissionFeature`** (136 bytes): `name` (char[128]), `x`, `y` (int, in map cells).
- **`Game`**, written by a load: `maxUnitsSetting` (unsigned short), `singleMapping`, `singleLineOfSight`,
  `singleLOSType`, `singleCommanderDeath`, `skip` (int), and `list_391ed` (`Ref<MissionConditions>`, the object
  players' conditions slots work on: the module writes the block offset of what `players.NewConditions` gives).

### Read

`Game.numPlayers` (unsigned short), `Game.difficulty` (int), `Game.table_2c28` (int[10]) and `Game.options` (a linear address of the options table, section 2, "Arguments outside the block"), by the schema's choice in a load; `Game.net` and `Game.list_391ed`, by every slot that changes the record.

### Between ticks

The module keeps nothing outside the record, the tables and texts it points at, and the `Game` fields above: every slot reads what the
last one left; a slot that needs the campaign file reads it through `list`. The trace hashes the record at tick 1
(`kit:docs/trace-format.md`, section 8.20, and the tables `MissionData` and `MissionStartRest` of
`kit:data/trace_schema.json`), so these must hold what section 4 says a load leaves:

- `type`, `multi`, `surfaceMetal`, `gravity`, `tidalStrength`, `lavaWorld`, `noSeaLevelTrigger`,
  `waterDoesDamage`, `waterDamage`, `killMul` and `timeMul`;
- `startMetal` and `startEnergy` of players 0 and 1, and those of players 2 to 9 when `type` is 1;
- `unitCount`, `ruleCount` and `featureCount` (each is 0 for the trace when its table is null), and every unit (its three texts and the 24 bytes
  from `x` to `flags`), rule (12 bytes) and feature (its name and `x`, `y`), with their strings.

The trace schema is the authority on the rest, which isn't hashed (`minWindSpeed` and `maxWindSpeed` among it: the
trace hashes their copies in `Game`). What other modules load from the texts (`names[1]`, `names[6]`, `names[7]`) is judged through
them. Of the engine's queries, `ComputeMapChecksum` sets `tntChecksum`.

## 4. Behaviour

Within one call, only the order of import calls is observable. The block writes are compared at the end of
the call, so the order they are listed in carries no meaning.

The seven setup slots are the module's own work: their subsections below state the arguments, the imports in the order of their calls, the
writes, and what the kit's recordings and scenarios show of each. A setup slot runs outside any tick (ABI 18.2), draws no random number, records
no sim event and makes no `LoadAlloc`. The subsections on the engine's slots (listed in section 2, "The engine's slots") state what the engine's
native code does, since the module's slots read and write the same record and the scenario traces judge them together.

Every query below reads the record `Game.net` points at; the engine calls them only while there is one. "The
address of a field" is the record's address (`g_blockBase` plus `Game.net`) plus the field's offset in
`kit:layout.json`. A `Ref` given out as an address is `g_blockBase` plus its value, and 0 when it is null.

### The queries

The module's are `GetGameType`, `GetNameSlot`, `GetMissionIndex`, `GetMissionName`, `HasMissionName`,
`CountStartPositions`, `CountMissionUnits` and `CountMissionFeatures`; the others of this table are the engine's
(section 2). A text result is given as the field's address (`linear`).

| Slot | Result |
| --- | --- |
| `GetGameType()` | `type` |
| `GetNameSlot(index)` | the address of `names[index]` when its first byte isn't 0, else 0. Callers pass 0 to 8 only; for another index the result is never judged, and 0 will do (the slot must not trap) |
| `GetCampaignName()` | the address of `campaign` when its first byte isn't 0, else 0 |
| `GetMissionIndex()` | `missionIndex` |
| `GetMissionName()` | the address of `missionName`, even when it is empty |
| `HasMissionName()` | 1 when the first byte of `missionName` isn't 0, else 0 |
| `GetTranslatedName()` | the address of `text_b14` |
| `GetDescription()`, `GetPlanet()`, `GetMemory()`, `GetNumPlayers()` | the address of `description`, `planet`, `memory`, `numPlayers` |
| `GetBriefing()` | `briefing` as an address (0 when null) |
| `GetTerrainLength()` | `exists` |
| `GetTerrainSizeTier()` | from `exists`, compared as signed: below 4089446 (0x3e6666) 16; below 0x600000 24; below 0x800000 32; below 0xa00000 48; below 0xc00000 64; otherwise 128 |
| `CountStartPositions()` | how many of the `ruleCount` rules have `type` 1 |
| `CountMissionUnits()` | `unitCount` |
| `CountMissionFeatures()` | `featureCount` |

### `GetStartPosition(out, id)`

The rule is the first of the `ruleCount` rules, in table order, whose `type` is 1 and whose `id` equals `id`.

| Outcome | `out` | Result |
| --- | --- | --- |
| A rule is found | `out.x` = the rule's `x`, sign-extended, × 65536; `out.y` = 0; `out.z` = the rule's `z`, sign-extended, × 65536 | 1 |
| None | unchanged | 0 |

### `GetMissionParams(out)`

`out` becomes the record's figures, field for field: `surfaceMetal`, `minWindSpeed`, `maxWindSpeed`, `gravity`,
`tidalStrength`, `lavaWorld`, `noSeaLevelTrigger`, `waterDoesDamage`, `waterDamage`, `killMul`, `timeMul`, and the
ten `startMetal` and ten `startEnergy` values. Floats are copied as their 32 bits.

### `GetMissionUnit(index, out)`

| Outcome | `out` | Result |
| --- | --- | --- |
| `index` is below 0 or not below `unitCount` | unchanged | 0 |
| Otherwise, with *u* the unit `units[index]` | `name`, `ident`, `initialMission` = *u*'s as addresses (0 for null); `x`, `y`, `z`, `angle`, `health`, `creationCountdown`, `buildPriority`, `player`, `flags` = *u*'s | 1 |

### `GetMissionFeature(index, out)`

| Outcome | `out` | Result |
| --- | --- | --- |
| `index` is below 0 or not below `featureCount` | unchanged | 0 |
| Otherwise, with *f* the feature `features[index]` | `name` = the address of *f*'s `name` (never 0, possibly empty); `x`, `y` = *f*'s | 1 |

### `SetMissionUnitPosition(index, pos)`

A setup slot, called after the steps of the load, once for each mission unit whose type the load finds, before the unit is made, with the position the
load snapped to the unit's footprint (ABI 18.9; units' load calls it, `kit:interfaces/mission.h`). `pos` is the address of a `Vec3` in shared
memory (a null `pos` is outside the contract, K7). When 0 ≤ `index` < `unitCount`, the unit `units[index]` gets `x`, `y`, `z` = `pos.x`, `pos.y`,
`pos.z`. Otherwise nothing changes. No import, no other write, no result. A unit whose type the load did not find keeps the position it was read
with, since the slot is not called for it.

What the recordings and scenarios show: no recording holds a call (K1). The units' own load reads the position back with `GetMissionUnit`, and tick 1
hashes the 24 bytes of each unit from `x`, which the slot wrote: the campaign scenarios (`kit:docs/module-abi.md`, section 18.9) judge it.

### `SetMissionType(type)`

A setup slot: called before a mission is loaded, from the scenario setup of test mode (with the scenario's game type, the way every scenario judged at tick 1 reaches it, `kit:docs/scenario-format.md`), the game's start-up settings load (with 2, then `RefreshMapList`, then the read of `GetMissionName`, then 0), the skirmish menu, the multiplayer menus and the campaign menus. `type` is 0 none, 1 campaign, 2 skirmish or 3 multiplayer; another value makes a record of that type,
which a load treats as "other" (section 4, "Loading the mission").

- When `Game.net` isn't null and the record's `type` equals `type`: nothing changes, and no import is called.
- The start-up sequence is therefore: the call with 2 makes a fresh record of type 2 (a record of another type is freed); `RefreshMapList` loads the first map into it, so `missionName` holds that map's name; the caller copies that name into its own settings; the call with 0 frees the record and makes a fresh, empty one of type 0, in which `missionName` is empty. The name does not stay in the record: it stays in the caller's copy, as in the reference.
- Otherwise the record, if there is one, is freed ("Freeing the record", below), and `Game.net` becomes a new record: `services.SimAlloc(3780)`
  (zeroed), stored as the address less `g_blockBase`, with `type` = `type`. Every text of the new record is empty, every count 0, every `Ref` null, `mapList` 0, `list` all zero
  and `exists` 0. The new record holds no campaign (as `LoadCampaign` with an empty name leaves it), and `missionIndex` and the checksums are 0.

**Freeing the record**, in this order: when `Game.list_391ed` isn't null, `players.DeleteConditions` is called with the object's address (it
frees each condition and then the object, `specs/players.md`) and `Game.list_391ed` becomes null. Then `services.SimFree` is called with `units`, `rules`, `features` and `briefing`
(each when not null), then with `mapList` when it isn't 0, then, when `campaign` isn't empty, `services.TdfFile_Destruct` with the address of `list` (the record's linear address plus 2568), which frees the campaign file's records, and last `services.SimFree` with the record's address. The engine's own slot `FreeOtaEnumCacheAndMission` frees the record the same way.

What the recordings and scenarios show: no recording holds a call (K1). Both recordings of mission read `type` as 0 and then 2 at tick 0
(section 7, "The game type"), and every scenario's tick 1 hashes `type` and the counts of the record this slot made and the later loads filled.

### `FreeOtaEnumCacheAndMission()` (engine)

The front end's map cache is released (section 2, "What the engine's slots need", item 4), the record is freed as `SetMissionType` frees it ("Freeing the record"), and `Game.net` becomes
null.

### File names

"Slot *i* is named from (*dir*, *name*, *ext*)" means:

- When *name* is empty, `names[i]` becomes empty.
- Otherwise the path is *dir*, a backslash, *name*, with everything from the last `.` of that text on removed, then `.` and *ext*, and `names[i]`
  becomes the path. The module builds the path in *dir* alone (K2).
- Whenever `names[1]` changes, `exists` becomes `files.LengthByName` of it, or 0 when it is empty. (No other name is looked at: no file of
  slots 0, 2 to 8 is opened by the module but the briefing's; the campaign file is read by the host through `services.TdfFile_LoadFile`.)

An empty *dir* gives a path that starts with the backslash. Paths are at most 255 characters; a longer one is undefined.

### Reading a file

The module reads a map's or mission's own file as TDF text itself, and copies the briefing; it loads the campaign file with `services.TdfFile_LoadFile` ("`LoadCampaign`"), and the host reads that file. Each reading is done in the call that needs it, and
all it allocates besides the briefing's copy is freed with `services.SimFree` before the call returns, on every path (ABI 18.3).

- **The calls.** `files.LengthByName(path)` gives the size *n*; 0 (a missing file, and an empty one) means the file doesn't load. Then `services.SimAlloc(n + 1)` and
  `files.ReadAt(path, buffer, 0, n)`, which gives the buffer, or 0 (which doesn't load either). The one extra byte is the 0 that ends the text.
- **The reading.** The module reads the bytes as TDF text, exactly as `kit:docs/files-gate.md`, "The TDF reading", and `specs/files.md` state it: the text ends at the first 0 byte; comments
  are removed; a record is `[name]{` to `}` with records and `key=value;` fields inside it, trimmed of blanks, and the top level (the root) holds records; the fields of a record
  are kept sorted ignoring case, and a repeated key and the lookup of a key follow `kit:docs/files-gate.md`, "The TDF reading" (a key of the same case replaces the stored value; keys that differ in case are kept, and the lookup returns the first kept). A file that can't be parsed ends the game: the module calls `services.FatalError` with a
  text of its own (no gate compares it, K7).
- **A record** of a record, or of the file: the first of its sub-records, in the order of the file, whose name equals the given name ignoring case (section 5, "Case"). "Sub-record *k*" is the *k*th, from 0.
- **A key** of a record: the looked-up value. A *text key* read into *n* bytes (section 5) is *present* when the record has a field of that name, even with an empty value; when it is absent the text is the
  default, or empty. An *int key* is C's `atoi` of the value, and the default when absent; a *double key* is the `atof` of the value (both as `kit:docs/files-gate.md` gives them), and the default when absent.
- **A localised key** is the key itself (K2).
- **The briefing's copy** is the one thing kept: `files.LengthByName` of `names[2]`, and when it is above 0, `services.SimAlloc(size + 1)` and `files.ReadAt(names[2], buffer, 0, size)`, with a 0 after the bytes; `briefing` is that buffer.

### `LoadCampaign(file)`

A setup slot: called from the scenario setup of test mode (with the scenario's campaign, the way the campaign scenarios judged at tick 1 reach it, `kit:docs/scenario-format.md`), the menus and the saved game, with the campaign's name, or an empty text to empty the campaign. `file` is a NUL-terminated text of at most 255
characters. The slot has no result.

1. The name `file` holds is read before the record's own text is emptied (the caller may pass the record's own `campaign` text). When the record's `campaign` isn't empty (it is non-empty exactly when `list` holds a file), `services.TdfFile_Destruct` is called with the address of `list` (the record's linear address plus 2568), which frees the records of the campaign file and leaves it empty; with an empty `campaign` no import is called. Then `campaign` becomes a copy of the name, and all nine `names` become empty (so `exists` becomes 0).
2. When `file` is empty, the slot ends.
3. Otherwise slot 0 is named from (`camps`, `campaign`, `TDF`), and `services.TdfFile_LoadFile` is called with the address of `list` and `names[0]`: the host reads and parses the file, and the module reads nothing of it itself.
   - When it gives 0 (no such file, or an empty one): no message (K3), and the record ends as `LoadCampaign` with an empty name leaves it: `campaign` and all nine `names` empty, `exists` 0, `list` empty, and `missionIndex` and
     `tntChecksum` as they were (the reference's result).
   - When it gives 1: `tntChecksum` and `missionIndex` become 0, and the mission is loaded ("Loading the mission") from `list`, whose result is ignored. The file stays loaded in `list` when the slot returns: the host keeps its records for the engine's campaign slots (ABI 8.1, "A file the engine keeps"), and the module never destroys it but in this slot's first step and in the freeing of the record. The 12 bytes of `list` are the engine's own file, so the module reads or writes them only through the `TdfFile_*` imports and the one write the next section names.

A record of a type other than 1 is given a non-empty campaign by no caller (K7).

What the recordings and scenarios show: no recording holds a call (K1). `kit:tests/replay/mission/long/mission-build-unit.txt` reads, at tick 0, the record the load of
the campaign `Battle Tactics - Arm Short` left: `names[0]` is `camps\Battle Tactics - Arm Short.TDF` (the recording writes the backslash doubled), `names[1]` `Maps\Ice Base Baryn.TNT`,
`names[2]` `camps\briefs\R03Brief.TXT`, `names[6]` `camps\useonly\Ice Base Baryn.TDF` and `names[7]` `ai\DEFAULT.txt`, and the other slots are empty, with the figures and tables of section 7.
The campaign scenarios (`mission-build-unit` and the other `mission-*` of the tier) judge the slot at tick 1 (ABI 18.9).

### Campaign records

"Mission record *n*" is the top-level record named `MISSION`*n* (*n* in decimal, from 0) of the campaign file in `list`. "The campaign's count" is 0 when `campaign` is empty, and
otherwise the number of mission records 0, 1, 2, ... that exist before the first missing one. The engine's slots below read `list` as the reference's own do; the module's slots read it with the same steps. **To read mission record *n*** the module writes 0 into the current-record word of `list` (offset 4 of the file, so that no record is current and the select looks in the root) and calls `services.TdfFile_SelectRecord` with `list` and the text `MISSION`*n*; it gives 1 when the record exists, and the current-record word then holds a handle of it, which `services.TdfRecord_GetFieldString` takes as its record. The word is a handle only within the call (ABI 8.1). ABI 8.1 names a write of 0 into the current word only for a file the caller parsed; for the file the engine keeps, the write is this spec's reading of it (K11), since the module has no import that clears the current record. At the first select of a call the word holds the engine's record: it is overwritten, never read. A slot of the module that reads a mission record this way leaves in `list` the current record its last select left, as the engine's slots do, and the engine's slots reset it before each use, so nothing depends on it.

| Slot | Result | Writes |
| --- | --- | --- |
| `CountMissions()` (engine) | the campaign's count | none |
| `MissionExists(index)` (engine) | 1 when the campaign's count is above `index` (signed), else 0 | none |
| `AdvanceMission()` (engine) | 1 when the campaign's count is above `missionIndex` + 1, else 0 | when the result is 1: `tntChecksum` = 0, `missionIndex` grows by 1, and the mission is loaded (its result is ignored) |

### `SelectMission(index)`

A setup slot: called from the campaign menus and the end of a mission, for a record of type 1 that holds a campaign. `tntChecksum` becomes 0, `missionIndex` becomes `index`, and the mission is loaded ("Loading the mission") from `list`; the campaign file is not read again. The result is the load's: 0 when mission record `index` is missing, and also
when its files don't load (the header's "returns 1 when it exists" means a load that succeeds), else 1. A record with no campaign (`names[0]` empty), or of another type, is outside the contract (K7): the module calls no import then, and nothing more is defined.

What the recordings and scenarios show: no recording holds a call (K1). ABI 18.9 gives the scenario `frontend-endmission` for it: the next mission's briefing, which the menus start,
and the mission load it shares with `LoadCampaign`.

### `GetCampaignMissionName(index, out, size)` (engine)

| Outcome | `out` | Result |
| --- | --- | --- |
| `size` is below 1, or `campaign` is empty | unchanged | 0 |
| Mission record `index` is missing | unchanged | 0 |
| It has the localised key `missionname` | the key's text, cut to `size` − 1 bytes, padded with zero bytes up to `out[size − 1]`, which is 0: all `size` bytes are written | 1 |
| It hasn't | the first `size` − 1 bytes of `Error -- Unnamed Mission`, padded with zero bytes to `size` − 1, then a 0 at `out[size − 1]`: all `size` bytes are written | 1 |

**A localised key** *k* is read as the key made of the translation table's language prefix followed by *k*, and,
when the record hasn't that key, as *k* itself (section 2, "What the engine's slots need", item 2). The default text is empty. The module reads the key *k* itself (K2); the module's slots use this
rule for the mission names of `LoadMissionByName` and `missionName`.

### `LoadMissionByName(name)`

A setup slot: called by the scenario setup of test mode (with the scenario's map or mission name, the way every scenario judged at tick 1 reaches it, `kit:docs/scenario-format.md`), the menus, the lobby and the saved game with a map's name (types 2 and 3) or a mission's name in the campaign (type 1). `name` is a NUL-terminated text
of at most 255 characters (K7). `tntChecksum` becomes 0 in every outcome. As for `SelectMission`, the header's "returns 1 when it exists" means a load
that succeeds: the result is the load's, 0 also when the map exists but its files don't load.

| `type` | Effect | Result |
| --- | --- | --- |
| 1 | `list` is read ("Campaign records"); when `campaign` is empty, no import is called, no mission has a name and nothing else changes. The campaign's mission names are the localised `missionname` of mission records 0 to count − 1, each read into 256 bytes with the fallback text of `GetCampaignMissionName`'s last outcome. For the first index *i* whose name equals `name`, ignoring case: `missionIndex` = *i*, and the mission is loaded, from `list`. No such index: nothing else changes | the load's result, or 0 |
| 2, 3 | The mission is loaded with `name` as the map. Then `text_b14` becomes `name` (Q7) | the load's result |
| other | nothing else | 0 |

**`text_b14`**, for types 2 and 3, whatever the load gave (Q7): the whole of `name` with its NUL (K2).

What the recordings and scenarios show: no recording holds a call (K1). ABI 18.9 gives tick 1 of every scenario that is not a campaign's. `kit:tests/replay/mission/console-ilose.txt` reads `missionName` as `The Pass` later in the recording, once the scenario's own map is loaded by name, with `names[1]` `Maps\The Pass.TNT`,
`names[6]` `camps\useonly\The Pass.TDF` and `names[7]` `ai\default.txt` (section 7).

### `RefreshMapList(multiplayer)`

A setup slot: called by the game's start-up settings load, the skirmish menu and the multiplayer menus, with 0 for the map choice and 1 for the lobby of a multiplayer game. The slot has no result.

1. When `multi` isn't 0, `multiplayer` is 0 and `mapList` isn't 0: `services.SimFree(mapList)`, and `mapList` becomes 0.
2. When `mapList` is 0 (then): the module builds the list of maps ("The list of maps", below), `mapList` becomes the linear address of a `services.SimAlloc` buffer that holds it, and
   `mapCount` the number of maps in it (1, or 0 when no map is usable).
3. Then the record ends as `LoadMissionByName` with the list's first name leaves it (Q6); that result is ignored. A list with no map is the empty text, and its first name is empty.
4. `multi` becomes `multiplayer`.

**The list of maps.** The module calls `files.FindFirst` with the path `Maps\*.ota`, a 280-byte find record of its own, the state −1 and the recursive flag 1 (the disk, then every
archive in search order, ABI 17, "What a search reads"), and `files.FindNext` with the handle and the record for the entries after the first: it gives 0 with the next entry in the record, or −1 when there is none, and the module calls it no more after −1 (when `FindFirst` gives −1 there is no entry and no search to close). It ends the search with `files.FindClose(handle)`, after the first usable map or after the last entry. For each
entry in that order, but the entries named `.` and `..`, with *f* the entry's name (the NUL-ended text at offset 20 of the record, whatever the entry's attributes):

- The path is *Maps*, a backslash, *f*, with everything from the last `.` on removed, then `.OTA` (as "File names"). The file at that path is read ("Reading a file") as the map file; when it doesn't load,
  the entry is passed over.
- The module chooses a schema as `SelectSchema` does for type 3 with no `schema` buffer (below, "The schema"): the entry is listed when the result is 1, and passed over when 0. A file with no
  top-level `GlobalHeader` ends the game, as in "The schema".
- The entry's list name is *f* with everything from the last `.` on removed. The list is that name with its NUL and one more 0 byte, the count is 1, and the search ends there, whatever `multiplayer` is: no recording or trace reads `mapList` or `mapCount`, so the names after the first usable one are not listed (K4).

The module makes no other use of the translation of a name (K2), and the buffers the module read are freed before the slot returns.

What the recordings and scenarios show: no recording holds a call (K1). `console-ilose` reads `missionName` `Canal Crossing` at tick 0, before the scenario's own map is loaded by name, and the recording does not say which slot loaded it. The first map of the host's listing is `Canal Crossing`, the map both recordings read first (K4). ABI 18.9 gives tick 1 of every scenario for the slot, through the map
the setup takes from the list.

### Loading the mission

The load is the work of `LoadMissionByName` (types 2 and 3), `LoadCampaign` and `SelectMission` (type 1; from `list`). It takes the map's name for types 2 and 3 and nothing for type 1, and gives 1 when it succeeds
and 0 when it doesn't. Every load starts with these writes and calls, whatever follows:

- `players.DeleteConditions` with the address of the object `Game.list_391ed` holds (0 when it is null), then `players.NewConditions()`, whose result less `g_blockBase` becomes
  `Game.list_391ed`.
- `surfaceMetal`, `minWindSpeed`, `maxWindSpeed`, `gravity` = −1; `tidalStrength` = −1.0; `lavaWorld`,
  `noSeaLevelTrigger` = 0; `planet` and `description` become empty; the units, rules, features and briefing are
  released (`services.SimFree` of each that isn't null), with `unitCount`, `ruleCount`, `featureCount` = 0 and the three `Ref`s and `briefing` null.

A load that gives 0 ends there, with what it wrote so far (Q8), and shows no message (K3). "The map file" is a file the load reads in the call, in the module's memory ("Reading a file"). The load also makes the mission file as a `TdfFile`
for players' conditions (K5): as soon as the path of the map file is known (type 1: once the key `missionfile` is read; types 2 and 3: at once) it calls `services.TdfFile_Construct` on a 12-byte `TdfFile` of the module's own memory, then
`services.TdfFile_LoadFile` with that `TdfFile` and the path, whose result says whether the map file loads. Only a file that loads is read with `files.LengthByName` and `files.ReadAt`. The load ends, on every path after the construct,
with `services.TdfFile_Destruct` on the `TdfFile`. A load that ends before the map file's path is known calls none of `TdfFile_Construct`, `TdfFile_LoadFile` and `TdfFile_Destruct` on that `TdfFile`; for type 1 the select of mission record `missionIndex` in `list` and the reads of its keys come first, and they are calls of `services.TdfFile_SelectRecord` and `services.TdfRecord_GetFieldString`.

**Finding the map file**, by type. The path is built as "File names" says (`Maps`, the text, `OTA`); "the map file loads" when `TdfFile_LoadFile` gives non-zero for it (a file that is missing or empty gives 0):

| `type` | Outcome | Writes, then | Result |
| --- | --- | --- | --- |
| 1 | mission record `missionIndex` is missing (of `list`) | nothing | 0 |
| 1 | it has no `missionfile` key (read into 256 bytes, not localised) | `missionName` = its localised `missionname` (empty when it has none) | 0 |
| 1 | the file `Maps\<missionfile>.OTA` doesn't load | `missionName` as above | 0 |
| 1 | it loads but has no top-level `GlobalHeader` record | `missionName` as above | 0 |
| 1 | it loads with a `GlobalHeader` | `missionName` as above; `Game.maxUnitsSetting` = the header's `maxunits` (default 200), its low 16 bits; slot 1 is named from (`Maps`, the key's text, `TNT`) | continue |
| 2, 3 | `Maps\<name>.OTA` loads | `exists` = 0, then `missionName` = `name`; slot 1 is named from (`Maps`, `name`, `TNT`) | continue |
| 2, 3 | it doesn't (the module has no translation to try instead, K2) | `exists` = 0; `missionName` = `name` | 0 |
| 0, other | | | 0 |

The texts are read into 256 bytes. In type 1 the keys of mission record `missionIndex` are read with `services.TdfRecord_GetFieldString` ("Campaign records"): `missionname` with a null default (the destination is zeroed first, so a missing key gives the empty text) and `missionfile` with an empty default, whose result 1 means the key is present.

**The header.** When the map file has no top-level `GlobalHeader` record: result 0 and no message (K3). Otherwise, from that record ("the header"):

| Writes | From the header |
| --- | --- |
| `headerChecksum` | the checksum of the record's text: with *L* the number of bytes between the `{` of the record and its `}` in the file after its comments are removed (replaced by blanks, so the length is the file's), K of the first *L* − 2 of them (section 5), or 0 when *L* is below 3. The sub-records of the header are part of that text |
| slot 2, then `briefing` | localised `brief` → slot 2 from (`camps\briefs`, text, `TXT`); then `briefing` becomes a copy of that file's bytes with a 0 after them ("Reading a file"), or null when the slot is empty or the file's length is 0 |
| slot 3 | localised `narration` → (`camps\briefs`, text, `WAV`) |
| slot 4 | localised `missionhint` → (`camps\hints`, text, `TXT`) |
| slot 5 | `glamour` → (empty, text, `PCX`) |
| slot 8 | `glamoursound` → (`camps\briefs`, text, `WAV`) |
| slot 6 | `UseOnlyUnits` → (`camps\useonly`, text, `TDF`) |
| `Game.singleMapping`, `Game.singleLineOfSight` | `mapping`, `lineofsight` (int, default 0) |
| `Game.singleLOSType`, `Game.singleCommanderDeath` | 1 and 0 |
| `memory`, `numPlayers`, `planet` | `memory`, `numplayers`, `Planet`, each read into 128 bytes, default empty |
| `Game.skip` | `nomovie` (int, default 0) |
| `description` | `missiondescription` read into 128 bytes, default `No description available` (Q1) |
| `minWindSpeed`, `maxWindSpeed`, `gravity`, `lavaWorld`, `noSeaLevelTrigger`, `waterDoesDamage`, `waterDamage` | `minwindspeed`, `maxwindspeed`, `gravity`, `lavaworld`, `nosealeveltrigger`, `waterdoesdamage`, `waterdamage` (int, default 0) |
| `tidalStrength`, `killMul`, `timeMul` | `tidalstrength`, `killmul`, `timemul` (double, default 0.0, rounded to float) |

A text key of the table that isn't "localised" is read with an empty default into 256 bytes, unless the table says otherwise. A slot whose text is empty becomes empty ("File names"), and no file but the briefing's is read.

**The conditions.** After the header's `waterdamage` and before `killmul` and `timemul`, the module calls `services.TdfFile_SelectRecord`
on the `TdfFile` with `GlobalHeader` (it gives non-zero: the file has the record), and then `players.RegisterConditions` with the conditions object `NewConditions` gave and the address of the `TdfFile`, whose current record is the header
(ABI 18.3, "The one file read through the TDF services").

**The schema** is the one `SelectSchema` would choose for the record's `type`, the map file and a name buffer ("The schema", below), and "the schema's name" is the name that choice gives. When there is none: result 0 and no message (K3). Otherwise, from the schema record the choice leaves ("the schema"):

| Writes | From the schema |
| --- | --- |
| `startMetal[0]`, `startEnergy[0]` | `HumanMetal`, `HumanEnergy` (int, default 0), converted to float |
| `startMetal[1]`, `startEnergy[1]` | `ComputerMetal`, `ComputerEnergy`, the same way |
| `surfaceMetal` | `SurfaceMetal` (int, default 0) |
| slot 7 | `aiprofile` → (`ai`, text, `txt`); when that leaves slot 7 empty, (`ai`, `default`, `txt`) |

`startMetal` and `startEnergy` 2 to 9 aren't written (Q4).

**The meteor shower.** A `MeteorShowerParams` (`kit:interfaces/wind_meteors.h`) of the load's own, 48 bytes that start as 0: `weapon` = the
schema's `MeteorWeapon` read into 32 bytes, default empty.

| `weapon` | Then |
| --- | --- |
| not empty | `radius` = `MeteorRadius` (int, default 0); `density`, `duration`, `interval` = `MeteorDensity`, `MeteorDuration`, `MeteorInterval` (double, default 0.0, rounded to float). When `radius` is 0 or any of the three is 0.0: `wind_meteors.LoadMeteorDefaults(params)`. Then `services.Emit` of the 4 bytes of kind 64 (WIND_METEORS_ENABLE) |
| empty | `services.Emit` of the 4 bytes of kind 65 (WIND_METEORS_DISABLE), then `wind_meteors.LoadMeteorDefaults(params)` (Q2) |

Then `services.Emit` of 52 bytes: a 4-byte kind 66 (WIND_METEORS_PARAMS) and the 48 bytes of the params (the event is built zeroed). Each `Emit` is delivered at once, to wind_meteors, as the engine's publish of the same bytes (ABI 18.3, "Publishes"):
the module has no outbox of its own in a setup slot, and the order of the three calls is the order of delivery.

**The tables** come from the record named by the schema's name under the top-level `globalheader` record (the
names are matched ignoring case, as "Reading a file" says). When either is missing, the tables stay empty and the load still
gives 1. Otherwise, with *S* that record, each table is a `services.SimAlloc` of its size, taken even when its count is 0 (a table is then a non-null `Ref` with a count of 0), and is released by the next load:

- **Units**: the sub-records of *S*'s sub-record `units`, in order (none when it is missing). `unitCount` is their
  number, and `units` a table of that many `MissionUnit`s in the block, each sub-record giving:
  - `name`, `ident`, `initialMission`: the keys `Unitname`, `Ident`, `InitialMission`, each read with an empty
    default into at most 1024 bytes. When the key exists (even with an empty text), the field points at a copy of
    its text, NUL-terminated, in the block (in the table's own allocation, after the units); when it doesn't, the field is null. The copies stay valid until the
    next load.
  - `x`, `y`, `z` = `XPos`, `YPos`, `ZPos` (int, default 0) × 65536, wrapping at 32 bits.
  - `angle` = (`Angle` (default 0) × 65536, wrapping) / 360, truncated toward zero, its low 16 bits.
  - `player` = the low 8 bits of `Player` (default 0); when that is 0, 1.
  - `health` = `HealthPercentage` (default 100), `buildPriority` = `BuildPriority` (default 0), low 16 bits.
  - `creationCountdown` = `CreationCountdown` (default 0).
  - `flags`: bit 4 the low bit of `MissionCriticalUnit`, bit 5 of `AiIgnore`, bit 6 of `AiPriorityTarget`, bit 7
    of `Immunity`, bits 0 to 3 the low 4 bits of `InitialGroup` (each default 0).
- **Rules**: the sub-records of *S*'s `specials`, in order. `ruleCount` is their number, and `rules` a table of
  that many `MissionRule`s, zeroed. A sub-record whose `specialwhat` (read into 256 bytes) starts with `StartPos`,
  ignoring case, gives `type` 1, `x` = `XPos`, `z` = `ZPos` (int, default 0, their low 16 bits) and `id` (Q3):
  when the character after `StartPos` is a decimal digit, the decimal number that starts there; otherwise the
  count of such unnumbered start positions so far, this one included (1 for the first). Then, when that value is
  above 0, `id` is that value − 1. Any other sub-record leaves its rule zeroed.
- **Features**: the sub-records of *S*'s `features`, in order. `featureCount` is their number, and `features` a
  table of that many `MissionFeature`s, each giving `name` = `Featurename` (read into 128 bytes; empty when the
  key is missing), `x` = `XPos`, `y` = `ZPos` (int, default −1). When `x` or `y` is negative, `name` becomes
  empty (its first byte 0).

The load then gives 1, after the module has freed what it read and called `TdfFile_Destruct`.

What the recordings and scenarios show of a load, which no recording holds as a call (K1): the first reads of the two recordings of mission confirm the figures, the file names, the start positions, the units
and the features it leaves (section 7). The scenario traces judge the hashed fields of section 3 at tick 1.

### `SelectSchema(type, parser, schema)`

A setup slot. The module's own load runs the choice below on its reading of the map file, whenever it loads a map ("Loading the mission") and when it builds the list of maps (`RefreshMapList`); the exported slot, called with a `TdfFile` the caller parsed (the engine's list of maps calls it so, for each map file it lists), makes the same choice on that file with the reads of "On a file the caller parsed", below, and the two give the same result for the same file.

The *names* to look for, in order:

| `type` | Names |
| --- | --- |
| 1, with `Game.difficulty` 0 | `Easy`, `Medium`, `Hard` |
| 1, with `Game.difficulty` 1 | `Medium`, `Easy`, `Hard` |
| 1, with `Game.difficulty` 2 | `Hard`, `Medium`, `Easy` |
| 1, another difficulty; 0; another type | none: the result is 0, and nothing is read |
| 2, 3 | `Network 1`, `Network 2`, `Network 3`, `Network 4` |

*P*, the players of the match: `Game.numPlayers`, then for type 3 one more than the highest *i* (0 to 9) whose
`Game.table_2c28[i]` is neither −1 nor 0, and for type 2 one more than the highest *i* whose skirmish options'
player *i* has a controller that isn't 0 (section 2, "Arguments outside the block", the options table). With no such *i*, *P* stays `Game.numPlayers`.

**Schema *n*** is the record named `Schema <n>` (*n* in decimal, from 0) under the top-level `GlobalHeader`. When `GlobalHeader` is missing,
`services.FatalError` is called with a text of the module's own (K7). For each name in order, the schemas 0, 1, 2, ... are taken until the first missing one, with no upper limit on their count. A
schema matches the name when its `type` key (read into 32 bytes) exists and equals the name, ignoring case.

| Case | Outcome |
| --- | --- |
| `type` is 1, or `schema` is 0 | the first matching schema (names in order, schemas in order) is the chosen one, its record name (`Schema <n>`) is copied into `schema` when `schema` isn't 0, and the result is 1. With none, the result is 0 |
| `type` is 2 or 3 and `schema` isn't 0 | every matching schema of every name is weighed in that order, with *best* none and *top* 0 at the start. A schema's count *c* is the number of sub-records of its `specials` sub-record whose `specialwhat` (read into 16 bytes) is present and starts with `StartPos`, ignoring case (0 when it has none). A schema with *c* ≠ 0 and (*c* = *P*, or *P* = 0, or (*c* > *top* and *top* ≠ *P*)) becomes *best*, *top* = *c*, and its record name is copied into `schema`. At the end, *best* is the chosen one when there is one; the result is 1 when there is one, else 0 |

**On a file the caller parsed** (ABI 8.1, "A file the caller parsed"), `parser` is the address of the caller's `TdfFile`. The module reads it with `services.TdfFile_SelectRecord`, `services.TdfFile_SelectRecordAt` and `services.TdfRecord_GetFieldString`, and it moves the file's current record by writing 0 or a handle of a record of that file into the current-record word (offset 4):

- A step of the choice is one pair of a name and a number *n* (from 0). It starts with 0 written into the current-record word, then `services.TdfFile_SelectRecord` of `GlobalHeader` (a missing record calls `services.FatalError`, as above), then of `Schema <n>` inside it: when that gives 0 the walk of this name ends and the next name starts. Then the key `type` is read; when it doesn't match, *n* grows by 1 and the next step starts. For a first-match choice the call ends there with 1. For the weighing, `specials` is selected and its sub-records read as below before *n* grows. The `schema` buffer is one the caller sizes to at least 16 bytes: the text written is `Schema ` and *n* in decimal, with its 0, and nothing is written to it when the result is 0. A null `parser` is outside the contract (K7).
- The key `type` is read from the schema record with `services.TdfRecord_GetFieldString` (the handle in the current-record word, 32 bytes, an empty default); the schema doesn't match when the key is absent (the call gives 0).
- For the weighing, `specials` is selected inside the schema, and each sub-record *i* of it, from 0, is selected with `services.TdfFile_SelectRecordAt` (it gives 0 past the last, which ends the count), its `specialwhat` is read into 16 bytes with an empty default (present when the call gives 1), and the handle of `specials` is written back into the current-record word before the next index. The handle of the schema record is kept for the choice.
- The result and the writes are the table's. When a schema is chosen by the weighing, the schema record is made the current record (its handle is written into the current-record word); when the first match is returned, the record selected for it is the current one; when there is no schema, no record is current. With `type` 0 or another type nothing is read and the file is left as it was.

What the recordings and scenarios show: no recording holds a call (K1). ABI 18.9 gives tick 1 of every scenario, through the schema's settings in the record (the figures of section 7 come from the chosen schema: `console-ilose`'s `startMetal` and `startEnergy` of players 0 and 1 are 1000.0).

### `ComputeMapChecksum()` (engine)

The header's "read once per file and cached": while `tntChecksum` holds a checksum, the slot reads no file, and a
file read again gives the value it gave before. A checksum that comes out 0 is computed again on the next call, with
the same result.

| Outcome | Result | Writes |
| --- | --- | --- |
| `tntChecksum` isn't 0 | `headerChecksum` XOR `tntChecksum` | none |
| the file `names[1]` names doesn't open | 0 | none |
| its first 64 bytes (the header) don't start with the 32-bit value 0x2000 | 0 | none |
| otherwise | `headerChecksum` XOR `tntChecksum` | `tntChecksum` = K(header) XOR K(plot) XOR K(features) |

With the header's 32-bit fields *w* at byte 4, *h* at byte 8, *p* at byte 16, *n* at byte 28 and *o* at byte 32:
the plot is the *w* × *h* × 4 bytes at offset *p* of the file, and the features the *n* × 132 bytes at offset *o*
(none when that size isn't above 0). K is section 5's checksum. The header is the file's first 64 bytes. A file
shorter than its header says, a *w* × *h* × 4 outside 0 to 2^31 − 1, or an *n* × 132 above 2^31 − 1, is undefined.
`names[1]` is never empty when the engine calls this slot.

## 5. Exactness

- **Integers.** Fields are 32-bit two's complement unless the record says otherwise. Products by 65536 wrap at 32
  bits. A field narrower than 32 bits keeps the low bits of the value stored; read back, a signed one (`short`) is
  sign-extended and an unsigned one zero-extended. `GetStartPosition`'s × 65536 is of the sign-extended 16-bit
  value, wrapping at 32 bits. The angle's division truncates toward zero, before the low 16 bits are kept.
  Signed comparisons everywhere a table above doesn't say otherwise.
- **Floats.** A double the parser gives is rounded to the nearest float (IEEE 754, ties to even). An int converted
  to float is rounded to nearest the same way. `GetMissionParams` copies floats as their bits.
- **Reads into *n* bytes.** A text read into *n* bytes keeps at most *n* − 1 bytes of the key's text, then a 0; the
  rest of the *n* bytes are zero when the key is present; when it is absent only the default and its 0 are written.
- **Case.** "Ignoring case" acts on the ASCII letters `A` to `Z` only (a record and a key are found ignoring case).
- **The checksum K** of *len* bytes *b*[0] to *b*[*len* − 1]: four 8-bit values *a*, *x*, *c*, *d*, all 0 at the start.
  For each *i* from 0: *a* = (*a* + *b*[*i*]) mod 256; *x* = *x* XOR *b*[*i*]; *c* = (*c* + ((*i* XOR *b*[*i*]) mod
  256)) mod 256; *d* = *d* XOR ((*i* + *b*[*i*]) mod 256). K = *d* × 2^24 + *c* × 2^16 + *x* × 2^8 + *a*, as a 32-bit
  pattern.
- **Decimal numbers** in a `specialwhat` are read as the longest run of decimal digits there, as a 32-bit int;
  one beyond the int range is undefined.

## 6. Quirks

- **Q1.** A description has the text of `missiondescription` as written (default `No description available`): the module has no translation (K2), so no text changes.
- **Q2.** A map with no `MeteorWeapon` still has `wind_meteors.LoadMeteorDefaults` fill the params, after the
  shower is switched off, and WIND_METEORS_PARAMS is still published. When the defaults' file is missing, the
  params' `radius`, `density`, `duration` and `interval` are undefined.
- **Q3.** `StartPos1` and `StartPos0` both give `id` 0. Unnumbered start positions count from 1 and then take 1
  off, so the first is also `id` 0.
- **Q4.** A load writes the start resources of players 0 and 1 only. Those of players 2 to 9 keep what the record
  had, which is 0 for every record the module makes.
- **Q5.** The start resources, `SurfaceMetal`, the AI profile and the meteor shower come from the chosen schema,
  and every other figure from the `GlobalHeader`.
- **Q6.** `RefreshMapList` loads the first map of the list, and keeps the list it has when it stays in the same
  mode or goes from skirmish to multiplayer.
- **Q7.** `LoadMissionByName` sets `text_b14` for types 2 and 3 even when the load fails.
- **Q8.** A load that fails leaves the record half-written: the figures at −1, the tables empty, and whatever the
  failed step wrote before.
- **Q9.** `AdvanceMission` (the engine's) returns 1 when the next mission exists, whatever its load gives.
- **Q10.** A load makes the conditions object of players before it reads the map file. A load that fails before the header's conditions are registered leaves an object with none in `Game.list_391ed` (`players.NewConditions`'s empty one); a load that fails after, when no schema is suitable, leaves the header's conditions registered.

## 7. Examples

From `kit:tests/replay/mission/` of the kit. The recordings name element *i* of `names`, `startMetal` and `startEnergy`
as `names<i>`, `startMetal<i>` and `startEnergy<i>`, and record a text result (a `block` address) as the text it
points at, which is what the gate compares.

**A start position**, `console-ilose.txt`, the first `GetStartPosition` at tick 0, with `id` 0. The record holds 10
rules of `type` 1 with ids 0, 2, 4, 6, 8, 1, 3, 5, 7, 9. Rule 0 has `id` 0, `x` 560, `z` 240: `out.x` = 560 × 65536 =
36700160, `out.y` = 0, `out.z` = 240 × 65536 = 15728640, result 1. With `id` 1 the rule is rule 5 (`x` 3376, `z`
1408): `out` = (221249536, 0, 92274688).

**Counting start positions**, `console-ilose.txt`, `CountStartPositions` at tick 0: `ruleCount` 10, every rule of
`type` 1, result 10.

**A file name**, `console-ilose.txt`, `GetNameSlot` at tick 0 with `index` 1: `names[1]` is `Maps\The Pass.TNT` (the
recording writes the backslash doubled), so the result is its address, recorded as that text. With `index` 7 the
text is `ai\default.txt`.

**The figures**, `console-ilose.txt`, the first `GetMissionParams` at tick 0. The recording writes the out struct as
one value, `o result (...)`, its two arrays as `x:` bytes (`kit:docs/replay-format.md`): `surfaceMetal` 3, `minWindSpeed` 100,
`maxWindSpeed` 3000, `gravity` 112, `tidalStrength` f32:0x00000000, `killMul` f32:0x42480000 (50.0), `timeMul` 0,
`startMetal` and `startEnergy` f32:0x447a0000 (1000.0) for players 0 and 1 and 0 for 2 to 9.

**The game type**, `console-ilose.txt`: the first `GetGameType` at tick 0 reads `type` 0, the second `type` 2. Between
the two, the module's `SetMissionType` replaced the record. The recordings don't record the setup slots (K1), so the
replay restores the new record's fields from the next call's `r` lines.

**A mission unit**, `kit:tests/replay/mission/long/mission-build-unit.txt`, the first `GetMissionUnit` at tick 0, `index` 0, `unitCount` 160 (the unit's own load reads a unit before it calls `SetMissionUnitPosition` for it, so the first read holds the unsnapped values, with `y` = `YPos` × 65536):
`out.name` `ARMCK`, `out.ident` the empty text (the key exists with no text), `out.initialMission` null (0),
`out.x` 249561088 (3808 × 65536), `out.y` 16056320, `out.z` 46137344, `out.angle` −31312, `out.health` 100,
`out.player` 1, `out.flags` 0, result 1. An `Angle` of 188 would give 188 × 65536 / 360 = 34224.3…, truncated to
34224, whose 16 bits read as −31312.

**A mission feature**, `kit:tests/replay/mission/long/mission-build-unit.txt`, `GetMissionFeature` at tick 0 with `index` 0: `featureCount` 3;
`out.name` `IceMetal03`, `out.x` 257, `out.y` 106, result 1. The campaign's `names[7]` there is `ai\DEFAULT.txt`.

**What a campaign load leaves**, `kit:tests/replay/mission/long/mission-build-unit.txt`, the first reads at tick 0: `names[0]` `camps\Battle Tactics - Arm Short.TDF`, `names[1]` `Maps\Ice Base Baryn.TNT`,
`names[2]` `camps\briefs\R03Brief.TXT`, `names[3]` to `names[5]` empty, `names[6]` `camps\useonly\Ice Base Baryn.TDF`, `names[7]` `ai\DEFAULT.txt` (the text the schema's `aiprofile` gives; the fallback is `default` in lower case) and `names[8]` empty; the first
`GetMissionParams` gives `surfaceMetal` 3, `minWindSpeed` 500, `maxWindSpeed` 5000, `gravity` 70, `tidalStrength` f32:0x41a00000 (20.0), `lavaWorld` 0, `noSeaLevelTrigger` 0, `waterDoesDamage` 0, `waterDamage` 100,
`killMul` 50.0, `timeMul` 0 and a start of 1000.0 metal and energy for players 0 and 1. A skirmish's names, in `console-ilose.txt`, have `names[0]` empty, `names[2]` to `names[5]` and `names[8]` empty and `names[1]`, `names[6]` and `names[7]` as
the example above gives them: `camps\useonly` names a use-only list even for a map, and `ai\default.txt` is the profile's fallback.

**Not in any recording:** a call of any of the seven setup slots (`SetMissionType`, `LoadCampaign`, `LoadMissionByName`, `SelectMission`, `SelectSchema`, `RefreshMapList`, `SetMissionUnitPosition`: a search of `kit:tests/replay/` for a call line or an
import line of any of them finds none, K1); the engine's slots (`FreeOtaEnumCacheAndMission`, `AdvanceMission`) and the campaign and menu queries `GetCampaignName`, `MissionExists`, `CountMissions`,
`GetCampaignMissionName`, `ComputeMapChecksum`, `GetTerrainLength`, `GetTerrainSizeTier`, `GetBriefing`,
`GetDescription`, `GetPlanet`, `GetTranslatedName`, `GetMemory`, `GetNumPlayers`; `GetMissionIndex` and
`HasMissionName`, which no recording calls; `GetNameSlot` of an empty slot; `GetStartPosition` with no rule; and
`GetMissionUnit` and `GetMissionFeature` with an index outside the table. The scenario traces judge what a load
leaves in the record (section 3).

## 8. Kit version

Kit `interfaces-v270` (ozgb/byte-tactics-moddable 1fe7ad43e) and `reference-traces-v129` (the same commit), the versions
the gate judges against. Services 4.9. Interface `mission` 2.0. The imports are against `files` 3, `players` 5, `wind_meteors` 3 and `services` 4.

The entry of `interfaces-v266` to `interfaces-v268` exported the seven setup slots of ABI 18.9 (#1966) (`SetMissionType`, `LoadCampaign`, `LoadMissionByName`, `RefreshMapList`, `SelectMission`, `SelectSchema` and
`SetMissionUnitPosition`), has 15 `engine` slots (`AdvanceMission` stays an engine slot), and publishes kinds 64, 65 and 66. `interfaces-v270` (#1999, #2001 and #2002) raises `fuel_budget` to 4000000, adds the imports `services.TdfRecord_GetFieldString` and `services.TdfFile_SelectRecordAt`, and settles in ABI 8.1 how a module leaves the campaign file in the record's `list` for the engine's slots and how `SelectSchema` reads a file the caller parsed, and in ABI 7.1 that `Game.options` and `Mission.mapList` hold linear addresses. The NaNs rule is
stated at `interfaces-v237`, the first kit that has the canonical-NaN rule (ABI section 3.3), and the manifest entry's budgets of section 2 are the entry's at the pin (provisional, since the entry is `blocked`). The
pin above holds for the rest of this spec.

What the kit and its recordings leave open is in section 2, "Kit gaps" (K1 to K13): chiefly that no recording holds a call of a setup slot, that the module has no language or message box, and that the module reads the mission file twice.
