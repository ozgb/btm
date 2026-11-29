# scripts implementation notes

## What was built
`scripts/` is a `no_std` Rust cdylib (`src/lib.rs`, with the bit-exact maths in `src/math.rs`), built by
`scripts/build.sh`:
- `ld-wrap.sh` is the linker wrapper of the wind_meteors module (drops `--stack-first`, `--allow-undefined`
  and the `__heap_base`/`__data_end` exports; adds `--no-stack-first` when the linker lists it).
- Link options: data base 589824, table base 432, stack 4096, `--import-memory --import-table`.
- The fuel pass is the kit's `tools/wasm_fuel.py` (rule v1); `--check` accepts the module (29255 bytes).
- `target-cpu=mvp` plus sign-ext and bulk-memory. No saturating float conversion is left in the module
  (`trunc64` in `math.rs` truncates a double by its bits).
- All 21 slots of the entry are exported. `UpdateObjectState` keeps the table import alive and does
  nothing (`UnitDrawView` has no layout in the kit). The three engine slots are not exported.
- Imports: `map.GetGroundHeight`, `los_radar.IsUnitVisibleToPlayer`, `services.SimAlloc`, `SimAllocTagged`,
  `SimFree` and `Emit`, nothing else. `Emit` publishes SET_YARD, AIM_DONE, EXPLODE_PIECE, ATTACH_TO_PIECE and
  SCRIPT_VALUE with the sizes of the entry's `publishes` (12, 16, 16, 20, 16).
- No statics but the four data words and constants (the strings, the table anchor, the maths tables).
- Rotation of a point, the angle of a vector, hypot and `bx_ftol` are the kit's runtime ported to Rust
  (`runtime/*.c`; the double-double arctangent tables are in `math.rs`). The sine and cosine of a 16-bit
  angle at 64 bits are computed (a 120-bit fixed-point Taylor series, rounded to nearest even) rather than
  read from the 65536-entry table, which would not fit the 32 KB window. `mathtest/` (a std crate that
  includes `math.rs`) checks them against `runtime/vectors` (`rotate_point`, `angle_of_vector`, `hypot`,
  `ftol`: no difference) and against the kit's generator for all 65536 angles (no difference).
- A direct-mapped cache of 16 `Trig` entries lives on the stack of one slot call (no static).
- `tools/replay.js` replays the four recordings of `tests/replay/scripts/` against the module with node
  (`node tools/replay.js module.wasm RECORDING [--cob=ptr|off] [--smoke]`). It names objects as the format
  does, sets the `r` lines, calls the slot, compares imports, `w` and `o` lines. `--smoke` also poses every
  unit's model and checks that the posed `offset` of each piece equals the piece-offset rule, and prints
  the stack depth reached (about 1.1 KB of the 4 KB).

## Verdicts, in order
1. req1: `refused`, `scripts: the manifest has no size_budget` (no scenario played).
2. req2: `refused`, the same, with budgets given as extra files in the request directory.
3. req3: `refused`, the same, with more file names tried.
4. req4 (the final 29255-byte module, nothing but `module.wasm` and `subsystem`): `refused`, the same.

The gate never reached the module, so there is no gate verdict on its behaviour. The local replay of the
four recordings (78 calls, `--cob=ptr` and `--cob=off`) is equal except for the two `SetCob` calls of
`orders-air` and `orders-factory`, whose recorded import lists are empty while the spec (2, "The manifest
entry") says a module that allocates the two blocks adds `SimAlloc` lines; the module makes them.
The most fuel any one call of those recordings burns is 1885.

## Unclear points in the spec or kit
All are in `SPEC-QUESTIONS.md`; in short:
0. no way to give the gate the budgets (above);
1. the file checksum of `SetCob` has no input; the module rebuilds it from the table's memory (the file is
   taken to start at the table's address, its length is the end of the last name, relocated words are
   un-relocated by subtracting the table address);
2. whether the `ScriptTable` pointers are addresses or offsets (the module accepts either);
3. `UnitDrawView` has no layout, so `UpdateObjectState` does nothing;
4. TURN's delta uses the rotation as a signed `short`;
5. unit values 12 and 14 are masked to 16 bits unsigned;
6. the pose's restore of the other top-level pieces;
7. the order and re-run behaviour of the two allocations of `SetCob`;
8. `root` after the player state's reordering;
9. the effect command's pose (PoseUnitModel's or the update rule's);
10. the arguments of GET_UNIT_VALUE_4.
The kit has no `RecordSimEvent` import for scripts, so no sim event is recorded, and no `map` import for
the drop of a carried unit, so DROP_UNIT takes its word and does nothing (spec 2 and 4).

# wind_meteors implementation notes (an earlier task)

## What was built
`wind_meteors/` is a `no_std` Rust cdylib (`src/lib.rs`) built by `wind_meteors/build.sh`:
- `ld-wrap.sh` is the linker wrapper. rustc passes `--stack-first` and `--allow-undefined`, which the ABI forbids, so the wrapper removes them. The `__heap_base` and `__data_end` exports are removed the same way.
- `fuel.py` is the fuel pass (ABI 11, rule v1). It works on the `wasm-tools print` text: it inserts the decrement at every function entry and loop top, then adds the counter global, `__fuel_set` and `__fuel_get`.
- Link options: data base 196608, table base 48, stack 4096.
- Flags: `target-cpu=mvp` plus sign-ext and bulk-memory, so no non-trapping float conversions. `d2i` does the guarded double-to-int conversion by hand.
- Every helper is `#[inline(always)]`, to keep the fuel use of a tick small against the 250 budget.
- Block fields are packed (unaligned), so all accesses are unaligned loads and stores at the offsets in `layout.json`.
- The sine table is a 512-entry `static` generated from the spec formula.
- `EmptyShutdownPreCleanup` volatile-reads a static function-pointer table. That keeps the `env.__indirect_function_table` import, which ABI 9.1 requires, and it is the element segment at table base 48.
- The module is 6850 bytes against a 13100 budget.

