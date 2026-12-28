/* The fields that Read gives a match script (specs/lua-read.md). This is the only list of them: read.c reads by it,
 * tools/modding_reference.py makes the documents' tables from it, and core/src/play/read_fields_test.rs checks it against
 * core/src/play/layout_gen.rs and the sync hash.
 *
 * F(record, name, kind, source, offset, arg, class, mark, "meaning"): Read.<record>'s field <name> is the value of the
 * layout's field <source> at <offset>.
 *
 * kind, how the bytes are read (read.c, push_field):
 *   U8 U16 I16 I32      an integer
 *   F32 F64             a float
 *   FIX                 32 bits with 16 of fraction, as a float
 *   YES8 YESF           whether the 8 bits or the float are not 0, a boolean
 *   FLAG                bit <arg> of the word at <offset>, a boolean
 *   BITS2 BITS3         the two or three bits from bit <arg> of the word, an integer
 *   AIR                 whether the two low bits are 2, a boolean
 *   TEXT                <arg> bytes up to a 0, a string
 *   UNIT                a reference to a unit, as its number; nil for none
 *   UNITID              a unit's number in 16 bits; nil for 0
 *   TYPE                a unit type's number in 16 bits; nil for 0
 *   TYPES               the unit types a type builds, a list
 *   WEAPON              a reference to a weapon, as its ID; nil for none
 *   ARM                 the same, and nil for weapon 0 too, which stands for none in a unit type
 *   FEATURE             a feature type's number in 16 bits; nil for the markers from 0xfffb
 *   PLAYER              a player's number in 8 bits; nil from 10
 *   PIECE               a piece's number in 8 bits; nil for 255
 *   PLAYERS             ten bytes, a table of booleans with the players' numbers 0 to 9 as its keys
 *   MOTION              FIX of the unit's motion record; nil for a unit with none
 *   INFO                U8 of the player's info record; nil for a player with none
 *   and the rest, which are one field's own: read.c says what each does.
 *
 * class, why every machine reads the same value (the test holds each to what it says):
 *   hash   the sync hash covers it
 *   load   it is written while the match loads, from data that is the same on every machine, and never after
 *   sim    only the match's own modules write it, from state the hash covers; the hash leaves it out because one module
 *          alone reads it, or because what the hash covers gives it
 *
 * mark: sure for a promised name, trial for one that may still change.
 *
 * REFUSED(record, "reason", "field field ..."): the layout's fields that Read doesn't give. Every field of a record that
 * F or REFUSED names must be in one of the two. A field whose name starts with pad_ or unknown_ has no meaning in the
 * layout and needs no line. */

/* ---- Read.unit(u, field): a unit (specs/units.md, section 3) */
F(unit, type, TYPE, Unit.unitDefIndex, 166, 0, hash, sure, "its unit type")
F(unit, owner, U8, Unit.playerIndex, 255, 0, hash, sure, "the number of the player it belongs to")
F(unit, x, FIX, Unit.pos, 106, 0, hash, sure, "its place from the map's west edge, in world pixels")
F(unit, y, FIX, Unit.pos, 110, 0, hash, sure, "its height, in world pixels")
F(unit, z, FIX, Unit.pos, 114, 0, hash, sure, "its place from the map's north edge, in world pixels")
F(unit, heading, U16, Unit.heading, 102, 0, hash, sure, "the way it faces, 0 to 65535 for a full turn")
F(unit, pitch, I16, Unit.pitch, 104, 0, hash, sure, "its lean forward or back, 65536 to a full turn")
F(unit, bank, I16, Unit.bank, 100, 0, hash, sure, "its lean to a side, 65536 to a full turn")
F(unit, speed, MOTION, UnitMotion.speed, 32, 0, hash, sure, "its speed, in world pixels a tick; `nil` for a unit that can't move")
F(unit, velocityX, MOTION, UnitMotion.velocity, 8, 0, hash, sure, "its movement along x, in world pixels a tick; `nil` for a unit that can't move")
F(unit, velocityY, MOTION, UnitMotion.velocity, 12, 0, hash, sure, "the same along y")
F(unit, velocityZ, MOTION, UnitMotion.velocity, 16, 0, hash, sure, "the same along z")
F(unit, health, I16, Unit.health, 264, 0, hash, sure, "its health; its type's `health` is the most it can have")
F(unit, kills, U16, Unit.killCount, 184, 0, hash, sure, "the units it has killed")
F(unit, building, YESF, Unit.buildLeft, 260, 0, hash, sure, "whether it is under construction")
F(unit, buildLeft, F32, Unit.buildLeft, 260, 0, hash, sure, "the part of it still to build, from 1.0 down to 0.0")
F(unit, alive, FLAG, Unit.alive, 272, 28, hash, sure, "whether it is alive")
F(unit, dying, FLAG, Unit.killPending, 272, 14, hash, sure, "whether its next update kills it")
F(unit, structure, FLAG, Unit.immobile, 272, 29, hash, sure, "whether it is a building")
F(unit, armed, FLAG, Unit.armed, 272, 31, hash, sure, "whether it is armed")
F(unit, flying, AIR, Unit.mode, 272, 0, hash, sure, "whether it is in the air now")
F(unit, selectable, FLAG, Unit.selectable, 272, 5, hash, sure, "whether a player can select it")
F(unit, active, FLAG, Unit.activate_bit0, 270, 0, hash, sure, "whether it is switched on")
F(unit, armored, FLAG, Unit.activate_bit1, 270, 1, hash, sure, "whether its type's `damageModifier` scales the damage it takes now")
F(unit, cloaked, FLAG, Unit.activate_bit2, 270, 2, hash, sure, "whether it is cloaked now")
F(unit, cloakOrder, FLAG, Unit.cloakOn, 272, 11, hash, sure, "whether it is ordered to cloak")
F(unit, working, FLAG, Unit.activate_bit3, 270, 3, hash, trial, "whether it is building something")
F(unit, moveOrder, BITS2, Unit.moveOrder, 272, 18, hash, sure, "its movement stance: 0 hold position, 1 maneuver, 2 roam")
F(unit, fireOrder, BITS2, Unit.fireOrder, 272, 20, hash, sure, "its fire stance: 0 hold fire, 1 return fire, 2 fire at will")
F(unit, cellX, I16, Unit.cell, 118, 0, hash, sure, "the column of the north-west cell of its footprint")
F(unit, cellZ, I16, Unit.cell, 120, 0, hash, sure, "the row of the same cell")
F(unit, footprintX, I16, Unit.footprint, 126, 0, hash, sure, "how many columns of cells its footprint has")
F(unit, footprintZ, I16, Unit.footprint, 128, 0, hash, sure, "how many rows of cells its footprint has")
F(unit, carrier, UNIT, Unit.carrier, 134, 0, hash, sure, "the unit that carries it")
F(unit, carrierPiece, PIECE, Unit.transportPiece, 249, 0, hash, trial, "the piece of its carrier that it hangs on")
F(unit, cargo, UNIT, Unit.cargo, 138, 0, hash, sure, "the first unit it carries")
F(unit, nextUnit, UNIT, Unit.cargoNext, 142, 0, hash, sure, "of a carried unit, the next one its carrier carries; of any other, the next one in the same square of the unit grid (`Read.cell`'s `firstUnit` is the first)")
F(unit, attacker, UNIT, Unit.attacker, 240, 0, hash, sure, "the unit that last damaged it")
F(unit, attackerOwner, PLAYER, Unit.lastAttackerSlot, 244, 0, hash, trial, "the player whose unit last damaged it")
F(unit, damageKind, U8, Unit.lastDamageType, 245, 0, hash, trial, "the `damageKind` of the last damage it took")
F(unit, damagedTimer, U8, Unit.recentlyDamagedTimer, 250, 0, hash, trial, "how many more ticks it counts as just damaged: 240 after a hit, then down to 0")
F(unit, cloakTick, I32, Unit.workTime, 176, 0, hash, trial, "the tick until which an enemy that came near keeps it from cloaking")
F(unit, metalYield, F32, Unit.extraction, 88, 0, hash, trial, "the metal its place gives it, when its type extracts metal")
F(unit, buildStance, FLAG, Unit.bit0, 271, 0, hash, trial, "whether its script has it ready to build (unit value 5)")
F(unit, busy, FLAG, Unit.bit1, 271, 1, hash, trial, "whether its script has it busy (unit value 6)")
F(unit, yardOpen, FLAG, Unit.bit2, 271, 2, hash, sure, "whether its yard is open (unit value 18)")
F(unit, group, I32, Unit.group, 172, 0, hash, trial, "the squad a computer player has it in, 0 for none yet")

