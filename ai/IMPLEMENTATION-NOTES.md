# Implementation notes

## ai implementation notes

### What was built
`ai/` is a `no_std` Rust cdylib (`src/lib.rs`) built by `ai/build.sh`:
- `ld-wrap.sh` (the wind_meteors wrapper) drops `--stack-first`, `--allow-undefined` and the `__heap_base` and `__data_end` exports.
- Link options: data base 294912, table base 144, stack 4096, `--import-memory --import-table --gc-sections`.
- Codegen: `target-cpu=mvp` with `+sign-ext,+bulk-memory,-nontrapping-fptoint,-multivalue,-reference-types` (rustc 1.87's `mvp` still enables non-trapping conversions; the explicit `-nontrapping-fptoint` removes `trunc_sat`). Every float-to-int conversion goes through `ftol`, which implements `bx_ftol` (guard, then truncate to 64 bits, keep 32).
- The fuel pass is the kit's `tools/wasm_fuel.py` (`build.sh` runs it last). The module is about 25.8 KB.
- `sqrt` is declared `extern "C"`; LLVM lowers it to `f64.sqrt`, which is correctly rounded.
- The module has no state of its own. Two static areas exist: the sine table (read only) and a 14336-byte work area (`BUF`) used by the feature placement heap, the assault rebalance and a probe's seen-unit list over 64 entries. It is zeroed again before each of those returns, so the statics hash does not move. The 4 KB stack holds the other temporaries (a probe's first seen-unit buffer is 64 entries).
- Block fields are read and written unaligned at the offsets of `layout.json`. A `BlockVector` is a pad word and then begin, end and capacity as block offsets (+4, +8, +12).
- Slots follow the spec section by section. `DumpPlayerAI` is an engine slot and is not exported. `names()` (called by nothing; reached through the one-entry table `KEEP`, which `CreatePlayerAI` reads) keeps the manifest's `GetNameSlot` import and the table import and element segment (ABI 9.1); `build.sh` now fails if either is dropped.

### Tests I ran here
- `ai/tools/replay.js` replays `tests/replay/ai/*.txt` under node against `module.wasm`: it builds the recorded state from the `r` lines, answers each import from its `i` line, checks the module's arguments, and checks every `w` line. `console-sight` (814 calls) and `skirmish2` (1804 calls) replay with no mismatch; the most fuel any tick burns is 49592 (set-up) and 7003.
- `ai/tools/unit.js` runs hand-made cases for the paths no recording reaches (Apply kinds 224 to 230, the assault rebalance, the escort, squad scout, spatial and build timers) and prints their effects; I checked the output against the spec by hand.

### Verdicts, in order
1. Earlier sessions (kit v66 era): req1 to req3, req5 to req10 had no usable result (exit 2); req4 `refused` (missing `services.RecordSimEvent` import); req11 `refused` (glue tables). None judged a recording.
2. Session on kit interfaces-v85 (spec-ai merged; the entry lists `services.RecordSimEvent`, the gate judges recordings only):
   - req1: `differs`, `ai/console-sight` call 1 (`CreateSquadManager`), `SquadManager#1.timers[1]`, value `SquadTimer#?`; `ai/skirmish2` equal. Cause: `SquadTimer` has a vptr in `layout.json`; a timer's first word must be its class's word from the `load_data` class word table, and the module left it 0, so the replayer could not name the timer's class.
   - req2: `equal` on both recordings (`ai/console-sight`, `ai/skirmish2`). Module 25864 bytes.

   - Session after merging the changed spec-ai (class word, unit left at group 0) and the review: req1 `equal` on both recordings (module 25911 bytes, kit interfaces-v86).

   - Session merging spec-ai 7dd75ea and the second review: req1 `equal` on both recordings (module 25926 bytes, kit interfaces-v87).

