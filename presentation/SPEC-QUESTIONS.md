# Questions on the presentation sound spec and kit

Each entry gives what the spec or kit says, what the stored data shows (read from `reference/presentation`,
`reference/sounds` and `reference/ui`), and what the module does meanwhile. I replayed all 104 recordings through a
local host of my own (node, the recordings' frames, synthetic game files), so the evidence below is from the stored
data and not from a gate verdict (see question 1).

## 1. The gate answers every request with an error

Requests `req1` to `req6` (the module, a probe module that only makes `FrameBegin` and `FrameEnd`, and a 283-byte
module with no imports) were all answered `{"error": "the gate stopped with an error", ..., "reason": "unknown"}`,
within one to three minutes. `docs/presentation-gate.md` says an `error` with reason `unknown` is a fault of the host.
So no file-reading assumption of the module (questions 8 and 9) has been checked against the real game files, and no
verdict is available. Is the gate up for this task?

## 2. (CLOSED: spec 4.8 now tells menus from match by the load record's empty `map`; implemented) Which frame holds the stop at the match load

Spec 4.1 and 4.8: the `StopAll` is made on the frame with `matchEvent` 1. The stored `scopes.txt` of every scenario
that does not start at the menus has its one sound at frame 2 (`combat-deaths`: frame 2, tick 0; the first frame with a
view and `matchEvent` 1 is frame 4). `frontend-skirmish` has `Loop BGM` at frame 3 and `StopAll` at frame 274, and its
`matchEvent` 1 is on frame 276. Frames 1 to 3 are identical in the two kinds of run (no view, tick 0, steps 0, no input
or event), so a module cannot tell at frame 2 whether the menus or a match comes next.

The module makes `StopAll` at frame 2 (103 scenarios right) and, for the menus, at the frame after the click on the
start control. `frontend-skirmish` therefore differs at frame 2 (`StopAll` for nothing) and frame 3 (no `Loop BGM`).
What tells the module which kind of run it is in? Does the gate compare the frame of a request?

## 3. The speech step comes one frame after the events that queue the line

Spec 4.1, step 3: the speech queue steps after every event of the frame. The stored data has the line played by the
next frame: `combat-deaths`, the `SIM_EVENT_UNIT_SPEECH` of tick 36 is in frame 39 (tick 36), and its `play_file` is
counted in frame 40 (stamp 36); the same one-frame delay at ticks 433, 700, 730 and so on. The module steps the queue
at the start of each frame, before that frame's inputs and events, with the tick counter as the frame's ticks left it
(`tick - steps`). With that rule `long-great-divide-2p` (2,900 requests) and `skirmish4-long` (4,178) are equal in my
replay.

## 4. Input: when the interface acts

Characters and mouse events act one frame after the frame that holds them (a click's `SelectMultipleUnits` is counted
in the frame after the button's release, and the select line it queues is played one frame after that); key events
(virtual keys) act in their own frame, on the key's release for a control group digit and for F5 (`CreateSquad` and
`SelectSquad` are counted in the frame of the digit's `key up`). The spec says the frame of the event that completes
the action. The module follows the data. Is this the intended rule?

## 5. Scripted `order` commands ask for `addbuild`, and the recording has nothing of them

`ai-antinuke-intercept` (2), `ai-antinuke-pair` (6), `orders-weapon-build` (1), `ui-antinuke-range` (1) and the second
of the two `ADDBUILD` of `sensors-los-off` tick 800 are the sounds of scripted `qbuild` orders (a silo's or a launcher's
stockpile, or another player's factory). There is no sim event of kind 23 and no change in the view at the tick (checked
field by field for `ai-antinuke-pair` ticks 19 to 21). For a factory of the controller's the order does show in the view
(a queue order of kind 12, `created` = the tick), and the module asks for `addbuild` when one appears and no click or
`SIM_EVENT_BUILD_QUEUE_SOUND` has asked for it: that makes `orders-air`, `orders-factory`, `units-transport` and
`quad-lava-highground` equal. The others cannot be told apart from silence. Where does the module learn of them?

## 6. `+iwin` and `+ilose` ask for `MessageArrived`

`console-iwin` (tick 30) and `console-ilose` (tick 30, after the commander's `xplonuk4`) have a `MessageArrived` and no
event of kind 13, 22 or 33 (the one event is a unit speech at tick 1). Spec 4.7 says a line from a console command
asks for nothing. Is the line the end-of-game announcement, and if so what in the frame tells the module? (The last
frame of `console-iwin` is before the match's end, so `endFlags` is not yet set in it.)

## 7. Sounds of the last tick, after the last frame

Nine scenarios have a `tail` row with sounds (`conditions-dark-side`, `console-ilose`, `console-iwin`,
`edges-targeting-lead`, `load-targets`, `mission-defeat-passes-x`, `orders-guard-attacked`, `save-targets`,
`ten-lava-run`): the events of the final tick(s), which no frame carries (dark-side: the last frame is tick 3199, the
sound is `SIM_EVENT_SOUND_AT` of tick 3200). The module has no input from which to ask for them. Does the gate leave
the tail out for a module, as it does for the three sounds of `ui-dialogs`?

## 8. Unit definitions: the index and the file

Spec 4.6 reads the unit definition's file, and `ViewUnit.unitDefIndex` is an index. Nothing in the spec or the kit says
which file is index `i`. The module takes the `i`-th entry (from 1) of the listing `FindFirst("units\*.fbi", fd, -1, 1)`
(the disk first, then the archives, as `reference/files/listing.json` shows), which fits `ARMCOM` 34, `ARMLAB` 68 and
`ARMPW` 95 only if the listing is in the archives' order. Is it right? The same goes for the layout of `fd` (the module
reads the name at byte 44, as a `WIN32_FIND_DATA`, and the directory bit at byte 0) and for the path separator (the
module uses `\`; `units/core.fbi` fails in `reference/files/lookup.json`).

## 9. The TDF fields

The module reads `[name] { key=value; }` with `//` and `/* */` comments, trims the key and the value, and ignores
nested sections for the fields of a record (`depth` 1). Are the values of the sound files in `sound.tdf` without
extension (the spec's `.WAV` is added), and does a category lack `<name>` while having `<name>1`? (The spec reads
`<name>`, `<name>1`, `<name>2`, ... until one is missing.)

## 10. The shared view stream

Spec 4.6: the file of a speech line is `(r * n) / 32768` of a draw `r` of the stream shared with the battle view's
particles and screen shake. This part draws only for speech, `SIM_EVENT_FORCES_DESTROYED` and `SIM_EVENT_PLAYER_LEFT`,
so `r` differs from the reference's whenever another part drew before, and a category with more than one file of a
kind may give another file. `interface.View` therefore cannot be right either. No stored scenario shows a category with
two files of a kind that I could find, so this is unobserved.

## 11. The camera and "drawn on the screen"

The sound part needs the camera scroll (spec 4.5) and the set of units the battle view drew (spec 4.6). Both belong to
the battle view's spec, which is not in the kit. The module centres the camera on the viewer's first unit at the first
frame with a view, clamped to `[0, map size - 544]` (this gives the stored `scroll` record at tick 1 of every skirmish
scenario), moves it for the minimap and the camera places, and takes a unit as drawn when its position, less half its
height, is within the 512 by 416 view. The four mission scenarios whose first `scroll` is not at a unit
(`mission-build-unit`, `mission-defeat-passes-x`, `mission-passes-z`, `mission-radius`) differ in the volume of off
screen sounds (-1585 against -585). Where does the mission camera start?

## 12. The interface's controls

The spec lists the sounds of 4.7 without the controls' places. The selection (a click within 16 pixels of an own unit,
a box of own units), the build menu's buttons (`y` 155 to 219, `x` below 128), the placement, the command characters
(`a p m d s` with a selection), the share dialog's three buttons (`x` 400 to 480, `y` 295 to 345, 366 to 392) and the
frontend's six controls (`frontend_click`) are read off the recordings. `ui-dialogs` (the F2 options and exit menus,
`Panel`, `Options`, `Exit`) is not done: its 14 sounds do not follow from the spec's rows without the dialogs' layout.
Is there a spec of the in-game interface and the frontend to read?

## Gate still answers `error` (reason `unknown`)

Third session: req1 (`all`) and req2 (`tier`) with the module built from the merged spec's branch (passes `wasm_fuel.py --check` and `wasm-tools validate`) were answered `{"error": ..., "reason": "unknown"}` again, so no verdict on any scope is available. The earlier probe modules (empty frames, no imports) got the same, so it is not the module as far as I can tell. Not a spec question; recorded because nothing further can be checked against the gate.

## 13. Gate verdicts of the fourth session: the sound scope and two gaps the gate judges

Verdicts (sound scope, first difference in name order): `all` (req1): `ai-antinuke-intercept`, frame 23, tick 20, `count`
(the two scripted `qbuild` orders at tick 20, question 5: the stored event log has no event at tick 20, only the `tick`
digest line, and the frame has no input or view change that announces them). `tier` after the fixes below (req5):
`conditions-dark-side`, frame null, item `tail` (question 7: the stored tail is one `play lasrhit2 -1585` stamped 3200,
and the last frame is tick 3199, so no frame carries the event; `Shutdown` carries nothing).

The spec says (section 4, "Scripted build-queue orders" and "The tail") that a module cannot reproduce these, and
`docs/presentation-gate.md`, "Known gaps of the recording", does not list either as left out of the comparison. So the gate
judges something the spec says no module can produce. Does the gate leave them out for the `sound` scope, or what in the
frame input tells a module of them? Because a verdict names only the first difference, scenarios after these two in name
order cannot be seen until they are decided.

Found from the verdicts and fixed (not spec questions, but the spec or the kit left them open): the record `FindFirst` fills
has no documented layout (the module now takes the first printable run holding a dot as the name, which made
`commander-death` equal); a sound category's numbered files may start at `<name>1` with no `<name>` field (the spec says
so in 4.9; the module wrongly needed `<name>` first, which made `conditions-dark-side` frame 724 equal); unit definitions
are ranked by `UnitName` as 4.9 says.

## 2b. (CLOSED: answered by `PresentationLoad.map`, seventh session) (fifth session) How a module knows it is in a menus run at frame 3

`frontend-skirmish` needs `Loop` "BGM" at frame 3 and a scenario run must not make it, with identical frames 1 to 3. The module
now keys it on the load record's `viewSeed` == 3122, which is overfit to one recording. What should it read instead? A field
in `PresentationLoad` or the frame input (for example a flag that says the session starts in the menus) would settle it.
