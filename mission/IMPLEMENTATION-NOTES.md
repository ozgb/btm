# mission module

A query-only module: 12 slot exports (plus the four data words and `__fuel_set`/`__fuel_get`), no function imports (it imports `env.memory` and the table). It reads the Mission record through `g_game` + `Game.net` (offset 233961)
and `g_blockBase`, using the offsets of `layout.json`. The engine's slots are not in the module (spec section 2).
`build.sh` builds it with rustc and `ld-wrap.sh`, then runs the kit's `tools/wasm_fuel.py` (fuel rule v1).

## Verdicts, in order
1. req1: refused, "has no data segment, so its data and stack cannot be placed".
2. req2: refused, "the manifest lists env.__indirect_function_table, which the module does not import".
3. req3: equal (recording mission/console-ilose; budgets not judged, the entry is blocked).
4. req4-req14: not recorded by earlier sessions; no verdict is claimed for them.
5. req15: equal on console-ilose and long/mission-build-unit, after the review fixes and the spec merge.
6. req16: equal on console-ilose and long/mission-build-unit (after the second review round).

## Review answers (review.md)
1. Risk: the notes were wrong; ABI 9.1/2.2/2.3 do require the table import, element segment and data segment. `TABLE_ANCHOR`
   is the documented approach. `build.sh` now runs `wasm_fuel.py --check` and fails if the table import is missing.
2. Panic handler is now `unreachable()`.
3. All address arithmetic uses wrapping ops (the name-slot address too, fixed in the second review round).
4. Named constants (`RULE_SIZE`, `UNIT_SIZE`, `FEATURE_SIZE`, ...) and shared `rule_count()`/`rule_at()`.
5. `GetMissionParams` and the tail of `GetMissionUnit` use `core::ptr::copy` on bytes (memmove, no alignment/disjointness assumption).
6. `build.sh` quotes the linker path; the tool path comes from `FUEL_TOOL` (default /data/tools/wasm_fuel.py).

## Unclear points
- Earlier note "the spec/ABI doesn't say the table import is required" was wrong (ABI 9.1); spec section 2 now says
  "no function imports", which resolves the conflict.
- The verdict lists only `console-ilose`; `long/mission-build-unit` isn't reported (req15 reports both).

## Second review round
1. Risk: `CountStartPositions`/`GetStartPosition` read the count and rules table once before the loop; `rule_at` is `inline(always)`.
2. Nit: copies are byte `ptr::copy` (memmove).
3. Nit: name-slot arithmetic now wrapping.
4. Nit: wording fixed above; req4-req14 verdicts unknown.

## Third review round (review.md: 0 bug, 3 risk, 3 nit)
1. Risk, huge `ruleCount`: no change. The spec (sections 3, 4) leaves a consistent record, and the loop is bounded by the count read once at entry.
2. Risk, null tables with a count: no change. Spec section 4 requires 0 only for the given-out strings; a record with a count and no table is not a consistent record.
3. Risk, coverage: agreed. The recordings exercise 8 of 12 slots; the other paths (GetMissionIndex, HasMissionName, None outcome, out-of-range) are read against spec section 4 only, no verdict covers them.
4. Nit: `FEATURE_Z` renamed `FEATURE_Y` (offset 132 is `y`); `FEATURE_NAME = 0` added and used for the `name` address.
5. Nit, `TABLE_ANCHOR`: the refusal came from the gate's loader ("has no data segment, so its data and stack cannot be placed", req1), and req2 refused a missing table import. Whether the anchor itself is needed beyond the data segment is untested; kept because it is harmless.
6. Nit, start function zeroing the bss: kept; it does not read the data words and the loader zeroes the window anyway (ABI 2.2, 3).
7. req17: equal on console-ilose and long/mission-build-unit.

## Typed access through `btm-abi`
The module's raw addresses and its copies of the memory helpers are gone: it reads the record through `../abi` (`btm-abi`), so a build of
`mission/` needs `abi/` beside it. No behaviour changed inside the contract, and no spec. Outside it: a null `rules`, `units` or `features`
with a count above 0 is an empty table, where the module read from the start of the block before.
- `TABLE_ANCHOR` is `TABLE_IMPORT`, as in the other modules.
- Not judged by the gate yet. It was compared with the module before the change on 400,000 random slot calls: the results, the block and the
  out structs at the end of the call, and the fuel are the same.
