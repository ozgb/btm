# Mod reference

Everything a mod's scripts can call, each hook, and each change a match script can send. The [mod guide](modding.md) shows how to use them.

`tools/modding_reference.py` checks this page against btm's code, so a function, field or hook can't be missing from it. The exact rules are in [lua.md](../specs/lua.md), [hooks.md](../specs/hooks.md) and [client-lua.md](../specs/client-lua.md).

- [Match scripts: functions](#match-scripts-functions)
- [Match scripts: hooks](#match-scripts-hooks)
- [Match scripts: changes](#match-scripts-changes)
- [Client scripts: callbacks](#client-scripts-callbacks)
- [Client scripts: functions](#client-scripts-functions)

Words used below:

- A **unit** is a unit's number in the match. A number is used again after its unit is gone, so don't keep one for long.
- A **unit type** or **weapon** is its number too. `Unit.typeName` and `Unit.findType` go between a type's number and its name, such as `ARMCOM`, and `Weapon.name` and `Weapon.find` do so for weapons.
- A **player** is 0 to 9.
- **x** goes east, **z** south and **y** up, in pixels of the map. A **cell** is a square of 16 by 16 of them.
- A **tick** is one step of the match, 30 a second at normal speed.

## Match scripts: functions

Lua 5.4 with its `coroutine`, `table`, `string`, `math` and `utf8` libraries. There is no `print`, `require`, `io`, `os` or `debug`.

| Function | What it does |
| --- | --- |
| `Mod.on(hook, fn[, filter])` | Has *fn* called for a [hook](#match-scripts-hooks). Only while the script loads, once for each hook in a script |
| `Mod.setting(n)` | The value of the mod's *n*th setting, from 1: a number, 1 or 0 for a `bool`, and for a `choice` its place in the list, from 0 |
| `Mod.change(name[, fields])` | Asks for a [change](#match-scripts-changes), such as `Mod.change("UNITS_KILL", {unit = unit, selfDestruct = false})`. Gives a ticket, or `nil` when the mod has asked for 1024 in this tick. Stops with an error that says what is wrong, such as a field that is missing. Only inside a hook's function |
| `Mod.send(bytes)` | The same with the bytes of the change, made with `string.pack`. Gives `nil` for whatever is wrong |
| `Mod.outcome(ticket)` | What became of a change: 1 done, 0 refused, 2 still waiting, -1 no such ticket. The answer is there in a later call, not in the one that sent it |
| `Mod.index` | The mod's own place in the match's list of mods, from 0. A number, not a function |
| `Mod.find(name)` | Another mod's place in the list, by the `name` of its manifest, or `nil` |
| `Store.save(value)` | Puts one value, such as a table, in the mod's store, in place of what was there |
| `Store.load([mod])` | The value that `Store.save` put there, or `nil`. With a *mod* it reads that mod's store |
| `Store.size([mod])`, `Store.read(mod, offset, size)`, `Store.write(offset, bytes)` | The store as plain bytes, for `string.pack` and `string.unpack`. Don't mix them with `Store.save` in one store |
| `Unit.all([player])` | A list of the units there are, or of one player's |
| `Unit.type(unit)` | Its unit type, or `nil` when there is no such unit |
| `Unit.player(unit)` | Its owner |
| `Unit.position(unit)` | Its x, y and z: three results |
| `Unit.heading(unit)` | The way it faces, 0 to 65535 for a full turn |
| `Unit.health(unit)` | Its health and its type's full health: two results |
| `Unit.finished(unit)` | `false` while it is being built |
| `Unit.kills(unit)` | How many units it destroyed |
| `Unit.reload(unit, slot)` | The ticks until weapon slot *slot* (0 to 2) can fire again, or `nil` when there is no weapon in it |
| `Unit.flying(unit)` | Whether it is in the air. A landed aircraft isn't |
| `Unit.height(unit)`, `Unit.ground(unit)` | Its y, and the height of the ground under it |
| `Unit.overwater(unit)`, `Unit.submerged(unit)` | Whether there is water under it, and whether it is wholly under water |
| `Unit.typeName(type)`, `Unit.findType(name)` | A unit type's name, and the type with a name |
| `Weapon.name(weapon)`, `Weapon.find(name)` | A weapon's name, and the weapon with a name |
| `UnitDefs[type].custom`, `WeaponDefs[weapon].custom` | The keys a mod added to the unit's or weapon's file, as texts (`data_keys` in the manifest). The game's own keys, such as `maxdamage`, aren't there |
| `Player.metal(player)`, `Player.energy(player)` | What the player has, and the room for it: two results, or `nil` when there is no such player |
| `Game.tick()` | The tick of the match |
| `Game.size()` | The map's width and height in pixels: two results |
| `Game.sea()` | The height of the water |

The functions of `Unit` give `nil` when there is no unit with that number, and stop with an error for something that can't be a unit's number.

## Match scripts: hooks

What the function should give back depends on the kind:

- **Event:** nothing. Something happened.
- **Allow:** `true`, `false`, or nothing for "no opinion". One `false` from any mod refuses. A `true` can only turn a refusal around where the table says so. The last argument, *answer*, is what the game says so far, as a number: 1 yes, 0 no, 2 no but `true` turns it around. In Lua all three count as true, so compare it: `answer == 1`.
- **Value:** a whole number, or nothing to leave it as it is. The function gets the value so far as its last argument.

The word in **bold** is what a filter `{subjects = {...}}` picks calls by. A hook on a unit type or a weapon also takes `{key = "name"}`, for the types or weapons whose files have that custom key. An empty list of subjects means all of them.

| Hook | Kind | The function gets | When |
| --- | --- | --- | --- |
| `GameFrame` | Event | tick, **phase** | Every tick, before the units move. *phase* is the tick modulo 30, so `{subjects = {0}}` means once a second |
| `GameStart` | Event | **gameType** | The match's first tick, before its `GameFrame`. Not again for a loaded game. *gameType* is 1 for the campaign, 2 a skirmish, 3 multiplayer |
| `UnitCreated` | Event | unit, **type**, player | A unit was made, also one whose building has just begun, and the units a match starts with |
| `UnitFinished` | Event | unit, **type**, player, builder | A unit was built to its end |
| `UnitDestroyed` | Event | unit, **type**, player, attacker, killType | A unit is about to go. *attacker* is the last unit that hit it, or -1. *killType* is 1 for damage, 3 self-destruction, 4 captured or given away, 5 reclaimed, 6 lost with its transport |
| `UnitTransfer` | Event | unit, **type**, player, oldUnit, oldPlayer | A unit changed owner. It is a new unit with a new number; the old one is destroyed after it |
| `PlayerDefeated` | Event | **player** | The player's last unit is gone. It comes again if the player gets new units and loses those too |
| `UnitDamaged` | Event | unit, **type**, amount, attacker, damageKind | A unit is about to lose *amount* health. *attacker* is -1 when there is none |
| `WeaponFired` | Event | unit, slot, **weapon**, target | A weapon fired. *target* is -1 for a place on the ground |
| `FeatureDestroyed` | Event | **type**, x, z, cause, weapon, unit | A tree, rock or wreck is destroyed. *x* and *z* are its cell. *cause* is 0 for a hit by *weapon*, 1 burnt out, 2 reclaimed by *unit*; the others are -1 |
| `DamageAmount` | Value | unit, **type**, attacker, damageKind, amount | How much health a hit takes, 0 to 29999. For a paralysing hit (*damageKind* 2) it is the paralysis. A repair isn't asked about |
| `ResourceIncome` | Value | **player**, controller, difficulty, income | The player's income, in thousandths: 1000 is all of it. *controller* is 1 for a person and 2 for the computer |
| `VeterancyLevel` | Value | unit, use, **type**, level | How much a unit gains from its kills. The seven uses are in [hooks.md](../specs/hooks.md#veterancylevel) |
| `DeathWeapon` | Value | unit, selfDestruct, carried, **type**, weapon | The weapon that a dying unit sets off, -1 for none |
| `CobGetValue` | Value | unit, **number**, a, b, c, d, value | A unit's script (COB) reads a unit value that the game doesn't have. For numbers above 20 |
| `CobSetValue` | Event | unit, **number**, value | A unit's script sets such a value |
| `CanTarget` | Allow, for a list | unit, slot, **weapon**, targets, answers | Which of these units a weapon may pick by itself. *targets* is a list of units and *answers* a list of numbers, and the function gives back a list of answers in the same order. A player's own attack order isn't asked about |
| `CanFire` | Allow | unit, slot, **weapon**, target, answer | Whether a loaded weapon with a target may fire now, by a player's order too |
| `CanReachOutOfWater` | Allow | unit, slot, **weapon**, target, answer | Whether a water weapon may attack a target above the water. The game says no, and `true` turns it around |
| `ProjectileLeavesWater` | Allow | unit, **weapon**, target, answer | Whether a torpedo flies on above the water. The game says no, and `true` turns it around |
| `AllowReclaim` | Allow | unit, target, **type**, answer | Whether a unit may reclaim another. `true` turns most refusals around, but not the one for a flying target |
| `WeaponSlotsForOrder` | Allow | unit, order, **type**, answer | Whether an order to build, repair, reclaim or capture keeps the unit's weapons from picking targets |

## Match scripts: changes

A script asks for a change with `Mod.change`: its name, and a table of its fields. The manifest's `sends` must list the name.

```lua
Mod.change("UNITS_SET_POSITION", {unit = unit, pos = {x, y, z}, mode = 1})
```

btm makes the change after the hook's function has ended, in the same tick and in the order of asking, and checks it first. `Mod.outcome` says in a later call whether it was made. When the function stops with an error, none of the changes it asked for in that call are made. [hooks.md](../specs/hooks.md) has the exact moment for each hook.

These are the ones that most mods need:

| To | Use | Good to know |
| --- | --- | --- |
| pay a player | `ECONOMY_INCOME` | It counts as income |
| make a player pay | `ECONOMY_REQUEST` | It counts as spending, and is refused while the player has nothing left. See with `Player.energy` first |
| set a player's store, or add to it | `PLAYERS_SET_STORE` | *resource* is 0 for energy and 1 for metal. It is done at once and counts as neither income nor spending. With *add* the amount may be below 0, and then the store can go below 0 too |
| make a unit | `UNITS_CREATE` | It is finished at once |
| move a unit | `UNITS_SET_POSITION` | *mode* is 1 on the ground and 2 in the air. A unit on the ground gets the ground's height by itself. btm doesn't look whether the place is free |
| heal or hurt a unit | `UNITS_SET_HEALTH`, `WEAPONS_DAMAGE` | `UNITS_SET_HEALTH` with *dying* `false` only sets the number. `WEAPONS_DAMAGE` is a hit, from *source* |
| destroy a unit | `UNITS_KILL` | |
| give a unit to another player | `UNITS_CAPTURE` | The new owner gets a new unit with a new number |
| give an order | `ORDERS_COMMAND`, `ORDERS_STOP` | *type* is the order's number in the order type table of [orders.md](../specs/orders.md), such as 26 to move on the ground to *pos*. What *params* mean depends on the order. btm checks only the weapon slot of a stockpile order (type 13), so give the others no values they can't use |
| set off a weapon at a place | `WEAPONS_AREA_DAMAGE`, `WEAPONS_SPAWN` | `WEAPONS_SPAWN` makes a shot, with *vel* as its speed |

Below are all of them. What each one does is in the spec of its module, the first word of its name, under `Apply`. Many are btm's own housekeeping, such as those of `MAP` and `MOVEMENT`: a script that uses one without knowing what it does can break the match. The ones marked "not for scripts" can't be sent with `Mod.change`.

A field with `?` may be left out. One with `*` is needed when `present` is `true`, and is an error otherwise. A field in brackets is filled in by btm. `until` is a word of Lua itself, so write that field as `["until"] = tick`. What a field takes:

| Type | Give |
| --- | --- |
| `0 to 9`, `integer` | A whole number, in that range when there is one |
| `number` | Any number |
| `flag` | `true` or `false` |
| `unit` | A unit's number. When the field may be left out, 0 or -1 means no unit |
| `unit type`, `unit types` | A unit type's number, or a list of them |
| `point` | A place: a list of x, y and z, in pixels as `Unit.position` gives them. It may have a fraction |
| `fixed` | A number from -32768 to 32768, which may have a fraction |
| `angle` | -32768 to 65535. A full turn is 65536 |
| `text` | A text of at most 31 bytes |
| `piece` | The number of a piece of the unit's model, from 0 |
| `bits`, `bits of 0x7` | A whole number whose bits each mean something, with no others than those |
| `3 of ...`, `up to 4 of ...` | A list of so many |

The numbers are for `Mod.send`, and `sends` takes them too. Its bytes are the change's number and then the fields in this order, each 4 bytes: `<i4` for a whole number and for a `fixed`, which is multiplied by 65536, and `<f` for a `number`. A `text` has 32 bytes, `unit types` 64, and a list all its places. A unit is given by its place in btm's memory there, which only `Mod.change` knows.

<!-- changes: a made table -->
| Number | Change | Fields |
| --- | --- | --- |
| 0 | `ECONOMY_RESET` | player: 0 to 9, unit?: unit |
| 1 | `ECONOMY_LOAD` | not for scripts: it is for loading a saved game |
| 2 | `ECONOMY_REQUEST` | player: 0 to 9, unit?: unit, (resources), energy?: number, metal?: number |
| 3 | `ECONOMY_SPEND` | not for scripts: the economy never takes it as a change: ECONOMY_REQUEST is the one that spends |
| 4 | `ECONOMY_INCOME` | player: 0 to 9, unit?: unit, (resources), energy?: number, metal?: number |
| 32 | `FEATURES_PLACE` | x: 0 to 32767, z: 0 to 32767, feature: 0 to 65535, flags?: bits of 0x4, owner: 0 to 10, pos?: point, rot?: 3 of angle |
| 33 | `FEATURES_REMOVE` | x: 0 to 32767, z: 0 to 32767, force: flag |
| 34 | `FEATURES_DAMAGE` | x: 0 to 32767, z: 0 to 32767, weapon: 0 to 255 |
| 35 | `FEATURES_RECLAIM` | unit: unit, pos: point |
| 36 | `FEATURES_REMOVE_ALL` | none |
| 64 | `WIND_METEORS_ENABLE` | none |
| 65 | `WIND_METEORS_DISABLE` | none |
| 66 | `WIND_METEORS_PARAMS` | weapon: text, radius: integer, density: number, duration: number, interval: number |
| 67 | `WIND_METEORS_START` | none |
| 68 | `WIND_METEORS_LIMITS` | min: integer, max: integer |
| 69 | `WIND_METEORS_RESET` | none |
| 96 | `TARGETING_SET_UNIT` | unit: unit, weapon: 0 to 2, target: unit |
| 97 | `TARGETING_SET_POS` | unit: unit, weapon: 0 to 2, pos: point |
| 98 | `TARGETING_CLEAR` | unit: unit, weapon: 0 to 2 |
| 99 | `TARGETING_RESET` | unit: unit, weapon: 0 to 2 |
| 100 | `TARGETING_LOAD` | not for scripts: it is for loading a saved game |
| 128 | `LOS_RADAR_UPDATE_UNIT` | unit: unit |
| 129 | `LOS_RADAR_REMOVE_UNIT` | unit: unit |
| 130 | `LOS_RADAR_REVEAL_UNIT` | unit: unit |
| 131 | `LOS_RADAR_ADD_EYEBALL` | not for scripts: it gives sight to the player this machine shows, who is not the same on every machine |
| 132 | `LOS_RADAR_CELL_HEIGHTS` | cell: 2 of -32768 to 32767, size: 2 of 0 to 32767 |
| 133 | `LOS_RADAR_RECALCULATE` | reset: flag |
| 134 | `LOS_RADAR_SHARE_MAPPING` | player: 0 to 9 |
| 135 | `LOS_RADAR_SHARE_RADAR` | player: 0 to 9 |
| 136 | `LOS_RADAR_SHARE_MAP` | from: 0 to 9, to: 0 to 9 |
| 137 | `LOS_RADAR_SIGHT_RESET` | unit: unit |
| 138 | `LOS_RADAR_SIGHT_LOAD` | not for scripts: it is for loading a saved game |
| 139 | `LOS_RADAR_SET_MODE` | clear: bits of 0x7, set: bits of 0x7 |
| 160 | `MAP_ADD_UNIT` | unit: unit |
| 161 | `MAP_REMOVE_UNIT` | unit: unit |
| 162 | `MAP_CLEAR_UNIT` | unit: unit |
| 163 | `MAP_RECLAIM_FOOTPRINT` | unit: unit |
| 164 | `MAP_SET_YARD` | unit: unit, open: flag |
| 165 | `MAP_BUCKET_UNLINK` | unit: unit |
| 166 | `MAP_BUCKET_PREPEND` | unit: unit |
| 168 | `MAP_PASS_MAPS` | unit?: unit, cell: 2 of -32768 to 32767, size: 2 of 0 to 32767 |
| 169 | `MAP_LOAD_PATH_LOCK_STAMP` | not for scripts: it is for loading a saved game |
| 170 | `MAP_SET_SEA_LEVEL` | unit?: unit, level: 0 to 255 |
| 171 | `MAP_SET_EDGE` | unit?: unit, x: integer, z: integer |
| 192 | `PLAYERS_GIVE_UNIT` | unit: unit, player: 0 to 9, present?: flag, hitPoints*: -32768 to 32767, buildPercent*: 0 to 1, angles*: 3 of angle, stockpiles*: 3 of 0 to 255 |
| 193 | `PLAYERS_KILL_UNITS` | unit?: unit, player: 0 to 10 |
| 194 | `PLAYERS_UNIT_CREATED` | unit: unit |
| 195 | `PLAYERS_UNIT_DIED` | unit: unit |
| 196 | `PLAYERS_TRANSFER` | unit?: unit, from: 0 to 10, to: 0 to 10, resource: 0 to 1, amount: number, announce: flag |
| 197 | `PLAYERS_SET_STORE` | unit?: unit, player: 0 to 9, resource: 0 to 1, add: flag, amount: number |
| 198 | `PLAYERS_SET_TYPE` | unit?: unit, player: 0 to 9, type: 0 to 255 |
| 199 | `PLAYERS_END_GAME` | unit?: unit, victory: flag |
| 200 | `PLAYERS_DEACTIVATE_CONDITIONS` | unit?: unit |
| 201 | `PLAYERS_SET_CHEATS` | unit?: unit, clear: bits of 0x788, set: bits of 0x788 |
| 202 | `PLAYERS_LEAVE_GAME` | unit?: unit |
| 203 | `PLAYERS_SET_CONTROL` | not for scripts: it sets which player this machine plays |
| 204 | `PLAYERS_SET_VIEW` | not for scripts: it sets which player this machine shows |
| 205 | `PLAYERS_COMPACT_RANKS` | unit?: unit |
| 206 | `PLAYERS_SET_WATCHING` | unit?: unit, player: 0 to 9, watching: flag |
| 224 | `AI_REACT_TO_ATTACK` | unit: unit, attacker?: unit, damage?: integer |
| 226 | `AI_SET_SQUAD` | unit: unit, squad: -1 to 9 |
| 227 | `AI_PLAN` | unit?: unit, difficulties: bits of 0xf |
| 228 | `AI_WEIGHT` | unit?: unit, scale: number, fix: flag, types: unit types |
| 229 | `AI_LIMIT` | unit?: unit, limit: integer, fix: flag, types: unit types |
| 230 | `AI_RELOAD_PROFILES` | unit?: unit |
| 256 | `WEAPONS_DAMAGE` | unit: unit, source?: unit, amount: integer, damageKind: 0 to 255, direction?: angle |
| 257 | `WEAPONS_REMOTE_DAMAGE` | unit: unit, source?: unit, amount: 0 to 65535, damageKind: 0 to 255, direction?: angle |
| 258 | `WEAPONS_DETONATE` | unit: unit, selfDestruct: 0 to 257 |
| 259 | `WEAPONS_RELEASE` | unit: unit, weapon: 0 to 3 |
| 260 | `WEAPONS_CLAIM` | unit: unit, weapon: 0 to 3 |
| 261 | `WEAPONS_INIT_SLOTS` | unit: unit |
| 262 | `WEAPONS_REMOVE_PROJECTILES` | unit: unit |
| 263 | `WEAPONS_AIM_DONE` | not for scripts: it names a place in btm's memory that no script has a number for |
| 264 | `WEAPONS_EXPLODE_PIECE` | unit: unit, piece: piece, flags: bits |
| 265 | `WEAPONS_AREA_DAMAGE` | unit?: unit, weapon: 0 to 255, pos: point |
| 266 | `WEAPONS_SPAWN` | unit?: unit, weapon: 0 to 255, pos: point, vel: point, announce: flag |
| 267 | `WEAPONS_SET_STOCKPILES` | unit: unit, stockpiles: 3 of 0 to 255 |
| 269 | `WEAPONS_ADD_STOCKPILE` | unit: unit, weapon: 0 to 2 |
| 288 | `ORDERS_ADD` | unit: unit, type: 0 to 255, queue: flag, target?: unit, (hasPos), pos?: point, params?: 2 of integer |
| 289 | `ORDERS_QUEUE_BUILD` | unit: unit, count: integer, name: text |
| 290 | `ORDERS_STOP` | unit: unit, all: flag |
| 291 | `ORDERS_BE_CARRIED` | unit: unit |
| 292 | `ORDERS_STATUS_FLAGS` | not for scripts: it names a place in btm's memory that no script has a number for |
| 293 | `ORDERS_ATTACKED` | unit: unit, attacker?: unit |
| 294 | `ORDERS_PARALYZE` | unit: unit, ticks: integer |
| 295 | `ORDERS_COMMAND` | unit: unit, type: 0 to 255, queue: flag, target?: unit, (hasPos), pos?: point, params?: 2 of integer |
| 296 | `ORDERS_CANCEL` | unit: unit, type: 0 to 255 |
| 297 | `ORDERS_GROUP_COMMAND` | not for scripts: no module takes it as a change: send ORDERS_COMMAND for each unit |
| 298 | `ORDERS_GROUP_BUILD` | not for scripts: no module takes it as a change: send ORDERS_COMMAND for each unit |
| 320 | `MOVEMENT_NEW` | unit: unit |
| 321 | `MOVEMENT_DESTROY` | unit: unit |
| 322 | `MOVEMENT_LOAD` | not for scripts: it is for loading a saved game |
| 323 | `MOVEMENT_SET_MODE` | unit: unit, mode: 0 to 3 |
| 324 | `MOVEMENT_SET_SPEED` | unit: unit, speed: fixed |
| 326 | `MOVEMENT_SET_TARGET` | not for scripts: it names a place in btm's memory that no script has a number for |
| 327 | `MOVEMENT_DESTROY_TARGET` | not for scripts: it names a place in btm's memory that no script has a number for |
| 328 | `MOVEMENT_SET_FLIGHT_MODE` | unit: unit, mode: 0 to 3 |
| 329 | `MOVEMENT_SET_ALTITUDE` | not for scripts: it names a place in btm's memory that no script has a number for |
| 330 | `MOVEMENT_SET_APPROACH_RADIUS` | not for scripts: it names a place in btm's memory that no script has a number for |
| 331 | `MOVEMENT_SET_HEADING` | not for scripts: it names a place in btm's memory that no script has a number for |
| 352 | `UNITS_SET_STATE_BITS` | unit: unit, mask: bits of 0xff, set: flag |
| 353 | `UNITS_SET_FLAGS` | unit: unit, clear: bits, set: bits |
| 354 | `UNITS_SET_NET_DIRTY` | unit: unit, clear: bits of 0xffff, set: bits of 0xffff |
| 355 | `UNITS_SET_WORK_TIME` | unit: unit, until: integer |
| 356 | `UNITS_SET_POSITION` | unit: unit, pos: point, mode: 0 to 3 |
| 357 | `UNITS_ATTACH_TO_PIECE` | unit: unit, target?: unit, piece: piece or -1, mode: 0 to 3 |
| 358 | `UNITS_FINISH_CONSTRUCTION` | unit: unit, builder: unit |
| 359 | `UNITS_BUILD_DECAY` | unit: unit, ticks: integer |
| 360 | `UNITS_REPAIR` | unit: unit, builder: unit, amount: number |
| 361 | `UNITS_UNLINK` | not for scripts: it names a place in btm's memory that no script has a number for |
| 362 | `UNITS_SET_STANCE` | unit: unit, (fields), moveOrder?: 0 to 3, fireOrder?: 0 to 3, group?: -1 to 255 |
| 363 | `UNITS_SET_ANGLES` | unit: unit, (fields), bank?: angle, heading?: angle, pitch?: angle |
| 364 | `UNITS_SET_BUILD_STATE` | unit: unit, buildLeft: number, health: -32768 to 32767 |
| 365 | `UNITS_TURN` | unit: unit, delta: angle |
| 366 | `UNITS_MOVE` | unit: unit, pos: point |
| 367 | `UNITS_CHANGE_CELL` | unit: unit, pos: point, cell: 2 of -32768 to 32767, mode: 0 to 3 |
| 384 | `UNITS_SET_MOVED` | unit: unit, moved: flag |
| 385 | `UNITS_SFX_OCCUPY` | unit: unit |
| 386 | `UNITS_SCRIPT_VALUE` | unit: unit, which: 1 to 20, value: integer |
| 387 | `UNITS_NOTIFY_REFS` | unit: unit, event: bits |
| 388 | `UNITS_ATTACKED_SPEECH` | unit: unit |
| 389 | `UNITS_MARK_DAMAGED` | unit: unit |
| 390 | `UNITS_DAMAGE_RECORD` | unit: unit, damageKind: 0 to 255, attacker?: unit |
| 391 | `UNITS_SET_HEALTH` | unit: unit, health: -32768 to 32767, dying: flag |
| 392 | `UNITS_KILL` | unit: unit, selfDestruct: flag |
| 393 | `UNITS_SEND` | not for scripts: it hands the unit to another machine of a kind of match btm doesn't have, and here only ends it: send UNITS_CAPTURE |
| 394 | `UNITS_CAPTURE` | unit: unit, player: 0 to 9, present?: flag, hitPoints*: -32768 to 32767, buildPercent*: 0 to 1, angles*: 3 of angle, stockpiles*: 3 of 0 to 255 |
| 395 | `UNITS_CREATE` | unit?: unit, player: 0 to 10, type: unit type, pos: point |
| 396 | `UNITS_KILL_ALL` | unit?: unit |
| 397 | `UNITS_RELOAD_TYPE` | unit?: unit, type: unit type |
| 398 | `UNITS_FORGET_ATTACKER` | unit: unit |
| 416 | `SCRIPTS_START` | unit: unit, (form), index?: 0 to 65535, name?: text, (callback), update?: flag, (count), args?: up to 4 of integer |
| 417 | `SCRIPTS_DETACH_PIECE` | unit: unit, piece: piece, pose: flag |
| 418 | `SCRIPTS_FREE_STATE` | not for scripts: it names a place in btm's memory that no script has a number for |
| 419 | `SCRIPTS_INIT_STATE` | not for scripts: it names a place in btm's memory that no script has a number for |
| 448 | `PATHFINDING_SET_SEARCH` | steps: 0 to 100000, (hasScale), scale?: fixed |
<!-- end of changes -->

## Client scripts: callbacks

`Client.on(name, fn)` has *fn* called. A second one of the same name in a mod takes the first one's place.

| Name | When | The function gets, and gives back |
| --- | --- | --- |
| `frame` | Once for each picture on the screen | Nothing |
| `input` | A key, a mouse button or the wheel | A table: `type` ("keydown", "keyup", "char", "move", "down", "up" or "wheel"), `x`, `y`, `screenX`, `screenY`, `shift`, `ctrl`, `alt`; `key` (a [virtual-key code](https://learn.microsoft.com/windows/win32/inputdev/virtual-key-codes), the capital letter's code for a letter) and `repeated`; `char`; `button` (1 left, 2 right, 3 middle); `steps`. Give back `true` to keep it from the game |
| `drawground` | Drawing, on the ground under the units | Nothing |
| `drawworld` | Drawing, over the units and under the fog | Nothing |
| `draw` | Drawing, over the battle and under the panels | Nothing |
| `drawscreen` | Drawing, over everything but the pointer | Nothing |
| `selection` | For each selected unit's box | A table: `unit`, `corners`, `x`, `y`, `radius`. Give back `true` to draw something in the box's place |
| `site` | A building is being placed | A table: `type`, `cx`, `cz`, `shift`, `ctrl`, `alt`, `covered`. Give back another cell to move it |
| `point` | An order is about to be given at a place | A table: `mode`, `x`, `y`, `z`, `hover`, `hoverFeature`, `shift`, `ctrl`, `alt`, `covered`. Give back another x and z to move it |
| `count` | A click on a build button adds units to a factory, or takes them out | A table: `type`, `count`, `shift`, `ctrl`, `alt`. Give back another count |

## Client scripts: functions

The same Lua as match scripts. A place on the screen is in **view coordinates**, as `UI.toScreen` gives them; only `drawscreen` uses the screen's own. The colours are the game's 256, by number. Functions that take *columns* take a list of names, such as `{"id", "x"}`, and give a table with a list for each and their length as `n`.

| Function | What it does |
| --- | --- |
| `Client.on(name, fn)` | Has *fn* called for a [callback](#client-scripts-callbacks) |
| `Client.setting(n)` | The value of the mod's *n*th setting, as `Mod.setting` gives it |
| `Client.log(text)` | Writes a line in the terminal that btm was started from |
| `Client.held(key)` | Whether a key is held down |
| `Client.tick()`, `Client.time()` | The match's tick, and milliseconds since the match began on this screen |
| `Client.startTick`, `Client.late` | The tick the script started at, and whether that was after the match's start. Values, not functions |
| `Client.file(path)` | The bytes of a file of the game or of a mod, or `nil` |
| `View.units(columns)` | The units the player sees. Columns: `id`, `type`, `owner`, `x`, `y`, `z`, `heading`, `health`, `kills`, `own`, `allied`, `selectable`, `building`, `group`, `order` |
| `View.contacts(columns)` | What radar and sonar show and the player doesn't see. Columns: `id`, `owner`, `x`, `y`, `z`, `sonar` |
| `View.projectiles(columns)` | The shots in sight. Columns: `weapon`, `x`, `y`, `z` |
| `View.features(columns)` | Trees, rocks, wrecks and the like, where the player has been. Columns: `type`, `cx`, `cz`, `x`, `y`, `z`, `seen` |
| `View.orders(unit, columns)` | The orders of an own unit. Columns: `kind`, `type`, `target`, `x`, `y`, `z` |
| `View.players(columns)` | The players; the metal and energy of others are 0. Columns: `index`, `color`, `allied`, `metal`, `energy` |
| `View.player()` | The player's own number |
| `View.sight(x, z)`, `View.sightGrid()` | 0 for a place never seen, 1 seen before, 2 in sight; and the same for the whole map as a string of bytes |
| `Map.size()` | The map's width and height in cells, and the height of the water: three results |
| `Map.height(x, z)` | The height of the ground at a place |
| `Map.metal(cx, cz, w, h)` | The metal in each cell of a rectangle, as a string of bytes |
| `UnitDefs[type]` | A unit type. Fields: `custom`, `name`, `unitname`, `description`, `side`, `footprintX`, `footprintZ`, `energy`, `metal`, `health`, `builder`, `flying`, `mobile`, `buildRange`, `extractsMetal`, `radar`, `sonar`, `radarJammer`, `sonarJammer`, `cloakDistance`, `sight`, `weapons`, `categories` |
| `WeaponDefs[weapon]` | A weapon. Fields: `custom`, `name`, `range`, `coverage`, `area`, `reload`, `targetable`, `interceptor` |
| `FeatureDefs[type]` | A tree, rock or wreck. Fields: `name`, `footprintX`, `footprintZ`, `metal`, `energy`, `reclaimable`, `indestructible`, `geothermal` |
| `UI.state()` | What the player's screen shows now. Fields: `pointerX`, `pointerY`, `left`, `right`, `shift`, `ctrl`, `alt`, `screenW`, `screenH`, `viewX`, `viewY`, `viewW`, `viewH`, `scrollX`, `scrollZ`, `mode`, `buildType`, `hover`, `hoverFeature`, `x`, `y`, `z`, `siteX`, `siteZ`, `siteValid`, `scale`, `zoom`, `screenX`, `screenY`, `covered`, `rightClick`, `dialog`, `typing`, `minimap`, `box` |
| `UI.selection()`, `UI.select(units)` | The selected units, and selects others |
| `UI.camera(x, z)` | Moves the view. *z* is the place's z less half its y |
| `UI.mode(mode[, type])` | Picks an order, or a building to place: 1 none, 2 move, 3 attack, 4 D-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 12 reclaim, 13 capture, 14 build |
| `UI.toScreen(x, y, z)` | Where a place of the map is on the screen: two results |
| `UI.scale(s)`, `UI.zoom(z[, x, y])` | The size of the panels, and of the battle view |
| `UI.cover(on[, x, y, w, h])`, `UI.pointAt(x, y, z[, unit])` | Puts a picture of the mod's own in place of the battle view, and says what place is under the pointer there. Megamap is the example |
| `Order.give(units, mode, x, y, z, target, queue)` | Gives an order. *units* is a list, or `nil` for the selection; *mode* as for `UI.mode`; *target* is a unit or `nil`; *queue* is `true` to add it after the others |
| `Order.stop(units)` | Tells units to stop |
| `Order.build(units, type, cx, cz, queue)` | Tells units to build at a cell |
| `Order.produce(unit, type, count)` | Adds units to a factory's queue, or takes them out |
| `Site.test(type, sites)` | Whether a building fits at places: a flat list cx1, cz1, cx2, cz2... of up to 256. Gives a list of booleans and one of heights |
| `Draw.line(x0, y0, x1, y1, color)`, `Draw.rect(x0, y0, x1, y1, color)`, `Draw.fill(x0, y0, x1, y1, color)` | A line, the outline of a rectangle, and a filled one |
| `Draw.circle(x, y, radius, color[, dashes])` | A circle, dashed when *dashes* is given |
| `Draw.text(x, y, text, color[, font])` | A text. *font* is "small" or "normal" |
| `Draw.dots(xs, ys, colors, size)` | Many small squares at once |
| `Draw.image(image, x, y)`, `Draw.images(image, xs, ys)` | A picture, at one place or many |
| `Draw.site(type, cx, cz, color)` | The outline of a building at a cell |
| `Draw.clip(x0, y0, x1, y1)` | Draws only inside a rectangle from now on; with no numbers, everywhere again |
| `Draw.color(player)` | Draws nothing: the number of a player's colour |
| `Draw.nano(colors)` | The colours of the nano spray |
| `Image.pcx(path[, transparent])`, `Image.gaf(path, entry, frame)` | A picture from a file of the game or a mod, or `nil` |
| `Image.pixels(w, h, bytes[, transparent])` | A picture from colour numbers, row by row |
| `Image.map(w, h[, fog])`, `Image.refresh(image)` | A picture of the whole map, and the newest fog in it |
| `Image.recolor(image, from, to)` | A copy with one colour changed |
| `Image.size(image)`, `Image.free(image)` | A picture's width and height, and gives it up |