REFUSED(Unit, "differs between machines: what this machine's player has selected, sees on radar or sonar, or has open",
        "selected selectState ownerIsLocal panel menu f22_23 f24_25")
REFUSED(Unit, "read through a function of its own", "weapons current field_8 type_ weapon field_16 field_18 f_1b field_1e f_1f field_20 f2c b3a f_3b "
        "weapon2Target weapon2AimCob f48 b56 f_57 list list2")
REFUSED(Unit, "another name of bytes that are read above", "motion speed speed_bits angles xFraction xWhole yFraction yWhole zFraction zWhole "
        "flags activateFlags cobStateFlags view10e team id def player owner")
REFUSED(Unit, "the module that owns it keeps it for itself, and nothing else acts on it",
        "head hoverBobPhase healthPercent prevHealthPercent unfinishedInitZero unusedAccount unusedLosCache unusedLosSightFrame zBufferFlag zBufferBit0")
REFUSED(Unit, "an address, or a mark that only the engine's own bookkeeping needs",
        "spatialBucket script state buildLeftChanged moved carriedNoPiece f26_27 cargoSelectable activate_bit4 bit3")
REFUSED(Unit, "the network's bookkeeping", "netDirtyFlags dirty short postTransferHoldoff")
REFUSED(UnitMotion, "movement keeps it for itself", "obj player movementClass p2 turn field_22 pathLockStamp lastMoveTick flags mode flag rest")
REFUSED(UnitMotion, "another name of bytes that are read above", "speedLow")

/* ---- Read.slot(u, slot, field): a unit's weapon slot (specs/weapons.md and specs/targeting.md, section 3) */
F(slot, weapon, WEAPON, UnitWeaponSlot.weapon, 12, 0, hash, sure, "its weapon")
F(slot, reload, U16, UnitWeaponSlot.reloadTimer, 20, 0, sim, sure, "the ticks left of its reload, 0 when it is ready")
F(slot, stockpile, U8, UnitWeaponSlot.stockpile, 26, 0, hash, sure, "the shots it has in stock")
F(slot, target, SLOT_UNIT, UnitWeaponSlot.aimTargetXOrUnitId, 0, 0, hash, sure, "the unit it aims at; `nil` for none and for a place")
F(slot, targetX, SLOT_PLACE, UnitWeaponSlot.aimTargetXOrUnitId, 0, 0, hash, sure, "the x of the place it aims at, in world pixels; `nil` when it aims at a unit or at nothing")
F(slot, targetZ, SLOT_PLACE, UnitWeaponSlot.aimTargetZOrUnitSentinel, 2, 0, hash, sure, "the z of the same place")
F(slot, heading, U16, UnitWeaponSlot.fireHeading, 22, 0, sim, trial, "the heading of its last aim or shot, 65536 to a full turn: a turret's aim counts from its unit's `heading`, and after it fires, as for any other weapon, from where `heading` 0 is")
F(slot, pitch, I16, UnitWeaponSlot.firePitch, 24, 0, sim, trial, "the pitch of its last aim, 65536 to a full turn")

REFUSED(UnitWeaponSlot, "weapons keeps it for itself", "aimCob muzzleAimFromDeltaZ flags")

/* ---- Read.order(u, n, field): an order in a unit's queue (specs/orders.md, section 3) */
F(order, kind, U8, Order.kind, 4, 0, sim, sure, "its kind, a number of the order type table")
F(order, name, ORDER_NAME, Order.kind, 4, 0, sim, sure, "its kind's name, such as `Move_Ground`; empty for kind 0")
F(order, target, UNIT, Order.target, 22, 0, hash, sure, "the unit it is about")
F(order, x, FIX, Order.pos, 34, 0, hash, sure, "the place it is about, in world pixels; 0.0 when it has none")
F(order, y, FIX, Order.pos, 38, 0, hash, sure, "the height of the same place")
F(order, z, FIX, Order.pos, 42, 0, hash, sure, "the z of the same place")
F(order, type, ORDER_TYPE, Order.unitType, 54, 0, sim, sure, "the unit type it builds; `nil` when it builds none")
F(order, count, ORDER_COUNT, Order.count, 58, 0, sim, trial, "how many a factory's build order still has to build; `nil` for any other order")
F(order, state, U8, Order.state, 5, 0, sim, trial, "how far it has come, a number that means something else for each kind")
F(order, created, I32, Order.created, 70, 0, sim, trial, "the tick it was given")

REFUSED(Order, "differs between machines: only the drawing of a selected unit writes it", "cached")
REFUSED(Order, "orders keeps it for itself, and its meaning changes with the kind",
        "flags low waiting high groups wakeFrame start x z progress range retries capabilities subFlags attached flags_42")
REFUSED(Order, "another meaning, for another kind, of bytes that are read above",
        "type_ id wait weapon elapsed ticks mode done attempts time guardRange approachRadius angle side piece "
        "radius step waitLimit unused duration countdown parity misses")
REFUSED(Order, "how the queue is linked: the numbers of Read.order follow it", "unit source link next")

/* ---- Read.shot(n, field): a shot in the air (specs/weapons.md, section 3) */
F(shot, weapon, WEAPON, Projectile.type_, 0, 0, hash, sure, "its weapon")
F(shot, owner, PLAYER, Projectile.owner, 102, 0, hash, sure, "the player whose unit fired it")
F(shot, attacker, UNIT, Projectile.attacker, 82, 0, hash, sure, "the unit that fired it")
F(shot, x, FIX, Projectile.position, 4, 0, hash, sure, "its place from the map's west edge, in world pixels")
F(shot, y, FIX, Projectile.position, 8, 0, hash, sure, "its height, in world pixels")
F(shot, z, FIX, Projectile.position, 12, 0, hash, sure, "its place from the map's north edge, in world pixels")
F(shot, targetX, FIX, Projectile.target, 40, 0, hash, sure, "the place it is aimed at, in world pixels")
F(shot, targetY, FIX, Projectile.target, 44, 0, hash, sure, "the height of the same place")
F(shot, targetZ, FIX, Projectile.target, 48, 0, hash, sure, "the z of the same place")
F(shot, target, UNIT, Projectile.targetUnitPtr, 78, 0, sim, sure, "the unit it follows or was aimed at")
F(shot, startX, FIX, Projectile.start, 16, 0, sim, sure, "the place it was fired from, in world pixels")
F(shot, startY, FIX, Projectile.start, 20, 0, sim, sure, "the height of the same place")
F(shot, startZ, FIX, Projectile.start, 24, 0, sim, sure, "the z of the same place")
F(shot, velocityX, FIX, Projectile.direction, 28, 0, sim, trial, "its movement along x, in world pixels a tick")
F(shot, velocityY, FIX, Projectile.direction, 32, 0, sim, trial, "the same along y")
F(shot, velocityZ, FIX, Projectile.direction, 36, 0, sim, trial, "the same along z")
F(shot, speed, FIX, Projectile.speed, 58, 0, sim, sure, "its speed, in world pixels a tick")
F(shot, heading, U16, Projectile.angles, 54, 0, sim, trial, "the way it points, 0 to 65535 for a full turn")
F(shot, pitch, I16, Projectile.angles, 56, 0, sim, trial, "how far it points up or down, 65536 to a full turn")
F(shot, fireTick, I32, Projectile.spawnTick, 66, 0, sim, trial, "the tick it was fired; of a burst that still fires, the tick of its last shot")
F(shot, endTick, I32, Projectile.time, 70, 0, sim, trial, "the tick its flight ends, or its engine stops")

