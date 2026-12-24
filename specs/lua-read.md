# lua-read

This spec is part of Milestone 3 ("Mods", #1): the reads of #426. It is a part of the Lua runtime's script API
(`specs/lua.md`, section 4.7) in a spec of its own, for its tables. It is behind the `mods` build feature, and with no
Lua script in the mod set nothing here runs and traces are unchanged.

## 1. Role

`Read` gives a match script the match's records, field by field: a unit, its weapon slots, its orders and the pieces of its
model, a shot, a unit type, a weapon, a player, the match itself, a cell of the map, a feature and a feature type. A field
has a name of btm's own, which stays when the record's layout changes. `Feature` goes between a feature type's number and its name. Both only read.

A script on every machine must see the same values, or the machines' matches part. So the fields are an allowed list: a
field is in it only when every machine holds the same value for it (section 5), and any other name is an error. Client
scripts don't have `Read`: they read what their player sees, with `View` (`specs/client-lua.md`).

Terms used below:

- A **record** is one of the things above, as `kit:layout.json` lays it out: `Unit`, `UnitWeaponSlot`, `Order`, `ModelPiece`,
  `Projectile`, `UnitDef`, `WeaponDef`, `Player`, `Game`, `Cell` and `Feature`, which is a feature type, with `UnitMotion`,
  `PlayerInfo`, `Spot` and `SpatialBucket` for what they add to a unit, a player, a feature and a cell.
- A **field** is an entry of a table of section 4.4, by its name. A **trial** field's name or meaning may still change;
  every other name is promised: it stays, with its meaning, while the `lua` interface's major version is 1.
- An **integer** and a **float** are Lua's two sorts of number. *u*, *k*, *i* and *p* below are a unit's, a unit type's, a
  weapon's and a player's number.

## 2. Interface

`Start` makes the globals `Read` and `Feature` (`specs/lua.md`, section 4.1). They use no import and no custom-key table. A
script asks whether a runtime has them with `if Read then`; the major version is not raised for them.

## 3. State

`Read` reads, through `g_game` and `g_simGlobals` (`specs/lua.md`, section 2), the records of section 1 as they are when the
function is called (`specs/hooks.md`, section 4.9, "Up to date"), and writes nothing outside the mod's arena. Where a
reference is an offset from `g_blockBase`, 0 is none. In the arena, each function of `Read` keeps the names it has been
given, so that it searches its list once for a name: a later call costs no search. Section 3.4 of `specs/lua.md` holds
for these bytes as for the rest of the arena.

## 4. Behaviour

### 4.1 One record

Each function takes the record's number and then one or more names of fields, and gives one result for each name, in
their order:

| Function | Its record | No record: `nil` for each field | A number that raises an error |
| --- | --- | --- | --- |
| `Read.unit(u, field, ...)` | unit *u* of the pool | the slot holds no unit (`unitDefIndex` 0) | `no unit <u>`: not a slot of the pool |
| `Read.slot(u, slot, field, ...)` | weapon slot *slot* of unit *u*, 0 to 2 | no unit, or the slot has no weapon (bit 1 of its `flags` clear) | as for a unit, then `no weapon slot <slot>` |
| `Read.order(u, n, field, ...)` | order *n* of unit *u*'s queue from `Unit.list`, along `Order.next`; 1 is the one that runs | no unit, or the queue is shorter | as for a unit, then `no order <n>`: below 1 |
| `Read.shot(n, field, ...)` | shot *n* of `Game.projectiles`, 0 to 299 | *n* is not below `projectileCount`, or the shot is over (bit 1 of its `flags`) | `no shot <n>` |
| `Read.unitType(k, field, ...)` | unit type *k*, from 0 below `Game.unitDefCount` | *k* is 0, which stands for none | `no unit type <k>` |
| `Read.weapon(i, field, ...)` | weapon ID *i*, 0 to 255 | the weapon has no name | `no weapon <i>` |
| `Read.player(p, field, ...)` | player *p*, 0 to 9 | the player is not active | `no player <p>` |
| `Read.game(field, ...)` | the match | never | |
| `Read.cell(cx, cz, field, ...)` | the cell in column *cx* and row *cz*, from 0 below `Game.width` and `Game.height` | never | `no cell <cx>, <cz>` |
| `Read.feature(cx, cz, field, ...)` | the feature that covers the cell (section 4.3) | no feature covers it | `no cell <cx>, <cz>` |
| `Read.featureType(k, field, ...)` | feature type *k*, from 0 below `Game.featureCount` | never | `no feature type <k>` |
| `Read.piece(u, piece, field, ...)` | piece *piece* of unit *u*'s model: its number from 0, or its name in the model, in any case | no unit, it has no model, or no piece has that name | as for a unit, then `no piece <piece>`: a number below 0, or one that the unit's model doesn't have |

An error's text is the function's name, a colon and the text of the table, as `Read.unit: no unit 9999`. The other
errors:

- a name that the record's table doesn't have: `Read.unit: no field 'helth'`. It is raised for an empty slot too, so a
  slip shows at the first call;
- a value that is not a string where a field's name belongs: `Read.unit: a field's name expected, got number`, and with
  no name at all `Read.unit: a field's name expected`;
- a number that is not an integer (`specs/lua.md`, section 4.7, "Integer arguments"): Lua's own argument error, with
  `integer expected`.

The numbers are checked first, from the left, and then the names. A name is compared byte for byte.

The pieces of a unit's model are the `ModelPiece` records of the `ModelState` at `Unit.state`, as many as its count says, and
a piece's name is that of the model object that its `object` gives (`specs/scripts.md`).

### 4.2 Many records

| Function | Result |
| --- | --- |
| `Read.units(fields[, p])` | a list of the numbers of the units there are, in increasing order, and then one list for each field, in the order of the list *fields*; with *p*, only the units whose `playerIndex` is *p* |
| `Read.shots(fields)` | the same of the shots that `Read.shot` has a record for |
| `Read.features(cx0, cz0, cx1, cz1[, k])` | three lists: the column, the row and the type of each feature whose first cell (section 4.3) is in the rectangle of cells from (*cx0*, *cz0*) to (*cx1*, *cz1*), both in it, row by row from the north and from west to east in a row; with *k*, only those of feature type *k* |

Every list is a new table with the keys 1 to the number of records, and entry *j* of each is of the same record. A field
that would be `nil` is `false` in a list, so that no list has a gap. *fields* is a table whose entries 1 to its length
are fields' names, 64 of them at most (`more than 64 fields`); something else in its place raises
`Read.units: a list of fields' names expected`. *p* and *k* raise the errors of section 4.1. The rectangle is cut to the
map, and an empty one gives empty lists.

`Feature.find(name)` gives the number of the first feature type whose name is the string *name*, in any case, or `nil`;
`Feature.name(k)` gives the name of feature type *k*, or `nil` when *k* is not one.

### 4.3 Features

A feature covers a rectangle of cells, and its **first cell**, the north-west one, holds its type (`specs/map.md` and
`specs/features.md`). From a covered cell, `feature` 0xfffe, the first cell is `Cell.offsetY` rows north and
`Cell.offsetX` columns west. A cell whose `feature`, or whose first cell's, is 0xfffb or more has no feature. When bit 0 of
the first cell's `flags` is set the feature has a **spot**, record `Cell.spot` of `Game.spots`.

### 4.4 The fields

The column "Value" says how the bytes become a Lua value, "From" which field of the layout they are and the offset in
its record, and "Class" why every machine has the same value (section 5).

| Value | What it is |
| --- | --- |
| u8, u16, i16, i32 | the bytes as an unsigned or signed integer |
| f32, f64 | the float |
| fixed | the 32-bit signed integer divided by 65536, a float: coordinates keep their fraction |
| not 0, not 0.0 | `true` when the byte is not 0, or the float is neither 0.0 nor −0.0, else `false` |
| bit *n* | bit *n* of the word at the offset, counted from its lowest: `true` or `false` |
| bits *a* and *b*, bits *a* to *b* | those bits as an integer |
| air | `true` when the word's two lowest bits, the movement mode, are 2, else `false` |
| text *n* | the bytes up to the first 0, at most *n*: a string |
| unit | the number of the unit that the reference names; `nil` for none, and when the slot holds no unit |
| unit number | the 16 bits as a unit's number; `nil` for 0, and when the slot holds no unit |
| type | the 16 bits as a unit type's number; `nil` for 0 |
| types | a new list of the unit types in the `buildCount` words of 16 bits at the reference, at most 30 |
| weapon | the ID of the weapon that the reference names; `nil` for none |
| weapon or none | the same, and `nil` for weapon 0 too, which stands for none in a unit type |
| feature type | the 16 bits as a feature type's number; `nil` from 0xfffb |
| player | the byte as a player's number; `nil` from 10 |
| piece | the byte as a piece's number; `nil` for 255 |
| players | a new table with the keys 0 to 9, a player's number each: `true` when that player's byte is not 0, else `false` |
| motion | fixed, of the record at `Unit.motion`; `nil` when the unit has none |
| info | u8, of the record at `Player.info`; `nil` when the player has none |
| aimed unit | when the slot's `aimTargetZOrUnitSentinel` is −32768 and the word isn't 0, the word, unsigned, as a unit number; else `nil` |
| aimed place | `nil` when `aimTargetZOrUnitSentinel` is −32768, else the 16 signed bits as a float |
| order name | the name of the order's kind in the table of `specs/orders.md`, as `Move_Ground`; empty for kind 0 |
| ordered type | for the kinds 12, 25 and 54, which build, the low 16 bits as an integer; else `nil` |
| ordered count | for kind 12, a factory's, i32; else `nil` |
| cell's feature | the type of the feature that covers the cell; `nil` for none |
| square's units | the head of the list of the square of the unit grid that the cell is in, square (*cx* >> 3, *cz* >> 3) of `Game.cells_1429f` (`specs/map.md`, "The bucket grid"), as a unit |
| place 0, place 1 | the column and the row of the feature's first cell, integers |
| place 2, place 4 | the middle of its footprint, floats: 16 times the first cell's column or row plus 8 times the type's `footprintX` or `footprintZ` |
| place 3 | the ground's height there, as map's `GetGroundHeight` gives it (`specs/map.md`), a float; `nil` where that gives −1 |
| owner | bits 3 to 6 of the byte as a player |
| damage | for a feature with no spot `Cell.spot` as u16, which then counts it; for one with a spot, its `Spot.damage` as u16, or `nil` when bit 0 of the type's `flags16` is set: a spot of a flat picture keeps none |
| burning | `true` when the feature has a spot and bit 0 of its `flags` is set, else `false` |

The unit grid finds what is near a place without a look at every unit: `Read.cell(cx, cz, "firstUnit")` gives the first
unit of a square of 8 by 8 cells, and `Read.unit(u, "nextUnit")` the next one in it. `mods/examples/near-units/` is an example.

<!-- fields: a made table -->

**`Read.unit`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `type` | type | `Unit.unitDefIndex`, 166 | hash | its unit type |
| `owner` | u8 | `Unit.playerIndex`, 255 | hash | the number of the player it belongs to |
| `x` | fixed | `Unit.pos`, 106 | hash | its place from the map's west edge, in world pixels |
| `y` | fixed | `Unit.pos`, 110 | hash | its height, in world pixels |
| `z` | fixed | `Unit.pos`, 114 | hash | its place from the map's north edge, in world pixels |
| `heading` | u16 | `Unit.heading`, 102 | hash | the way it faces, 0 to 65535 for a full turn |
| `pitch` | i16 | `Unit.pitch`, 104 | hash | its lean forward or back, 65536 to a full turn |
| `bank` | i16 | `Unit.bank`, 100 | hash | its lean to a side, 65536 to a full turn |
| `speed` | motion | `UnitMotion.speed`, 32 | hash | its speed, in world pixels a tick; `nil` for a unit that can't move |
| `velocityX` | motion | `UnitMotion.velocity`, 8 | hash | its movement along x, in world pixels a tick; `nil` for a unit that can't move |
| `velocityY` | motion | `UnitMotion.velocity`, 12 | hash | the same along y |
| `velocityZ` | motion | `UnitMotion.velocity`, 16 | hash | the same along z |
| `health` | i16 | `Unit.health`, 264 | hash | its health; its type's `health` is the most it can have |
| `kills` | u16 | `Unit.killCount`, 184 | hash | the units it has killed |
| `building` | not 0.0 | `Unit.buildLeft`, 260 | hash | whether it is under construction |
| `buildLeft` | f32 | `Unit.buildLeft`, 260 | hash | the part of it still to build, from 1.0 down to 0.0 |
| `alive` | bit 28 | `Unit.alive`, 272 | hash | whether it is alive |
| `dying` | bit 14 | `Unit.killPending`, 272 | hash | whether its next update kills it |
| `structure` | bit 29 | `Unit.immobile`, 272 | hash | whether it is a building |
| `armed` | bit 31 | `Unit.armed`, 272 | hash | whether it is armed |
| `flying` | air | `Unit.mode`, 272 | hash | whether it is in the air now |
| `selectable` | bit 5 | `Unit.selectable`, 272 | hash | whether a player can select it |
| `active` | bit 0 | `Unit.activate_bit0`, 270 | hash | whether it is switched on |
| `armored` | bit 1 | `Unit.activate_bit1`, 270 | hash | whether its type's `damageModifier` scales the damage it takes now |
| `cloaked` | bit 2 | `Unit.activate_bit2`, 270 | hash | whether it is cloaked now |
| `cloakOrder` | bit 11 | `Unit.cloakOn`, 272 | hash | whether it is ordered to cloak |
| `working` | bit 3 | `Unit.activate_bit3`, 270 | hash, trial | whether it is building something |
| `moveOrder` | bits 18 and 19 | `Unit.moveOrder`, 272 | hash | its movement stance: 0 hold position, 1 maneuver, 2 roam |
| `fireOrder` | bits 20 and 21 | `Unit.fireOrder`, 272 | hash | its fire stance: 0 hold fire, 1 return fire, 2 fire at will |
| `cellX` | i16 | `Unit.cell`, 118 | hash | the column of the north-west cell of its footprint |
| `cellZ` | i16 | `Unit.cell`, 120 | hash | the row of the same cell |
| `footprintX` | i16 | `Unit.footprint`, 126 | hash | how many columns of cells its footprint has |
| `footprintZ` | i16 | `Unit.footprint`, 128 | hash | how many rows of cells its footprint has |
| `carrier` | unit | `Unit.carrier`, 134 | hash | the unit that carries it |
| `carrierPiece` | piece | `Unit.transportPiece`, 249 | hash, trial | the piece of its carrier that it hangs on |
| `cargo` | unit | `Unit.cargo`, 138 | hash | the first unit it carries |
| `nextUnit` | unit | `Unit.cargoNext`, 142 | hash | of a carried unit, the next one its carrier carries; of any other, the next one in the same square of the unit grid (`Read.cell`'s `firstUnit` is the first) |
| `attacker` | unit | `Unit.attacker`, 240 | hash | the unit that last damaged it |
| `attackerOwner` | player | `Unit.lastAttackerSlot`, 244 | hash, trial | the player whose unit last damaged it |
| `damageKind` | u8 | `Unit.lastDamageType`, 245 | hash, trial | the `damageKind` of the last damage it took |
| `damagedTimer` | u8 | `Unit.recentlyDamagedTimer`, 250 | hash, trial | how many more ticks it counts as just damaged: 240 after a hit, then down to 0 |
| `cloakTick` | i32 | `Unit.workTime`, 176 | hash, trial | the tick until which an enemy that came near keeps it from cloaking |
| `metalYield` | f32 | `Unit.extraction`, 88 | hash, trial | the metal its place gives it, when its type extracts metal |
| `buildStance` | bit 0 | `Unit.bit0`, 271 | hash, trial | whether its script has it ready to build (unit value 5) |
| `busy` | bit 1 | `Unit.bit1`, 271 | hash, trial | whether its script has it busy (unit value 6) |
| `yardOpen` | bit 2 | `Unit.bit2`, 271 | hash | whether its yard is open (unit value 18) |
| `group` | i32 | `Unit.group`, 172 | hash, trial | the squad a computer player has it in, 0 for none yet |

**`Read.slot`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `weapon` | weapon | `UnitWeaponSlot.weapon`, 12 | hash | its weapon |
| `reload` | u16 | `UnitWeaponSlot.reloadTimer`, 20 | sim | the ticks left of its reload, 0 when it is ready |
| `stockpile` | u8 | `UnitWeaponSlot.stockpile`, 26 | hash | the shots it has in stock |
| `target` | aimed unit | `UnitWeaponSlot.aimTargetXOrUnitId`, 0 | hash | the unit it aims at; `nil` for none and for a place |
| `targetX` | aimed place | `UnitWeaponSlot.aimTargetXOrUnitId`, 0 | hash | the x of the place it aims at, in world pixels; `nil` when it aims at a unit or at nothing |
| `targetZ` | aimed place | `UnitWeaponSlot.aimTargetZOrUnitSentinel`, 2 | hash | the z of the same place |
| `heading` | u16 | `UnitWeaponSlot.fireHeading`, 22 | sim, trial | the heading of its last aim or shot, 65536 to a full turn: a turret's aim counts from its unit's `heading`, and after it fires, as for any other weapon, from where `heading` 0 is |
| `pitch` | i16 | `UnitWeaponSlot.firePitch`, 24 | sim, trial | the pitch of its last aim, 65536 to a full turn |

**`Read.order`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `kind` | u8 | `Order.kind`, 4 | sim | its kind, a number of the order type table |
| `name` | order name | `Order.kind`, 4 | sim | its kind's name, such as `Move_Ground`; empty for kind 0 |
| `target` | unit | `Order.target`, 22 | hash | the unit it is about |
| `x` | fixed | `Order.pos`, 34 | hash | the place it is about, in world pixels; 0.0 when it has none |
| `y` | fixed | `Order.pos`, 38 | hash | the height of the same place |
| `z` | fixed | `Order.pos`, 42 | hash | the z of the same place |
| `type` | ordered type | `Order.unitType`, 54 | sim | the unit type it builds; `nil` when it builds none |
| `count` | ordered count | `Order.count`, 58 | sim, trial | how many a factory's build order still has to build; `nil` for any other order |
| `state` | u8 | `Order.state`, 5 | sim, trial | how far it has come, a number that means something else for each kind |
| `created` | i32 | `Order.created`, 70 | sim, trial | the tick it was given |

**`Read.shot`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `weapon` | weapon | `Projectile.type_`, 0 | hash | its weapon |
| `owner` | player | `Projectile.owner`, 102 | hash | the player whose unit fired it |
| `attacker` | unit | `Projectile.attacker`, 82 | hash | the unit that fired it |
| `x` | fixed | `Projectile.position`, 4 | hash | its place from the map's west edge, in world pixels |
| `y` | fixed | `Projectile.position`, 8 | hash | its height, in world pixels |
| `z` | fixed | `Projectile.position`, 12 | hash | its place from the map's north edge, in world pixels |
| `targetX` | fixed | `Projectile.target`, 40 | hash | the place it is aimed at, in world pixels |
| `targetY` | fixed | `Projectile.target`, 44 | hash | the height of the same place |
| `targetZ` | fixed | `Projectile.target`, 48 | hash | the z of the same place |
| `target` | unit | `Projectile.targetUnitPtr`, 78 | sim | the unit it follows or was aimed at |
| `startX` | fixed | `Projectile.start`, 16 | sim | the place it was fired from, in world pixels |
| `startY` | fixed | `Projectile.start`, 20 | sim | the height of the same place |
| `startZ` | fixed | `Projectile.start`, 24 | sim | the z of the same place |
| `velocityX` | fixed | `Projectile.direction`, 28 | sim, trial | its movement along x, in world pixels a tick |
| `velocityY` | fixed | `Projectile.direction`, 32 | sim, trial | the same along y |
| `velocityZ` | fixed | `Projectile.direction`, 36 | sim, trial | the same along z |
| `speed` | fixed | `Projectile.speed`, 58 | sim | its speed, in world pixels a tick |
| `heading` | u16 | `Projectile.angles`, 54 | sim, trial | the way it points, 0 to 65535 for a full turn |
| `pitch` | i16 | `Projectile.angles`, 56 | sim, trial | how far it points up or down, 65536 to a full turn |
| `fireTick` | i32 | `Projectile.spawnTick`, 66 | sim, trial | the tick it was fired; of a burst that still fires, the tick of its last shot |
| `endTick` | i32 | `Projectile.time`, 70 | sim, trial | the tick its flight ends, or its engine stops |

**`Read.unitType`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `name` | text 32 | `UnitDef.name`, 0 | load | the name players see |
| `unitname` | text 32 | `UnitDef.unitname`, 32 | load | its internal name, such as `ARMCOM` |
| `description` | text 64 | `UnitDef.description`, 64 | load | its description |
| `side` | text 30 | `UnitDef.side`, 160 | load | its side, such as `ARM` |
| `footprintX` | u16 | `UnitDef.footprintx`, 330 | load | how many columns of cells its footprint has |
| `footprintZ` | u16 | `UnitDef.footprintz`, 332 | load | how many rows of cells its footprint has |
| `health` | i32 | `UnitDef.maxHealth`, 506 | load | the health of a new unit (`maxdamage`) |
| `energy` | f32 | `UnitDef.energyCost`, 390 | load | the energy to build one |
| `metal` | f32 | `UnitDef.metalCost`, 394 | load | the metal to build one |
| `buildTime` | i32 | `UnitDef.buildtime`, 490 | load | the work to build one |
| `workerTime` | u16 | `UnitDef.buildRate`, 510 | load | the work it does in a second as a builder |
| `buildRange` | u16 | `UnitDef.buildRange`, 530 | load | how far from itself it builds, in world pixels (`builddistance`) |
| `builds` | types | `UnitDef.ids`, 342 | load | a list of the unit types it can build, empty for none |
| `healTime` | u16 | `UnitDef.healtimeUnsigned`, 512 | load, trial | its `healtime` |
| `maxSpeed` | fixed | `UnitDef.maxvelocity`, 402 | load | its top speed, in world pixels a tick (`maxvelocity`) |
| `acceleration` | fixed | `UnitDef.acceleration`, 414 | load | the speed it gains in a tick |
| `brakeRate` | fixed | `UnitDef.brakerate`, 410 | load | the speed it loses in a tick when it brakes |
| `turnRate` | u16 | `UnitDef.turnrateUnsigned`, 442 | load | how far it turns in a tick, 65536 to a full turn |
| `moveRate1` | fixed | `UnitDef.moverate1`, 430 | load, trial | the speed above which its script gets `MoveRate2` |
| `moveRate2` | fixed | `UnitDef.moverate2`, 434 | load, trial | the speed above which its script gets `MoveRate3` |
| `bankScale` | fixed | `UnitDef.bankscale`, 418 | load, trial | its `bankscale` |
| `pitchScale` | fixed | `UnitDef.pitchscale`, 422 | load, trial | its `pitchscale` |
| `cruiseAltitude` | i16 | `UnitDef.altitude`, 540 | load | how high it flies, in world pixels (`cruisealt`) |
| `maxSlope` | u8 | `UnitDef.maxslope`, 552 | load | the steepest ground it stands or is built on |
| `maxWaterSlope` | u8 | `UnitDef.maxwaterslope`, 553 | load | the same under water |
| `minWaterDepth` | i16 | `UnitDef.minwaterdepth`, 448 | load | the shallowest water it can be in |
| `maxWaterDepth` | i16 | `UnitDef.maxwaterdepth`, 446 | load | the deepest water it can be in |
| `waterline` | u8 | `UnitDef.draft`, 556 | load | how deep it lies in the water |
| `sight` | u16 | `UnitDef.range`, 514 | load | how far it sees, in world pixels (`sightdistance`) |
| `radar` | u16 | `UnitDef.radardistance`, 516 | load | the range of its radar, in world pixels |
| `sonar` | u16 | `UnitDef.sonardistance`, 518 | load | the range of its sonar |
| `radarJammer` | u16 | `UnitDef.radardistancejam`, 522 | load | the range of its radar jammer |
| `sonarJammer` | u16 | `UnitDef.sonardistancejam`, 524 | load | the range of its sonar jammer |
| `energyMake` | f32 | `UnitDef.energymake`, 450 | load | the energy it makes |
| `energyUse` | f32 | `UnitDef.energyuse`, 454 | load | the energy it uses while switched on; below 0 it makes energy |
| `metalMake` | f32 | `UnitDef.metalmake`, 458 | load | the metal it makes |
| `makesMetal` | u8 | `UnitDef.makesMetal`, 557 | load | the metal it makes from energy |
| `extractsMetal` | f32 | `UnitDef.extractsMetal`, 462 | load | the share of the ground's metal it extracts, 0.0 for none |
| `windGenerator` | f32 | `UnitDef.windgenerator`, 466 | load | the most energy it makes from the wind |
| `tidalGenerator` | f32 | `UnitDef.tidalgenerator`, 470 | load | what it makes of the tide |
| `energyStorage` | f32 | `UnitDef.energystorage`, 482 | load | the energy it stores |
| `metalStorage` | f32 | `UnitDef.metalstorage`, 486 | load | the metal it stores |
| `cloakCost` | f32 | `UnitDef.cloakcost`, 474 | load | the energy it uses while cloaked and still |
| `cloakCostMoving` | f32 | `UnitDef.cloakcostmoving`, 478 | load | the energy it uses while cloaked and moving |
| `cloakDistance` | u16 | `UnitDef.mincloakdistance`, 520 | load | how near an enemy uncloaks it, in world pixels |
| `weapon1` | weapon or none | `UnitDef.weapons`, 494 | load | its first weapon |
| `weapon2` | weapon or none | `UnitDef.weapons`, 498 | load | its second weapon |
| `weapon3` | weapon or none | `UnitDef.weapons`, 502 | load | its third weapon |
| `explodeAs` | weapon or none | `UnitDef.explodeas`, 544 | load | the weapon it dies with |
| `selfDestructAs` | weapon or none | `UnitDef.selfdestructas`, 548 | load | the weapon it destroys itself with |
| `selfDestructTime` | bits 20 to 22 | `UnitDef.selfdestructcountdown`, 581 | load | the seconds of its self-destruct countdown |
| `damageModifier` | fixed | `UnitDef.damagemodifier`, 426 | load | the part of the damage it takes while armored |
| `corpse` | feature type | `UnitDef.corpseUnsigned`, 444 | load | the feature type it leaves behind |
| `transportCapacity` | u8 | `UnitDef.transportcapacity`, 555 | load | how many units it can carry |
| `transportSize` | u8 | `UnitDef.capacity`, 554 | load | the largest footprint it can carry (`transportsize`) |
| `maneuverLeash` | u16 | `UnitDef.maneuverleashUnsigned`, 532 | load, trial | how far it chases from its post, in world pixels (`maneuverleashlength`) |
| `attackRun` | i16 | `UnitDef.attackrunlength`, 534 | load, trial | its `attackrunlength`, in world pixels |
| `kamikazeDistance` | u16 | `UnitDef.kamikazeUnsigned`, 536 | load, trial | how near its target it blows itself up, in world pixels |
| `buildAngle` | u16 | `UnitDef.buildangleUnsigned`, 528 | load, trial | how far the heading of a new one varies, 65536 to a full turn |
| `defaultOrder` | u8 | `UnitDef.defaultmissiontype`, 560 | load, trial | the kind of the order it has when it has no other (`defaultmissiontype`) |
| `sizeX` | fixed | `UnitDef.modelSizeX`, 374 | load, trial | the width of its footprint, in world pixels |
| `sizeY` | fixed | `UnitDef.modelSizeY`, 378 | load, trial | the height of its model, in world pixels |
| `sizeZ` | fixed | `UnitDef.modelSizeZ`, 382 | load, trial | the depth of its footprint, in world pixels |
| `radius` | fixed | `UnitDef.radius`, 386 | load, trial | a third of `sizeX` and `sizeZ` together, the size the game takes it for |
| `mobile` | not 0 | `UnitDef.mobile`, 559 | load | whether it can move (`bmcode`) |
| `moveOrder` | bits 0 and 1 | `UnitDef.b00`, 577 | load | the movement stance of a new one (`standingmoveorder`) |
| `fireOrder` | bits 2 and 3 | `UnitDef.b02`, 577 | load | the fire stance of a new one (`standingfireorder`) |
| `startsCloaked` | bit 4 | `UnitDef.initCloaked`, 577 | load | whether a new one is cloaked (`init_cloaked`) |
| `builder` | bit 6 | `UnitDef.canbuild`, 577 | load | whether it builds |
| `stealth` | bit 8 | `UnitDef.b08`, 577 | load | whether radar and sonar miss it |
| `airBase` | bit 9 | `UnitDef.b09`, 577 | load | whether aircraft land on it for repair (`isairbase`) |
| `targetingUpgrade` | bit 10 | `UnitDef.b10`, 577 | load | whether it lets units shoot at radar contacts (`istargetingupgrade`) |
| `flying` | bit 11 | `UnitDef.flying`, 577 | load | whether it is an aircraft (`canfly`) |
| `hover` | bit 12 | `UnitDef.b12`, 577 | load | whether it moves over water as over land (`canhover`) |
| `teleporter` | bit 13 | `UnitDef.b13`, 577 | load | whether it teleports units |
| `hideDamage` | bit 14 | `UnitDef.b14`, 577 | load | whether other players are not shown its health |
| `shootMe` | bit 15 | `UnitDef.b15`, 577 | load, trial | whether a person's units pick it as a target by themselves, as a computer player's do (`shootme`) |
| `armoredState` | bit 17 | `UnitDef.b17`, 577 | load | whether it has an armored state |
| `activateWhenBuilt` | bit 18 | `UnitDef.b18`, 577 | load | whether a new one is switched on |
| `floater` | bit 19 | `UnitDef.b19`, 577 | load | whether it stays on the water's surface |
| `upright` | bit 20 | `UnitDef.b20`, 577 | load | whether it stays upright on a slope |
| `amphibious` | bit 21 | `UnitDef.b21`, 577 | load | whether it moves on land and under water |
| `isFeature` | bit 24 | `UnitDef.b24`, 577 | load | whether a built one turns into its corpse at once |
| `immuneToParalyzer` | bit 26 | `UnitDef.b26`, 577 | load | whether a paralyzer does nothing to it |
| `hoverAttack` | bit 27 | `UnitDef.b27`, 577 | load | whether an aircraft attacks while it hovers |
| `kamikaze` | bit 28 | `UnitDef.b28`, 577 | load | whether it attacks by blowing itself up |
| `antiWeapons` | bit 29 | `UnitDef.b29`, 577 | load | whether it shoots down weapons |
| `digger` | bit 30 | `UnitDef.b30`, 577 | load, trial | whether part of it lies in the ground |
| `onOffable` | bit 2 | `UnitDef.c02`, 581 | load | whether a player can switch it on and off |
| `canStop` | bit 3 | `UnitDef.c03`, 581 | load | whether it takes a stop order |
| `canAttack` | bit 4 | `UnitDef.c04`, 581 | load | whether it takes an attack order |
| `canGuard` | bit 5 | `UnitDef.c05`, 581 | load | whether it takes a guard order |
| `canPatrol` | bit 6 | `UnitDef.c06`, 581 | load | whether it takes a patrol order |
| `canMove` | bit 7 | `UnitDef.c07`, 581 | load | whether it takes a move order |
| `canLoad` | bit 8 | `UnitDef.c08`, 581 | load | whether it loads other units |
| `canReclaim` | bit 9 | `UnitDef.c09`, 581 | load | whether it reclaims (`canreclamate`) |
| `canResurrect` | bit 11 | `UnitDef.c11`, 581 | load | whether it resurrects wrecks |
| `canCapture` | bit 12 | `UnitDef.capture`, 581 | load | whether it captures units |
| `canCloak` | bit 13 | `UnitDef.c13`, 581 | load | whether it can cloak: its `cloakCost` is above 0.0 |
| `canDgun` | bit 14 | `UnitDef.c14`, 581 | load | whether it has a special weapon fired by an order of its own (`candgun`) |
| `commander` | bit 18 | `UnitDef.c18`, 581 | load | whether it is a commander |
| `cantBeTransported` | bit 19 | `UnitDef.c19`, 581 | load | whether no unit can carry it |

**`Read.weapon`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `name` | text 32 | `WeaponDef.name`, 0 | load | its name, such as `ARM_LASER` |
| `description` | text 64 | `WeaponDef.description`, 32 | load | the name players see (its `name` key) |
| `range` | i32 | `WeaponDef.range`, 220 | load | its range, in world pixels |
| `coverage` | i32 | `WeaponDef.coverage`, 224 | load | how far an interceptor protects, in world pixels |
| `reload` | u16 | `WeaponDef.reloadTime`, 228 | load | the ticks of its reload |
| `damage` | u16 | `WeaponDef.damage`, 212 | load | its damage to a unit type that its file doesn't name (`default`) |
| `area` | u16 | `WeaponDef.areaOfEffect`, 214 | load | the width of its explosion, in world pixels |
| `edgeDamage` | f32 | `WeaponDef.edgeDamage`, 216 | load | the part of its damage at the explosion's edge (`edgeeffectiveness`) |
| `energyPerShot` | f32 | `WeaponDef.energyPerShot`, 192 | load | the energy a shot costs |
| `metalPerShot` | f32 | `WeaponDef.metalPerShot`, 196 | load | the metal a shot costs |
| `speed` | fixed | `WeaponDef.speed`, 104 | load | the top speed of a shot, in world pixels a tick (`weaponvelocity`) |
| `startSpeed` | fixed | `WeaponDef.startSpeed`, 108 | load | the speed a shot starts with, in world pixels a tick |
| `acceleration` | fixed | `WeaponDef.acceleration`, 112 | load | the speed a shot gains in a tick |
| `turnRate` | u16 | `WeaponDef.turnRate`, 232 | load | how far a guided shot turns in a tick, 65536 to a full turn |
| `burst` | u16 | `WeaponDef.burst`, 234 | load | the shots of a burst |
| `burstRate` | u16 | `WeaponDef.burstRate`, 236 | load | the ticks between the shots of a burst |
| `spray` | u16 | `WeaponDef.spread`, 238 | load | how far the shots of a burst spread, 65536 to a full turn (`sprayangle`) |
| `duration` | u16 | `WeaponDef.duration`, 240 | load | the ticks a beam lasts |
| `lifetime` | u16 | `WeaponDef.lifetime`, 230 | load | the ticks a shot lives (`weapontimer`) |
| `randomDecay` | u16 | `WeaponDef.lifeRand`, 242 | load, trial | how far the lifetime of a burst's shots varies, in ticks |
| `flightTime` | u16 | `WeaponDef.flightTime`, 252 | load, trial | the ticks of a two-phase shot's second phase |
| `accuracy` | i16 | `WeaponDef.accuracy`, 260 | load | how far a shot may miss, 65536 to a full turn |
| `tolerance` | u16 | `WeaponDef.tolerance`, 262 | load | how far off its aim it still fires, 65536 to a full turn |
| `pitchTolerance` | u16 | `WeaponDef.pitchTolerance`, 264 | load | the same for the pitch alone; 0 takes `tolerance` |
| `minPitch` | f32 | `WeaponDef.pitch`, 200 | load, trial | the lowest its barrel points, in radians (`minbarrelangle`) |
| `fireStarter` | u8 | `WeaponDef.fireStarter`, 267 | load | how likely it sets a feature on fire, in percent |
| `lineOfSight` | bit 0 | `WeaponDef.flags`, 273 | load | whether its shot flies straight (`lineofsight`) |
| `ballistic` | bit 1 | `WeaponDef.flags`, 273 | load | whether its shot flies in an arc |
| `beam` | bit 3 | `WeaponDef.flags`, 273 | load | whether it is a beam (`beamweapon`) |
| `vlaunch` | bit 4 | `WeaponDef.flags`, 273 | load | whether its shot starts straight up |
| `meteor` | bit 5 | `WeaponDef.flags`, 273 | load, trial | whether it is a meteor |
| `noRadar` | bit 6 | `WeaponDef.flags`, 273 | load | whether radar doesn't show its shot |
| `paralyzer` | bit 7 | `WeaponDef.flags`, 273 | load | whether it paralyzes instead of damaging |
| `dropped` | bit 8 | `WeaponDef.flags`, 273 | load | whether it is a bomb |
| `guided` | bit 12 | `WeaponDef.flags`, 273 | load | whether its shot steers (`guidance`) |
| `tracks` | bit 13 | `WeaponDef.flags`, 273 | load | whether its shot follows its target |
| `unitsOnly` | bit 14 | `WeaponDef.flags`, 273 | load | whether its shot passes through features |
| `groundBounce` | bit 15 | `WeaponDef.flags`, 273 | load | whether its shot bounces off the ground |
| `waterWeapon` | bit 16 | `WeaponDef.flags`, 273 | load | whether its shot goes through water |
| `toAir` | bit 17 | `WeaponDef.flags`, 273 | load | whether it shoots at aircraft alone (`toairweapon`) |
| `turret` | bit 19 | `WeaponDef.flags`, 273 | load | whether it turns on its unit |
| `selfPropelled` | bit 20 | `WeaponDef.flags`, 273 | load | whether its shot has an engine (`selfprop`) |
| `noExplode` | bit 22 | `WeaponDef.flags`, 273 | load | whether its shot goes on after a hit |
| `burnBlow` | bit 23 | `WeaponDef.flags`, 273 | load | whether its shot explodes at the end of its range |
| `twoPhase` | bit 24 | `WeaponDef.flags`, 273 | load | whether its shot flies in two phases |
| `cruise` | bit 25 | `WeaponDef.flags`, 273 | load | whether its shot flies high to its target before it comes down |
| `commandFire` | bit 26 | `WeaponDef.flags`, 273 | load | whether it fires only at an order |
| `noAutoRange` | bit 27 | `WeaponDef.flags`, 273 | load, trial | whether its shot goes on past its range |
| `stockpiled` | bit 28 | `WeaponDef.flags`, 273 | load | whether its shots are built first (`stockpile`) |
| `targetable` | bit 29 | `WeaponDef.flags`, 273 | load | whether an interceptor can shoot it down |
| `interceptor` | bit 30 | `WeaponDef.flags`, 273 | load | whether it shoots down targetable shots |

**`Read.player`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `name` | text 30 | `Player.name`, 43 | hash | the player's name |
| `controller` | u8 | `Player.type_`, 115 | hash | who plays it: 1 a person, 2 the computer |
| `side` | info | `PlayerInfo.side`, 149 | load | its side, a number: 0 Arm, 1 Core in the game's own data |
| `color` | info | `PlayerInfo.color`, 150 | load | its color, 0 to 9 |
| `energy` | f32 | `Player.energy`, 140 | hash | the energy it has |
| `metal` | f32 | `Player.metal`, 152 | hash | the metal it has |
| `energyCapacity` | f32 | `Player.energyCapacity`, 164 | hash | the energy it can store |
| `metalCapacity` | f32 | `Player.metalCapacity`, 168 | hash | the metal it can store |
| `energyIncome` | f32 | `Player.energyIncome`, 144 | hash | the energy it makes in a second |
| `metalIncome` | f32 | `Player.metalIncome`, 156 | hash | the metal it makes in a second |
| `energyUsage` | f32 | `Player.energyUsage`, 148 | hash | the energy it asks for in a second |
| `metalUsage` | f32 | `Player.metalUsage`, 160 | hash | the metal it asks for in a second |
| `energyMade` | f64 | `Player.totalEnergyProduced`, 172 | hash | the energy it has made in the match |
| `metalMade` | f64 | `Player.totalMetalProduced`, 180 | hash | the metal it has made in the match |
| `energyUsed` | f64 | `Player.totalEnergyConsumed`, 188 | hash | the energy it has used in the match |
| `metalUsed` | f64 | `Player.totalMetalConsumed`, 196 | hash | the metal it has used in the match |
| `energyWasted` | f64 | `Player.energyWasted`, 204 | hash | the energy it had no room for |
| `metalWasted` | f64 | `Player.metalWasted`, 212 | hash | the metal it had no room for |
| `energyBonus` | f32 | `Player.energyStorageBonus`, 220 | hash, trial | the energy it can store without any unit |
| `metalBonus` | f32 | `Player.metalStorageBonus`, 224 | hash, trial | the metal it can store without any unit |
| `energyKept` | f32 | `Player.shareEnergy`, 232 | hash, trial | the energy above which it shares with its allies |
| `metalKept` | f32 | `Player.shareMetal`, 228 | hash, trial | the metal above which it shares with its allies |
| `kills` | i16 | `Player.kills`, 252 | hash | the units it has killed |
| `losses` | i16 | `Player.losses`, 254 | hash | the units it has lost |
| `commanderKills` | i16 | `Player.commanderKills`, 260 | hash | the commanders it has killed |
| `commanderLosses` | i16 | `Player.commanderLosses`, 262 | hash | the commanders it has lost |
| `unitCount` | u16 | `Player.unitCount`, 324 | hash | the units it has |
| `unitsCreated` | i32 | `Player.unitsCreated`, 320 | hash | the units it has had |
| `firstUnit` | u16 | `Player.firstIndex`, 111 | hash | the lowest unit number its units can have |
| `lastUnit` | u16 | `Player.lastIndex`, 113 | hash | the highest unit number its units can have |
| `allied` | players | `Player.allied`, 264 | hash | for each player's number, whether this one is allied to it |
| `alliedBy` | players | `Player.alliedBy`, 275 | hash | for each player's number, whether that one is allied to this one |
| `sharesSight` | players | `Player.shareLos`, 286 | hash, trial | for each player's number, the mark that sight is shared with it |
| `sharesMap` | players | `Player.shareMapping`, 308 | hash, trial | for each player's number, the mark that the explored map is shared with it |
| `rank` | u8 | `Player.rank`, 328 | hash, trial | its place in the match, 0 for the first |
| `team` | u8 | `Player.alliance`, 319 | hash, trial | the team it chose before the match, 5 for none |

**`Read.game`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `tick` | i32 | `Game.ticks`, 232007 | hash | the tick, 30 to a second of the match |
| `cellsX` | i32 | `Game.width`, 82483 | load | how many columns of cells the map has, each 16 world pixels wide |
| `cellsZ` | i32 | `Game.height`, 82487 | load | how many rows of cells the map has |
| `playableX` | i32 | `Game.mapWidth`, 82475 | sim, trial | the world pixels from the west edge that units can use |
| `playableZ` | i32 | `Game.mapHeight`, 82479 | sim, trial | the world pixels from the north edge that units can use |
| `seaLevel` | u8 | `Game.seaLevel`, 82559 | sim | the height of the sea, in world pixels |
| `gravity` | fixed | `Game.gravity`, 82531 | load | the speed that a falling thing gains in a tick, in world pixels a tick |
| `tidal` | f32 | `Game.tidal`, 82535 | load | the strength of the tide, which `tidalGenerator` is multiplied by |
| `windMin` | i32 | `Game.windSpeedMin`, 82523 | hash | the least `windSpeed` of the map |
| `windMax` | i32 | `Game.windSpeedMax`, 82527 | hash | the most `windSpeed` of the map |
| `windSpeed` | i32 | `Game.windSpeed`, 229082 | hash | the speed of the wind now, in the map's own numbers |
| `windStrength` | f32 | `Game.windStrength`, 229086 | hash | the strength of the wind now, which `windGenerator` is multiplied by |
| `windDirection` | u16 | `Game.windDirection`, 229080 | hash | the way the wind blows to, as a unit's `heading`: 0 to 65535 for a full turn |
| `unitSlots` | u16 | `Game.poolCount`, 82769 | load | one more than the highest unit number there can be |
| `unitsPerPlayer` | u16 | `Game.unitsPerPlayer`, 82767 | load | how many units a player can have |
| `unitTypes` | i32 | `Game.unitDefCount`, 82831 | load | one more than the highest unit type number |
| `featureTypes` | i32 | `Game.featureCount`, 82515 | load | one more than the highest feature type number |
| `shots` | i32 | `Game.projectileCount`, 82419 | sim | one more than the highest number of a shot in the air now |
| `players` | u16 | `Game.numPlayers`, 10812 | hash | how many players the match has |
| `difficulty` | i32 | `Game.difficulty`, 229102 | load | how hard the computer players are: 0 easy, 1 medium, 2 hard |
| `commanderDeath` | i32 | `Game.commanderDeath`, 229110 | load, trial | what a commander's death does: 2 lets the player start again |

**`Read.cell`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `height` | u8 | `Cell.height`, 4 | hash | the ground's height at its north-west corner, in world pixels |
| `low` | u8 | `Cell.low`, 6 | hash | the lowest of the ground's height at its four corners |
| `high` | u8 | `Cell.high`, 5 | hash | the highest of the same |
| `metal` | u8 | `Cell.metal`, 7 | hash | the metal in its ground |
| `unit` | unit number | `Cell.unit`, 0 | hash | the unit that stands on it |
| `airUnit` | unit number | `Cell.unit2`, 2 | hash | the aircraft in the air that holds it |
| `feature` | cell's feature | `Cell.feature`, 8 | hash | the type of the feature that covers it |
| `firstUnit` | square's units | `SpatialBucket.head`, 6 | sim | the first unit in the square of the unit grid that it lies in; `Read.unit`'s `nextUnit` gives the rest |

**`Read.feature`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `type` | feature type | `Cell.feature`, 8 | hash | its feature type |
| `cx` | place 0 | `Cell.feature`, 8 | hash | the column of the north-west cell of its footprint |
| `cz` | place 1 | `Cell.feature`, 8 | hash | the row of the same cell |
| `x` | place 2 | `Cell.feature`, 8 | hash | the middle of its footprint from the map's west edge, in world pixels |
| `y` | place 3 | `Cell.feature`, 8 | hash | the ground's height there |
| `z` | place 4 | `Cell.feature`, 8 | hash | the middle of its footprint from the map's north edge, in world pixels |
| `owner` | owner | `Cell.owner`, 12 | hash, trial | the player it belongs to, for a wreck |
| `damage` | damage | `Spot.damage`, 38 | hash, trial | the damage it has taken; `nil` for a flat picture that burns or is being reclaimed, which keeps none |
| `burning` | burning | `Spot.flags`, 47 | hash | whether it is on fire |

**`Read.featureType`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `name` | text 128 | `Feature.name`, 0 | load | its name |
| `description` | text 20 | `Feature.description`, 128 | load | the name players see |
| `footprintX` | u16 | `Feature.footprintX`, 148 | load | how many columns of cells its footprint has |
| `footprintZ` | u16 | `Feature.footprintZ`, 150 | load | how many rows of cells its footprint has |
| `height` | u8 | `Feature.height`, 250 | load | its height, in world pixels |
| `energy` | f32 | `Feature.energy`, 236 | load | the energy that reclaiming it gives |
| `metal` | f32 | `Feature.metal`, 240 | load | the metal that reclaiming it gives |
| `health` | u16 | `Feature.damage`, 234 | load | the damage that destroys it (`damage`) |
| `blocking` | bit 6 | `Feature.blocking`, 254 | load | whether units can't pass it |
| `reclaimable` | bit 7 | `Feature.reclaimable`, 254 | load | whether a unit can reclaim it |
| `autoReclaimable` | bit 8 | `Feature.autoreclaimable`, 254 | load | whether units reclaim it by themselves |
| `indestructible` | bit 9 | `Feature.indestructible`, 254 | load | whether damage does nothing to it |
| `geothermal` | bit 5 | `Feature.geothermal`, 254 | load | whether it is a geothermal vent |
| `flammable` | bit 4 | `Feature.flamable`, 254 | load | whether it can burn (`flamable`) |
| `burnWeapon` | weapon or none | `Feature.burnweapon`, 228 | load | the weapon its fire hits its surroundings with |
| `burnTime` | u16 | `Feature.burnTime`, 232 | load, trial | how long it burns before the fire spreads, in ticks (`sparktime`) |
| `spreadChance` | u8 | `Feature.spreadChance`, 251 | load | how likely its fire spreads, in percent |
| `seedChance` | u8 | `Feature.seedChance`, 252 | load, trial | how likely it makes a new one of itself (`reproduce`) |
| `seedArea` | u8 | `Feature.seedSpread`, 253 | load, trial | how far from it the new one stands (`reproducearea`) |
| `dead` | feature type | `Feature.dead`, 244 | load | the feature type it becomes when it is destroyed |
| `burnt` | feature type | `Feature.burnt`, 246 | load | the feature type it becomes when it has burnt |
| `reclaimed` | feature type | `Feature.reclamate`, 248 | load | the feature type it becomes when it is reclaimed |

**`Read.piece`**

| Field | Value | From | Class | Meaning |
| --- | --- | --- | --- | --- |
| `moveX` | fixed | `ModelPiece.rot_x`, 4 | hash | how far its script has moved it along x, in world pixels |
| `moveY` | fixed | `ModelPiece.rot_y`, 8 | hash | the same along y |
| `moveZ` | fixed | `ModelPiece.rot_z`, 12 | hash | the same along z |
| `turnX` | i16 | `ModelPiece.short_10`, 16 | hash | how far its script has turned it about x, 65536 to a full turn |
| `turnY` | i16 | `ModelPiece.short_12`, 18 | hash | the same about y |
| `turnZ` | i16 | `ModelPiece.short_14`, 20 | hash | the same about z |
| `visible` | bit 0 | `ModelPiece.flags`, 40 | hash | whether its script shows it |

<!-- end of fields -->

## 5. Exactness

Each field is the same on every machine, by its class:

- **hash**: the sync hash takes in every bit that the value is made of (`specs/engine-play.md`), so a difference is a
  desync whether or not a script reads it. A bit that the hash leaves out is in no field of this class.
- **load**: only the match load writes it, from files, a mod set and a lobby that are the same on every machine, and nothing
  writes it later.
- **sim**: the hash leaves it out, because one module alone reads it or because hashed state gives it. Only the modules'
  own code writes it, from state that the hash covers. A difference would show in the hash once that module acts on it.

What belongs to one machine has no name here: who plays at it (`Game.localPlayer`, `Game.playerIndex`), what its player has
selected, bits 8 to 10 of `Unit.flags` (what is on the viewed player's radar and sonar or jammed for it), the display's
timers, positions that only drawing works out, the speed of the match, the settings and the network's bookkeeping. A
name for one is the error of any wrong name.

The results of `fixed` are exact: a float holds every 32-bit integer divided by 65536. `Read.units`, `Read.shots` and
`Read.features` make their tables in the order of their results, so an arena is the same on every machine.

## 6. Quirks

- Slots 0 to 2 of `Read.slot` and the shots 0 to 299 are numbered from 0, as the hooks give them; orders from 1, as a queue
  is counted.
- A unit's number is used again after the unit is gone. `attacker` of a unit, and `target` of a shot, are not cleared
  when the unit they name dies: they then give `nil` while its slot is empty, and after that the number of the next
  unit that takes the slot. A unit's shots are removed when it dies.
- A shot's number is its place in the table of shots, and it changes while the shot flies: the table is packed as
  shots end (`specs/weapons.md`, "Compacting the projectile table"), and each shot after the one that ended moves down.
- A field of a shot that its kind of weapon doesn't set, such as `targetX` of a dropped bomb, holds what an earlier
  shot at the same number left there: the same on every machine, and of no meaning.
- `Read.unit(u, "health")` is signed, as `Unit.health` gives it: a unit that just died may have less than 0.
- `Read.order` has the queue of orders that a player gives. What a unit does by itself beside them (`Unit.list2`: its
  self-destruction and its weapons' stockpiling) is not in it.
- `Read.cell`'s `firstUnit` lists a unit in the square that its middle is in. A unit that is carried is in none.

## 7. Examples

1. **A unit and its type.** Unit 2, of type 7, has `UnitMotion.speed` 0x18000, and its type `maxSpeed` 0x20000:
   `Read.unit(2, "type", "speed")` gives `7` and `1.5`, and `Read.unitType(7, "maxSpeed")` gives `2.0`.
2. **An income.** `Read.player(0, "metalIncome", "energyIncome")` gives the two floats `metalIncome` and `energyIncome` of
   player 0's record.
3. **A wrong name.** `Read.unit(2, "helth")` raises `Read.unit: no field 'helth'`, and so does `Read.unit(3, "helth")` for a
   slot with no unit, where `Read.unit(3, "health")` gives `nil`.
4. **Lists.** With units 2, 5 and 9 of players 0, 1 and 1, and only unit 9 attacked, by unit 2:
   `Read.units({"owner", "attacker"})` gives `{2, 5, 9}`, `{0, 1, 1}` and `{false, false, 2}`; with a second argument
   1 it gives `{5, 9}`, `{1, 1}` and `{false, 2}`.
5. **A feature.** A feature of type 0, 2 by 3 cells, has its first cell at (4, 5). `Read.feature(5, 7, "type", "cx", "cz", "x", "z")`
   gives `0`, `4`, `5`, `80.0` and `104.0`, and `Read.features(5, 6, 5, 7)` three empty lists: its first cell is not
   in the rectangle.

**Not covered:** the reads are new to btm, so the kit's gate judges none of them.

## 8. Kit version

Kit `interfaces-v239` and `reference-traces-v116`, for the kit's names this spec uses: `kit:layout.json`. The `lua` interface is
btm's own and is not in the kit.