### Session on kit interfaces-v123 (spec-ai-1423)
- Merged `spec-ai-1423`. The entry is no longer blocked (budgets 45100000 fuel, 59800 bytes); `DumpPlayerAI` is an engine slot, so the module does not export it (an earlier session dropped it). The earlier session's other changes (scout build search from the unit's position, capture base height, assault timer without the early return, squad scout destination draws, freeing the record's vectors in `DestroyPlayerAI`) were kept: the spec now states them, and the recordings and scenarios are equal with them.
- Fix: the scout's first pass tested every order of the unit for bit 0x100; the spec says the first order only, bit of value 8. That made `ai/ai-react` diverge at tick 360 (the module skipped a build unit the game did not).
- Verdicts: req1 `differs`, `ai/ai-react` call 360 `UpdateSquads`, `rng.seed` (the module stopped drawing after the fourth `RandomInt(5)`); req2 `equal` on all five recordings and all 45 scenarios, digest and view equal (module 26053 bytes, kit interfaces-v124).
- Unclear: the spec's "bit of value 8" differs from the earlier "bit 8" reading (0x100); the recording settles it as 0x8. `ui-dialogs` shows 2 mismatches in my local replayer but the gate says `equal`.

### Session on the third review (spec-ai-1423 at c271d8c)
- Merged `spec-ai-1423` again (destroy order, assault fall-through and scout destination now stated in the spec; the "not in any recording" list is corrected there).
- Review 1 (risk, caps): fixed. `feature_search`, the squad rebalance and `seen_rating` take a work buffer from `work()`: the static `BUF` when the request fits, else block memory from `SimAlloc`, freed with `SimFree` afterwards. No cell, unit or squad member is dropped any more, and the second `GetSeenUnitsInRadius` call passes `count`. No recording reaches the `SimAlloc` path; the earlier "Kept: caps" answers are withdrawn.
- Review 2: fixed, `O_NEXT` removed.
- Review 3: fixed, `UpdateSquads` is defined before `CreateSquadManager`, so the export order is the manifest's.
- Review 4: the spec text now states the destroy order (c271d8c); the code was already right and the notes' claim was early. Nothing else to change.
- Review 5: the spec now states both branches (assault falls through to the attack branch, scout draws 0 means `base - 1`); this note's earlier "ends the timer" in the unclear list is withdrawn.
- Review 6, local tool only (`tools/replay.js`): a missing export is now a mismatch unless the slot is a known engine slot; `TRACE` tests `ticks`; the `VARB` debug branch is removed; `seenLast` is reset on every call; a recorded `null` equals an unset pointer, so `ui-dialogs` now shows 0 mismatches (the earlier 2 were that representation). Not done: the `Emit` stub still compares only kind and size, so effect payloads no recording checks are verified by reading only.
- Verdict: req1 `equal` on all five recordings and every scenario (module 26124 bytes, kit interfaces-v124).
- Local replay on all five recordings: 0 mismatches (module 26124 bytes).
- Unclear: `mission.GetNameSlot` is in the manifest imports though no slot calls it (the spec says so); the module imports it as required.

### Answers to the second review.md
1. Fixed: `CreatePlayerAI` and `DestroyPlayerAI` ignore a player outside 0 to 9 (the spec now says slot 10 never gets one).
2. Fixed: with a null `PlayerAI`, only timers 1, 4, 8, 9 (which read it) are skipped; the others run.
3. Kept: caps are the work area's size; stated as a limit, no recording nears them.
4. Left: the zeroing is harmless.
5. Fixed: spacings are divided with a floor of 1.
6. Reading chosen: timer 5, else 1, else 4, taking the first whose squad gives an average position (the spec now says so).
7. Stale note: probes use BUF, the scratch area is unused.

### Answers to review.md (first round)
1. Fixed: a probe seeing more than 64 units reads into `BUF` (zeroed afterwards), not the scratch area; the request is capped at 3584 entries.
2. Kept: the caps (1792 feature cells, 3584 units) are the work area's size; no recording nears them. Stated here as a limit.
3. Fixed: `UpdateSquads` skips the timers when `g_playerAI[player]` is null (the spec is silent).
4. The spec now says such a unit stays at group 0 and no `items` changes; the code does that.
5. Left: the class-word indices are literals from `layout.json` `class_words`; the spec now documents the class word.
6. The tools' memories do not reach 0x10100000, so they do not model the class word; they were not re-run after that change. The recordings are judged by the gate (equal).
7. Stale notes below removed.

### Unclear points in the spec or kit
- `BlockVector` is described as "a pad byte and three block offsets"; the layout needs 16 bytes, so I read the pad as a word.
- The build position search never says whose position it starts from; the recordings fit the player's centre.
- Scout length limit and base height: I took "capture units only".
- An assault squad at or below its minimum with no other squad to rally to falls through to the attack branch (the spec now says so).
- Unit-list refresh sums: product formed in double, each sum rounded to float.
- A null `PlayerAI` with a live manager in `UpdateSquads` is unspecified; the timers are skipped.
- Resolved by the spec/kit now: the class word, `RecordSimEvent` in the entry, no budgets judged.