## Update to spec v59 / kit interfaces-v59 (wind_meteors 3.1)
- `UpdateWind(stream)` is one slot now; `Apply(event, size)` replaces the Enable/Disable/SetMeteorParams/CmdMeteor entry points (kinds 64-69, size checks per the spec).
- A meteor is published with `services.Emit` (a 36-byte SPAWN effect, weapon as a slot in `Game.weapons`, -1 for none) instead of `weapons.SpawnProjectile`. The `CommandArgs_GetIntArg` import is gone.
- `SimGlobals` meteor offsets moved down by 4 bytes (checked in `layout.json`); `Game` offsets are unchanged.
- `d2i` now follows the spec: truncate to 64 bits and keep the low 32; NaN, infinity or 2^63 and above gives 0 (the old one gave 0x80000000 on overflow).

## Verdicts, in order
1. req1: `equal` (3 recordings, every scenario, digest and view).

2. req2, req3: no verdict. The gate answered at once with `the gate wrote no usable result (exit 2): No such file or directory: .../gate/reqN/out/result.json`. The module submitted is byte-identical to req1's (6850 bytes), so this is a gate fault, not a difference.
3. req4 (after the review answers, same 6850-byte module): `equal` (3 recordings, every scenario).

## Answers to /srv/inbox/review.md
- 1 (`--no-stack-first`): `ld-wrap.sh` now appends `--no-stack-first` when the linker's help lists it. The local LLD 20.1.8 doesn't, and rejects it, so it's left off there and the stack falls after the data (top 202176, in the window). Not verifiable against 22.1.8 here.
- 2 (`EmptyShutdownPreCleanup`): kept. The volatile read keeps the table import and element segment ABI 9.1 requires; commented in the source. Unobservable.
- 3 (unterminated name): the spec calls it undefined; the copy is bounded at 32 bytes. Kept.
- 4 (weapon slot range): the spec says it never happens in a match. No guard.
- 5-8: nits, left. The dead `return` and spare NUL in `BAD` are harmless; `d2i` guards follow spec 5; the size-guarded arms are correct.
- 9: `fuel.py` and `build.sh` now use temporary directories and the unused `ng` is gone.

## Unclear points in the spec or kit
- ABI 3.1 says `--no-stack-first`; this toolchain's linker default already puts the stack after the data, so the option is not passed. rustc's `--stack-first` is removed by the linker wrapper. The stack top (202176) lies inside the window.
- `fuel.py` is my own pass (the kit now has `tools/wasm_fuel.py`; its `--check` accepts the module).
- `SaveMeteors`, `LoadMeteors`, `FatalError` and the Q3 outcomes follow the spec text only; no recording has them.
- The header's DISABLE comment ("drops no meteor") reads differently from spec Q4 (a due shower starts and is then made inactive); the module follows the spec and was equal.

## Second session (kit interfaces-v89, v90 from req27)

Changes: the merge of `main` and `spec-scripts`; imports now `map.CanPlaceUnitFootprint`, `services.SimRealloc`,
`RecordSimEvent`, `RandomInt` (kept alive by a branch on `i32::MIN`, a range no recording draws) beside the old
ones, as the entry lists; `SetCob` uses `SimRealloc` (pieces, then statics, new statics extent zeroed, pieces
zeroed); the effect command updates the model by the update rule and records THRUST/WAKE/BUBBLES/WHITE_SMOKE/
BLACK_SMOKE through `RecordSimEvent`; DROP_UNIT calls `CanPlaceUnitFootprint` (flags 1, a copy of the cell);
`UpdateObjectState(view)` runs the update rule on the unit record (model state at 158, angles at 100); TURN's
rotation is unsigned; `CreatePlayerObjectState` sets `root`; `NewUnitScript` copies the `CobScript` class word
(`class_words[5]`, load data base + 20) into offset 0; table pointers are plain linear addresses.
`tools/replay.js` knows the new imports and a memory big enough for the class table; my replayer is equal on all
40+8+20+10 calls of the four recordings.

Verdicts, in order (all `differs`, a gate that plays the recordings):
1. req1 (first build): console-iwin call 1 `CobScript#2.activeCount`, orders-air call 0 `CobScript#1.activeCount`,
   orders-factory call 1 `Unit#2.script` (`CobScript#?`), orders-move-attack call 1 `CobScript#1.statics`.
2. req2 (table pointers as plain addresses): the same four.
3. req3 to req26, req28 to req31: probe builds (a number written into `activeCount`, `Unit.script` variants, a
   no-op `SetCob`). They showed that the script table is not in the memory (SPEC-QUESTIONS 11), that the class
   word is needed (13) and that `SetCob` is refused by the glue (12). req13 and req29 were my own mistakes (a
   scan past the memory end: `failed`; a build without the `SimRealloc` import: `refused`).
4. req27 (class word written, kit v90): orders-factory now fails at `SetCob` as a glue `failed`; the others as before.
5. req32 (the final module): the same as req27.

The module is therefore blocked on the questions 11 and 12 of SPEC-QUESTIONS.md: the gate does not give the module
the script data, so no recording that runs a thread, starts a script or reads a script table can be equal.
Unclear in the spec or kit besides: the spec's "writes 0 at offset 0" of `NewUnitScript` (13), the kit moving to
v90 during the session (14), and the file checksum of `SetCob` (1 above), which could not be tested.