REFUSED(Projectile, "weapons keeps it for itself",
        "range nextSmokeTick field_56 interceptedProjectile cellX cellZ radius groundHeightAvg active piece propellerSpin compactIndex flags flagBits")
REFUSED(Projectile, "another name of bytes that are read above", "positionWords targetUnit")

/* ---- Read.unitType(k, field): a unit type (specs/units.md, section 4, "The FBI rules") */
F(unitType, name, TEXT, UnitDef.name, 0, 32, load, sure, "the name players see")
F(unitType, unitname, TEXT, UnitDef.unitname, 32, 32, load, sure, "its internal name, such as `ARMCOM`")
F(unitType, description, TEXT, UnitDef.description, 64, 64, load, sure, "its description")
F(unitType, side, TEXT, UnitDef.side, 160, 30, load, sure, "its side, such as `ARM`")
F(unitType, footprintX, U16, UnitDef.footprintx, 330, 0, load, sure, "how many columns of cells its footprint has")
F(unitType, footprintZ, U16, UnitDef.footprintz, 332, 0, load, sure, "how many rows of cells its footprint has")
F(unitType, health, I32, UnitDef.maxHealth, 506, 0, load, sure, "the health of a new unit (`maxdamage`)")
F(unitType, energy, F32, UnitDef.energyCost, 390, 0, load, sure, "the energy to build one")
F(unitType, metal, F32, UnitDef.metalCost, 394, 0, load, sure, "the metal to build one")
F(unitType, buildTime, I32, UnitDef.buildtime, 490, 0, load, sure, "the work to build one")
F(unitType, workerTime, U16, UnitDef.buildRate, 510, 0, load, sure, "the work it does in a second as a builder")
F(unitType, buildRange, U16, UnitDef.buildRange, 530, 0, load, sure, "how far from itself it builds, in world pixels (`builddistance`)")
F(unitType, builds, TYPES, UnitDef.ids, 342, 0, load, sure, "a list of the unit types it can build, empty for none")
F(unitType, healTime, U16, UnitDef.healtimeUnsigned, 512, 0, load, trial, "its `healtime`")
F(unitType, maxSpeed, FIX, UnitDef.maxvelocity, 402, 0, load, sure, "its top speed, in world pixels a tick (`maxvelocity`)")
F(unitType, acceleration, FIX, UnitDef.acceleration, 414, 0, load, sure, "the speed it gains in a tick")
F(unitType, brakeRate, FIX, UnitDef.brakerate, 410, 0, load, sure, "the speed it loses in a tick when it brakes")
F(unitType, turnRate, U16, UnitDef.turnrateUnsigned, 442, 0, load, sure, "how far it turns in a tick, 65536 to a full turn")
F(unitType, moveRate1, FIX, UnitDef.moverate1, 430, 0, load, trial, "the speed above which its script gets `MoveRate2`")
F(unitType, moveRate2, FIX, UnitDef.moverate2, 434, 0, load, trial, "the speed above which its script gets `MoveRate3`")
F(unitType, bankScale, FIX, UnitDef.bankscale, 418, 0, load, trial, "its `bankscale`")
F(unitType, pitchScale, FIX, UnitDef.pitchscale, 422, 0, load, trial, "its `pitchscale`")
F(unitType, cruiseAltitude, I16, UnitDef.altitude, 540, 0, load, sure, "how high it flies, in world pixels (`cruisealt`)")
F(unitType, maxSlope, U8, UnitDef.maxslope, 552, 0, load, sure, "the steepest ground it stands or is built on")
F(unitType, maxWaterSlope, U8, UnitDef.maxwaterslope, 553, 0, load, sure, "the same under water")
F(unitType, minWaterDepth, I16, UnitDef.minwaterdepth, 448, 0, load, sure, "the shallowest water it can be in")
F(unitType, maxWaterDepth, I16, UnitDef.maxwaterdepth, 446, 0, load, sure, "the deepest water it can be in")
F(unitType, waterline, U8, UnitDef.draft, 556, 0, load, sure, "how deep it lies in the water")
F(unitType, sight, U16, UnitDef.range, 514, 0, load, sure, "how far it sees, in world pixels (`sightdistance`)")
F(unitType, radar, U16, UnitDef.radardistance, 516, 0, load, sure, "the range of its radar, in world pixels")
F(unitType, sonar, U16, UnitDef.sonardistance, 518, 0, load, sure, "the range of its sonar")
F(unitType, radarJammer, U16, UnitDef.radardistancejam, 522, 0, load, sure, "the range of its radar jammer")
F(unitType, sonarJammer, U16, UnitDef.sonardistancejam, 524, 0, load, sure, "the range of its sonar jammer")
F(unitType, energyMake, F32, UnitDef.energymake, 450, 0, load, sure, "the energy it makes")
F(unitType, energyUse, F32, UnitDef.energyuse, 454, 0, load, sure, "the energy it uses while switched on; below 0 it makes energy")
F(unitType, metalMake, F32, UnitDef.metalmake, 458, 0, load, sure, "the metal it makes")
F(unitType, makesMetal, U8, UnitDef.makesMetal, 557, 0, load, sure, "the metal it makes from energy")
F(unitType, extractsMetal, F32, UnitDef.extractsMetal, 462, 0, load, sure, "the share of the ground's metal it extracts, 0.0 for none")
F(unitType, windGenerator, F32, UnitDef.windgenerator, 466, 0, load, sure, "the most energy it makes from the wind")
F(unitType, tidalGenerator, F32, UnitDef.tidalgenerator, 470, 0, load, sure, "what it makes of the tide")
F(unitType, energyStorage, F32, UnitDef.energystorage, 482, 0, load, sure, "the energy it stores")
F(unitType, metalStorage, F32, UnitDef.metalstorage, 486, 0, load, sure, "the metal it stores")
F(unitType, cloakCost, F32, UnitDef.cloakcost, 474, 0, load, sure, "the energy it uses while cloaked and still")
F(unitType, cloakCostMoving, F32, UnitDef.cloakcostmoving, 478, 0, load, sure, "the energy it uses while cloaked and moving")
F(unitType, cloakDistance, U16, UnitDef.mincloakdistance, 520, 0, load, sure, "how near an enemy uncloaks it, in world pixels")
F(unitType, weapon1, ARM, UnitDef.weapons, 494, 0, load, sure, "its first weapon")
F(unitType, weapon2, ARM, UnitDef.weapons, 498, 0, load, sure, "its second weapon")
F(unitType, weapon3, ARM, UnitDef.weapons, 502, 0, load, sure, "its third weapon")
F(unitType, explodeAs, ARM, UnitDef.explodeas, 544, 0, load, sure, "the weapon it dies with")
F(unitType, selfDestructAs, ARM, UnitDef.selfdestructas, 548, 0, load, sure, "the weapon it destroys itself with")
F(unitType, selfDestructTime, BITS3, UnitDef.selfdestructcountdown, 581, 20, load, sure, "the seconds of its self-destruct countdown")
F(unitType, damageModifier, FIX, UnitDef.damagemodifier, 426, 0, load, sure, "the part of the damage it takes while armored")
F(unitType, corpse, FEATURE, UnitDef.corpseUnsigned, 444, 0, load, sure, "the feature type it leaves behind")
F(unitType, transportCapacity, U8, UnitDef.transportcapacity, 555, 0, load, sure, "how many units it can carry")
F(unitType, transportSize, U8, UnitDef.capacity, 554, 0, load, sure, "the largest footprint it can carry (`transportsize`)")
F(unitType, maneuverLeash, U16, UnitDef.maneuverleashUnsigned, 532, 0, load, trial, "how far it chases from its post, in world pixels (`maneuverleashlength`)")
F(unitType, attackRun, I16, UnitDef.attackrunlength, 534, 0, load, trial, "its `attackrunlength`, in world pixels")
F(unitType, kamikazeDistance, U16, UnitDef.kamikazeUnsigned, 536, 0, load, trial, "how near its target it blows itself up, in world pixels")
F(unitType, buildAngle, U16, UnitDef.buildangleUnsigned, 528, 0, load, trial, "how far the heading of a new one varies, 65536 to a full turn")
F(unitType, defaultOrder, U8, UnitDef.defaultmissiontype, 560, 0, load, trial, "the kind of the order it has when it has no other (`defaultmissiontype`)")
F(unitType, sizeX, FIX, UnitDef.modelSizeX, 374, 0, load, trial, "the width of its footprint, in world pixels")
F(unitType, sizeY, FIX, UnitDef.modelSizeY, 378, 0, load, trial, "the height of its model, in world pixels")
F(unitType, sizeZ, FIX, UnitDef.modelSizeZ, 382, 0, load, trial, "the depth of its footprint, in world pixels")
F(unitType, radius, FIX, UnitDef.radius, 386, 0, load, trial, "a third of `sizeX` and `sizeZ` together, the size the game takes it for")
F(unitType, mobile, YES8, UnitDef.mobile, 559, 0, load, sure, "whether it can move (`bmcode`)")
F(unitType, moveOrder, BITS2, UnitDef.b00, 577, 0, load, sure, "the movement stance of a new one (`standingmoveorder`)")
F(unitType, fireOrder, BITS2, UnitDef.b02, 577, 2, load, sure, "the fire stance of a new one (`standingfireorder`)")
F(unitType, startsCloaked, FLAG, UnitDef.initCloaked, 577, 4, load, sure, "whether a new one is cloaked (`init_cloaked`)")
F(unitType, builder, FLAG, UnitDef.canbuild, 577, 6, load, sure, "whether it builds")
F(unitType, stealth, FLAG, UnitDef.b08, 577, 8, load, sure, "whether radar and sonar miss it")
F(unitType, airBase, FLAG, UnitDef.b09, 577, 9, load, sure, "whether aircraft land on it for repair (`isairbase`)")
F(unitType, targetingUpgrade, FLAG, UnitDef.b10, 577, 10, load, sure, "whether it lets units shoot at radar contacts (`istargetingupgrade`)")
F(unitType, flying, FLAG, UnitDef.flying, 577, 11, load, sure, "whether it is an aircraft (`canfly`)")
F(unitType, hover, FLAG, UnitDef.b12, 577, 12, load, sure, "whether it moves over water as over land (`canhover`)")
F(unitType, teleporter, FLAG, UnitDef.b13, 577, 13, load, sure, "whether it teleports units")
F(unitType, hideDamage, FLAG, UnitDef.b14, 577, 14, load, sure, "whether other players are not shown its health")
F(unitType, shootMe, FLAG, UnitDef.b15, 577, 15, load, trial, "whether a person's units pick it as a target by themselves, as a computer player's do (`shootme`)")
F(unitType, armoredState, FLAG, UnitDef.b17, 577, 17, load, sure, "whether it has an armored state")
F(unitType, activateWhenBuilt, FLAG, UnitDef.b18, 577, 18, load, sure, "whether a new one is switched on")
F(unitType, floater, FLAG, UnitDef.b19, 577, 19, load, sure, "whether it stays on the water's surface")
F(unitType, upright, FLAG, UnitDef.b20, 577, 20, load, sure, "whether it stays upright on a slope")
F(unitType, amphibious, FLAG, UnitDef.b21, 577, 21, load, sure, "whether it moves on land and under water")
F(unitType, isFeature, FLAG, UnitDef.b24, 577, 24, load, sure, "whether a built one turns into its corpse at once")
F(unitType, immuneToParalyzer, FLAG, UnitDef.b26, 577, 26, load, sure, "whether a paralyzer does nothing to it")
F(unitType, hoverAttack, FLAG, UnitDef.b27, 577, 27, load, sure, "whether an aircraft attacks while it hovers")
F(unitType, kamikaze, FLAG, UnitDef.b28, 577, 28, load, sure, "whether it attacks by blowing itself up")
F(unitType, antiWeapons, FLAG, UnitDef.b29, 577, 29, load, sure, "whether it shoots down weapons")
F(unitType, digger, FLAG, UnitDef.b30, 577, 30, load, trial, "whether part of it lies in the ground")
F(unitType, onOffable, FLAG, UnitDef.c02, 581, 2, load, sure, "whether a player can switch it on and off")
F(unitType, canStop, FLAG, UnitDef.c03, 581, 3, load, sure, "whether it takes a stop order")
F(unitType, canAttack, FLAG, UnitDef.c04, 581, 4, load, sure, "whether it takes an attack order")
F(unitType, canGuard, FLAG, UnitDef.c05, 581, 5, load, sure, "whether it takes a guard order")
F(unitType, canPatrol, FLAG, UnitDef.c06, 581, 6, load, sure, "whether it takes a patrol order")
F(unitType, canMove, FLAG, UnitDef.c07, 581, 7, load, sure, "whether it takes a move order")
F(unitType, canLoad, FLAG, UnitDef.c08, 581, 8, load, sure, "whether it loads other units")
F(unitType, canReclaim, FLAG, UnitDef.c09, 581, 9, load, sure, "whether it reclaims (`canreclamate`)")
F(unitType, canResurrect, FLAG, UnitDef.c11, 581, 11, load, sure, "whether it resurrects wrecks")
F(unitType, canCapture, FLAG, UnitDef.capture, 581, 12, load, sure, "whether it captures units")
F(unitType, canCloak, FLAG, UnitDef.c13, 581, 13, load, sure, "whether it can cloak: its `cloakCost` is above 0.0")
F(unitType, canDgun, FLAG, UnitDef.c14, 581, 14, load, sure, "whether it has a special weapon fired by an order of its own (`candgun`)")
F(unitType, commander, FLAG, UnitDef.c18, 581, 18, load, sure, "whether it is a commander")
F(unitType, cantBeTransported, FLAG, UnitDef.c19, 581, 19, load, sure, "whether no unit can carry it")