## wind_meteors implementation notes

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

### Session on the fourth review (spec-ai-1423 at 3a089ea)
- Merged `spec-ai-1423` (work areas are in the module's own memory, never `SimAlloc`; sizes beyond the recordings are not defined; the sound event is no longer listed as unrecorded).
- Review 1 (risk): fixed the other way. The `SimAlloc`/`SimFree` fallback is gone; the spec now says a work area is never made with `SimAlloc`. The work area is `BUF` (3584 words) and a list that does not fit is cut at the area's size: at most 1792 feature cells, 3584 rebalanced units, 3584 seen units (the second `GetSeenUnitsInRadius` call asks for that many at most). The spec leaves this case undefined, so this is my choice; the earlier "caps withdrawn" answer is withdrawn in turn. `feature_search` now sizes by `2*count` but zeroes only the words used.
- Review 2 (nit, spec line 1036): already corrected in the spec by 3a089ea; nothing in the module.
- Review 3 (nit, stale notes): fixed above (`DumpPlayerAI`, `BUF` users, caps).
- Review 4 (nit, `names()`): kept. The import and table must exist (ABI 9.1) and nothing in the spec calls `GetNameSlot`, so some reference is needed. The one volatile read in `CreatePlayerAI` is the cost. `build.sh` now checks the result so a dropped import fails the build instead of the gate.
- Review 5 (nit, `work`/`work_end`): fixed, a `Work` value carries the pointer and the room; `end(used)` clamps to the room, so the two values cannot differ.
- Local replay of all five recordings: 0 mismatches (module 26107 bytes). `wasm_modules.py check-module` is not in this machine (no `uv`, no tools file); I used `wasm-tools validate` only.
- Verdict: req1 `equal` on all five recordings and every scenario, digest and view equal (module 26107 bytes, kit interfaces-v124).

### Session on the fifth review (spec-ai-1423 already merged, nothing new)
- Review 1 (bug, `DestroyPlayerAI`): fixed. Each of the nine vectors gets its `SimFree` even when empty (null offset), then the record's: ten calls.
- Review 2 (nit, `build.sh`): fixed. The module is printed once and the check matches `(import "mission" "GetNameSlot"` and `(import "env" "__indirect_function_table"` exactly.
- Module is 26108 bytes. Verdicts: see below.
- Verdict: req1 `equal` (all five recordings, every scenario, budgets judged; 26108 bytes, kit interfaces-v124).

### Session on the profile slots (spec-ai-slots, kit interfaces-v268)
- Added three exports: `ParseDownloadableAiWeightScripts`, `ReparseAiWeightScriptsIfLimitNotSticky` and `LoadProfiles`, and the three imports `files.LengthByName`, `files.ReadAt` and `units.UnitTypeSetAddTypeOrCategory`. The profile-line runner (`run_lines`/`run_line`) is the module's own: tokens, `plan`/`weight`/`limit`, the C-library-style number readers. `Apply` WEIGHT and LIMIT and the `weight`/`limit` lines share `scale_all` and `limit_all`.
- `LoadProfiles`: `GetNameSlot(7)`, the file by `LengthByName`/`SimAlloc`/`ReadAt` (then `ai\default.txt`), the lines, `SimFree`, then the two weight slots for each active computer player.
- `names()`/`KEEP` is now an empty function (the `GetNameSlot` import is used by `LoadProfiles`; the table import still needs a table entry).
- `tools/replay.js` stubs the three new imports (no recording calls them).
- Core: the three slots are no longer registered in `core/src/play/eslots_ai.rs` (their native code and one test are removed), the reload console command calls the module's `LoadProfiles` in its load bracket, `ResetAIPlayers` (still an engine slot) calls it too, `units.UnitTypeSetAddTypeOrCategory` is a signature of the core (it stays a native slot until units exports it), and `core/manifest.json` and `core/src/play/manifest.json` are updated. `python3 -I tools/manifest.py check` exits 0; the core builds (`build_modules.sh`, then `cargo build --release --target x86_64-unknown-linux-musl`), and the `eslots_ai` and `machine` unit tests pass.
- Verdicts, in order: req1 `equal` on all 6 recordings of `ai` and all 58 scenarios (digest and view equal), module 42937 bytes.
- `ai/build.sh`: exit status 0 on the last commit; last line `wrapped /tmp/tmp.*/raw.wasm: 39206 -> 38916 bytes`.
- Unclear: the task names a branch `spec-ai`; the repository has `spec-ai-slots`, from which `impl/ai` was cut. No recording holds a call or import of the three new slots or the file calls, so they are judged only by the scenario traces (tick 1 and `console-sight` from tick 110); see `ai/NONCONFORMANT.md`.

### Session on /srv/inbox/review.md (profile slots)
- Review 1 (risk, `read_double`): fixed. The reader is now exact: a fast path for up to 15 digits and an exponent within ±22, else a bignum division giving a correctly rounded double (ties to even). Tested natively against Rust's parser on 200000 random decimals.
- Review 2 (nit, unchecked `alloc`): fixed; a 0 from `SimAlloc` is a missing file.
- Review 3 (nit, docs): `docs/engine-in-wasm.md` and `core/ENGINE-DUTIES.md` now name only `ResetAIPlayers` as the engine's ai slot.
- Review 4 (nit, `reset_ai_players`): kept. The spec (section 2) says the engine keeps its native default of the slot and nothing calls it; the native reset and the call of `LoadProfiles` are that default. Not reachable in a match.

- Verdicts, in order: req1 `failed` (unknown reason, every recording; the module was 46630 bytes and passed the local replay); req2 `equal` (the previous commit's module, 42937 bytes, as a control); req3 `failed` (the same module without `f64::from_bits`, which was not the cause); req4 `equal` (all 6 recordings, all 58 scenarios, digest and view, see below).
- Cause of req1 and req3: the new decimal reader left its work areas (`DIG`, `BIG_A`, `BIG_B`) dirty in the statics, and ABI 12 hashes the statics after each tick and makes a change fatal. The areas are now zeroed before `read_double` returns. The local replay cannot show this (it does not hash the statics and no recording runs a `weight` line).
- `build.sh`: exit status 0 on the last commit; last line `wrapped /tmp/tmp.*/raw.wasm: 43026 -> 42883 bytes`.

## Typed access through `btm-abi`
The module's raw addresses and its copies of the memory helpers are gone: it reads and writes the shared memory through the records of
`../abi` (`btm-abi`), so a build of `ai/` needs `abi/` beside it. No behaviour changed inside the contract, and no spec. Outside it:
- A player argument outside 0 to 9 does nothing in `CreatePlayerAI`, `DestroyPlayerAI`, `UpdatePlayerAI`, `RebuildFeatureCells` and
  `UpdateSquads`, where the module used the bytes past the arrays before.
- A unit whose player index is above 10 is no one's ally, where the bytes past `Player.allied` said so before.
- A mod region without the section of the played players gives no AI, where the search went on past the directory if it had no entries.
- A Rust panic traps, where it was an endless loop.

Files of `src/`:
- `lib.rs` has the slots, `event.rs` the events of `Apply`, and `setup.rs` what is made and freed around a match.
- `tables.rs` has the tables by unit type and `UpdatePlayerAI`, `build.rs` the build choice, and `place.rs` with `heap.rs` the build position.
- `squad.rs` has the squads, `assign.rs` the assignment pass, `aim.rs` the cursor pass, and `timer/` a file for each class of timer that does
  something.
- `block.rs` has the data words and the flag bits, `vector.rs` the block's vectors, `work.rs` the work area (`BUF` above), `import.rs` the
  imports, `effect.rs` what is published, and `hooks.rs` the hooks, for which `nohooks.rs` stands in without `mods`.

Not judged by the gate yet, and `tools/unit.js` and `tools/replay.js`, which need the kit, were not run. It was compared with the module before
the change, plain and `mods`, on 400,000 random slot calls each: the results, the imports with what they were given, and the block at every
`Emit` and at the end of the call are the same. The work area is all zero after each call, as before.

### Merge of origin/main into impl/ai (typed access, `btm-abi`)
- Merged with a merge commit. Conflicts: `ai/src/lib.rs` (main split it into modules; this branch's code was redone on the new files) and `ai/IMPLEMENTATION-NOTES.md` (both sides kept).
- The profile code now lives in `ai/src/profile.rs` in typed records: `UnitDef::ai_weight` (offset 190, added to `abi` with a layout test line), `UnitTypeSet`, `sim().ai_commands_enabled()`, `Static` for the decimal reader's work areas (zeroed before `read_double` returns, ABI 12). `event.rs` has `scale_all`/`limit_all`, shared by `Apply` and the `weight`/`limit` lines. `import.rs` has the `files` and `units` imports and the empty `names()` table keeper. `lib.rs` exports the three slots.
- Core: the slots stay unregistered; the core builds (`build_modules.sh`, then `cargo build --release --target x86_64-unknown-linux-musl`); `python3 -I tools/manifest.py check` exits 0.
- Checks: `ai/build.sh` exit 0, last line `wrapped /tmp/tmp.oNiGmg/raw.wasm: 41310 -> 41464 bytes` (module 45949 bytes). `tools/replay.js`: 0 mismatches on all 6 recordings. `cargo test` of the crate cannot build natively (no_std wasm crate). `tools/unit.js` (stubs for the new imports added) traps in `CreateSquadManager` on origin/main's own module too: its harness predates main's typed change; not changed here.
- Verdict: req1 `equal` on all 6 recordings and all 58 scenarios (digest and view equal), module 45949 bytes, kit interfaces-v268.

## Merge of origin/main (typed block access)
- `git merge origin/main` reported "Already up to date": main (348df80c) was already merged into `impl/ai` by 5000b58b (`Merge: Bring main into impl/ai`), with the ai module on btm-abi typed records (731f9f8d). No new conflicts to resolve; the core still leaves the three exported slots unregistered.
- `build.sh`: exit 0, last line `wrapped /tmp/tmp.*/raw.wasm: 41310 -> 41464 bytes`. `python3 -I tools/manifest.py check`: exit 0.
- Unit tests: the crate has no `#[test]`s, and `cargo test --offline` fails to build on the host (`#![no_std]` panic handler duplicates std's `panic_impl`; `core::arch::wasm32` missing). This is pre-existing; no test ran.
- New verdict: req1 `equal` on all 6 ai recordings and all scenarios (kit interfaces-v268, module 45949 bytes).

### Session on the sixth review (review.md, 2 risk, 6 nit)
- 1 (risk, unchecked `nth`): fixed. `weight_scripts` stops at `min(unitDefCount, Vector::count())`, so a short or null table reads nothing.
- 2 (risk, hand-written number reader): left. A token of ~770 digits is outside the contract (spec "Profile lines" step 2, about 126 bytes). The statics are zeroed on every path; replacing the reader would change code the scenario traces already judge `equal`.
- 3 (nit, `ENGINE_SLOTS`): fixed; it lists only `DumpPlayerAI`, `ResetAIPlayers`, `WriteState`.
- 4 (nit, `names()` comment): fixed; it says only the table import needs the entry.
- 5 (nit, stale docs): fixed (`scale_all`/`limit_all`; the old SPEC-QUESTIONS line is marked superseded).
- 6 (nit, `build.sh`): fixed; the survival check now also names `files.LengthByName`, `files.ReadAt` and `units.UnitTypeSetAddTypeOrCategory`.
- 7 (nit, no test of `profile.rs`): left. No recording reaches it (spec "Not in any recording"); the scenario traces judge it.
- 8 (nit, core parser duplicate): left. The core's console `weight`/`limit` parser is the engine's own path; the differences are for lines over ~126 bytes, outside the contract.
- `ai/build.sh`: exit status 0; last line `wrapped /tmp/tmp.kGKkhi/raw.wasm: 41384 -> 41538 bytes`. `python3 -I tools/manifest.py check` exits 0. Module 46023 bytes.
- Verdict on req1: `equal` (6 recordings, all scenarios, budgets judged).

## ai: name section dropped
`ai/build.sh` now runs `wasm-tools strip --delete "^name$" module.wasm -o module.wasm` after the fuel pass, before the manifest embed. The producers and target_features sections stay. Build exit 0, last line `wrapped /tmp/tmp.*/raw.wasm: 41384 -> 41538 bytes`. A clean build in /work/ai and one in a copy of the tree at /tmp/cp (tools, abi, ai, core) give byte-identical modules, sha256 4fa493ce...be546 (43801 bytes), so no path remap was needed. Verdict req1 `equal` on all 6 recordings and all scenarios.
