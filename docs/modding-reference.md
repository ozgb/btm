# Mod reference

Everything a mod's scripts can call, each hook, and each change a match script can send. The [mod guide](modding.md) shows how to use them.

`tools/modding_reference.py` checks this page against btm's code, so a function, field or hook can't be missing from it. The exact rules are in [lua.md](../specs/lua.md), [hooks.md](../specs/hooks.md) and [client-lua.md](../specs/client-lua.md).

- [Match scripts: functions](#match-scripts-functions)
- [Match scripts: hooks](#match-scripts-hooks)
- [Match scripts: changes](#match-scripts-changes)
- [Client scripts: callbacks](#client-scripts-callbacks)
- [Client scripts: functions](#client-scripts-functions)
- [Shaders](#shaders)

Words used below:

- A **unit** is a unit's number in the match. A number is used again after its unit is gone, so don't keep one for long.
- A **unit type** or **weapon** is its number too. `Unit.typeName` and `Unit.findType` go between a type's number and its name, such as `ARMCOM`, and `Weapon.name` and `Weapon.find` do so for weapons.
- A **player** is 0 to 9.
- **x** goes east, **z** south and **y** up, in pixels of the map. A **cell** is a square of 16 by 16 of them.
- A **tick** is one step of the match, 30 a second at normal speed.

## Match scripts: functions

Lua 5.4 with its `coroutine`, `table`, `string`, `math` and `utf8` libraries. There is no `print`, `io`, `os` or `debug`.

| Function | What it does |
| --- | --- |
| `require(name)` | The value of a [library](modding.md#sharing-code-between-scripts-and-mods) of the mod. The first call runs it |
| `Mod.on(hook, fn[, filter])` | Has *fn* called for a [hook](#match-scripts-hooks). Only while the script loads, once for each hook in a script |
| `Mod.setting(n)` | The value of the mod's *n*th setting, from 1: a number, 1 or 0 for a `bool`, and for a `choice` its place in the list, from 0 |
| `Mod.send(bytes)` | Asks for a [change](#match-scripts-changes). Gives a ticket, or `nil` when it was refused at once. Only inside a hook's function |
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
| `PlayerLeft` | Event | **player** | A player leaves a match between people. Their units are still there and are destroyed right after, but for those that the function gives away |
| `MatchEnded` | Event | **player**, result | The match ends now. Once for each player: *result* is 1 for one who has won and 2 for one who has lost. In a match of one person only for that person |
| `UnitDamaged` | Event | unit, **type**, amount, attacker, damageKind | A unit is about to lose *amount* health. *attacker* is -1 when there is none |
| `WeaponFired` | Event | unit, slot, **weapon**, target | A weapon fired. *target* is -1 for a place on the ground |
| `FeatureDestroyed` | Event | **type**, x, z, cause, weapon, unit | A tree, rock or wreck is destroyed. *x* and *z* are its cell. *cause* is 0 for a hit by *weapon*, 1 burnt out, 2 reclaimed by *unit*; the others are -1 |
| `DamageAmount` | Value | unit, **type**, attacker, damageKind, amount | How much health a hit takes, 0 to 29999. For a paralysing hit (*damageKind* 2) it is the paralysis. A repair isn't asked about |
| `WorkAmount` | Value | unit, target, **type**, work, amount | How fast a unit works, in thousandths: 1000 is as always, 500 half the speed, 2000 twice, and 0 makes it wait. The cost follows, so the whole costs the same. Whole steps are made: at 500 there is one in every second tick. *work* is 0 to build, 1 to repair, 2 when a unit heals itself (*target* is the unit then). Factories, helpers and repair pads are asked too; reclaiming and capturing aren't |
| `ProjectileCreated` | Event | unit, **weapon**, target, shot, x, y, z, player | A shot begins, each one of a burst too. *unit* fired it, or -1, and *target* is the unit it aims at, or -1. *shot* is its [number](#steering-a-shot) |
| `MatchResult` | Value | **player**, result | What the match has come to for a player: 0 it goes on, 1 won, 2 lost. See [who wins](#who-wins) |
| `ResourceIncome` | Value | **player**, controller, difficulty, income | The player's income, in thousandths: 1000 is all of it. *controller* is 1 for a person and 2 for the computer |
| `VeterancyLevel` | Value | unit, use, **type**, level | How much a unit gains from its kills. The seven uses are in [hooks.md](../specs/hooks.md#veterancylevel) |
| `DeathWeapon` | Value | unit, selfDestruct, carried, **type**, weapon | The weapon that a dying unit sets off, -1 for none |
| `CobGetValue` | Value | unit, **number**, a, b, c, d, value | A unit's script (COB) reads a unit value that the game doesn't have. For numbers above 20 |
| `CobSetValue` | Event | unit, **number**, value | A unit's script sets such a value |
| `CanTarget` | Allow, for a list | unit, slot, **weapon**, targets, answers | Which of these units a weapon may pick by itself. *targets* is a list of units and *answers* a list of numbers, and the function gives back a list of answers in the same order. A player's own attack order isn't asked about |
| `CanFire` | Allow | unit, slot, **weapon**, target, answer | Whether a loaded weapon with a target may fire now, by a player's order too |
| `CanReachOutOfWater` | Allow | unit, slot, **weapon**, target, answer | Whether a water weapon may attack a target above the water. The game says no, and `true` turns it around |
| `ProjectileLeavesWater` | Allow | unit, **weapon**, target, answer | Whether a torpedo flies on above the water. The game says no, and `true` turns it around |
| `ProjectileHit` | Allow | unit, **weapon**, target, cause, x, y, z, player, shot, answer | Whether a shot goes off now. *unit* fired it, or -1; *target* is the unit it met, or -1. The [causes](#the-causes-of-projectilehit), and what `false` does for each, are below |
| `AllowReclaim` | Allow | unit, target, **type**, answer | Whether a unit may reclaim another. `true` turns most refusals around, but not the one for a flying target |
| `WeaponSlotsForOrder` | Allow | unit, order, **type**, answer | Whether an order to build, repair, reclaim or capture keeps the unit's weapons from picking targets |
| `AllowBuild` | Allow | player, builder, **type**, x, z, answer | Whether a unit may start to build one of this type, just before it begins. Computer players are asked too. When refused, the builder goes on to its next order, and a factory drops the rest of that type |
| `AllowPatrolWork` | Allow | unit, work, **type**, stance, answer | Whether a patrolling builder may look for a kind of work. *work* is 1 to repair, 2 to help to build, 3 to reclaim. *stance* is 0 hold position, 1 maneuver, 2 roam. See [builders](#builders) |
| `AllowGuardMove` | Allow | unit, guarded, **type**, worked, answer | Whether a guarding unit may move to its place beside the unit it guards, asked about once a second while it has nothing to do there. *worked* is 1 once this guard order has given it work. See [builders](#builders) |
| `AllowSiteClearing` | Allow | player, builder, **type**, x, z, unit, tries, answer | A builder finds its site blocked: whether *unit*, its player's own and idle on the site, is sent off it. The game says no, and `true` turns it around. See [builders](#builders) |
| `AllowCommand` | Allow, for a list | player, **command**, x, z, target, what, amount, queued, units, answers | Whether a player's command is carried out. Each entry of *units* is a list of a unit and the number of the order that it would get, and the function gives back a list of answers in the same order. The [commands](#the-commands-of-allowcommand) are below. Computer players aren't asked |
| `AIBuildRating` | Value | player, builder, **type**, rating | How much a computer player's builder wants this type next: 0 leaves it out, and above 0 the choice between the types goes by their numbers. See [computer players](#computer-players) |
| `AIBuilderLimit` | Value | **player**, builders, limit | A computer player's commander builds while the player has fewer than *limit* units that can build, 5 as the game has it. After that it moves with the scouts |
| `AIStockpile` | Value | player, unit, **type**, slot, held, rounds | How many more rounds a computer player orders now for a stockpiled weapon, such as a nuclear missile. The game says 0, so it orders none. See [computer players](#computer-players) |

### Computer players

A computer player's factories and builders choose what to build by a rating of each type, and the same choice can be steered with `AIBuildRating`. A computer player never orders a stockpiled round by itself. `AIStockpile` is asked when a launcher has no rounds on order. With this script the computer keeps up to three at hand for each launcher, and builds no more nuclear missile launchers than its profile says, which in the game's own is none:

```lua
Mod.on("AIStockpile", function(player, unit, type, slot, held, rounds)
  return math.max(0, 3 - held)
end)
```

It fires them without more help: its armed units fire at will. To have it build the launcher, change the `Limit` line in your mod's `ai/default.txt`, or give a rating with `AIBuildRating`:

```lua
Mod.on("AIBuildRating", function(player, builder, type, rating)
  if Unit.typeName(type) == "ARMSILO" and Game.tick() > 30 * 60 * 20 then return 30 end
end)
```

A rating given so is used also when the player has as many as its profile allows, so count them yourself if there is to be a most.

### Builders

Three hooks say what builders do with their orders. All three are asked for computer players too. *type* is the unit type that a filter goes by: the patrolling or guarding unit's, and for `AllowSiteClearing` the type to be built.

Construction units on hold position only reclaim while they patrol:

```lua
Mod.on("AllowPatrolWork", function(unit, work, type, stance)
  if stance == 0 and work ~= 3 then return false end
end)
```

A patrol on the ground reclaims only while energy or metal is below a fifth of its room, as it does without a mod.

Builders that guard a factory stay where they are after they have helped with a build. Until then they come over as they always do:

```lua
Mod.on("AllowGuardMove", function(unit, guarded, type, worked)
  if worked == 1 then return false end
end)
```

Units that have nothing to do make room for a building:

```lua
Mod.on("AllowSiteClearing", function() return true end)
```

The builder tries the site again every second, and gives up after about eleven tries, as it does without a mod. A unit that has an order of its own is left alone. The hook is about a building whose order is there already: a player can't place one on a site that units stand on, unless the mod says so.

To let players place a building where only their own mobile units stand, put this in the manifest. No script is needed:

```json
"options": {"build_over_own_units": 1}
```

The placement box is yellow on such a site, and the builder sends the idle units off when it gets there. A unit that has an order of its own is left alone; if it does not move away, the builder gives up as usual. A handler of `AllowSiteClearing` can still keep a unit where it is by returning `false`. Another player's units block a site as always.

### The causes of `ProjectileHit`

| Cause | The shot would go off | With `false` |
| --- | --- | --- |
| 0 | on the unit it met | it flies on through the unit |
| 1 | on the ground | it is gone, with no blast |
| 2 | on a tree, rock or wreck | it flies on through it |
| 3 | on the sea | it goes on under the water |
| 4 | because its time is up | it is gone, with no blast |
| 5 | because it can't turn to its target | it flies on |
| 6 | near the shot it was sent to stop | it flies on |

A shot that passes through a unit is asked about in every tick that it is inside. Units that only the blast reaches aren't asked about: `DamageAmount` is for those. With this, the shots of a weapon with the key `ghost` pass through units of the type that fired them:

```lua
Mod.on("ProjectileHit", function(unit, weapon, target, cause)
  if cause == 0 and unit ~= -1 and Unit.type(target) == Unit.type(unit) then return false end
end, {key = "ghost"})
```

### Steering a shot

`ProjectileCreated` gives each shot a number that it keeps until its end. With it, a script can send two changes:

- `string.pack("<I4I4i4I4", 65538, 0, shot, explode)` ends the shot. *explode* is 1 to let it go off where it is, or 0.
- Change 65537 sets parts of the shot. *what* adds up the numbers of the parts to set, and the others stay as they are.

| *what* | Sets | Fields |
| --- | --- | --- |
| 1 | the place | *x*, *y*, *z* |
| 2 | the speed and the direction, as the way it goes in a tick | *vx*, *vy*, *vz* |
| 4 | the unit that a guided shot follows, -1 for none | *target* |
| 8 | the place that a guided shot without a unit flies to | *tx*, *ty*, *tz* |
| 16 | the ticks it has left | *ticks* |
| 32 | the unit it counts as fired by, -1 for none. A shot doesn't hit units of its own player | *owner* |

Places and ways are in world units times 65536. This shield sends the shots of a weapon with the key `laser` back when they meet its unit:

```lua
local SPEED = 10 -- world units a tick

Mod.on("ProjectileHit", function(unit, weapon, target, cause, x, y, z, player, shot)
  if cause ~= 0 or unit == -1 or Unit.typeName(Unit.type(target)) ~= "ARMSHLD" then return end
  local ux, uy, uz = Unit.position(unit)
  if not ux then return end
  -- towards the one who fired, with time to get there, and from now on the shield's own
  local dx, dz = ux - x, uz - z
  local far = math.max(1, math.floor(math.sqrt(dx * dx + dz * dz)))
  local vx, vz = (dx << 16) * SPEED // far, (dz << 16) * SPEED // far
  Mod.send(string.pack("<I4I4i4I4i4i4i4i4i4i4i4i4i4i4i4i4", 65537, 0, shot, 2 + 16 + 32, 0, 0, 0, vx, 0, vz, 0, 0, 0, 0, far // SPEED + 10, target))
  return false
end, {key = "laser"})
```

### Who wins

btm asks `MatchResult` once a second for each player who plays, computer players too, and again when its own answer changes. *result* is what the game says: a player with no units left has lost, and the others have won when all of them are allied. In a match of one person it asks only for that person, and in the campaign the game's answer follows the mission's goals.

The match ends when nobody's result is 0, about five seconds later. So a mod that ends it answers for everyone:

```lua
local winner -- set by the mod's own rule

Mod.on("MatchResult", function(player, result)
  if not winner then return 0 end -- the match goes on, whatever units are left
  return player == winner and 1 or 2
end)
```

With `return 0`, a match in which everyone is allied goes on too. A player who loses all units can go on, and a mod may give them new ones.

### The commands of `AllowCommand`

| *command* | It is | *target* | *what* | *amount* |
| --- | --- | --- | --- | --- |
| 1 | An order to units, at *x*, *z* or for *target* | a unit | 1 a plain click, 2 move, 3 attack, 4 D-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 10 stop, 11 teleport, 12 reclaim, 13 capture, 0 any other order | a stance's number |
| 2 | To build at *x*, *z* | -1 | the type of the building | 1 |
| 3 | To change what a factory is to build | -1 | the type, -1 for a stockpiled weapon | how many more, or fewer below 0 |
| 4 | To cancel an order, also by queueing the same one again | as for 1 and 2 | -1 | 0 |
| 5 | To give a unit away | the player who gets it | -1 | 0 |
| 6 | To give energy or metal away | the player who gets it | 0 energy, 1 metal | how much |
| 7 | To share the map | the player who gets it | -1 | 0 |

*x* and *z* are -1 for a command without a place, and *target* is -1 for one without a target. *queued* is 1 when the order comes after the unit's others. Commands 6 and 7 have one entry in *units*, whose unit is -1. The numbers of the orders are in [orders.md](../specs/orders.md).

## Match scripts: changes

`Mod.send` takes the bytes of one change, made with `string.pack`. The manifest's `sends` must list the change's number. btm makes the change after the hook's function has ended, and checks it first.

These don't need to name a unit, so a script can send them today:

| Change | The bytes |
| --- | --- |
| Pay a player | `string.pack("<I4I4I4I4ff", 4, player, 0, resources, energy, metal)`. *resources* is 1 for energy, 2 for metal, 3 for both. It counts as income |
| Add to a player's store, or set it | `string.pack("<I4I4I4I4I4f", 197, 0, player, resource, add, amount)`. *resource* is 0 for energy and 1 for metal. *add* is 1 to add, and then the amount may be below 0, or 0 to set |
| Make a finished unit | `string.pack("<I4I4I4I4i4i4i4", 395, 0, player, type, x << 16, y << 16, z << 16)` |
| Make a player another's ally, or no longer | `string.pack("<I4I4I4I4I4", 65536, 0, from, to, allied)`. *allied* is 1 or 0. It says how *from* treats *to*: send it both ways for an alliance |
| Set off a weapon's explosion at a place | `string.pack("<I4I4I4i4i4i4", 265, 0, weapon, x << 16, y << 16, z << 16)` |

A change to a unit names it by its place in btm's memory, which no function gives yet ([#427](https://github.com/ozgb/btm/issues/427)). So a script can't move, heal, kill or give orders to a unit that is there.

All the numbers follow, to look one up. What each change does is in its module's spec, under `Apply`. Most of them are btm's own housekeeping: a match script that sends one can break the match. Never send `PLAYERS_SET_CONTROL` or `PLAYERS_SET_VIEW`, which say who is playing on this computer.

A field takes 4 bytes, in this order, after the number itself; `[3]` is three fields and `(32 bytes)` a text.

<!-- changes: made by tools/modding_reference.py -->
| Number | Change | Fields |
| --- | --- | --- |
| 0 | `ECONOMY_RESET` | player, unit |
| 1 | `ECONOMY_LOAD` | player, unit, account.energy.make, account.energy.use, account.energy.usePaid, account.energy.stall, account.energy.makePrev, account.energy.usePrev, account.metal.make, account.metal.use, account.metal.usePaid, account.metal.stall, account.metal.makePrev, account.metal.usePrev |
| 2 | `ECONOMY_REQUEST` | player, unit, resources, energy, metal |
| 3 | `ECONOMY_SPEND` | player, unit, resources, energy, metal |
| 4 | `ECONOMY_INCOME` | player, unit, resources, energy, metal |
| 32 | `FEATURES_PLACE` | x, z, feature, flags, owner, pos[3], rot[3] |
| 33 | `FEATURES_REMOVE` | x, z, force |
| 34 | `FEATURES_DAMAGE` | x, z, weapon |
| 35 | `FEATURES_RECLAIM` | unit, pos[3] |
| 36 | `FEATURES_REMOVE_ALL` |  |
| 64 | `WIND_METEORS_ENABLE` |  |
| 65 | `WIND_METEORS_DISABLE` |  |
| 66 | `WIND_METEORS_PARAMS` | params.weapon (32 bytes), params.radius, params.density, params.duration, params.interval |
| 67 | `WIND_METEORS_START` |  |
| 68 | `WIND_METEORS_LIMITS` | min, max |
| 69 | `WIND_METEORS_RESET` |  |
| 96 | `TARGETING_SET_UNIT` | unit, weapon, target |
| 97 | `TARGETING_SET_POS` | unit, weapon, pos[3] |
| 98 | `TARGETING_CLEAR` | unit, weapon |
| 99 | `TARGETING_RESET` | unit, weapon |
| 100 | `TARGETING_LOAD` | unit, weapon, xOrUnit, zOrSentinel |
| 128 | `LOS_RADAR_UPDATE_UNIT` | unit |
| 129 | `LOS_RADAR_REMOVE_UNIT` | unit |
| 130 | `LOS_RADAR_REVEAL_UNIT` | unit |
| 131 | `LOS_RADAR_ADD_EYEBALL` | pos[3], sightDistance, eyeHeight, lifetime |
| 132 | `LOS_RADAR_CELL_HEIGHTS` | cell[2], size[2] |
| 133 | `LOS_RADAR_RECALCULATE` | reset |
| 134 | `LOS_RADAR_SHARE_MAPPING` | player |
| 135 | `LOS_RADAR_SHARE_RADAR` | player |
| 136 | `LOS_RADAR_SHARE_MAP` | from, to |
| 137 | `LOS_RADAR_SIGHT_RESET` | unit |
| 138 | `LOS_RADAR_SIGHT_LOAD` | unit, cell, frameIdx |
| 139 | `LOS_RADAR_SET_MODE` | clear, set |
| 160 | `MAP_ADD_UNIT` | unit |
| 161 | `MAP_REMOVE_UNIT` | unit |
| 162 | `MAP_CLEAR_UNIT` | unit |
| 163 | `MAP_RECLAIM_FOOTPRINT` | unit |
| 164 | `MAP_SET_YARD` | unit, open |
| 165 | `MAP_BUCKET_UNLINK` | unit |
| 166 | `MAP_BUCKET_PREPEND` | unit |
| 168 | `MAP_PASS_MAPS` | unit, cell[2], size[2] |
| 169 | `MAP_LOAD_PATH_LOCK_STAMP` | unit, stamp |
| 170 | `MAP_SET_SEA_LEVEL` | unit, level |
| 171 | `MAP_SET_EDGE` | unit, x, z |
| 192 | `PLAYERS_GIVE_UNIT` | unit, player, record.present, record.hitPoints, record.buildPercent, record.angles[3], record.stockpiles[3] |
| 193 | `PLAYERS_KILL_UNITS` | unit, player |
| 194 | `PLAYERS_UNIT_CREATED` | unit |
| 195 | `PLAYERS_UNIT_DIED` | unit |
| 196 | `PLAYERS_TRANSFER` | unit, from, to, resource, amount, announce |
| 197 | `PLAYERS_SET_STORE` | unit, player, resource, add, amount |
| 198 | `PLAYERS_SET_TYPE` | unit, player, type |
| 199 | `PLAYERS_END_GAME` | unit, victory |
| 200 | `PLAYERS_DEACTIVATE_CONDITIONS` | unit |
| 201 | `PLAYERS_SET_CHEATS` | unit, clear, set |
| 202 | `PLAYERS_LEAVE_GAME` | unit |
| 203 | `PLAYERS_SET_CONTROL` | unit, player |
| 204 | `PLAYERS_SET_VIEW` | unit, player |
| 205 | `PLAYERS_COMPACT_RANKS` | unit |
| 206 | `PLAYERS_SET_WATCHING` | unit, player, watching |
| 224 | `AI_REACT_TO_ATTACK` | unit, attacker, damage |
| 226 | `AI_SET_SQUAD` | unit, squad |
| 227 | `AI_PLAN` | unit, difficulties |
| 228 | `AI_WEIGHT` | unit, scale, fix, types[16] |
| 229 | `AI_LIMIT` | unit, limit, fix, types[16] |
| 230 | `AI_RELOAD_PROFILES` | unit |
| 256 | `WEAPONS_DAMAGE` | unit, source, amount, damageKind, direction |
| 257 | `WEAPONS_REMOTE_DAMAGE` | unit, source, amount, damageKind, direction |
| 258 | `WEAPONS_DETONATE` | unit, selfDestruct |
| 259 | `WEAPONS_RELEASE` | unit, weapon |
| 260 | `WEAPONS_CLAIM` | unit, weapon |
| 261 | `WEAPONS_INIT_SLOTS` | unit |
| 262 | `WEAPONS_REMOVE_PROJECTILES` | unit |
| 263 | `WEAPONS_AIM_DONE` | unit, callback, result |
| 264 | `WEAPONS_EXPLODE_PIECE` | unit, piece, flags |
| 265 | `WEAPONS_AREA_DAMAGE` | unit, weapon, pos[3] |
| 266 | `WEAPONS_SPAWN` | unit, weapon, pos[3], vel[3], announce |
| 267 | `WEAPONS_SET_STOCKPILES` | unit, stockpiles[3] |
| 269 | `WEAPONS_ADD_STOCKPILE` | unit, weapon |
| 288 | `ORDERS_ADD` | unit, type, queue, target, hasPos, pos[3], params[2] |
| 289 | `ORDERS_QUEUE_BUILD` | unit, count, name (32 bytes) |
| 290 | `ORDERS_STOP` | unit, all |
| 291 | `ORDERS_BE_CARRIED` | unit |
| 292 | `ORDERS_STATUS_FLAGS` | unit, order, flags |
| 293 | `ORDERS_ATTACKED` | unit, attacker |
| 294 | `ORDERS_PARALYZE` | unit, ticks |
| 295 | `ORDERS_COMMAND` | unit, type, queue, target, hasPos, pos[3], params[2] |
| 296 | `ORDERS_CANCEL` | unit, type |
| 320 | `MOVEMENT_NEW` | unit |
| 321 | `MOVEMENT_DESTROY` | unit |
| 322 | `MOVEMENT_LOAD` | unit, state.velocity[3], state.smoothedAcceleration[3], state.speed, state.turn, state.mode, state.flag |
| 323 | `MOVEMENT_SET_MODE` | unit, mode |
| 324 | `MOVEMENT_SET_SPEED` | unit, speed |
| 326 | `MOVEMENT_SET_TARGET` | unit, target |
| 327 | `MOVEMENT_DESTROY_TARGET` | unit, target |
| 328 | `MOVEMENT_SET_FLIGHT_MODE` | unit, mode |
| 329 | `MOVEMENT_SET_ALTITUDE` | unit, target, value |
| 330 | `MOVEMENT_SET_APPROACH_RADIUS` | unit, target, value |
| 331 | `MOVEMENT_SET_HEADING` | unit, target, value |
| 352 | `UNITS_SET_STATE_BITS` | unit, mask, set |
| 353 | `UNITS_SET_FLAGS` | unit, clear, set |
| 354 | `UNITS_SET_NET_DIRTY` | unit, clear, set |
| 355 | `UNITS_SET_WORK_TIME` | unit, until |
| 356 | `UNITS_SET_POSITION` | unit, pos[3], mode |
| 357 | `UNITS_ATTACH_TO_PIECE` | unit, target, piece, mode |
| 358 | `UNITS_FINISH_CONSTRUCTION` | unit, builder |
| 359 | `UNITS_BUILD_DECAY` | unit, ticks |
| 360 | `UNITS_REPAIR` | unit, builder, amount |
| 361 | `UNITS_UNLINK` | unit, ref |
| 362 | `UNITS_SET_STANCE` | unit, fields, moveOrder, fireOrder, group |
| 363 | `UNITS_SET_ANGLES` | unit, fields, bank, heading, pitch |
| 364 | `UNITS_SET_BUILD_STATE` | unit, buildLeft, health |
| 365 | `UNITS_TURN` | unit, delta |
| 366 | `UNITS_MOVE` | unit, pos[3] |
| 367 | `UNITS_CHANGE_CELL` | unit, pos[3], cell[2], mode |
| 384 | `UNITS_SET_MOVED` | unit, moved |
| 385 | `UNITS_SFX_OCCUPY` | unit |
| 386 | `UNITS_SCRIPT_VALUE` | unit, which, value |
| 387 | `UNITS_NOTIFY_REFS` | unit, event |
| 388 | `UNITS_ATTACKED_SPEECH` | unit |
| 389 | `UNITS_MARK_DAMAGED` | unit |
| 390 | `UNITS_DAMAGE_RECORD` | unit, damageKind, attacker |
| 391 | `UNITS_SET_HEALTH` | unit, health, dying |
| 392 | `UNITS_KILL` | unit, selfDestruct |
| 393 | `UNITS_SEND` | unit, player |
| 394 | `UNITS_CAPTURE` | unit, player, present, hitPoints, buildPercent, angles[3], stockpiles[3] |
| 395 | `UNITS_CREATE` | unit, player, type, pos[3] |
| 396 | `UNITS_KILL_ALL` | unit |
| 397 | `UNITS_RELOAD_TYPE` | unit, type |
| 398 | `UNITS_FORGET_ATTACKER` | unit |
| 416 | `SCRIPTS_START` | unit, form, index, name (32 bytes), callback, update, count, args[4] |
| 417 | `SCRIPTS_DETACH_PIECE` | unit, piece, pose |
| 418 | `SCRIPTS_FREE_STATE` | unit, state, feature |
| 419 | `SCRIPTS_INIT_STATE` | unit, state, feature |
| 448 | `PATHFINDING_SET_SEARCH` | steps, hasScale, scale |
| 65536 | `PLAYERS_SET_ALLIED` | unit, from, to, allied |
| 65537 | `WEAPONS_SET_PROJECTILE` | unit, shot, what, x, y, z, vx, vy, vz, target, tx, ty, tz, ticks, owner |
| 65538 | `WEAPONS_END_PROJECTILE` | unit, shot, explode |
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
| `require(name)` | The value of a [library](modding.md#sharing-code-between-scripts-and-mods) of the mod. The first call runs it |
| `Client.on(name, fn)` | Has *fn* called for a [callback](#client-scripts-callbacks) |
| `Client.setting(n)` | The value of the mod's *n*th setting, as `Mod.setting` gives it |
| `Client.log(text)` | Writes a line in the terminal that btm was started from |
| `Client.held(key)` | Whether a key is held down |
| `Client.tick()`, `Client.time()` | The match's tick, and milliseconds since the match began on this screen |
| `Client.startTick`, `Client.late` | The tick the script started at, and whether that was after the match's start. Values, not functions |
| `Client.file(path)` | The bytes of a file of the game or of a mod, or `nil` |
| `Client.save(text)`, `Client.saved()` | Keeps one text for the mod on this computer, up to 1 MiB, also for later matches; and gives it back, or `nil`. `string.pack` makes a text of numbers. `Client.save` gives `false` when the text isn't kept |
| `Client.sound(path, volume[, x, z])` | Plays a WAV file of the mod, a `data` part with `"synced": false`. *volume* is 0 to 1; with a place it is heard from there. Gives the sound's number, or `nil` when it isn't played |
| `Client.soundStop(sound)` | Ends a sound of the mod by its number |
| `Client.soundRule(name[, play[, gap]])` | [Silences, replaces or thins out](#sounds-messages-and-walls-of-the-game) a sound of the game |
| `Client.textRule(text[, replacement])` | [Writes another text](#sounds-messages-and-walls-of-the-game) in place of a message of the game |
| `View.units(columns)` | The units the player sees. Columns: `id`, `type`, `owner`, `x`, `y`, `z`, `heading`, `pitch`, `bank`, `moving`, `flying`, `speed`, `health`, `kills`, `own`, `allied`, `selectable`, `building`, `built`, `group`, `order`. `speed` is in pixels a second, and `built` is 1000 for a finished unit |
| `View.contacts(columns)` | What radar and sonar show and the player doesn't see. Columns: `id`, `owner`, `x`, `y`, `z`, `sonar` |
| `View.projectiles(columns)` | The shots in sight. Columns: `weapon`, `x`, `y`, `z`, `kind`, `startX`, `startY`, `startZ`, `startSeen`, `tick`, `color`, `own`. Without `startSeen` the start is the shot's own place |
| `View.explosions(columns)` | The explosions in sight. Columns: `id`, `x`, `y`, `z`, `frame`, `size`, `splash`. An `id` you haven't seen is a new explosion |
| `View.features(columns)` | Trees, rocks, wrecks and the like, where the player has been. Columns: `type`, `cx`, `cz`, `x`, `y`, `z`, `seen` |
| `View.orders(unit, columns)` | The orders of an own unit. Columns: `kind`, `type`, `target`, `x`, `y`, `z` |
| `View.players(columns)` | The players; the metal and energy of others are 0. Columns: `index`, `color`, `allied`, `metal`, `energy` |
| `View.player()` | The player's own number |
| `View.wind()` | The wind now: speed, strength from 0 to 1, and x and z, the direction smoke drifts in: four results. A wind generator makes strength times its `windgenerator` |
| `View.result()` | `"won"` or `"lost"` once the match is over, else `nil` |
| `View.sight(x, z)`, `View.sightGrid()` | 0 for a place never seen, 1 seen before, 2 in sight; and the same for the whole map as a string of bytes |
| `Map.size()` | The map's width and height in cells, and the height of the water: three results |
| `Map.lava()` | Whether the map's water is lava |
| `Map.windRange()` | The map's least and greatest wind speed: two results |
| `Map.tidal()` | The map's tidal strength. A tidal generator makes it times its `tidalgenerator` |
| `Map.height(x, z)` | The height of the ground at a place |
| `Map.metal(cx, cz, w, h)` | The metal in each cell of a rectangle, as a string of bytes |
| `UnitDefs[type]` | A unit type. Fields: `custom`, `name`, `unitname`, `description`, `side`, `footprintX`, `footprintZ`, `energy`, `metal`, `health`, `builder`, `flying`, `mobile`, `canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `needsGeothermal` (built only on a geothermal vent), `modelHeight`, `modelWidth`, `modelLength`, `buildRange`, `extractsMetal`, `radar`, `sonar`, `radarJammer`, `sonarJammer`, `cloakDistance`, `sight`, `weapons`, `categories` |
| `WeaponDefs[weapon]` | A weapon. Fields: `custom`, `name`, `range`, `coverage`, `area`, `reload`, `kind`, `damage`, `velocity`, `shake`, `ballistic`, `startSmoke`, `targetable`, `interceptor` |
| `FeatureDefs[type]` | A tree, rock or wreck. Fields: `name`, `category`, `height`, `model`, `flammable`, `footprintX`, `footprintZ`, `metal`, `energy`, `reclaimable`, `indestructible`, `geothermal` |
| `UI.state()` | What the player's screen shows now. Fields: `pointerX`, `pointerY`, `left`, `right`, `shift`, `ctrl`, `alt`, `screenW`, `screenH`, `viewX`, `viewY`, `viewW`, `viewH`, `scrollX`, `scrollZ`, `mode`, `buildType`, `hover`, `hoverFeature`, `x`, `y`, `z`, `siteX`, `siteZ`, `siteValid`, `scale`, `zoom`, `screenX`, `screenY`, `covered`, `rightClick`, `dialog`, `typing`, `minimap`, `box` |
| `UI.selection()`, `UI.select(units)` | The selected units, and selects others |
| `UI.camera(x, z)` | Moves the view. *z* is the place's z less half its y |
| `UI.mode(mode[, type])` | Picks an order, or a building to place: 1 none, 2 move, 3 attack, 4 D-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 12 reclaim, 13 capture, 14 build |
| `UI.toScreen(x, y, z)` | Where a place of the map is on the screen: two results |
| `UI.scale(s)`, `UI.zoom(z[, x, y])` | The size of the panels, and of the battle view |
| `UI.keepMapFeatures(on)` | Keeps the map's own [dragon's teeth and walls](#sounds-messages-and-walls-of-the-game) on the screen out of sight |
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
| `Draw.playerColor(player, red, green, blue)`, `Draw.playerColor(player)` | Shows a player in any colour, each part from 0 to 255, and gives that up. It draws nothing, and can be called at any time |
| `Draw.rgb(color)` | Draws nothing: the red, green and blue of a colour, three results from 0 to 1 |
| `Draw.nano(colors)` | The colours of the nano spray |
| `Image.pcx(path[, transparent])`, `Image.gaf(path, entry, frame)` | A picture from a file of the game or a mod, or `nil` |
| `Image.pixels(w, h, bytes[, transparent])` | A picture from colour numbers, row by row |
| `Image.map(w, h[, fog])`, `Image.refresh(image)` | A picture of the whole map, and the newest fog in it |
| `Image.recolor(image, from, to)` | A copy with one colour changed |
| `Image.size(image)`, `Image.free(image)` | A picture's width and height, and gives it up |
| `Shader.send(name, bytes)` | Gives one of the mod's [shaders](#shaders) up to 256 values for the next frame, four floats each: `string.pack("<ffff", x, z, radius, strength)`. Send them again for each frame |
| `Shader.state(name)` | What became of a shader: `"on"`, `"off"`, `"waiting"`, `"unavailable"`, `"failed"` or `"slow"` |

## Sounds, messages and walls of the game

A rule is set once, such as at the script's start, and no script runs for each sound or message. With two mods' rules for the same sound or text, the one of the mod later in the list wins. A mod's rules end with the mod and with the match.

`Client.soundRule(name, play, gap)`: *name* is the sound's, as the game's files name it, without `.wav`: a name of `gamedata/allsound.tdf`, a weapon's sound, or a file that a unit's category names in `gamedata/sound.tdf`. *play* is `false` for silence, `true` for the sound itself, or another sound's name; with no *play* the rule is gone. With a *gap*, in ticks (30 to a second), the sound isn't played again while the game keeps asking for it: only after *gap* ticks without a request. To change a sound for everyone who plays your mod, without a script, put a file of the same name in a `data` part.

`Client.textRule(text, replacement)`: *text* is a whole line of the message log, or what follows the name in a unit's line `Name: text`. A *replacement* of `""` shows no line.

`UI.keepMapFeatures(true)`: the dragon's teeth and fortification walls that the map itself has stay on the screen where they are out of sight, as trees do. Ones that players built don't, and one that you haven't seen destroyed still looks as if it stands. A match loaded from a saved game has none.

```lua
-- the "working" line of a builder that reclaims a tree comes every second: play it once
Client.soundRule("nanlath1", true, 45)
Client.textRule("Ressurection failed", "Resurrection failed")
UI.keepMapFeatures(true)

local said = false
Client.on("frame", function()
  if not said and View.result() == "won" then
    said = true
    -- a data part of the mod with "synced": false; it plays on after the match
    Client.sound("sounds/complete.wav", 1)
  end
end)
```

## Shaders

A `shader` part is a WGSL file with a function `fn effect(at: vec2<f32>) -> vec3<f32>`. It gives the new colour of each place of the battle view, before the panels are drawn. [The user guide](../USER_GUIDE.md#shaders) has the manifest and a small example, and [client-lua.md](../specs/client-lua.md), section 4.16, the exact rules.

A place is in pixels of the map from the view's top left corner. Colours go from 0 to 1. The names below are there without a declaration, and a mod's own names must not start with `btm_`.

| Name | What it is |
| --- | --- |
| `btm_world(at)` | The colour of the world at a place: a `vec3<f32>`, with the fog on it |
| `btm_height(at)` | How high what shows there is: the ground, or a unit, shot, tree or explosion in sight. 0 where it is black |
| `btm_view.camera` | The place of the view's corner on the map: a `vec2<f32>`. Add it to *at* for a pattern that stays on the ground |
| `btm_view.size` | The size of the view |
| `btm_view.time` | The match's time in seconds. It stands still in a pause |
| `btm_view.sea` | The height of the water |
| `btm_view.scale` | How many pixels are drawn for each pixel of the map, each way |
| `btm_setting(n)` | The value of the mod's *n*th setting, as `Client.setting` gives it: an `i32` |
| `btm_count()` | How many values the script gave with `Shader.send` for this frame: an `i32` |
| `btm_data(i)` | One of them, from 0: a `vec4<f32>` |