REFUSED(UnitDef, "an address, or a mark that only the load needs",
        "data yardmap movementclass categories weaponCategories fbiChecksum scriptChecksum weaponHashXor b16 b22 b23 wacky")
REFUSED(UnitDef, "only the interface, the drawing, the sounds or a computer player's profile uses it",
        "objectname soundcategory buildMenuPageCount sortbias aiWeight aiLimit maxThisUnit downloadable b07 b25 gui c00 c01 c10 norestrict c17")
REFUSED(UnitDef, "another name of bytes that are read above, or follows from them",
        "f14a origin f14e count idsSigned modelMinX modelMinY modelMinZ modelMaxX modelMaxY modelMaxYLow modelMaxYHigh modelMaxZ modelSizeXLow "
        "modelSizeXHigh height180 radius184 maxslopevelocity turnrate corpse hp healtime buildangle maneuverleashlength kamikazedistance id "
        "flags1 flags1Byte flags2 flags2Byte")

/* ---- Read.weapon(i, field): a weapon (specs/weapons.md, section 4, "A weapon record") */
F(weapon, name, TEXT, WeaponDef.name, 0, 32, load, sure, "its name, such as `ARM_LASER`")
F(weapon, description, TEXT, WeaponDef.description, 32, 64, load, sure, "the name players see (its `name` key)")
F(weapon, range, I32, WeaponDef.range, 220, 0, load, sure, "its range, in world pixels")
F(weapon, coverage, I32, WeaponDef.coverage, 224, 0, load, sure, "how far an interceptor protects, in world pixels")
F(weapon, reload, U16, WeaponDef.reloadTime, 228, 0, load, sure, "the ticks of its reload")
F(weapon, damage, U16, WeaponDef.damage, 212, 0, load, sure, "its damage to a unit type that its file doesn't name (`default`)")
F(weapon, area, U16, WeaponDef.areaOfEffect, 214, 0, load, sure, "the width of its explosion, in world pixels")
F(weapon, edgeDamage, F32, WeaponDef.edgeDamage, 216, 0, load, sure, "the part of its damage at the explosion's edge (`edgeeffectiveness`)")
F(weapon, energyPerShot, F32, WeaponDef.energyPerShot, 192, 0, load, sure, "the energy a shot costs")
F(weapon, metalPerShot, F32, WeaponDef.metalPerShot, 196, 0, load, sure, "the metal a shot costs")
F(weapon, speed, FIX, WeaponDef.speed, 104, 0, load, sure, "the top speed of a shot, in world pixels a tick (`weaponvelocity`)")
F(weapon, startSpeed, FIX, WeaponDef.startSpeed, 108, 0, load, sure, "the speed a shot starts with, in world pixels a tick")
F(weapon, acceleration, FIX, WeaponDef.acceleration, 112, 0, load, sure, "the speed a shot gains in a tick")
F(weapon, turnRate, U16, WeaponDef.turnRate, 232, 0, load, sure, "how far a guided shot turns in a tick, 65536 to a full turn")
F(weapon, burst, U16, WeaponDef.burst, 234, 0, load, sure, "the shots of a burst")
F(weapon, burstRate, U16, WeaponDef.burstRate, 236, 0, load, sure, "the ticks between the shots of a burst")
F(weapon, spray, U16, WeaponDef.spread, 238, 0, load, sure, "how far the shots of a burst spread, 65536 to a full turn (`sprayangle`)")
F(weapon, duration, U16, WeaponDef.duration, 240, 0, load, sure, "the ticks a beam lasts")
F(weapon, lifetime, U16, WeaponDef.lifetime, 230, 0, load, sure, "the ticks a shot lives (`weapontimer`)")
F(weapon, randomDecay, U16, WeaponDef.lifeRand, 242, 0, load, trial, "how far the lifetime of a burst's shots varies, in ticks")
F(weapon, flightTime, U16, WeaponDef.flightTime, 252, 0, load, trial, "the ticks of a two-phase shot's second phase")
F(weapon, accuracy, I16, WeaponDef.accuracy, 260, 0, load, sure, "how far a shot may miss, 65536 to a full turn")
F(weapon, tolerance, U16, WeaponDef.tolerance, 262, 0, load, sure, "how far off its aim it still fires, 65536 to a full turn")
F(weapon, pitchTolerance, U16, WeaponDef.pitchTolerance, 264, 0, load, sure, "the same for the pitch alone; 0 takes `tolerance`")
F(weapon, minPitch, F32, WeaponDef.pitch, 200, 0, load, trial, "the lowest its barrel points, in radians (`minbarrelangle`)")
F(weapon, fireStarter, U8, WeaponDef.fireStarter, 267, 0, load, sure, "how likely it sets a feature on fire, in percent")
F(weapon, lineOfSight, FLAG, WeaponDef.flags, 273, 0, load, sure, "whether its shot flies straight (`lineofsight`)")
F(weapon, ballistic, FLAG, WeaponDef.flags, 273, 1, load, sure, "whether its shot flies in an arc")
F(weapon, beam, FLAG, WeaponDef.flags, 273, 3, load, sure, "whether it is a beam (`beamweapon`)")
F(weapon, vlaunch, FLAG, WeaponDef.flags, 273, 4, load, sure, "whether its shot starts straight up")
F(weapon, meteor, FLAG, WeaponDef.flags, 273, 5, load, trial, "whether it is a meteor")
F(weapon, noRadar, FLAG, WeaponDef.flags, 273, 6, load, sure, "whether radar doesn't show its shot")
F(weapon, paralyzer, FLAG, WeaponDef.flags, 273, 7, load, sure, "whether it paralyzes instead of damaging")
F(weapon, dropped, FLAG, WeaponDef.flags, 273, 8, load, sure, "whether it is a bomb")
F(weapon, guided, FLAG, WeaponDef.flags, 273, 12, load, sure, "whether its shot steers (`guidance`)")
F(weapon, tracks, FLAG, WeaponDef.flags, 273, 13, load, sure, "whether its shot follows its target")
F(weapon, unitsOnly, FLAG, WeaponDef.flags, 273, 14, load, sure, "whether its shot passes through features")
F(weapon, groundBounce, FLAG, WeaponDef.flags, 273, 15, load, sure, "whether its shot bounces off the ground")
F(weapon, waterWeapon, FLAG, WeaponDef.flags, 273, 16, load, sure, "whether its shot goes through water")
F(weapon, toAir, FLAG, WeaponDef.flags, 273, 17, load, sure, "whether it shoots at aircraft alone (`toairweapon`)")
F(weapon, turret, FLAG, WeaponDef.flags, 273, 19, load, sure, "whether it turns on its unit")
F(weapon, selfPropelled, FLAG, WeaponDef.flags, 273, 20, load, sure, "whether its shot has an engine (`selfprop`)")
F(weapon, noExplode, FLAG, WeaponDef.flags, 273, 22, load, sure, "whether its shot goes on after a hit")
F(weapon, burnBlow, FLAG, WeaponDef.flags, 273, 23, load, sure, "whether its shot explodes at the end of its range")
F(weapon, twoPhase, FLAG, WeaponDef.flags, 273, 24, load, sure, "whether its shot flies in two phases")
F(weapon, cruise, FLAG, WeaponDef.flags, 273, 25, load, sure, "whether its shot flies high to its target before it comes down")
F(weapon, commandFire, FLAG, WeaponDef.flags, 273, 26, load, sure, "whether it fires only at an order")
F(weapon, noAutoRange, FLAG, WeaponDef.flags, 273, 27, load, trial, "whether its shot goes on past its range")
F(weapon, stockpiled, FLAG, WeaponDef.flags, 273, 28, load, sure, "whether its shots are built first (`stockpile`)")
F(weapon, targetable, FLAG, WeaponDef.flags, 273, 29, load, sure, "whether an interceptor can shoot it down")
F(weapon, interceptor, FLAG, WeaponDef.flags, 273, 30, load, sure, "whether it shoots down targetable shots")

