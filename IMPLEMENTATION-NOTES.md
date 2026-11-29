# wind_meteors implementation notes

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

# weapons implementation notes

## What was built
`weapons/` is a `no_std` Rust cdylib (`src/lib.rs`, `src/sine.rs`) built by `weapons/build.sh`: `ld-wrap.sh` strips the
link options the ABI forbids, the link uses data base 360448, table base 208 and a 4096-byte stack, and the kit's
`tools/wasm_fuel.py` meters the result (rule v1). All nine slots of the manifest entry are implemented from the
spec; the other nine are engine slots. Block reads and writes go through bounds-checked helpers, so a stray
pointer reads 0 instead of trapping. The module is about 48 KB; the kit names no size or fuel budget for weapons.
The table import is kept by a volatile read of a one-entry function-pointer table. `sqrt`, `acos` and `atan2` come
from the compiler's built-in libm; `hypot` follows the kit's steps in plain doubles.

## Verdicts, in order (recordings only; scenarios, digests, budgets and views were "not_judged")
1. req1 differs: 5 recordings (cache cursor, area-damage rows, projectile `time`, meteor position).
2. req2 differs/failed: traps in two recordings (a damage-table pointer, see below), one smoke event.
3. req3-req10: probes for the model pointer (see SPEC-QUESTIONS.md Q-A); same verdict, only combat-deaths differing.
4. req11, req12, req14, req16: combat-deaths failed (memory access) after the cache fix; the other 8 recordings equal.
5. req17: after the bounds-checked reads, combat-deaths differs at call 56; the other 8 equal.
6. req20 (final): `differs`, 8 recordings equal, `combat-deaths` differs at call 56 (a shatter, needs the model's faces).
7. Merged spec-weapons (detonation's last argument is *hostile*; area damage and cruise distances use the whole part, `>> 16`). The module already did both, as found from the recordings. req21 (final): `differs`, 8 recordings equal, `combat-deaths` differs at call 56 only (Q-A, the model's faces).

8. After merging the v89 spec: req1 `differs` (`combat-deaths` call 56, the shatter read no faces). The cause was mine, not the spec's: the
   read bounds stopped at the load-data base, so the model copy in `load_data` read as 0. They now reach the memory's end (336592896).
   req2: `equal`, all 9 recordings. Scenarios, digests, budgets and views were `not_judged`.

## Where the spec or the kit was unclear (details and evidence in SPEC-QUESTIONS.md)
- The model is read from the `load_data` copy (spec v89 and ABI 7.1 say so; Q-A was my bounds fault and is closed).
  `vertexCount` still falls back to the allocator's size word before `points` when the object reads 0.
- The explosion effect of a non-water detonation takes the *hostile* flag as its last argument (spec says 0).
- A line-of-sight projectile's `time` divides by the weapon's `speed`, not its start speed.
- Distances of the area damage are whole parts (`>> 16`), not the low 16 bits of the raw length.
- A meteor moves by its direction only (no wind, gravity).
- Guesses that no recording checks: the 3D length is `hypot(hypot(dx, dz), dy)`; the damage-table vector words and
  name pointers are read as addresses (a value below the block base is taken as an offset); the argument order of
  `network.SendUnitDamage` (victim, attacker, amount, heading byte, kind); the heading of a line-of-sight turret's
  handler subtracts the unit's heading as the ballistic one does; `INIT_SLOTS` does not store the aim callback's
  vtable word (the replay sets it by hand and the module does not know its address); an AIM_DONE callback is valid
  when it names slot 0 to 2 of a unit inside the pool.
- The kit has no `check-module` tool, so the surface was checked with `wasm-tools` and `wasm_fuel.py --check` only.

- Q-B items 1 and 3 are fixed in the spec (spec-weapons merged); Q-A is closed.

## Review answers (after the v89 merge)
Verdicts: req1 `differs` (two review edits regressed: AREA_DAMAGE through the detonation path made an extra
`los_radar.GetMapCellAtPosition` in mission-timer, and a single-pass debris filter changed the bytes left past the count);
req2 `equal`, all 9 recordings (scenarios, digests, budgets, views `not_judged`).
- 1 fixed: AIM_DONE also requires the slot's unit to be `alive`.
- 2 fixed: the direction is recomputed only when the turn did not detonate.
- 3 kept: the recording mission-timer shows the reference's AREA_DAMAGE makes no cell query, so it does not go through the detonation path; the gate says equal.
- 4 fixed: compaction re-points with no cap (the old target index is read from the pointer after packing; a moved entry is one whose compactIndex is not its index).
- 5 fixed: interceptor chains nest at most 4 deep (`MAX_DEPTH`), which fits the 4096-byte stack.
- 6 open: `SendWeaponFire` takes `block` arguments and the muzzle is a stack temporary; no recording is a network game. Written to SPEC-QUESTIONS.md.
- 7 partly: the cap is now 4096 entries; the table's layout and pointer form stay a guess (the spec gives neither).
- 8 kept: the shifting removal leaves the old last entry's bytes past the count and the stored state shows them (req1 proved it).
- 9 fixed (dead code, `MEM_END`, `cell_xz`, `shot_time` argument). 10 left: the literals match layout.json today.
- 11 kept: the local LLD rejects `--no-stack-first`; the stack top is inside the window.
