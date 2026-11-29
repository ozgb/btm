# Spec questions for `scripts`

Each item says what the spec leaves open, the evidence, and what the module does meanwhile.

## 0. The gate cannot judge this module: the manifest it holds has no budgets

Every submission (req1, req2, req3) came back at once, in 0 seconds, as
`{"verdict": "refused", "message": "scripts: the manifest has no size_budget"}`, before any scenario or
recording was played. The kit's `wasm/modules.json` gives `fuel_budget` and `size_budget` to
`wind_meteors` alone (250 and 13100); the entry of `scripts` has neither (spec section 2: "the build
picks them"), and so has no other subsystem's. The mailbox takes `module.wasm` and `subsystem` and
nothing else is documented, so the budgets cannot be given to the gate. req2 and req3 added the same
two numbers as files (`fuel_budget`, `size_budget`, `budgets.json`, `manifest.json`, `entry.json`,
`modules.json`, `wasm/modules.json`, `gate.toml`) and the verdict did not change.
Question: how does a build give the gate its `fuel_budget` and `size_budget`, or does the gate's
manifest get them? Until that is answered no verdict on this module's behaviour exists; the module
meets the surface (`wasm_fuel.py --check`, 29255 bytes, imports and exports as the entry lists) and
equals every call of the four recordings but the two `SetCob` import lists the spec names as a kit
gap (see IMPLEMENTATION-NOTES.md).

## 1. The script-file checksum has no input (`SetCob`, spec 2 "Arguments outside the block", 4, 5)

The spec says the kit gives a module no file bytes and no checksum word at `SetCob`. The module cannot
be exact from the spec alone. Evidence: the recordings' `load cob` lines carry the file bytes, and the
file's length is the end of its last piece name (all 7 files of the kit: ARMCOM 7890, CORCOM 8741, ARMAP
5592, ARMATLAS 3846, CORMEX 1924, CORWIN 2047, ARMLAB 6403), so the length can be recovered from the
table. What the module does: it takes the file to start at the table's address (the record's first word
is the file's first word, `count` at 4, `pieceCount` at 8, as in the header of the files), recovers the
length from the names, undoes the relocation of the header words and the two name arrays (a word at or
above the table address has the address taken off), and runs section 5's formula. Whether the loader
relocates in place, which words it changes, and whether the bytes after the header are untouched is not
stated. Question: does `SetCob` get the file's bytes (or its checksum, or its length) some other way?

## 2. Pointers inside `ScriptTable` (spec 2, 3)

The spec gives `entries`, `names`, the piece names and `code` as fields of the record but not whether each
is a linear address, a file offset, or (for `names` and the piece names) an array of such. The module
accepts either (a value at or above the table's own address is an address, a smaller one an offset from
it) and reads `names` and the piece names as arrays of one word per name, `entries` as indices.

## 3. `UnitDrawView` (`UpdateObjectState`, spec 4 "The update rule")

`UnitDrawView` is not in `layout.json` or any header of the kit, so "the view's model state" and "the
view's angles" have no offsets. `UpdateObjectState` is exported and does nothing.

## 4. Sign of the rotation in TURN's delta

TURN's delta is "`turn[axis]` minus the model piece's rotation" with the rotation a `short`
(`layout.json`); the module sign-extends it. If the original read it as unsigned, a rotation of 0x8000 or
more gives another delta and, from `|delta| > 0x8000`, another direction.

## 5. Unit values 12 and 14 "wrapped to 16 bits"

Signed or unsigned is not stated; the module masks to 0..65535.

## 6. The pose's restore of other top-level pieces (spec 4, pose rule)

"The pieces below the root's first child are restored whatever their `modified`" is read as: every
record that has a parent is restored unconditionally; a record with no parent (the root and its
siblings) only when its `modified` is 0.

## 7. `SetCob` allocation order and re-run

Section 4 lists `pieces` before `statics`, so the module allocates in that order (this decides the block
addresses of the two). A script that already has a `pieces` block frees it and allocates anew; one that
has `statics` allocates the new block, copies the old extent and frees the old one. The kit has no
reallocation service.

## 8. `CreatePlayerObjectState` and `root`

After the records are swapped into the name order, the spec rebuilds `sibling`, `child` and `parent` but
does not say what `root` becomes. The module leaves it as the first record. `Object3do` has no `parent`
field, so the parent link is the record whose object has the node in its child chain.

## 9. The effect command's pose (spec 4, "The effect command")

The kit's replay notes say `UpdateObjectState` is "called by the renderer and by a script's
sound-and-smoke effect"; the spec's effect command says "the model is posed (section 4)". The module
poses as `PoseUnitModel` does (the unit's angles into `pos`, always posed). If the original goes
through the update rule (pose only when the angles are 8 or more away from `pos` or `animDirty` is
set, and `cacheDrawCount` cleared for a coloured root), the model state differs after an effect that
is visible to the player and whose unit turned by less than 8.

## 10. Names of the unit-value arguments of GET_UNIT_VALUE_4

The spec's opcode row takes "*a*, *b*, *d*, *e*, *f*" (no *c*). The module pops five words in that
order and uses the fifth as the number, the fourth and third as the first and second argument.