REFUSED(WeaponDef, "only the drawing or the sounds use it",
        "model explosionSeq splash modelName shakeMagnitude shakeDuration sound soundHit soundWater smokeRate holdTime shotKind colour colour2")
REFUSED(WeaponDef, "an address, or a number the script has already", "fire table index")
REFUSED(WeaponDef, "another name of bytes that are read above", "field_c8")

/* ---- Read.player(p, field): a player (specs/players.md, section 3) */
F(player, name, TEXT, Player.name, 43, 30, hash, sure, "the player's name")
F(player, controller, U8, Player.type_, 115, 0, hash, sure, "who plays it: 1 a person, 2 the computer")
F(player, side, INFO, PlayerInfo.side, 149, 0, load, sure, "its side, a number: 0 Arm, 1 Core in the game's own data")
F(player, color, INFO, PlayerInfo.color, 150, 0, load, sure, "its color, 0 to 9")
F(player, energy, F32, Player.energy, 140, 0, hash, sure, "the energy it has")
F(player, metal, F32, Player.metal, 152, 0, hash, sure, "the metal it has")
F(player, energyCapacity, F32, Player.energyCapacity, 164, 0, hash, sure, "the energy it can store")
F(player, metalCapacity, F32, Player.metalCapacity, 168, 0, hash, sure, "the metal it can store")
F(player, energyIncome, F32, Player.energyIncome, 144, 0, hash, sure, "the energy it makes in a second")
F(player, metalIncome, F32, Player.metalIncome, 156, 0, hash, sure, "the metal it makes in a second")
F(player, energyUsage, F32, Player.energyUsage, 148, 0, hash, sure, "the energy it asks for in a second")
F(player, metalUsage, F32, Player.metalUsage, 160, 0, hash, sure, "the metal it asks for in a second")
F(player, energyMade, F64, Player.totalEnergyProduced, 172, 0, hash, sure, "the energy it has made in the match")
F(player, metalMade, F64, Player.totalMetalProduced, 180, 0, hash, sure, "the metal it has made in the match")
F(player, energyUsed, F64, Player.totalEnergyConsumed, 188, 0, hash, sure, "the energy it has used in the match")
F(player, metalUsed, F64, Player.totalMetalConsumed, 196, 0, hash, sure, "the metal it has used in the match")
F(player, energyWasted, F64, Player.energyWasted, 204, 0, hash, sure, "the energy it had no room for")
F(player, metalWasted, F64, Player.metalWasted, 212, 0, hash, sure, "the metal it had no room for")
F(player, energyBonus, F32, Player.energyStorageBonus, 220, 0, hash, trial, "the energy it can store without any unit")
F(player, metalBonus, F32, Player.metalStorageBonus, 224, 0, hash, trial, "the metal it can store without any unit")
F(player, energyKept, F32, Player.shareEnergy, 232, 0, hash, trial, "the energy above which it shares with its allies")
F(player, metalKept, F32, Player.shareMetal, 228, 0, hash, trial, "the metal above which it shares with its allies")
F(player, kills, I16, Player.kills, 252, 0, hash, sure, "the units it has killed")
F(player, losses, I16, Player.losses, 254, 0, hash, sure, "the units it has lost")
F(player, commanderKills, I16, Player.commanderKills, 260, 0, hash, sure, "the commanders it has killed")
F(player, commanderLosses, I16, Player.commanderLosses, 262, 0, hash, sure, "the commanders it has lost")
F(player, unitCount, U16, Player.unitCount, 324, 0, hash, sure, "the units it has")
F(player, unitsCreated, I32, Player.unitsCreated, 320, 0, hash, sure, "the units it has had")
F(player, firstUnit, U16, Player.firstIndex, 111, 0, hash, sure, "the lowest unit number its units can have")
F(player, lastUnit, U16, Player.lastIndex, 113, 0, hash, sure, "the highest unit number its units can have")
F(player, allied, PLAYERS, Player.allied, 264, 0, hash, sure, "for each player's number, whether this one is allied to it")
F(player, alliedBy, PLAYERS, Player.alliedBy, 275, 0, hash, sure, "for each player's number, whether that one is allied to this one")
F(player, sharesSight, PLAYERS, Player.shareLos, 286, 0, hash, trial, "for each player's number, the mark that sight is shared with it")
F(player, sharesMap, PLAYERS, Player.shareMapping, 308, 0, hash, trial, "for each player's number, the mark that the explored map is shared with it")
F(player, rank, U8, Player.rank, 328, 0, hash, trial, "its place in the match, 0 for the first")
F(player, team, U8, Player.alliance, 319, 0, hash, trial, "the team it chose before the match, 5 for none")

