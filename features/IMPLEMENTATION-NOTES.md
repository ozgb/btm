# features implementation notes

## What was built
`features/` is a `no_std` Rust cdylib (`src/lib.rs`), built by `build.sh` (the wind_meteors build: `ld-wrap.sh` filters
the linker arguments, data base 262144, table base 112, stack 4096; the fuel pass is the kit's `tools/wasm_fuel.py`).
It exports the eleven slots of the manifest entry and the four data words, and imports the entry's list exactly
(checked with `wasm-tools print`). The module is about 12 KB.

The code follows the spec's definitions one for one: D4 to D19 are `move_spot`, `take_spot`, `remove`, `place`, `light`,
`fell`, `replace`, `burn_out`, `spread`, `hit`, `reclaim`, `animate` and `scan`; `smoke` is D16's smoke. Block
fields are read and written at the offsets of `layout.json`, with unaligned accesses. A pointer in the block
(`Game.cells`, `Game.features`, `Pool.entries`, a unit offset) is a block offset and gets `g_blockBase` added; the
`Feature.seq*` and `Spot.anim.src` fields are linear addresses passed on as they are. `FeatureTypeCount` reads a
static function table, which keeps the table import ABI 9.1 requires.

## Verdicts, in order
1. req1: differs. Three recordings equal; `mission-build-unit` and `orders-air-fights` at `scripts.ObjectStateSize`,
   `edges-targeting-lead` at `import 1 services.GameRand` (call 787, tick 117).
2. req2 (the object address plus the block base): the same.
3. req3 to req8: probes (one import call added to print a value, see `SPEC-QUESTIONS.md`); all differ, at the probe.
   The probes are not in the committed source.

The committed source is req1's module. No verdict `equal` on all six was reached; the open questions are in
`SPEC-QUESTIONS.md` (Q-A, Q-B).

## Where the spec or kit was unclear
- `Feature.object` (Q-A) and `GetGafSequenceFrame` of the `anim` cursor (Q-B), as above.
- D8's table: "FREE_STATE ... then PASS_MAPS" with a "when" that I read as applying to FREE_STATE only; the
  recordings that pass (console-features' REMOVE_ALL, 550 placements) agree.
- Apply's limits for PLACE on `feature`: I test the integer as given (below `featureCount`, or 0xffff, or 0xfffc), and
  place its low 16 bits. No recording has an event outside the limits.
- What the spec does not show and the recordings do not hold (a plain REMOVE, a model RECLAIM, game type 3, a full
  pool, the scan's seeding) is written from the spec alone and has not been run against a recording.
