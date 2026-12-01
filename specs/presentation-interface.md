# presentation-interface

This is the part of the `presentation` module that runs the in-game interface: the widget kit that the `.GUI` panels
are drawn and driven by, the side panel and the build menu, the top bar and the bottom panel, the score panel, the
minimap, selection, the cursor, the keys, the chat line, the dialogs drawn over the battle (the tab menu, pause, the
options panel, the exit menu and the share dialog), and the commands the interface sends. It is one of the
specs that fill in the one `presentation` module by section (`docs/presentation-interface.md`, section 1): the battle
view's items, its particles, its camera follow and shake and its draws from the view stream are in
`specs/presentation-battle.md`; the frontend's screens, and the dialogs of frames with no view, are in `specs/presentation-frontend.md`;
what is heard is in `specs/presentation-sound.md`. Where this spec says "the battle spec", "the frontend spec" or "the
sound spec" it means those files.

A reference to "section 4.3" (or any other number) means that section of this spec. "(Unrecorded)" marks a rule that
no stored scenario reaches: no gate judges it, and it is stated so that the module behaves as 3.1c does all the same.
A rule that needs a fact the frame input does not give names the kit gap that would give it ("kit gap 6" is item 6 of
ozgb/byte-tactics-moddable#1402; section 2, "Kit gaps").

## 1. Role

In a match the interface turns the player's raw input into the game's commands and draws what the player uses to give
them. For each frame it reads the view, the sim events and the input of the frame (`docs/presentation-interface.md`,
section 2), keeps its own state (the selection, the control groups' last recall, the order mode, the open panels and
dialogs, the camera's scroll as input moves it, the minimap's pictures, the panels' last drawn values), and gives:

- the display items of the panels, the minimap, the menus drawn over the battle and the cursor, which the gate
  judges in its `interface` scope (`docs/presentation-gate.md`, "The four scopes");
- the records of the UI log that are the interface's (`select`, `group`, `groupsel`, and `scroll` as input moves the
  camera), through the `interface` calls;
- the commands of `docs/commands.md`, section 8, through `Send`, and a `+` chat line through `Console`;
- the sounds its buttons and orders ask for, through the `sound` calls.

It never writes the state block and calls no slot of another subsystem.

## 2. Interface

### Slots (`interfaces/presentation.h`, version 1.1)

| Slot | When the core calls it | This spec's part |
| --- | --- | --- |
| `Load` | once, before the first frame | the interface's state is set as section 3 says; nothing is drawn |
| `Frame` | once for each frame the run draws | section 4: the frame's timeline (4.1), and each part's items, records, sounds and commands |
| `Shutdown` | once, after the last frame | nothing observable |

`Frame` returns 0 in every frame this spec describes; the frontend spec says when it returns 1.

### The manifest entry

The kit's entry (`wasm/modules.json`, the entry named `presentation`) is the module's entry, and this spec follows it
exactly; `docs/module-abi.md`, section 17, states it in full:

- `name` and `interface`: `presentation`.
- `majors`: `presentation` 1, `display` 1, `sound` 1, `interface` 1, `commands` 1, `files` 3, `view` 2.
- `data_base` 688128 and `table_base` 528; `data` is empty.
- `exports`, in this order: `Load` (`[linear] -> int`), `Frame` (`[linear] -> int`), `Shutdown` (`[] -> void`).
- `imports`: the five groups of section 17, and nothing else:
  - `display`: all 40 calls of `DisplayCalls`, by the names and kinds of the entry. This part makes `FrameBegin`,
    `FrameEnd`, `Palette`, `TargetCreate`, `TargetFree`, `Target`, `Clip`, `Picture`, `Cursor`, `Sprite`,
    `SpriteGray`, `Quad`, `Blit`, `Copy`, `Clear`, `Fill`, `Fade`, `Gray`, `Dither`, `Outline`, `OutlineLit`, `Line`,
    `Pixel`, `Circle`, `CircleDashed`, `Polygon`, `Text` and `Pixels`; the others are the battle spec's.
  - `sound`: all 8 calls of `SoundCalls`. This part asks for sounds with `Play` and `Wav` (section 4).
  - `interface`: all 8 calls of `InterfaceCalls`. This part makes `Scroll`, `Select`, `Group`, `Groupsel`,
    `Console` and `Pause` (section 4.8); `View` is made by the battle spec, which owns the count of draws from the view
    stream (section 4.1 says which draws are the interface's own), and `StartMatch` by the frontend spec.
  - `commands`: `Send`.
  - `files`: the 13 read calls of section 17. This part opens the `.GUI` files, the GAF files whose frames it measures,
    the side data, the unit, weapon and feature definitions, the palettes and the map's file (section 4.2, "Files").
- No fuel budget and no size budget (the entry has none); the fuel counter is set before each `Frame` to the
  host's value, 2147483647 (`docs/presentation-gate.md`, "Running a module").

### What a call carries

- **Items.** Each display call carries the fields of its kind's row in `docs/display-log.md`, "Kinds", in that order;
  the host writes the item's area from the call and the clip (`docs/presentation-interface.md`, section 3). This
  spec writes each item as the display log shows it, `kind target x0 y0 x1 y1 fields`, with the area included so
  that a rule can be checked against a stored list; the module makes the call, and the area follows.
- **The clip decides the scope.** An item on `screen` whose clip rectangle lies inside `128 32 640 448` is judged
  in `battle`, every other item of a frame with a view in `interface` (`docs/presentation-recordings.md`, "The
  rule"). Every item below therefore names the clip it is drawn with: "the whole screen" is `0 0 640 480`, "the
  battle view" is `128 32 640 448`.
- **Commands.** `Send(event, size)` takes the payload struct of the kind, with `size` its `sizeof`: `AiSetSquad` 12
  bytes, `LosRadarShareMap` 12, `OrdersCancel` 12, `OrdersQueueBuild` 44, `OrdersGroupCommand` 112 (for
  `ORDERS_GROUP_COMMAND` and `ORDERS_GROUP_BUILD`), `PlayersGiveUnit` 48, `PlayersSetStore` 24, `PlayersTransfer`
  28, and the 8-byte headers `PlayersEventHeader` and `UnitsEventHeader` for `PLAYERS_COMPACT_RANKS`,
  `PLAYERS_LEAVE_GAME` and `UNITS_FORGET_ATTACKER`. The kind is the first field: 226 `AI_SET_SQUAD`, 136
  `LOS_RADAR_SHARE_MAP`, 296 `ORDERS_CANCEL`, 289 `ORDERS_QUEUE_BUILD`, 297 `ORDERS_GROUP_COMMAND`, 298
  `ORDERS_GROUP_BUILD`, 192 `PLAYERS_GIVE_UNIT`, 196 `PLAYERS_TRANSFER`, 197 `PLAYERS_SET_STORE`, 202
  `PLAYERS_LEAVE_GAME`, 205 `PLAYERS_COMPACT_RANKS`, 398 `UNITS_FORGET_ATTACKER`. Every field the payload struct has
  is given; a field this spec does not name is 0.
- **A unit in a payload** (`h.unit`, `target`, a `PlayersOwnershipRecord`'s unit) is a ref: "the ref of unit `i`"
  is `3315584 + 280 * i`, the offset and stride of the `units` line the host writes at the head of `commands.txt`
  (`docs/commands.md`, section 2), and "no unit" is 0. The host's `units` line is `units 3315584 280` in every
  scenario; the kit does not state the number (kit gap 12), and a decoded record of `reference/commands` shows the
  unit's index (section 7, example 7.5, has one).
- **The UI records.** `Select(count, units)`, `Group(n, count, units)` and `Groupsel(n, count, units)` take unit
  indices; the host writes them in ascending order and stamps them with the frame's tick. `Scroll(tick, x, z)` carries
  its own tick. The `input` record is the host's.

### What the interface reads

- **The frame input** (`PresentationFrameInput`): `frame`, `tick`, `steps`, the input events (`docs/ui-log.md`,
  "Scripted input"; each a `PresentationInputEvent`), the sim events (`PresentationEvent`), `view` and `matchEvent`.
- **The radar snapshots**, per #1401 (planned): `PresentationFrameInput` gains `radarCount` and `radar`, an array of
  `PresentationRadar` (`tick`, `kind`, `size`, `bytes`) in the order the ticks made them. `kind` is
  `SIM_EVENT_RADAR_UNITS` or `SIM_EVENT_RADAR_MAPPED`, and `bytes` (`size` bytes) is the snapshot record that
  `docs/sim-events.md` defines for that kind. The radar event in the frame's events keeps its place, and its `args[0]`
  is the index of its snapshot in the frame's `radar`. The frame's events are every kind the sim hands over, filtered
  per player as `docs/view.md` says of the events that reach the viewer. The minimap (section 4.6) draws from these
  snapshots only. Tick 0's snapshots (stamped 0) must reach the module in frame 2 exactly, the second of the three loading frames
  with no view (not frame 1, not frame 4): the stored data has the load's minimap pictures there (section 4.6, "At the load"). That timing is
  asked of #1401 in a comment on that issue; until #1401 settles it, it is kit gap 1.
- **The view** (`docs/view.md`): `viewer`, `controller`, `gameType`, `sightOptions`, `endFlags`, `maxUnits`,
  `mapWidth`, `mapHeight`, `gridWidth`, `gridHeight`, `seaLevel`, `players` (`active`, `type`, `side`, `color`,
  `allied`, `watching`, `rank`, `kills`, `losses`, `commanderKills`, `commanderLosses`, `unitsCreated`, `unitCount`,
  the viewer's `metal`, `energy`, capacities, incomes, usages, `shareMetal`, `shareEnergy` and `displayTimer`),
  `units` (every field), `orders`, `blips`, `features`, `projectiles` and `sight`. Each part of
  section 4 says which it reads.
- **The sim events** of the frame: `SIM_EVENT_MESSAGE`, `SIM_EVENT_UNIT_SPEECH`, `SIM_EVENT_FORCES_DESTROYED`,
  `SIM_EVENT_PLAYER_TOOK_LEAD` and `SIM_EVENT_PLAYER_LEFT` (the message log), `SIM_EVENT_SCORE_FLASH` (the score
  panel), and the kinds section 4.4 names for the side panel. The arguments are `docs/sim-events.md`'s.
- **The files**, read through the `files` imports: section 4.2.

### Events

None. The module records no sim event; the kinds it reads are listed above, with their arguments in the kit's
`docs/sim-events.md`.

### Kit gaps

ozgb/byte-tactics-moddable#1402 lists the facts this part depends on that the frame input does not give. Until the
kit closes them, a module that follows this spec differs from the stored logs where they matter; each rule that
needs one says what the module does meanwhile. In short:

| Item | What | Where it matters |
| --- | --- | --- |
| 1 to 5 | the radar snapshots of `SIM_EVENT_RADAR_UNITS` and `SIM_EVENT_RADAR_MAPPED` (the blips, the seen cells, the radar shots and the interceptor stockpiles as each snapshot holds them), which carry an offset into the radar arena and are not in the frame input; #1401 (planned) closes all five with the `radar` array ("What the interface reads"); item 1 stays open until #1401 settles that tick 0's snapshots reach the module in frame 2 exactly | the minimap, every scenario (section 4.6) |
| 6, 7 | a hovered unit's reload state, and the fields of a hovered unit not the viewer's | the bottom panel's change test (section 4.5) |
| 8 | player names | the bottom panel in game type 3, the score panel |
| 9 | queued build counts | the build menu's count texts (section 4.4) |
| 10 | cell occupancy | the build site test (section 4.4) |
| 11 | the build menu's page of a unit after a load | `load-midgame`, `load-targets` |
| 12 | the ref of a unit in a payload | every command (above) |
| 13 | the controller's unit range | `OrdersGroupCommand.h.unit` and `units` (section 4.7) |
| 14 | a unit's bank angle | the hover unit (section 4.7) |
| 15 | other players' capacities | the debug key `=` (section 4.7) |
| 17 | whether a unit not the viewer's is in the air | the order cursor over it (section 4.7) |

Item 16 of the issue, the order cursor's rules, is stated by this spec (section 4.7).

### What else the interface scope needs

The gate's `interface` scope judges, besides this part's items, the `view` and `scroll` records (whose values the
battle spec's view stream, camera follow and shake decide) and the layers of every item, which count the battle
items an interface item overlaps or copies (`docs/presentation-recordings.md`, "scopes.txt"). A module is `equal`
in `interface` only with the battle spec's part in place too.

## 3. State

The module keeps its state in its own memory (`docs/presentation-interface.md`, section 1); nothing of it is in the
state block, and no trace row hashes it. What this part keeps between frames, by section:

| State | Section |
| --- | --- |
| The layer stack: the open layers, their gadgets' states, the focused gadget, the targets the layers made and their save-under copies, the redraw marks | 4.3 |
| The side panel's page of each unit of the viewer, the focus unit, the order mode, the order bits of the selection and the pending refresh | 4.4 |
| The top bar's last drawn record and the frame of each player's last `displayTimer`, the bottom panel's last snapshot, the score panel's slide, flashes and rank copy | 4.5 |
| The minimap's three targets and their pixels, the hot spots, the redraw mark of the screen copy | 4.6 |
| The selection, the control groups' last recall, the hover unit and feature, the cursor mode and its picture, the box in progress, the keys queued for the next frame, the chat line, the message log, the camera's scroll and its pending moves, the last `select` and `scroll` values | 4.1, 4.7 |
| The interface type (0 or 1), set by the console line `+iface` of the match (`docs/ui-log.md`, "Interface type") | 4.7 |

**Between matches.** `Load` sets every part to its start. A match's first frame (`PRESENTATION_MATCH_LOADED`) sets the
parts that section 4 says a match load resets; the others keep their values from the session's earlier match.
(No stored run holds two matches: what a second match keeps (Unrecorded).)

**What the view does not hold.** The selection is the module's: the view clears bit 0x10 and the selection state
bits of `ViewUnit.flags` (`docs/view.md`, "What is not sim"). So are the build menu's page bits (section 4.4, kit gap
11), the camera's scroll, the hover unit, the order mode and the interface type.

## 4. Behaviour

Within one `Frame` call, only the order of the calls is observable: the display calls make the display list in the
order they are made (and only the order of dependent items is judged, `docs/display-log.md`, "Which orders count"),
the sound calls the sound log, the interface calls the UI log, and `Send` the command log.

### 4.1 The frame

This part states, for one `Frame` call, what the module does with the frame's input events and in what order, so that
each record, command and sound lands at the tick where the stored logs have it. Every other part of section 4 says
what its own step does; this one says when.

Words used in this part and in section 4.7:

- **The frame's tick** t is `PresentationFrameInput.tick`; **its view** is `view` (the end of tick t).
- **This frame's events** are `inputs`. The recording gives the events of an `input t` line to the frame whose tick is
  t (`docs/presentation-recordings.md`, "The input events"): `ui-click-select` frame 14 (tick 11) holds the left press
  of `input 11`, frame 15 (tick 12) its release.
- **Held keys**: the module keeps, from `PRESENTATION_INPUT_KEY_DOWN` and `_KEY_UP`, whether Shift (16), Ctrl (17), Alt
  (18), the four arrows (37 to 40) and Space (32) are down, and, from the mouse events, whether each button is down.
  An event's **Shift**, **Ctrl** and **right button** are those held states as they are after that event.
- **The pointer** is the window position of the last mouse event (320 240 before any).
- **Pending keys**: the key codes that this frame's key and character events make (section 4.7, "Key codes") and that
  the gadgets of section 4.3 did not take. They wait for the next frame.

#### The order of one frame

A frame with a view (tick t, `steps` s) does these steps in this order. A frame drawn while no tick runs (`steps` 0)
does them all with s = 0.

1. **The ticks.** For each of the s ticks the frame ran, in order (tick t − s + 1 to t): step the camera once (section
   4.7, "The camera at each tick"), and then call `Scroll` with that tick when the scroll differs from the last
   `Scroll` call. The battle spec's view-stream draws and its `View` calls belong to the same step.
2. **The selection record.** When the selection (the controller's selected units that are live) differs from the
   last `Select` call, call `Select` with it; the host stamps it with t. The first frame with a view calls `Scroll`
   (stamped 1) and `Select` (empty) whatever they hold.
3. **Deselect** the units that are no longer selectable (section 4.7, "What deselects").
4. **The pending keys** of the frame before, one code per frame, oldest first (section 4.7, "The game keys"), against
   this frame's view and the hover unit as the frame before left it. Their `Group` and `Groupsel` calls are stamped t,
   their `Send` events t + 1 and their sounds t. Codes left over stay pending.
5. **The draw** (below), with the cursor picture that the mode had at the end of the frame before.
6. **This frame's events.** The gadgets of section 4.3 see each event first. Then the battle view handles one mouse
   event (section 4.7, "Which mouse event"), against this frame's view: the cursor's ground point, the hover unit, the
   cursor mode, then clicks, boxes and orders. Its `Send` events are stamped t + 1, its sounds t, and the selection it
   changes is the one step 2 of the next frame reports. The key and character events become key codes; the gadgets
   take theirs now (the order characters of section 4.4, `ui-keys`: `s` at tick 50 gives the `Send` stamped 51) and the
   rest become pending.
7. **The cursor line**: `Cursor` with the picture of step 5 and the pointer as it is after this frame's events.

Checked against the stored logs:

| Input | Step | Stored |
| --- | --- | --- |
| `ui-click-select`, release at tick 12 | 6 of frame 15 (tick 12), `Select` in step 2 of frame 16 | `13 select 1` |
| `ui-drag-select`, release at tick 15 | 6 of tick 15 | sound `15 play SelectMultipleUnits`, `16 select 2,3,4` |
| `ui-groups`, right press at tick 71 | 6 of tick 71 | command `72 ORDERS_GROUP_COMMAND` |
| `ui-groups`, Ctrl and `1` at tick 21 | 4 of tick 22 | sound `22 play CREATESQUAD`, `22 group 1 2,3`, commands `23 AI_SET_SQUAD` |
| `ui-groups`, Alt and `1` at tick 61 | 4 of tick 62, `Select` in 2 of tick 63 | `62 groupsel 1 2,3`, `63 select 2,3`, sound `62 play SELECTSQUAD` |
| `ui-keys`, Ctrl and `d` at tick 81 | 4 of tick 82 | command `83 ORDERS_GROUP_COMMAND ... type 38` |
| `ui-debug-keys`, `=` at 45, `]` at 51 | 4 of ticks 46 and 52 | commands `47 PLAYERS_SET_STORE`, `53 UNITS_FORGET_ATTACKER` |
| `ui-scroll-groups`, minimap drag moves at 152 to 154 | 6 of each, `Scroll` in 1 of the next | `153 scroll 1435 189`, `154 ...`, `155 scroll 2563 1088` |
| `ui-scroll-groups`, `n` at tick 210 | 4 of tick 211 sets the target, 1 of tick 212 steps | `212 scroll 2243 768` |
| `ui-click-select`, press at tick 11 | 6 of frame 14 starts a box and sets the normal cursor | frame 14 `cursorselect 384 240`, frame 15 `cursornormal 384 240` |

#### The first frames

- Frames 1 to 3 of a match have no view (tick 0): the load screen is the frontend spec's. Their cursor line is
  `cursor anims/cursors.gaf:cursorhourglass 320 240` (every stored scenario).
- Frame 4 is the first with a view (`matchEvent` `PRESENTATION_MATCH_LOADED`, tick 1). Its step 1 sets the camera to
  the start position (section 4.7, "The start position") and calls `Scroll` with tick 1 (`1 scroll 304 32` in every
  scenario on `The Pass`); step 2 calls `Select` with no units (`1 select -`). Its cursor line is still the hourglass,
  and its step 6 sets the cursor mode to normal.
- From frame 5 on the cursor line shows the mode (`ui-click-select`, frame 5: `cursor anims/cursors.gaf:cursornormal
  320 240`).

#### The draw, by part

Step 5 draws the parts in this order, each only in the frames its own section says it draws (`ui-click-select`,
frame 17; `ui-scroll-groups`, frame 30; `display-chat-dither`, frame 29; `display-debug-overlay`, frame 20;
`ui-dialogs`, frames 14 to 52):

| Part | Target and clip | Spec |
| --- | --- | --- |
| the layers' gadgets, when they redraw (the side panel, a dialog, the chat line) | their `.GUI` targets, the whole target | sections 4.3, 4.4 |
| the minimap's composition | `RADAR FINAL`, `RADAR MAPPED` | section 4.6 |
| the terrain | `screen`, the battle view | the battle spec |
| the top bar | `screen`, the whole screen | section 4.5 |
| the bottom panel | `screen`, the whole screen | section 4.5 |
| the minimap's screen copy and outline | `screen`, the whole screen | section 4.6 |
| the battle's items: features, selection boxes, units, shots, explosions | `screen`, the battle view | the battle spec; section 4.7, "What the selection draws" |
| the hit-point bars and group digits | `screen`, the battle view | section 4.5, "Items over the battle view" |
| the fog | `screen`, the battle view | the battle spec |
| the build ghost or the drag box | `screen`, the battle view | sections 4.4, 4.7 |
| the score panel (game types 2 and 3) | `screen`, the whole screen | section 4.5 |
| the status panel, the network stats | `screen`, the battle view | section 4.5, "Items over the battle view" |
| the messages | `screen`, the battle view | section 4.7, "The messages" |
| the debug text | `screen`, the battle view | section 4.5, "Items over the battle view" |
| the paused title, victory or defeat, the clock, the lag mark | `screen`, the battle view | sections 4.5, 4.8.1 |
| the layers' copies to the screen: the side panel, the dialogs, the chat line | `screen`, the whole screen | sections 4.3, 4.4, 4.8 |
| the options light bar | `screen`, the whole screen | section 4.8.3 |
| the cursor line | | step 7 |

### 4.2 Files, colours and words

**Files.** Every name is looked up through the `files` imports, case-insensitively, as the files service finds it
(`docs/files-gate.md`), loose files over the archives. This part reads:

| File | Read for | Section |
| --- | --- | --- |
| `guis/<name>.gui` | the layers: the side panel's pages, the menus | 4.3.1, 4.4.1 |
| `anims/<layer>.gaf`, `anims/commongui.gaf`, `anims/hattfont12.gaf`, `anims/hattfont11.gaf` | the gadgets' pictures and the GAF fonts | 4.3.2 |
| `fonts/<font>.fnt` | the side's panel font (`console` in the stock data) and `comix`: the width of a `text` item's string | 4.5 |
| `gamedata/sidedata.tdf` | the side data | 4.5 |
| `anims/<intgaf>.gaf` | the panel tiles | 4.5 |
| `textures/logos.gaf` | the players' logos | 4.5 |
| `anims/cursors.gaf` | the cursor pictures | 4.7 |
| `anims/fx.gaf` | the minimap's blips | 4.6 |
| `maps/<map>.tnt` | the minimap's picture and the ground's heights | 4.6, 4.7 |
| `palettes/PALETTE.PAL`, `palettes/PALETTE.ALP`, `palettes/guipal.pal` | the palette, its blend table and the colour table | 4.3.2, 4.6 |
| `units/<unit>.fbi`, `download/*.tdf`, `weapons/*.tdf`, `features/**/*.tdf` | the loaded definitions the view names by index (`docs/view.md`, "Loaded data") | 4.4, 4.5, 4.7 |

The byte layouts of these formats are not this spec's: a module reads them as the game data holds them. A picture is named in an item by its GAF file, entry and frame
(`docs/display-log.md`, "Names"), and its rectangle is the frame's size placed by the frame's own offsets, so the
module reads each frame's width, height and offsets from the GAF file.

**The colour table.** The colours the interface names by number, "colour n" below, are the entries `C[n]` of the
colour table of section 4.3.2. In the stored battle palette: `C[0]` 0, `C[4]` 213, `C[10]` 233, `C[12]` 211, `C[14]` 194,
`C[15]` 255. A colour given as a plain palette index (the bottom panel's 83) is that index.

**The text of a `text` item.** Its fields are the font, the fore colour, the back colour, the key colour, the position
and the string; the back and key colours of every `text` item of this part are 254 (the text key colour). The area is
the string's box, which the host computes from the font; a string whose box is not inside the clip is not drawn
(`docs/display-log.md`, "Kinds"). Where a rule centres or right-aligns a string it uses the string's width in its
font: the sum of the widths of its characters' glyphs in the `.fnt` file.

### 4.3 The widget kit

Every panel of the interface is a **layer** built from a `.GUI` file: the side panels (`ARMMAIN2.GUI`, the build
menus such as `ARMLAB1.GUI`, `ARMGEN.GUI`), the in-battle dialogs (`ARMOPT.GUI`, `EXITMENU.GUI`, `YESORNO.GUI`,
`TABMENU.GUI`, `SHARE.GUI`, `TALK.GUI`) and the frontend menus. This section states the kit: how a layer is read,
laid out, drawn into its own target, blitted to `screen`, and driven by the input. What a particular layer does
when a gadget is selected (its sounds, its commands, which layer it opens, which texts and states it sets) is the
**layer's handler**, stated by the section that owns that layer. The kit itself makes no sound call, no `Send`
and no interface call, and reads no field of the view.

Words used in this section:

- A **gadget** is one record of a `.GUI` file. Gadget 0 is the **panel**; the others are numbered 1, 2, ... in
  file order (their **index**). "Before" and "after" between gadgets mean lower and higher index.
- The **gadget rectangle** G of a gadget is from (x, y) to (x + w - 1, y + h - 1), both corners included, in the
  layer's own pixels; for the panel it is (0, 0) to (w - 1, h - 1). An item drawn over a rectangle has the area
  `left top right+1 bottom+1`.
- Colour k is `C[k]`, entry k of the **colour table** (section 4.3.2).
- LH is the **line height** of the current font (section 4.3.2).
- A layer **is dirty** when its target has changed since it was last blitted to `screen`.
- The **changed flag** is one flag of the kit: when set, the top layer is redrawn in full at the start of the
  next update (section 4.3.13).
- **Key commands** is one flag of the kit: when on, the keyboard moves between gadgets and the current gadget wears
  the selection box. It is off in battle until a dialog's opener turns it on, and the dialogs' close turns it off
  (sections 4.4 and 4.8 say when).
- Each layer has a **keyboard mode** (off when opened; the opener may turn it on), a **current gadget** (the one
  the keyboard acts on, or none), and the kit has one **focus** (the gadget that took the last button-down, or the
  text input being typed into, or none), one **hot** gadget (the gadget just selected, or none) and one **hover**
  gadget.

#### 4.3.1 The .GUI file

A `.GUI` file is read from `guis/<name>.GUI` (the extension is forced to `GUI`) as a TDF. Each top-level section is
one gadget, in file order, whatever the section names; the first is the panel. A layer holds at most 200 gadgets
after the panel. The number of gadgets is the number of sections minus one (the panel's `totalgadgets` key is not
used). Within a section, the keys below `[COMMON]` are common to every kind; the kind's own keys are in the
section itself. A missing key reads as 0 or the empty string. Every text key (`help`, `text`) is passed through
the language translation table when read.

Common keys:

| Key | Meaning |
| --- | --- |
| `id` | the gadget's **kind** (table below) |
| `assoc` | the gadget's **group**: buttons of one group are a radio group; a list, its slider and its text input are linked by their group |
| `name` | up to 16 characters; gadgets are found by name comparing the first 16 characters, case-sensitive |
| `xpos`, `ypos` | position; for the panel, its screen position (section 4.3.3); for the others, relative to the panel's top left |
| `width`, `height` | size |
| `attribs` | bits per kind (below) |
| `colorf`, `colorb` | two colour numbers, used per kind (16 bits each) |
| `fontnumber` | n selects the n-th (from 0, in file order) gadget of kind 7 as the gadget's FNT font; none: the default font |
| `active` | 0: the gadget is not drawn and not hit-tested |
| `commonattribs`, `texturenumber`, `gaffile` | `gaffile` bit 0: the gadget's pictures come from `anims/<name>_gadget.gaf`, entry `<name>`; the other two do not change what the kit draws |
| `help` | help text (section 4.3.13, "Help text") |

Kinds and their own keys:

| `id` | Kind | Own keys |
| --- | --- | --- |
| 0 | panel | `panel` (the background entry's name), `crdefault` (the gadget Enter selects), `escdefault` (the gadget Escape selects), `defaultfocus` (the first current gadget); a `[VERSION]` section is ignored |
| 1 | button | `status` (pressed state), `text` (stage strings separated by `|` when `stages`), `quickkey` (a letter: that character; otherwise a number, taken as a character code), `grayedout` (bit 0), `stages` (number of stages; 0 for a plain button) |
| 2 | list box | `itemheight` (the row step; 0: LH + 1) |
| 3 | text input | `maxchars` (above 128 reads as 128, and is then limited to 127), `text` |
| 4 | slider | `range`, `knobpos`, `knobsize`, `thick`, `text` (`range` and `knobsize` are kept where layout does not set them, section 4.3.8; `knobpos` and `thick` are not used) |
| 5 | label | `text` (up to 127 characters), `link` (the name of the gadget the label selects) |
| 6 | hot spot | `hotornot` (bit 0: clickable) |
| 7 | font | `filename`: the FNT font `fonts/<filename>.FNT` |
| 8 | surface | `filename` (nothing drawn) |
| 10 | line | `nuttin` (ignored) |
| 11 | sub-panel | none (a background like the panel's) |
| 12 | picture | none (the picture is found by the gadget's name) |
| 13 | progress bar | none (set by the layer's handler) |

Bits of `attribs` the kit reads:

| Kind | Bits |
| --- | --- |
| button | 1 text left, 2 text centred, 4 text right, 0x20 text centred at the bottom, 8 flip on release, 0x10 radio, 0x40 toggle, 0x80 check box, 0x100 cycle, 0x400 skipped by the keyboard, 0x800 and 0x1000 slider end (more, less), 0x2000 repeats while held, 0x4000 single-stage stage button, 0x8000 small font, 0x10000 no quick key |
| list box | 1, 2, 4 row text left, centred, right; 0x10 text rows; 0x20 and 0x80 picture rows; 0x40 a click selects; 0x100 grayed; 0x200 a double click selects |
| text input | 1 filled background; 2 only letters, digits, `_`, space and `'` |
| slider | 1 the knob's hit rectangle is horizontal; 4 value text; 8 value text is knob + 1; 0x10 disabled |
| label | 1 width shrinks to the text; 2 centred; 4 right; 8 shadow (FNT only); 0x10 not clickable unless it has a hot key |
| line | 1 horizontal, 2 vertical, 4 diagonal |

#### 4.3.2 Fonts, pictures and colours

**GAF fonts.** The kit has two GAF fonts: the **large font** `anims/hattfont12.gaf` and the **small font**
`anims/hattfont11.gaf`, each the file's first entry (`Haettenschweiler (120)`); the glyph of character code c is
frame c. When the kit loads a font it lowers every frame's y offset by the height of frame 73 (`I`) of that font;
x offsets are kept. The display list therefore names glyphs with those offsets
(`anims/hattfont12.gaf:Haettenschweiler%20(120):82:0,-1`, `...:101:0,-3`; `ui-dialogs`, frame 29). The large font
is the **current font**, except while a label, a progress bar or a button with `attribs` 0x8000 is drawn or
measured: then the small font. LH = height of frame 73 of the current font + 2 (14 for the large font: `ui-dialogs`,
frame 29, example 7.1). The width of a string is the sum of its glyphs' widths (a character without a frame counts 0).

**Drawing a string** at (x, y) with an optional width limit M and a light row R (0 for none): for each byte in
turn, a byte below 32 is skipped; a byte without a glyph is skipped; if there is a limit and the glyph is wider than
M, the string stops; a byte other than space draws its glyph as `sprite` with its origin at (x, y), or as `sprite_lit`
with row R when R is not 0; with a limit, M decreases by the glyph's width and the string stops when M becomes
negative; x increases by the glyph's width. **Wrapped text** (labels and tall list rows) breaks at spaces and
carriage returns: a line ends at the last break before the word that makes it wider than M; each line is drawn as
above, the next one LH + 2 lower, until the height given is used up. (The FNT fonts of kind 7 draw `text` items
instead, only where a rule below says FNT (Unrecorded).)

**Where a gadget's pictures come from.** A name is looked up, case-insensitively, in this order: the gadget's own
GAF when `gaffile` bit 0 is set (section 4.3.1); the **panel archive** `anims/<layer name without extension>.gaf`
(`anims/armlab1.gaf`, `anims/armopt.gaf`, `anims/talk.gaf`); the **common archive** `anims/commongui.gaf`.

**The colour table.** When the game sets the palette of a screen (the frontend's start, the battle's loading
screen), the kit makes `C[0..255]`: for each entry i of `palettes/guipal.pal` (256 entries of red, green, blue and a
fourth byte), `C[i]` is the index j of the current palette that makes |r_i - R_j| + |g_i - G_j| + |b_i - B_j|
least, the lowest j on a tie. In the stored battle palette `C[0]` = 0, `C[2]` = 2, `C[9]` = 9 (`ui-dialogs`,
frame 96; `ui-share-chat`, frame 54).

#### 4.3.3 Opening a layer

The opener (the owning section) names a file and chooses any of these **open modes**:

| Mode | Effect |
| --- | --- |
| dim | the layer below is darkened first, and redrawn when this one closes |
| no save-under | no save-under target |
| no background | the panel's background is not drawn |
| centred | the panel is centred on the screen |
| view-centred | the panel is centred in the battle view: x = (screen width - 128 - w) / 2 + 128, y = (screen height - h) / 2 |
| merge | the file's gadgets join the top layer instead of a new layer (section 4.3.3, "Merging") |
| deferred | nothing is laid out or drawn yet |

Opening, in this order, all in the frame of the call:

1. Dim: if there is a layer, `fade <its target> 0 0 w h -24` over its whole target, and it is dirty
   (`ui-dialogs`, frame 29; `display-tab-menu`, frame 14; `ui-share-chat`, frames 19 and 54). Without a layer the
   whole `screen` is faded by -24 (Unrecorded).
2. The new layer goes on top of the **layer stack** and is dirty. Its keyboard mode is off. The focus is cleared.
3. The layer's **name** is the given file name without any directory, at most 16 characters, as given (for
   example `ARMLAB1.GUI`). The name compares case-insensitively when the owning sections ask "is the top layer X".
4. Unless deferred, the layer is laid out and given a **full draw** (section 4.3.5). During this draw the new
   layer's current gadget is the panel itself, so when key commands are already on, the selection box is drawn
   around the panel: six `outline_lit` items over the whole target (`ui-dialogs`, frame 96: `outline_lit
   EXITMENU.GUI 0 0 150 155 -1 -1 150 155 31` down to `-6 -6 155 160 6`; frame 108, `YESORNO.GUI`).
5. The **Enter gadget** is the `crdefault` gadget, or, when that key is empty, the first button whose name begins
   with `OK` or `NEXT`; the **Escape gadget** is the `escdefault` gadget, or the first button whose name begins with
   `PREV` or `Cancel` (both prefixes compared case-insensitively).
6. The current gadget is the `defaultfocus` gadget (none when no gadget has that name); when the key is empty, it is
   the gadget the keyboard's "next" step (section 4.3.10) reaches from the panel itself. The hot gadget is cleared.
   `ui-dialogs`, frame 29: `ARMOPT.GUI` at y 128 starts on its lowest button (y 291), the first one below the panel's
   own position; `display-tab-menu`, frame 14: `TABMENU.GUI` at y 447 wraps to its first button.
7. A file whose only gadget is a text input: that input becomes current and has the focus, its caret at the end of
   its text, and the key queue is emptied.

The opener then usually sets texts and states and asks for a **redraw** (section 4.3.5), which draws the whole
layer a second time in the same frame: `ui-build-menu`, frame 16 (`ARMLAB1.GUI` drawn twice: the second pass shows
`ARMBUILD:1` and the grayed order buttons), `ui-dialogs`, frame 29, `display-tab-menu`, frame 14.

**Position.** The panel's `xpos`, `ypos` are its screen position, settled in this order. First, `xpos` -1 (or the
centred mode) centres it: x = (screen width - w) / 2, y = (screen height - h) / 2; `xpos` -2 (or view-centred) as in
the table. Divisions round toward zero. Second, if x + w is beyond the screen width, x = (screen width - w) / 2; if
y + h is beyond the screen height, y = (screen height - h) / 2. Third, during layout, a `ypos` that is still negative
counts from the bottom: y = ypos + screen height (`ypos` -352 gives 128 on a 480-high screen: `ui-build-menu`, frame
16). So a panel with `ypos` -10 and height 100 ends at y 470, not re-centred (Unrecorded). A panel larger than the
screen is not drawn (Unrecorded).

**Layout of each gadget** (part of a full draw, in index order, the panel first):

- Panel and sub-panel: the **background entry** is the panel's `panel` name looked up in the panel archive, then the
  common archive; when neither has it, `BackTile` of the common archive with every frame's offsets set to 0 (named
  `anims/commongui.gaf:BackTile:<n>:0,0`).
- Button (not a slider end button and without `gaffile`): its quick key is chosen (section 4.3.11). Its entry is its
  name looked up in the panel archive, then the common archive; failing both, a **generic entry** of the common
  archive: `CHECKBOX` with `attribs` 0x80; with stages, `stagebuttn<min(stages, 4)>`, except that a button whose text
  is exactly `Off|On`, or whose `stages` is 1, or that has `attribs` 0x4000, takes `stagebuttn1`, gets 2 stages and
  `attribs` 0x4000; otherwise `BUTTONS0`. A generic entry has every frame's offsets set to 0, and the button's **frame
  base** is the first of frames 0, 4, 8, ... that makes |h - frame height| + |w - frame width| least (otherwise the
  base is 0). The button's width and height become those of its base frame. A stage button's text is cut at each `|`
  into its stage strings, each translated, and its `attribs` become 1 (plus 0x4000 when it had it).
- Slider: section 4.3.8.
- Text input: its `maxchars` is at most 127 and its text is emptied (the opener sets it).
- List box: all list boxes of one group take the largest row step among them.
- Picture: frame 0 of the entry with the gadget's name, panel archive first.
- Label: a label with an empty `link` gets `attribs` 0x10; otherwise its hot key is chosen (section 4.3.11).
- Font: the FNT file is loaded.

**Merging.** With the merge mode the file's gadgets are added after the top layer's gadgets and the file's panel is
dropped. If the top layer has a gadget named `PANEL`, that gadget becomes inactive, the layer loses its save-under,
and each new gadget moves by dx = (PANEL width - new panel width) / 2 + PANEL x and dy likewise with heights and y;
otherwise each moves by the new panel's `xpos`, `ypos`. The layer takes the new file's name, keeps only the dim mode
of the merging call (a no-background mode the layer was opened with is dropped, so its later redraws draw the
background), and (unless deferred) is laid out and given a full draw again, with new targets (`ui-dialogs`, frame 36,
`SPEEDSRT.GUI`; frame 37, a changed-flag redraw that starts with the `BackTile` tiling though `PREFS.GUI` was opened
without background).

#### 4.3.4 Closing a layer

Closing the top layer, in this order: the hot gadget, the focus and the hover are cleared; the owning section's
close rule for that layer applies; with a save-under, `blit screen x y x+w y+h SAVE%20UNDER x y` (its pixels back where the
panel was, the clip being the whole screen) and the save-under is freed; the layer's target is freed; the layer
leaves the stack; the new top layer, if any, is dirty, and if the closed layer was opened with dim, the new top
layer is redrawn with its background (section 4.3.5), which removes its fade (`ui-scroll-groups`, frame 36; `ui-dialogs`, frames 49 and
104).

**Popping to the main layout.** The battle's "back to the side panel" closes layers from the top until the top
layer is the side's main layout (`<prefix>MAIN2.GUI`) or the stack is empty; section 4.4.2 says when.

#### 4.3.5 The targets and the draws

Each layer has a target with its name and the panel's size, blitted to `screen` at the panel's position, and,
unless it has the no-save-under mode, a target `SAVE UNDER` of the same size. Names that collide follow
`docs/display-log.md` ("Names": `SAVE%20UNDER#2` while an older one lives).

**A full draw** (on opening):

1. Every queued key is dropped.
2. Every gadget is laid out (section 4.3.3).
3. `TargetCreate` of the layer's target, then `blit <layer> 0 0 w h screen -x -y`: the screen's pixels under the
   panel become the target's first contents (`ui-build-menu`, frame 16: `blit ARMLAB1.GUI 0 0 128 352 screen 0 -128`).
4. Unless no save-under: `TargetCreate` of `SAVE UNDER`, then `blit SAVE%20UNDER 0 0 w h <layer> 0 0`. (The battle's
   side panels have no save-under.)
5. Steps 1 to 3 of a redraw.

**A redraw**, on the existing target:

1. The background (section 4.3.6). The layer's no-background mode leaves it out only in the full draw of opening
   and in the changed-flag redraw of section 4.3.13 (step 5); the redraws that the owning sections ask for, and the
   one a dim layer's close asks of the new top layer, draw it whatever the layer's mode, unless the asking section
   says "without its background".
2. Every active gadget, in index order, as its kind's rule states: sub-panel, picture, button, list box, text input,
   slider, label, hot spot, progress bar, line (a line only in a full draw); panels, fonts and surfaces draw
   nothing. In a full draw, list boxes also start at row 0 with row 0 selected and have their height cut to a
   multiple of LH + 2 (h - (h mod (LH + 2))); sliders start with the knob at 0.
3. The selection box (section 4.3.10) when there is a current gadget and key commands are on.

**Blitting the layers** happens once each frame, after the battle view and the panels, with the clip set to the
whole screen. The layers are taken from the bottom of the stack to the top; each one that qualifies is drawn by
`blit screen x y x+w y+h <layer> x y` and is then no longer dirty. In battle a layer qualifies when it is dirty or
its rectangle (x, y)-(x + w - 1, y + h - 1) overlaps the battle view (128, 32)-(639, 447), both included; in the
frontend only when it is dirty. So a side panel is blitted only in frames that drew on it (`ui-build-menu`, frames
16, 25, 26, 27, none in frame 28), and a dialog over the view every frame (`display-tab-menu`, frames 14 to 23;
`ui-share-chat`, frames 19 to 31). A layer becomes dirty when it opens, when it becomes the top layer, when it is
dimmed, when a button, picture, list box or slider bar is drawn on it, and at every update while a text input on it
has the focus (key or no key).

#### 4.3.6 The background

With background entry E and the rectangle of the panel (origin (0, 0), w by h) or of a sub-panel (G):

- E has more than one frame: it is a **nine-part tiling**. With tile size tw by th (frame 0), rows start at yoff = 0
  and step by th while yoff < h; a row uses frame base 0 when yoff = 0, else 3 when yoff <= h - th, else 6; if
  yoff + th > h, the row is drawn at yoff = h - th (so a panel lower than a tile draws its single row above its top
  edge). Columns step by tw from 0 while x < w: when x + tw >= w the column is drawn at x = w - tw with frame offset
  2, else with offset 1, or 0 for x = 0. Each tile is a `sprite` with its origin at the rectangle's corner plus
  (x, yoff). `ui-dialogs`, frame 29 (128 by 352: rows at 0, 64, 128, 192, 256 and 288 with bases 0, 3, 3, 3, 3, 6;
  columns at 0 and 64 with offsets 0 and 2); `display-tab-menu`, frame 14 (510 by 33: one row at y -31);
  `ui-share-chat`, frame 20 (233 wide: columns at 0, 64, 128, 169).
- E has one frame: `sprite` of frame 0 with its origin at (0, 0) of the layer, for a sub-panel too (QW1).
  `ui-build-menu`, frame 16: `sprite ARMLAB1.GUI 0 0 128 352 anims/commongui.gaf:ARMPAN:0 0 0`.
- No E: the common archive's `Listbox` entry, drawn by the two rules above over the rectangle grown by 3 on each
  side (a one-frame `Listbox` at the layer's (0, 0)); without a common archive, or without a `Listbox` entry in it,
  nothing is drawn (Unrecorded).

#### 4.3.7 Buttons

**The picture.** With entry P (frame count n), base B, status S (0 released, else pressed), stage index K and stage
count N:

| State | Frame | Then |
| --- | --- | --- |
| grayed, `attribs` 0x100 | n - 1 | |
| grayed, N > 0 | K | gray border |
| grayed, slider end button | B | gray border |
| grayed, otherwise | B + min(n - 1, S + 2) | gray border, except a check box |
| not grayed, S not 0 and n > N | n - 2 when N > 0, else B + S | |
| not grayed, otherwise | K when N > 0, else B | |

The frame is drawn as `sprite` with its top left corner at the gadget's (x, y), whatever the frame's offsets (the
item's origin is (x + x offset, y + y offset)): `ui-build-menu`, frame 16, `sprite ARMLAB1.GUI 0 27 64 91
anims/armlab1.gaf:ARMCK:0 281 198`. A button whose flash level is not 0 draws `sprite_lit` with that row instead
(Unrecorded; the flash level is 0 after layout and falls by 2, to 0, at each update on which the menu clock has
moved). A button without a picture draws `fill` G and a bevel border (section 4.3.12): grayed, fill C[19], light
C[0], dark C[19]; pressed, fill C[20], light C[0], dark C[17]; released, the same colours with dark first
(Unrecorded).

**The text.** Its width W is that of the button's text up to its first stage separator (for a stage button, stage
0's string, whatever stage is shown); while W > w - 6 the button's text loses its last character, for good (QW2).
The string drawn is the current stage's for a stage button. A pressed button moves its text one pixel right and one
down (t = 1, f = 1; otherwise both 0): `ui-dialogs`, frame 96 (the pressed `Exit` at 49, 240 against 48, 239);
`ui-build-menu`, frame 35. With `top`, `bottom`, `left`, `right` the corners of G:

```text
y = floor((bottom - LH - top) / 2) + f + top
attribs 1:    x = left + 3 + t
attribs 4:    x = max(left, right - W - 3)
attribs 2:    x = floor((right - W - left) / 2) + t + left + 1
attribs 0x20: x as attribs 2, and y = bottom - 4 - LH + f
```

(floor here for non-negative operands; a negative difference divides toward zero.) The width limit is w. Without
any of these bits the button has no text. A centred button (2) that has a quick key, is not grayed and has the key
character in its string (first occurrence, case-sensitive) draws the part before it, the key character, then a
`line` from (xk, y + LH - 1) to (xk2 - 1, y + LH - 1), where xk and xk2 are the key character's left and right
edges, in C[0] when pressed else C[2], then the rest (`ui-dialogs`, frame 29: `line ARMOPT.GUI 40 312 47 313 40 312 46
312 2` under the R of `Resume`). A bottom-text button (0x20) with its quick key in the string draws the same three
parts without the line: the key character in C[10], at the text's start plus the width of the button's stored text
from its first character (for a stage button, stage 0's string, not the shown stage's), and the part after it in
C[the button's flash level] even when pressed; and its stored text is cut at the key character for good: later draws
find only the part before it, with no key in it (QW9; Unrecorded, no stored bottom-text button has a quick key in its
text). `ui-build-menu`, frame 27: the text `+1` of `ARMPW` (G 64..127 by 27..90) at (90, 72).

**The gray border**, after the text: `gray` over G, then `fade` G -20 (`ui-build-menu`, frame 16: `gray ARMLAB1.GUI 64
155 128 219`, `fade ARMLAB1.GUI 64 155 128 219 -20`).

**Pressing.** In the frame that handles a mouse button-down (left or right) inside G of a button that is not
grayed, the button takes the focus. While it has the focus, by type:

| Type | While a button is held | On release |
| --- | --- | --- |
| plain | pressed when the pointer is inside G, released when outside, drawn on each change | released, the other pressed buttons of its group released and drawn; inside G (and not a slider end): a stage button's stage advances (wrapping to 0), the button is drawn and **selected**; outside: drawn |
| radio (0x10) | unchanged | inside: pressed, the other pressed buttons of its group released and drawn, drawn, selected; outside: back to its state at the press, drawn |
| toggle (0x40) | pressed when inside, released when outside, drawn on each change | inside: the opposite of its state at the press, group released, drawn, selected; outside: back to its state at the press, drawn |
| flip (8) | | inside: status 0 and 1 swap, group released, drawn, selected |
| cycle (0x100) | on a left button-down inside (a right one does not step it): status steps to the next frame (n - 1 wraps to 0), group released, drawn, selected | |

The focus is cleared on release. `ui-build-menu`: frame 25 shows `ARMPW:1` (button-down), frame 26 `ARMPW:0` (the
release, which selects it; section 4.4.5 plays `ADDBUILD` and keeps the layer), frame 27 the redraw section 4.4.5 asks for;
the same with right clicks at frames 54 to 56 and 65 to 67.

A slider end button (both ends carry `attribs` 0x2000), while pressed and held, moves its slider's knob by one (more
or less, kept within 0 to range - 1), redraws the slider bar and its linked gadgets, and runs the slider's change
rule (so the texts the owning section ties to the slider follow); the first step comes on the press, then 15 menu
clock steps pass, then one step on each update on which the clock has moved (Unrecorded).

#### 4.3.8 Sliders

**Layout.** The `SLIDERS` entry is taken from the panel archive, else the common archive. Only an entry found in
the common archive has its frames' offsets set to 0, sets the style s (10 when w > h, horizontal; else 0) and sets
the slider's size: a slider with w < h takes frame s's width, any other (a square one too, which has style 0)
takes frame s's height. An entry found in the panel
archive keeps its offsets, the style stays 0 and the size is unchanged (Unrecorded; the stored layers use the common
archive). With either entry, two buttons are added after every gadget of the file, in the slider's group and
activity: the **less end** at the slider's (x, y) with frame s + 6, and the **more end** with frame s + 8, each the
size of its frame, both skipped by the keyboard. With w6 the width and h6 the height of frame s + 6: when w > h the
more end is at x = slider x - (w6 - slider w), the slider moves to x + w6 and narrows by 2 w6, its knob size becomes
the width of frame s + 5 and its range w - knob - 4; otherwise the more end is at y = slider y - (h6 - slider h) and
the slider's x, the slider moves to y + h6 and shortens by 2 h6, and its knob size and range stay the file's
`knobsize` and `range` (Unrecorded). Without `SLIDERS` the range is max(w, h) - 6 and the knob size is the file's.

**The bar** (horizontal, with pictures; limit = x + w - 1): frame s at (x, y); frame s + 1 from x + width(s) on, while
the next tile's right edge stays within the limit; frame s + 2 at (limit - width(s + 2) + 1, y); the knob frame s + 3
at x = min(knob + x + 3, limit - width(s + 3) - 2), y = y + floor(height(s + 2) / 2) - floor(height(s + 3) / 2); all as
`sprite` with their origin at those points. The end buttons are drawn as buttons, after the file's gadgets.
`ui-share-chat`, frame 20: frame 10 at 58, frame 11 at 74, 90, 106, 122, 138, frame 12 at 144, the knob (13) at 61,
191, the ends `SLIDERS:16` at 49 and `SLIDERS:18` at 160. A vertical bar stacks frames s, s + 1, s + 2 downward and
draws the knob from frames s + 3 (top), s + 4 (repeated) and s + 5 (bottom) (Unrecorded). A disabled slider
(`attribs` 0x10, or locked by its layer) adds `gray` and `fade` -20 over G. Value text (`attribs` 4) is FNT text at
(x + w + 2, y + 4) (Unrecorded).

**Knob size from the list** of its group (when redrawn by the list): for text rows with V = floor((list h - 2) /
max(row step, LH + 1)) visible rows of `rows`, knob = trunc(V / rows * (h - 3)) in double precision, at least 10, and
range = 0 when rows <= V, else h - knob - 3 (Unrecorded).

**Dragging.** In the frame that handles a button-down inside the slider, it takes the focus; inside the knob's
rectangle a drag starts. The knob's rectangle is, with `attribs` 1, (x + knob + 1, y + 1) to (x + knob + 1 + knob size,
y + h - 1), else (x + 1, y + knob + 2) to (x + w - 1, y + knob + 2 + knob size) (QW3). While dragging, the knob is its
value at the press plus the pointer's move along x (`attribs` 1) or y; while held outside the knob, it steps by one
toward the pointer each update. The knob is kept within 0 to range - 1; each change redraws the bar and the linked
list (its first row becomes trunc((list rows - floor(list h / step)) * knob / (range - 1)), in double precision). The
release clears the focus and the drag. (Unrecorded)

#### 4.3.9 Lists, text inputs, labels, hot spots, pictures, progress bars, lines

**List box.** Row step S (`itemheight`, or LH + 1; text lists at least LH + 1). The background is the common
archive's `LISTBOX` nine-part tiling (section 4.3.6) over G grown by 3 (unless the layer has no background)
(`ui-share-chat`, frame 20: tiles from 36, 56 for a list at 39, 59). Text rows from the first shown row F: row n (from
0) has the rectangle (left + 2, top + 2 + n S) to (left + w, top + 2 + n S + S); its string is drawn at the rectangle's
top, x by `attribs` (1: its left; 4: right - W; 2: max(left, floor((left + right - W) / 2))), wrapped when S > LH + 6.
A row whose string starts with `&G` is drawn without those two characters and then faded by -19, -20, -21 and -22
over its rectangle. The selected row (unless the list is grayed) is faded by +30 over its rectangle after its text:
`ui-share-chat`, frame 20, `fade SHARE.GUI 41 61 173 77 30`. Rows are drawn while at least LH of the height remains and
rows remain. Picture rows draw each row's picture as a `quad` onto the row (Unrecorded).

A button-down inside the list's hit rectangle (G with its top 2 lower and its bottom 3 higher) gives it the focus;
while it has the focus, a pointer inside makes it current and selects row floor((py - top - 2) / S) + F (kept within
the shown rows and the row count; a `&G` row is refused when `attribs` 0x200), copies the selection to the other
lists of its group, and redraws the list if the selection changed; with `attribs` 0x40 the list is selected, else
the changed flag is set. Held above or below the list, it scrolls one row each 2 milliseconds of the host clock. A
double click on a row with `attribs` 0x200 selects the list. The keys Up and Down move the selection by one row,
scrolling to keep it shown. (Unrecorded, except the click of `ui-share-chat` at tick 21 on row 0.)

**Text input.** With `attribs` 1, `fill` G in C[0] (`ui-share-chat`, frame 54: `fill TALK.GUI 16 7 366 26 0`); else,
on a layer that has a backing picture (a frontend menu's), that picture's rectangle G is copied under the input, and
otherwise the `Listbox` tiling around G (Unrecorded). The text is drawn at (left, top + 3) with the limit w - 1 and light row
equal to its **flash level** (its `colorf`; the selection box sets it to 30 or 0): `ui-share-chat`, frame 57,
`sprite_lit TALK.GUI ... 15`. With the focus, the caret is a `line` from (left + width of the text before the caret,
top + 3) to the same x at top + 3 + LH, in C[9] (`ui-share-chat`, frames 54, 57, 58). In the frame that handles a
button-down inside, the input becomes current and focused, the caret at the end of its text, and the key queue is
emptied. While it has the focus, each key of that frame: Home caret to 0; End caret to the end; Backspace deletes
before the caret; Left and Right move the caret; Delete deletes at the caret; Insert pastes the host's clipboard text
(at most maxchars - 1 characters, then cut from the end while wider than w); a character from 32 to 127 is inserted
at the caret when the text is shorter than maxchars, the character is allowed (`attribs` 2), and the text with it is
at most w - 4 wide. When the last key the input takes in that update is Enter, it clears the focus and selects the
input; when it is Escape, it clears the focus, empties the text and selects it; in that update the layer is not made
dirty. Any key redraws the input. While the input has the focus its layer is dirty at every update but that one (every update in which it has the
focus and the last key it takes is neither Enter nor Escape), key or no key. `ui-share-chat`: each typed character shows in
the next frame (frames 57, 58), Enter at tick 58.

**Label.** In the small font. If x is -1, x becomes floor((panel w - W) / 2) for good. With `colorb` not 0, `fill` G
in C[`colorb`] first. The text's x: `attribs` 4, left + w - W; 2, left + floor(w / 2) - floor(W / 2); else left; y =
top. When h - 1 > 2 LH (that is, h > 2 LH + 1) the text is wrapped within w by h; else one line with the limit w; the light row is `colorf`
(`ui-share-chat`, frame 20: labels as `sprite` from `hattfont11`). A grayed label adds `gray` and `fade` -20 over G;
otherwise, with its hot key in the text, a `line` in C[2] under the key character, measured from G's left edge (QW4)
(Unrecorded). In the frame that handles a release inside a label that had the button-down, or a key equal to its hot
key (either case; only while debug mode is off and no text input has the focus unless Alt is held, and a matching
key is removed from the queue as for a quick key, QW8), the label is **clicked**: its link gadget, if a button that is
active and not grayed, advances its stage, is drawn and is selected; an active gadget of another kind, grayed or not,
becomes current (a text input also focused) and is selected, except a locked slider, for which the click does
nothing; an inactive link, or a grayed button link, does nothing; a label without a
link is selected itself (Unrecorded).

**Hot spot.** Its picture (set by the layer's handler) is drawn as a `quad` of the picture's (1, 1)-(pw - 1, ph - 1)
onto G's corners, or a compressed picture as a `sprite` at G; without one, `fill` G C[7]. A clickable hot spot is
selected by a release inside it after a button-down inside it, tested with screen coordinates (QW5) (Unrecorded).

**Picture.** Frame 0 of its entry, `sprite` with its top left at (x, y) (`ui-dialogs`, frame 29, `anims/armopt.gaf:OPTBG:0
320 240` over 0 0 128 352; `ui-share-chat`, frame 54, `anims/talk.gaf:console:0 321 240`), `sprite_lit` while it
flashes; grayed, then `fade` G -28. Dirty.

**Progress bar** (Unrecorded): a filled bevel box over (x, y)-(x + w, y + h), its inside shrunk by 2 filled with
`colorb`, then (x + 2, y + 2)-(x + 2 + trunc(value / total * (w - 4)), y + h - 2) filled with `colorf` (double precision);
an optional value text centred, small font.

**Line** (Unrecorded): on a full draw only, a `line` on G's top edge (`attribs` 1), left edge (2) or diagonal (4), in
C[`colorf`].

#### 4.3.10 The keyboard: navigation, commands, selection box

**Eligible gadgets**: active, without `attribs` 0x400, of kind button, list, text input, slider or hot spot, and not
a grayed button, a locked slider, a vertical slider (w < h) or a grayed list. Each gadget's **column** is, in index
order, the column of the first earlier gadget whose column is within 9 of its x, else its own x; the search through
earlier gadgets stops at a column of 0 (QW6). Keys: row-major x + 5000 y, column-major y + 5000 column. "Next" (and
Right) picks the eligible gadget with the least row-major key above the current gadget's, adding 25,000,000 to keys
not above it (so it wraps); "previous" (and Left) the greatest below, subtracting 25,000,000 from keys not below it;
Down and Up do the same with column-major keys. The current gadget's own key is computed even if it is not eligible
(the panel's from its screen position, with column 0 for Down and Up). The result becomes current and the focus is cleared; a text input reached
this way takes the focus with its caret at the end.

**Commands** (only with key commands on and the layer's keyboard mode on), applied to the key the update takes:

| Key | Effect | Taken |
| --- | --- | --- |
| Tab | previous with Shift held, else next; changed | yes |
| Escape | selects the Escape gadget if it exists and is active | only then |
| Enter | when the focus is a text input: nothing here (the input takes it, section 4.3.9). Else selects the Enter gadget if active and not a grayed button; else as Space | no with a focused text input; yes when the Enter gadget is selected; else as Space |
| Space | on a current button (not grayed), list or hot spot that is active: selected; a radio button is pressed, its group released, drawn; a stage button advances its stage | yes, except on a text input or other kinds |
| Up, Down | a current list moves its selection (and the owning section's rule for a list change applies); else navigation up / down; changed | yes |
| Left, Right | not on a text input. A horizontal slider moves its knob by one (redraws, changed); else previous / next | yes |

A key not taken is added to the layer's record of its last 15 keys (upper case) and the hot gadget is cleared. (Unrecorded, except Enter on a focused text input: `ui-share-chat`, tick 58.)

**The selection box.** At the end of every redraw with a current gadget and key commands on: every text input's flash
level becomes 0; a current text input gets flash level 30 and nothing is drawn; a current label or list draws
nothing; any other current gadget draws six `outline_lit` rectangles around G, grown by 1 to 6 pixels, with light
rows 31, 28, 24, 19, 13, 6. Each such redraw sets the changed flag, so while key commands are on the top layer is
redrawn in full at every update (QW7). `ui-dialogs`, frames 29 to 52 (`outline_lit ARMOPT.GUI 13 290 111 323 13 290
110 322 31` ... `8 285 116 328 8 285 115 327 6` every frame); `display-tab-menu`, frames 14 to 23.

#### 4.3.11 Quick keys and hot keys

A button's **quick key** and a label's **hot key** are chosen at layout and whenever the gadget's text is set: none
for a stage button, for `attribs` 0x10000 or for an empty text; otherwise the first character of the text, spaces
skipped, that no button's quick key and no label's hot key of the layer equals, compared case-insensitively (the
gadget's own key cleared first). Gadgets are laid out in index order, so earlier gadgets take letters first.
`ui-dialogs`, frame 29: the button whose text becomes `Settings` takes `t`, `S` and `e` being taken (its underline at
48..54).

Quick keys and hot keys work only while debug mode (section 4.5) is off: the key that turns debug mode on disables
them, and turning it off enables them again (`ui-debug-keys` reaches debug mode). In the frame that handles a key,
when no text input has the focus (or Alt is held), a button that is not grayed, not focused and whose quick key
equals the key in either case: a toggle flips, a radio button is pressed if it was not (each drawn), its group is
released, the key is removed from the queue (QW8), and the button is selected. A label's hot key has only two of
these gates, debug mode off and no focused text input unless Alt is held (section 4.3.9) (Unrecorded).

#### 4.3.12 Bevel border

A bevel border of a rectangle with colours L and D draws eight `line` items: (left, top)-(right, top),
(left, top + 1)-(right - 1, top + 1), (left, top)-(left, bottom), (left + 1, top)-(left + 1, bottom - 1) in L, then
(right, top + 1)-(right, bottom), (right - 1, top + 2)-(right - 1, bottom), (left + 1, bottom)-(right, bottom),
(left + 2, bottom - 1)-(right, bottom - 1) in D; "dark first" uses D for the first four and L for the last four
(Unrecorded).

#### 4.3.13 The update

Once in each frame that has a layer (in battle, before the battle's own mouse handling; in a menu loop, once per
pass), in this order:

1. The **menu clock** advances to the frame's menu time (33 milliseconds a frame, scaled to the tick rate); the
   cursor animation steps by the time since the last update.
2. **The mouse.** Three cases. A button event is queued and lies inside the top layer's screen rectangle, or holds no
   button: the kit takes it, and its position, message and held buttons are the kit's **point**. A button event is
   queued and lies outside with a button held: it stays queued for the battle and the point is unchanged (the value
   of the last update). No event is queued: the point is the mouse's current state (position and held buttons).
   Moves are not queued events: they change only the current state.
3. **The key.** With the top layer's keyboard mode off, the key is the head of the key queue, left in the queue, and
   F1 to F10 read as no key; with it on, the key is removed from the queue.
4. Keyboard commands (section 4.3.10) when the keyboard mode and key commands are on.
5. If the changed flag is set, it is cleared and the top layer is redrawn.
6. **The cursor**: inside the top layer's rectangle (screen coordinates, edges included) it is
   `anims/cursors.gaf:cursornormal` (frame 0, not animated); outside, the cursor the battle or menu last set
   (`ui-build-menu`, frames 24 to 73, `cursor anims/cursors.gaf:cursornormal 96 187`; `ui-dialogs`, frame 29,
   `cursorselect` at 384, 240 outside `ARMOPT.GUI`).
7. The point is taken relative to the top layer's panel. The hover is cleared, then each active gadget of the top
   layer, in index order, sets the hover when the point is inside G, and acts by its kind (sections 4.3.7 to 4.3.11),
   with the key (a text input gets no key while Alt is held). The first gadget that is selected ends the pass; when a
   keyboard command of step 4 selected a gadget, the pass ends after gadget 1 (only gadget 1 sees the hover and the
   input).
   Buttons and pictures whose flash level is above 0 lower it (by 2 and by 1, not below 0) when the menu clock has
   moved since the last update that saw it move, and make the layer dirty.
8. If the hover changed: the help text (below).
9. If a gadget was selected: it becomes the hot gadget and the current gadget, the focus is cleared (a text input
   takes it back with its caret at the end, and the key queue is emptied), and the owning section's rule for that
   gadget applies. **A selected gadget then closes its layer (section 4.3.4) unless the owning section says the layer
   stays** (`ui-build-menu`, frame 26: the build panel stays).

**Help text.** When the hover changes, a label named `HELPTEXT` in the top layer, if any, takes the translated `help`
of the hovered gadget (empty without one), and the changed flag is set (Unrecorded).

**State kept between frames**: the layer stack; per layer its name, modes, dirty mark, keyboard mode, current gadget,
last 15 keys, its targets, and every gadget's position and size after layout, texts (shortened as section 4.3.7
says), status, stage, grayed and active marks, quick and hot keys, list first row and selection, slider knob, range
and size, flash levels; for the kit the focus, hot and hover gadgets, the caret, the point, the held buttons, the
drag (its start point and knob), the changed flag, key commands, the menu clock and the repeat count of a held end
button.

### 4.4 The side panel and the build menu

The **side panel** is the layer (section 4.3) at the left of the battle screen, under the minimap: 128 by 352 pixels,
blitted to `screen` at (0, 128) (`blit screen 0 128 128 480 <name> 0 128`). It shows one of three kinds of layer: the
side's main layout, an **orders page** or a **build page**. This section states which one shows, the states the module
gives its gadgets, what a selected gadget does (sounds, order modes, commands), the count texts of a build page, the
page stepping, and the placing of a build site on the map. How a layer is opened, drawn, pressed and selected is
section 4.3.

Words used in this section:

- The **local player** is `PlayerView.controller`; the **viewer** is `PlayerView.viewer`.
- A side's **prefix** is the `nameprefix` of its section of `gamedata/sidedata.tdf` (`ARM`, `COR`); the prefix of a
  player is that of `ViewPlayer.side`.
- A **live unit** is a `ViewUnit` whose `unitDefIndex` is not 0. Its **type** is the unit definition that
  `unitDefIndex` names, read through the files service (its FBI file).
- The **selection** is the set of units the select record names (the selection is stated with the input). A unit is
  **selected** when it is in it.
- The **hover unit** is the unit the cursor last picked over the battle view or the minimap (stated with the input);
  it keeps its value while the cursor is elsewhere, the side panel included.
- The **order mode** is the module's mode of the next battle click: 1 (the default), or one of the modes of
  `docs/commands.md`, section 6.1 (2 move, 3 attack, 4 d-gun, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 12
  reclaim, 13 capture, 14 build). With mode 14 the module also keeps the **build type**, a unit definition number.
- The **focus unit** is the module's own unit number for the unit the side panel was last opened for, or none.
- **Panel refresh pending** is one flag of the module.
- The **page state** of a unit is two values the module keeps for each live unit: **open** (0 or 1) and **page** (0 to
  7).
- An **interface sound** is a `Play` call with `hasPos` 0 and the in-game volume, -585 in every stored log; its name is
  the key given here, which the sound log writes in capitals (`addbuild` is logged `ADDBUILD`).
- A gadget **found by** a text is the first gadget of the top layer, in index order, whose name contains that text
  (case-sensitive). When none does, the rule that uses it does nothing.
- A **send** is one `Send` call with the payload stated field by field; every field not stated is 0. A unit in a
  payload is written as "the ref of unit i" (section 2).

#### 4.4.1 The pages and their files

A unit type's **page files** are the files `guis/<N><k>.GUI`, where `<N>` is the type's `UnitName` as the FBI writes it
and `<k>` a decimal page number. The type **has page 0** when `guis/<N>0.GUI` exists (a file exists when the files
service gives it a length above 0). The type's **page count**:

```text
k = 1, 2, 3, ... while guis/<N><k>.GUI exists; m = the first k that does not exist
page count = m              when guis/<N>1.GUI exists
           = 1              when it does not, but the type has page 0
           = 0              otherwise
page count = the largest of that and the MENU of every download entry for the type
```

A **download entry** is one section of a `download/*.TDF` file, with the keys `UNITMENU` (the name of the unit type that
builds it, compared case-insensitively), `MENU` (an integer), `BUTTON` (an integer) and `UNITNAME` (the unit type it
adds, at most 31 characters).

A type **has build pages** when its page count is above 0. The pages a unit can show are 1 to page count - 1, and page
0 when its type has page 0 (`ARMLAB1.GUI` and `ARMLAB2.GUI` exist: page count 3).

**Page state.** When a live unit first appears in the view (a `ViewUnit.id` the module has not seen live, or one that was
not live in the last frame), its page state is open 1, page 1 when its type's page count is above 1, else open 0, page 0
(kit gap, #1402 item 11).

#### 4.4.2 Which layer the side panel shows

The **main layout** is `<P>MAIN2.GUI` with `P` the viewer's prefix, opened when the match loads (section 4.3) and never
closed in battle; a selected gadget of it does nothing but clear the hot gadget. Every stored display list shows it
(as the `picture` item of section 4.3).

**Back to the main layout** closes layers as section 4.3.4, "Popping to the main layout", says, and sets the focus unit to
none. When a dialog is open (stated with the dialogs) it closes nothing, changes nothing else, sets panel refresh pending,
and **fails**; otherwise it **succeeds**.

**The refresh.** Once in each frame, after the keys and the edge scroll have been handled and before the frame is drawn,
when panel refresh pending is set: if a dialog is open, the focus unit becomes none and the flag stays set; otherwise the
flag is cleared and the refresh below runs.

1. **The panel's units.** With a focus unit: when it is not a live unit the focus unit becomes none and the refresh
   ends; otherwise the panel's units are that one unit, and the order bits (section 4.4.3) keep their values (QS1).
   Without one: the panel's units are the live units of the local player that are selected, in the order of the unit
   array; the order bits are recomputed from them.
2. **No unit**: back to the main layout. End.
3. **One unit U whose type has build pages**: let `p` be U's page when U's page state is open, else 0. When `p` > 0, or
   U's type has page 0: unless the top layer is already named `<N><p>.GUI` with U the focus unit, back to the main layout,
   and when that succeeded, open the build page `p` for U (section 4.4.5). End (in both cases).
4. **Otherwise**: back to the main layout, and when that succeeded, open the orders page: `<Q>GEN.GUI` with `Q` the
   local player's prefix; apply the order bits (section 4.4.3) with U when there is exactly one unit, else with no unit;
   redraw it; the focus unit becomes U when there is one unit, else none.

So with nothing selected the panel shows `ARMMAIN2.GUI`; with one finished factory or builder whose page state is open,
its build page (`ARMLAB1.GUI`, `ARMCOM1.GUI`, `CORFMD1.GUI`); with anything else (several units, one unit without build
pages, one builder whose page state is closed) the orders page (`ARMGEN.GUI`). `ui-click-select`: frame 16 (the
commander, `ARMCOM1.GUI`), frame 26 (one Peewee, `ARMGEN.GUI`), frame 37 (two Peewees, `ARMGEN.GUI`); `ui-build-menu`,
frame 16 (`ARMLAB1.GUI`); `ui-antinuke-range`, frame 3612 (`CORFMD1.GUI`); `ui-scroll-groups`, frame 305 (the commander
and the lab, `ARMGEN.GUI`) and frame 655 (the lab and a Peewee). The orders page is opened anew, and so drawn in full, on
every refresh that reaches step 4 (`ui-scroll-groups`, frames 305 and 315). The refused refresh while a dialog is open,
page 0 and the `DL` file (Unrecorded).

**What sets panel refresh pending**: every change of the selection that selects a unit (section 4.7; each such change
also makes the focus unit none); the page steps (section 4.4.6); a refused back to the main
layout; `SIM_EVENT_SELECTION_ORDERS_DIRTY` for a unit of the local player that is selected.

**The focus unit dies.** In each frame, after the frame's ticks and its drawing, when the focus unit is set and is not a
live unit: back to the main layout. The frame in which the unit dies still draws the old layer; the main layout shows
from the next frame (Unrecorded).

#### 4.4.3 The order bits and the order buttons

Each unit type has these **abilities**, from keys of its FBI file (a key that is missing is 0):

| Ability | FBI key | Button |
| --- | --- | --- |
| standing move order | `mobilestandorders` | `MOVEORD` |
| standing fire order | `firestandorders` | `FIREORD` |
| on/off | `onoffable` | `ONOFF` |
| stop | `canstop` | `STOP` |
| attack | `canattack` | `ATTACK` |
| guard | `canguard` | `DEFEND` |
| patrol | `canpatrol` | `PATROL` |
| move | `canmove` | `MOVE` |
| load | `canload` | `LOAD`, `UNLOAD` |
| repair | `canreclamate` (QS2) | `REPAIR` |
| reclaim | `canreclamate` | `RECLAIM` |
| capture | `cancapture` | `CAPTURE` |
| cloak | `cloakcost` above 0 | `CLOAK` |
| d-gun | `candgun` | `BLAST` |

**The order bits** are computed over the panel's units (step 1 of the refresh), each unit in turn:

- **fire**: starts at 4 (none). For each unit with the standing fire order ability: when fire is 4 it becomes the unit's
  `ViewUnit.fireOrder`; otherwise, when it differs from it, 3 (mixed).
- **move**: the same with the standing move order ability and `ViewUnit.moveOrder`.
- **onoff**: starts at 3 (none). For each unit with the on/off ability: when onoff is 3 it becomes `activateFlags` bit 0;
  otherwise, when it differs, 2 (mixed).
- **cloak**: starts at 3 (none). For each unit with the cloak ability: when cloak is 3 it becomes `ViewUnit.cloakOrder`;
  otherwise 2 (mixed), equal or not (QS3).
- **can move**, **can stop**, **can attack**, **can guard**, **can patrol**, **can load**, **can repair**, **can
  reclaim**, **can capture**, **can d-gun**: 1 when any of the units has the ability, else 0.

**Applying the order bits** to the top layer, with a unit or none, in this order ("gray" sets the gadget's grayed mark
and never clears one; "status" sets the button's status as section 4.3.7 does, which releases the other pressed buttons
of its group):

1. Found by `BUILD`: with a unit whose type has build pages, status = the unit's open; otherwise gray.
2. Found by `ORDERS`: with such a unit, status = 1 - open; otherwise gray.
3. Found by `CLOAK`: cloak 3: gray; otherwise status = cloak.
4. Found by `ONOFF`: onoff 3: gray; otherwise status = onoff.
5. Found by `MOVEORD`: move 4: gray; otherwise status = move.
6. Found by `FIREORD`: fire 4: gray; otherwise status = fire.
7. Gray the gadget found by `MOVE` unless can move; `STOP` unless can stop; `ATTACK` unless can attack; `DEFEND` unless
   can guard; `PATROL` unless can patrol; `RECLAIM` unless can reclaim; `REPAIR` unless can repair; `CAPTURE` unless can
   capture.
8. Without can load: the gadget found by `LOAD` becomes inactive (not drawn), the one found by `UNLOAD` is grayed, and
   the one found by `BLAST` is grayed unless can d-gun. With can load: the gadget found by `BLAST` becomes inactive.

In `ARMGEN.GUI` the gadgets are, in index order, `ARMORDERS`, `ARMBUILD`, `ARMMOVE`, `ARMSTOP`, `ARMPATROL`, `ARMATTACK`,
`ARMDEFEND`, `ARMFIREORD`, `ARMMOVEORD`, `ARMONOFF`, `ARMCAPTURE`, `ARMRECLAIM`, `ARMREPAIR`, `ARMLOAD`, `ARMCLOAK`,
`ARMBLAST`, `ARMUNLOAD` (so `MOVE` finds `ARMMOVE` and `LOAD` finds `ARMLOAD`); `ARMLOAD` and `ARMBLAST` share the
rectangle 64, 317 to 118, 347.

`ui-click-select`, frame 26 (one Peewee: `ARMORDERS:2` and `ARMBUILD:2` grayed, `ARMFIREORD:2`, `ARMMOVEORD:1`,
`ARMONOFF:4` and `ARMCLOAK:4` (grayed stage buttons), `ARMCAPTURE`, `ARMRECLAIM`, `ARMREPAIR`, `ARMBLAST` and `ARMUNLOAD`
grayed, no `ARMLOAD` item); `ui-scroll-groups`, frame 306 (the commander and the lab: `ARMMOVEORD:3`, mixed;
`ARMCLOAK:0`, only the commander cloaks; capture, reclaim, repair and the d-gun not grayed); `ui-build-menu`, frame 16
(the lab: `ARMATTACK`, `ARMDEFEND`, `ARMBLAST` grayed, `ARMBUILD:1`); `ui-antinuke-range`, frame 3612 (`CORFMD1.GUI`:
`CORMOVE`, `CORSTOP`, `CORPATROL`, `CORATTACK`, `CORDEFEND`, `CORBLAST` grayed, `CORBUILD:1`).

#### 4.4.4 Selecting a gadget of an orders or build page

When section 4.3 tells the handler of an orders page or a build page that a gadget was selected (on the release, with the
button's status already changed), with `T` its name (its first 16 characters) and U the focus unit (none possible), the
first of these that applies:

| Gadget | What happens |
| --- | --- |
| `T` contains `PREV` | a **previous page** request (section 4.4.6); no sound |
| `T` contains `NEXT` | a **next page** request |
| `T` contains `ORDERS` | an **orders** request; interface sound `ordersbutton` |
| `T` contains `BUILD` | a **build** request; interface sound `buildbutton` |
| `T` names a unit type (case-insensitive, unit definition number above 0) whose FBI `BMcode` is 0 (a structure) | the order mode becomes 14 and the build type that type (section 4.4.7); it does not end a box drag; interface sound `addbuild`; no send |
| `T` contains `MOVEORD` | move steps 0 to 1, 1 to 2, 2 or 3 to 0; send a **standing order** `STANDING_MOVEORDER` with the new move; interface sound `setmoveorders`; the button's status becomes the new move |
| `T` contains `FIREORD` | the same with fire, `STANDING_FIREORDER`, interface sound `setfireorders` |
| `T` contains `STATUS` or `ONOFF` | onoff 0 or 2: send `ACTIVATE`, onoff becomes 1; onoff 1: send `DEACTIVATE`, onoff becomes 0; interface sound `specialorders`; the status becomes onoff |
| `T` contains `CLOAK` | cloak not 0: send `CLOAK_OFF`, cloak becomes 0; cloak 0: send `CLOAK_ON`, cloak becomes 1; interface sound `specialorders`; the status becomes cloak |
| `T` contains `MOVE` | order mode 2 when the button is pressed, else 1; interface sound `immediateorders` |
| `T` contains `STOP` | order mode 1; send `STOP`; interface sound `immediateorders` |
| `T` contains `ATTACK` | mode 3 when pressed, else 1; `immediateorders` |
| `T` contains `BLAST` | mode 4 when pressed, else 1; `immediateorders` |
| `T` contains `DEFEND` | mode 7 when pressed, else 1; `immediateorders` |
| `T` contains `REPAIR` | mode 8 when pressed, else 1; `specialorders` |
| `T` contains `PATROL` | mode 9 when pressed, else 1; `immediateorders` |
| `T` contains `RECLAIM` | mode 12 when pressed, else 1; `specialorders` |
| `T` contains `CAPTURE` | mode 13 when pressed, else 1; `specialorders` |
| `T` contains `UNLOAD` | mode 5 when pressed, else 1; `specialorders` |
| `T` contains `LOAD` | mode 6 when pressed, else 1; `immediateorders` |
| anything else, with U selected | a **queue build** (below) |
| anything else | nothing |

After the four toggles (`MOVEORD`, `FIREORD`, `ONOFF`, `CLOAK`) the module applies the order
bits again to the top layer with U (or no unit), and redraws it. A toggle selected while its value is "none" (move or
fire 4, onoff 3) sends nothing and keeps its value, but still plays its sound, sets the button's status to that value
and applies the order bits again; with cloak 3 (none) the cloak row applies as for a value not 0: `CLOAK_OFF` is sent
and cloak becomes 0. These cases need a grayed toggle to be selected, which section 4.3 does not do with the mouse
(Unrecorded). The order-mode rows (`MOVE` to `LOAD`, `STOP`) also end a box drag of the battle (stated with the
input), whatever mode they set. In every case the hot gadget is then cleared, so the page stays open.

**The standing orders and `STOP`** send an `ORDERS_GROUP_COMMAND` payload (`OrdersGroupCommand`): `h.kind`
ORDERS_GROUP_COMMAND; `h.unit` the ref of the local player's first unit slot (kit gap, #1402 item 13); `mode` 0; `type`
`MissionTypeFromName` of the order name (`docs/commands.md`, section 6.2); `queue` 1 when Shift is held at the release,
else 0; `target` the ref of the hover unit, or 0 when there is none (QS4); `hasPos` 0; `pos` 0, 0, 0; `params[0]` the new
move or fire for a standing order, else 0; `params[1]` 0; `units` bit i set for each selected unit i slots after the
first unit slot (as `docs/commands.md`, section 6.2). (Unrecorded: no stored scenario selects an order button; the
command keys of `ui-keys` give the same modes and the `STOP` type 45.)

**A queue build**: with `n` 5 when Shift is held at the release, else 1, and `-n` when the gadget was selected with a
button other than the left, send `ORDERS_QUEUE_BUILD` (`OrdersQueueBuild`): `h.kind` ORDERS_QUEUE_BUILD, `h.unit` the ref of U, `count`
that number, `name` `T` followed by zero bytes to 32. When U's owner is the viewer, interface sound `addbuild` when the
count is above 0, else `subbuild`. Then, when U is `immobile`, or the first weapon its FBI names has `stockpile` 1,
the count texts are written (section 4.4.5) at once. In both cases the changed flag of section 4.3 is then set. `ui-build-menu`: the
release on `ARMPW` in frame 26 gives `ADDBUILD` (sound log tick 22) and `23 ORDERS_QUEUE_BUILD unit 2 count 1 name ARMPW`;
Shift gives count 5 (tick 33), `ARMCK` count 1 (tick 43), the right button count -1 and `SUBBUILD` (tick 52), Shift and
the right button count -5 (tick 63). `ui-scroll-groups`, tick 23, the same.

#### 4.4.5 The build page

**Opening the build page `p` for a unit U**, when U's `buildLeft` is 0 (otherwise nothing opens, and the panel stays on
the main layout):

1. The file is `<N><p>.GUI` (section 4.4.1); when `guis/<N><p>.GUI` does not exist, `<Q>DL` with `Q` the local player's
   prefix. It is opened as section 4.3.3 says.
2. For each download entry whose `UNITMENU` is U's type and whose `MENU` - 1 equals `p`: gadget `BUTTON` + 4 of the layer
   gets the name `UNITNAME`, the build button mark, no grayed mark, and is shown. When at least one entry was applied,
   the layer is drawn in full at once (section 4.3.5), before steps 3 to 8, in addition to step 8's redraw
   (Unrecorded).
3. When U's type has a page count below 2, the gadgets named exactly `<O>PREV` and `<O>NEXT` become inactive, with `O` the
   prefix of U's owner (`ViewUnit.owner`).
4. The order bits are applied with U (section 4.4.3; the order bits are those of the refresh).
5. The count texts are written.
6. When U is `immobile`, the gadget found by `ONOFF` takes the status U's `activateFlags` bit 0.
7. When `p` is not 0: for each gadget with the build button mark, among gadgets 0 to the layer's gadget count - 1 (QS5),
   its grayed mark becomes 1 when its name is not a unit type, else 0.
8. The layer is redrawn; the focus unit becomes U.

A gadget has the **build button mark** when its `commonattribs` has bit 4 (or step 2 gave it); the **stockpile mark**
when `commonattribs` has bit 8. A unit button draws its picture from the layer's own archive (`anims/armlab1.gaf:ARMCK`,
`anims/corfmd1.gaf:CORMAKEANTI`); an empty slot is the file's grayed `igpatch` button (section 4.3). `ARMLAB1.GUI` holds
`ARMCK` (0, 27), `ARMPW` (64, 27), `ARMROCK` (0, 91), `ARMHAM` (64, 91), `ARMJETH` (0, 155) and an empty slot (64, 155);
`ARMCOM1.GUI` holds `ARMSOLAR`, `ARMWIN`, `ARMESTOR`, `ARMMSTOR`, `ARMMEX`, `ARMMAKR` at the same six places
(`ui-build-menu`, frame 16; `ui-click-select`, frame 16). Download entries, the `DL` file and step 7's ungraying are
(Unrecorded).

**The count texts** of the top layer for a unit U are written: when a build page opens; after a queue build (above); and
on `SIM_EVENT_BUILD_MENU_UPDATE` for the focus unit (whatever the top layer is). Each write sets the changed flag. For
each button of the layer:

- with the build button mark, whose name is a unit type `t`: its text becomes `+<q>` with `q` the queued count of `t` in
  decimal, or empty when `q` is 0; a button whose name is not a unit type keeps its text;
- otherwise, with the stockpile mark (a button with both marks is handled only as a build button): its text is `ViewUnit.stockpile` of U in decimal, or empty when it is 0, followed, when the
  queued count of type 0 is not 0, by a space, `+` and that count (`1 +2`, or ` +2` with a leading space).

The **queued count** of a type for U is the sum of the counts of U's build orders for that type (the stockpile builds
are type 0), which the view does not give (kit gap, #1402 item 9). The texts are the buttons' texts of section 4.3.7.
`ui-build-menu`: frame 27 `+1` on `ARMPW`, frame 37 `+6`, frame 47 `+1` on `ARMCK`, frame 56 `+5`, frame 67 `ARMPW` empty;
`ui-antinuke-range`, frame 3612: `1` on `CORMAKEANTI` (one missile stocked, none queued).

#### 4.4.6 Page stepping

The requests of section 4.4.4 are taken once in each frame, before the battle's mouse handling; only one is taken in a
frame, the first pending of next, previous, build, orders. With `L` the page count of the focus unit's type minus 1:

| Request | With a live focus unit | Interface sound |
| --- | --- | --- |
| next | page L: page 1; otherwise page + 1; open 1; panel refresh pending | `nextbuildmenu`, also without a focus unit (QS6) |
| previous | page below 2: page L; otherwise page - 1; open 1; panel refresh pending | `nextbuildmenu`, also without one |
| build | open 1 (page unchanged); panel refresh pending | none |
| orders | open 0; panel refresh pending | none |

The keys (stated with the input) act at once:

| Key | With a live focus unit | Interface sound |
| --- | --- | --- |
| `.` | closed: open 1, page 1; open on page L: open 0; otherwise page + 1. Panel refresh pending | `nextbuildmenu`, also without one |
| `,` | closed: open 1, page L; open on page 1: open 0; otherwise page - 1. Panel refresh pending | `nextbuildmenu`, also without one |
| digit `d`, 1 to 9, when it does not recall a group | with `n` = d - 1 below the page count: open 1 when `n` > 0, else 0; page `n` when `n` > 0; panel refresh pending | `nextbuildmenu` only then |

(Unrecorded: no stored scenario steps a page or selects `BUILD` or `ORDERS`.)

#### 4.4.7 Placing a build site

While the order mode is 14, in each frame, after the cursor's world position has been found and while the cursor is
over the battle view (not the minimap, not a layer), with `fx`, `fz` the build type's `footprintx`, `footprintz` and
`X`, `Z` the cursor's world position (16.16):

```text
cx = (X - fx * 524288 + 524288) >> 20        cz = (Z - fz * 524288 + 524288) >> 20     (shift rounds down)
site valid = the build site test for the build type at cell (cx, cz) for the local player
h = the site's height
```

The **build site test** is the `CanBuildAt` rule of `docs/commands.md`, section 6.2, `build`: off the map, blocked, too
steep, not explored or not seen by the local player gives "not valid". When valid, `h` is the height that rule gives
(the lowest ground under the yard map's ground cells, or the sea level minus `draft` when there is none); when not
valid, `h` is the same lowest-ground height without the tests (0 when the footprint leaves the map). The cell occupancy
the test reads is not in the view (kit gap, #1402 item 10). Over the minimap or a layer, the last values stay (QS7).

**The ghost** is drawn in the battle view with the same rectangle pair as the selection box (stated with the battle
view): corners `(cx*16 - scrollX + 128, cz*16 - h/2 - scrollY + 32)` and `((cx + fx)*16 - scrollX + 128, (cz + fz)*16 -
h/2 - scrollY + 32)`, the outer and the inner rectangle (inset by 1) both in colour 10 when valid, colour 4 when not.
It is clipped to the battle view, outside the interface scope (Unrecorded).

**A left button-down** in mode 14, wherever the battle's mouse handling receives it (the battle view, or the minimap,
whose own handling does not take it first): `cx`, `cz` come from the cursor's world position of this frame, and the
validity and `h` are the last ones computed over the battle view (QS7):

- **valid**: send `ORDERS_GROUP_BUILD` (`OrdersGroupCommand`): `h.kind` ORDERS_GROUP_BUILD; `h.unit` and `units` as for
  the standing orders (section 4.4.4); `mode` 0; `type` 0; `queue` 1 when Shift is held, else 0; `target` 0; `hasPos` 1;
  `pos` = `(fx + 2*cx) * 524288`, `h * 65536`, `(fz + 2*cz) * 524288`, with `cx`, `cz` taken again from the cursor of this
  frame; `params[0]` the build type's unit definition number; `params[1]` 0. Interface sound `oktobuild`. With Shift held
  the order mode stays 14 and **return on Shift up** is set; otherwise the order mode becomes 1 and the order buttons are
  released (below).
- **not valid**: interface sound `notoktobuild`; nothing else.

In each frame, when return on Shift up is set and Shift is not held, it is cleared, the order mode becomes 1 and the order
buttons are released. A right button-down while the order mode is not 1 makes it 1 and releases the order buttons, with
no sound. **Releasing the order buttons** sets status 0, and draws, every pressed button of the group of the gadget found
by `STOP` (section 4.3.7).

`ui-build-place`: `ARMSOLAR` (definition 112, footprint 5 by 5) selected in frame 26 (sound `ADDBUILD`, tick 22); button-
down with Shift at tick 32 (`OKTOBUILD`, `33 ORDERS_GROUP_BUILD ... queue 1 ... pos 648 1 296 ... params 112`) and at
tick 35 (`pos 584 1 344`); Shift up at tick 37 ends mode 14, so `ARMWIN` (definition 135, footprint 4 by 4) is selected
again at tick 52, and the button-down at tick 61 gives `OKTOBUILD` and `62 ... queue 0 ... pos 640 1 384 ... params 135`.
`notoktobuild` and the right-button cancel (Unrecorded).

#### 4.4.8 Sim events

| Kind | What the side panel does |
| --- | --- |
| `SIM_EVENT_SELECTION_ORDERS_DIRTY` | when the unit's owner is the local player and it is selected: panel refresh pending |
| `SIM_EVENT_BUILD_MENU_UPDATE` | when the unit is the focus unit: the count texts are written for it |
| `SIM_EVENT_GUI_CHANGED_IF_SCREEN` | screen 0 is `BUILDER.GUI`: when the top layer is named so, the changed flag is set (QS8) |
| `SIM_EVENT_BUILD_QUEUE_SOUND` | when argument 0 is the viewer: interface sound `addbuild` when argument 1 is above 0, else `subbuild` |

### 4.5 The top bar, the bottom panel and the score panel

This part draws the bar across the top of the screen (the viewer's stores), the panel across the bottom (the unit,
feature or build button under the cursor), the score panel, the light bars of the last loading frame, and a few
pictures and texts over the battle view. Of these, the top bar, the bottom panel and the score panel are drawn with
the whole screen as the clip and are judged in the `interface` scope. The light bars are on a frame with no view
(`frontend` scope). The items of section 4.5, "Items over the battle view" are drawn with the battle view
`128 32 640 448` as the clip and are judged in the `battle` scope. This part draws all of them.

Words used in this part:

- Game types are those of `docs/sim-events.md`, Terms.
- **W** and **H**: the screen's width and height, 640 and 480 in every stored scenario.
- **Colour n** (n from 0 to 15): as section 4.2 defines it. In the stored palette colour 0 is 0, 4 is 213, 10 is
  233, 12 is 211, 14 is 194 and 15 is 255.
- **The frame clock**: 33 milliseconds for each frame drawn since the module started, as `docs/display-log.md`
  counts it for the menus' cursor (frame number f gives 33 × (f − 1) at the time frame f is drawn).
- **Truncate**: a value made whole by dropping its fraction, toward zero.
- **Debug mode**: the module's state that the F11 key turns on (`display-debug-overlay`, input at tick 10;
  `ui-debug-keys`, input at tick 40).
- **The panel font**: the font that the viewer's side names (`font` key, below). In the stock data it is `console`
  for both sides.
- A text item is written `text screen x0 y0 x1 y1 <font> <colour> 254 254 x y <text>`: the back and key colours are
  254 in every text of this part.
- A rectangle "filled from (l, t) to (r, b)" is the item `fill screen l t r+1 b+1 <colour>`: both corners are
  included.
- A text "centred at x" has its left edge at x minus half its width in the panel font, the half rounded down.
- A number written with `%d`, `%.1f` or `%.0f` is printed as C's printf prints it: a whole number in decimal with a
  leading `-` when negative, or a number with one decimal or no decimal, rounded to nearest.

#### Side data

The panels read `gamedata/sidedata.tdf` (the copy that the files service finds first). Each side is a section
`SIDE0`, `SIDE1` and on. A player's side is `ViewPlayer.side`. From each side section the panels read:

| Key | Use |
| --- | --- |
| `intgaf` | The panel pictures: `anims/<intgaf>.gaf`, entries `PANELTOP`, `PANELBOT`, `PANELSIDE` (`ARMINT`, `CORINT`) |
| `font` | The panel font, `fonts/<font>.fnt` |
| `energycolor`, `metalcolor` | The fill colours of the energy and metal bars (208 and 224 in the stock data) |

and these subsections, each with keys `x1`, `y1`, `x2`, `y2` (stock values, the same for ARM and CORE):

| Subsection | x1, y1, x2, y2 | Subsection | x1, y1, x2, y2 |
| --- | --- | --- | --- |
| `LOGO` | 132, 5, 152, 25 | `LOGO2` | 132, 455, 152, 475 |
| `ENERGYBAR` | 471, 12, 598, 14 | `METALBAR` | 218, 12, 345, 14 |
| `ENERGYNUM` | 529, 18 | `METALNUM` | 278, 18 |
| `ENERGY0` | 468, 1 | `METAL0` | 215, 1 |
| `ENERGYMAX` | 595, 1 | `METALMAX` | 341, 1 |
| `ENERGYPRODUCED` | 609, 5 | `METALPRODUCED` | 358, 5 |
| `ENERGYCONSUMED` | 609, 17 | `METALCONSUMED` | 358, 17 |
| `UNITNAME` | 245, 452 | `UNITNAME2` | 555, 452 |
| `DAMAGEBAR` | 200, 463, 290, 465 | `DAMAGEBAR2` | 510, 463, 600, 465 |
| `UNITMETALMAKE` | 350, 458 | `UNITENERGYMAKE` | 400, 458 |
| `UNITMETALUSE` | 350, 468 | `UNITENERGYUSE` | 400, 468 |
| `MISSIONTEXT` | 385, 449 | `NAME` | 132, 452 |
| `DESCRIPTION` | 132, 465 | | |

Where only x1 and y1 are listed, only they are used. The section `GENERAL`, key `baseheight` (480 when absent; the
stock file has none) gives the panel offset: **yOffset** = H minus `baseheight`, 0 in every stored scenario. The
subsections `TOTALUNITS`, `TOTALTIME` and `RELOAD1` to `RELOAD3` are read and never drawn.

Sides are read from `SIDE0` upward, up to the first section that is missing. A missing `energycolor` or `metalcolor`
is 0. Each subsection above, and `TOTALUNITS`, `TOTALTIME` and `RELOAD1` to `RELOAD3`, is required: a missing one
stops the game with the error `No [<subsection>] in GAMEDATA/SIDEDATA.TDF for side:<name>`, with the side's `name`
key. A missing `x1`, `y1`, `x2` or `y2` is 0. (Unrecorded: the stock file has every subsection.)

A picture of the panel GAF is drawn as a `sprite` whose origin is the position given below plus the frame's own
offsets from the GAF file. `anims/armint.gaf:PANELBOT:0` has a y offset of -33 and `anims/corint.gaf:PANELBOT:0` one
of 0, so the items differ (`ui-build-menu` and `ui-antinuke-range`, frame 3).

A **logo** of player p in a rectangle (x1, y1, x2, y2) is the item
`quad screen x1 y1 x2+1 y2+1 textures/logos.gaf:32xlogos:<c> x1,y1 x2,y1 x2,y2 x1,y2 0,0,w,0,w,h,0,h`, with c the
player's `ViewPlayer.color` and w, h the frame's width and height (32, 32).

#### The light bars

On the last frame of a match's loading (frame 3 of every stored scenario, tick 0, no view, so `frontend` scope),
with the whole screen as the clip, and with S the viewer's side:

1. `clear screen 0 0 W H 0`;
2. `PANELTOP` frame 0 of S at (129, 0);
3. `PANELBOT` frame 0 of S at (129, H − 32);
4. `PANELSIDE` frame 0 of S at (0, 0);

each at that position plus the frame's offsets. `ui-build-menu`, frame 3:
`sprite screen 129 0 640 32 anims/armint.gaf:PANELTOP:0 130 0`,
`sprite screen 129 448 640 480 anims/armint.gaf:PANELBOT:0 129 415`,
`sprite screen 0 0 129 480 anims/armint.gaf:PANELSIDE:0 0 0`.

#### The top bar

**State.** The module keeps the **shown record**: the owner (a player index), the shown energy, the energy income,
the energy use, the shown metal, the metal income, the metal use, the energy capacity and the metal capacity (all
single precision but the owner). It also keeps, for each player index from 0 to 10, the **readout mark**, a 32-bit
value that starts at 0xFFFFFFFF.

When a match loads, the shown energy, the shown metal and the two capacities become 0. The owner, the four
income and use values and the readout marks keep their values across a load. They start at 0 (the marks at
0xFFFFFFFF) when the module starts.

**Each frame with a view**, whatever its steps (0-step frames included), with P the viewer's `ViewPlayer`, the
module makes a new record N:

1. N starts as a copy of the shown record, and its owner is the viewer.
2. The shown energy of N is the approach from the shown energy to `P.energy`, and the shown metal is the approach
   from the shown metal to `P.metal`. The **approach** from c to t truncates both to whole numbers; with d the
   whole t minus the whole c, d is divided by 8 rounding toward zero; a quotient of 0 becomes 1 when d is above 0
   and −1 when d is below 0, and stays 0 when d is 0. The result is the whole c plus that step, as a single.
3. The energy capacity of N is `P.energyCapacity`, the metal capacity `P.metalCapacity`.
4. A shown energy above the energy capacity becomes the capacity. The same holds for metal.
5. When `P.displayTimer` differs from the viewer's readout mark, the mark becomes `P.displayTimer`, and N's energy
   income, energy use, metal income and metal use become `P.energyIncome`, `P.energyUsage`, `P.metalIncome` and
   `P.metalUsage`. Otherwise they keep their values.
6. When N differs from the shown record in any byte (the singles compared by their bits), N becomes the shown
   record and the top bar is drawn. Otherwise nothing of the top bar is drawn in this frame.

`ui-build-menu`, frames 4, 5 and 6: the shown energy is 125, 234 and 329 (energy 1000). `ui-dialogs`, frames 14 to 16:
767, 796 and 821, the last two with 0 steps while the game is paused. The bar is drawn in 66 of the 73 frames of
`ui-build-menu`, and not once the values have settled.

**Items**, in this order, with S the viewer's side and N the shown record:

1. The tiles: x starts at 129. The first tile is `PANELTOP` frame 0 and every later tile `PANELBOT` frame 0, each
   at (x, 0); x grows by the frame's width; tiles are drawn while x is below W. At W 640 `PANELTOP` (511 wide) is the
   only tile.
2. The logo of the viewer in `LOGO`: area 132 5 153 26.
3. When the energy capacity is above 0: the energy bar, filled from (`ENERGYBAR`.x1, y1) to (r, y2) in
   `energycolor`, where r is the truncated double `(x2 − x1) × shown energy ÷ energy capacity + x1`. Then, when
   `P.shareEnergy` is above 0 and `P.energy` is above `P.shareEnergy`, the share mark: m is the truncated double
   `(x2 − x1) × P.shareEnergy ÷ energy capacity + x1`, filled from (m, y1) to (m + 2, y2) in colour 12.
   (The share mark (Unrecorded).)
4. In colour 15: the truncated shown energy as `%d` at `ENERGYNUM`; `0` at `ENERGY0`; the truncated
   energy capacity as `%d` with its right edge at `ENERGYMAX`.x1 (left edge x1 minus its width), y1.
5. In colour 10 at `ENERGYPRODUCED`: the energy income, as `%dK` of the truncated income divided by 1000
   rounding toward zero when the income is above 99999.0, else as `%d` of the truncated income.
6. In colour 12 at `ENERGYCONSUMED`: when the energy use is below −99999.0, `%dK` of the truncated use
   divided by 1000 rounding toward zero; else `%d` of the magnitude of the truncated use.
7. The metal bar and share mark as in 3, with `METALBAR`, `metalcolor`, the shown metal, the metal capacity,
   `P.shareMetal` and `P.metal`.
8. In colour 15: the shown metal, `0` and the metal capacity, as in 4, at `METALNUM`, `METAL0` and
   `METALMAX`.
9. In colour 10 at `METALPRODUCED`: the metal income as `%.1f`.
10. In colour 12 at `METALCONSUMED`: the magnitude of the metal use as `%.1f`.

The texts are in the panel font. `ui-build-menu`, frame 4: `fill screen 471 12 487 15 208` (127 × 125 ÷ 1000 =
15.875), `125` at 529 18, `0` at 468 1, `1000` at 571 1, `25` in 233, `0` in 211, `fill screen 218 12 234 15 224`,
`1.0` in 233 at 358 5 and `0.0` in 211 at 358 17.

#### The bottom panel

**Inputs.** The **hovered button**: the gadget under the mouse in the side panel's top layer, or none (section
4.3); its name is the first 16 characters of the gadget's name. The **hover unit**: the unit under the cursor, or
none (section 4.7). The **hover feature**: the feature type of the map cell under the cursor, or none (section 4.7).

**The change test.** Each frame with a view the module makes a **snapshot**: the hovered button, the hover unit's
id, the hover feature, and, when there is a hover unit:

- its `health`, its `killCount` and the name of its first order (from `orderKind` by the table of order names below;
  `Stopping` when it has none). The names are compared as texts, so a change between two kinds with the same name
  (such as 8 and 36, both `Nanolathing`) is no change (QP8);
- for each of its three weapon slots, the slot's reload timer when the slot's weapon has `reloadtime` above 30
  ticks and the slot's reload flag is set, else −1 (kit gap, #1402 item 6: the module has none of this and puts −1);
- its `metalMake`, `metalUse`, `energyMake` and `energyUse`, compared by their bits;
- when its `owner` is the viewer, its order target (`orderTarget`) and that target's `health`, else none.

For a hover unit not the viewer's, the view gives 0 for `killCount`, `orderKind` and the four resource values
(kit gap, #1402 item 7): the module uses those zeros.

When the snapshot equals the module's last snapshot, nothing of the bottom panel is drawn in this frame. Otherwise
the snapshot becomes the last snapshot and the whole panel is drawn, even when its items come out the same as the
last time. The last snapshot is kept across a match load. On the first frame with a view after the module starts,
the panel is drawn (frame 4 of every stored scenario).

**Items**, in this order, with S the viewer's side; texts are in the panel font and in palette index 83 unless said:

1. The tiles: `PANELBOT` frame 0 of S at (x, H − 32), x from 129 growing by the frame's width while x is below W.
2. The first case that holds of these:

**A hovered button.** When a unit type has the button's name (case not counted) and the name is not `CORBUILD`
(case not counted either):
the text `<Name>  M:<m> E:<e>` (two spaces before `M:`) at `NAME` (x1, y1 + yOffset), with the type's `Name`, and
m and e its `buildcostmetal` and `buildcostenergy` truncated, as `%d`; then the type's `Description` at
`DESCRIPTION`. Otherwise nothing more. In both cases the unit and the feature are not drawn. `ui-build-menu`,
frame 24: `Peewee  M:53 E:697` at 132 452 and `Infantry Kbot` at 132 465; frame 44: `Construction KBot  M:120 E:2410`
and `Tech Level 1`.

**A hover unit that is dead** (`unitDefIndex` 0): nothing more.

**A hover unit not in `units`**: the text `S: Unidentified object` when the blip's `VIEW_BLIP_SONAR` is set, else
`R: Unidentified object`, centred at `UNITNAME`.x1, y1 + yOffset; nothing more. (Unrecorded)

**A hover unit in `units`**:

1. The title, centred at `UNITNAME`: in game type 3 (`PlayerView.gameType`), when the type has `showplayername=1` or
   `commander=1`, the owner's player name (kit gap, #1402 item 8); otherwise the type's `Name`. `ui-build-menu`,
   frame 14: `Kbot Lab` at 220 452 (width 50).
2. When the owner is the viewer or the type has no `hidedamage=1`: the bar of `DAMAGEBAR` for `health` out of the
   type's `maxdamage` (below).
3. The owner's logo in `LOGO2`: area 132 455 153 476.
4. When the owner is the viewer, or in debug mode:
   - in colour 10: `+` and `metalMake` as `%.1f` at `UNITMETALMAKE`; `+` and `energyMake` as `%.0f` at
     `UNITENERGYMAKE`;
   - in colour 12: `-` and `metalUse` as `%.1f` at `UNITMETALUSE`; `-` and `energyUse` as `%.0f` at
     `UNITENERGYUSE`;
     where a value not above 0 (a negative zero and a NaN included) is printed as 0. `ui-antinuke-range`, frame
     3610: `+0.0`, `+0`, `-1.0`, `-84`; `ui-debug-keys`, frame 54 (an enemy in debug mode): `+0.0 +0 -0.0 -0`;
   - when bit 0x80000000 of the unit's `flags` is set and `killCount` is not 0, in colour 15 at
     (`DAMAGEBAR`.x1, `DAMAGEBAR`.y2 + yOffset + 2): `<n> kill` when n is 1, `<n> kills` when n is 2 to 4, and
     `<n> kills - Veteran` when n is above 4 (Unrecorded);
   - the order's name, centred at `MISSIONTEXT`, from the order kind by this table of order names (kind: text):
     0 `Stopping`; 1, 18, 28, 29 `Attacking`; 2 `Activate`; 3 `Deactivate`; 4 `Cloaking`; 5 `Decloaking`; 6, 7
     `Acknowledged`; 8, 9, 36, 37, 56, 57 `Nanolathing`; 10, 11 `SELF DESTRUCT ENGAGED`; 12 `Paralyzed`; 13 `Under
     construction`; 14 `Being transported`; 15 `Unit is available`; 16 `Waiting`; 17 `Waiting for attack`; 19
     `Ready`; 20, 39, 44, 59 `Repairing`; 21, 22 `Ready with orders`; 23, 24, 45 `Standby`; 25, 46 `Moving`; 26, 50
     `Guarding`; 27 `Suppressing fire`; 30 `Annihilating`; 31 `Parking`; 32, 51 `Patrolling`; 33, 48 `Loading`; 34,
     49 `Unloading`; 35 `Teleporting`; 38, 58 `Repair patrol`; 40 `Capturing`; 41 `Resurrecting`; 42, 43, 60, 61
     `Reclaiming`; 47 `Landing`; 52 `Airstrike`; 53, 54, 55 `Engaging target`; 62 `Evading`; 63 `Seeking to attack`;
     64 `Seeking to guard`; 65 `Under repair`; 66 `Seeking to land`. `ui-build-menu`, frame 14: `Ready` at 368 449;
     `ui-scroll-groups`, frames 34 and 84: `Standby`, `Nanolathing`.
5. When `weaponBuild` is not 0: if the owner is not the viewer, nothing more; else `Weapon` centred at
   `UNITNAME2` and the bar of `DAMAGEBAR2` for `weaponBuild` out of 100, and nothing more. (Unrecorded)
6. When the unit has an order target: if the target is not in `units` or is dead, nothing more; else the target
   type's `Name` centred at `UNITNAME2`, then, when the target's owner is the viewer or its type has no
   `hidedamage=1`, the bar of `DAMAGEBAR2` for its `health` out of its `maxdamage`. `ui-scroll-groups`, frame 90:
   `Peewee` at 536 452.

**A hover feature**, when its type has no `nodisplayinfo=1` or in debug mode: the name is the type's `description`
(in debug mode, the type's section name). When the type has `indestructible=1` the text is the name; otherwise it
is the name, a space, then ` M:<m>` when `metal` is not 0 and ` E:<e>` when `energy` is not 0 (each truncated, as
`%d`). The text is at `NAME`. The feature is named whatever the viewer's sight. `combat-deaths`, frame 4: `Metal`
at 132 452.

**Nothing**: only the tiles. `combat-deaths`, frame 5.

**The bar** of a rectangle (x1, y1, x2, y2) for v out of m: v is clamped to 0 and m; r = x1 + (x2 − x1) × v ÷ m,
the division rounding toward zero. It is filled from (x1, y1 + yOffset) to (r, y2 + yOffset) in colour 10,
then, when r is not x2, from (r + 1, y1 + yOffset) to (x2, y2 + yOffset) in colour 4. `ui-build-menu`,
frame 14: `fill screen 200 463 291 466 233`; `ui-scroll-groups`, frame 90: `fill screen 510 463 511 466 233` and
`fill screen 511 463 601 466 213`.

**The debug panel.** While both debug overlay masks 0x1 and 0x2 are on (`docs/view.md`, "What is not sim"), the
panel is drawn in every frame and has no change test: the tiles, then texts in the font `comix` in palette index 83 with
the frame's tick (`GAMETIME: <tick>`), the camera's scroll and other values; this layout is not stated further here.
(Unrecorded)

#### The score panel

In game types 2 and 3, in every frame with a view, with the whole screen as the clip.

**State**: the **slide** s, from 0 to 125, 0 at a match load; a **kill flash** and a **loss flash** for each player,
0 at a match load; and the **flash mark**, 0 when the module starts. A `SIM_EVENT_SCORE_FLASH`
(`docs/sim-events.md`) sets the killer's kill flash and the loser's loss flash to 30.

1. The **flash clock** is the frame clock in thirtieths of a second: 33 × (f − 1) × 30 ÷ 1000 for frame f, rounding
   down. When the flash mark is below the flash clock, the flash mark becomes the flash clock plus 1, and every flash
   above 0 drops by 2. This runs whatever the frame's steps, so the flashes also fade while the game is paused (QP9).
   No stored scenario shows the panel, so no stored item depends on a flash. (Unrecorded)
2. The panel is **wanted** while the score option is on, or while the Space key is held and the focused gadget is
   not a text field. While it is not wanted: at s 0 nothing is drawn; else, at s 125 the sound `Panel` is asked,
   s drops by s ÷ 4 (rounding down, at least 1), and when it reaches 0 or less it becomes 0 and `Options` is asked.
   While it is wanted and s is below 125: at s 0 `Panel` is asked, s grows by (125 − s) ÷ 4 (rounding down, at least
   1), and at 125 or more it becomes 125 and `Options` is asked.
3. With L = W − s: `fade screen` of (L, 32, L + 125, 40 × n + 46) at level −24, n the number of players of the match
   setup. `Kills` at (L + 2, 32) and `Losses` with its right edge at L + 123, y 32. Then from
   y = 47, for each place i from 0 below n, the counted player whose rank is i: a **counted player** is active, of
   type 1, 2 or 3, not defeated (`unitCount` 0 with `unitsCreated` not 0) and not `watching`. For that player:
   when it is the controller, two `fade` items of (L + 4, y − 1, L + 121, y + 38) at levels 31 then 20; its logo
   as a quad onto (L + 7, y + 1), (L + 119, y + 1), (L + 119, y + 37), (L + 7, y + 37) from the frame's corners
   1,1 to w−1,h−1; its name at (L + 9, y + 6) (kit gap, #1402 item 8); its kills (`commanderKills` when
   `commanderDeath` is 2, else `kills`) as `%d` at (L + 9, y + 21) with its kill flash; its losses
   (`commanderLosses` or `losses`) with its right edge at L + 117, y + 21, with its loss flash; then y grows by 40.
   When no counted player holds place i, every counted player above i moves down one place, and after the panel
   the module sends `PLAYERS_COMPACT_RANKS` (`docs/view.md`, "Players, economy and score"). Every text of the panel
   (the headings, the names and the numbers) is drawn as section 4.3.2, "Drawing a string", in the current GAF font
   with the width limit 119 (the panel's 125 minus 6), so a longer name is cut; the light row is the kill flash for
   the kills, the loss flash for the losses and 0 for the others. Widths for the right edges are that font's.

No stored scenario shows the panel: only the flash decay and the slide at 0 are recorded. (Unrecorded)

#### Items over the battle view

These are drawn with the battle view as the clip. All are `battle` scope. The hit-point bars and group digits come
after the battle view's units, projectiles and explosions and before the fog. The others come after the fog, after
the build ghost or the selection box and after the score panel (section 4.5, "The score panel", drawn with the
whole screen as the clip between them), in the order listed.

- **Hit-point bars and group digits**, while the health-bars option is on, for each unit of the viewer in
  `units` that the battle view draws, at the unit's screen point (sx, sy) (section 4.7): when `health` is above 0,
  a fill from (sx − 17, sy + 8) to (sx + 17, sy + 12) in colour 0, then from (sx − 16, sy + 9) to
  (sx − 16 + `health` × 32 ÷ `maxdamage`, sy + 11) in colour 10 when `health` is above (`maxdamage` ÷ 3) × 2,
  14 when above `maxdamage` ÷ 3, else 12 (divisions rounding down); when `group` is not 0, the digit in the panel
  font in colour 15 at (sx, sy + 14). (Unrecorded)
- **The status panel**, while Space is held (and the focused gadget is not a text field): its slide v goes from 0
  (hidden) to −31 (out). The module steps it once in every frame: out, v drops by (v + 31) ÷ 3 (rounding down, at
  least 1), with the sound `Panel` when it leaves 0 and `Options` when it reaches −31; in, v grows by −v ÷ 3 (at least
  1), with `Panel` when it leaves −31 and `Options` when it reaches 0. While v is not 0 it shows
  `Game Time : hh:mm:ss`, `Total Units : <n>  (Max <maxUnits>)` and the game speed. No stored scenario holds Space,
  so v is 0 in every stored frame (QP10). (Unrecorded)
- **Network stats**, while the bps option is on (the console command `BPS` turns it on and off; nothing else tests
  for a network game): `Send - <x> K/s` and `Receive - <x> K/s` with percent bars. The byte rates are the network
  driver's (out of the frame input). (Unrecorded)
- **The debug text**, in debug mode: in `comix`, colour 15, at y = 3 × the `comix` height − 10 (32):
  `FRATE: <rate>` followed by a line feed (`%0A`) at x 131, `[Release]` at 188, and `MODE DEBUG INFO <ON|OFF>` at
  494. The rate is a counter of the frames that draw it, as section 5 states. In a network game a second line of
  network statistics follows at (188, 32 + the `comix` height) (Unrecorded).
  `display-debug-overlay`, frames 14 to 33.
- **Paused**: while the game is paused, `anims/igtitles.gaf:igpaused:0` at ((W + 128) ÷ 2, H ÷ 2) = (384, 240).
  `ui-dialogs`, frames 14 to 34: `sprite screen 328 228 445 257 anims/igtitles.gaf:igpaused:0 384 240`.
- **Victory and defeat**: unless the controller is `watching`, `igvictory` frame 0 when the match is won and
  `igdefeat` frame 0 when it is lost (`PlayerView.endFlags`), at the same point. (Unrecorded)
- **The clock**, while the clock option is on: `Game Time : <hh>:<mm>:<ss>` (hours = tick ÷ 108000, minutes and
  seconds at 30 ticks a second, each at least two digits) in colour 15 at (130, H − 34 − the font's height), in the
  font in force. (Unrecorded)
- **Lag**: while the network lags, `anims/cursors.gaf:cursorhourglass:0` at (W − 16, H − 80). (Unrecorded)

### 4.6 The minimap

The minimap is the picture of the whole map in the top left corner of the screen. The module keeps three targets for
it: the map's picture, that picture as the viewer has seen the map, and the composed picture with the units. The
module copies the composed picture to `screen` when something has changed. Every item of this part is judged in the
`interface` scope. The items on the three targets are on targets other than `screen`, and the screen copy and the
outline are drawn with the whole screen as the clip. Frame 2 of a match has no view and is in the `frontend` scope, but
this part draws its `pixels` items too.

All stored scenarios play the map `The Pass`, which is wider than it is tall. Every rule for a map taller than wide is
(Unrecorded).

Words used in this part:

- **Truncate**: make a value whole by dropping its fraction, toward zero. Every division in this part is of whole
  numbers and truncates.
- **Colour n**: as section 4.2 defines it. Colour 12 is (Unrecorded) on the minimap.
- **MW** and **MH**, the **map's extent** in map pixels: `MW = 16 × mapWidth − 32` and `MH = 16 × mapHeight − 128`,
  from the view's `mapWidth` and `mapHeight` (cells of 16 pixels). For `The Pass` they are 3552 and 1504.
- **GW** and **GH**: the view's `gridWidth` and `gridHeight`, the sight grid in cells of 32 pixels (112 and 51 for
  `The Pass`).
- **The blend table** B and **the gray table** G of the frame's palette are those that `docs/display-log.md` names.
  B maps two colours to one, written `B(a, b)`; G maps one colour to one, written `G(a)`. Section 5
  defines both.
- **The whole part** of a 16.16 fixed-point value v is v shifted right by 16 with its sign kept (rounded down).
- **A radar snapshot** is the snapshot that `docs/sim-events.md` defines for `SIM_EVENT_RADAR_UNITS` (unit records
  and projectile records) or for `SIM_EVENT_RADAR_MAPPED` (cell records): an entry of the frame input's `radar` array,
  per #1401 (planned) (section 2, "What the interface reads"), taken in the array's order, which is the order the
  ticks made them. The minimap draws from the snapshots only, never from the view's `blips`, `sight` or `projectiles`.
  Until #1401 lands the frame input has no snapshots, and the minimap cannot be exact.

#### Size and place

The picture is **w** by **h** pixels, and its top left corner on the screen is at (**px**, **py**):

```text
if MW >= MH:  w = 126,             h = truncate(MH × 126 / MW),  px = 0,                      py = truncate((126 − h) / 2)
otherwise:    w = truncate(MW × 126 / MH),  h = 126,             px = truncate((126 − w) / 2), py = 0
```

For `The Pass`: w = 126, h = truncate(1504 × 126 / 3552) = 53, px = 0, py = 36 (every stored scenario, frame 4:
`blit screen 0 36 126 89 RADAR%20FINAL 0 36`).

**The minimap rectangle** is the screen rectangle from (px, py) to (px + w − 1, py + h − 1), both corners included.
For `The Pass` that is (0, 36) to (125, 88).

#### Targets

When a match loads, the module makes three targets, in this order, all **w** by **h** and all pixels 0:

1. `RADAR PICTURE`: the map's picture;
2. `RADAR FINAL`: the composed picture;
3. `RADAR MAPPED`: the map's picture as the viewer has seen it.

It frees them when the match ends. At the load it also sets the **blink** to off and the **blink count** to 7, and
clears the **stale mark** (section 4.6, "The screen copy").

#### The map's picture

`RADAR PICTURE` is made once, at the load.

The map's TNT file holds a small picture of the map:

- the 32-bit value at byte 0x28 of the file is the offset of that picture;
- bit 0 of the 32-bit value at byte 0x2c says the picture is present;
- at the offset: a 32-bit width `tw`, a 32-bit height `th`, then `tw × th` colour bytes, row by row.

M(x, y) is byte `y × tw + x` of those colours. When the picture is present, each pixel of `RADAR PICTURE` at column c
(0 to w − 1) and row r (0 to h − 1) is:

```text
P(c, r) = B( B( M(2c, 2r), M(2c+1, 2r) ),  B( M(2c, 2r+1), M(2c+1, 2r+1) ) )
```

Only the top left `2w × 2h` of the TNT's picture is read (every stored scenario, frame 2). A TNT whose picture is
smaller than `2w × 2h` (Unrecorded).

When the TNT holds no picture (Unrecorded), the module first builds a source of `2w × 2h` colours, then makes P from it
by the same formula, with M(x, y) its pixel at column x and row y. The source pixel at column i and row j is:

1. x = truncate(MW × i / (2w)) and y = truncate(MH × j / (2h));
2. t = entry `truncate(y / 32) × truncate(mapWidth / 2) + truncate(x / 32)` of the TNT's map of 32-pixel tiles (16-bit
   entries), or 0 when that entry is not below the TNT's tile count;
3. the pixel is column `x mod 32`, row `y mod 32` of tile t.

#### The seen picture

On each radar snapshot of `SIM_EVENT_RADAR_MAPPED`, the module rewrites all of `RADAR MAPPED`. Each pixel at column j
(0 to w − 1) and row i (0 to h − 1) reads the cell record at index `truncate(i × GH / h) × GW + truncate(j × GW / w)`:

| Cell | Pixel |
| --- | --- |
| hidden | colour 0 |
| in sight | P(j, i) |
| mapped, out of sight | G(P(j, i)) |

The cell records' three values are those that `docs/sim-events.md` defines for `SIM_EVENT_RADAR_MAPPED`. They mean
the same as the view's `VIEW_SIGHT_HIDDEN`, `VIEW_SIGHT_IN_SIGHT` and `VIEW_SIGHT_MAPPED`, even though the numbers are
different (`combat-deaths`, frames 33, 63 and 333: every changed pixel is P, G(P) or 0, and the cells are uniform
under this index).

#### Pixels items

The three targets change pixels without drawing items. Each change is reported as one `pixels` item:

```text
pixels <target> x0 y0 x1 y1 @<target>:<x1−x0>x<y1−y0>:<hash>
```

Here the target's name is written as a display-log name (`RADAR%20MAPPED`), the hash is that of the picture's pixels as
`docs/display-log.md` defines, and the module gives the picture with `Picture`. The area is the box of the pixels that
differ from the target's content at the last `pixels` item of that target, or at its making:

- y0 and y1 − 1 are the first and the last row that has a differing pixel;
- x0 is the least first differing column of those rows;
- x1 − 1 is the greatest last differing column of those rows.

There is no item when no pixel differs (`ui-dialogs` has seen-picture items at ticks 0 and 60 only).

**At the load (frame 2, tick 0).** The module draws the load's minimap pictures in the first frame that carries
tick 0's snapshots: the map's picture, one rewrite of the seen picture from tick 0's radar snapshot of
`SIM_EVENT_RADAR_MAPPED`, and one composition (section 4.6, "The composition") from tick 0's snapshot of
`SIM_EVENT_RADAR_UNITS`. None of these are items. The stored data has them in frame 2, the second of the three loading
frames with no view (frame 1 holds no `RADAR` item), so tick 0's snapshots must reach the module in frame 2 exactly. That timing is asked of #1401 in a
comment on that issue; until #1401 settles it, this is kit gap 1. Frame 4 (the first with a view) holds one
composition only, from tick 1's snapshot, and no `pixels RADAR` item. Frame 2 holds one `pixels` item each for `RADAR MAPPED`,
`RADAR PICTURE` and `RADAR FINAL`, each measured against the all-zero target. Every stored scenario, frame 2:

```text
pixels RADAR%20MAPPED 11 0 30 16 @RADAR%20MAPPED:19x16:0022cee5747ede64
pixels RADAR%20PICTURE 0 0 126 53 @RADAR%20PICTURE:126x53:70beeb2f346f3b79
pixels RADAR%20FINAL 11 0 30 16 @RADAR%20FINAL:19x16:1492a095e27341f7
```

They have no order among themselves. In the stored list `RADAR MAPPED`'s comes first and the other two come after the
loading screen's `pixels` items.

**In battle.** The `pixels` item of a seen-picture rewrite comes at its snapshot's place among the frame's items. A
composition reads `RADAR MAPPED`, so the order between the two counts. In a tick, the snapshot of
`SIM_EVENT_RADAR_UNITS` comes before that of `SIM_EVENT_RADAR_MAPPED`. So on such a tick the list holds the
composition from the old seen picture, and after it the `pixels RADAR%20MAPPED` item:

- `ui-click-select`, frame 33 (tick 30): item 6, `pixels RADAR%20MAPPED 8 3 32 18 ...`;
- `combat-deaths`, frames 33, 63, 333, 363, 393, 423, 453;
- `ui-scroll-groups`, frames 33, 93, 123, 153, 183, 213, 243, 603, 633.

#### The composition

On each radar snapshot of `SIM_EVENT_RADAR_UNITS`, the module draws on `RADAR FINAL`, with the clip the whole target
(0, 0) to (w − 1, h − 1). The items come in this order.

**1. The seen picture:** `blit RADAR%20FINAL 0 0 w h RADAR%20MAPPED 0 0`.

**2. Each unit record, in the snapshot's order.** X is the record's whole x and Y its scaled y:

```text
x = truncate(X × w / MW)
y = truncate(Y × h / MH)        (Y can be negative; the division truncates toward zero)
```

For the record, in this order:

1. `sprite RADAR%20FINAL ... anims/fx.gaf:radlogo:<colour> x y`, where the frame index is the record's colour. This
   item is left out when the record has the recently-damaged flag and the blink is off.
2. When the record's id equals the hover unit's id (section 4.7, both as 16-bit numbers):
   `sprite ... anims/fx.gaf:radlogohigh:0 x y`. This item is drawn even when item 1 was left out.
3. When the unit is in the selection (section 4.7, as it stands when the composition is made):
   - when the record has the shows-ranges flag, a `circle ... x y R <colour>` for each of the record's radar
     distance, sonar distance, radar jam distance and sonar jam distance that is not 0, in that order:
     - `R = truncate(w × distance / MW)`;
     - the colour is colour 10 for the two distances and colour 12 for the two jam distances.
   - when the record has the has-interceptors flag, for each of its weapon records 0, 1, 2 whose interceptor byte is
     not 0, with `R = truncate(w × (coverage − 512) / MW)`:
     - if its stocked byte is not 0: `circle_dashed ... x y R <colour 15> 32 <blink>`, where blink is 1 when
       on and 0 when off;
     - otherwise: `circle ... x y R <colour 15>`.
4. The record's **hot spot** is set to the screen point (px + x, py + y) with the record's id. Every record has one,
   whether or not its sprite was drawn. The hot spots of a composition replace those of the one before.

The pictures: `radlogo` frame 0 is 4 by 4 with offset 1, 1, so its area is `x−1 y−1 x+3 y+3` cut to the target.
`radlogohigh` frame 0 is 6 by 6 with offset 2, 2.

Shown by:

- `ui-click-select`, frame 4: `sprite RADAR%20FINAL 18 7 22 11 anims/fx.gaf:radlogo:0 19 8`;
- frame 14 (the hover blip after the unit's blip);
- `ui-scroll-groups`, frame 93: two records at 21 10, the first hovered, and two equal range circles
  `circle RADAR%20FINAL 4 0 33 24 18 9 14 233`;
- `ui-antinuke-range`, frame 3612: `circle_dashed RADAR%20FINAL 0 0 74 53 21 10 52 255 32 1`;
- `orders-air-fights` and `ui-dialogs`: frame index 1 for player 1's units.

The jam circles and an undashed interceptor circle (Unrecorded).

**3. Each projectile record, in the snapshot's order:**

```text
x = truncate(w × X / MW),  y = truncate(h × Y / MH)
```

where X and Y are the record's x and y. Kind 1 draws `pixel RADAR%20FINAL x y x+1 y+1 x y <colour 14>`
(`orders-air-fights`, from frame 117: 72 items, all 194). Kind 2 draws
`sprite ... anims/fx.gaf:nuclogo:<colour> x y` with the record's colour (Unrecorded).

**4.** The minimap becomes stale (section 4.6, "The screen copy").

#### The blink

After all of a tick's compositions, once for each tick:

- when the blink count is above 0, it drops by 1;
- otherwise it becomes 7 and the blink turns over (off to on, on to off).

A frame with 0 steps does not change it. So the compositions of tick t see the blink on exactly when
truncate((t − 1) / 8) is odd. `orders-air-fights`: a damaged unit's blip is missing at ticks 129 to 136, shown at
137 to 144, missing from 145, and so on.

#### The screen copy

The module keeps a **stale mark**. These set it:

- each composition;
- each seen-picture rewrite;
- every write of the camera's scroll (section 4.7, "The camera"): the centring of section 4.6, "Input"; each tick's
  camera step toward its target whenever the scroll differs from the target, with a follow or without one (after `n`
  or code 228 too); every frame of a mouse scroll; the scroll by keys or edges when it moved; and a restored or start
  position;
- each frame of the options menu's opening light-bar animation.

When the module draws the side panels of a battle frame with the mark set, it clears the mark and draws, after
`PANELBOT` and with the whole screen as the clip:

1. `blit screen px py px+w py+h RADAR%20FINAL px py`;
2. the outline: `outline screen rx0 ry0 rx1+1 ry1+1 rx0 ry0 rx1 ry1 <colour 14>`, cut to the screen and not to
   the minimap.

With (sx, sz) the camera's scroll when the frame draws (step 5 of section 4.1, the `terrain` item's scroll), and VW and VH the battle
view's width and height (512 and 416):

```text
rx0 = truncate(w × sx / MW) + px
ry0 = truncate(h × sz / MH) + py
rx1 = truncate(w × 16 × truncate(VW / 16) / MW) + rx0 − 1
ry1 = truncate(h × 16 × truncate(VH / 16) / MH) + ry0 − 1
```

Every frame with steps of every stored scenario has exactly one screen copy and one outline. Every outline matches this
formula with its frame's `terrain` scroll: `ui-click-select`, frame 4, scroll 304 32, gives
`outline screen 10 37 28 51 10 37 27 50 194`.

Frames with 0 steps have neither (`ui-dialogs`, frames 15 to 19), except while the options menu opens: `ui-dialogs`,
frames 34 to 36, have the copy and the outline but no composition. Frames 1 to 3 have neither.

#### Input

These rules apply in battle, to the one mouse event the battle view handles in step 6 of a frame (section 4.7,
"Which mouse event"): the frame's first button event, or a move to the pointer when the frame has none. Its window
point is (mx, my).

The **mouse is on the minimap** when (mx, my) is in the minimap rectangle and no box selection is being drawn (section
4.7). Then the **ground point under the mouse** is:

```text
X = truncate((mx − px) × MW / w),  Z = truncate((my − py) × MH / h)
```

placed on the terrain as section 4.7 places a ground point. An order given by a click on the minimap goes to that
point:

- `ui-left-click-orders`: `m` at tick 60, then a left press at 64 64 at tick 62, gives the command at tick 63:
  `ORDERS_GROUP_COMMAND ... mode 2 ...` with x whole part 1804 and z whole part 794;
- interface type 1: a right press on the minimap gives the default order at that point (Unrecorded);
- interface type 0: a left press on the minimap in the default order mode is the left click of section 4.7 at that
  point (Unrecorded).

**The minimap drag** is a mode of the module.

| Interface type | The drag starts on | The drag ends on |
| --- | --- | --- |
| 0 | `mouse right down` on the minimap while the order mode is the default one | `mouse right up` |
| 1 | `mouse left down` on the minimap while the order mode is the default one and the mouse is not over the battle view | `mouse left up` |

- With interface type 0, a `mouse right down` while another order mode is set only returns to the default order mode.
- The frame that handles the starting press only starts the drag: it sets the cursor to the normal one (section 4.7)
  and does not move the camera.
- In each later frame of the drag whose event is not the ending release, the module centres the camera on (mx, my).
  In a frame with no button event that event is the move to the pointer, which is still the press point when the mouse
  has not moved. mx and my may be outside the minimap then:

  ```text
  scrollX = truncate(MW × (mx − px) / w) − VW / 2
  scrollZ = truncate(MH × (my − py) / h) − VH / 2
  ```

  The module then clamps them to 0 to MW − VW and 0 to MH − VH. They become the camera's scroll and its target, and
  any follow of a unit or a shot stops (section 4.7). The minimap becomes stale.
- The frame whose event is the ending release ends the drag without centring.
- The centring happens after the frame's draw, so the frame's own `terrain` item and outline still show the old
  scroll. The new scroll is the `Scroll` call of the next frame's tick (section 4.1, step 1), one more than the tick of
  the event's input line.

Shown by:

- `ui-scroll-groups` (type 1): press at 40 40 at tick 151, then moves at ticks 152, 153 and 154 and the release at
  155. This gives `153 scroll 1435 189`, `154 scroll 1999 756` and `155 scroll 2563 1088`. In frames 156 to 158 these
  are the `terrain` scrolls, and the outline becomes `50 42 67 55`, `70 62 87 75` and `90 74 107 87`.
- `ui-right-click` (type 1), press at tick 101, move to 100 90 at 102, release at 103: `103 scroll 2563 1088`. The
  press point is never centred.
- `ui-left-click-orders` (type 0), right press 64 64 at 71, move to 100 90 at 72, release at 73:
  `73 scroll 2563 1088`.

**The hover from the minimap.** When the mouse is outside the battle view and in the minimap rectangle, the hover unit
(section 4.7) is decided by the hot spots of the last composition:

- the record whose hot spot is nearest to the mouse, with the squared distance below 4;
- among equal distances, the first in the snapshot's order;
- none when no hot spot is that near.

(Unrecorded: every stored `radlogohigh` comes from a hover over the battle view.)

### 4.7 Selection, the cursor and the keys

Words used in this part (with those of section 4.1). The game types are those of `docs/sim-events.md`, Terms.

- **The battle view** is the screen rectangle from (128, 32) to (639, 447), both corners included; it is 512 pixels
  wide (**VW**) and 416 high (**VH**). **MW** and **MH** are the map's extent of section 4.6.
- **The scroll** (sx, sz) is the camera's, as the `Scroll` record gives it.
- **A unit** is an entry of the view's `units`; "unit i" is the unit whose `id` is i. Its position (x, y, z) is 16.16;
  its whole position (ux, uy, uz) is each shifted right by 16 with the sign kept. **Its type** is the unit definition
  its `unitDefIndex` names (`docs/view.md`, "Loaded data"), read from its FBI file.
- **An own selectable unit** is a unit with `VIEW_RELATION_CONTROLLED` and `VIEW_RELATION_SELECTABLE` set.
- **The controller's range** is the slots of the unit table that belong to the controller: first slot F, M slots
  (kit gap, #1402 item 13). The stored scenarios have F = 1 for player 0.
- **The selection** is a set of units the module keeps. **The visit mark** is a mark per unit the module keeps.
- **The order mode** is a number the module keeps: 1 (default) or the mode of an order button or order character of
  section 4.4 (2 move, 3 attack, 4 special attack, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 11 teleport, 12
  reclaim, 13 capture, 14 build site). **Stay in mode** is a mark the module keeps. **Back to default** means: the
  order mode becomes 1, stay in mode is cleared, and the `STOP` button's group status is cleared (section 4.4).
- **The interface type** is 0 or 1; it is 0 at the start, and the console line `+iface 0` or `+iface 1` sets it.
- **Truncate**: drop the fraction, toward zero. **Floor shift**: shift right with the sign kept (rounds down).
- **The ref of unit i** is as section 2 says (#1402 item 12).

#### Which mouse event

In step 6 of a frame the battle view handles one mouse event: the first button event of this frame's events that no
gadget of section 4.3 took; when a gadget took one, the first event if it was a release and else the next. With no
button event left, it handles a **move** to the pointer. So every frame handles exactly one event, and a held box or
a minimap drag follows the pointer frame by frame. Its **time** is its frame's tick.

#### The cursor's ground point

From the event's window position (mx, my):

- **On the minimap** (section 4.6, the minimap rectangle, while no box is held): the minimap ground point of section
  4.6 gives (X, Z).
- **Otherwise**: X = sx + clamp(mx, 128, 639) − 128 and Z = sz + clamp(my, 32, 447) − 32. The mouse is **on the battle
  view** when (mx, my) is inside the battle view.
- The mouse is **on either** when it is on the minimap or on the battle view.

The **ground point** placed under (X, Z): clamp X to 0 .. MW − 1 and Z to 0 .. MH − 1. With H(x, z) = the larger of
the map's ground height at (x, z) and the view's `seaLevel` (both whole pixels), and T = Z rounded down to a multiple
of 16, try for k = 128, 112, ..., 16, 0 the row R = T + k and its screen row S = R − floor shift(H(X, R), 1); the first
k with S ≤ Z is the **found row**. With no found row, the point is (X, H(X, T), T). With a found row R and S1 = S, take
R2 = R + 16 and S2 = R2 − floor shift(H(X, R2), 1); when S1 < S2 and Z ≥ S1, or when Z ≤ S2, the point's z is
R × 65536 + truncate(((Z − S1) × 1048576) / (S2 − S1)) in 16.16 and its height is H at that z's whole part; otherwise it
is (X, H(X, R), R). The result, in 16.16 (x = X × 65536, y = height × 65536), is **the cursor's ground point** P, with
whole parts (PX, PY, PZ).

**The map's ground height** at (x, z) is the result of `GetGroundHeight` of `specs/map.md`, section 4, for the point
whose whole x is x and whose whole z is z: the four cell heights around the point, blended by the point's position in
its cell, and −1 for a point in the last column or the last row of cells. The cell heights are those of the map's TNT
file, read through the files service (the map's file of section 4.6), one per cell of 16 pixels; the module keeps them
from the match's load. The interface takes it only at the rows R and R2 of the search above, at the column X, and at
the z of the found point.

`ui-keys`, tick 22: the press at 470 310 with the scroll 304 32 gives P = (646, 1, 310) (the `pos` of the command
stamped 23).

#### The visible list

Rebuilt after step 4 of every frame, before the draw, and by the key `n`. A unit is in it, in `id` order, when its owner is the viewer or
it is in `units` (which holds only units the viewer sees), and its screen box overlaps the battle view (edges
included). With f and g the type's footprint in cells along x and z, and m the highest point of the type's 3DO model
(whole pixels):

```text
left   = ux − 8 f − sx + 128          right  = ux + 8 f − sx + 128
top    = (uz − 8 g − sz) − floor shift(uy + m, 1) + 32
bottom = (uz + 8 g − sz) − floor shift(b, 1) + 32
```

where b = uy, lowered to the height of the unit's map cell (the TNT's height of the cell (floor shift(ux, 4),
floor shift(uz, 4)), not blended) when the unit's `ground` is 0 and that height is below it.

#### The hover unit

Set at the start of step 6 when the mouse is on either and the order mode is not 14 on the battle view; otherwise it
keeps its value (a stale hover unit is still the target of orders and keys).

- **On the battle view**: among the units of the visible list whose screen hull holds the point (mx, my), the one with
  the smallest pick size; the first in `id` order wins a tie; none gives no hover unit. The **pick size** is
  `((sizeY × 32768) >> 16) + sizeZ`, multiplied by sizeX and shifted right by 16 (64-bit products), where sizeX and
  sizeZ are 16 × the footprint in 16.16 and sizeY the model's height in 16.16.
- **The screen hull**: take the bounding box (lo, hi) of the vertices of the root piece of the type's 3DO model (the
  model with x and z negated, the box starting from 0 0 0, and only when the piece has more than 2 vertices). Its four
  corners at lo.y, (lo.x, lo.z), (hi.x, lo.z), (hi.x, hi.z), (lo.x, hi.z), are each rotated by the unit's angles: (x, y)
  by its bank, then (that y, z) by its pitch, then (that x, that z) by its heading, with the 16-bit-angle rotation of
  the battle spec. The bank is not in the view (kit gap, #1402 item 14); until it is, the module uses 0. A rotated
  corner v gives the screen point

```text
X = whole(v.x + x − sx × 65536) + 128
Y = whole(z − sz × 65536 − v.z) − floor shift(whole(v.y + y), 1) + 32
```

  where whole() is the floor shift by 16 taken as a signed 16-bit value. The point is in the hull when it is inside
  the quadrilateral of the four points.
- **On the minimap**: the hot spot nearest to (mx, my) with dx² + dy² < 4 (section 4.6).

#### The cursor modes and pictures

The cursor mode is a number from 1 to 20; each names an entry of `anims/cursors.gaf`:

| Mode | Entry | Mode | Entry |
| --- | --- | --- | --- |
| 1 | `cursorattack` | 11 | `cursorreclamate` |
| 2 | `cursorairstrike` | 12 | `cursorload` |
| 3 | `cursortoofar` | 13 | `cursorunload` |
| 4 | `cursorcapture` | 14 | `cursormove` |
| 5 | `cursordefend` | 15 | `cursorselect` |
| 6 | `cursorrepair` | 16 | `cursorfindsite` |
| 7 | `cursorpatrol` | 17 | `cursorred` |
| 8 | `cursorpickup` | 18 | `cursorgrn` |
| 9 | `cursorteleport` | 19 | `cursornormal` |
| 10 | `cursorrevive` | 20 | `cursorhourglass` |

At the start of step 6: in order mode 14 on the battle view the placement of section 4.4 sets the mode; else, when the
mouse is on neither, the mode is 19; else the hover unit is set and the mode is **the resolve** with the order mode.
The event's handling below may set it again. The cursor line of the next frame shows it (`ui-debug-keys`, frame 54:
`cursorattack 294 290`, the commander selected and an enemy under the cursor; frame 57: `cursormove`).

**The resolve**: let T be the hover unit and S the selection minus T.

- S empty: 15 when the order mode is 1 and T is an own selectable unit; else 19 (`ui-click-select`, frame 14:
  `cursorselect`).
- Otherwise the smallest **order cursor** of (the order mode, u, T, P) over the units u of S.

#### The order cursor of one unit

For a unit u of type D, a target T (or none) and the ground point P. **Friendly**: T exists and the entry of the view
player's `allied` for T's owner is set (a player is allied with itself). **Enemy**: T exists and is not friendly.
**Mobile**: `immobile` is 0. **Airborne**: bits 0x3 of the unit's `flags` equal 2. The view gives these bits for the
viewer's own units only (kit gap, #1402 item 17); until the kit gives them, the module treats every unit that is not
the viewer's as not airborne, which is not exact (Qi7). **Top**: uy plus the type's model height. The FBI keys
below are read as integers, 0 when absent.

| Order mode | Result |
| --- | --- |
| 3 attack | `canattack` and D's first weapon (FBI key "weapon1") has `dropped`: 2. Else `canattack`: when u is mobile 1; else with T, 1 when the first weapon reaches T and 3 when not; without T, 3 when the first weapon does not reach P from u's position or has `toairweapon`, else 1. Else 19. |
| 9 patrol | `canpatrol`: 7; else 19. |
| 8 repair | u can repair T: 6; else 19. |
| 7 guard | `canguard`, friendly, and (D has `canfly` or T's type has not): 5; else 19. |
| 12 reclaim | `canreclamate` and the feature under P is reclaimable and in sight: 11; else T exists and u can reclaim T: 11; else 19. |
| 13 capture | `cancapture` and T's owner is not u's: 4; else 19. |
| 6 load | T exists and u can load T: 8 when D has `canfly`, else 12; else 19. |
| 5 unload | `canload`: 13; else 19. |
| 14 build site | D has a build menu (section 4.4) and u is mobile: 16; else 19. |
| 4 special attack | `candgun`: 3 when the owner's stored energy is below the third weapon's (FBI key "weapon3") `energypershot` or its stored metal below its `metalpershot`, else 1; else 19. The stores are the owner's `ViewPlayer.energy` and `metal`, which the view gives for the viewer only. |
| 11 teleport | 9. |
| 2 move | not `canmove`: 19. `canresurrect` and the feature under P is reclaimable and in sight: 10. No T or u not mobile: 14. `cancapture` and enemy: 4. Enemy and u can reclaim T: 11. Friendly and u can repair T: 6. D has `canfly` and T's type has `isairbase`: 13. u can load T: 8 when `canfly`, else 12. `canguard` and friendly: 5. Else 14. |
| 1, interface 1 | T an own selectable unit: 15. Enemy: 17. Friendly: 18. `canresurrect`, then `canreclamate`, with a reclaimable feature under P in sight: 18. Else 19. |
| 1, interface 0 | `canattack` and enemy: the result of mode 3. `canreclamate` and enemy: the result of mode 12. T exists, u can repair T and T's `buildLeft` is not 0: 6. T an own selectable unit: 15. `canresurrect` with a reclaimable feature under P in sight: 10. `canreclamate` with one: 11. Else 14 when `canmove`, 19 when not. |
| any other | 19. |

The rows are tried in their order, and the first that applies gives the result.

- **The feature under P**: the feature of `features` whose anchor cell and footprint (its feature definition's
  `footprintx` and `footprintz`) cover the map cell (truncate(PX / 16), truncate(PZ / 16)). It is **reclaimable** when
  its definition has `reclaimable` 1. It is **in sight** when the sight cell (floor shift of x by 5, floor shift of
  (z − floor shift(y, 1)) by 5, from P's 16.16 parts taken whole) lies inside `gridWidth` by `gridHeight` and its
  `sight` is not `VIEW_SIGHT_HIDDEN` (Qi2).
- **Can repair**: T exists; D has `canreclamate`; T's `health` is not T's type's `maxdamage`; T is not airborne; when
  D has `canfly` and not `amphibious`, T's top is at or above `seaLevel`; when D lacks `canfly`, T's top is at or above
  `seaLevel` minus D's `maxwaterdepth`.
- **Can reclaim**: D has `canreclamate`, T is not airborne and T's type lacks `cancapture`.
- **Can load**: T's type lacks `cantbetransported`; D has `canload`; fewer units than D's `transportcapacity` have
  u's id plus one as their `carrier`; T is mobile; T's type's footprint x is at most D's `transportsize`; T is not
  airborne; when D lacks `canfly`, T's type's `minwaterdepth` is below 0; T's y plus T's model height (16.16) is above
  `seaLevel` × 65536; T's `buildLeft` is 0.

The footprint, `maxwaterdepth` and `minwaterdepth` of a type are those of its `movementclass` entry of
`gamedata/moveinfo.tdf`, or of the FBI's own keys of those names when it has no `movementclass`.

**Reach to a unit** (u's weapon W, target T; W's `range` R, default 32767): with dx and dz the differences of the
16.16 x and z of T and u, the **distance test** is `(dx × dx >> 32) + (dz × dz >> 32) ≤ R × R` (64-bit products, each
shifted sum part truncated to 32 bits).

- W has `waterweapon`: no when T's type lacks `floater` and T's uy is above `seaLevel`; no when T's type has
  `canhover` and floor shift(T's model height, 1) + T's uy is above `seaLevel`; else the distance test.
- Otherwise: no when u's top is at or below `seaLevel`, or T's top is at or below it; no when W has `toairweapon` and
  T is not airborne; no when W has `ballistic` and the launch test fails for T's position minus u's; else the distance
  test.

**Reach to a point** (from u's position to P): no when the distance test fails; yes when W has `waterweapon`; no when
u's top is at or below `seaLevel`; no when W has `ballistic` and the launch test fails for P minus u's position; else
yes.

**The launch test** of a difference (dx, dy, dz) in 16.16, with W's speed V = truncate(`weaponvelocity` ×
2184.5333333333333), its angle A = `minbarrelangle` (default −11.25) × π / 180 as a 32-bit float, and the view's
`gravity` g, in double precision:

```text
d = hypot(dx, dz);  D = d²;  s2 = V²;  h2 = dy²;  sum = h2 + D
disc = ((s2 + 2 g dy) s2 + h2 g²) D² − D² g² sum
fails when disc < 0
e = (s2 + g dy) D;  high = (√disc + e) / (2 sum);  low = (e − √disc) / (2 sum)
aH = acos(√high / V) when high > 0, else π/2;  aL = acos(√low / V) when low > 0, else π/2
passes when A < aH ≤ π/4, or else when A < aL ≤ π/4; fails otherwise
```

#### The left button

The battle view handles its event by the first rule that applies:

1. **A minimap drag** is held (section 4.6): the release of the button that started it (right in interface 0, left in
   interface 1) ends it; any other event centres the camera on the minimap point (section 4.6).
2. **A mouse scroll** is held: it steps (section 4.7, "The camera").
3. **A right press**: section 4.7, "The right button".
4. **The order mode is not 1**: a left press is **the click** at once; other events do nothing.
5. **A box is held**: a left release ends it (below); any other event sets the box's end to (PX, PY, PZ).
6. **A left press**: on the battle view, the box starts: its start and end are (PX, PY, PZ), its start time the
   event's time, and the cursor mode is 19. On the minimap: interface 1 starts a minimap drag and sets the mode to 19;
   interface 0 makes **the click** at once.

**The end of a box.** The box ends. When the release's time is less than the start time plus 25, and the start and
the end (the end as the frame before set it) differ by less than 32 in X and in Z, it is **the click**. Otherwise it is
**the box selection**; when that leaves no unit selected, **clear the selection**.

**The click**:

- order mode 14: the build placement of section 4.4;
- cursor mode 15: **select the hover unit**;
- cursor mode 17 or more: in interface 1 with order mode 1, **clear the selection**; else nothing;
- otherwise: **give the order** with the order mode and P. Then, when the event's Shift is held, stay in mode is
  set; else back to default. In every frame, step 6 also goes back to default when stay in mode is set and Shift is
  not held.

**The box selection.** The box's two corners on the screen, with the current scroll, are
(X − sx + 128, Z − floor shift(Y, 1) − sz + 32), ordered so that the first is the smaller in each axis. Without Shift,
the selection is cleared first. Every own selectable unit of the controller's range whose point
(ux − sx + 128, uz − sz − floor shift(uy, 1) + 32) is inside the box, edges included, is selected, or toggled with Shift.
Then every unit's visit mark is cleared and the own units of the visible list are marked. When at least one unit lay in
the box, the side panel's refresh is set (an empty box sets none). When the selection then holds
one unit, `Play` its select speech (the sound spec); more than one: `Play` `SelectMultipleUnits`; none: the box
selection reports no unit. `ui-drag-select`: the box from 300 270 to 430 350 at tick 15 gives `16 select 2,3,4` and
`15 play SelectMultipleUnits`; with Shift, `46 select 2,3,4,5`; an empty box, `75 select -`.

**Select the hover unit**, only when it is an own selectable unit: with Shift, toggle it, and `Play` its select speech
when it became selected; otherwise clear the selection, mark the own units of the visible list visited, select it and
`Play` its select speech. `ui-click-select`: `13 select 1`, `23 select 2`, with Shift `34 select 2,3`, the speech
`34 play_file servtny2.WAV`.

**Clear the selection**: every unit leaves the selection and loses its visit mark, and the side panel returns to its
first layout and closes the build menu (section 4.4). `ui-click-select`: `53 select -`.

Every change here and in the keys below that selects a unit sets the side panel's refresh (section 4.4). Clearing the
selection (here, by Esc, and by code 188 when no own unit is in the visible list) sets none.

#### Giving an order

`Send` one `ORDERS_GROUP_COMMAND` (`OrdersGroupCommand`, 112 bytes, every byte 0 first):

| Field | Value |
| --- | --- |
| `h.kind` | `ORDERS_GROUP_COMMAND` (297) |
| `h.unit` | the ref of unit F, the first slot of the controller's range, live or not (kit gap, #1402 item 13) |
| `mode` | the order mode of a click, 1 for a right-button order, 0 for an order a key gives |
| `type` | 0, or for `mode` 0 the order type of the key (38 self-destruct; 45 stop, from section 4.4) |
| `queue` | 1 when the Shift of the mouse event the battle view handles in the frame is held, else 0; for a key order too, the Shift of that mouse event, not the keyboard's Shift when the code is handled (Qi8) |
| `target` | the ref of the hover unit, or 0 |
| `hasPos`, `pos` | 1 and P (16.16 x, y, z) for a click; 0 and zeros for a key order |
| `params` | 0, 0 |
| `units` | bit i set for each unit of the selection in slot F + i |

The command is sent whether or not the selection holds a unit (Unrecorded with an empty selection).
`ui-keys`: `23 ORDERS_GROUP_COMMAND unit 1 mode 3 type 0 queue 0 target - hasPos 1 pos 000086020000010000003601`,
`33 ... mode 9`, `44 ... mode 2 queue 1` (Shift), `63 ... mode 4`; `ui-right-click`: `62 ... mode 1 ... target 252`;
`ui-groups`: `72 ... units 06...` (units 2 and 3 with F = 1).

#### The right button

On a right press:

- order mode not 1: back to default, and nothing else (Unrecorded);
- interface 0, on the battle view: with Ctrl, start a mouse scroll (Unrecorded); without, clear the selection;
- interface 0, on the minimap: start a minimap drag (section 4.6) and set the cursor mode to 19 (`ui-left-click-orders`,
  ticks 71 to 73: `73 scroll 2563 1088`);
- interface 1, on either: give the order with mode 1 and P (`ui-right-click`, ticks 21 and 61; `ui-scroll-groups`,
  ticks 42 and 45 with Shift, `queue 1`). On the minimap this orders a move to the minimap point (Unrecorded).

#### Key codes

The module turns key and character events into key codes:

- A character event gives its character's code (Enter 13, Esc 27, Tab 9, letters as typed).
- A key press of an arrow gives 245 up, 247 down, 244 left, 246 right; Insert 238, Delete 239, Home 240, End 241,
  Page Up 242, Page Down 243; Pause 248; F1 to F12 give 226 to 237, or 206 to 217 with Ctrl held.
- With Ctrl held: a digit key gives its key code plus 148 (Ctrl+1 is 197, Ctrl+0 is 196), a letter key its key code plus
  105 (Ctrl+A is 170, Ctrl+Z is 195); the keys 186 to 192 give `;`, `=`, `,`, `-`, `.`, `/`, `` ` ``; 219 to 222 give
  `[`, `\`, `]`, `'`.
- While Alt is held, a digit key gives the digit's character and a letter key the lower case letter, without Ctrl too.
- Every other key press gives no code (`ui-keys`, tick 70: `key down esc` does nothing).
- The pending keys hold at most 29 codes; a code made while 29 wait is dropped.

#### The game keys

Each pending code does the following; "Shift" is Shift held when the code is handled.

| Code | Effect |
| --- | --- |
| 27 | When the options menu is open, it closes (section 4.3). Else when the order mode is not 1, back to default. Else clear the selection. |
| 197 to 205 | **Make group** n = code − 196, then `Play` `CREATESQUAD`. |
| `1` to `9` | With Alt held, **recall group** n, then `Play` `SELECTSQUAD`; without, the build menu page n − 1 (section 4.4). The option that swaps the two is off in every stored scenario. |
| 210 to 213 | `Play` `SELECTSQUAD`; camera slot code − 210 takes the scroll. |
| 230 to 233 | `Play` `SELECTSQUAD`; restore camera slot code − 230 (section 4.7, "The camera"). |
| `!` `#` `*` `` ` `` `~` | Toggle the health bars and group digits (the battle spec). |
| `,` `.` | The build menu's page back, forward (section 4.4). |
| 248 | `Pause` with the other state (the frontend spec). |
| 226 | With Shift, the bottom panel follows the hover unit (section 4.5), and with no hover unit its follow stops; without Shift, the unit info dialog. |
| 9 | Game type 3: the tab menu opens or closes (section 4.8.5); while it cannot open, Tab does nothing. Other game types: as 227. |
| 227 | With Shift, as 226 for the builder line (its follow stops with no hover unit); without, the options menu, once. |
| 228 | Centre on the next message's unit (section 4.7, "The messages"). |
| 229, 237 | 229 toggles an option with no stored effect; 237 empties the message list. |
| 236 | When debug keys are allowed (`debug_keys 1`), toggle **debug mode**; turning it off also turns debug info off and sets the debug overlay number to 0. While debug mode is on, the quick keys and hot keys of section 4.3.11 are off. |
| 215, `\` | With debug keys allowed: film capture, the debug console (Unrecorded, no effect on the logs). |
| 170 | Add every own selectable unit to the selection; back to default. |
| 171, 174 to 187, 189 to 194 | **Select a category** `CTRL_` plus the letter (code − 105), adding with Shift. |
| 172 | Select the category `CTRL_C`; then the camera follows the last own unit, in `id` order, whose type is in the category `Commander`. |
| 195 | Add every own selectable unit whose type is the type of a selected unit; back to default. |
| 173 | **Self-destruct**. |
| `h` | Game type 3: the share dialog (frontend spec). |
| `n` | **The next unit** (section 4.7, "The camera"). |
| 188 | Clear the selection; then select the own selectable units of the visible list; when there is any, back to default. |
| `t`, `T` | The camera follows the next, previous selected unit (section 4.7, "The camera"). |
| 13 | `Play` `SMALLBUTTON`; open the chat line (`display-chat-dither`: `11 play SMALLBUTTON` for Enter at tick 10). |
| `-` `_`, `+` `=` | Unless debug mode is on or the local player is watching: the game speed down by 1 (not below 1), up by 1 (not above 20), a request to the driver with no call of the interface (Qi5); when the speed changes, the same message entry as the `GAME` slider of section 4.8.3 (`Game Speed Normal`, translated, with no line feed, when the new speed is 10; otherwise the translated `Game Speed`, two spaces, `+` when the difference from 10 is positive or a space when it is negative, the difference as a signed decimal (so `-1` for 9), then a line feed; key 2, player 10) goes into the ring (Unrecorded). |

In debug mode every code also does its **debug key** after the effect above (Qi5).

`ui-scroll-groups` shows Ctrl+F5 at 171 (`172 play SELECTSQUAD`), F5 at 200, `n` at 210, `t` at 220, Ctrl+C at 281,
Ctrl+Z at 291 (no change), Ctrl+A at 301 (`303 select 1,2`), Ctrl+S at 311 (no change), Ctrl+V at 321 (`323 select -`).

**Make group n.** For each live unit of the controller's range in `id` order: a selected unit gets `Send`
`AI_SET_SQUAD` (`AiSetSquad`: the ref of the unit, squad n); an unselected unit whose `group` is n gets one with squad 0.
Then `Group(n, units)` with the units that are now in group n: the selected ones (the view's `group` shows them from
the next frame). The selection does not change. `ui-groups`: `22 group 1 2,3`, `23 AI_SET_SQUAD unit 2 squad 1`,
`23 AI_SET_SQUAD unit 3 squad 1`; `ai-squads`: groups 6, 3, 2, 7, 8 and 9; `los-radar-cloak`: `32 group 9 2,3`. A squad
0 (Unrecorded).

**Recall group n.** First `Groupsel(n, units)` with the live units of the controller whose `group` is n. Then, among
own selectable units:

- when some unit of group n is in the category `CTRL_F` and some unit of group n has bit 0x80000000 of its `flags`
  set, the group's units not in `CTRL_F` are selected and its units in `CTRL_F` leave the selection (Unrecorded);
  otherwise every unit of group n is selected;
- without Shift, every one not in group n leaves the selection;
- back to default.

`ui-groups`: `62 groupsel 1 2,3` then `63 select 2,3`; `82 groupsel 2 4`, `83 select 4`; `ui-scroll-groups`:
`652 groupsel 1 2,3` then `653 select 3`, unit 2 not being selectable then.

**Select a category.** The category is a set of unit types (the side data's category masks). Each own selectable unit
whose type is in it is selected; without Shift, each other leaves the selection. Back to default.

**Self-destruct.** For each selected unit in `id` order with an order of type 38 among its `orders`: `Send`
`ORDERS_CANCEL` (`OrdersCancel`: the ref of the unit, type 38). When no unit had one: give the order with `mode` 0,
`type` 38, no position, `queue` from the Shift of the frame's mouse event (Qi8) and the hover unit as `target`. `ui-keys`: `83 ORDERS_GROUP_COMMAND unit 1
mode 0 type 38 ... hasPos 0`, then `93 ORDERS_CANCEL unit 1 type 38`.

**The debug keys**, in debug mode:

| Code | Effect |
| --- | --- |
| `i` | Toggle debug info. |
| `m` | The debug overlay number becomes (number + 1) modulo 5 (the battle spec). |
| `P`, `p` | No effect on the logs. |
| `]` | When there is a hover unit and its slot holds a live unit (a stale hover unit whose slot is empty sends nothing): `Send` `UNITS_FORGET_ATTACKER` (`UnitsEventHeader`: the ref of the hover unit). |
| `=` | For each player slot 0 to 9 in order whose `active` is set and whose `type` is 1, 2 or 3: `Send` `PLAYERS_SET_STORE` (`PlayersSetStore`: player, resource 0, add 0, amount its energy capacity as a 32-bit float), then the same with resource 1 and its metal capacity. The view gives the capacities of the viewer only (kit gap, #1402 item 15). |

`ui-debug-keys`: `47 PLAYERS_SET_STORE unit - player 0 resource 0 add 0 amount 1148846080` and three more for players
0 and 1; `53 UNITS_FORGET_ATTACKER unit 252`.

**The debug status line.** In debug mode the battle part draws, with the battle view as the clip, the font `comix`,
colours 255 and 254 and key 254: `FRATE: n` and a line feed at (131, 32), `[Release]` at (188, 32), and
`MODE DEBUG INFO ON` or `MODE DEBUG INFO OFF` at (494, 32), where n is the frame count of the last full second of frames
of 33 milliseconds (`display-debug-overlay`, frame 14: `text screen 131 32 176 46 comix 255 254 254 131 32 FRATE:%200%0A`;
frame 32: 19).

#### The chat line and `Console`

Code 13 opens the chat line `TALK.GUI` (section 4.3), unless the local player is watching: `display-chat-dither`,
frames 14 to 30. While it is open, character events go to its `TALK` gadget. When the line is sent: leading spaces
are dropped; a line that then starts with `+` is given to `Console`, `+` included, and nothing else: no message and no
sound (`display-chat-dither`: `+dither` typed from tick 12, Enter at 26; the line closes in frame 30, the dither of the
battle spec starts there, and the sound log has no `MessageArrived`). Any other line that is not empty is a chat
message: `<` + the local player's name + `> ` + the line (with `->` and the target's name before `> ` when the line
starts with a player's digit, `a` or `e` and a separator, which are then dropped), added to the messages with key 4
and player 10, so with no sound (Unrecorded). It publishes no command.

#### The messages

The messages are a ring of 30 places with a **write place** w and an **oldest place** o, both 0 at the start; the
entries are the places from o up to w, not including w, wrapping from 29 to 0. An entry holds a text (at most 63
characters), a tick, a key (0 to 15), a unit (0 for none), a player (a slot, or 10 for none) and two marks, **visited**
and **current**. With L the text-line count (10) and S the text scroll (10):

- **Adding** an entry: nothing when the text is empty or L is 0. Otherwise, when (w + 1) modulo L equals o, o advances
  by 1 (wrapping at 30) (Qi9); the entry is written at w with the frame's tick, keeping the visited and current marks that place had (all clear
  at the start: Qi10), and w advances by
  1 (wrapping at 30); then `MessageArrived` plays unless the entry's player is 10. The local chat line (key 4), the sim's
  messages (key 2) and unit speech texts (key 1, with the unit) are added with player 10; a chat line from another
  player (key 4 or 8) carries that player's slot.
- **Expiry**, once per tick after the tick: when o is not w and the tick of the entry at o plus (S + 1) × 30 is below the
  tick, o advances by 1 (wrapping at 30).
- **Code 228**: every entry's current mark is cleared. The first entry from o (in ring order) with a unit, not visited,
  whose unit is alive (bit 0x10000000 of its `flags`) gets both marks, and the camera aims at (ux − 256, uz − 208) of that
  unit, with no height term. When there is none, every visited mark is cleared and the search runs once more.
- **The draw**, in the battle part with the battle view as the clip: the newest L − 1 entries of the ring (all of them
  when there are fewer), oldest first. With the screen-chat setting on, each of them is drawn whatever its key; with it
  off, only an entry whose key is 1, 4 or 8. The setting is the saved setting `screenchat`, 1 (on) when none is saved,
  and the console command `ScreenChat` toggles and saves it; it is on in every stored scenario. The first drawn is at y 52 and each next one a `comix` height lower. The text is in `comix`,
  colour standard colour 10 for the entry with the current mark and standard colour 15 for the others, back 254, key
  254. For an entry whose player is not 10, that player's logo is drawn first, scaled into the square from (138, y)
  with side t = truncate(`comix` height × 0.8), and the text starts at x = truncate(138 + 1.5 × t); for player 10 there
  is no logo and the text starts at x 138.

No stored frame draws a message (Unrecorded).

#### The camera

The camera is the scroll, a target and a followed unit. **Clamp**: 0 ≤ sx ≤ MW − VW and 0 ≤ sz ≤ MH − VH. **A jump**
sets the scroll, clamps it and sets the target to it. **Aiming** sets the target and clamps it.

- **Edge and arrow scrolling**: each frame after step 4, the scroll moves by the step, the scroll speed times the
  milliseconds since the previous frame, at most 128. Left when the Left arrow is held or the pointer is at x 0 with y
  inside the screen, else right when the Right arrow is held or the pointer is at x 639; up when the Up arrow is held
  or the pointer is at y 0 with x inside the screen, else down when the Down arrow is held or the pointer is at y 479.
  The arrows count only while `TALK.GUI` is not open. A move is a jump and stops any follow. The frame input carries
  no frame time, so the step is 0 and nothing moves: `ui-scroll-groups` holds the pointer at x 639 from tick 60 and the
  arrows from 90 to 135 with no `scroll` record.
- **Centre on a point** (x, z, y) in 16.16: aim at (whole(x) − 256, whole(z − floor shift(y, 1)) − 208).
- **The start position**: jump to (x − 256, z − 208), where (x, z) is the start position whose `id` is 0, as
  `specs/mission.md` defines it (section 4, `GetStartPosition`, and "Loading the mission": the map's `StartPos`
  specials) (`1 scroll 304 32` on `The Pass`).
- **A camera slot** restore stops any follow and jumps to the slot, saved or not (Qi1).
- **The next unit** (`n`): the first live unit of the controller's range without a visit mark; when none, every mark
  is cleared and the first live one is taken. The camera aims at it; the visible list is rebuilt with the scroll as it
  is, its own units are marked and so is the unit.
- **Follow**: `t` follows the next selected unit after the followed one in the controller's range, wrapping; `T` the
  one before; none selected stops the follow. A minimap centring, a slot restore and the edge scroll stop it.
- **A mouse scroll** (Unrecorded): from its start, each frame jumps to ((mx − 320) / 4 + a, (my − 240) / 4 + b) × 16
  (truncated divisions), with (a, b) the scroll divided by 16 at the frame before; it ends when the event's right
  button is up.

**The camera at each tick** (step 1): while a unit is followed and alive (bit 0x10000000 of its `flags`), aim at it,
else stop following; then for each axis where the scroll is not the target, with d = scroll − target, the scroll
moves by −320 when d > 320, by 320 when d < −320, else becomes scroll − truncate(d / 2); then the shake of the battle
spec; then clamp. `ui-scroll-groups` from tick 212: 2243, 1923, 1603, 1283, 963, 643, 498, 425, 389, 371 toward 352;
`t` at 220 follows unit 1 from tick 222.

#### What deselects

At step 3 of each frame, a selected unit that is no longer an own selectable unit, or no longer in `units`, leaves the
selection; `SIM_EVENT_DESELECT_IF_INELIGIBLE` does the same for its unit and sets the side panel's refresh.

#### What the selection draws

In the battle part (the battle spec draws them): a selected unit's selection box, the outline of the four rotated
corners of its screen hull, just before the unit; with Shift held, the order overlays of the selected units, the
followed unit and the hover unit; and, while a box is held, the box in colour 15 (section 4.5).

### 4.8 The in-game dialogs

The dialogs a player opens over the battle: the pause, the options menu of F2 with its options panel and pages, the
exit menu and its yes-or-no question, the tab menu of a multiplayer game, and the share dialog. Each is a layer of the
widget kit (section 4.3), whose words this section uses (layer, open modes, handler, selected, key commands, keyboard
mode, changed flag, auto-close). "Plays S" means the sound call `Play` with the sound named S, as the sound log shows
it (`docs/sound-log.md`). The chat line is section 4.7. Which frame handles an input event is section 4.1; this
section says "in the frame that handles the event".

Words used here:

- The **pause request** is the module's own flag, asked of the driver with `Pause(1)` and `Pause(0)` each time it
  changes. Whether ticks run is the driver's; in every stored scenario the driver runs no tick while the request is
  on, so the frames drawn then have `steps` 0 and repeat the tick (`ui-dialogs`: frames 15 to 19 at tick 11, 30 to
  52 at tick 21, 93 to 123 at tick 61; `docs/presentation-interface.md`, "Pause").
- The **options flag** is a flag of the module: the F2 opening of the options menu, the tab menu's `OPTIONS` and each
  opening of `PREFS.GUI` (the options panel and every page opening, `UNDO` and `RESTORE` included) turn it on; the
  options menu's close, F2 again, Escape in the battle and a page's close turn it off.
- `gameType` is `PlayerView.gameType` (`docs/sim-events.md`, Terms: 1 campaign, 2 skirmish, 3 multiplayer).
- The **main layout** is the side panel's layer `<prefix>MAIN2.GUI` (section 4.4); "back to the main layout" closes
  layers from the top until the top layer is the main layout.
- The **option values** are module state that other sections read: the **interface type** (0 left-click, 1
  right-click: section 4.1), the **message lines** (0 to 30, "None" for 0), the **text scroll** time (seconds, 0 to
  20), the **scroll speed** (1 to 65), the **game speed** (1 to 21), the **unit chat** level (10) and **unit chat
  text** (0, 5 or 10). Their first values come from the player's saved settings; **Restore** sets message lines 10,
  text scroll 10, game speed 10, scroll speed 32, interface type 0, unit chat 10, unit chat text 5.

#### 4.8.1 Pause

In the frame that handles the key code of the Pause key, the pause request flips (`ui-dialogs`: the key at tick 10
turns it on, the frames of tick 11 from frame 14 show the game paused; the second press, `11.5`, turns it off and tick
12 follows frame 19). While the request is on, each frame draws `sprite screen 328 228 445 257
anims/igtitles.gaf:igpaused:0 384 240`: frame 0 of `igpaused` of `anims/igtitles.gaf` with its origin at
((screen width + 128) / 2, screen height / 2), integer halves, after the battle view's fog and before the layers are
blitted, with the clip of the battle view (`ui-dialogs`, frames 14 to 18, 29 to 52, 92 to 123). The options menu and
the exit menu turn the request on in `gameType` 1 and 2 (section 4.8.2), so the title shows while they are open.

#### 4.8.2 The options menu (F2)

**Opening.** In the frame that handles the key code of F2 without Shift, when the options flag is off: the options
flag turns on and `ARMOPT.GUI` opens with the dim mode (section 4.3.3). `SAVEGAME` and `LOADGAME` are grayed in game
type 3; in `gameType` 2 and 3 `MISSION`'s text becomes `Settings` (translated); key commands turn on; the layer's
keyboard mode turns on; the layer is redrawn; in `gameType` 1 and 2 the pause request turns on. F2 with Shift held does
not open it (it marks the unit under the cursor for the side panel: section 4.4). `ui-dialogs`, frame 29: the
`fade ARMCOM1.GUI 0 0 128 352 -24` of the dim, the full draw of `ARMOPT.GUI` at (0, 128) with the file's
`Briefing`, then the redraw with `Settings` and the selection box on the bottom button (`Resume`); `steps` 1 for that
frame, then 0 until the menu closes (frames 30 to 52).

F2 again while the options flag is on, whether or not Shift is held (Ctrl+F2 is another key code), in the frame that
handles it and before any layer sees the key: back to the main layout, the options flag turns off, and in `gameType`
1 and 2 the pause request turns off (Unrecorded).

**Its buttons** (each a selection of the layer; "stays" means the selection does not close the layer):

| Gadget | Plays | Effect |
| --- | --- | --- |
| `PREFS` | `OPTIONS` | the options panel (section 4.8.3); stays |
| `EXIT` | `OPTIONS` | the exit menu (section 4.8.4); stays |
| `OK` (the text `Resume`) | `OPTIONS` | the menu closes (auto-close) |
| `LOADGAME`, `SAVEGAME`, `HELP` | `OPTIONS` | the load and save screens and `HELP.GUI` (frontend spec #1289) (Unrecorded in battle) |
| `MISSION` | `OPTIONS` | `gameType` 1: `BRIEFING.GUI`; otherwise the game settings dialog (Unrecorded) |
| any other | none | stays |

**Closing** (by auto-close, by F2 or by Escape): key commands turn off; the options panel's light bar stops and its
two targets are freed (section 4.8.3); in `gameType` 1 and 2 the pause request turns off; the options flag turns off.
`ui-dialogs`: the `Resume` release closes the menu and the next frame (53) is tick 22 with `steps` 1, with
`blit screen 0 128 128 480 SAVE%20UNDER#2 0 128` and the uncovered `ARMCOM1.GUI` blitted after its redraw.

**Escape** in the battle (when the top layer's keyboard mode is off) with the options flag on: the flag turns off and,
unless the top layer is the main layout, the top layer closes (Unrecorded).

#### 4.8.3 The options panel and its pages

**Opening** (the `PREFS` button), in this order:

1. A target `FLIPSURFACE` the size of the options menu's panel (128 by 352) is made and given that layer's pixels:
   `pixels FLIPSURFACE 0 0 128 352 @FLIPSURFACE:128x352:<hash>` (`ui-dialogs`, frame 33).
2. A target `BKUPSURFACE` of 300 by 480 takes the screen: `blit BKUPSURFACE 0 0 300 480 screen 0 0`.
3. The **light bar** starts: position X = 0, limit L = the options menu's panel width - 1 (127), base Y = that panel's
   y (128), lift A = 0.
4. `PREFS.GUI` opens with the no-background mode, the options flag turns on, key commands turn on, in `gameType` 1
   and 2 the pause request turns on (already on from the options menu), the layer's
   keyboard mode turns on, it is redrawn without its background, and the panel plays `PANEL`. `MUSIC` is grayed when the game has
   no sound device (Unrecorded). The current option values are kept as the **backup** for Cancel and Undo.
   `ui-dialogs`, frame 33: `blit PREFS.GUI 0 0 128 354 screen 0 -126`, `SAVE%20UNDER#3`, the picture `IGOPT`, six
   `BUTTONS0` buttons, and, key commands being on, the selection box around the whole panel in the first pass.

**The light bar**, each frame while it runs, after the layers are blitted: if X < 277, X increases by 21, and on
reaching 277 or more X becomes 277 and the module plays `OPTIONS`; when X passes L in that step (X > L, the old X < L),
frame 2 of the common archive's `LIGHTBAR` is drawn into `FLIPSURFACE` at its own offsets. Then A increases by 6 while
X < L, else decreases by 6 (not below 0). Then a `quad` on `screen` of the whole of `FLIPSURFACE` (source corners
`1,1,127,1,127,351,1,351`, i.e. (1, 1) to (width - 1, height - 1)) onto:

```text
X <= L:  (X, Y - A), (127, Y), (127, 479), (X, 479)
X >  L:  (L, Y), (X, Y - A), (X, 479), (L, 479), and then X increases by 1 when X < 277
```

and the changed flag is set (so the top layer is redrawn in full every such frame). `ui-dialogs`, frames 33, 34, 35:
`quad screen 21 122 128 480 target:FLIPSURFACE 21,122 127,128 127,479 21,479 ...`, then `42,116`, then `63,110`.
The light bar stops when a page opens, when the options panel closes (`PREV`, `CANCEL`) and when the options menu
closes. On a page opening and on the panel's close, `blit screen 0 0 300 480 BKUPSURFACE 0 0` puts the saved screen
back and both targets are freed (`ui-dialogs`, frame 36; the panel's close with no page opened is Unrecorded); on the
options menu's close the targets are freed without the blit. The bar beyond L and
the `OPTIONS` at 277 (Unrecorded).

**The panel's buttons** are radio buttons: a selected one stays pressed (status 1).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `SPEEDS` | `OPTIONS` | the speed page (below) |
| `VISUALS`, `SOUND`, `MUSIC` | `OPTIONS` | the visual, sound and music pages (`VISUALRT.GUI`, `SOUNDSRT.GUI`, `MUSICRT.GUI`, merged as below) (Unrecorded) |
| `PREV` | `OPTIONS` | the option values are saved as the player's settings; the panel closes |
| `CANCEL` | `Previous` | every option value goes back to the backup; the panel closes |

**The speed page.** In the frame that handles `SPEEDS`: `PREFS.GUI` opens again with the no-background mode (the
options flag turns on again) and at once loses its targets (`blit PREFS.GUI#2 0 0 128 354 screen 0 -126` ... `blit screen 0 126 128 480 SAVE%20UNDER#4 0
126`); its panel widens by 150 (to 278) and gains a sub-panel `PANEL` at x 128, y 0, 150 wide, as high as the panel,
with the panel's background; `SPEEDSRT.GUI` is merged into it (section 4.3.3, "Merging": centred in `PANEL`, no
save-under), so the layer is named `SPEEDSRT.GUI` and its target is 278 by 354 (`ui-dialogs`, frame 36: `blit
SPEEDSRT.GUI 0 0 278 354 screen 0 -126`, the picture `SPEEDSRT` at 128, the sliders and buttons of the page). Key
commands turn on, `SPEEDS` is pressed, every label gets `attribs` 8, the layer's keyboard mode turns on, and it is
redrawn.

Its controls (sliders have the value rule of section 4.8.6):

| Gadget | Kind | Range | Effect |
| --- | --- | --- | --- |
| `GAME` | slider | 1 to 21 | when the viewer is not watching: game speed := max(1, value), then limited to 20; a value of 21 sets 20 and adds the message line `Game Speed  +10` (the translated `Game Speed`, two spaces, the sign and the difference from 10, then a line feed) to the message ring of section 4.7 as an entry with key 2, no unit and player 10: it takes a place in the ring (and may push out the oldest), is drawn only while the screen-chat setting is on (section 4.7), and plays no `MessageArrived`; values 1 to 20 add no message (Unrecorded) |
| `SCREEN` | slider | 1 to 65 | scroll speed := max(1, value) (Unrecorded) |
| `MAXLINES` | slider | 0 to 30 | message lines := value; `MAXLINESTEXT` := the number, or `None` for 0 |
| `TXTSCROL` | slider | 0 to 20 | text scroll := value; `TEXTSCROLLTEXT` := `<value> secs` |
| `LEFTCLICK` | stage button | | plays `OPTIONS`; interface type := its stage (`ui-dialogs`, frames 40 and 41: `stagebuttn2:3` pressed, then `stagebuttn2:1`) |
| `UNITCHAT` | stage button | | plays `OPTIONS`; unit chat text := 5 × its stage |
| `UNDO` | button | | plays `OPTIONS`; the speed values go back to the backup; the page closes and opens again |
| `RESTORE` | button | | plays `OPTIONS`; the speed values take the Restore values; the page closes and opens again |
| a button of the panel part (`PREV`, `CANCEL`, `SPEEDS`, ...) | button | | the page closes, then the panel acts on that button as in its table |

Every slider change sets the changed flag. At opening each slider's knob is set from the option's value (section
4.8.6) and each slider's change rule runs once, which sets the texts. The page's stage buttons start at `UNITCHAT` = unit chat text / 5 and `LEFTCLICK` = interface type. When
the page closes, the options flag turns off (QD1). `ui-dialogs`: frame 48 shows `PREV` pressed, frame 49 closes the
page (no save-under) and then the panel (`blit screen 0 126 128 480 SAVE%20UNDER#3 0 126`), leaving the options menu
(blitted in frames 49 to 52).

#### 4.8.4 The exit menu and the yes-or-no question

**The exit menu** (the options menu's `EXIT`): `EXITMENU.GUI` opens with the view-centred and dim modes (at (309, 162)
for its 150 by 155 panel: `ui-dialogs`, frame 96). In `gameType` 1 and 2 `RESTART` is made active with the text
`Restart`; otherwise, when the match came from the multiplayer lobby (a fact of the match setup) (Unrecorded), `MAINMENU` is made inactive. The layer's keyboard mode turns on
and it is redrawn (frame 96: the first pass with the selection box around the panel, the second with `Restart` and the
box on `MAINMENU`, the first button).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `MAINMENU` (`Exit to Menu`) | `OPTIONS` | the menu closes; the question opens with **intent** "to the main menu" |
| `EXITGAME` (`Exit Game`) | `OPTIONS` | the menu closes; the question opens with intent "to the desktop" |
| `RESTART` | `OPTIONS` | the menu closes; `RESTART.GUI` opens (view-centred) (Unrecorded) |
| `CANCEL` | `OPTIONS` | the menu closes (auto-close) |
| any other | `OPTIONS` | stays |

`ui-dialogs`, tick 61: `EXIT` (frame 96), `CANCEL` (closes, frame 100), `EXIT` again (frame 104), `EXITGAME` (frame
108), `No`, `EXIT`, `EXITGAME`, `Yes`; the sound log holds the nine sounds in that order: `OPTIONS` four times,
`EXIT`, `OPTIONS` twice, `EXIT`.

**The question**: `YESORNO.GUI` opens with the view-centred mode only (no dim; at (184, 190) for 400 by 100: frame
108). Its keyboard mode turns on; both the Enter gadget and the Escape gadget are `CHOICE2`; `CHOICE1` := `Yes`,
`CHOICE2` := `No`; `TITLE` := `Surrender this battle and return to main menu?` for the main-menu intent, and for the
desktop intent `Surrender this battle and exit to Windows?` (`Exit the Battle` when the match came from the multiplayer lobby) (Unrecorded); all
translated. `CHOICE2` becomes current and the layer is redrawn (frame 108: the first pass shows the file's `Title`,
the second the question and the box on `No`).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `CHOICE1` (`Yes`) | `EXIT` | desktop intent: `Send` `PLAYERS_LEAVE_GAME` (`docs/commands.md`, section 8), then the game ends (`ui-dialogs`: stamped 62, the run ends); main-menu intent: the battle ends and the frontend opens (frontend spec #1289; Unrecorded) |
| `CHOICE2` (`No`) | `EXIT` | the question closes (auto-close); the options menu is the top layer again |
| any other | `EXIT` | stays |

#### 4.8.5 The tab menu

In `gameType` 3, in the frame that handles the key code of Tab (character 9) when the chat line is not open: the module
plays `SMALLBUTTON`, then, if the tab menu is open, it closes when it is the top layer; otherwise `TABMENU.GUI` opens
with the dim mode (at its file position (130, 447), 510 by 33: `display-tab-menu`, frame 14). `ALLIES` and `SHARE` are
active when some player slot of the ten, active or not, is neither a local human (`ViewPlayer.type` 1 and `active`) nor
watching; `CONTROL` is active when the game is not locked and this machine is the host, whatever the other players
(both always so in the stored data); with `gameType`
values other than 3, and while the viewer (the controller) is watching, all three are inactive (Unrecorded). Key commands turn on and the layer is redrawn (frame 14: the first pass without a
box, the second with the box on `OPTIONS`, the first button; key commands keep it redrawn every frame, frames 15 to
23). With other `gameType` values Tab acts as F2 (section 4.8.2).

| Gadget | Plays | Effect |
| --- | --- | --- |
| `OPTIONS` | `BigButton` | the options flag turns on and the options menu opens over it (section 4.8.2); stays |
| `SHARE` | `BigButton` | the share dialog opens over it; stays |
| `ALLIES`, `CONTROL` | `BigButton` | the allies and control dialogs (Unrecorded) |
| `CANCEL` | none | the menu closes |

When it closes, key commands turn off and the tab menu counts as closed. `display-tab-menu`: Tab at tick 10, the menu
open from frame 14, `SMALLBUTTON` at tick 11 in the sound log.

#### 4.8.6 The share dialog

**Opening.** In `gameType` 3, the key `h` (character 104) or the tab menu's `SHARE`, unless the viewer is watching
(`ViewPlayer.watching` of the controller): `SHARE.GUI` opens with the dim mode (`ui-share-chat`, frame 19: `fade
ARMGEN.GUI 0 0 128 352 -24`, `blit SHARE.GUI 0 0 233 396 screen -324 -51`; the panel is centred by its file: x 324, y
51, 233 by 396).

- The sliders `METAL` and `ENERGY`: knob size := the slider's height, range := its width - knob size (after the kit's
  layout: 102 - 16 = 86 in the stored layer), **top** := the controller's `metal` (or `energy`) truncated to an
  integer, knob := 0; each change sets `METAL#` (`ENERGY#`) to its value as a decimal number, which sets the changed
  flag.
- `PLYRLIST` (a list of text rows): the names of the players, in slot order, that are `active`, of `type` 2 or 3, not
  watching, and not defeated (`unitCount` not 0, or `unitsCreated` 0). The names are not in the view (kit gap, #1402
  item 8). With no such player the dialog closes at once.
- `METAL#` and `ENERGY#` := `0`; the changed flag is set; the layer's keyboard mode turns on; the layer is redrawn.

**A slider's value** is trunc(knob / (range - 1) × top), with the division and the product in single precision
(0 when range <= 1). Setting a knob from a value v (the speed page): v is limited to the top, f = v × (range - 1) ×
(1 / top) in single precision (the reciprocal as the single nearest to it), and the knob is f truncated, plus 1 when f
is not a whole number.

**Its controls**:

| Gadget | Plays | Effect |
| --- | --- | --- |
| `SHARUNIT`, `MAPINFO` (stage buttons `Chosen Units`, `Map Info`) | `OPTIONS` | the stage flips; changed; stays (`ui-share-chat`: frames 40 and 41, `stagebuttn1:3` then `stagebuttn1:1`; frames 45, 46) |
| `OK` | `OPTIONS` | with a selected row r (r >= 0), for the player P of that row: if P is still `active`, of `type` 1, 2 or 3, not watching and not defeated: `Send` `PLAYERS_TRANSFER` from the controller to P with `resource` 1 and `amount` the `METAL` value, `announce` 1; then the same with `resource` 0 and the `ENERGY` value; then, when `SHARUNIT`'s stage is not 0, `PLAYERS_GIVE_UNIT` with P for each selected unit that is not a commander (its type's category names `COMMANDER`), not being built, not carried and carrying no unit, in the selection's order; then, when `MAPINFO`'s stage is not 0, `LOS_RADAR_SHARE_MAP` from the controller to P (payloads: `docs/commands.md`, section 8). The dialog closes (auto-close) |
| `CANCEL` | `Previous` | the dialog closes |
| any other | none | stays |

When it closes, its list of names is dropped. `ui-share-chat`: `h` at tick 15 (opens frame 19); row 0 of the list
(the only player) at tick 21; a click on `METAL` right of the knob at tick 26 moves the knob to 1 (frame 31,
`SLIDERS:13` at 62) and `METAL#` to `1176` (frame 32); the same on `ENERGY` (frames 36, 37); `SHARUNIT` and `MAPINFO`
on (sounds at ticks 37 and 42); `OK` (sound at 47) sends the four events stamped 48 (`reference/commands/
ui-share-chat.txt`): `amount 1150484480` is the single 1176.0, and `PLAYERS_GIVE_UNIT unit 2 player 1`. The dialog's
close at frame 51 redraws the uncovered `ARMGEN.GUI`.

## 5. Exactness

- Every division of the kit is on integers and rounds toward zero, except those named floor (whose operands are not
  negative in the stored data). The panel centring, the button text position, the nine-part tiling and the bar
  positions are integer arithmetic on 32-bit signed values; gadget positions and sizes are 16-bit signed.
- The slider and list ratios (knob size, first row from knob, knob from first row, progress bar width) are computed
  in double precision and truncated toward zero.
- The colour table compares sums of absolute differences in integers and keeps the lowest index on a tie.
- The quick-key and name comparisons: names by their first 16 bytes, case-sensitive; layer names, GAF entry names,
  the `OK`, `NEXT`, `PREV`, `Cancel` prefixes and quick keys case-insensitively (ASCII).
- The hit tests include both edges of G.

- The site cell: `X - fx * 524288 + 524288` is 32-bit signed, shifted right by 20 rounding down (arithmetic), and cut to
  a signed 16-bit cell number; `pos` is computed in 32 bits.
- `h` is an unsigned byte (0 to 255); the sea level minus `draft` is cut to a byte.
- The count texts are decimal with no padding; a negative queued count would print its minus sign after the `+`
  (Unrecorded).
- The page state's page is 3 bits: values 0 to 7; a page count above 8 wraps the page number (Unrecorded).
- Order of the side panel's work within a frame: the page request (section 4.4.6), then the mouse and the keys, then the
  refresh (section 4.4.2), then the drawing, then the focus unit check (section 4.4.2, "The focus unit dies").
- A download entry's `MENU` and `BUTTON` are kept as unsigned bytes: a value above 255 wraps (modulo 256) before it
  is compared or used (Unrecorded).

- The approach of the top bar works on whole numbers: both values truncated toward zero, the difference divided by
  8 toward zero, a step of at least 1 in the difference's direction, the result converted to single precision.
  It runs once per frame, not per tick.
- The bar ends r and the share mark m are computed in double precision: the integer width times the single value
  (converted to double), divided by the single capacity (converted to double), plus the integer x1, then truncated.
- The change tests compare bytes: singles by their bits, so 0.0 and −0.0 differ, and a NaN differs from every
  value, itself included.
- `%.1f` and `%.0f` print the single converted to double, rounded to nearest. How an exact tie (such as 0.25 or 2.5)
  rounds (Unrecorded).
- The unit panel's bar: r = x1 + ((x2 − x1) × v) ÷ m in 32-bit integers, the division rounding toward zero.
- The debug text's rate: a counter of accumulated milliseconds a, frames f and rate q, all 0 when the module starts.
  Each time the text is drawn, a grows by 33 times the number of frames drawn since the counter was last read (since
  the run started, for the first read: the frame number minus 1), f grows by 1; then when a is above 2000 it
  becomes 1000, and when a is above 1000, q becomes f, a drops by 1000 and f becomes 0. The text shows q.

- Every division in this part is of 32-bit whole numbers and truncates toward zero, also for negative values (a unit
  record's Y, a dragged mouse outside the minimap). Every product is taken before its division, in the order the
  formulas write it.
- **The blend table** B(a, b), for the frame's palette of 256 entries (R, G, B):
  - When the game's archives hold `palettes/PALETTE.ALP` (65536 bytes), B(a, b) is its byte `a × 256 + b`.
  - Otherwise, B(a, a) = a. For a ≠ b, B(a, b) is the band-nearest index to the colour
    (truncate((Ra+Rb)/2), truncate((Ga+Gb)/2), truncate((Ba+Bb)/2)).
  - The stock `palettes/PALETTE.ALP` equals the table built by the second rule for the stock `palettes/PALETTE.PAL`,
    and with it the map's picture of `The Pass` (TNT picture 252 by 252) hashes to `70beeb2f346f3b79`, the stored
    picture of frame 2.
- **The gray table** G(a) is the band-nearest index to the gray (g, g, g), with g = truncate((Ra + Ga + Ba) / 3).
  With it, every pixel of every stored `pixels RADAR%20MAPPED` item (12324 pixels) is P, G(P) or colour 0.
- **The band-nearest index** to a colour c, with s = Rc + Gc + Bc:
  1. Sort the 256 indices by R + G + B: for each position k from 0 to 255 and each later position j, swap the two when
     the sum at k is greater than the sum at j. This sort is not stable.
  2. Walk the sorted list. Skip entries whose sum is below s − 40, and stop at the first whose sum is above s + 40.
  3. Of the entries walked, take the first with the least squared RGB distance to c.
  4. If no entry was walked, take the entry at the position where the walk stopped.
- The `pixels` hash is that of `docs/display-log.md` over the box's pixels, row by row.
- The whole part of a fixed-point value is an arithmetic shift right by 16. A record's scaled y halves the whole y by an
  arithmetic shift right by 1 (rounded down).

- The ground point's interpolation divides ((Z − S1) × 1048576) by (S2 − S1) as signed 32-bit integers, truncating.
- The pick size and the distance test use 64-bit products; the distance test keeps the high 32 bits of each square
  and adds them in 32 bits.
- The launch test runs in double precision; A is a 32-bit float compared with doubles; V is truncated from the double
  product.
- Every division of the camera rules truncates toward zero; screen rows use the floor shift by 1 of a whole height.
- The event's time is its frame's tick: the click's 25 and the box's 32 compare ticks and whole pixels.

- The slider value: trunc((single) knob ÷ (single)(range - 1) × top), each operation rounded to single precision,
  truncated toward zero; `PLAYERS_TRANSFER`'s `amount` is that integer as a single.
- The knob from a value: f = v × (range - 1) × r in single precision, where r is the single nearest 1/top (for the speed
  page, r is 1/21, 1/65, 1/30, 1/20 rounded to single); knob = trunc(f), plus 1 when f is not whole; stored in 16 bits.
- The light bar's numbers are integers: steps of 21 and 6, the end 277, the extra 1 beyond L.
- The paused title's position: ((screen width + 128) / 2, screen height / 2), integer division.
- The tab menu, exit menu and question positions follow section 4.3.3 ("Position").

## 6. Quirks

- **QW1** A sub-panel (kind 11) whose background entry has one frame draws it at the layer's (0, 0), not at the
  sub-panel's position.
- **QW2** Measuring a button's text for its width shortens the stored text for good, and a stage button measures
  stage 0's string whatever stage it shows.
- **QW3** A slider's knob hit rectangle follows `attribs` bit 1, while its bar follows w > h: a horizontal slider
  without bit 1 is hit-tested as vertical.
- **QW4** A label's hot-key underline is placed from G's left edge, not from the aligned text.
- **QW5** A hot spot's click is tested with screen coordinates against a rectangle in layer coordinates.
- **QW6** The keyboard's column grouping stops searching earlier gadgets at a gadget whose column is 0.
- **QW7** The selection box sets the changed flag on every redraw, so with key commands on the top layer is redrawn
  in full every frame.
- **QW8** A button's quick key and a label's hot key remove a key from the queue even when the update already removed
  it (keyboard mode on), so the next queued key is lost too.
- **QW9** Drawing a bottom-text button (`attribs` 0x20) whose string holds its quick key cuts the button's stored text
  at the key character, for good; a centred button does not.

- **QS1** With a focus unit set, the refresh does not recompute the order bits: they keep the values of the last
  recompute or of the last toggle, even when the unit's standing orders or activation changed since.
- **QS2** The repair ability follows `canreclamate`; no FBI key of its own is read.
- **QS3** A second unit with the cloak ability makes cloak mixed (2) even when its cloak equals the first's.
- **QS4** The `target` of the standing orders, `ACTIVATE`, `DEACTIVATE`, `CLOAK_ON`, `CLOAK_OFF` and `STOP` sent from the
  side panel is the hover unit last picked over the battle view or the minimap, though the cursor is on the panel.
- **QS5** The ungraying of a build page skips the layer's last gadget.
- **QS6** The next and previous page requests and the `.` and `,` keys play `nextbuildmenu` even with no focus unit.
- **QS7** The site's validity and height are not updated while the cursor is over the minimap or a layer; a click then
  uses the last values.
- **QS8** `SIM_EVENT_GUI_CHANGED_IF_SCREEN` names `BUILDER.GUI`, which no side panel layer is named, so it never sets the
  changed flag in a stored scenario.

- **QP1** the top bar's shown values move once per frame, also on frames with 0 steps, so a paused game still shows
  the stores rising (`ui-dialogs`, frames 15 and 16).
- **QP2** the bottom panel is drawn again whenever its snapshot changes, also when no drawn value changes (a
  hovered enemy's resource values or reload timers), and each drawing is a full set of items.
- **QP3** the energy use is written with a `K` only below −99999.0, which a use never is: a use above 99999 is
  written in full.
- **QP4** the four income and use readouts change only when `displayTimer` changes, and they, the owner and the
  readout marks keep their values across a match load.
- **QP5** in debug mode the bottom panel shows the resource values and kills of any player's unit.
- **QP6** a hovered unit with a weapon being built that is not the viewer's shows no target.
- **QP7** a feature that is `indestructible` shows its name only, without metal or energy, and a feature with
  neither metal nor energy shows its name followed by one space.
- **QP8** the bottom panel's change test sees the order's name, not its kind: a unit that goes from one order kind
  to another kind with the same name (`Nanolathing`, `Attacking`, `Standby` and the others of the table) does not
  redraw the panel.
- **QP9** 3.1c steps the score panel's flash decay on the host's clock in thirtieths of a second, not on the game
  tick, so the flashes fade while the game is paused and at a rate that does not follow the game speed. The module
  uses the frame clock instead (section 4.5, "The score panel"). No stored scenario shows the score panel, so none
  can tell the two apart.
- **QP10** 3.1c steps the status panel's slide when 15 milliseconds of host time have passed since its last step.
  The module steps it once per frame, which is what a clock of 33 milliseconds a frame gives. No stored scenario
  holds Space, so the slide is 0 in every stored frame and none can tell the two apart.

- **QM1** the picture's size uses 126, not the 128 of the corner it sits in, and the map's extent leaves out 32
  pixels of width and 128 of height. The outline, the blips and the centring all use the reduced extent.
- **QM2** the frame that handles a drag's press only starts the drag and never centres the camera, and the frame that
  handles the release ends it without centring, so the last centring is on the event before the release
  (`ui-scroll-groups`, `ui-right-click`). The centring happens after the frame's draw, so it shows from the next
  frame (section 4.6, "Input").
- **QM3** a composition draws from the seen picture as it was before the same tick's rewrite. The new seen picture
  shows from the next composition.
- **QM4** the hover blip and the range circles are drawn for a recently damaged unit even while its own blip is
  blinked out.
- **QM5** a hot spot is kept for every unit record, also for a blip that was not drawn.

- **Qi1** a camera slot that was never saved is restored all the same, to the scroll it holds (0 0 at the start).
- **Qi2** the sight cell of the reclaimable-feature test is the row of the screen point (z − y / 2), not of z.
- **Qi3** the hover unit is not updated while the mouse is on neither view; keys and orders then use the last one.
- **Qi4** an order is sent with an empty selection, its `units` all 0.
- **Qi5** in debug mode the game speed keys do nothing and the quick keys of section 4.3.11 are off, so `=` only sends
  the stores and `m` only cycles the debug overlay, not the move order of section 4.4 (the quick-key half
  Unrecorded).
- **Qi6** the groupsel record lists every live unit of the group, selectable or not.
- **Qi7** not exact: a unit that is not the viewer's is taken as not airborne (#1402 item 17), so the anti-air reach,
  repair, reclaim and load rules may differ from 3.1c for an airborne unit of another player.
- **Qi8** an order a key gives (self-destruct) takes its `queue` from the Shift of the frame's mouse event, not from
  the keyboard's Shift when the key code is handled.
- **Qi9** the message ring drops its oldest entry when (w + 1) modulo the text-line count equals o, while the places
  wrap at 30, so how many entries the ring keeps depends on where w is.
- **Qi10** a message written on a reused place keeps that place's visited and current marks, so it can be drawn in
  standard colour 10 and be skipped by code 228.

- **QD1** Closing the speed page with `PREV` or `CANCEL` leaves the options menu open with the options flag off, so
  F2 then opens a second options menu over it (Unrecorded).
- **QD2** The share dialog lists only players of type 2 and 3, but its `OK` accepts a player of type 1 too.

## 7. Examples

### 7.1 A centred button with a quick key (section 4.3.7)

`ui-dialogs`, frame 29. `ARMOPT.GUI` button at (14, 291), 96 by 31
(`BUTTONS0` frame 24), text `Resume`, quick key `R`, released. Glyph widths R 7, e 7, s 7, u 7, m 10, e 7: W = 45. LH =
14. G: left 14, right 109, top 291, bottom 321. y = floor((321 - 14 - 291) / 2) + 0 + 291 = 299; x = floor((109 - 45 -
14) / 2) + 0 + 14 + 1 = 40. Items: `sprite ARMOPT.GUI 14 291 110 322 anims/commongui.gaf:BUTTONS0:24:0,0 14 291`; the
`R` glyph at origin (40, 299), area 40 300 47 312 (offsets 0, -1); `line ARMOPT.GUI 40 312 47 313 40 312 46 312 2`
(y = 299 + 14 - 1, colour C[2] = 2); then `e` at 47, `s` 54, `u` 61, `m` 68, `e` 78, each with origin y 299. The
selection box follows at the end of the second pass: `outline_lit ARMOPT.GUI 13 290 111 323 13 290 110 322 31` down to
`8 285 116 328 8 285 115 327 6`.

### 7.2 The nine-part background of a low panel (section 4.3.6)

`display-tab-menu`, frame 14. `TABMENU.GUI` at (130, 447),
510 by 33, `BackTile` 64 by 64. One row: yoff = 0, but 0 + 64 > 33, so yoff = 33 - 64 = -31, base 0. Columns x = 0
(offset 0), 64, 128, ..., 384 (offset 1); at x = 448, 448 + 64 >= 510, so x = 446 with offset 2. Items `sprite
TABMENU.GUI 0 0 64 33 anims/commongui.gaf:BackTile:0:0,0 0 -31` ... `sprite TABMENU.GUI 446 0 510 33
anims/commongui.gaf:BackTile:2:0,0 446 -31` (areas cut to the target). The layer was opened dimmed: `fade ARMMAIN2.GUI 0
0 128 352 -24` comes first, and the frame ends with `blit screen 0 128 128 480 ARMMAIN2.GUI 0 128` then `blit screen
130 447 640 480 TABMENU.GUI 130 447` (bottom layer first).

### 7.3 A press and release on a build button (section 4.3.7)

`ui-build-menu`, frames 24 to 27. `ARMLAB1.GUI` at (0, 128); the
pointer at screen (96, 187) is layer (96, 59), inside `ARMPW` (64..127 by 27..90). The button-down is handled in
frame 25: status 1, frame B + 1, `sprite ARMLAB1.GUI 64 27 128 91 anims/armlab1.gaf:ARMPW:1 65 27`, and the layer is
blitted (`blit screen 0 128 128 480 ARMLAB1.GUI 0 128`). The release is handled in frame 26: `ARMPW:0`, the button is
selected and the side panel (section 4.4.5) keeps the layer. In frame 27 the full redraw shows its text `+1` (attribs
0x20, W = 7 + 6 = 13): x = floor((127 - 13 - 64) / 2) + 0 + 64 + 1 = 90, y = 90 - 4 - 14 + 0 = 72. Pressed (frame 35), the same
text is at (91, 73) by the +1 shift of t and f.

### 7.4 A horizontal slider (section 4.3.8)

`ui-share-chat`, frame 20. The file's slider is at (49, 188), 120 wide; style 10;
frame 16 is 9 wide, so the less end sits at 49 with `SLIDERS:16`, the slider moves to x = 58 and narrows to 102, the
more end at 49 - (9 - 120) = 160 with `SLIDERS:18`. Limit 58 + 101 = 159. Frame 10 at 58 (16 wide); frame 11 at 74, 90,
106, 122, 138 (154 + 16 > 159 stops); frame 12 at 159 - 16 + 1 = 144; knob 0: frame 13 at x = min(0 + 58 + 3, 159 -
10 - 2) = 61, y = 188 + 8 - 5 = 191.

### 7.5 A queue build (section 4.4.5)

`ui-build-menu`. The lab (unit 2, `ARMLAB`, owner the viewer, `immobile`) is the focus
unit, page 1, `ARMLAB1.GUI` on top. The release on `ARMPW` (frame 26, no Shift, the left button): `ARMPW` is a unit type
whose FBI `BMcode` is 1 (`ARMLAB` and `ARMSOLAR` have 0), so none of the rows before the last applies; the lab is selected; `n` = 1. Send
`ORDERS_QUEUE_BUILD`, ref of unit 2, `count` 1, `name` `41524d5057` then 27 zero bytes; sound `addbuild` (logged
`ADDBUILD`, -585). The lab is immobile, so the count texts are written: queued count of `ARMPW` = 1, text `+1`
(frame 27). The Shift release in frame 36 adds 5: the text becomes `+6` (frame 37), drawn at x 89 to 103 (`+` 7 pixels,
`6` 7 pixels wide).

### 7.6 A build site (section 4.4.7)

`ui-build-place`, tick 32. The scroll is 304, 32 (UI log); the cursor at screen 464, 300
over ground of height 1 has the world position X = 640, Z = 300 (whole units). `ARMSOLAR`: `fx` = `fz` = 5.

```text
cx = (640 - 40 + 8) >> 4 = 608 >> 4 = 38        cz = (300 - 40 + 8) >> 4 = 268 >> 4 = 16
pos = ((5 + 76) * 8, 1, (5 + 32) * 8) = (648, 1, 296)
```

in whole units, that is `pos` 0x02880000, 0x00010000, 0x01280000; Shift held, so `queue` 1 and the mode stays 14. At
tick 35 (screen 400, 340: X = 576, Z = 340): `cx` = (576 - 32) >> 4 = 34, `cz` = (340 - 32) >> 4 = 19, `pos` (584, 1,
344). At tick 61 `ARMWIN` (`fx` = `fz` = 4, screen 464, 380: X = 640, Z = 380): `cx` = (640 - 24) >> 4 = 38, `cz` = (380 -
24) >> 4 = 22, `pos` (640, 1, 384), `queue` 0, `params[0]` 135.

### 7.7 The orders page of one Peewee (section 4.4.3)

`ui-click-select`, frame 26. The panel's units: the Peewee, with
`firestandorders` and `mobilestandorders` 1, `fireOrder` 2, `moveOrder` 1, `canmove`, `canstop`, `canattack`,
`canguard`, `canpatrol` 1 and the other abilities 0. Order bits: fire 2, move 1, onoff 3, cloak 3, can load 0, can d-gun 0.
Applied to `ARMGEN.GUI` with the Peewee (no build pages): `ARMBUILD` and `ARMORDERS` grayed; `ARMCLOAK`, `ARMONOFF`
grayed; `ARMMOVEORD` status 1, `ARMFIREORD` status 2; `ARMRECLAIM`, `ARMREPAIR`, `ARMCAPTURE` grayed; `ARMLOAD` inactive,
`ARMUNLOAD` and `ARMBLAST` grayed.

### 7.8 The top bar's approach (section 4.5)

`ui-build-menu`, frames 4 to 6. The viewer's energy and metal are 1000 and the shown
values start at 0 after the load. Frame 4: d = 1000, step 125, shown 125; r = truncate(127 × 125 ÷ 1000 + 471) =
truncate(486.875) = 486, the item `fill screen 471 12 487 15 208`. Frame 5: d = 875, step 109, shown 234; r =
truncate(127 × 234 ÷ 1000 + 471) = truncate(500.718) = 500, `fill screen 471 12 501 15 208`. Frame 6: d = 766,
step 95, shown 329; r = 512, `fill screen 471 12 513 15 208`. The metal bar, width 345 − 218 = 127, gives
`218 12 234 15`, `218 12 248 15` and `218 12 260 15` in 224. The capacity text `1000` is 24 wide, so it starts at
595 − 24 = 571.

### 7.9 A hovered building (section 4.5)

`ui-antinuke-range`, frame 3610. The hover unit is the viewer's Fortitude Missile Defense
at full health, its first order kind 19, `metalUse` 1.0 and `energyUse` 84. Items after the tiles: the title, 143
wide, centred at 245, starts at 245 − 71 = 174: `text screen 174 452 317 463 console 83 254 254 174 452
Fortitude%20Missile%20Defense`; the bar with v = m, r = 200 + 90 = 290: `fill screen 200 463 291 466 233` and no
second fill; the logo `quad screen 132 455 153 476`; `+0.0` at 350 458 and `+0` at 400 458 in 233; `-1.0` at 350 468
and `-84` at 400 468 in 211; `Ready`, 34 wide, centred at 385: 368 449.

### 7.10 The debug text's rate (section 4.5)

`display-debug-overlay`. F11 at tick 10; the text is first drawn in frame 14, so the
first read adds 33 × 13 = 429: a = 429, f = 1, q = 0. Each later frame adds 33. In frame 32, a = 429 + 18 × 33 =
1023, above 1000, so q = f = 19 and the text is `FRATE: 19` with its line feed. In `ui-debug-keys` (F11 at tick 40,
first drawn in frame 44) the first read adds 33 × 43 = 1419: q = 1 at once, a = 419; in frame 62, a = 419 + 18 × 33
= 1013 and q = 18.

### 7.11 A target bar (section 4.5)

`ui-scroll-groups`, frame 90. The hovered factory's order target is a Peewee just started: the
name, 38 wide, centred at 555, starts at 536; the bar gives r = 510 (the health out of `maxdamage` times 90 is below
1), so `fill screen 510 463 511 466 233` and `fill screen 511 463 601 466 213`. In frames 93, 99, 105 and 111 r grows
to 511, 512, 513 and 514 as the health grows, each frame a full redraw of the panel.

### 7.12 A blip (section 4.6)

`ui-click-select`, frame 4, tick 1:

- The viewer's commander is at whole x 560, whole y 1 and whole z 240 (its `model` item: `36700160 65536 15728640`),
  so X = 560 and Y, the record's scaled y (the whole z minus half the whole y, rounded down), is 240 − 0 = 240.
- x = truncate(560 × 126 / 3552) = truncate(19.86) = 19 and y = truncate(240 × 53 / 1504) = truncate(8.46) = 8.
- The player's colour is 0, so the item is `sprite RADAR%20FINAL 18 7 22 11 anims/fx.gaf:radlogo:0 19 8`. It comes
  after `blit RADAR%20FINAL 0 0 126 53 RADAR%20MAPPED 0 0`.
- Later in the frame: `blit screen 0 36 126 89 RADAR%20FINAL 0 36`.

### 7.13 The outline (section 4.6)

same frame, scroll 304 32, VW 512, VH 416:

- rx0 = truncate(126 × 304 / 3552) + 0 = 10 and ry0 = truncate(53 × 32 / 1504) + 36 = 37.
- rx1 = truncate(126 × 512 / 3552) + 10 − 1 = 18 + 9 = 27 and ry1 = truncate(53 × 416 / 1504) + 37 − 1 = 14 + 36 = 50.
- Item: `outline screen 10 37 28 51 10 37 27 50 194`.

### 7.14 A drag (section 4.6)

`ui-scroll-groups`, interface type 1:

- Frame 154 (tick 151) handles the press at 40 40 and only starts the drag.
- Frame 155 (tick 152) handles the move to 60 50, after its draw (its `terrain` scroll is still 304 32):
  - scrollX = truncate(3552 × 60 / 126) − 256 = 1691 − 256 = 1435;
  - scrollZ = truncate(1504 × 14 / 53) − 208 = 397 − 208 = 189;
  - frame 156 calls `Scroll` with tick 153, `153 scroll 1435 189`, and draws the outline with rx0 =
    truncate(126 × 1435 / 3552) = 50, ry0 = truncate(53 × 189 / 1504) + 36 = 42.
- Frame 157 (tick 154) handles the move to 100 90: truncate(3552 × 100 / 126) − 256 = 2563, and
  truncate(1504 × 54 / 53) − 208 = 1324, clamped to 1504 − 416 = 1088. Frame 158 gives `155 scroll 2563 1088`.
- Frame 158 (tick 155) handles the release and ends the drag without centring.

### 7.15 An interceptor circle (section 4.6)

`ui-antinuke-range`, frame 3612, tick 3609:

- The selected CORFMD's weapon has `coverage` 2000, so R = truncate(126 × 1488 / 3552) = 52.
- Its stocked byte is not 0. truncate(3608 / 8) = 451 is odd, so the blink is on.
- Item: `circle_dashed RADAR%20FINAL 0 0 74 53 21 10 52 255 32 1`, area 21 − 52 to 21 + 52 + 1 = 74 by 10 − 52 to 10 + 52 + 1, cut to the 126 × 53 target.

### 7.16 A click in an order mode (section 4.7)

`ui-keys`, frame of tick 22: the scroll is 304 32 and the left press is at 470 310 in order mode 3. X = 304 + 470 −
128 = 646, Z = 32 + 310 − 32 = 310; the ground is flat at height 1, so P = (646, 1, 310). The command is
`ORDERS_GROUP_COMMAND`, `mode` 3, `queue` 0, `target` 0, `hasPos` 1, `pos` 646 × 65536, 65536, 310 × 65536 (bytes
`000086020000010000003601`), `units` bit 0 for unit 1 with F = 1, stamped 23.

### 7.17 The camera aiming at a unit (section 4.7)

`ui-scroll-groups`, `n` at tick 210: the camera aims at sx 352 from 2563. Ticks 212 to 217: 2563 − 320 = 2243, then
1923, 1603, 1283, 963, 643; tick 218: d = 291, 643 − 145 = 498; then d = 146, 425; d = 73, 389; d = 37, 371.

### 7.18 The debug key `=` (section 4.7)

`ui-debug-keys`, `=` at tick 45 in debug mode: players 0 and 1 are active, each with capacities 1000.0 (bits
0x447A0000 = 1148846080): four `PLAYERS_SET_STORE` stamped 47, energy then metal for player 0, then for player 1.

### 7.19 The share dialog's metal (section 4.8.6)

`ui-share-chat`, frames 31, 32 and tick 48. `METAL` after layout: x 58, 102
wide, 16 high; knob size 16, range 86. One step of the knob to 1. The value is trunc(1 / 85 × top); the stored readout
`1176` and `amount 1150484480` (the single 1176.0, hexadecimal 44930000) need a top from 99960 to 100044. The knob
picture moves from x 61 to 62 (knob + slider x + 3).

### 7.20 The light bar (section 4.8.3)

`ui-dialogs`, frames 33 to 35. L = 127, Y = 128. Frame 33: X = 0 + 21 = 21, X < L so
A = 6: corners (21, 122), (127, 128), (127, 479), (21, 479). Frame 34: X 42, A 12: (42, 116). Frame 35: X 63, A 18:
(63, 110). The quad's area is the box of the corners: `21 122 128 480`.

### 7.21 The merged speed page (section 4.8.3)

`ui-dialogs`, frame 36. `PREFS.GUI`'s panel is 128 by 354 at (0, 126); it widens
by 150 to 278 and gains `PANEL` at (128, 0), 150 by 354; `SPEEDSRT.GUI` is centred in `PANEL` (dx = (150 - its panel
width) / 2 + 128); the target `SPEEDSRT.GUI` is blitted as `blit screen 0 126 278 480 SPEEDSRT.GUI 0 126`.

### 7.22 The paused title (section 4.8.1)

`ui-dialogs`, frame 14. Screen 640 by 480: origin ((640 + 128) / 2, 480 / 2) = (384,
240); with `igpaused`'s offsets the item is `sprite screen 328 228 445 257 anims/igtitles.gaf:igpaused:0 384 240`.

### Not covered by any recording

Section 4.3: keyboard commands other than Enter in a text input, quick and hot keys, list clicks other than row 0, slider dragging and end-button repeat, labels, hot spots, progress bars, lines, FNT text, help text, button flash, the no-background fallbacks, vertical sliders and picture rows.

Section 4.4: the order buttons and toggles, the page requests and keys, the `DL` file, download entries, page 0, an invalid site, the right-button cancel, the ghost, and the refresh refused while a dialog is open.

Section 4.6: a map taller than wide; a TNT without its picture; two compositions in one frame; the jam circles; the `nuclogo` sprite; the undashed interceptor circle; the hover from the minimap; minimap orders with interface type 1 or in the default order mode.

Section 4.7: the right button cancelling an order mode, the mouse scroll, the edge scroll with a frame time, camera slots never saved, `T`, F1 to F4 and F12, the category keys other than `CTRL_C` and `CTRL_V`, squad 0, the air split of a recall, recall with Shift, the debug keys `i`, `P`, `p` and `\`, the game speed keys, the messages and chat targets, an empty-selection order, a right-button order on the minimap. The minimap drag of `ui-scroll-groups` is example 7.14 (section 4.6).

Section 4.8: options in `gameType` 3 (no pause), F2 or Escape closing the options menu, the load, save, help, briefing and settings dialogs, the visual, sound and music pages, Cancel, Undo, Restore, the game speed and scroll speed sliders, the light bar beyond L, the restart dialog, the main-menu intent, the allies and control dialogs, and the share dialog's Cancel.

## 8. Kit version

The gate judges this part against `interfaces-v115` and `reference-traces-v66`, the pair of the kit export this spec
was written against: `interfaces/presentation.h`, version 1.1; `interfaces/view.h`, version 2.1; `interfaces/files.h`,
version 3.0; and the payload structs of `interfaces/orders.h`, version 6.2, `interfaces/players.h`, version 5.4,
`interfaces/ai.h`, version 6.1, `interfaces/los_radar.h`, version 5.1, and `interfaces/units.h`, version 7.2. The
fixes of the kit gaps (section 2, "Kit gaps") come with a later pair, and this spec is pinned to it in a revision.