REFUSED(Player, "a player who is not in the match gives nil", "active")
REFUSED(Player, "differs between machines: when this machine last drew its panel", "displayTimer")
REFUSED(Player, "the network's bookkeeping",
        "id joinTime lobbyDataSynced messages ping syncTick lastHeard progress keepaliveFlags rejectReason")
REFUSED(Player, "a record that the module that owns it keeps for itself", "info ai groups econ explored exploredWidth exploredHeight exploredSize")
REFUSED(Player, "another name of what is read above, or no longer used",
        "fullName unitsBegin unitsEnd energyBits metalBits energyCapacityBits metalCapacityBits totalEnergyProducedLo totalEnergyProducedHi "
        "totalMetalProducedLo totalMetalProducedHi totalEnergyConsumedLo totalEnergyConsumedHi totalMetalConsumedLo totalMetalConsumedHi "
        "energyWastedLo energyWastedHi metalWastedLo metalWastedHi unusedUpdateTime unusedWinLoseTime unused_100 unused_102 shareVision index startPos "
        "flags bits_149 bits_148")
REFUSED(PlayerInfo, "the lobby's, and of no use in a match",
        "map password width height id kind flags_97 flags_97_wide host shareMetal shareEnergy shareLOS unknownBit4 shareMapping shareRadar unknownRest "
        "memory flags_9b flags low started bit5 bit6 watching mapping los losType commander cheating fixedloc closed flags_9d flags_9d_wide hasPassword "
        "f9d_1 f9d_2 f9d_rest pingLimit energy metal maxUnits versionMajor versionMinor mapCrc matchSetup")

/* ---- Read.game(field): the match (specs/engine-play.md and specs/map.md, section 3) */
F(game, tick, I32, Game.ticks, 232007, 0, hash, sure, "the tick, 30 to a second of the match")
F(game, cellsX, I32, Game.width, 82483, 0, load, sure, "how many columns of cells the map has, each 16 world pixels wide")
F(game, cellsZ, I32, Game.height, 82487, 0, load, sure, "how many rows of cells the map has")
F(game, playableX, I32, Game.mapWidth, 82475, 0, sim, trial, "the world pixels from the west edge that units can use")
F(game, playableZ, I32, Game.mapHeight, 82479, 0, sim, trial, "the world pixels from the north edge that units can use")
F(game, seaLevel, U8, Game.seaLevel, 82559, 0, sim, sure, "the height of the sea, in world pixels")
F(game, gravity, FIX, Game.gravity, 82531, 0, load, sure, "the speed that a falling thing gains in a tick, in world pixels a tick")
F(game, tidal, F32, Game.tidal, 82535, 0, load, sure, "the strength of the tide, which `tidalGenerator` is multiplied by")
F(game, windMin, I32, Game.windSpeedMin, 82523, 0, hash, sure, "the least `windSpeed` of the map")
F(game, windMax, I32, Game.windSpeedMax, 82527, 0, hash, sure, "the most `windSpeed` of the map")
F(game, windSpeed, I32, Game.windSpeed, 229082, 0, hash, sure, "the speed of the wind now, in the map's own numbers")
F(game, windStrength, F32, Game.windStrength, 229086, 0, hash, sure, "the strength of the wind now, which `windGenerator` is multiplied by")
F(game, windDirection, U16, Game.windDirection, 229080, 0, hash, sure, "the way the wind blows to, as a unit's `heading`: 0 to 65535 for a full turn")
F(game, unitSlots, U16, Game.poolCount, 82769, 0, load, sure, "one more than the highest unit number there can be")
F(game, unitsPerPlayer, U16, Game.unitsPerPlayer, 82767, 0, load, sure, "how many units a player can have")
F(game, unitTypes, I32, Game.unitDefCount, 82831, 0, load, sure, "one more than the highest unit type number")
F(game, featureTypes, I32, Game.featureCount, 82515, 0, load, sure, "one more than the highest feature type number")
F(game, shots, I32, Game.projectileCount, 82419, 0, sim, sure, "one more than the highest number of a shot in the air now")
F(game, players, U16, Game.numPlayers, 10812, 0, hash, sure, "how many players the match has")
F(game, difficulty, I32, Game.difficulty, 229102, 0, load, sure, "how hard the computer players are: 0 easy, 1 medium, 2 hard")
F(game, commanderDeath, I32, Game.commanderDeath, 229110, 0, load, trial, "what a commander's death does: 2 lets the player start again")

REFUSED(Game, "differs between machines: who plays at this one and whom it looks at",
        "localPlayer playerIndex")
REFUSED(Game, "differs between machines: how fast this one plays the match",
        "gameSpeed effectiveGameSpeed")
