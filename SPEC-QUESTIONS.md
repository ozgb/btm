# Spec questions: ai

## Q-A. The gate returns no result for the `ai` module

Submissions req1, req2 and req3 (a valid module: `wasm-tools validate` passes, the exports are exactly the entry's
`exports` + `data` + `__fuel_set`/`__fuel_get`, the imports are exactly the entry's list, the data, bss and stack
(top 314464) lie inside the window 294912..327680, the element segment is at table base 144, the metering surface
passes `tools/wasm_fuel.py --check`) were each answered within a second by

    {"error": "the gate wrote no usable result (exit 2): [Errno 2] No such file or directory: '.../gate/reqN/out/result.json'", "gate": "oraclegate"}

`docs/module-abi.md` section 15 says `oraclegate` stops with an error and writes no result when `check-module` could
not run (exit 2). The spec (section 2, "Fuel", and section 8) says the kit's manifest entry for `ai` sets neither
`fuel_budget` nor `size_budget`, so `check-module` has no budget to compare the module against (ABI 4.2 makes both
required unless the entry is `blocked`; 11.3 gives `fuel_budget` the range 1 to 2147483647). I think that is why the
check cannot run, but I cannot see the gate's log. The same message answered wind_meteors' second and third
submissions in its notes, then went away without a change to the module.

Question: does the engine set `fuel_budget` and `size_budget` for `ai` before the gate can judge it? Until it does I
cannot get a verdict, and I do not know the size the module has to stay under (it is 25713 bytes now).

## Q-B. `services.RecordSimEvent` is not in the entry's imports

Spec section 2 ("Events") says BuildTimer records `SIM_EVENT_BUILD_QUEUE_SOUND` through `services.RecordSimEvent`
and in the same sentence that the kit's entry does not list it; section 8 repeats the gap and says the spec "works
around" it, but no workaround is given. ABI 9.1 requires the imports to be exactly the entry's list. I did not import
it, so the event is never recorded (arguments would be the unit's `playerIndex` and 1, kind 23, flags 0). If the event
digests (`reference/events/`) are judged, the scenarios will differ at the first AI factory queue.

## Q-C. Smaller ambiguities I resolved by reading the text (no recording covers them)

- `BlockVector`'s field offsets inside a 16-byte vector: I took the pad as the first four bytes (begin at +4, end at
  +8, capacity at +12), so `Group.units` at 16 ends at 32 (the record's size). The spec says "a pad byte and three block offsets".
- ScoutTimer pass 1, the length limit and the base y apply to `capture` units only (the sentence reads "for a
  `capture` unit, base's y becomes ..., and the position is rejected when ...").
- AssaultTimer, small squad branch: when none of timers 5, 1 and 4 has a position, the timer ends without attacking.
- `weight`/`limit` profile lines, `LoadProfiles` and `ResetAIPlayers` are engine slots, so the module has no profile parser.
- The squad scout's "0 or `(base - 1) << 16` by `RandomInt(2)`": a non-zero draw picks the far edge.
