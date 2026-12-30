# Implementation notes

units: see units/IMPLEMENTATION-NOTES.md.

# mission implementation notes

The mission module is updated to `specs/mission.md` (kit `interfaces-v270` when written, judged at `interfaces-v271` since the last section; later sections give the rounds up to the fourth review): the seven setup slots are exports now, with the manifest entry's new imports and publishes.
Details are in `mission/IMPLEMENTATION-NOTES.md` and `mission/NONCONFORMANT.md`.

## What was built
- **Module** (`mission/`): the TDF reader and the load in `no_std` Rust over raw block access, the 12 queries kept, `build.sh` with the NaN and fuel passes and the name section dropped.
- **Core** (`core/`): the natives of the seven slots, the native mission loader, the schema choice, the map list and the meteor publish are removed. `load_match_mission`, the scenario setup and
  `AdvanceMission` call the module's exports; `Emit` of kinds 64, 65 and 66 by the mission module is published from the engine outbox (ABI 18.3); `core/manifest.json` leaves the seven slots out of
  mission's `engine` list and declares `signatures.players` for the three conditions slots the module imports (players' entry still keeps them in `engine`); the combined manifest is regenerated.
  The tests of the native loader run against the module.

## Verdicts, in order
1. req1: `equal` (both recordings of `mission`, recordings route, budgets not judged).

## Checks before the hand-over
- `sh mission/build.sh`: exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21182 -> 20006 bytes`.
- `python3 -I tools/manifest.py check`: exit 0.
- `cargo clippy --target x86_64-unknown-linux-musl --locked --all-targets -- -D warnings` in `core/`: clean (the host's default target fails on this machine's proc-macro build, so the musl target is used).
- `cargo test --target x86_64-unknown-linux-musl --locked` in `core/`: 148 passed, 1 failed: `the_multiplayer_presentation_fits`, because `core/modules/presentation_mp.wasm` is an empty placeholder in this checkout (the presentation variants were not built here); it does not involve mission.

## Where the spec or kit was unclear
- No recording holds a setup slot (K1): the slots are checked only by the core's tests above, which come from the old native loader's expectations.
- The ABI 18.9 row of `players` lists the conditions slots as the module's exports, while the repository's players module (judged at an older pin) keeps them in `engine`: the core answers them natively and the mission module's imports of them need `signatures.players` in the core manifest.
- K4, K5, K9 and the `mapList` write (formerly K10, now kit text) as in `mission/NONCONFORMANT.md`. The spec now has K1 to K9; its old K10 to K13 are kit text.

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

## Typed access through `btm-abi`
`wind_meteors/` reads and writes the shared memory through the records of `abi/` (`btm-abi`) in place of raw addresses, so a build of it needs
`abi/` beside it. No behaviour changed inside the contract, and no spec. Outside it: a `g_meteorWeapon` that refers to no entry of
`Game.weapons` is published as weapon -1, where the module published a number out of the table before.
- `src/lib.rs` has the slots, `block.rs` the data words, `import.rs` the imports and what they take, `wind.rs` `UpdateWind`, `meteors.rs` the
  showers and the saved game, `params.rs` the shower parameters and their defaults, and `angle.rs` the table sine.
- `EmptyShutdownPreCleanup` is empty now, and a `#[used]` function pointer keeps the table import and the element segment. `fuel.py` meters
  a function without a body, which it could not before. `d2i` is `low_int`, and the helpers have no `#[inline(always)]`: the fuel is the same.
- Not judged by the gate yet. It was compared with the module before the change on 700,000 random slot calls: the results, the imports with
  what they were given, the block at `Emit` and `FatalError` and at the end of the call, and the fuel are the same. The commands of
  `.github/workflows/module.yml` build it too, and that module was compared on 100,000.

# btm-files: the files gate loader (second session)

## What was built
- **The merge.** `main` is merged into `impl/files-port` with a merge commit (`.gitignore` kept every line of both sides). The earlier commits are untouched.
- **The namespace of the game** (`files/src/vfs/game.rs`, not ported; written from `specs/files.md` and `docs/files-gate.md`): `GameFiles` holds the game directory, the mounted archives in search order and the open files, and has the calls of the gate's table. It reads each archive with the ported `Archive`, which now also keeps the stored directories (`TreeDir`, in stored order, names as stored) because the game splits an archive path at `\` only, takes the last stored entry of a name and lists in stored order; the overlay `Fs` (`/`-separated, sorted, last mount wins) stays as it was and the gate does not use it. `vfs/wildcard.rs` is `MatchWildcard`, with the 100-position limit and the `*`-meets-`*` rule (Q6).
- **The loader** (`files/src/loader.rs`, `loader/json.rs`, `loader/readings.rs`, and the binary `files/src/bin/loader.rs`): `btm-files-loader files --game DIR CALLS OUT`, built with `cargo build --locked --release -p btm-files --bin btm-files-loader` (the binary needs the default feature `vfs`). It answers every call of the gate's table, writes the `fatal<TAB>null` line and stops at a chunk that cannot be unpacked, at a TDF file that cannot be parsed, and (my choice, no vector) at a COB, GAF or 3DO file the readers refuse. A name or a value is written with bytes outside 0x20 to 0x7e as `\u00XX`; integers are integers and `null` is `null`.
- **Changes to the crate where a vector or the gate's page differs from the port:**
  - GAF: a frame whose `compressed` byte is not 0 or 1 was refused (`BadCompression`); the game tests it against 0, the fixture's `Cuts` entry has 2. The check and the error variant are gone.
  - 3DO: `ThreeDo::parse_game` reads a model as the game does (a negative count is none, no version check, a name offset of 0 is no name); `parse` and `parse_with_limits` keep their strict reading and their tests. `ThreeDoObject::game_order` gives the selection and the primitives in the order of the gate's page (Q5).
  - COB: `cob::read_file` (`cob/file.rs`) is the gate's reading (signed counts, a negative one an empty list, the pair table, a version of any value); `Program::load` is unchanged.
  - Archives: a chunk that runs past the end of the archive is now `Error::OutsideArchive` (it is still a malformed archive for `is_malformed_archive`), which is what tells `-1` / `null` (the `truncated` vector) from a fatal error.
  - The `digest` helpers that only the namespace uses sit behind the feature `vfs`.