REFUSED(Game, "differs between machines: the screen, the pointer, the pictures, the sounds, the files and the settings of this one",
        "lockFlags bits_2c74 view cursorScreenX view_2c76 viewSpanB_2c76 viewSpanC_2c76 cursorScreenY cursorKeyFlags x point y "
        "boxStartX boxStartHeight boxStartZ boxEndX boxEndHeight boxEndZ pos pos_2caa xWhole yWhole zWhole boxStartTick "
        "hoverUnitId cellFeature cursorMode orderMode buildTypeIndex bit5_2cc6 bit6_2cc6 rest_2cc6 inputFlags inputFlags_2cc6 "
        "cursor middleScrollActive fogGrid screenTilesX screenTilesY debugMode iconSet viewLimit viewLeft viewTop viewRight "
        "viewBottom radarViewportRect radarViewport finalSurface mappedSurface pictureSurface posX dim posY width_142eb "
        "screen_h blinkTimer timer flags_142f1 viewDirtyFlags_142f1 viewDirtyFlags bits_142f1 bits_142f1_1 bits_142f1_2 "
        "value_142f3 tracked xs ys valid scrollX scrollY x2 y2 value_1432f value_14333 sum_x sum_y trackedPos value_1434b "
        "scrollSpeed flags_1434e f14353 focusUnitId autoFollowTicks bit0_14373 autoFollow rest autoFollowFlags "
        "autoFollowFlags_14373 unitTable xform projected assemPoints paletteRgba baseHeight count_147ab entries_147af gaf_147bb "
        "gaf_147bf gaf_147c3 gaf_147c7 gaf_147cb smoke1 smoke2 fire1 alfboom1 radlogo radlogohigh nuclogo src1 src2 "
        "flamestreamGaf src3 sources explode2 explode3 explode4 explode5 nuke1 gaf_1480f image_14813 image_14817 igpaused "
        "sidePanelTopSeq sidePanelRows sidePanelBotSeq sidePanelSideSeq losTable black black1Seq black2 black3 black4 gray "
        "gray1Seq gray2 gray3 gray4 table cursorModeSeq cursorAttack cursorAirstrike cursorTooFar cursorCapture cursorDefend "
        "cursorRepair cursorPatrol cursorPickup cursorTeleport cursorRevive cursorReclamate cursorLoad cursorUnload cursorMove "
        "cursorSelect cursorFindSite cursorRed cursorGrn cursorNormal cursorHourglass pathIcon logos logos32 count_148df blocks "
        "count_148e7 data_148eb gafAnimClearedSlot fxGaf igTitles vismasks fog cursorsGaf array_14907 panelTop lists "
        "explosionLensFrame soundCount sounds soundNames soundNames_33e13 soundNames_33e13_4000 soundFiles entries_37e13 "
        "entry_count screen width_37e1f screenHeight rect viewCullMinX viewport region_37e27 viewCullMinY viewCullMaxX "
        "viewCullMaxY viewWidth viewHeight a b selectionInfoCache panel sprite field_37e98 unitIndex unitDefIndex name "
        "flags_37ebe ordersPanelFlags ordersPanelFlags_37ebe bits_37ebe bits_37ebe_1 bits_37ebe_2 bits_37ebe_3 bits_37ebe_4 "
        "ordersPanelFlags_37ebe_6 moveOrder cloak activation flags_7 block flag_37ef2 side interfaceType mode screenchat "
        "flags_37f06 visualFlagsByte visualFlags visualBits bits_37f06 bits_37f06_1 brightness volume1 volume1Word volume2 "
        "volume2Word flags_37f14 musicMode flags_37f14_37f14 cdMode unitChat unitChatText soundFlags soundFlags_37f19 "
        "soundFlags_37f19_2 width_37f1b width_37f1b_2 height_37f1f height_37f1f_2 textScroll textLines mousespeed uiOptionFlags "
        "uiOptionBits uiOptionFlags_37f2f_1 uiOptionFlags_37f2f bits_37f2f bits_37f2f_1 bits_37f2f_2 matchFlags sides "
        "sideDefsSpanFirst_37f3d sideDefsSpanHead_37f3d sideDefs lastTick frames_38a3b scrollScale carry streak otherFlags "
        "pauseFlags bits_38a51 bits_38a51_2 flags_38a51 bits_38a51_1 bits_38a51_3 installPath movieCaptureDir "
        "imageOutputDirectory path text_38b53 movieCaptureIndex movieOutputRate nextMovieFrameTick valueSet valueSet_38c63 "
        "unusedAfterMovieOutputRateDirty saveName saveName_38c6b pendingSaveStore progress progress_38d6f loadProgress "
        "loadPctUnits loadPercent progress_38d73 shade flags_38d75 loadingFlags lists_38d77 moviePlayer flags_38d7f "
        "allMissionsFlags total values profileBarsEnabled slots_38dd9 deadline nextTime done steps statBarStep "
        "savedPaletteBrightness skip lastFrame image_3907b palette_3907f currentPalette desiredPalette fadeTable glamour "
        "maxStats maxKills maxLosses max_26 max_2a max_2e max_32 maxScore unitInfoHoverTrack unitInfoHoverUnitId "
        "unitBuilderHoverTrack unitBuilderHoverUnitId showRanges showBps campaignMissionStatus_391cf campaignMissionStatus "
        "fontComix fontSmlFont playMovie introMovieLoop cmdlineSkipIntroMovie restartMissionRequest")
REFUSED(Game, "the menus', the lobby's and the network's, and of no use in a match",
        "field_0 version versionMinor field_3 build_date build_time displayContext sound session session_14_1 session_14 net_14 "
        "guids settings field_499 from_id lobby1 dplConnection compressionDisabled netMode count slowest lag menu menu_519 "
        "message menu_519_18 menu_519_1c gui_519 menu_519_8b2 gui menu_519_164a message_519 messages gaf field_521 field_525 "
        "field_52d layer team_index selected field_589 textColor colors colors_dcb color2 surface entries chatHudRing "
        "chatHudRing_12ef entries_1318 infos lobbySyncTick field_1df2 duplicateIds duplicatePlayerTypeFlag options loaded "
        "shareVisionReady slots_29a4 startPosAssignAck startPosShuffle startPosShuffleReady sync recvPacketSize recvPacketPtr "
        "chat tail head field_2a46 data16 data list sessions conns desc shared bit0 bit1 bits2 dplayAddressDialogFlags "
        "dplayAddressDialogFlags_2aaf buffer_2ab1 low_2b4c flag_2b4c rest_2b4c flags_2b4c game_info joinGuid frontendState "
        "frontendSubState frontendNextSubState gameName gameName_2bc1 nickname password password_2be3 name_2be3 "
        "password_2be3_1176a lobbyUiDirtyFlags bits_2bee_1 bits_2bee_3 lobbyUiDirtyFlags_2bee bits_2bee bits_2bee_2 mode_2bf0 "
        "chatRecipients chatRecipients_2bf1 chatRecipients_2bf1_b table_2c28 playerIds lobbyInitScratch lobbyTimeoutSecs "
        "netSendDropPct net_flags net_bits netBits playerCount timers net list_391ed mode_391f1 handler providerGuid info "
        "connection singleCommanderDeath singleSettings singleMapping singleLineOfSight singleLOSType multiCommanderDeath "
        "multiMapping multiLineOfSight multiLOSType")
REFUSED(Game, "a table that a function of its own reads by number",
        "players players_1b63_14b players_1b63 players_1b67 p1b8a players_1b8a players_1bdf p1cd5 weapons projectiles spots "
        "pool features cells cells_1429f spatialGrid spatialGrid_1429f width_142a3 height_142a7 overflowBucket units unitsEnd "
        "defs")
REFUSED(Game, "the module that owns it keeps it for itself",
        "flags_2a44 netGameFlags bits_2a44_2a44 netGameFlags_2a44 bits_2a44 bits_2a44_1 field_141fb anim info_141fb sortUnits "
        "field_141ff field_14203 pathfinder unit list_1421b scanIndex radarFrame visibilityMask count_14277 eyes mapFlags "
        "mapFlags_14281 bits_14281_1 bits_14281 mapValues grid1 field_142af field_142b3 list_1435f hotRadar count_14367 "
        "hotRadarCount types unitDefCountBits unitDefEnumDirty count_1491b debris slots vertices vertices_1e88f frames "
        "windCounter startPos endGameState mission won buildListCount buildLists unusedEndGameCountdown endGameFlags "
        "flagsByte_3923b endGameFlags_3923b bits_3923b bits bits_3923b_1 bits_3923b_2 endGameVictory")
