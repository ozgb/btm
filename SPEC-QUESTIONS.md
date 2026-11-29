# Spec questions for `scripts`

Each item says what the spec leaves open, the evidence, and what the module does meanwhile.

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