- **3b.** The archive-rejection note starts `btm-files: archive rejected: ...` (it said another project's name).
- **3a.** `fixed_from_authored` is `ftol_low32(value * 65536.0)`; `ftol_low32` has no PROVISIONAL mark and cites the rule (truncate toward zero to 64 bits and keep the low 32 bits; 0 for a NaN, an infinity and a magnitude of 2^63 or more). Its test holds the 134 edge records of `runtime/vectors/ftol.bin` (bits and result) as a table, so CI needs nothing of `/data`. I also ran all 6800 records of `ftol.bin` against the rule (they agree), and `atoi.bin` against `parse_tdf_integer` (6703 records, 0 differ). `parse_tdf_float` stays PROVISIONAL, and its comment says what the check showed: `double_text.bin` has 3203 records, 11 differ (a mantissa of 16 or more digits, and the denormal range, one unit in the last place).

## Results of my own run of every vector
`python3` runner (a throwaway script outside the repository): builds the fixtures with `tools/filesfixtures.py build` (`check` says every file matches), writes each vector's calls as the tab-separated file, runs `btm-files-loader files --game DIR CALLS OUT`, parses each line, and compares the call name and the value with the stored `[call, value]`, with the types (an integer is not a float or a boolean, `null` is not 0) and strings as the parsed characters.

| Group | Vectors equal | Differ |
| --- | ---: | ---: |
| mounting | 7 | 0 |
| lookup | 6 | 0 |
| listing | 8 | 0 |
| reading | 13 | 0 |
| malformed | 6 | 0 |
| formats | 3 | 0 |
| cob | 3 | 0 |
| gaf | 3 | 0 |
| 3do | 3 | 0 |

## The checks, and what this VM could not do
The VM has Rust 1.87.0, no `rustup`, **no `rustfmt` and no `clippy`**, and no way to fetch them (only crates.io is reachable). So:
- `cargo fmt --all --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` **were not run**. I wrote the new code to the usual `rustfmt` shape by hand (lines of at most 100 columns, no indexing in non-test code, no unwrap, expect or panic outside tests); the host must run both with 1.99.1.
- **The crate needs Rust 1.88**: `files/src/cob.rs` (`slice::as_chunks`) and `files/src/three_do.rs` (twice) use it, and 1.87 rejects it (`E0658`), so `cargo test` and the wasm32 check fail on this VM's toolchain at those three lines, in the committed tree too. I did not work around it in the sources (see `SPEC-QUESTIONS.md`, L-Q1). I ran everything else on a scratch copy outside the repository in which only those three calls were replaced by `chunks_exact` (a script copies `/work`, patches the copy and builds it): there `cargo test --locked --workspace` passes (181 tests, 0 failed, the earlier tests included), `cargo build --locked --workspace --all-targets` has no warning, and the vectors above were run on that build. `Cargo.lock` is unchanged (`--locked` passes; the only new dependency flag is `optional = true` on `miniz_oxide`).

## 3c. The parsers build for wasm32
The parsers (`tdf`, `cob`, `gaf`, `three_do`) need only `sha2`; the namespace and the loader are behind the feature `vfs` (default on), so no split of the crate was needed. The command:

```sh
cargo check --locked --target wasm32-unknown-unknown -p btm-files --no-default-features
```

(`rustup target add wasm32-unknown-unknown` first.) It passes on the scratch copy of this session without a warning; on the committed tree with 1.87 it stops at the three `as_chunks` calls above, and should pass with 1.99.1. With the default features the crate also checks for wasm32 (the namespace compiles; its file calls fail at run time), but the line above is the one that states what a module links. I did not touch `.github/`; the host adds the step.

## 3d. The GAF decode limits
`Gaf::parse` and `GafMetadata::parse` use `GafLimits::default()`:

| Limit | Default | What it counts |
| --- | ---: | --- |
| `max_frame_refs` | 1 048 576 (1 << 20) | the frame and subframe references of the whole file |
| `max_decoded_pixels` | 134 217 728 (128 << 20) | width x height summed over the distinct frames |
| `max_composite_depth` | 64 | the depth of subframes inside subframes |
| `max_expanded_frames` | 65 536 (1 << 16) | the frames reached below each root frame, a shared subframe counted every time |
| `max_expanded_pixels` | 134 217 728 (128 << 20) | the same for pixels |
| `max_rle_commands` | 134 217 728 (128 << 20) | the commands decoded across the distinct compressed frames, zero-length skips and re-read short rows included |

Two ceilings are fixed and not in `GafLimits`: one frame of more than 16 777 216 pixels (`MAX_GAF_FRAME_PIXELS`, 16 << 20) is refused, and `max_composite_depth` cannot be set above 1024. There is no cap relative to the size of the input and none was added. A file that exceeds a limit gets no partial reading: `Gaf::parse` returns `Err(GafError::...)` (`AggregateFrameRefsExceed`, `AggregateDecodedPixelsExceed`, `AggregateExpandedFramesExceed`, `AggregateExpandedPixelsExceed`, `AggregateRleCommandsExceed`, `CompositeDepthExceeded`, `ExpandedFramesExceed`, `ExpandedPixelsExceed` or `FrameTooLarge`, inside `InEntry`, `InEntryFrame` or `InFrame`), and the loader answers the `gaf` call with the `fatal` line. A caller that wants other bounds uses `Gaf::parse_with_limits`. None of the fixtures comes near a limit; the host checks a retail install.

## Where the spec or the kit was unclear
- The gate's page does not say what a COB, GAF or 3DO file that the reader refuses gives (no vector calls one): the loader writes `fatal`. It also leaves open `readat` past the end of a file (the loader gives the zero buffer, with the bytes there are), `seek` below -1 or past the end of an archived file (the position is kept as asked; -1 for a loose file below -1), and a `read` with a negative size (0 bytes).
- `docs/files-gate.md` says a disk listing has `.` and `..` "where the pattern matches them"; the loader gives them for every directory that exists, including the game directory (the `listing` `root` vector shows it).
- The spec's `MatchWildcard` rule says which positions the matcher drops at its limit is not judged; mine (a list of positions, closure of a `*` added with it, no deduplication, the first 100 kept) gives the two judged calls 0, and is a guess for any other.
- An archive whose directory the port refuses (a cycle, a name with `..`, a size past the limits) is skipped by the mount as one that cannot be opened; the gate names only the header and footer.
- `interfaces/files.h` words `ResolveShadowedFiles` the other way round from the vectors (as the spec already says); the vectors were followed.
- The kit's `vectors.json` entries for `float_text` and `double_text` give a rule ("Text to a number") that is not what `parse_tdf_float` computes; it is the reason for the PROVISIONAL mark and no vector of the gate needs more.

## Round 2: the host's fmt and clippy findings (Rust 1.99.1)
Applied by hand from `findings-fmt.txt` (18 hunks, 8 files) and `findings-clippy.txt`; no behaviour changed.
- **fmt**: `cob/file.rs` (the `start` binding split over two lines), `lib.rs` (`loader` module before `tdf`), `loader.rs` (the `vfs` import on one line, `open` and `find` calls on one line), `tdf.rs` (the 134 `ftol` test cases indented by four more spaces), `three_do/order.rs` (`vertices` chain broken over lines), `vfs/game.rs` (`pattern` if-else on lines), `vfs/game_test.rs` (six long `assert_eq!`/`assert!`/`write_file` calls broken over lines), `vfs.rs` (the `mod game_test` and the `pub use` lines moved to the sorted places).
- **clippy `collapsible_match`** (`vfs/wildcard.rs`): the inner `if` is now a guard, `Some(&q) if q.eq_ignore_ascii_case(&c) => ...`, as clippy suggests. A guard that fails would leave the match non-exhaustive, so I added `Some(_) => {}`, which does what the old fall-out of the `if` did (nothing).
- **fmt, last hunk** (`vfs/wildcard.rs`): the `Some(&q) if q.eq_ignore_ascii_case(&c) => { ... }` arm is now laid out as rustfmt 1.99.1 wants (guard on the pattern line, body indented one level less), applied by hand.
  Layout only; no behaviour changed. The 1.87 `cargo test` result below was re-run after it.
- **Own run**: as in round 1 (L-Q1), 1.87.0 rejects `as_chunks` (committed tree, before and after this round). On a scratch copy outside the repository with only those three calls replaced by `chunks_exact`: `cargo test --locked --workspace` 181 passed, 0 failed; `cargo check --locked --target wasm32-unknown-unknown -p btm-files --no-default-features` passes. I could not run 1.99.1's rustfmt or clippy.
- **Vectors**: fixtures rebuilt (`check`: every file matches), loader built from the scratch copy, all nine groups equal (mounting 7, lookup 6, listing 8, reading 13, malformed 6, formats 3, cob 3, gaf 3, 3do 3; 0 differ).

## scripts 4.0 and units
See `scripts/IMPLEMENTATION-NOTES.md` (scripts) and `units/IMPLEMENTATION-NOTES.md` (the units change, not gated).

## features, twelfth session
See `features/IMPLEMENTATION-NOTES.md`: fuel of the file index fixed (build.sh exit 0, `metered target/raw.wasm: 29274 -> 30899 bytes`); `mission-build-unit` stops at call 153 on question F-Q2 (`features/SPEC-QUESTIONS.md`).

## features, thirteenth session
req1 `equal` on all six features recordings (see `features/IMPLEMENTATION-NOTES.md`).

## features, fourteenth session
Code review applied (see `features/IMPLEMENTATION-NOTES.md`); req1 `equal` on all six recordings; `features/build.sh` exit 0, last line `metered target/raw.wasm: 30714 -> 32457 bytes`.

## features, fifteenth session
Second code review applied (see `features/IMPLEMENTATION-NOTES.md`); `features/build.sh` exit 0, last line `metered target/raw.wasm: 30718 -> 32461 bytes`.

## pathfinding: SetSearchScale
The module exports `SetSearchScale` as its ninth export (see `pathfinding/IMPLEMENTATION-NOTES.md`). Local replay is equal on all five recordings; req1 to req3 returned `host-runtime` (a host fault), so there is no gate verdict yet.
Update: req4 and req5 were `host-runtime` too; req6 returned `equal` on all five recordings (pathfinding build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`). Handed over.
Update: req7 (same module, kit interfaces-v268) returned `equal` on all five recordings; build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`. Handed over.
Update (round 2): review applied — core no longer registers SetSearchScale, SET_SEARCH handler calls the module's export when hasScale is nonzero; `tools/manifest.py check` exit 0; core cargo tests could not run offline (no blake3 crate). req8 `equal` on all five recordings. build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`. Handed over.
Update (round 3, second review): the module is unchanged (19553 bytes). build.sh exit 0, last line `wrapped target/pf-raw.wasm: 17934 -> 17934 bytes`.
- Core: it did NOT compile in my tree (`cargo check --offline` fails: a crate is missing offline). The change is read, not compiled.
- Finding 5 (nit): fixed. The `routes::field` fallbacks in `core/src/play/machine.rs` now match the table (steps 4, hasScale 8, scale 12).
- Finding 4 (nit): kept. The spec lists the three imports and the table entry and says they are never called.
- Finding 1: kept. Spec section 7 Edges: a `UnitsPerPlayer` of 0 is outside the contract, and the division traps (ABI 13).
- Findings 2 and 3: kept, no clamp. Spec "Init" gives the recordings' case (game grid equals `map`). A `PathMapInfo` with negative, huge or mismatched sizes is outside the contract. A clamp would invent a behaviour the spec doesn't state.
req9: equal on all five recordings.

## units: five setup slots, spec merge
Verdicts: req1 `equal` on all nine units recordings after merging `spec-units-slots`. `units/build.sh` exit 0; `python3 -I tools/manifest.py check` exit 0. The core change is read, not compiled (no offline crates).

## units, review round 3
req1 `equal` on all nine units recordings; see `units/IMPLEMENTATION-NOTES.md`.

# map: update for the exported bucket slots

Details are in `map/IMPLEMENTATION-NOTES.md`. `AllocateBuckets` and `FreeBuckets` are exports of the map module; the core's
native `AllocateBuckets` is removed (`python3 -I tools/manifest.py check` exits 0).

- Verdicts, in order: req1 `equal` on all 14 recordings of `tests/replay/map/` (kit interfaces-v268, scope `recordings`).
- `map/build.sh`: exit status 0 on the last commit; last line `wrapped target/map-raw.wasm: 22018 -> 22018 bytes`.
- `core/` was only type-checked: its build stops at the missing prebuilt `core/modules/*.wasm` (not built in this
  environment), with no other error.
- Unclear in the spec/kit: no recording calls `AllocateBuckets` or `FreeBuckets`, so their imports and bytes are unconfirmed
  beyond the movement recordings' bucket bytes (see `map/NONCONFORMANT.md`). The task names a branch `spec-map`; the repository
  has `spec-map-buckets`, from which `impl/map` was cut.

## map: fourth session (review of the bucket export)

- Verdict: req1 `equal` on all 14 recordings (budgets, scenarios, view not judged). Kit interfaces-v268.
- `map/build.sh` exit 0, last line `wrapped target/map-raw.wasm: 22048 -> 22048 bytes` (module 25165 bytes). `python3 -I tools/manifest.py check` exit 0.
- Review answers are in `map/IMPLEMENTATION-NOTES.md`. Unclear: no recording calls `AllocateBuckets` or `FreeBuckets`; the bucket bytes follow the spec text.

## map: fifth session (second review)
req1 `equal` on all 14 recordings. `map/build.sh` exit 0, last line `wrapped target/map-raw.wasm: 22060 -> 22060 bytes`; manifest check exit 0. Answers in `map/IMPLEMENTATION-NOTES.md`.

## units: main merged into impl/units
Main's typed access (`btm-abi`, `units/src/load/*`) now carries the five setup slots; the core registers none of them (and no longer `AllocateBuckets`, now the map module's). req1 (new): `equal` on all nine units recordings. `units/build.sh` exit 0; `python3 -I tools/manifest.py check` exit 0. Details in `units/IMPLEMENTATION-NOTES.md`.

## Reproducible build (name section dropped)

build.sh now runs `"$WASM_TOOLS" strip --delete name module.wasm -o module.wasm` after the fuel pass and before the manifest embed. Only `name` is removed; `producers` and `target_features` remain.
Build exit status 0; last line of output: `wrapped target/units-raw.wasm: 83637 -> 82468 bytes`.
Two builds, one in /work/units and one in a copy of the tree at /tmp/cp2/units, are byte for byte equal (sha256 6ea8864ee41a304330817d645804701e847c8c2336ffa73cbfb2b3710b61a082). No `--remap-path-prefix` was needed.
Verdict on this submission (req1, sha256 6ea8864e…): `equal` on all 9 recordings. `python3 -I tools/manifest.py check` exits 0.

## Merge of origin/main (spec K16 / K10 wording)
Merged origin/main (spec text only: K16 decided, no behaviour change). units/build.sh exit 0, last line `wrapped target/units-raw.wasm: 83637 -> 82468 bytes`. `python3 -I tools/manifest.py check` exit 0. New verdict req1: `equal` (all 9 recordings equal; scenarios/budgets not judged by this scope).

## Core CI fix (clippy and test-core on the merge with main)
- clippy `default-constructed-unit-structs`: `Cats::default()` is now `Cats` at the five places in `core/src/play/eslots_ai.rs`.
- `plan_weight_limit_lines`: the test's two `.FBI` files had no `UnitName`, so the units module's `ReloadUnitType` (which reads the name from the file) emptied the type's name and the lookup found no type (`fix` 0, not 1). The files now carry `UnitName=ARMCOM;` and `UnitName=CORLLT;`. A test fix only; the module is unchanged.
- `malformed_test::the_same_events_well_formed_are_taken`: `give` now opens the reload load bracket (`LoadBegin`/`LoadEnd` with `LOAD_RELOAD`) around UNITS_RELOAD_TYPE, as the console's reload does.
- Checks: `cargo test` in core (target x86_64-unknown-linux-musl, the CI's two skips) all pass; `cargo clippy --all-targets -D warnings` clean with default features and with `--no-default-features` (the `mods` variants could not be built offline). `units/build.sh` exit 0, last line `wrapped target/units-raw.wasm: 83637 -> 82468 bytes`; `python3 -I tools/manifest.py check` exit 0.
- New verdict (req1, module sha256 6ea8864e…, unchanged): `equal` on all 9 recordings.
# players: the setup slots become the module's (branch `impl/players`)

Details are in `players/IMPLEMENTATION-NOTES.md` ("The seven setup slots") and `players/NONCONFORMANT.md`.

- **Module:** 19 exports, 44 imports as the kit's entry for players lists them; 37720 bytes; two builds in two directories are byte for byte
  equal. `players/build.sh`: exit 0, last line `wrapped target/wasm32-unknown-unknown/release/players.wasm: 38045 -> 36440 bytes`.
- **Verdicts, in order:** req1 `equal` (12 recordings), req2 `equal` (same bytes).
- **Core:** the seven slots are not registered by the core any more; `python3 -I tools/manifest.py check` passes; `cargo clippy --all-targets
  -- -D warnings` of the core (musl target) and `tools/lint.sh players abi` are clean. Core unit tests (`cargo test --target
  x86_64-unknown-linux-musl --no-fail-fast`, with CI's two skips): all pass but `the_multiplayer_presentation_fits`, `net_chat` and `net_music`,
  which fail here only because my local `presentation_mp.wasm` was built without the manifest merge of `core/build_modules.sh` (they report
  `netlobby.Act` as undeclared); they do not touch players. Scenarios against the stored traces could not be run (no game data here), so the
  core's play mode is judged by unit tests only.
- **Unclear:** K11 (the options table is not in the layout), K14 (no recording of any setup slot), and the handle of the mission file (ABI 18.3
  names the TDF services for `RegisterConditions` but the core parses the mission file itself).

## players: review round (setup slots)
- Review findings 1 to 7 fixed in `278af6f9`: `register_conditions` takes the scratch before it sets `reg_section`; `TdfRecord_GetFieldString` refuses a size of 0 or less; `RegisterConditions` checks the list count before it allocates; `new_conditions` fails on 0; `setup_player` returns its `Result` (and sign-extends `type` to a byte), propagated through `setup_players_from_options`; the options entry size and field offsets use `eslots_players::opt`. Finding 4: the code is kept (a missing comma is skipped) and `NONCONFORMANT.md` now says so.
- Verdict: req1 `equal` on all 12 recordings (module 37742 bytes, kit interfaces-v268; budgets, scenarios, digest and view not judged: blocked entry).
- `players/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/players.wasm: 38067 -> 36462 bytes`. Two builds in `/tmp/b1/work` and `/tmp/b2/work` are byte for byte equal (sha256 0e41cc83...).
- `python3 -I tools/manifest.py check` exit 0; core `cargo clippy --locked --all-targets -- -D warnings` clean (built with `RUSTFLAGS=-C target-feature=-crt-static`, this host being musl). Core unit tests: 153 pass, 3 fail: `campaign_mission_load_and_queries` and `size_tier_checksum_and_translation` (known, fail on main) and `the_multiplayer_presentation_fits` (presentation binary imports `netlobby.Act`; not touched by this change). `cargo fmt --check` differs in `core/build.rs`, a file this change does not touch.

## ai: profile slots exported (spec-ai-slots)
`LoadProfiles`, `ParseDownloadableAiWeightScripts` and `ReparseAiWeightScriptsIfLimitNotSticky` are exports of the ai module; the core no longer registers them (`python3 -I tools/manifest.py check` exits 0). Details in `ai/IMPLEMENTATION-NOTES.md`.
- Verdicts: req1 `equal` on all 6 ai recordings and all 58 scenarios (kit interfaces-v268).
- `ai/build.sh` exit 0, last line `wrapped /tmp/tmp.*/raw.wasm: 39206 -> 38916 bytes`.
- Unclear: no recording holds a call or import of the three slots; the task names `spec-ai`, the repository has `spec-ai-slots`.
- Review round: the weight scale reader is now exact (bignum), and zeroes its work areas before returning (ABI 12 statics hash; req1 and req3 failed without it). Verdicts: req1 `failed`, req2 `equal` (control), req3 `failed`, req4 `equal` on all 6 recordings and 58 scenarios (47272 bytes). `ai/build.sh` exit 0, last line `wrapped /tmp/tmp.*/raw.wasm: 43026 -> 42883 bytes`; manifest check exit 0.

## ai: merge of origin/main
Main was already an ancestor of `impl/ai`; nothing new to merge. `ai/build.sh` exit 0 (last line `wrapped /tmp/tmp.*/raw.wasm: 41310 -> 41464 bytes`), manifest check exit 0, new verdict req1 `equal` on all recordings and scenarios. `cargo test` cannot build the no_std crate on the host (pre-existing, no tests exist). See `ai/IMPLEMENTATION-NOTES.md`.

## ai: name section dropped
`ai/build.sh` now runs `wasm-tools strip --delete "^name$" module.wasm -o module.wasm` after the fuel pass, before the manifest embed. The producers and target_features sections stay. Build exit 0, last line `wrapped /tmp/tmp.*/raw.wasm: 41384 -> 41538 bytes`. A clean build in /work/ai and one in a copy of the tree at /tmp/cp (tools, abi, ai, core) give byte-identical modules, sha256 4fa493ce...be546 (43801 bytes), so no path remap was needed. Verdict req1 `equal` on all 6 recordings and all scenarios.

## units: merge of origin/main (ai slots, players spec, release 0.6.1), kit interfaces-v269
- Merge commit `Merge: Bring main into impl/units`. Conflicts: `IMPLEMENTATION-NOTES.md` (both sides' notes kept) and `core/src/play/eslots_ai.rs`. In the latter main removed the ai profile slots (now the ai module's); this branch's side removed the engine slot `UnitTypeSetAddTypeOrCategory` (now the units module's export, so `tools/manifest.py check` would fail on it). Result: no engine slot for it, `unit_type_set_for_word` calls the module's export, the unit test of the removed slot is gone, `core/manifest.json` has no `units` signature, `core/src/play/manifest.json` regenerated with `combine`. The CI fixes (`Cats` unit struct, `UnitName=` in the `plan_weight_limit_lines` fixtures, load bracket in `malformed_test`) are kept.
- Module unchanged: sha256 6ea8864e… (85463 bytes). `units/build.sh` exit 0, last line `wrapped target/units-raw.wasm: 83636 -> 82467 bytes`; it drops only the `name` section. `python3 -I tools/manifest.py check` exit 0.
- Core: `cargo clippy --locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings` clean. `cargo test --locked` (after `build_modules.sh`, with the CI's two skips) all pass with default features; the `--no-default-features` run was not repeated. No test failed, so none to compare with main.
- Verdicts (kit /data is interfaces-v269): req1 and req2 `equal` on all 9 recordings. The verdict files report `"kit": interfaces-v268`, not v269, so the gate had not moved to v269 when they ran. The spec is still the v268 text; not edited.

## units: gate at kit interfaces-v269
Module unchanged (sha256 6ea8864e…, 85463 bytes); `units/build.sh` exit 0, last line `wrapped target/units-raw.wasm: 83636 -> 82467 bytes`. Verdict (req1): `equal` on all 9 recordings, `kit` field `interfaces-v269` (reference_traces `reference-traces-v128`). Budgets, digest, scenarios and view not judged by this scope.
## players: merge of origin/main (release 0.6.1)
Merge commit `Merge: Bring main into impl/players`; the only conflict was this file, resolved by keeping both sides' notes. Nothing else changed.
- `players/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/players.wasm: 38067 -> 36462 bytes` (module 37742 bytes, same sha256 0e41cc83... as before the merge).
- `python3 -I tools/manifest.py check` exit 0. Core `cargo clippy --locked --all-targets -- -D warnings` exit 0 (`RUSTFLAGS=-C target-feature=-crt-static`, musl host).
- Core unit tests: 153 pass, 2 fail: `campaign_mission_load_and_queries` and `size_tier_checksum_and_translation`. The same two failed on main before this merge (noted in the earlier players round); I did not rerun a clean checkout of main now. The first run failed many tests ("nothing provides ai.LoadProfiles") only because my local `core/modules/*.wasm` were stale; `core/build_modules.sh` fixed that.
- Verdicts, in order: req1 `refused` (my mistake: `build_modules.sh` had left the mods build, with `hooks.Raise` and the extra data words, in `players/module.wasm`; I submitted that file), req2 `equal` on all 12 recordings after `build.sh` rebuilt the plain module (budgets, scenarios, digest, view not judged: blocked entry).
- Unclear: nothing new. Note that `core/build_modules.sh` overwrites `players/module.wasm` with the mods build.

## mission: merge of spec-mission and origin/main, review round, test-mode campaign load
- **Merges.** `spec-mission` (one commit, `specs/mission.md` only): the schema list has no upper limit. `origin/main` (players and units v269): the one conflict was `core/src/play/eslots_mission.rs` (main moved the conditions slots to the `players` module in the same file where this branch had removed the mission's native slots); resolved by keeping main's calls of the players module and this branch's removal of the mission natives. Main's tests of the conditions natives became `conditions_calls_reach_the_players_module`. The core's `manifest.json` lost the `players` signatures this branch had added (they are the module's now; `manifest.py check` said "a slot of both"). Both sides' notes are kept.
- **Review findings.** 1 (schema cap): fixed; the schemas are found by a rescan of the header for each n until the first missing one, with no limit; only `Schema <n>` in decimal with no leading zero counts. 2 (options kind): fixed by the spec change; `options_table` is always `base + value`. 3 (`put_key`): fixed, an absent key writes only the default and its NUL; NONCONFORMANT.md says what a present key does. 4 (nit): the `use` moved to the top, `rec::follow` is now `follow_field`, `lib::start_positions` is now `rule_positions`. The note that `rec.rs` repeats offsets `btm_abi` types: not changed; `rec.rs` addresses the record by raw offsets so that the module can walk a record it holds by address in the load window, and the offsets were checked against `layout.json` by the reviewer; moving them to typed access is a refactor with no behaviour to gain here.
- **`play/mission-core-tanks` (`testmode: no mission named "1: The Commander Reactivated..."`).** Cause: the core's native `load_campaign` mounted the rest of the game's data archives (the files service mounts ten `.hpi` files at a time) before reading `camps/Core Campaign.TDF`; the module's `LoadCampaign` cannot, so the campaign file of the later archives was not found and `LoadMissionByName` found no mission. It is not the campaign file in `list` (K4): the module reads the campaign file itself, and the test mode does not need the list. Fix, in the core: `invoke_slot` mounts the archives before every call of `mission.LoadCampaign`, whoever calls it (test mode and the menus). I could not run the scenario (no game data here), so this is by reading the code and `kit:docs/scenario-format.md` ("The run registers the data archives before it loads the campaign").
- **A second core fault found on the way.** After the merge, every mission load trapped in `players.RegisterConditions`: the module's `TdfFile` handles live in the mission module's handle table, and the `TdfRecord_*` services looked in the table of the module on top of the stack (players). `services::table` now uses the mission module's table when players is called by mission. The core's unit tests exposed it (8 failed before, all 151 lib tests pass now).
- **Checks.** `mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 20958 -> 19782 bytes`; module sha256 dce032e0... (21185 bytes). Rebuilt twice in `/work/mission` it gives the same hash; I did not do the second-directory build this session. `python3 -I tools/manifest.py check` exit 0. Core `cargo clippy --target x86_64-unknown-linux-musl --all-targets -- -D warnings` clean; core `cargo test --target x86_64-unknown-linux-musl` all pass (151 lib tests, none failing).
- **Verdict.** req1 `equal` on both mission recordings (`console-ilose`, `long/mission-build-unit`); scenarios, budgets, digest and view not judged (blocked entry, recordings route).
- **Unclear.** Whether `core/` should mount for `LoadCampaign` or the module should be given an import for it: the spec does not say; I chose the core, as the ABI's host owns the files.

## mission (second review round)
Review findings 1, 2, 4, 5, 6 fixed, 3 answered (see `mission/IMPLEMENTATION-NOTES.md`). req1 `equal` on both recordings (21252 bytes). `mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21043 -> 19865 bytes`; manifest check exit 0; core clippy -D warnings clean; core tests 151 passed. Handed over.

## units: merge of origin/main (players, units spec at interfaces-v269)
- Merge commit `Merge: Bring main into impl/units`; the only conflict was this file, resolved by keeping both sides' notes. The spec diff (v268 to v269) is wording only: K16 became "Settled at `interfaces-v269`" (#1994), the kit allows statics changes in a load bracket, the entry of `units` is unchanged. No module change.
- `units/build.sh` exit 0, last line `wrapped target/units-raw.wasm: 83636 -> 82467 bytes`; only the `name` custom section is dropped (target_features, producers and btm.manifest remain). `python3 -I tools/manifest.py check` exit 0.
- Core: `cargo clippy --locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings` clean. `cargo test --locked --target x86_64-unknown-linux-musl --no-fail-fast` (after `core/build_modules.sh`): 151 pass, 2 fail: `campaign_mission_load_and_queries` and `size_tier_checksum_and_translation` (both in `eslots_mission`, which the players notes record as failing on main too; I did not rerun main).
- New verdict (req1, module sha256 6ea8864e…, kit interfaces-v269): `equal` on all 9 recordings.
- Unclear: nothing new.

## mission: merge of origin/main (units, interfaces-v269)
- Merge commit `Merge: Bring main into impl/mission`; the only conflict was this file, resolved by keeping both sides' notes. No other change.
- `mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 21043 -> 19865 bytes` (module sha256 b6fc4b83...). `python3 -I tools/manifest.py check` exit 0. Core clippy `--locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings` clean. Core unit tests (after `core/build_modules.sh`; before it, many failed on stale local modules): 149 passed, 0 failed, 1 ignored.
- Verdict (req1): `equal` on both recordings (`console-ilose`, `long/mission-build-unit`); budgets and digest not judged. The verdict's kit field says interfaces-v268.


# mission: update to interfaces-v270

- Merged `spec-mission` (v270 pin) into `impl/mission`; `origin/main` was already merged (its remote isn't reachable here, so no newer commit could be fetched). No merge conflicts.
- Module: see `mission/IMPLEMENTATION-NOTES.md` ("Update to the v270 spec"). Verdict, req1: `equal` on both recordings.
- Core (ABI 8.1, host side), `core/src/play/services.rs`, `machine.rs`: a `TdfFile` in the block (`Mission.list`) or the file the caller of `SelectSchema` parsed holds the engine's records between calls; the first TDF import of a call given it turns its words into handles, and when the outermost call returns they become records again (the file is kept). A handle in a file's word must name a record of that file. `TdfFile_SelectRecordAt` is answered by the host by walking the engine's records (the engine module has no slot for it); `TdfRecord_GetFieldString` takes a null default. `core/manifest.json` has the signature of `TdfFile_SelectRecordAt`; `mission/manifest.json` the entry's imports and budget.
- Core campaign slots (`CountMissions`, `MissionExists`, `GetCampaignMissionName`, `AdvanceMission`) read the file the module left in `list`, through the engine module's parser; the dead native `list` helpers and `Host.tdf` are removed; freeing the record destroys the file. The `files.mount()` before `LoadCampaign` stays (the game registers its archives before a campaign loads; the module can't). `Game.options` is stored as a linear address (`setup.rs`, `eslots_players.rs`).
- Core tests: `eslots_mission` tests extended (campaign slots after a module load, `SelectSchema` on a caller's file, options as a linear address).
- Checks: `python3 -I tools/manifest.py check` exit 0; `cargo clippy --target x86_64-unknown-linux-musl --all-targets -- -D warnings` clean (`--all-features` doesn't build here, see below).
- Core unit tests: see the v271 section at the end.
- On `origin/main` itself (with the module its own source builds, which has no setup slots) `eslots_mission::campaign_mission_load_and_queries` and `size_tier_checksum_and_translation` fail in my checkout, because the module built there is the queries-only one; this is not a finding about main's CI.
- `cargo clippy --all-features` doesn't compile here (`machine.rs` moves `store` out of a `Drop` type), which is code I didn't touch; not checked on main.
- Last submission: req1 `equal` (sha256 ca769c9b…eec9b6, the module of the last commit; the later commits change notes only).

## mission: third review round
Same content as `mission/IMPLEMENTATION-NOTES.md`, "Third review (answers)": the schema gap loop fixed, load fuel from 5.6 M to about 1.1-1.5 M (RefreshMapList 1.7-2.2 M) on 210 KB maps, the load's TdfFile on the stack, no import for a record with no campaign, the core's caller-file and engine-error fixes. Verdicts in order for this module: req1 `equal`, req2 `equal` (recordings route). build.sh exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 23183 -> 21893 bytes`; `tools/manifest.py check` exit 0; core clippy -D warnings clean; core tests 147 passed, 2 failed (`skirmish_setup`, `the_same_events_well_formed_are_taken`).

## mission: fourth review round
Same content as `mission/IMPLEMENTATION-NOTES.md`, "Fourth review (answers)". Summary: no cap on the schema count (a table sized by the count of `Schema` records); `atof` and `atoi` ported from the kit's rule and run on the vectors in a host copy (`double_text.bin` 3203 records, 0 differing; `atoi.bin` 6703, 0 differing); the caller's-file choice follows the spec's call sequence (0, `GlobalHeader`, `Schema <n>` at each step); `RefreshMapList` stops at the first usable map and skips the schema pass of a map whose header has no `network ` text (fuel of the walk: 649,017 for each 210 KB map passed over; `size_budget` and `fuel_budget` are not judged for the blocked entry; module 27684 bytes against 7000); `Maps\*.ota`; shared helpers; stale notes updated.
- Merge: `origin/main` merged (`Merge: Bring main into impl/mission`); it brought `specs/players.md` only.
- Checks on the last commit: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 27572 -> 26126 bytes` (sha256 fab1c842…, 27684 bytes); two builds in two directories (`/work` and a `git worktree`) are byte for byte equal; `python3 -I tools/manifest.py check` exit 0; core clippy `--target x86_64-unknown-linux-musl --locked --all-targets -- -D warnings` clean; core unit tests 147 passed, 2 failed (the two named above).
- Verdict: req1 `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route; budgets, digest and scenarios not judged).
## players: Game.options as a linear address (spec-players, interfaces-v270)
- Merged `spec-players` (spec reads `Game.options` as a linear address; kit moves to interfaces-v270). The module reads entry *p* at `table + 24*p` with no block base added (0 is null). The core stores a linear address in `Game.options` in the setup load and reads it as linear in the players slots, the mission slots (`match_players`) and their fixtures; `Mission.mapList` unchanged. The btm-abi doc of `Game.options` says linear address. `Game.fogGrid` is stored as a linear address by `make_fog_grid` (the load's block, now a function), with test `fog_grid_is_a_linear_address`.
- Checks: `players/build.sh` exit 0, only the `name` section dropped (producers kept), two builds in two directories byte for byte equal (sha256 2be1b0c3…, 37734 bytes). `python3 -I tools/manifest.py check` exit 0. Core `cargo clippy --target x86_64-unknown-linux-musl --all-targets -- -D warnings` clean (the host is musl, so `--target` is needed). Core `cargo test --lib --target x86_64-unknown-linux-musl`: 152 pass, 2 fail (`campaign_mission_load_and_queries`, `size_tier_checksum_and_translation`), and both fail on main too (checked without my change).
- Verdicts, in order: req1 `equal` on all 12 recordings (kit interfaces-v270, reference-traces-v129).
- Note: `core/build_modules.sh` overwrites `players/module.wasm` with the mods build; I rebuilt with `build.sh` before submitting.

## players: review of the Game.options change
- Finding 1 (fixed): `build.sh` now passes `-C target-feature=+sign-ext,+bulk-memory,-nontrapping-fptoint` (`target-cpu=mvp` did not stop `i64.trunc_sat_f32_s` in `low_int`). `wasm-tools print module.wasm` has no `trunc_sat` and no 0xfc nontrapping opcode; `low_int`'s magnitude guard is kept. Custom sections left: target_features, producers, btm.manifest (name dropped only). `build.sh` exit 0; two builds in two directories (`/work/players`, `/tmp/cp/players`) byte for byte equal, sha256 d411e3db…, 37894 bytes.
- Finding 2 (fixed): the core allocates `Game.options` at `opt::TABLE_SIZE` = 556 (`SkirmishOptionsTable`, layout.json), in `core/src/play/setup.rs`.
- Finding 3 (answered, no change): the spec says the radius condition "visits unit slot *n* of `Game.units`" for each id of `UnitsInRange`, and the ids come from the engine's own import, so the module follows the text; a `pool_unit` range test would be a behaviour the spec does not state.
- Finding 4 (fixed, text): `NONCONFORMANT.md` now says a type-2 name with a null `info` is `Core`, as the code does.
- Finding 5 (fixed, text): `NONCONFORMANT.md` lists the respawn for a side of 5 or more, `PLAYERS_SET_WATCHING` refused without an active seat with `info`, `SET_TYPE` without `info`, a null unit definition in the respawn, and the null `SimAlloc` for `explored`. (There is no separate `Game.defs` guard in the code; the null guard is on the unit definition entry.)
- Finding 6 (answered, no change): the spec says `SimAlloc` never returns null for `InitPlayers`, so there is no specified case; the code is kept as the notes before said.
- Finding 7 (fixed): doc comments of `opt` (`eslots_players.rs`), `alloc_records` (`setup.rs`) and `API.md` now say a raw pointer field holds a linear address.
- Finding 8 (answered): `Game.fogGrid` is a plain `void **` field, so the general rule of ABI 7.1 (a raw pointer field is a linear address) applies; the test checks that the stored value is inside the block as a linear address. The kit names no more than that, and nothing reads the field but a null test.
- Finding 9 (answered, no change): the spec is not edited in this task; the double parenthetical in `specs/players.md` is left as it is.
- Checks: `python3 -I tools/manifest.py check` exit 0. Core clippy (`--locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings`, `RUSTFLAGS=-C target-feature=-crt-static`) clean. Core unit tests (`cargo test --lib --target x86_64-unknown-linux-musl`): 152 pass, 2 fail, 1 ignored: `campaign_mission_load_and_queries` and `size_tier_checksum_and_translation`. The same two failed on main in the earlier rounds (checked then, without my change); I did not rerun main this round.
- Verdicts, in order: req2 `equal` on all 12 recordings (kit interfaces-v270, reference-traces-v129; module sha256 d411e3db…).

## players: second review of the Game.options change
- Finding 1 (fixed): `visit_radius` takes the unit through `pool_unit` (a record of `Game.units`..`Game.unitsEnd`, slot-aligned); an id outside the pool is skipped. For every id in the pool it visits the slot as the spec says. The old note that a null `Game.units` has no unit in the circle was wrong for ids >= 1 and is withdrawn; the guard now makes it true.
- Finding 2 (fixed): the respawn returns without a commander when `Game.defs` is null or the type index (low 16 bits) is not below `Game.unitDefCount`. For every *t* below the count with `Game.defs` set it is the spec's path (`defs + 585*t`). The guard does not cover a `t` below the count whose definition is garbage. NONCONFORMANT.md says exactly this.
- Finding 3 (fixed): a null `SimAlloc` result for `explored` leaves `explored` null (as `econ` does).
- Finding 4 (fixed, text): stack pointer 528736 and module 37978 bytes in `players/IMPLEMENTATION-NOTES.md`; the options table is `SkirmishOptionsTable` (556 bytes, 24-byte `SkirmishPlayer`) in that file, `core/SPEC-QUESTIONS.md` and `core/ENGINE-DUTIES.md`. `specs/mission.md:120` has the same stale sentence; the spec is not touched.
- Finding 5 (fixed): `setup_match` skips the options fill when `Game.options` is null; the players fixture allocates `opt::TABLE_SIZE`; the fog grid test checks the address is in `BLOCK_BASE..memory size`. Entry 10 is not cleared (the allocation is zeroed; the module reads 0..9).
- Finding 6 (answered, no change): the 17th condition is outside the contract (spec, NONCONFORMANT.md); the import sequence for it is unspecified.
- Checks: `build.sh` exit 0; two builds in two directories byte for byte equal (sha256 e34e6c7f…, 37978 bytes). `python3 -I tools/manifest.py check` exit 0. Core clippy `-D warnings` clean. Core unit tests: 152 pass, 2 fail (`campaign_mission_load_and_queries`, `size_tier_checksum_and_translation`); both also fail on main (rerun this round).
- Verdicts, in order: req3 `equal` on all 12 recordings.

## players: third review of the Game.options change (judged at interfaces-v271)
- Merged `origin/main` (merge commit; it holds #571, the spec-players-linear merge). The entry is judged at kit `interfaces-v271` with reference-traces-v129 from this round on (mission, players and every other entry unchanged from v270); the earlier verdicts above were at `interfaces-v270`. `specs/players.md` still names v270 in its text; the spec is not edited here.
- Finding 1 (answered, no change): the guard stays; `NONCONFORMANT.md` names it as an open item for the spec (a K-entry for a name that is not found, or the guard goes). It also keeps an out-of-window definition address from `CanPlaceUnitFootprint`.
- Finding 2 (fixed): `pool_unit` tests `in_pool(offset, units, unitsEnd)`: `offset >= units && offset <= unitsEnd && (offset - units)` a multiple of 280, with no wrapping subtraction, so a unit is never found when `unitsEnd` is below `units` or 0. Unit test `block::tests::pool_range_does_not_wrap` (last record in, one past, misaligned, below `units`, `unitsEnd` below `units`, `unitsEnd` 0). It runs on the host with `RUSTFLAGS="-C link-arg=-Wl,--unresolved-symbols=ignore-all -C target-feature=-crt-static" cargo test --lib --target x86_64-unknown-linux-musl` in `players/` (the imports are unresolved on the host and never called by the test); `lib.rs` gets `#![cfg_attr(not(test), no_std)]` and `#[cfg(not(test))]` on the panic handler for that, which change nothing in the wasm build.
- Finding 3 (answered, measured): the size is mostly not from this change. Built the same way, `main`'s module before my first commit (786e9e09) is 37742 bytes and the commit before the setup slots' call-in (0c476a8a~1) 37720; the 16290 figure is older than the seven setup slots (`conditions.rs`, `setup.rs`, the text parser), which is where the growth comes from. My changes add about 240 bytes (the guards and the options read). Float-to-int casts are not the cause (`-nontrapping-fptoint` is off and no `trunc_sat` remains). The fuel pass adds about 1.6 KB (nan 36705 -> metered 38303 before the strip). Fuel per tick not measured. The budget is provisional and not judged while the entry is blocked.
- Finding 4 (answered, no change): the spec says `SimAlloc` never returns null for `InitPlayers`, so the state is unreachable and not defined; kept (listed in NONCONFORMANT.md).
- Finding 5 (answered, no change): `g_extTdf` is exported and unused by design (the module reads four of the five words, spec section 2); `LoadAlloc` is kept by the table for ABI 9.1. Nothing to change.
- Checks: `players/build.sh` exit 0; two builds in two directories (`/work/players`, `/tmp/cp/players`) byte for byte equal, sha256 8037db36…, 37985 bytes. `python3 -I tools/manifest.py check` exit 0. Core clippy (`--locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings`) clean. Core unit tests (`cargo test --lib`, same target): 152 pass, 2 fail, 1 ignored: `campaign_mission_load_and_queries` and `size_tier_checksum_and_translation`; both also fail on `origin/main` (rerun this round in a worktree). Players unit test: 1 pass.
- Verdicts, in order: req4 `equal` on all 12 recordings (kit interfaces-v271, reference-traces-v129; module sha256 8037db36…; budgets, scenarios, digest, view not judged: blocked entry).

## mission: merge of origin/main (players linear), judged at interfaces-v271
- Merge commit `Merge: Bring main into impl/mission`. Conflicts: `core/src/play/eslots_mission.rs` (main's native `SelectSchema` helpers and test line vs. this branch's removal of the mission natives: kept this branch's; main's two-line `match_players` change merged cleanly), `core/src/play/eslots_players.rs` (doc comment: kept the one that names ABI 7.1), this file (both sides' notes kept). Spec files come from main. No module code change.
- The kit is `interfaces-v271` with reference-traces-v129; the mission entry is unchanged from v270. Statements that the players module reads options as a block offset, or that tests fail because of it, are removed. The spec now has K1 to K9; its old K10 to K13 are kit text (ABI 7.1, 8.1, 18.3, 18.9). Older K-numbers in the sections above (K10 to K14) are the numbers of their time.
- Checks: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 27572 -> 26126 bytes`; two builds in two directories (`/work`, a `git worktree`) byte for byte equal (sha256 fab1c842…, 27684 bytes). `python3 -I tools/manifest.py check` exit 0. Core clippy (`--locked --all-targets --target x86_64-unknown-linux-musl -- -D warnings`) clean. Core unit tests (after `core/build_modules.sh`): 150 passed, 0 failed, 1 ignored; `eslots_players::tests::skirmish_setup` and `malformed_test::the_same_events_well_formed_are_taken` pass. All other core test targets pass. No failing test, so none to compare with main.
- Verdict, req1 (kit interfaces-v271, reference-traces-v129): `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route; budgets, digest, scenarios, view not judged: blocked entry).
- Unclear: nothing new.

## mission: CI fixes of the pull request (head 7f3ef778)
- Licence check: `mission/tools/hosttest/Cargo.toml` gets `license = "MIT"` and `version = "0.6.1"` as the sibling test crates (`movement/mathtest`) declare; its `Cargo.lock` entry follows (version only).
- Clippy `needless_range_loop` at `mission/src/num.rs:54`: the loop is `for (k, &v) in a.iter().take(6).enumerate()`, the same value (`a` has 7 words, the first six are used). No allow attribute. Clippy `-D warnings` is clean for `mission --target wasm32-unknown-unknown`, `mission/tools/hosttest --all-targets` (host target and wasm32).
- test-core stack overflow: the stack is not held by an array of the test or of the slot code (the host reads files into heap buffers). It is the interpreter (`wasmi`, the `--no-default-features` run of the CI): in a debug build its translator compiles a module's function on its first call on the native stack, with frames of hundreds of KB (one frame of `Op::encode` is 483 KB); loading a map needs more than 100 MB of it with the dependency unoptimised, so no test thread of 2 MB holds it. `play::eslots_mission::tests::skirmish_map_load_leaves_the_record` was only the first to abort the run (`the_map_list_takes_the_first_usable_map...` overflows the same way). With the default (compiled) runtime they pass. Fix: `core/Cargo.toml` builds the four `wasmi*` crates with `opt-level = 1` in the dev profile (`[profile.dev.package.*]`); no test changes, nothing else changed. Measured on x86_64-unknown-linux-musl (`RUSTFLAGS="-C target-feature=-crt-static"`, RUST_MIN_STACK unset, the CI's `--skip` list): `cargo test --locked` 149 passed and `--no-default-features` 144 passed, 0 failed; the skirmish test passes in both. Before the fix it aborted with `has overflowed its stack` in the second.
- Checks: `sh mission/build.sh` exit 0, last line `wrapped target/wasm32-unknown-unknown/release/mission.wasm: 27572 -> 26126 bytes`; two builds in two directories (`/work`, a copy in `/tmp/rb`) byte for byte equal (sha256 d260b780…). `python3 -I tools/manifest.py check` exit 0. Core clippy `-D warnings` clean (default, `--no-default-features`, `--features mods`, both).
- Verdict, req1 (kit interfaces-v271, reference-traces-v129; module sha256 d260b780…, 27684 bytes): `equal` on `mission/console-ilose` and `mission/long/mission-build-unit` (recordings route; the rest not judged: blocked entry). Unclear: nothing new.
