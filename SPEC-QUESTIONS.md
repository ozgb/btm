# Spec questions: weapons

## Q-A. The loaded 3DO model is not readable by the module in the recordings

Spec 4 ("A piece explosion", "Shattering a piece into debris") has the module read the model:
`ModelPiece.object` (a `load`-kind pointer, `Object3do`: `vertexCount`, `faceCount`, `firstFace`, `faces`,
each face's `nverts`, `flags`, `tex`, `color`, `vindex`). `docs/module-abi.md` 7.1 says a module reads load data
at its linear address.

Evidence from `tests/replay/weapons/combat-deaths.txt`, call 52 (`Apply` EXPLODE_PIECE, tick 857, Unit#2, piece 1):

- `ModelState#1.pieces[1].object` is `UnitDef#112+1073`; the load line's bytes hold `1,9,6,-1` there
  (state, vertexCount 9, faceCount 6, firstFace -1), as example 3 says.
- In the module the field holds 4075801 (0x3E3119). Reading 4 words at that address, at the address minus 1073
  (the file start), at that address plus the block base, and scanning +-64 KiB around each for the words
  `1, 9, 6, -1`, gave only zeros and no match (probes sent through `RecordSimEvent` arguments and read back from
  the verdict). The model's bytes are not in the module's memory.
- The module therefore cannot read `vertexCount`, `faces`, `vindex`, `tex`, `flags` or `color`. The next
  EXPLODE_PIECE of the recording (call 57, flags 4099, piece 0) is a shatter of 10 faces; its draws and its
  `Debris`/`DebrisPiece` writes cannot be made without the face list.

What I did: `vertexCount` is read from the object when it is non-zero, else from the 4-byte size word that
precedes the `points` array in the block (`points` is `object->vertexCount*12` bytes, and the allocator's header
holds 108 for 9 vertices). That makes the cache lines of call 52 equal. The shatter's face walk finds no faces,
so the module differs from call 57 on.

Question: where does a module read the faces of a model from in the replay (a mapping of the load files into
the shared memory at the address the field holds, or another source)? If the kit means the file to be mapped,
the wasm replay does not map it for `combat-deaths`.

## Q-B. Smaller points (answered by the recordings, listed for the spec)

- The last argument of the explosion effect of a detonation that is not the water case is the *hostile*
  flag (1 when the impact cell is below sea level), not 0: a unit hit over water records no smoke
  (`mission-radius`, tick 1649). Spec 4, "A detonation", step 5 says 0.
- `time` of a created line-of-sight projectile divides by the weapon's `speed`, not by the speed the projectile
  starts with (`startSpeed`): `orders-air-fights`, tick 114 (510 << 16 / 1048576 = 31, recorded 145).
- Distances of the area damage (units, features) and the cruise test are in whole units: the length is
  taken, truncated, and its whole part (`>> 16`) is compared with the radius (`console-ilose`, tick 30). Spec
  says "the low 16 bits of the truncated length".
- A meteor projectile moves by its direction only: no wind, no gravity (`console-features`, tick 71).
- "cut to 16 bits" in the pitch rule is the whole part (`>> 16`) of the truncated distance, as the
  vertical-launch example's -206 shows.
