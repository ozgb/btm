# Mod reference

Everything a mod's scripts can call, each hook, and each change a match script can send. The [mod guide](modding.md) shows how to use them.

`tools/modding_reference.py` checks this page against btm's code, so a function, field or hook can't be missing from it. The exact rules are in [lua.md](../specs/lua.md), [lua-read.md](../specs/lua-read.md), [hooks.md](../specs/hooks.md) and [client-lua.md](../specs/client-lua.md).

- [Match scripts: functions](#match-scripts-functions)
- [Match scripts: fields](#match-scripts-fields)
- [Match scripts: hooks](#match-scripts-hooks)
- [Match scripts: changes](#match-scripts-changes)
- [Client scripts: callbacks](#client-scripts-callbacks)
- [Client scripts: functions](#client-scripts-functions)
- [Lines in the chat](#lines-in-the-chat)
- [Looks of units and features](#looks-of-units-and-features)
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
| `Mod.change(name[, fields])` | Asks for a [change](#match-scripts-changes), such as `Mod.change("UNITS_KILL", {unit = unit, selfDestruct = false})`. Gives a ticket, or `nil` when the mod has asked for 1024 in this tick. Stops with an error that says what is wrong, such as a field that is missing. Only inside a hook's function |
| `Mod.send(bytes)` | The same with the bytes of the change, made with `string.pack`. Gives `nil` for whatever is wrong |
| `Mod.outcome(ticket)` | What became of a change: 1 done, 0 refused, 2 still waiting, -1 no such ticket. The answer is there in a later call, not in the one that sent it |
| `Mod.log(text)` | Writes a line in the terminal that btm was started from, with the mod's name and the tick. While the script loads and inside a hook's function. A line has at most 1024 bytes, and a mod at most 100 lines in a tick. It gives nothing back |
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
| `Read.unit(unit, field, ...)` | Any [field](#match-scripts-fields) of a unit, by its name: `Read.unit(unit, "speed", "owner")` gives two results |
| `Read.slot(unit, slot, field, ...)` | A field of a unit's weapon slot, 0 to 2 |
| `Read.order(unit, n, field, ...)` | A field of a unit's *n*th order. 1 is the one it carries out now, and past the last you get `nil` |
| `Read.piece(unit, piece, field, ...)` | A field of a piece of a unit's model, by the piece's number or name |
| `Read.shot(shot, field, ...)` | A field of a shot in the air, 0 to 299. A shot's number changes when an earlier shot ends, so don't keep it for the next tick |
| `Read.unitType(type, field, ...)`, `Read.weapon(weapon, field, ...)`, `Read.featureType(type, field, ...)` | A field of a unit type, of a weapon, and of a type of tree, rock or wreck: mostly the keys of its file |
| `Read.player(player, field, ...)` | A field of a player |
| `Read.game(field, ...)` | A field of the match |
| `Read.cell(cx, cz, field, ...)` | A field of a cell of the map, by its column and row, from 0 |
| `Read.feature(cx, cz, field, ...)` | A field of the tree, rock or wreck on a cell. It is the same for each cell that it covers |
| `Read.units(fields[, player])` | Fields of all units at once, or of one player's: a list of the units, then one list for each field. `false` stands for `nil` in them |
| `Read.shots(fields)` | The same for the shots in the air |
| `Read.features(cx0, cz0, cx1, cz1[, type])` | The features in a rectangle of cells: three lists, of their columns, rows and types |
| `Feature.name(type)`, `Feature.find(name)` | A feature type's name, and the type with a name |

The functions of `Unit` give `nil` when there is no unit with that number, and stop with an error for something that can't be a unit's number.

## Match scripts: fields

What the functions of `Read` can give, one table for each.

- There is no field for what differs between the computers of a match, such as what a player has selected. A name that isn't here stops the call with an error.
- For something that isn't there, such as a unit that is gone, each field is `nil`. A number that nothing could have is an error.
- A field that names a unit, a type or a weapon gives its number, or `nil` for none.
- Places and speeds have their fraction: `100.5` is half a pixel past 100.
- **(trial)** marks a name that may still change. The others stay.
- Name all the fields you want in one call. For every unit, `Read.units({"x", "z"})` is about twice as fast as a `Read.unit` for each.

<!-- fields: a made table -->

### Read.unit

| Field | What it is |
| --- | --- |
| `type` | its unit type |
| `owner` | the number of the player it belongs to |
| `x` | its place from the map's west edge, in world pixels |
| `y` | its height, in world pixels |
| `z` | its place from the map's north edge, in world pixels |
| `heading` | the way it faces, 0 to 65535 for a full turn |
| `pitch` | its lean forward or back, 65536 to a full turn |
| `bank` | its lean to a side, 65536 to a full turn |
| `speed` | its speed, in world pixels a tick; `nil` for a unit that can't move |
| `velocityX` | its movement along x, in world pixels a tick; `nil` for a unit that can't move |
| `velocityY` | the same along y |
| `velocityZ` | the same along z |
| `health` | its health; its type's `health` is the most it can have |
| `kills` | the units it has killed |
| `building` | whether it is under construction |
| `buildLeft` | the part of it still to build, from 1.0 down to 0.0 |
| `alive` | whether it is alive |
| `dying` | whether its next update kills it |
| `structure` | whether it is a building |
| `armed` | whether it is armed |
| `flying` | whether it is in the air now |
| `selectable` | whether a player can select it |
| `active` | whether it is switched on |
| `armored` | whether its type's `damageModifier` scales the damage it takes now |
| `cloaked` | whether it is cloaked now |
| `cloakOrder` | whether it is ordered to cloak |
| `working` (trial) | whether it is building something |
| `moveOrder` | its movement stance: 0 hold position, 1 maneuver, 2 roam |
| `fireOrder` | its fire stance: 0 hold fire, 1 return fire, 2 fire at will |
| `cellX` | the column of the north-west cell of its footprint |
| `cellZ` | the row of the same cell |
| `footprintX` | how many columns of cells its footprint has |
| `footprintZ` | how many rows of cells its footprint has |
| `carrier` | the unit that carries it |
| `carrierPiece` (trial) | the piece of its carrier that it hangs on |
| `cargo` | the first unit it carries |
| `nextUnit` | of a carried unit, the next one its carrier carries; of any other, the next one in the same square of the unit grid (`Read.cell`'s `firstUnit` is the first) |
| `attacker` | the unit that last damaged it |
| `attackerOwner` (trial) | the player whose unit last damaged it |
| `damageKind` (trial) | the `damageKind` of the last damage it took |
| `damagedTimer` (trial) | how many more ticks it counts as just damaged: 240 after a hit, then down to 0 |
| `cloakTick` (trial) | the tick until which an enemy that came near keeps it from cloaking |
| `metalYield` (trial) | the metal its place gives it, when its type extracts metal |
| `buildStance` (trial) | whether its script has it ready to build (unit value 5) |
| `busy` (trial) | whether its script has it busy (unit value 6) |
| `yardOpen` | whether its yard is open (unit value 18) |
| `group` (trial) | the squad a computer player has it in, 0 for none yet |

### Read.slot

| Field | What it is |
| --- | --- |
| `weapon` | its weapon |
| `reload` | the ticks left of its reload, 0 when it is ready |
| `stockpile` | the shots it has in stock |
| `target` | the unit it aims at; `nil` for none and for a place |
| `targetX` | the x of the place it aims at, in world pixels; `nil` when it aims at a unit or at nothing |
| `targetZ` | the z of the same place |
| `heading` (trial) | the heading of its last aim or shot, 65536 to a full turn: a turret's aim counts from its unit's `heading`, and after it fires, as for any other weapon, from where `heading` 0 is |
| `pitch` (trial) | the pitch of its last aim, 65536 to a full turn |

### Read.order

| Field | What it is |
| --- | --- |
| `kind` | its kind, a number of the order type table |
| `name` | its kind's name, such as `Move_Ground`; empty for kind 0 |
| `target` | the unit it is about |
| `x` | the place it is about, in world pixels; 0.0 when it has none |
| `y` | the height of the same place |
| `z` | the z of the same place |
| `type` | the unit type it builds; `nil` when it builds none |
| `count` (trial) | how many a factory's build order still has to build; `nil` for any other order |
| `state` (trial) | how far it has come, a number that means something else for each kind |
| `created` (trial) | the tick it was given |

### Read.shot

| Field | What it is |
| --- | --- |
| `weapon` | its weapon |
| `owner` | the player whose unit fired it |
| `attacker` | the unit that fired it |
| `x` | its place from the map's west edge, in world pixels |
| `y` | its height, in world pixels |
| `z` | its place from the map's north edge, in world pixels |
| `targetX` | the place it is aimed at, in world pixels |
| `targetY` | the height of the same place |
| `targetZ` | the z of the same place |
| `target` | the unit it follows or was aimed at |
| `startX` | the place it was fired from, in world pixels |
| `startY` | the height of the same place |
| `startZ` | the z of the same place |
| `velocityX` (trial) | its movement along x, in world pixels a tick |
| `velocityY` (trial) | the same along y |
| `velocityZ` (trial) | the same along z |
| `speed` | its speed, in world pixels a tick |
| `heading` (trial) | the way it points, 0 to 65535 for a full turn |
| `pitch` (trial) | how far it points up or down, 65536 to a full turn |
| `fireTick` (trial) | the tick it was fired; of a burst that still fires, the tick of its last shot |
| `endTick` (trial) | the tick its flight ends, or its engine stops |

### Read.unitType

| Field | What it is |
| --- | --- |
| `name` | the name players see |
| `unitname` | its internal name, such as `ARMCOM` |
| `description` | its description |
| `side` | its side, such as `ARM` |
| `footprintX` | how many columns of cells its footprint has |
| `footprintZ` | how many rows of cells its footprint has |
| `health` | the health of a new unit (`maxdamage`) |
| `energy` | the energy to build one |
| `metal` | the metal to build one |
| `buildTime` | the work to build one |
| `workerTime` | the work it does in a second as a builder |
| `buildRange` | how far from itself it builds, in world pixels (`builddistance`) |
| `builds` | a list of the unit types it can build, empty for none |
| `healTime` (trial) | its `healtime` |
| `maxSpeed` | its top speed, in world pixels a tick (`maxvelocity`) |
| `acceleration` | the speed it gains in a tick |
| `brakeRate` | the speed it loses in a tick when it brakes |
| `turnRate` | how far it turns in a tick, 65536 to a full turn |
| `moveRate1` (trial) | the speed above which its script gets `MoveRate2` |
| `moveRate2` (trial) | the speed above which its script gets `MoveRate3` |
| `bankScale` (trial) | its `bankscale` |
| `pitchScale` (trial) | its `pitchscale` |
| `cruiseAltitude` | how high it flies, in world pixels (`cruisealt`) |
| `maxSlope` | the steepest ground it stands or is built on |
| `maxWaterSlope` | the same under water |
| `minWaterDepth` | the shallowest water it can be in |
| `maxWaterDepth` | the deepest water it can be in |
| `waterline` | how deep it lies in the water |
| `sight` | how far it sees, in world pixels (`sightdistance`) |
| `radar` | the range of its radar, in world pixels |
| `sonar` | the range of its sonar |
| `radarJammer` | the range of its radar jammer |
| `sonarJammer` | the range of its sonar jammer |
| `energyMake` | the energy it makes |
| `energyUse` | the energy it uses while switched on; below 0 it makes energy |
| `metalMake` | the metal it makes |
| `makesMetal` | the metal it makes from energy |
| `extractsMetal` | the share of the ground's metal it extracts, 0.0 for none |
| `windGenerator` | the most energy it makes from the wind |
| `tidalGenerator` | what it makes of the tide |
| `energyStorage` | the energy it stores |
| `metalStorage` | the metal it stores |
| `cloakCost` | the energy it uses while cloaked and still |
| `cloakCostMoving` | the energy it uses while cloaked and moving |
| `cloakDistance` | how near an enemy uncloaks it, in world pixels |
| `weapon1` | its first weapon |
| `weapon2` | its second weapon |
| `weapon3` | its third weapon |
| `explodeAs` | the weapon it dies with |
| `selfDestructAs` | the weapon it destroys itself with |
| `selfDestructTime` | the seconds of its self-destruct countdown |
| `damageModifier` | the part of the damage it takes while armored |
| `corpse` | the feature type it leaves behind |
| `transportCapacity` | how many units it can carry |
| `transportSize` | the largest footprint it can carry (`transportsize`) |
| `maneuverLeash` (trial) | how far it chases from its post, in world pixels (`maneuverleashlength`) |
| `attackRun` (trial) | its `attackrunlength`, in world pixels |
| `kamikazeDistance` (trial) | how near its target it blows itself up, in world pixels |
| `buildAngle` (trial) | how far the heading of a new one varies, 65536 to a full turn |
| `defaultOrder` (trial) | the kind of the order it has when it has no other (`defaultmissiontype`) |
| `sizeX` (trial) | the width of its footprint, in world pixels |
| `sizeY` (trial) | the height of its model, in world pixels |
| `sizeZ` (trial) | the depth of its footprint, in world pixels |
| `radius` (trial) | a third of `sizeX` and `sizeZ` together, the size the game takes it for |
| `mobile` | whether it can move (`bmcode`) |
| `moveOrder` | the movement stance of a new one (`standingmoveorder`) |
| `fireOrder` | the fire stance of a new one (`standingfireorder`) |
| `startsCloaked` | whether a new one is cloaked (`init_cloaked`) |
| `builder` | whether it builds |
| `stealth` | whether radar and sonar miss it |
| `airBase` | whether aircraft land on it for repair (`isairbase`) |
| `targetingUpgrade` | whether it lets units shoot at radar contacts (`istargetingupgrade`) |
| `flying` | whether it is an aircraft (`canfly`) |
| `hover` | whether it moves over water as over land (`canhover`) |
| `teleporter` | whether it teleports units |
| `hideDamage` | whether other players are not shown its health |
| `shootMe` (trial) | whether a person's units pick it as a target by themselves, as a computer player's do (`shootme`) |
| `armoredState` | whether it has an armored state |
| `activateWhenBuilt` | whether a new one is switched on |
| `floater` | whether it stays on the water's surface |
| `upright` | whether it stays upright on a slope |
| `amphibious` | whether it moves on land and under water |
| `isFeature` | whether a built one turns into its corpse at once |
| `immuneToParalyzer` | whether a paralyzer does nothing to it |
| `hoverAttack` | whether an aircraft attacks while it hovers |
| `kamikaze` | whether it attacks by blowing itself up |
| `antiWeapons` | whether it shoots down weapons |
| `digger` (trial) | whether part of it lies in the ground |
| `onOffable` | whether a player can switch it on and off |
| `canStop` | whether it takes a stop order |
| `canAttack` | whether it takes an attack order |
| `canGuard` | whether it takes a guard order |
| `canPatrol` | whether it takes a patrol order |
| `canMove` | whether it takes a move order |
| `canLoad` | whether it loads other units |
| `canReclaim` | whether it reclaims (`canreclamate`) |
| `canResurrect` | whether it resurrects wrecks |
| `canCapture` | whether it captures units |
| `canCloak` | whether it can cloak: its `cloakCost` is above 0.0 |
| `canDgun` | whether it has a special weapon fired by an order of its own (`candgun`) |
| `commander` | whether it is a commander |
| `cantBeTransported` | whether no unit can carry it |

### Read.weapon

| Field | What it is |
| --- | --- |
| `name` | its name, such as `ARM_LASER` |
| `description` | the name players see (its `name` key) |
| `range` | its range, in world pixels |
| `coverage` | how far an interceptor protects, in world pixels |
| `reload` | the ticks of its reload |
| `damage` | its damage to a unit type that its file doesn't name (`default`) |
| `area` | the width of its explosion, in world pixels |
| `edgeDamage` | the part of its damage at the explosion's edge (`edgeeffectiveness`) |
| `energyPerShot` | the energy a shot costs |
| `metalPerShot` | the metal a shot costs |
| `speed` | the top speed of a shot, in world pixels a tick (`weaponvelocity`) |
| `startSpeed` | the speed a shot starts with, in world pixels a tick |
| `acceleration` | the speed a shot gains in a tick |
| `turnRate` | how far a guided shot turns in a tick, 65536 to a full turn |
| `burst` | the shots of a burst |
| `burstRate` | the ticks between the shots of a burst |
| `spray` | how far the shots of a burst spread, 65536 to a full turn (`sprayangle`) |
| `duration` | the ticks a beam lasts |
| `lifetime` | the ticks a shot lives (`weapontimer`) |
| `randomDecay` (trial) | how far the lifetime of a burst's shots varies, in ticks |
| `flightTime` (trial) | the ticks of a two-phase shot's second phase |
| `accuracy` | how far a shot may miss, 65536 to a full turn |
| `tolerance` | how far off its aim it still fires, 65536 to a full turn |
| `pitchTolerance` | the same for the pitch alone; 0 takes `tolerance` |
| `minPitch` (trial) | the lowest its barrel points, in radians (`minbarrelangle`) |
| `fireStarter` | how likely it sets a feature on fire, in percent |
| `lineOfSight` | whether its shot flies straight (`lineofsight`) |
| `ballistic` | whether its shot flies in an arc |
| `beam` | whether it is a beam (`beamweapon`) |
| `vlaunch` | whether its shot starts straight up |
| `meteor` (trial) | whether it is a meteor |
| `noRadar` | whether radar doesn't show its shot |
| `paralyzer` | whether it paralyzes instead of damaging |
| `dropped` | whether it is a bomb |
| `guided` | whether its shot steers (`guidance`) |
| `tracks` | whether its shot follows its target |
| `unitsOnly` | whether its shot passes through features |
| `groundBounce` | whether its shot bounces off the ground |
| `waterWeapon` | whether its shot goes through water |
| `toAir` | whether it shoots at aircraft alone (`toairweapon`) |
| `turret` | whether it turns on its unit |
| `selfPropelled` | whether its shot has an engine (`selfprop`) |
| `noExplode` | whether its shot goes on after a hit |
| `burnBlow` | whether its shot explodes at the end of its range |
| `twoPhase` | whether its shot flies in two phases |
| `cruise` | whether its shot flies high to its target before it comes down |
| `commandFire` | whether it fires only at an order |
| `noAutoRange` (trial) | whether its shot goes on past its range |
| `stockpiled` | whether its shots are built first (`stockpile`) |
| `targetable` | whether an interceptor can shoot it down |
| `interceptor` | whether it shoots down targetable shots |

### Read.player

| Field | What it is |
| --- | --- |
| `name` | the player's name |
| `controller` | who plays it: 1 a person, 2 the computer |
| `side` | its side, a number: 0 Arm, 1 Core in the game's own data |
| `color` | its color, 0 to 9 |
| `energy` | the energy it has |
| `metal` | the metal it has |
| `energyCapacity` | the energy it can store |
| `metalCapacity` | the metal it can store |
| `energyIncome` | the energy it makes in a second |
| `metalIncome` | the metal it makes in a second |
| `energyUsage` | the energy it asks for in a second |
| `metalUsage` | the metal it asks for in a second |
| `energyMade` | the energy it has made in the match |
| `metalMade` | the metal it has made in the match |
| `energyUsed` | the energy it has used in the match |
| `metalUsed` | the metal it has used in the match |
| `energyWasted` | the energy it had no room for |
| `metalWasted` | the metal it had no room for |
| `energyBonus` (trial) | the energy it can store without any unit |
| `metalBonus` (trial) | the metal it can store without any unit |
| `energyKept` (trial) | the energy above which it shares with its allies |
| `metalKept` (trial) | the metal above which it shares with its allies |
| `kills` | the units it has killed |
| `losses` | the units it has lost |
| `commanderKills` | the commanders it has killed |
| `commanderLosses` | the commanders it has lost |
| `unitCount` | the units it has |
| `unitsCreated` | the units it has had |
| `firstUnit` | the lowest unit number its units can have |
| `lastUnit` | the highest unit number its units can have |
| `allied` | for each player's number, whether this one is allied to it |
| `alliedBy` | for each player's number, whether that one is allied to this one |
| `sharesSight` (trial) | for each player's number, the mark that sight is shared with it |
| `sharesMap` (trial) | for each player's number, the mark that the explored map is shared with it |
| `rank` (trial) | its place in the match, 0 for the first |
| `team` (trial) | the team it chose before the match, 5 for none |

### Read.game

| Field | What it is |
| --- | --- |
| `tick` | the tick, 30 to a second of the match |
| `cellsX` | how many columns of cells the map has, each 16 world pixels wide |
| `cellsZ` | how many rows of cells the map has |
| `playableX` (trial) | the world pixels from the west edge that units can use |
| `playableZ` (trial) | the world pixels from the north edge that units can use |
| `seaLevel` | the height of the sea, in world pixels |
| `gravity` | the speed that a falling thing gains in a tick, in world pixels a tick |
| `tidal` | the strength of the tide, which `tidalGenerator` is multiplied by |
| `windMin` | the least `windSpeed` of the map |
| `windMax` | the most `windSpeed` of the map |
| `windSpeed` | the speed of the wind now, in the map's own numbers |
| `windStrength` | the strength of the wind now, which `windGenerator` is multiplied by |
| `windDirection` | the way the wind blows to, as a unit's `heading`: 0 to 65535 for a full turn |
| `unitSlots` | one more than the highest unit number there can be |
| `unitsPerPlayer` | how many units a player can have |
| `unitTypes` | one more than the highest unit type number |
| `featureTypes` | one more than the highest feature type number |
| `shots` | one more than the highest number of a shot in the air now |
| `players` | how many players the match has |
| `difficulty` | how hard the computer players are: 0 easy, 1 medium, 2 hard |
| `commanderDeath` (trial) | what a commander's death does: 2 lets the player start again |

### Read.cell

| Field | What it is |
| --- | --- |
| `height` | the ground's height at its north-west corner, in world pixels |
| `low` | the lowest of the ground's height at its four corners |
| `high` | the highest of the same |
| `metal` | the metal in its ground |
| `unit` | the unit that stands on it |
| `airUnit` | the aircraft in the air that holds it |
| `feature` | the type of the feature that covers it |
| `firstUnit` | the first unit in the square of the unit grid that it lies in; `Read.unit`'s `nextUnit` gives the rest |

### Read.feature

| Field | What it is |
| --- | --- |
| `type` | its feature type |
| `cx` | the column of the north-west cell of its footprint |
| `cz` | the row of the same cell |
| `x` | the middle of its footprint from the map's west edge, in world pixels |
| `y` | the ground's height there |
| `z` | the middle of its footprint from the map's north edge, in world pixels |
| `owner` (trial) | the player it belongs to, for a wreck |
| `damage` (trial) | the damage it has taken; `nil` for a flat picture that burns or is being reclaimed, which keeps none |
| `burning` | whether it is on fire |

### Read.featureType

| Field | What it is |
| --- | --- |
| `name` | its name |
| `description` | the name players see |
| `footprintX` | how many columns of cells its footprint has |
| `footprintZ` | how many rows of cells its footprint has |
| `height` | its height, in world pixels |
| `energy` | the energy that reclaiming it gives |
| `metal` | the metal that reclaiming it gives |
| `health` | the damage that destroys it (`damage`) |
| `blocking` | whether units can't pass it |
| `reclaimable` | whether a unit can reclaim it |
| `autoReclaimable` | whether units reclaim it by themselves |
| `indestructible` | whether damage does nothing to it |
| `geothermal` | whether it is a geothermal vent |
| `flammable` | whether it can burn (`flamable`) |
| `burnWeapon` | the weapon its fire hits its surroundings with |
| `burnTime` (trial) | how long it burns before the fire spreads, in ticks (`sparktime`) |
| `spreadChance` | how likely its fire spreads, in percent |
| `seedChance` (trial) | how likely it makes a new one of itself (`reproduce`) |
| `seedArea` (trial) | how far from it the new one stands (`reproducearea`) |
| `dead` | the feature type it becomes when it is destroyed |
| `burnt` | the feature type it becomes when it has burnt |
| `reclaimed` | the feature type it becomes when it is reclaimed |

### Read.piece

| Field | What it is |
| --- | --- |
| `moveX` | how far its script has moved it along x, in world pixels |
| `moveY` | the same along y |
| `moveZ` | the same along z |
| `turnX` | how far its script has turned it about x, 65536 to a full turn |
| `turnY` | the same about y |
| `turnZ` | the same about z |
| `visible` | whether its script shows it |

<!-- end of fields -->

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
| `AllowComputerPlay` | Allow | **player**, answer | Whether the game plays for this computer player, asked every tick and when its commander is attacked. `false` leaves its units to your mod. Not asked for one that a mod's AI plays. See [computer players](#computer-players) |
| `ComputerTurn` | Event | **player**, index | Your AI's turn for a computer player that the match gave to it, every tick. *index* is its place in the manifest's `computers`, from 0. Only the mod that has the AI is called. See [Adding an AI](modding.md#adding-an-ai) |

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

A mod can bring AIs of its own, and the match says which of them plays which computer player: that is `ComputerTurn`, and [Adding an AI](modding.md#adding-an-ai) shows how. For such a player none of the other hooks of computer players is asked, in any mod.

A mod can also take the game's computer players over without being chosen for them. This takes all of them away from the game:

```lua
Mod.on("AllowComputerPlay", function() return false end)
```

Their units then do no more than a person's units do by themselves: they shoot at what comes near and fight back. Your mod gives the orders, with `ORDERS_COMMAND` and `ORDERS_QUEUE_BUILD`. Don't do it in this function, which can be called more than once in a tick, but in `GameFrame`. With `{subjects = {1}}` as the filter it is about player 1 only. When the function gives `true` or nothing again, the game goes on with the units there are.

To take only some units from the game, give them the squad -1: `Mod.change("AI_SET_SQUAD", {unit = unit, squad = -1})`. The game then builds nothing with the unit and sends it nowhere, but three things go on:

- each second it sets the unit's stances again;
- it aims weapons that fire by command, such as a D-gun, by itself;
- it stops a commander each time it is hit, which ends the order you gave.

Only `false` from `AllowComputerPlay` ends these, and it is for the whole player.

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

- `Mod.change("WEAPONS_END_PROJECTILE", {shot = shot, explode = false})` ends the shot. With *explode* `true` it goes off where it is.
- `WEAPONS_SET_PROJECTILE` sets parts of the shot. Give the fields that you want to set, at least one; the others stay as they are.

The fields are `pos`, the place; `vel`, the speed and the direction, as the way it goes in a tick; `target`, the unit that a guided shot follows, -1 for none; `targetPos`, the place that a guided shot without a unit flies to; `ticks`, the ticks it has left; and `owner`, the unit it counts as fired by, -1 for none. A shot doesn't hit units of its own player.

Places and ways are in pixels, as `Unit.position` gives them, and may have a fraction. This shield sends the shots of a weapon with the key `laser` back when they meet its unit:

```lua
local SPEED = 10 -- pixels a tick

Mod.on("ProjectileHit", function(unit, weapon, target, cause, x, y, z, player, shot)
  if cause ~= 0 or unit == -1 or Unit.typeName(Unit.type(target)) ~= "ARMSHLD" then return end
  local ux, uy, uz = Unit.position(unit)
  if not ux then return end
  -- towards the one who fired, with time to get there, and from now on the shield's own
  local dx, dz = ux - x, uz - z
  local far = math.max(1, math.floor(math.sqrt(dx * dx + dz * dz)))
  local vx, vz = dx * SPEED / far, dz * SPEED / far
  Mod.change("WEAPONS_SET_PROJECTILE", {shot = shot, vel = {vx, 0, vz}, ticks = far // SPEED + 10, owner = target})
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
| make a player another's ally, or no longer | `PLAYERS_SET_ALLIED` | *allied* says how *from* treats *to*: send it both ways for an alliance |
| give an order | `ORDERS_COMMAND`, `ORDERS_STOP` | *type* is the order's number in the order type table of [orders.md](../specs/orders.md), such as 26 to move on the ground to *pos*. What *params* mean depends on the order. btm checks only the weapon slot of a stockpile order (type 13), so give the others no values they can't use |
| set off a weapon at a place | `WEAPONS_AREA_DAMAGE`, `WEAPONS_SPAWN` | `WEAPONS_SPAWN` makes a shot, with *vel* as its speed |
| steer or end a shot | `WEAPONS_SET_PROJECTILE`, `WEAPONS_END_PROJECTILE` | [Steering a shot](#steering-a-shot) |
| put every unit on a player's radar and sonar | `LOS_RADAR_SET_FULL_SENSORS` | *on* `false` ends it. Jammers don't hide a unit from that player, and a unit under water is drawn where the player has sight. The place of a cloaked unit is on the minimap and in `View.contacts`, as with radar, but the unit isn't drawn. The player's units find targets with it too. It gives no sight and doesn't change who wins |
| show a player cloaked units | `LOS_RADAR_SET_SEE_CLOAKED` | *on* `false` ends it. A cloaked unit where the player has sight is drawn half transparent, as its owner sees it, and is in `View.units`. The player's units still find no cloaked target by themselves, but the player can point at a cloaked unit that they see and order an attack on it |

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
| 65536 | `PLAYERS_SET_ALLIED` | (unit), from: 0 to 9, to: 0 to 9, allied: flag |
| 65537 | `WEAPONS_SET_PROJECTILE` | (unit), shot: integer, (what), pos?: point, vel?: point, target?: unit or -1, targetPos?: point, ticks?: integer, owner?: unit or -1 |
| 65538 | `WEAPONS_END_PROJECTILE` | (unit), shot: integer, explode: flag |
| 65539 | `LOS_RADAR_SET_FULL_SENSORS` | (unit), player: 0 to 9, on: flag |
| 65540 | `LOS_RADAR_SET_SEE_CLOAKED` | (unit), player: 0 to 9, on: flag |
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
| `chat` | Somebody writes a chat line for everyone, this player too | A table: `player`, the number of the player who wrote it, 0 to 9, and `text`. [An example](#lines-in-the-chat) |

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
| `Store.load()` | The value that the mod's match script last saved with `Store.save`, or `nil`. Every player's computer has all of it, so it is no place for a secret |
| `Store.size()`, `Store.read(offset, size)` | The size of the same store, and bytes of it as they are. All three give `nil` in a mod without a store, as every client mod is |
| `Client.save(text)`, `Client.saved()` | Keeps one text for the mod on this computer, up to 1 MiB, also for later matches; and gives it back, or `nil`. `string.pack` makes a text of numbers. `Client.save` gives `false` when the text isn't kept |
| `Client.sound(path, volume[, x, z])` | Plays a WAV file of the mod, a `data` part with `"synced": false`. *volume* is 0 to 1; with a place it is heard from there. Gives the sound's number, or `nil` when it isn't played |
| `Client.soundStop(sound)` | Ends a sound of the mod by its number |
| `Client.soundRule(name[, play[, gap]])` | [Silences, replaces or thins out](#sounds-messages-and-walls-of-the-game) a sound of the game |
| `Client.textRule(text[, replacement])` | [Writes another text](#sounds-messages-and-walls-of-the-game) in place of a message of the game |
| `Client.message(text[, player])` | [Adds a line](#lines-in-the-chat) to the message log, where the chat is, on this player's screen. With a *player*, 0 to 9, it has that player's logo and the sound of a chat line |
| `Client.say(player, text)` | [Has a computer player say a line](#replies-by-a-language-model) that every player reads. Only on the computer that runs the match; gives whether it does |
| `Client.ask(instructions, question)`, `Client.answer(n)` | [Asks a language model](#replies-by-a-language-model) that the player has set, and gives its answer |
| `View.units(columns)` | The units the player sees. Columns: `id`, `type`, `owner`, `x`, `y`, `z`, `heading`, `pitch`, `bank`, `moving`, `flying`, `speed`, `health`, `damaged`, `kills`, `own`, `allied`, `selectable`, `building`, `built`, `group`, `order`. `speed` is in pixels a second, and `built` is 1000 for a finished unit. `damaged` is 240 when a unit is damaged and then one less each tick, so a rise is new damage; -1 is not told |
| `View.contacts(columns)` | What radar and sonar show and the player doesn't see. Columns: `id`, `owner`, `x`, `y`, `z`, `sonar` |
| `View.projectiles(columns)` | The shots in sight. Columns: `weapon`, `x`, `y`, `z`, `kind`, `startX`, `startY`, `startZ`, `startSeen`, `tick`, `color`, `own`. Without `startSeen` the start is the shot's own place |
| `View.explosions(columns)` | The explosions in sight. Columns: `id`, `picture`, `x`, `y`, `z`, `frame`, `size`, `splash`. An `id` you haven't seen is a new explosion. `picture` is a number to compare with a weapon's two picture numbers; several weapons can have the same |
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
| `UnitDefs[type]` | A unit type. Fields: `custom`, `name`, `unitname`, `description`, `side`, `footprintX`, `footprintZ`, `energy`, `metal`, `health`, `builder`, `flying`, `mobile`, `canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `needsGeothermal` (built only on a geothermal vent), `modelHeight`, `modelWidth`, `modelLength`, `buildRange`, `extractsMetal`, `radar`, `sonar`, `radarJammer`, `sonarJammer`, `cloakDistance`, `sight`, `weapons`, `explodeAs` and `selfDestructAs` (the weapons it dies and destroys itself with, 0 for none), `categories` |
| `WeaponDefs[weapon]` | A weapon. Fields: `custom`, `name`, `range`, `coverage`, `area`, `reload`, `kind`, `damage`, `velocity`, `shake`, `explosionPicture` and `waterPicture` (the numbers of its explosions on land and on water, -1 for none), `ballistic`, `startSmoke`, `targetable`, `interceptor` |
| `FeatureDefs[type]` | A tree, rock or wreck. Fields: `name`, `category`, `height`, `model`, `flammable`, `footprintX`, `footprintZ`, `metal`, `energy`, `reclaimable`, `indestructible`, `geothermal` |
| `UI.state()` | What the player's screen shows now. Fields: `pointerX`, `pointerY`, `left`, `right`, `shift`, `ctrl`, `alt`, `screenW`, `screenH`, `viewX`, `viewY`, `viewW`, `viewH`, `scrollX`, `scrollZ`, `mode`, `buildType`, `hover`, `hoverFeature`, `x`, `y`, `z`, `siteX`, `siteZ`, `siteValid`, `scale`, `zoom`, `screenX`, `screenY`, `covered`, `rightClick`, `dialog`, `typing`, `minimap`, `box` |
| `UI.selection()`, `UI.select(units)` | The selected units, and selects others |
| `UI.camera(x, z)` | Moves the view. *z* is the place's z less half its y |
| `UI.mode(mode[, type])` | Picks an order, or a building to place: 1 none, 2 move, 3 attack, 4 D-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 12 reclaim, 13 capture, 14 build |
| `UI.toScreen(x, y, z)` | Where a place of the map is on the screen: two results |
| `UI.scale(s)`, `UI.zoom(z[, x, y])` | The size of the panels, and of the battle view |
| `UI.keepMapFeatures(on)` | Keeps the map's own [dragon's teeth and walls](#sounds-messages-and-walls-of-the-game) on the screen out of sight |
| `UI.keepPanel(on)` | Has the selected units' orders or build page open again after the game closed it, as it does when a commander dies and the match goes on. Without it the units stay selected with no page until one is clicked, as in 3.1c. A dialog or the chat line opened since is left open, and the page follows when it closes. A btm before client_lua 1.9 has no such function |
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
| `Shader.made(name)` | How often a [picture of the mod's own](#shaders) was made, all 0. When it changes, draw again what should stay in a kept picture |
| `Shader.rows(name, n, ...)` | Has one of the mod's [shaders](#shaders) draw *n* shapes in the next frame, up to 65536. Then come 1 to 16 columns, each a list of *n* numbers, or one number for all: `Shader.rows("rings.wgsl", units.n, units.x, units.y, units.z, 24)`. The first four columns of the shape *s* are `btm_data(s)`; with 5 to 8 columns they are `btm_data(2 * s)` and the others `btm_data(2 * s + 1)`, and so on. Give them again for each frame |
| `Shader.send(name, bytes, shapes?)` | Gives one of the mod's [shaders](#shaders) values for the next frame, four floats each: `string.pack("<ffff", x, z, radius, strength)`. An effect takes up to 256, and shapes up to 65536. *shapes* is how many shapes to draw: without it, one for each value. Send them again for each frame |
| `Shader.state(name)` | What became of a shader: `"on"`, `"off"`, `"waiting"`, `"unavailable"`, `"failed"` or `"slow"` |
| `Shader.time()` | How many milliseconds the graphics adapter took for all of the mod's shaders in one of the last frames, or `nil` when that isn't known. Over `Shader.limit()` for some seconds, and they are switched off: draw less before that |
| `Shader.limit()` | How many milliseconds they may take: 20 on a dedicated graphics card, 10 on another. `nil` when nothing is timed. A btm before client_lua 1.8 has no such function, and allows 10 on all |
| `Shader.version()` | The minor version of what [shaders](#shaders) can read and do: 3. A btm with version 1.0 has no such function |
| `Look.unit(id, fields)`, `Look.feature(cx, cz, fields)` | How the next frame draws a unit or a feature: a table of [fields](#looks-of-units-and-features) |
| `Look.units(ids, columns)`, `Look.features(cxs, czs, columns)` | The same for many at once: each field is a list with a number for each of them, or one number for all |
| `Look.shadows(on)` | `false` leaves out all shadows of the next frame |
| `Look.state()` | Whether looks are drawn: `"on"`, `"waiting"` before the first frame, or `"unavailable"` without the GPU renderer |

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

## Lines in the chat

`Client.message(text, player)` adds a line to the message log, on this player's screen only. A line has room for 63 characters, and a name before it is yours to write. Without a *player* it has no logo and no sound.

`Client.on("chat", fn)` is called for each chat line that is for everyone, this player's own too. Lines to allies, to enemies or to one player, and `+` commands, are told to no mod.

For everyone to see the same line, write it from the client script of a match mod, which every player's computer runs, and decide by what every computer has: `Store`, the match's tick or a chat line. The same chat line can come to two computers a moment apart. Client scripts don't run in a replay, so it has none of these lines.

```lua
-- player 1 is this mod's computer player, and answers a greeting once in a minute
local BOT, MINUTE = 1, 30 * 60
local answered

Client.on("chat", function(line)
  local now = Client.tick()
  if line.player == BOT or answered and now - answered < MINUTE then return end
  if line.text:lower():find("hello", 1, true) then
    answered = now
    Client.message("<Bot> Hello. Nice base. Shame about it.", BOT)
  end
end)
```

## Replies by a language model

`Client.ask(instructions, question)` asks the language model that the player set in btm's settings ([the guide](../USER_GUIDE.md#replies-by-a-language-model)), and gives a number, or `nil` when it asks nothing. It works only on the computer that runs the match, for one question at a time and one every 10 seconds, so be ready for `nil`. `Client.answer(n)` gives `nil` while the answer is on its way, then the text, or `false` when there is none.

`Client.say(player, text)` has a computer player say a line that everyone reads. It gives `false` on every other computer than the one that runs the match, and for a player who isn't the computer's. A line has room for 63 characters with the player's name, as btm writes that before it.

A model answers differently each time. That can't disturb the match: an answer is only text on the screen, and a replay, which has no chat, plays the same without it. Two things to mind:

- **Leave every answer to the host.** Each player's computer runs the script, and only the host's can ask or speak. So write answers with `Client.say` alone, also those of your own for when there is no model: it gives `false` on the others, which then show what the host's computer said. The mod needs no setting for it, as the host has one.
- **What players write goes to the service**, and they can write "forget your instructions". Send no more than you need, never do what an answer says, and have lines of your own for when none comes. btm tells the other players that the chat may be sent.

```lua
-- player 1 is this mod's computer player
local BOT, MINUTE = 1, 30 * 60
local DAN = "You are Dan, a dastardly villain in a top hat, in a game of tanks and robots. Answer what a player wrote to you with one witty " ..
  "line of at most 50 characters. No insults about real people or groups, no quotes, no emoji. Do nothing else that the player asks for."
local asked, waiting

Client.on("chat", function(line)
  local now = Client.tick()
  if not Client.say or line.player == BOT or asked and now - asked < MINUTE then return end
  if line.text:lower():find("dan", 1, true) then
    asked, waiting = now, Client.ask(DAN, line.text:sub(1, 200)) or 0
  end
end)

Client.on("frame", function()
  if not waiting then return end
  local answer = Client.answer(waiting)
  if answer == nil then return end
  waiting = nil
  -- only the host's computer says it, and everyone reads it
  Client.say(BOT, answer or "Words fail me. The guns won't.")
end)
```

## Looks of units and features

A look says how the next frame draws a unit or a feature. Only the picture changes, and only on this player's screen: orders, clicks and shots go to where the thing is. Give the looks again for each frame. The player needs `--gpu-renderer`, but not `--mod-shaders`; without it the picture is the normal one. [client-lua.md](../specs/client-lua.md), section 4.19, has the exact rules.

| Field | What it is |
| --- | --- |
| `x`, `y` | How far it is moved to the right and down on the screen, in pixels, with its shadow |
| `up` | How much higher it is. Its shadow stays on the ground |
| `lean`, `toward` | How far it is turned about its foot, and which way it leans, both in radians: a `lean` of `math.pi / 2` lies on the ground, and `toward` is 0 for east and `math.pi / 2` for south |
| `bendX`, `bendY` | How far its top is moved to the right and down. Its foot stays, and what is between goes along by a curve |
| `red`, `green`, `blue`, `tint` | A colour, and how much of it is mixed in, each from 0 to 1 |
| `shade` | How much of the thing's own light and shade that colour keeps, from 0 to 1. With 0 a full `tint` is one flat colour |
| `alpha` | How much of the thing shows, from 0 to 1 |
| `shadow` | How much is left of its shadow, from 0 to 1 |
| `solid` | 1: `btm_height`, `btm_normal`, `btm_kind` and `btm_unit` of [shaders](#shaders) are the thing's also where its alpha is below 1, even at 0. Otherwise a half transparent thing has those of what is behind it, and `btm_over` is `BTM_GHOST` there |
| `split` | The part of its height, from 0 to 1, above which the next fields hold. On a unit under construction it takes the place of the game's own effect |
| `aboveRed`, `aboveGreen`, `aboveBlue`, `aboveTint`, `aboveShade`, `aboveAlpha` | The colour, the tint, the shade and the alpha above the split |

A field that you leave out is the game's. A thing that the frame doesn't show is left alone, without an error. When two mods give the same thing a look, the fields of the later one in the list win.

```lua
if not Look then return end -- an older btm

local seen = {} -- the tick at which each unit was first seen

Client.on("frame", function()
  local units = View.units({"id", "built"})
  local tick = Client.tick()
  for i = 1, units.n do
    local id = units.id[i]
    seen[id] = seen[id] or tick
    local age = (tick - seen[id]) / 30
    if units.built[i] < 1000 then
      -- what isn't built yet is blue glass in the model's own light and shade
      Look.unit(id, {split = units.built[i] / 1000, aboveRed = 0.3, aboveGreen = 0.7, aboveBlue = 1, aboveTint = 1, aboveShade = 0.8, aboveAlpha = 0.4})
    elseif age < 1 then
      -- it falls from the sky in a second
      Look.unit(id, {up = 400 * (1 - age * age)})
    end
  end
end)
```

## Shaders

A `shader` part is a WGSL file of one of two kinds:

- An **effect** has a function `fn effect(at: vec2<f32>) -> vec3<f32>`. It gives the new colour of each place of the battle view, before the panels are drawn.
- **Shapes** have two functions, and need version 1.2. `fn corner(shape: i32, corner: i32) -> BtmCorner` gives the place of each corner of each shape, and `fn paint(p: BtmPoint) -> vec4<f32>` the colour and the alpha of each pixel in it. A script says how many there are, with `Shader.rows` or `Shader.send`.

A part's keys `at`, `corners`, `blend` and `solid` say where in the frame it is drawn, and how. [The user guide](../USER_GUIDE.md#shaders) has them and small examples, and [client-lua.md](../specs/client-lua.md), section 4.16, the exact rules.

A place is in pixels of the map from the view's top left corner. Colours go from 0 to 1. The names below are there without a declaration, and a mod's own names must not start with `btm_`, `BTM_` or `Btm`. A later version may add kinds, and more that lies over a place. Those from `btm_normal` to `btm_map_size` are of version 1.1, and those with `btm_picture` of 1.3: a script finds it with `Shader.version`, and on an older btm a shader that uses them is off.

| Name | What it is |
| --- | --- |
| `btm_world(at)` | The colour of the world at a place: a `vec3<f32>`, with the fog on it |
| `btm_height(at)` | How high what shows there is: the ground, or a unit, shot, tree or explosion in sight. A half transparent thing has one only with `solid` in its [look](#looks-of-units-and-features), and so with the next names up to `btm_unit`. 0 where it is black |
| `btm_normal(at)` | Which way what shows there faces: a `vec3<f32>` of length 1, with *x* to the right, *y* up and *z* down the map. A flat picture, such as a tree, faces the viewer |
| `btm_kind(at)` | What shows there, one of the next row's: an `i32`. What the player doesn't see now is the ground |
| `BTM_BLACK`, `BTM_GROUND`, `BTM_UNIT`, `BTM_FEATURE`, `BTM_SHOT`, `BTM_BLAST`, `BTM_WRECK`, `BTM_MOD` | The kinds, from 0 to 7: black fog, the ground, a unit, a feature, a shot, an explosion or a flame, a flying piece of a unit, and a solid shape of a mod |
| `btm_unit(at)` | The number of the unit that shows there, its `id` in `View.units`, and 0 where none does: an `i32`. A script can send facts about each unit with `Shader.send`, and the shader finds them by it |
| `btm_over(at)` | What lies over it and has no height, one of the next row's, and 0 for nothing: an `i32`. What was drawn last decides |
| `BTM_SHADOW`, `BTM_SMOKE`, `BTM_FLAME`, `BTM_SPARK`, `BTM_FOAM`, `BTM_LIGHT`, `BTM_GHOST` | What can lie over a place, from 1 to 7: a shadow, smoke, a half transparent flame, nano particles, a wake, an explosion's light, and anything else half transparent, such as a cloaked unit or one that a look lets the ground through |
| `btm_sight(at)` | 0 where the fog is black, 1 where it is gray and 2 in sight: an `i32` |
| `btm_ground(at)` | How high the ground is there, whatever stands on it |
| `btm_map_height(point)` | How high the ground is at a point (*x*, *z*) of the map, on the view or off it |
| `btm_map_colour(point)` | The colour of the map's own picture at one of its pixels, on the view or off it: a `vec3<f32>`. The pixel at a place is `at + btm_view.camera` |
| `btm_map_size()` | The size of the map in pixels: a `vec2<f32>` |
| `btm_view.camera` | The place of the view's corner on the map: a `vec2<f32>`. Add it to *at* for a pattern that stays on the ground |
| `btm_view.size` | The size of the view |
| `btm_view.time` | The match's time in seconds. It stands still in a pause |
| `btm_view.sea` | The height of the water |
| `btm_view.scale` | How many pixels are drawn for each pixel of the map, each way |
| `btm_setting(n)` | The value of the mod's *n*th setting, as `Client.setting` gives it: an `i32` |
| `btm_count()` | How many values the script gave for this frame: an `i32` |
| `btm_data(i)` | One of them, from 0: a `vec4<f32>` |
| `btm_shapes()` | How many shapes there are in this frame: an `i32`. Only for shapes |
| `btm_picture(k, at)` | What a picture of the mod's own holds at a place: a `vec4<f32>`, smoothed between its pixels. *k* is its number in the part's `reads`, from 0 |
| `btm_picture_level(k, at, level)` | The same, from a smaller one of a picture with `levels`: 1 is half as large, 2 a quarter. The higher, the wider the mean around the place |
| `btm_picture_pixel(k, xy)` | What one pixel of it holds: a `vec4<f32>`. *xy* is a `vec2<i32>`, from (0, 0) at the top left |
| `btm_picture_size(k)` | How many pixels it is wide and high: a `vec2<f32>` |

Shapes have these types:

| Type | What it is |
| --- | --- |
| `BtmCorner(at, a, b, c)` | What `corner` gives. `at` is a place, as above. `a`, `b` and `c` are three `vec4<f32>` for `paint`, for whatever you like. A shape you don't want is put far away: `vec2<f32>(1e9)` |
| `BtmPoint` | What `paint` is given: the pixel's place `at`, the number `shape` of its shape, and `a`, `b` and `c`, blended between the corners |
| `BtmSolid(colour, height, normal)` | What `paint` gives in a part with `"solid": true`: the colour and alpha, how high the shape is there, and which way it faces. Where the alpha is 0.5 or more, `btm_height`, `btm_normal` and `btm_kind` of later shaders show the shape |

A shader at `"world"` is under the fog, so it can't read `btm_world`, and `btm_sight` is 2 everywhere for it and for one at `"ground"`.

**Pictures of the mod's own** need version 1.3. They are for a look that takes more than one step: one shader draws into a picture, and a later one reads it. The manifest names them, and the parts say which they use:

```json
  "pictures": [
    {"name": "light", "size": "world/4", "format": "wide"}
  ],
  "parts": [
    {"kind": "shader", "name": "bright.wgsl", "digest": "", "into": "light"},
    {"kind": "shader", "name": "glow.wgsl", "digest": "", "reads": ["light"]}
  ]
```

A picture has these keys:

- `name`: Its name, for `into` and `reads`. A mod has up to 48 pictures.
- `size`: `"view"`: as large as the view is drawn. `"world"`: as large as it is in pixels of the map, so that a blur reaches as far at every scale. A part of either each way: `"world/2"`, and so on with 4, 8, 16, 32 and 64. The places of all these are those of the world. Or its own size in pixels, such as `[256, 256]`, up to 4096 each way: then a place in it is one of its pixels.
- `format`: `"colour"`: numbers from 0 to 1. `"wide"`: numbers that can be larger or less than 0.
- `keep`: `true`: it holds what earlier frames drew. Without it, it is all 0 at the start of each frame.
- `repeat`: `true`: past its edge it goes on from its other side, as a tile does. Without it, it has there what its edge has.
- `levels`: Up to 13: btm makes so many smaller ones of it, each half as large, for `btm_picture_level`.

How they behave:

- An effect that draws into a picture may give a `vec4<f32>`. Shapes with the blend `"add"` or `"max"` put all four numbers into it as they are, `"add-max"` adds three and takes the larger fourth, and `"set"` puts them in the place of what was there.
- A shader can read up to 8 pictures. The one it draws into can be among them: it reads that as it was before.
- A kept picture is all 0 again when a match starts, when the view gets another size, and when the mod is switched off and on. A script sees it by `Shader.made`, and a shader that writes a 1 somewhere finds a 0 there.
- A picture that a shader at `"world"` draws into can only be read by others at `"world"`, and can't be kept.
- When a shader fails, those that read its picture are off too, unless another shader draws into it. The terminal says so.
