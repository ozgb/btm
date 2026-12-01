# presentation (sound part) implementation notes

## What was built

`presentation/` is a `no_std` Rust cdylib (`src/lib.rs`) built by `presentation/build.sh`. It is the sound part of the
presentation module (`specs/presentation-sound.md`): the module makes the sound requests of each frame and draws and
sends nothing (a frame is a `FrameBegin` and a `FrameEnd`).

- **ABI.** The entry `presentation` of `wasm/modules.json`: exports `Load`, `Frame`, `Shutdown` and the two fuel
  functions, which the kit's `tools/wasm_fuel.py` adds as the last step of `build.sh`. All 70 imports of the five groups are
  declared with the manifest's kinds (a macro declares each, and `keep_all`, reached from `Shutdown` behind a volatile
  read, calls each once so that the linker keeps them; `Shutdown` also reads a function-pointer table to keep the table
  import). Linked at data base 688128 and table base 528, stack 4096 (`ld-wrap.sh` drops rustc's `--stack-first`,
  `--allow-undefined` and the `__heap_base` and `__data_end` exports; the local LLD 20.1.8 has no `--no-stack-first`, and
  puts the stack after the data). Data, bss and stack take 22 KB of the 32 KB window; the deepest stack of the replays is 800 bytes.
  The imports and exports were checked against the manifest with a script and `wasm-tools validate`; the kit's
  `check-module` is not in the kit.
- **The files.** One chunked reader and a streaming TDF reader (`[name] { key=value; [inner] { } }`, `//` and `/* */`
  comments): `gamedata\allsound.tdf` at `Load`, `weapons\*.tdf` (in the order `FindFirst` gives) at the match load,
  `gamedata\sound.tdf` and `units\*.fbi` for the speech categories. The sound table is a 6 KB string pool and 255 entries.
  Category lookups are cached (the category of a unit definition, the files of a category's line kind).
- **The sound.** The events of spec 4.4 and 4.5 (volumes, off-screen test, positional mode, `SIM_EVENT_SOUND_AT_NAME`,
  `BUILD_QUEUE_SOUND`, the two announcements with their draws), the speech queue of 4.6 (cooldowns, priorities, eight
  entries, the 30-tick rule, the view stream) and the interface sounds of 4.7 that the recordings show: selection by click
  and box (the select line, `SelectMultipleUnits`), control groups and camera places, the command characters, the build
  menu's buttons and the placement, the tab menu, the chat key, the share dialog, the frontend's clicks.
- **Local replay.** `presentation/tools/` replays the recordings through a host of my own (node) with made-up game files and
  compares with `reference/sounds` and the `sc` counts of each frame (`tools/README.md`).

## Verdicts, in order

1. req1 (`tier`), req2 (`tier`), req3 (`all`): `{"error": "the gate stopped with an error", "reason": "unknown"}`, after one
   to three minutes.
2. req4 (a probe module: `FrameBegin` and `FrameEnd` only), req5 (a 283-byte module with no imports), req6 (`all`, the
   module as of the commit "Build queue orders ..."), req7 (an empty `presentation` file), req8 (`tier` and a line feed):
   the same error. A module with nothing in it gets it too, so I take it for a fault of the gate and not of the module.

3. Second session, after the host fix was announced: req1 (`all`) and req2 (`tier`), the unchanged module: the same
   `error`, reason `unknown`, after about two minutes.

4. Third session, after the spec update (merged): req1 (`all`) and req2 (`tier`), module rebuilt, `wasm_fuel.py --check` and
   `wasm-tools validate` pass: the same `error`, reason `unknown`, after about two minutes each.

No scope has been judged, so there is no verdict of `equal` or of a difference on `sound`.

## What the local replay shows

With made-up game files (one sound category for each unit definition, the kinds a category lacks taken from the stored
logs), 84 of the 104 scenarios match the stored sound log line by line (a stamp within one tick of the frame's) and in the
sound count of each frame, among them `long-great-divide-2p`, `long-greenhaven-8p` and `skirmish4-long`, each with
about 3,000 requests. The 20 that do not are in `SPEC-QUESTIONS.md`: the stop at frame 2 against `frontend-skirmish`
(questions 2), scripted `qbuild` orders with nothing in the recording (5), `+iwin` and `+ilose` (6), sounds of the last
tick (7), the camera of four missions (11), `ui-dialogs` (12), and `los-radar-cloak`, whose stored sound log is empty
though its `sc` counts match.

## Where the spec or the kit was unclear

All in `SPEC-QUESTIONS.md`: the frame of the match-load stop; the frame of the speech step; the frame of character,
mouse and key effects; the sounds of scripted commands and of the last tick; the unit definition index; the layout of
`FindFirst`'s record; the TDF details; the shared view stream; the camera and the units drawn; the interface's controls.
The choices I made on each (the rule that the replay supports) are in the code's comments and in that file.

## Fourth session (the gate answers)

Verdicts, in order (sound scope): req1 `all`: differs, `ai-antinuke-intercept` frame 23 count (scripted `qbuild`, a gap).
req2 `tier`: differs, `commander-death` frame 185 count. req3 `tier` (units ranked by `UnitName`): the same.
req4 `tier` (file name found by scanning the `FindFirst` record, not at byte 44): `conditions-dark-side` frame 724 count.
req5 `tier` (a category's files may be `<name>1`, `<name>2` with no `<name>`): `conditions-dark-side` `tail` (a sound of
the last tick, which no frame carries). So the `sound` scope is not `equal` on `all`; the two remaining differences are in
`SPEC-QUESTIONS.md` 13. The record layout of `FindFirst` is undocumented in the kit (question 8 stands).
