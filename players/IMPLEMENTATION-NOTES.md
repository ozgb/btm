# players implementation notes

## What was built
`players/` is a `no_std` Rust cdylib (`src/lib.rs`), built by `build.sh`:
- `ld-wrap.sh` (the same linker wrapper as wind_meteors') drops rustc's `--stack-first`, `--allow-undefined`, `__heap_base` and `__data_end`.
- Link options: data base 524288, table base 368, stack 4096. The stack falls after the data, inside the window (top 528528).
- Fuel: `/data/tools/wasm_fuel.py` runs on the linked module (rule v1); `--check` passes.
- All eleven exports and the five data words follow the manifest entry; imports are exactly the entry's list.
- All block access is unaligned raw loads and stores at the offsets of `layout.json`. The module has no statics beyond the five data words and a one-entry function-pointer table that keeps the `env.__indirect_function_table` import (read volatile in `Shutdown`).
- Buffers (path event 28 bytes, 64 waypoints, 256 unit ids, mission params) are on the stack, about 1 KiB at the deepest.
- The module is 15242 bytes. The entry is `blocked`, so there is no size or fuel budget to meet.

## Verdicts, in order
1. req1: `equal` on all 11 recordings (`budgets: not_judged`, scenarios not judged: the entry is blocked).

## Unclear or open points in the spec and kit
- A radius condition (`VictoryMoveUnitToRadius`) already satisfied: the spec states the clamp and the `UnitsInRange` walk without a `satisfied == 0` guard (unlike the passes and build classes), so the module repeats them on every check. No recording shows it.
- A scan of a slice whose `unitsBegin` is null is not defined; the module visits nothing.
- The condition count is capped at 16 where the lists are walked (the spec says "at most 16").
- `PLAYERS_KILL_UNITS` is specified to test only alive and dying flags, not `unitDefIndex`; implemented as written.
- Everything the spec lists under "Not covered by any recording" (respawn, watch mode, rank pass, cheats, SEND_UNIT, unannounced transfer, etc.) is implemented from the text alone and unverified by the gate.
- `docs/module-abi.md` §3.1 asks for `--no-stack-first`; the local wasm-ld (20.1.8) doesn't list it, so the wrapper only adds it when the help does. The resulting layout (stack after data) was checked by hand.