REFUSED(Game, "another name of what is read above, or follows from it",
        "numPlayersSigned baseX baseY windSpeedDenominator windX wind windY windZ windEnabled maxUnitsSetting maxUnits "
        "maxUnits_37eec")

/* ---- Read.cell(cx, cz, field): a cell of the map (specs/map.md, section 3) */
F(cell, height, U8, Cell.height, 4, 0, hash, sure, "the ground's height at its north-west corner, in world pixels")
F(cell, low, U8, Cell.low, 6, 0, hash, sure, "the lowest of the ground's height at its four corners")
F(cell, high, U8, Cell.high, 5, 0, hash, sure, "the highest of the same")
F(cell, metal, U8, Cell.metal, 7, 0, hash, sure, "the metal in its ground")
F(cell, unit, UNITID, Cell.unit, 0, 0, hash, sure, "the unit that stands on it")
F(cell, airUnit, UNITID, Cell.unit2, 2, 0, hash, sure, "the aircraft in the air that holds it")
F(cell, feature, CELL_FEATURE, Cell.feature, 8, 0, hash, sure, "the type of the feature that covers it")
F(cell, firstUnit, CELL_UNITS, SpatialBucket.head, 6, 0, sim, sure, "the first unit in the square of the unit grid that it lies in; `Read.unit`'s `nextUnit` gives the rest")

REFUSED(Cell, "features keeps it for itself, and Read.feature reads what it means", "spot offsetY offsetX flags flag0 plotFeature plotFeature4 plotLow plotLow4")
REFUSED(Cell, "map keeps it for itself", "bits1 bit7")
REFUSED(SpatialBucket, "map keeps it for itself", "bytes")

/* ---- Read.feature(cx, cz, field): the feature that covers a cell (specs/features.md, section 3) */
F(feature, type, FEATURE, Cell.feature, 8, 0, hash, sure, "its feature type")
F(feature, cx, PLACE, Cell.feature, 8, 0, hash, sure, "the column of the north-west cell of its footprint")
F(feature, cz, PLACE, Cell.feature, 8, 1, hash, sure, "the row of the same cell")
F(feature, x, PLACE, Cell.feature, 8, 2, hash, sure, "the middle of its footprint from the map's west edge, in world pixels")
F(feature, y, PLACE, Cell.feature, 8, 3, hash, sure, "the ground's height there")
F(feature, z, PLACE, Cell.feature, 8, 4, hash, sure, "the middle of its footprint from the map's north edge, in world pixels")
F(feature, owner, FEATURE_OWNER, Cell.owner, 12, 3, hash, trial, "the player it belongs to, for a wreck")
F(feature, damage, FEATURE_DAMAGE, Spot.damage, 38, 0, hash, trial, "the damage it has taken; `nil` for a flat picture that burns or is being reclaimed, which keeps none")
F(feature, burning, FEATURE_BURNS, Spot.flags, 47, 0, hash, sure, "whether it is on fire")

REFUSED(Spot, "features keeps it for itself",
        "prev next anim shadow state pos vel frame pos2 animIndex rot x z cell feature burnTime timer animBits animLo animHi reclaimed hasShadow "
        "noSend bit4 bits5")
REFUSED(Spot, "another name of what is read above", "used")

/* ---- Read.featureType(k, field): a feature type (specs/features.md, section 4, "LoadFeatureType") */
F(featureType, name, TEXT, Feature.name, 0, 128, load, sure, "its name")
F(featureType, description, TEXT, Feature.description, 128, 20, load, sure, "the name players see")
F(featureType, footprintX, U16, Feature.footprintX, 148, 0, load, sure, "how many columns of cells its footprint has")
F(featureType, footprintZ, U16, Feature.footprintZ, 150, 0, load, sure, "how many rows of cells its footprint has")
F(featureType, height, U8, Feature.height, 250, 0, load, sure, "its height, in world pixels")
F(featureType, energy, F32, Feature.energy, 236, 0, load, sure, "the energy that reclaiming it gives")
F(featureType, metal, F32, Feature.metal, 240, 0, load, sure, "the metal that reclaiming it gives")
F(featureType, health, U16, Feature.damage, 234, 0, load, sure, "the damage that destroys it (`damage`)")
F(featureType, blocking, FLAG, Feature.blocking, 254, 6, load, sure, "whether units can't pass it")
F(featureType, reclaimable, FLAG, Feature.reclaimable, 254, 7, load, sure, "whether a unit can reclaim it")
F(featureType, autoReclaimable, FLAG, Feature.autoreclaimable, 254, 8, load, sure, "whether units reclaim it by themselves")
F(featureType, indestructible, FLAG, Feature.indestructible, 254, 9, load, sure, "whether damage does nothing to it")
F(featureType, geothermal, FLAG, Feature.geothermal, 254, 5, load, sure, "whether it is a geothermal vent")
F(featureType, flammable, FLAG, Feature.flamable, 254, 4, load, sure, "whether it can burn (`flamable`)")
F(featureType, burnWeapon, ARM, Feature.burnweapon, 228, 0, load, sure, "the weapon its fire hits its surroundings with")
F(featureType, burnTime, U16, Feature.burnTime, 232, 0, load, trial, "how long it burns before the fire spreads, in ticks (`sparktime`)")
F(featureType, spreadChance, U8, Feature.spreadChance, 251, 0, load, sure, "how likely its fire spreads, in percent")
F(featureType, seedChance, U8, Feature.seedChance, 252, 0, load, trial, "how likely it makes a new one of itself (`reproduce`)")
F(featureType, seedArea, U8, Feature.seedSpread, 253, 0, load, trial, "how far from it the new one stands (`reproducearea`)")
F(featureType, dead, FEATURE, Feature.dead, 244, 0, load, sure, "the feature type it becomes when it is destroyed")
F(featureType, burnt, FEATURE, Feature.burnt, 246, 0, load, sure, "the feature type it becomes when it has burnt")
F(featureType, reclaimed, FEATURE, Feature.reclamate, 248, 0, load, sure, "the feature type it becomes when it is reclaimed")

REFUSED(Feature, "only the drawing uses it",
        "object filename anims animTable seq shadowTable seqshad seqburn seqburnshad seqdie seqdieshad seqreclamate seqreclamateshad burn death animIds "
        "anim shadowAnim lowBits steep drawn over flipAnim flipShadow noobject animating animtrans shadtrans nodisplayinfo nodrawundergray")
REFUSED(Feature, "another name of bytes that are read above", "footprint flags16 flags flagsHigh bits12")

/* ---- Read.piece(u, piece, field): a piece of a unit's model as its script has moved it (specs/scripts.md, section 3) */
F(piece, moveX, FIX, ModelPiece.rot_x, 4, 0, hash, sure, "how far its script has moved it along x, in world pixels")
F(piece, moveY, FIX, ModelPiece.rot_y, 8, 0, hash, sure, "the same along y")
F(piece, moveZ, FIX, ModelPiece.rot_z, 12, 0, hash, sure, "the same along z")
F(piece, turnX, I16, ModelPiece.short_10, 16, 0, hash, sure, "how far its script has turned it about x, 65536 to a full turn")
F(piece, turnY, I16, ModelPiece.short_12, 18, 0, hash, sure, "the same about y")
F(piece, turnZ, I16, ModelPiece.short_14, 20, 0, hash, sure, "the same about z")
F(piece, visible, FLAG, ModelPiece.flags, 40, 0, hash, sure, "whether its script shows it")

REFUSED(ModelPiece, "differs between machines: only the drawing works it out", "offset points modified")
REFUSED(ModelPiece, "an address of the model", "object sibling child parent")
