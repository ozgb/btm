# Spec questions

## Q1. The wind_meteors module of /work/wind_meteors/ is an older interface than the kit the core is judged against

**What I found.** `/work/wind_meteors/build.sh` builds a module for the wind_meteors interface 1.2
(`git show origin/main:specs/wind_meteors.md`), not for 3.1 (`/data/interfaces/wind_meteors.h`, the kit
`interfaces-v59`, `/work/specs/engine-core.md` section 8). Evidence (`wasm-tools print module.wasm`, `src/lib.rs`):

- exports `UpdateWindOnStream`, `EnableMeteors`, `DisableMeteors`, `SetMeteorParams`, `CmdMeteor`, and
  `UpdateWind` with no argument; it has no `Apply`. The manifest entry of the kit (`/data/wasm/modules.json`,
  `wind_meteors`) lists the exports `UpdateWind(int)`, `UpdateMeteors`, `Apply`, `InitMeteors`,
  `EmptyShutdownPreCleanup`, `LoadMeteorDefaults`, `SaveMeteors`, `LoadMeteors`, and nothing else
  (`docs/module-abi.md` 9.1: the exports must equal the entry's exports, the data words and the two fuel
  functions).
- imports `weapons.SpawnProjectile` and `services.CommandArgs_GetIntArg`, which the kit's manifest and
  `interfaces/services.h` 4.0 do not have, and does not import `services.Emit`. The loader refuses it:
  `cannot find definition for import (weapons,SpawnProjectile)`, class `instantiate`.
- its `SimGlobals` offsets (`S_NEXT_STRIKE` 568 ... `S_GAP` 648) are 4 bytes above those of the kit's
  `layout.json` (`g_meteorNextStrikeTime` 564 ... `g_meteorScheduleGap` 644).

**Consequence.** The core gate's `host` group replays `tests/replay/wind_meteors/` against the submitted
module with `Apply` calls (kinds 64 to 69) and `i services.Emit` lines. The module of /work/wind_meteors/ cannot
answer them, so the `host` group cannot be `equal` with it, whatever the core does. I was told not to change
/work/wind_meteors/ and I did not.

**What I did instead of guessing.** I checked the core's host side with a throw-away copy of the module that I
patched in /tmp (`Apply` over the old slots, `Emit` for the spawn, the sim offsets of the kit, `UpdateWind(stream)`;
it is not in the repository and is not what I submit). With it the core's replay equals every `w` and closing `o`
line of all three recordings in `tests/replay/wind_meteors/` (`tools/host_check.py`: 613, 349 and 309 calls
equal, no fuel overrun at the 250 budget). So the remaining difference is the module.

**Question.** Is the module at /work/wind_meteors/ meant to be rebuilt for 3.1 (by whom: the module's own
session), or is the `host` group expected to be judged with the module as it is? I submitted the module as built.

## Q2. The row order of the `hash` group (resolved)

The current `core-gate.md` and `engine-core.md` section 5 say the rows come by tick and then in the row order, whatever
the order of the dump's blocks. The core sorts them so (session 5); a block that comes back replaces its earlier rows.

## Q3. Unknown order-effect class in the `hash` group (resolved, answer changed in session 8)

`engine-core.md` section 5 and `trace-format.md` section 11 say a class above 5 fails the run. The core now answers `[]`
for such a dump (as for every dump it cannot hash).

Session 8 (v82): the core now answers `{"error":"dump"}` for a dump it fails (class above 5, condition class 0, any unreadable
block), as `core-gate.md` states, and checks both classes on every line of every block, not only in the `world` row.

## Q4. `FindSlotByDpid(-1)`: 10 in the ABI, 0 in the replay

`docs/module-abi.md` 9.3 says the service answers 10 for -1 and leaves the line `i services.FindSlotByDpid -1 = 10`; the
`find_slot_none` vector and `engine-core-transition.md` 4.4 have the replay answer 0 and write the line without a result,
because the recording has no line for it. The core follows the vector: in a replay every non-malformed sim service answers
from the recording, or 0 and an `i` line when the recording has run out. Not blocking.

## Q5. Intermittent `exit status 1` in the gate's verdicts

The same binary gets `failed`, `exit status 1`, on one to four vectors of a run, a different vector each time (req1 to req5 of
session 8: loader, fuel, hash, host vectors), and a run with none (req6). The core has no code that exits with 1, the local gate
never reproduces it (also under load and with `ulimit -v` of 20 MB), and its peak RSS is 13 MB. Evidence in IMPLEMENTATION-NOTES.md.
I could not find the cause on this side; the core has no `fn main` since req5 (see the notes), which did not remove it.
