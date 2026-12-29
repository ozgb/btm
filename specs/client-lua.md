# client-lua

This spec is part of Milestone 3 ("Mods", #1): the issue "Mods: Unsynced Lua and client mods" (#289) and the
presentation hooks of #336 that the four mods of section 4.12 need. It is behind the "mods" build feature: a build
without it has nothing of this spec. With it, nothing here runs unless the player has a client mod with a "lua" or a "shader" part,
or the mod set has a mod with a "shader" part or an unsynced "lua" part that the player has not switched off (`specs/mods.md`, sections 4.16
and 4.17).

## 1. Role

The client Lua runtime runs mods' unsynced Lua scripts on one player's machine. A script sees the player's input before
the game does, reads the match as that player sees it and the store of its own mod's match part, draws over the battle view or in its
place, changes the player's own interface (selection, camera, order mode), moves the points of the player's orders and build sites, and gives orders
as the player. It never writes match state: what it does to the match is only the commands a player could give, and they
go the way the player's own commands go. Another player's machine never runs it, and a match with it and one without it
that are given the same commands are the same match.

Terms:

- A **client script** is an unsynced "lua" part that is used: its "when", if it has one, is true for the player, and its
  mod's unsynced parts are not switched off. A **running mod** is a mod with at least one client script.
- A **script mod** is a mod of the set or a client mod of the player's with an unsynced "lua" part or a "shader" part (section 4.16), used or not. The mod
  menu (section 4.10) can make it a running mod, and end that, during a match.
- The **running order** is the order running mods are called in: the mods of the set, in load order, then the player's
  client mods, in the order of the player's list.
- A **callback** is a function a script gave to `Client.on` (section 4.3).
- The **battle rect** is the part of the screen that shows the map: from (128, 32) to the screen's right edge and 32
  pixels above its bottom edge.
- The **host** is btm's core and its host program; the **presentation** is the presentation module's mods build
  (section 2).
- An **error** is a Lua error; a **trap** is a WebAssembly trap or running out of fuel.
- Unit numbers, type numbers, cells (16 world pixels) and 16.16 positions are those of `specs/hooks.md` and the player's
  view (`kit:docs/view.md`). **World pixels** are whole pixels: the high 16 bits of a 16.16 position.

## 2. Interface

Two sides meet in this section. **Side A** is the client Lua module, the core's host side, the mods session and the host
program. **Side B** is the presentation's mods build. The boundary between them is the import group `client` and the exports
`ClientTest` and `ClientOrders`, and nothing else.

| Side | Owns |
| --- | --- |
| A | the client Lua module: its own sources beside those of `lua/`, and its build; the host's implementation of the `client` group and its declaration in the core's manifest (as the `netlobby` group is declared), in a new file of `core/src/play/`; the script texts, settings and pixel data of the running mods, in `core/src/mods/`; the choice of the presentation build a machine loads; the build script's lines for every new module, those of the presentation's two mods builds included; the input kinds 64 to 67 in the host program and its headless script |
| B | everything in `presentation/`: the cargo feature "mods", which combines with "mp"; the manifest additions; the raises, the state record, the actions, `ClientTest` and `ClientOrders` |

### The client Lua module

- It is a WebAssembly module of btm's own, built from the same Lua 5.4.9 sources and configuration as `specs/lua.md`
  states. It is not in the module set, and no digest, record or save names it.
- **Each running mod has an instance of its own**, with a linear memory of its own that it does not share with the match,
  another mod or the presentation. The mod's Lua state lives in an arena of 16777216 bytes (16 MiB) there. The instance
  has no import that writes the shared memory.
- Its imports and exports are side A's own: no other module, and no mod, sees them.
- It meters itself by rule version 1 (ABI section 11) and keeps the canonical-NaN rule, version 1 (`specs/TEMPLATE.md`,
  section 2, "NaNs").

### The presentation's mods build

The same source as the plain presentation built with the feature "mods", or with "mods" and "mp". A machine loads one of
the two, by whether it plays with "mp", exactly when the session has at least one script mod, or its set has the option `build_over_own_units` (`specs/mods.md`, section 4.6), or the player asks for pictures between the frames (section 4.20). In the last two cases with no script mod there is no mod menu; every other machine loads
the build it loads without this spec. With every raise answered as "no change", it draws, plays and sends what the
build without "mods" does.

It adds to the plain manifest: "client" 1 and "scene" 1 to `majors`, the group below and the group `scene` (section 4.15) to `imports`, and `ClientTest` and `ClientOrders`
to `exports` and `slots`.

| Import | Kinds | When the presentation calls it |
| --- | --- | --- |
| `client.Input` | `[linear, linear, int] -> int` | once a frame, before it looks at any input of the frame, in a frame that has a view and whose battle state is made (section 4.2), until the player has asked to leave the match |
| `client.Actions` | `[linear, int] -> int` | right after `Input`, again and again until it gives 0 |
| `client.Covers` | `[linear] -> int` | once a frame, right after the last `Actions` |
| `client.Message` | `[linear, int] -> int` | for each text the message log is about to get (`specs/presentation-battle.md`, 4.A.7), whatever it comes from |
| `client.Chat` | `[int, linear, int] -> void` | for each chat line for everyone that is typed on this machine or comes to it (section 4.17.5) |
| `client.Draw` | `[linear, int] -> void` | at the four draw points (section 4.6) |
| `client.Selection` | `[linear] -> int` | for each selection box the battle view has (section 4.6), before its lines are made |
| `client.Nano` | `[int] -> int` | seven times a frame, before `Covers`: once for each colour of a nano particle, 161 to 167 |
| `client.BuildSite` | `[linear, int, linear] -> int` | section 4.7 |
| `client.SiteRule` | `[] -> int` | at the start of each build site test: 1 when the set has the option `build_over_own_units`, else 0 |
| `client.OrderPoint` | `[linear, int, linear] -> int` | section 4.7 |
| `client.BuildCount` | `[linear, int, int] -> int` | section 4.7 |
| `client.View` | `[int, int] -> void` | twice a frame while a scale is not 1: before it draws the battle, and after the battle layer (section 4.14) |

- `Input(state, events, count)`: *events* is the frame's input array: *count* records of three i32, *kind*, *a*, *b*, as
  `specs/presentation-interface.md`, section 2, gives them. The host runs the "input", "chat" and "frame" callbacks, takes the
  consumed events out of the array in place, keeping the order of the others, and returns how many are left. The
  presentation then uses that count wherever it used the frame's.
- `Actions(buffer, size)`: the host writes the next queued action (below) at *buffer* and returns its length in bytes, or 0
  when none is queued. *size* is at least 32768. The presentation applies each action before it asks for the next.
- `Message(text, len)`: *text* is the *len* bytes of a message, at most 63, in a buffer of 63. The host may write another text
  there and returns its length; 0 gives the log no message. It reads the rules of section 4.17.2 and runs no script.
- `Chat(player, text, len)`: *text* is the *len* bytes of a chat line that the player of slot *player* wrote. The host keeps it for the "chat"
  callbacks of the next frame, and runs no script.
- `Covers(state)`: 1 when the battle view is covered (section 4.6), else 0. The answer holds until the next `Covers`.
- `Draw(state, layer)`: *layer* 1 is the battle layer, 2 the screen layer, 3 the ground layer, 4 the world layer.
- `Selection(box)`: *box* is nine i32: the unit number, then x and y on the screen of the box's four corners, in the order of
  `specs/presentation-battle.md`, 4.A.5, step 3. It returns 1 when a mod stands for the box, and the presentation then makes
  none of its lines.
- `Nano(color)` returns the colour to draw the frame's nano particles of that colour in.
- `BuildSite(state, type, site)`: *site* is two i32, the site's cell *cx*, *cz* (its north-west cell). `OrderPoint(state,
  mode, point)`: *point* is five i32: *x*, *y*, *z* (16.16), the unit under the pointer or −1, and the packed cell of the
  feature under the pointer (*cz* × 65536 + *cx*) or −1. Each returns 1 when the host changed the record, else 0.
- `BuildCount(state, type, count)` returns the count to use.
- `View(w, h)` with both above 0 makes the **battle surface**, a target named `BATTLEVIEW` of *w* × *h* pixels, the current target, with
  the whole of it as the clip. `View(0, 0)` shows its battle rect in the screen's and makes the screen the target again, with the
  screen's battle rect as the clip.

**`ClientTest`**, kinds `[linear, int, int] -> void`, is called by the host only from inside one of the imports above:
`ClientTest(sites, type, count)` has *count* records of four i32 at *sites*, at most 256: *cx*, *cz*, *valid*, *height*. The
presentation fills *valid* (1 or 0) and *height* (whole pixels) of each with what its own site preview would show for the
type at that cell, as the view stands. It changes nothing else. *sites* is the state record's *buffer*. An import may so
be running while the export runs: the presentation holds no state across a raise that `ClientTest` could change or that
an answer could make stale.

**`ClientOrders`**, kinds `[linear, int, int, int] -> void`, is called under the same terms: `ClientOrders(order, mode, type, count)`
has at *order*, which is the state record's *buffer*, a place *x*, *y*, *z* (16.16), a target unit or −1, and then *count* unit
numbers of the player's, at most 512. The presentation puts in the place of each unit number 1 when its interface could give that
unit the order, were it selected alone, else 0. It changes nothing else.

| Mode | The interface could give it |
| --- | --- |
| 2 to 9, 12, 13 | the unit's order cursor for the mode, the target when the view shows it or it is a contact, and the place is below 17 (`specs/presentation-interface.md`, section 4.7) |
| 10 | the unit's type has `canstop`, so the stop button is not gray |
| 14 | *type* is a building, a build page of the unit's type has its button, and the unit is finished and mobile |
| 0 | *type* is not a building, a build page of the unit's type has its button, and the unit is finished |

A build page's buttons are those of its file and of the download entries.

**The state record** is 168 bytes in the presentation's memory, i32 little-endian, filled anew before each import that
takes it. It is read-only to the host, apart from the bytes at *buffer*.

| Offset | Field | Value |
| ---: | --- | --- |
| 0 | version | 1 |
| 4 | flags | 1: a text field has the keyboard; 2: a dialog, a menu or the chat line is open over the battle; 4: the battle view is covered; 8: the right-click interface; 16: a selection box is being dragged |
| 8 | modifiers | 1 Shift, 2 Ctrl, 4 Alt, as the presentation holds them |
| 12, 16 | pointer | x, y in view coordinates (section 4.14) |
| 20 | buttons | 1 left, 2 right |
| 24, 28 | screen | width, height |
| 32, 36, 40, 44 | battle rect | x, y, width, height, in view coordinates |
| 48, 52 | scroll | the world pixels, x and z, at the battle rect's top left corner |
| 56 | order mode | section 4.5 |
| 60 | build type | the type being placed in mode 14, else 0 |
| 64 | hover unit | the unit under the pointer, or −1; in mode 14 always −1 |
| 68 | hover feature | its packed cell, or −1 |
| 72, 76, 80 | ground point | x, y, z (16.16) under the pointer |
| 84 | ground valid | 1 when the pointer is over the battle rect or the minimap, else 0 |
| 88, 92, 96, 100 | minimap | x, y, width, height of the map's picture on the screen |
| 104, 108 | site cell | cx, cz in mode 14 |
| 112, 116 | site height, site valid | as the preview shows them |
| 120 | selection count | |
| 124 | selection address | that many i32 unit numbers, in the selection's order |
| 128, 132 | buffer | the address and size, at least 4096 bytes, that `ClientTest` and `ClientOrders` use |
| 136, 140, 144, 148 | selection box | x0, y0, x1, y1 in view coordinates, when flag 16 is set |
| 152, 156 | scales | the UI scale and the zoom that are in effect, in thousandths (section 4.14) |
| 160, 164 | screen pointer | x, y on the screen |

**An action** is i32 words: *kind*, *n*, then *n* words.

| Kind | Words | The presentation's effect |
| ---: | --- | --- |
| 1 | unit numbers, at most 6553 | the selection becomes those of them, in order and once each, that the player may select; the order mode goes back to 1 when the selection changes |
| 2 | x, z | the camera stops following and is placed with that world pixel at the battle rect's middle, inside the camera's limits |
| 3 | mode, type | the order mode becomes *mode*; *type* is the build type for 14. A mode the selection can't use changes nothing, nor does mode 11, which has no button. Mode 1 is the interface's own return to the default: the pressed order or build button is released too |
| 4 | x, y, z (16.16), unit or −1 | the **pointed place** (section 4.6) |
| 5 | (none) | no pointed place |
| 6 | scale | the UI scale, in thousandths (section 4.14) |
| 7 | zoom, or zoom, x, y | the zoom, in thousandths, and the place in view coordinates that stays where it is; without one, the battle rect's middle |
| 8 | 1 or 0 | the selected units' panel is kept, or no longer (section 4.17.4). No script queues it: the host gives it, ahead of the queue, when what the running mods want together changes, and so never while none asks |
| 9 | player, length, text | a line of a mod for the message log (section 4.17.5): *player* is 0 to 9, or 10 for none, *length* that of the text in bytes, 1 to 63, and the text is four bytes to a word, the first in the lowest bits, with zeros after its end |
| 10 | margin | the room round the view, 0 to 64 (section 4.20). No script queues it: the host gives it, ahead of the queue, when it changes |
| 11 | x, y | the scroll that the player saw at the button event of this frame (section 4.20). No script queues it |

### Input kinds 64 to 67

The host program gives four input kinds beside those of `specs/presentation-interface.md`: the first three only when the session has a
script mod of its active session, a match joined from the menus included. They are 64, the wheel, *a* its steps, positive away from the player; 65 and 66, the middle button down and up; *b*
of these is 0; and 67, just before a button's event while the battle has pictures between the frames, whose *a* and *b* are the scroll that the player saw at that event (section 4.20). Kind 67 is offered to no callback: the host makes action 11 of it. A frame has at most one event of the wheel, whose steps are all those since the frame before it, beside its mouse event. They are offered to callbacks and the host always takes them out of the array, so no presentation sees them. A
headless script gives them with the lines `<frame> wheel N`, `<frame> mouse mdown`, `<frame> mouse mup` and `<frame> shown X Y`.

### Events

None. No sim event is recorded for anything here.

### Fuel and NaNs

Section 4.8 gives the client Lua module's fuel. The presentation's fuel and NaN rules are those of the plain build. Fuel
that a callback burns is not the presentation's: each call of `ClientTest` and `ClientOrders` has a frame's full fuel of its own, the presentation
goes on with what it had before the call, and it has the full fuel again with each action it is given. A trap in one of the two is the calling mod's trap.

### Arguments outside the block

- **The script's texts** are the bytes of the parts' files. There is no limit on their size but the arena.
- **The host's commands** are those the presentation's own `commands.Send` takes, with its checks.

## 3. State

- **Owned:** the mod menu's state, each running mod's Lua state, its images (section 4.6), its count of errors, and the queue of actions. All of
  it is the player's machine's own, outside the shared memory. It is never hashed, saved or recorded, and it ends with
  the match, but for the text of `Client.save`. What the player set in the mod menu stays until the program ends.
- **Read:** the player's view of the last tick, the map, the unit, weapon and feature definitions, the store of the script's own
  mod (section 4.5), and the files of the player's own namespace (`specs/mods.md`, section 4.4).
- **Between frames** the presentation keeps whether the view is covered and the pointed place.

## 4. Behaviour

Within one call, only the order of import calls is observable.

### 4.1 Starting and ending

- The running mods start in the first frame of a match that has a view, before that frame's input: for each, in the running
  order, its state is made, its libraries are compiled, and its scripts run, each in the manifest's order, in that one state.
- A script that raises an error, doesn't compile, or reaches a limit while it loads drops its mod (section 4.8).
- A match loaded from a saved game starts them the same way, with `Client.startTick` the tick it starts at.
- A mod that the mod menu changes starts anew during the match (section 4.10), in the same way. So does one from a mod folder of which a file
  changed (`specs/mods.md`, section 4.20).
- They end when the match is left or its last frame is shown. The frame of that last tick runs the callbacks as any other. The menus and the screens after a match have none.
- **Nothing runs** in a replay of a record, in a headless match with no presentation, or in a run that is judged against
  the kit.

### 4.2 The frame

In a frame with a view, in this order:

1. The host offers each input event, in order, to the mod menu (section 4.10), then to the "input" callbacks (section 4.4). The keys of
   `specs/mods.md`, section 4.20, are the host's before that.
2. The mods that the mod menu changed in step 1 start anew, in the running order. Then the "chat" callbacks run for each chat line since the
   frame before (section 4.17.5), and then the "frame" callbacks, once each.
3. The presentation applies the queued actions, in the order they were queued, then asks whether the view is covered.
4. The presentation handles the events that are left, as it does without mods. "site", "point" and "count" callbacks run
   as it needs them.
5. It draws. When a building is being placed, it first works out the preview's site, so `siteX`, `siteZ` and `siteValid`
   are those of the preview at every draw point. "drawground", "selection", "drawworld", "draw" and "drawscreen" callbacks run at the draw points.

An action queued in step 4 or 5 is applied in the next frame's step 3. A command is sent when its function is called, so
it takes the same tick as a command the presentation sends in that frame.

### 4.3 Script API: `Client`

The libraries are those of `specs/lua.md`, section 4.5, with one difference: `math.random` is seeded by the host from a source
that is not the match's. `require` is that of `specs/lua.md`, section 4.10, for the mod's libraries, synced and unsynced. The API of `specs/lua.md`, section 4.7, is not there, but `UnitDefs` and `WeaponDefs`, which section
4.5 here extends, and the part of `Store` that section 4.5 gives. Globals a script makes are seen by its mod's other scripts only.

| Name | What it is |
| --- | --- |
| `Client.on(name, fn)` | registers a callback. *name* is "input", "frame", "drawground", "drawworld", "draw", "drawscreen", "selection", "site", "point", "count" or "chat". A second one for the same name in the same mod replaces the first. Any other *name* is an error |
| `Client.startTick`, `Client.late` | the tick the scripts started at; `true` when it is more than 1 |
| `Client.tick()` | the tick of the view |
| `Client.time()` | milliseconds of a clock that never goes back, from 0 at the match's first frame with a view |
| `Client.setting(n)` | the value of the mod's *n*th setting, from 1, in declaration order, as `Mod.setting` of `specs/lua.md` gives it; for a client setting, the player's value |
| `Client.file(path)` | the bytes of a file of the player's namespace as a string, or `nil`. A mod's own icons and texts are unsynced "data" parts, read this way |
| `Client.save(text)` | keeps a string of at most 1048576 bytes, any bytes, for the mod on this machine, in place of the one before. `true` when it is kept; `false` when it is longer or this run keeps nothing (below) |
| `Client.saved()` | the string kept last, in this match or in an earlier one, or `nil` |
| `Client.sound(path, volume[, x, z])` | plays a sound file of the player's namespace (below). The result is the number of the sound, which is above 0, or `nil` when none is played. *volume* is an amplitude, any finite number, held to 0 to 1; *x*, *z* a place in world pixels, both or neither |
| `Client.soundStop(sound)` | ends the sound of that number at once, if the mod started it and it still plays. Any other number does nothing |
| `Client.soundRule(name[, play[, gap]])` | sets the mod's rule for a sound of the game (section 4.17.1) |
| `Client.textRule(text[, replacement])` | sets the mod's rule for a message of the game (section 4.17.2) |
| `Client.message(text[, player])` | queues action 9: a line for the message log (section 4.17.5). *player* is 0 to 9; another number is an error |
| `Client.log(text)` | writes one line, the mod's name first, on the error stream |

**Kept texts.** Each mod has one, by its manifest's name, so a later version of the mod finds it. It is a file named from the name's letters and
digits and a digest of the whole name, in the folder that the environment variable `BTM_CLIENT_SAVES` names when it is set and not empty,
else in the folder `client-saves` beside the default mod store's `store` (`specs/mods.md`, section 4.2). Without the variable, a run with no
player at it (a headless one, in real time or not) keeps nothing and reads nothing. A changed text is written beside the frames and at
the match's end. Between two writes during a match there is at least a second, or a second for each whole 65536 bytes of the text when that is more; the file is replaced whole. A file that is missing, longer or can't be read counts as none, and one that can't be written
is a line on the error stream, once until it is written, and is tried again after the pause and at the match's end: neither is an error of the script. The text is the player's own: no other machine is told of it, and it is in no
hash, record or save of the match. A script that makes orders depend on it makes them as a player would.

**Sounds.** *path* is as in `Client.file`, so a mod's own sounds are unsynced "data" parts. The file is a RIFF WAVE file of at most 1048576 bytes with a
"fmt " chunk before its "data" chunk: format 1 (PCM), 1 or 2 channels, 8 or 16 bits a sample, 8000 to 48000 frames a second, and at least one frame. A
"data" chunk that is cut short plays as far as it goes. It is played once from its start.

- The result is `nil`, and nothing plays, for a file that is missing or is not as above, when the scripts of all mods have started 8 sounds in this frame, and
  for a new path when 64 paths have been asked for in the match or the sounds kept would pass 16777216 samples. A path is read once a match, and that reading counts as one of `Client.file`.
- The amplitude is *volume* times the player's volume of the game's effects. With a place, it is also panned and fainter with distance as a sound of the
  game's own in the positional sound mode is, whatever the player's sound mode: the place it is given has the ground's height there, or the sea's where that is higher, and is taken
  from the middle of the battle rect as `specs/presentation-sound.md`, section 4.5, does it.
- At most 16 sounds of scripts play at once: one more cuts the oldest. They take none of the voices of the game's own sounds, which play as they do without
  them, and they end when the game stops all of its sounds. A mod's sounds end when it is dropped, or started anew or switched off in the mod menu, and all of them when the match does,
  but for those started while `View.result()` is not `nil`: they play on after the match, until the game next stops all of its sounds.
- No two sounds that play have the same number, whichever mods started them. What a stopped sound leaves in the sound log is the line of its start.
- Each sound played is a line of the frame's sound log, after those of the presentation: the tick, `client_sound`, the mod's name, `/` and the path (a byte that is not
  printable ASCII as `?`), the volume in thousandths, then x, `-` and z of the place from the middle, or three `-`. A run with no window logs it and plays nothing. The counts and
  digests of the presentation's own sound requests leave it out.

### 4.4 Input

An "input" callback gets one table: `type`, `x`, `y` (the pointer after the event, in view coordinates), `screenX`, `screenY` (the same on the
screen, section 4.14), `shift`, `ctrl`, `alt`, and:

| `type` | Other fields |
| --- | --- |
| "keydown", "keyup" | `key`, the virtual-key code (`specs/host-window.md`, section 4.6); `repeated` on a "keydown" of a key already held |
| "char" | `char`, the character's code |
| "move" | none |
| "down", "up" | `button`: 1 left, 2 right, 3 middle |
| "wheel" | `steps` |

A callback that returns `true` **consumes** the event: no later mod is offered it, and the presentation doesn't get it.

- A key's or character's event is not offered while a text field has the keyboard. No event but "keyup", "up" and "move" is offered
  while a dialog, a menu or the chat line is open.
- A consumed "keydown" consumes the "char" events its press makes, without offering them.
- "keyup" and "move" are offered and never consumed, and so is "keydown" of Shift, Ctrl and Alt: what a callback returns
  for them is ignored.
- The "up" of a consumed "down" is offered to every mod and always consumed; the "up" of a "down" that was not consumed
  never is.
- The window's close request, the music's ends and the settings events are not offered.

`Client.held(key)` is `true` while the key of that code is held, whoever consumed its press. In an "input" callback the keys
are as the event it is given leaves them, and `shift`, `ctrl` and `alt` too; `UI.state()` is as the frame began.

### 4.5 Reads, the interface and orders

**Column reads.** A function below with *columns* takes a list of column names and returns a table with a list for each,
all of one length and order, and that length as `n`. An unknown column is an error. It is one host call whatever the
number of rows. A column, a definition's field or a state's field that says whether something is so is a boolean: `own`,
`allied`, `selectable`, `building`, `moving`, `sonar`, `seen`, `startSeen`, `splash`, `builder`, `flying`, `mobile`, `canHover`, `floater`,
`amphibious`, `reclaimable`, `indestructible` and `geothermal`, and the flags and buttons of `UI.state()`. `building` is true while the unit is under construction. A feature's
`cx`, `cz` are its north-west cell.

| Function | Rows | Columns |
| --- | --- | --- |
| `View.units(columns)` | the units the player's view shows: its own, those it controls, and those in sight, cloaked ones only for a player whom a mod shows them (`specs/los_radar.md`, "The mods build"). A unit the view marks unseen is left out | `id`, `type`, `owner`, `x`, `y`, `z` (world pixels), `heading`, `pitch`, `bank`, `moving`, `flying`, `speed`, `health`, `damaged`, `kills`, `own`, `allied`, `selectable`, `building`, `built`, `group`, `order` (the first order's kind, a standing one's too; 0 when it has none). Of a unit the player neither owns nor controls it gives what the interface's panel shows: `kills`, `group` and `order` are 0, and `health` is −1 when its type has `hidedamage=1`. The `health` of a unit that is dying is 0 |
| `View.contacts(columns)` | radar and sonar contacts with no row in `View.units` | `id`, `owner`, `x`, `y`, `z`, `sonar` |
| `View.projectiles(columns)` | projectiles in sight | `weapon`, `x`, `y`, `z`, `kind`, `startX`, `startY`, `startZ`, `startSeen`, `tick`, `color`, `own` |
| `View.explosions(columns)` | the explosions in sight, splashes included | `id`, `picture`, `x`, `y`, `z`, `frame`, `size`, `splash` |
| `View.features(columns)` | features on cells the player has explored | `type`, `cx`, `cz`, `x`, `y`, `z`, `seen` (in sight now) |
| `View.orders(u, columns)` | the queue of a unit the player owns or controls; no row for any other | `kind`, `type` (a build's), `target` (−1 for none, or when the view doesn't show that unit), `x`, `y`, `z` (0 for an order with no place, and for one whose target the view doesn't show) |

A contact has no type, and its position is the one the radar shows, not the unit's. A feature's `x` and `z` are the middle of its
footprint, and `y` the ground there; its sight is that of the middle of its north-west cell.

`flying` is true for a unit in the air (bits 0 and 1 of the view's `flags` are 2), so not for an aircraft that has landed. `speed` is how fast the unit's place moved over the ground between the last two views, in pixels a
second of 30 ticks, rounded; it is 0 for a unit that the view before didn't show, and in the first frame in which a script asks for it. `built` is how far the unit is built, from 0 to 1000 for a finished one, rounded down.

`damaged` is the view's `recentlyDamaged`: 240 from any damage to the unit (`specs/weapons.md`; a paralyzer's too, and repair is none), then one less each tick down to 0
(`specs/units.md`, `UpdateUnitBody`). So 240 − `damaged` is how many ticks ago the unit was last damaged, while it isn't 0. New damage sets it to 240
again: a unit was damaged since a view of *p* ticks before when `damaged` is above what it was less *p*, and above 0. Damage that comes in a tick
before the unit's own step of that tick shows as 239. The minimap blinks a unit while this isn't 0
(`specs/presentation-battle.md`, section 4.E.12), whether or not its type has `hidedamage=1`: that key keeps back only the bar of the
health. So for such a type `damaged` is given too when the unit is on the minimap (it has a row in the view's `blips`). It is −1, not told, for one
that isn't there and that the player neither owns nor controls: a unit with only a corner in sight, for example. A script takes a −1, now or
in the view before, as not known, and not as 0.

A player who only watches reads the same columns by the same rules. It has no units, so `health` is −1 for each type with `hidedamage=1`; as watch mode
puts every unit on the minimap (`specs/players.md`, "Watch mode"), `damaged` is told of all it sees. The number is the match's, the same on every machine at the same tick. A match loaded from a
saved game goes on with the save's. In a replay no script runs (section 4.1), so nothing reads it there.

A unit's `y` is its own height, in the air for an aircraft. `heading`, `pitch` and `bank` are its angles, 65536 to a turn: `heading` from 0 to 65535, the other two from
-32768 to 32767. `moving` is true when its own movement changed its place in the last tick; it is false for a structure and for a unit that is carried.

`own` of a projectile is true for one that the player fired. A projectile's `kind` is its weapon's shot kind, 0 to 7 (`specs/presentation-battle.md`, section 4.D.5): 0 a beam, 1, 3 and 6 a model,
2 a lens, 4 a shell, 5 a flame, 7 lightning. `startX`, `startY`, `startZ` are where it was fired from, the place of the weapon's muzzle piece, in world pixels, and `tick` the tick it was fired
at. A start that is not in sight would tell of a unit the player doesn't see: `startSeen` is then false and the start is the
projectile's own place. It is so too for every shot of a weapon with `cruise`, as the match keeps where that one flies to in its place. The start of a beam follows its end once the beam's `duration` is over (`specs/weapons.md`), so the muzzle is the start in the row's first ticks. `color` is the palette index that a beam or a lightning is drawn in, and -1 for the other kinds.

An explosion is a row of the view's debris that has a picture and whose place is in sight by the test of
`specs/presentation-battle.md`, section 4.B.7. The view holds the rows of unseen places too, and a script isn't given them. `id` is a
number from 1 that stays with the explosion and is not used again in the match. It is given when the explosion is first
read in sight, so an `id` that a script hasn't seen is a new explosion, and the numbers tell nothing of those that nobody saw. `frame` is the
number of its picture's frame, from 0, and `size` that frame's longer side in pixels, 0 when it isn't known. `splash` is true for a splash
of water: the picture is the game's own (index 0 of `specs/presentation-battle.md`, section 4.D.6.1), or a weapon's water explosion on a map without lava. One that is also the picture of an explosion counts where the ground is below the water.

`picture` is the number of the explosion's picture, the index of `specs/presentation-battle.md`, section 4.D.6.1: 0 to 520, one number for one
animation as long as the match lasts. The `explosionPicture` and `waterPicture` of `WeaponDefs` are such numbers: of the weapon's
explosion, and of the one it has when it hits the water, or the lava of a map with lava. They are −1 for a weapon without that picture. Weapons with the same
animation have the same number, so an equal number says that the explosion can be of that weapon, not that it is. A number means nothing in
another match, which may have other weapons.

| Function | Result |
| --- | --- |
| `View.player()`, `View.players(columns)` | the viewer's index; the players: `index`, `color`, `allied`, `metal`, `energy` (the last two 0 but for the viewer and the player it controls, as in the view: an ally's too) |
| `View.result()` | "won" or "lost" once the match is over for the player with that result (the view's `endFlags` 0x4 with 0x20 or 0x40), else `nil` |
| `View.sight(x, z)` | 0 unexplored, 1 explored, 2 in sight, for a world pixel; 0 outside the map. With line of sight off every explored cell is 2 |
| `View.sightGrid()` | the whole grid: a string of one byte (0, 1 or 2) for each square of 32 pixels of the flat picture of the ground, where a point is at z − floor(y / 2), row by row, then its width and height |
| `Map.size()` | the width and height in cells, then the sea level |
| `Map.lava()` | `true` when the map's sea is lava: its `lavaworld` is not 0 |
| `Map.windRange()` | the map's least and greatest wind speed, as the match took them from the map's `minwindspeed` and `maxwindspeed` |
| `Map.tidal()` | the map's tidal strength, a number |
| `View.wind()` | the wind now: its speed, its strength, and x and z, the wind the player's view holds (below) |
| `Map.height(x, z)` | the ground's height at a world pixel |
| `Map.metal(cx, cz, w, h)` | the metal of each cell of that rectangle as a string of bytes, row by row; 0 outside the map |
| `UnitDefs[k]` | for each unit type *k* from 1 to the last, and `nil` past it: `custom` as in `specs/lua.md`, and `name`, `unitname`, `description`, `side`, `footprintX`, `footprintZ`, `energy`, `metal`, `health`, `builder`, `flying`, `mobile`, `canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `needsGeothermal`, `modelHeight`, `modelWidth`, `modelLength`, `buildRange`, `extractsMetal`, `radar`, `sonar`, `radarJammer`, `sonarJammer`, `cloakDistance`, `sight`, `weapons` (a list of weapon IDs), `explodeAs` and `selfDestructAs` (the weapon IDs of the keys `explodeas` and `selfdestructas`, 0 for a key that names no weapon), `categories` (a table with each category word, in upper case, as a key) |
| `WeaponDefs[i]` | `custom`, `name`, `range`, `coverage`, `area`, `reload` (in ticks), `kind` (a projectile's, above), `damage` (the default one), `velocity` (pixels a tick), `shake` (the key `shakemagnitude`), `explosionPicture` and `waterPicture` (numbers to compare with an explosion's `picture`, above), and the booleans `ballistic`, `startSmoke`, `targetable` and `interceptor`, the weapon file's keys of those names |
| `FeatureDefs[k]` | `name`, `category`, `height`, `model`, `flammable`, `footprintX`, `footprintZ`, `metal`, `energy`, `reclaimable`, `indestructible`, `geothermal` |

A feature type's `category` is the key of that name in the feature's file, in lower case, and "" without one; `height` is the key `height` as the game keeps it, 0 to
255; `model` is true for one drawn as a model, a wreck for example, and false for one drawn as a picture; `flammable` is the key `flamable`.

**Wind and tides.** The speed is the match's wind speed, in the units of `Map.windRange()`, and the strength the number that wind
generators are paid by (`specs/wind_meteors.md`): the speed / 5000, at most 1. A wind generator makes the strength times its
`windgenerator` in energy and a tidal generator `Map.tidal()` times its `tidalgenerator` (`specs/economy.md`), unless a mod of the
match changes what they make. x and z are the view's `windX` and `windZ`, by which smoke drifts (`specs/presentation-battle.md`): only
their direction is given a meaning, the wind blows towards (x, z) from the middle, with z down the map. None of this is hidden from a
player: the map's range and tidal strength are in its file, a generator shows what it makes, and smoke shows the wind. Before the
wind's first change the speed is 0. The match's time is `Client.tick()`, 30 to a second at normal speed; in a match loaded from a
saved game it goes on from the save's.

`explodeAs` is the weapon that a unit of the type sets off when it dies, and `selfDestructAs` the one of its self-destruction, unless a mod of
the match has it set off another (`DeathWeapon`, `specs/hooks.md`). The explosion where such a unit blew up has one of that weapon's two pictures.

`needsGeothermal` is true for a type whose yard map has a cell that needs a geothermal feature under it
(`specs/presentation-interface.md`, the yard map), and so can only be built on a vent.

`canHover`, `floater`, `amphibious`, `waterline` and `minWaterDepth` are the keys of the unit's file of those names, as
`specs/units.md` reads them. `movementClass` is the name of the type's movement class, as the game's `gamedata/moveinfo.tdf` writes it, and "" for a type without one. `modelHeight`, `modelWidth` (along x) and `modelLength` (along z) are the size in pixels of the type's
model at rest and unturned: the height is the one the game itself uses, and the other two are over the corners of the model's faces, but
for a piece's selection face and faces of fewer than 3 corners, rounded up. They are 16 times the footprint when the match has no model for the type.

**The store.** `Store` reads the store that the match part of the script's own mod writes (`specs/hooks.md`, section 4.8). A client
script can't write it, and no function names a mod: an argument past those below is an error, so no other mod's store can be read.

| Function | Result |
| --- | --- |
| `Store.size()` | the store's size in bytes |
| `Store.read(offset, size)` | the *size* bytes of the store from *offset*, as a string; `nil` when *offset* or *size* is negative or `offset + size` is past the store's size |
| `Store.load()` | the value whose store encoding is in the store, as `Store.load` of `specs/lua.md`, section 4.7, gives it, with its error `bad store encoding`, and `nil` for a store never saved to |

- **Arguments.** An *offset* or *size* that is missing or isn't a whole number of 32 bits is an error, with or without a store. An extra argument
  that is `nil` is as good as none.
- **No store.** Each gives `nil` for a mod without a store: a client mod, in the player's list or in the set's, and a mod of the set whose
  manifest gives no `store`.
- **When.** The store is read as it stands after the last finished tick, with what handlers wrote since for a command that a single
  match applies between two ticks. No part of the match runs during a frame, so all callbacks of a frame see the same bytes. The scripts' load
  sees them too, so a script that starts late finds what the match part keeps. The store of a mod that was dropped from the match stays
  readable, as it was then.
- **Who sees it.** The store is the match's, not a player's: every machine holds the whole of it, whoever plays there. So a value that a mod
  keeps for one player reaches the script of every player, and the script that shows it only to the one does so out of good
  manners. It is no place for a secret.

**The interface.**

| Function | What it does |
| --- | --- |
| `UI.state()` | a table of the state record: `pointerX`, `pointerY`, `left`, `right`, `shift`, `ctrl`, `alt`, `screenW`, `screenH`, `viewX`, `viewY`, `viewW`, `viewH`, `scrollX`, `scrollZ`, `mode`, `buildType`, `hover` and `hoverFeature` (`nil` for none), `x`, `y`, `z` (the ground point in world pixels, `nil` when not valid), `siteX`, `siteZ`, `siteValid`, `scale`, `zoom`, `screenX`, `screenY` (section 4.14), `covered`, `rightClick`, `dialog`, `typing`, `minimap` and `box` (each a list x, y, width, height; `box` `nil` when none is dragged) |
| `UI.selection()` | the selected unit numbers, a list |
| `UI.select(list)` | queues action 1; an empty list clears the selection |
| `UI.camera(x, z)` | queues action 2; *z* is in the flat picture of the ground, z − floor(y / 2) of a point |
| `UI.mode(mode[, type])` | queues action 3 |
| `UI.scale(s)` | queues action 6: the UI scale, a number above 0 |
| `UI.zoom(z[, x, y])` | queues action 7: the zoom, a number above 0, and the place that stays where it is |
| `UI.cover(on[, x, y, w, h])` | whether this mod covers the battle view (section 4.6), and the rectangle of the screen that it shows the whole map in |
| `UI.keepMapFeatures(on)` | whether this mod has the map's walls shown out of sight (section 4.17.3) |
| `UI.keepPanel(on)` | whether this mod has the selected units' panel open again after the game closed it (section 4.17.4) |
| `UI.pointAt(x, y, z[, unit])`, `UI.pointAt()` | queues action 4, in world pixels, or 5 |
| `UI.toScreen(x, y, z)` | the screen position of a point: x − scrollX + the battle rect's x, and z − floor(y / 2) − scrollZ + its y |

*mode* is 1 default, 2 move, 3 attack, 4 special attack, 5 unload, 6 load, 7 guard, 8 repair, 9 patrol, 11 teleport,
12 reclaim, 13 capture, 14 build.

**Orders.** *units* is a list of unit numbers, or `nil` for the selection. Each function sends the command the interface sends
for the same act, through the same function of the host with the same checks: a single match applies it, a match between
people submits it to lockstep, and a record holds it as any other. A unit the player can't select (the column `selectable`) is
left out. Each returns `true`, or `false` when nothing was sent, as for a place or cell outside the map, or a target that is
neither in `View.units` nor in `View.contacts`.

A mod can give a unit no order that the game's own interface would not. In each function but `Order.give` with mode 1, a unit
to which the interface could not give the order were it selected alone is left out, by `ClientOrders`. In mode 1 the orders
module itself decides what each unit does, as for a click.

| Function | Command |
| --- | --- |
| `Order.give(units, mode, x, y, z, target, queue)` | the group order of *mode* (not 11 or 14) at a place, on *target* (a unit number or `nil`), after the units' orders when *queue* is true, else in their place. The place's height is that of the ground, or the sea's where that is higher: *y* is not used |
| `Order.stop(units)` | the stop order |
| `Order.build(units, type, cx, cz, queue)` | the build order of *type* with its north-west cell there, to those of the units that have it on their build pages. `false` when the site isn't valid by `ClientTest` |
| `Order.produce(unit, type, count)` | adds *count* of *type* to a factory's queue, or takes them out when it is negative. `false` when the factory's build pages don't have the type |
| `Site.test(type, sites)` | *sites* is a flat list cx1, cz1, cx2, cz2, ... of at most 256 sites; the result is a list of booleans and a list of heights, by `ClientTest` |

An order to units more than 512 slots apart takes a command for each set of 512 slots with one of them (`specs/engine-play.md`, 4.14);
when there is no room for all of them, none is sent.

A mod can send at most 512 commands in a frame; past that the functions give `false`. So they do when lockstep takes no more of
the player's commands. At most 1024 actions of all mods together can wait in the queue, with at most 65536 numbers in them: one more is an error.

### 4.6 Drawing, and covering the view

**The draw points.** "draw" callbacks run on the battle layer: after the units, effects, fog and the presentation's own site
preview, and before the score panel, the messages and every panel; the clip is the battle rect. "drawscreen" callbacks run on
the screen layer: after everything but the cursor, with the whole screen as the clip. In each, the mods are called in the
running order, so a later one draws over an earlier one; but while a mod covers the view, its "draw" callback comes before the
others', so that what they draw shows on its picture whichever loads first. Before each callback the target is the screen and the clip is
the layer's; after the last, the presentation's own target and clip are as they were. A draw function called outside a
draw callback is an error.

Two layers lie under these, both with the battle rect as the clip. "drawground" callbacks run on the ground layer: right after the
terrain (`specs/presentation-battle.md`, 4.A.2, stage 1), under the features, units and effects. "drawworld" callbacks run on
the world layer: after stage 16 and before the fog, which covers what they draw where the player has no sight. Neither runs while the view is
covered.

**"selection"** callbacks run for each selected unit whose box the battle view is about to draw (`specs/presentation-battle.md`, 4.A.5),
where the box is drawn: under that unit and over what is behind it. The clip is the battle rect, and the draw functions
work as in a draw callback. A callback gets a table: `unit`, its number; `corners`, a list of x and y in turn of the box's four
corners on the screen; `x` and `y`, their mean, and `radius`, the distance from there to the furthest, all rounded. A callback that returns `true` stands for
the box, whose own lines are then not drawn; every mod's callback is called all the same. A player who turned the game's selection boxes off has no such calls.

Coordinates are pixels of the layer's target, view coordinates but for "drawscreen" (section 4.14), from −1000000 to 1000000, colours are palette indices 0 to 255, and x1, y1 are the first pixel
outside. A radius is at most 32767, a dot's size 1024, and a text 1024 bytes.

| Function | What it draws |
| --- | --- |
| `Draw.fill(x0, y0, x1, y1, color)`, `Draw.rect(x0, y0, x1, y1, color)` | a filled rectangle; its outline |
| `Draw.line(x0, y0, x1, y1, color)` | a line |
| `Draw.circle(x, y, radius, color[, dashes])` | a circle, dashed when *dashes* is given |
| `Draw.text(x, y, text, color[, font])` | text with no background; *font* is "small" (the default) or "normal". As the game's own, text that isn't wholly inside the clip isn't drawn |
| `Draw.clip(x0, y0, x1, y1)`, `Draw.clip()` | sets the clip, inside the layer's; the layer's own again |
| `Draw.dots(xs, ys, colors, size)` | a filled square of *size* pixels, centred, for each entry of the lists |
| `Draw.image(image, x, y)`, `Draw.images(image, xs, ys)` | an image with its top left corner there; the same image at many places |
| `Draw.site(type, cx, cz, color)` | the outline of the type's footprint at that cell, on the pixels of the game's own placement box: at the height `ClientTest` gives the site, which is the lowest ground under the building, or the water's for one that floats; while the view is covered, its place in the covering mod's map rectangle, or nothing when that mod gave none |
| `Draw.color(player)` | not a drawing: the palette index of a player's colour; of one that `Draw.playerColor` replaced, the index nearest to the new colour but for 9, which pictures are transparent in |
| `Draw.playerColor(player, red, green, blue)`, `Draw.playerColor(player)` | not a drawing, and it can be called at any time: shows the player in that colour, each part an integer from 0 to 255; without one, gives up the mod's own (section 4.18) |
| `Draw.nano(colors)` | not a drawing, and it can be called at any time: the nano particles' colours from the next frame on, a list of at most 7. A particle of colour 161 + *i* (`specs/presentation-battle.md`, 4.D.4.5) takes entry *i* of them, counted from 0 and round again. The list given last wins; an empty list, or `nil`, gives up the mod's own, and so does the mod's being dropped or started anew (section 4.10), and then the last of the other mods' lists is used |
| `Draw.rgb(color)` | not a drawing: the red, green and blue of a palette index, three numbers from 0 to 1. It can be called at any time |

**Images.** Each function gives a handle, or `nil` when the file isn't there or isn't what it should be. They can be called
at any time. `Image.free(image)` gives one up. A mod holds at most 256 images and 16777216 pixels; past that the
functions give `nil`.

| Function | Image |
| --- | --- |
| `Image.pcx(path[, transparent])` | a PCX file of the player's namespace. A row has the header's bytes per line when that is more than the width and the file has them all, and what is past the width is dropped. The game itself reads rows of the width (`specs/presentation-frontend.md`) |
| `Image.gaf(path, entry, frame)` | a frame, from 0, of a GAF file's entry |
| `Image.pixels(w, h, bytes[, transparent])` | *w* × *h* palette indices, row by row |
| `Image.recolor(image, from, to)` | a copy with one palette index changed to another; pixels changed to the transparent index become transparent |
| `Image.map(w, h[, fog])` | the map's ground scaled to *w* × *h*: each pixel is the palette colour nearest the mean of the ground it covers. With *fog* true, a pixel whose place is unexplored is 0, and one explored but not in sight is its colour through the palette's gray table. A pixel that covers 4 pixels of the ground or more along both axes takes the mean from squares of 2, 4 or 8 pixels, the largest of which it covers two. The picture is of the flat ground art, so a point is at z − floor(y / 2) in it |
| `Image.refresh(image)` | makes the fog of a map image anew from the current sight |

`Image.size(image)` gives an image's width and height.

**Covering.** The battle view is covered while any running mod's last `UI.cover` was true. While it is:

- the presentation draws nothing of the battle in the battle rect: no ground, unit, effect, fog, order line, site preview
  or box. The battle rect is filled with colour 0, and the battle layer is drawn on it. The panels, the minimap, the
  messages and the sounds are as ever;
- the pointer over the battle rect has no unit, feature or ground under it, and starts no selection box: a left press is
  a click at once. A Ctrl right press starts no scrolling. The pointer at the screen's edges, the panels' too, doesn't scroll the camera. The arrow keys still scroll;
- with a **pointed place**, the presentation takes that place and unit as what is under the pointer, wherever in the
  battle rect the pointer is: the cursor's picture, a click that gives an order, and a build site all follow it. The
  covering mod sets it as the pointer moves. A press uses the place that was pointed when `Input` took its event, with
  the actions that `Input` queued applied, however much later the presentation handles it, and also when the view is no longer covered then. The feature
  under the pointer is the one at that place. The state record's ground point, its valid flag, the hover unit and the site cell follow it
  too; with none, the ground point isn't valid. It ends with action 5 or with the covering;
- a press in the battle rect that no callback consumes and that has no pointed place does nothing.

### 4.7 The three interface hooks

A callback of these gets a table and returns nothing for "no change". The mods are called in the running order, each given
what the one before it left. They don't run for an order that a script gives.

| Callback | Called | The table | It returns |
| --- | --- | --- | --- |
| "site" | in mode 14, whenever the presentation works out the site under the pointer: for each preview it draws and for the click that places it | `type`, `cx`, `cz`, `shift`, `ctrl`, `alt`, `covered` | *cx*, *cz* |
| "point" | in every other mode, when a click or a right press is about to give an order, and when the cursor's picture is worked out | `mode`, `x`, `y`, `z` (world pixels), `hover`, `hoverFeature` (its cx and cz, a list), each `nil` for none, and the same four | *x*, *z*; the height becomes the ground's there |
| "count" | when a click on a build button is about to add to a factory's queue, or take from it | `type`, `count` (negative to take), `shift`, `ctrl`, `alt` | the count, from −1000 to 1000; 0 sends nothing and makes no sound. It isn't called for a button that names no unit type |

- The preview and the click use the same replaced site, and its test is made after the replacement.
- An answer that is not of integers, or a cell or place outside the map, counts as no change and as an error of the mod.
- A replaced point keeps the unit under the pointer: an order on a unit stays on that unit.

#### Building over your own units

This is a rule of the match's set, not of a client mod: the option `build_over_own_units` (`specs/mods.md`, section 4.6), so that every player of a match has it
alike. It takes a set with the option; no script is needed.

**The test.** In step 3 of the build site test (`specs/presentation-interface.md`, 4.4.7) a cell that would fail for its unit (an open or closed yard cell, a unit
not 0, *S* 1) passes when the unit is **the player's own and can leave**: a row of `PlayerView.units` whose `owner` is `PlayerView.controller`, `immobile` 0 and
`buildLeft` 0.0, whose number has the cell's entry as its low 15 bits (the entry 256 for the number 32768) and whose `x` and `z` are within 8 cells of the cell along each axis. Any other unit fails the
cell as before, whatever the player knows of it, so that the test tells nothing the game did not. Every other step is unchanged. The test is the one of the preview,
the click, `Site.test`, `Order.build` and `Draw.site`.

**The box.** Where the site is valid and a cell passed by this rule, the placement box (`specs/presentation-battle.md`, 4.A.5) has the colour `UiColour[14]`, yellow.
The state record's validity (section 4.4, what `UI.state().siteValid` gives) is 1 there, as for any valid site.

**The arrival.** The builder's order clears the site as `specs/hooks.md`, `AllowSiteClearing`, says: under this option the engine's answer is yes. It sends off
units that are idle. The builder tries again every 30 ticks and gives up after about eleven tries, with what it says without this rule, when a unit does not leave:
one that has an order of its own and stays by it, one that a handler of `AllowSiteClearing` holds back, one that cannot move (paralysed, or walled in). A unit that
leaves by its own order before the last try lets the building begin. A carried unit holds no cell. Computer players' own site tests are the game's, unchanged.

### 4.8 Limits, errors and dropped mods

- **Instructions** are counted as `specs/lua.md`, section 4.4, counts them. A script's load may take 10000 firings, a
  callback 1000 (about 1,000,000 instructions), and all of a mod's callbacks of one frame together 4000. The firing that
  reaches a limit raises `instruction limit reached`.
- **Fuel** is 1100000000 for a load and 110000000 for a callback.
- **Costs outside the instructions** have caps for a mod in a frame: 16384 sites tested by `Site.test`, `Order.build` and `Draw.site` (which
  tests a site once a match), 262144 units asked about by the order functions, 262144 things drawn, a dot, a repeated image or a look (section 4.19) being one each and what is sent to shaders among them (section 4.16), and
  67108864 pixels of images made or refreshed. A call that would pass one is an error and does nothing. `Image.pcx` and `Image.gaf`
  count their pixels before they decode the picture, by its header: a PCX file's row as the longer of its width and its bytes per line, and a
  GAF frame with those of its parts, or their runs where they are more. `Client.save` and `Client.saved` count as reading a file of the text's length. `Client.file`, `Image.pcx` and `Image.gaf` count the file's bytes and 65536 more, whether or not they
  find it, to 67108864, the file that reaches it included. `Image.gaf` counts a path once a frame, however many of its frames are asked for,
  and doesn't read a file with more places of frames and parts than a quarter of its bytes or 1048576, or more runs or more rows than four
  times what it counts, or more than 134217728 runs, as one whose pieces lie over each other can have. `Draw.color` counts as `Image.gaf` when it reads a colour.
  `Store.read` and `Store.load` count the bytes they read of the store to 67108864: `Store.load` the value's encoding and its length, not the rest of the store.
  A load counts as a frame of its own.
- **An error** in a callback ends that callback. What it drew, sent and queued before stays; its answer is "no change", and an
  event it was given is not consumed. The message goes on the error stream as `Client.log` writes a line, at most once for
  each different message, and over the battle view (`specs/mods.md`, section 4.20).
- **A "selection" callback that fails** isn't called again in that frame, so a frame counts at most one error of it however
  many units are selected. The boxes of the units left are the game's own, unless another mod stands for them.
- **A dropped mod** is called no more for the rest of the match, unless the player sets it anew in the mod menu (section 4.10): its covering ends, its images are freed, and one line on
  the error stream and over the battle view names it with the reason. A mod is dropped by a trap, by a failed load, or by its 20th error in the
  match. The match, the other mods and the other players are not touched: nothing a mod does ends a match.
- **Time.** On the machine the mods are measured on, a megamap over 1000 units and 1000 other rows keeps all its callbacks
  of one frame within 4 ms. It is a goal for the runtime and the mods, not a limit that is enforced.

### 4.9 What a script can see

Of the match, a script reads what the player's view holds and what its own mod's match part put in its store (section 4.5), and no
more. `View` is made from that view, which leaves out what the player doesn't see. The store holds what the mod chose, which may be something
that the player doesn't see. `View.features` leaves out unexplored cells, and `View.contacts` gives no type. The ground, its metal and
the definitions are the map's and the game's data, which every player has. Of what the view holds of another player's unit, a script gets only what the
interface shows (section 4.5), but for its type, which the view gives as it is: a decoy commander's is its own. Of the chat it is told only the lines
for everyone (section 4.17.5). As `specs/mods.md`, section 4.16, says, this is
no sandbox against a player who changes btm itself.

### 4.10 Settings and the mod menu

A running mod's settings are those of its manifest (`specs/mods.md`, section 4.7). A client setting's value is the player's:
the one set in the mod menu, else the one from `--client-setting`, else the default.

**The mod menu** is a panel in the middle of the battle rect, in which the player changes its script mods during a match. The
host has it, not the presentation, in every match that can have running mods (section 4.1), one between people included. It
doesn't pause the match.

- **Opening.** F10 without Ctrl or Alt opens and closes it, and Escape closes it, as does a click on the cross in its corner. The repeats of
  an Escape that closed it are taken too, until the key goes up. The menu is closed when a match starts. The host takes F10, and Escape while the menu is open, before any mod is offered them.
- **Rows.** For each script mod, in the running order: a row with its name and whether it is on, then a row for each of its
  settings of scope `client`, in declaration order, with its value. A mod whose scripts should run but which was dropped
  shows that instead. Its settings of scope `synced` are the match's, and aren't shown.
- **Changing.** A left click on a mod's row switches its unsynced scripts and its shaders on or off: for a mod of the set, the switch of
  `specs/mods.md`, section 4.17. A click on a bool's row changes it. An int and a choice have a button on each side of the value:
  the number goes down or up by 1, by 10 with Shift, by 100 with Ctrl, and stops at `min` and `max`; a choice goes to the one before or
  after it, round from the last to the first.
- **A mod that traps** 8 times in a match isn't started again in it.
- **What a change does.** The mod's scripts end, and those that are used now start anew in the same frame, in a new state, with their
  images, covering, nano colours, player colours and count of errors gone. Nothing of a script's state is kept. The other mods run on. Several changes of a mod in one
  frame start it once.
- **Data parts** are read as the match was loaded. So a setting that is the `when` of a `data` part is shown and can't be
  changed, and a mod's switch leaves its unsynced `data` parts as they are.
- **Later matches** of the same program start with what was last set. btm writes it nowhere: the next start of the program
  has the launch arguments' values.
- **Input.** A press of any button on the panel, and the wheel over it, are the menu's; the wheel scrolls the rows when they don't
  all fit. Every other event goes on to the mods and the game as without the menu. While a dialog, a menu of the game or the
  chat line is open, the mod menu isn't drawn and takes nothing.
- **The match** is the same: no command is sent, and the menu changes no record, match text, digest or hash. A client mod that is
  switched off stays declared (`specs/mods.md`, section 4.16), and one that the player didn't load can't be added.

### 4.11 The version

`requires` in a mod's manifest may have the key `client_lua`, the major version of this API, which is 1 (`specs/mods.md`,
section 2). A mod without it is run as one that needs version 1.

What is added without changing what was there raises a minor version, which this spec alone names: it is 1.10. No manifest gives it, and a mod of
version 1.0 runs as before. A script that uses an addition tests for it, or it ends with an error on an older btm: one that finds a function of a
version, as with `if Client.save then` for 1.1, `if View.wind then` for 1.2, `if View.result then` for 1.3, `if Store then` for 1.4, `if Draw.playerColor then` for 1.5, `if WeaponDefs[0].explosionPicture then` for 1.6, `if Look then` for 1.7, `if Shader.limit then` for 1.8, `if UI.keepPanel then` for 1.9 and `if Client.message then` for 1.10, has all of that version. Version 1.10 added `Client.message` and the callback "chat" (section 4.17.5). Version 1.9 added `UI.keepPanel` (section 4.17.4). Version 1.8 added `Shader.limit` (section 4.16). Version 1.7 added `Look` (section 4.19). Version 1.6 added
the column `damaged` of `View.units` and `picture` of `View.explosions`, and the fields `explosionPicture` and `waterPicture` of `WeaponDefs` and `explodeAs` and `selfDestructAs` of `UnitDefs`. Version 1.5 added `Draw.playerColor`
(section 4.18). Version 1.4 added `Store.size`,
`Store.read` and `Store.load`. Version 1.3 added `Client.soundRule`,
`Client.textRule`, `View.result` and `UI.keepMapFeatures`, and let a sound started once the match is won or lost play on after it. Version 1.2 added `View.wind`,
`Map.windRange`, `Map.tidal` and the field `needsGeothermal` of `UnitDefs`. Version 1.1 added `Client.save`, `Client.saved`, `Client.sound`, `Client.soundStop`, `Draw.rgb`, `Map.lava`, `View.explosions`, the
columns `pitch`, `bank`, `moving`, `flying`, `speed` and `built` of `View.units` and all but `weapon`, `x`, `y` and `z` of `View.projectiles`, and
the fields `canHover`, `floater`, `amphibious`, `waterline`, `minWaterDepth`, `movementClass`, `modelHeight`, `modelWidth` and `modelLength` of
`UnitDefs`, `kind`, `damage`, `velocity`, `shake`, `ballistic` and `startSmoke` of `WeaponDefs`, and `category`, `height`, `model` and `flammable` of
`FeatureDefs`. It also made the `health` of a dying unit 0, which 1.0 gave as 65536 less what it was below 0.

### 4.12 The reference mods

Ten client mods live in btm's own repository, in its `mods` folder, beside those of `specs/mods.md`, section 4.18. An example of
section 4.3's reads is in `mods/examples/weather/`: the match's time, the wind and the tides in a corner of the screen, the corner its one
setting. The ten are
not part of the base game and run only when a player loads them, or a set lists them. They are written from the
descriptions of what the TADR features do. What they do is observable, so it is stated here, with the default settings.

**Megamap** (`mods/megamap/`): the whole map in place of the battle view.

- **Opening.** Tab opens and closes it, and the mod consumes Tab. In a match between people Tab opens the game's own
  share menu without the mod; with it, Shift+Tab, which the mod leaves alone, does. The wheel turned towards the
  player opens it and turned away closes it, with the camera then at the pointer's place. Escape closes it in the default order
  mode; in another it is left to the game and to other mods.
- **The picture** is the map with fog, as large as fits the battle rect with its proportions kept, centred. On it: indestructible
  features, as dots of their size but no larger than a building without an icon; units and contacts; projectiles as 2 × 2 dots; and the camera's rectangle.
- **Icons.** A unit in sight has its type's icon, and a contact the icon for contacts, each in its owner's colour. A mod that
  ships `iconcfg.ini` in its data gives the icons: its [Icon] section, a list `category = file.pcx` whose first match wins;
  or, with none or with UseDefaultIcon=true, the files with the fixed names (COMMANDER, AIRCRAFTCOMBAT, AIRCONS, CONS,
  MOBILECOMBAT, FACTORY, BUILDING, NONE, UNKNOWN and NUKEICON). The file is `Icon/iconcfg.ini`, else `iconcfg.ini`, with the PCX files in its folder. A
  contact has the icon NONE, in a list the one of the category `nothing`; a type that no other icon fits has UNKNOWN, in a list
  `unknow`. A commander has `<side>.pcx` first, when there is one. An icon whose file is missing is a dot.
  The [Option] section gives the colours that are replaced: FillColor (0) by the owner's, TransparentColor (9) by nothing, SelectedColor (89) and HoverColor (84). The mod ships no icons, so
  without them units are dots: 3 pixels, 5 for a building, with a white outline when selected; in a battle rect at least 832 pixels
  high, 5 and 9. A contact's dot has the size of a unit's.
- **Rings.** Radar, sonar and jammer rings of the selected units; with Shift, the weapon ranges of the own or allied unit
  under the pointer, and the order lines of the selected units.
- **Orders.** A click with an order mode or a build type set does what it does in the battle view, at the place under the
  pointer. In the default mode a left click on an own unit selects it, a drag selects the own units in the box, and any
  other click gives the default order, by the button the interface uses for it. A double click on an own unit selects all of its
  type on the map; on ground it closes the megamap with the camera there.
  The default order never takes a feature: on ground it is a move, over a tree or a wreck too, for the selected units that can
  move, and nothing for the others. An order mode, such as reclaim, takes the feature at the exact place under the pointer.

| Setting | Type | Default |
| --- | --- | --- |
| `key` | choice: tab, backquote, m | tab |
| `wheel` | bool | true |
| `fog` | bool | true |
| `rings` | bool | true |

**Hook** (`mods/hook/`): lines, rows and rings of buildings.

- With a build type set and X held, a left press in the battle rect starts a figure and the release places it, wherever the
  pointer is then. The mod consumes that press, X while a build type is set, and Page Up and Page Down while a build
  type is set and X is held or a figure is in progress. A press of X it consumed stays consumed, its repeats included, until X goes
  up. X can be let go during the figure. Without a build type set, all of them do what they do in the game.
- A right press or Escape during a figure ends it with nothing placed and the build type still set; the mod consumes it. A
  figure also ends when the build type changes or goes, nothing is selected any more, or a dialog, a menu or the chat line opens.
- **A line** runs from the press to the pointer, and not past it, along the longer axis, each building beside the last with the
  spacing between them. With Ctrl, **rows** fill the rectangle between the two, along the longer axis and every other row back. It
  starts at the site the preview shows at the press, so at the one the snap mod gives; the other sites don't snap.
- **A ring** goes round the building whose footprint is under the press, when there is one: sites side by side along the four sides
  of a rectangle around it at the spacing's distance, and at its corners. Where the building type's size doesn't divide a
  side's length, the cells left over are gaps between that side's sites. No two sites of a figure overlap.
- Page Up and Page Down make the spacing larger and smaller, from 0 to 16 cells; it starts at 0 and is kept for the match.
- The figure's sites are previewed as outlines, in the placement box's colour for a valid site or for one that isn't, and the
  placement box is on the last of them. A text beside the pointer tells the spacing while X is held,
  and in a figure the number of valid sites too.
- The release gives a build order for each valid site, in order from the press (a ring's go round from the site nearest to it), at most 200, among the figure's first
  2048 sites on the map: the first in place of the builders' orders, or after them with Shift, and the
  rest after it. The build type stays set while Shift is held, and when no site is valid.

| Setting | Type | Default |
| --- | --- | --- |
| `key` | choice: x, c, v | x |
| `spacing` | int, 0 to 16 | 0 |

**Snap** (`mods/snap/`): build sites that go to the metal or onto a vent, and reclaim orders that go to the wreck.

- For a type with `extractsMetal` above 0, the site moves to the one with the most metal under the footprint among the
  valid sites within the radius of the pointer's site: at most that many cells away along each axis. Of equals it takes the
  one whose middle is nearest the middle of that metal, each cell counted by its metal: the distances are compared by their
  squares, with each axis's part rounded down to 1/32 of a cell. Of equals in that too it takes the
  nearest in a straight line, then the most northern, then the most western. With no metal in any, it doesn't move.
- An extractor doesn't go to the edge of a deposit that the radius ends in. A cell is *rich* when it has more metal than the
  poorest cell of the map under any site up to one cell past the radius, valid or not. A site is passed over, and the next best looked at,
  when a valid site beside it, one cell away along either axis or both, has more metal and more rich cells under it, also when that one is
  outside the radius. The pointer's own site is never passed over, and once a site was, one with no rich cell isn't
  taken: the site then doesn't move.
- For any other type with `needsGeothermal`, the site moves to the valid site within the radius whose middle is nearest the
  middle of a geothermal feature that the player has explored; a footprint that can't share the feature's middle takes the site
  half a cell to the west or north of it. Only features whose middle's site is within the radius and the footprint's size of
  the pointer's site, along each axis, are looked at. Of equals it takes the site nearest the pointer's, then the most northern,
  then the most western. With no such feature, or no valid site, it doesn't move. A valid site that is off a vent's middle moves too.
- In the reclaim mode with no unit or feature under the pointer, the point moves to the middle of the nearest
  reclaimable feature within the wreck radius: at most 16 pixels for each cell of it between the point and the feature's footprint, along each
  axis. Both are taken where they are seen, at z − floor(y / 2), so a wreck under water is found under the pointer although the
  pointer's place is on the surface. Of equals it takes the most northern, then the most western.
- With Alt held, and while the battle view is covered, nothing moves.

| Setting | Type | Default |
| --- | --- | --- |
| `metal_radius` | int, 0 to 10 | 3 |
| `wreck_radius` | int, 0 to 10 | 1 |
| `geo_radius` | int, 0 to 10 | 3 |

**Hotkeys** (`mods/hotkeys/`): selection keys. Each consumes its key, so the game's own act of that key doesn't happen.

| Key | What it does | What the game does without the mod |
| --- | --- | --- |
| Ctrl+S | selects the own mobile armed units on the screen, no aircraft | selects every own unit on the screen |
| Ctrl+B | selects the next idle mobile builder, by unit number after the last one, and centres the camera on it | selects the units of category CTRL_B |
| Ctrl+F | the same for idle factories | selects the units of category CTRL_F |
| double left click on an own unit | selects the own units of its type on the screen; with Shift, adds them. Two presses within 400 ms and 4 pixels | two clicks |
| W, B or Y held while a selection box is let go | only armed units, only builders or only factories of the box are selected. The keys are consumed only while a box is dragged, and not with Ctrl or Alt | the box selects all; the keys do what they do |
| Ctrl on a build button | the click adds or takes 100, whatever the step without Ctrl | the click counts as without Ctrl |

A unit is **armed** when its categories have CTRL_W, a **builder** when they have CTRL_B, and a **factory** when they have
CTRL_F. When no type of the game has the word, it is a type with a weapon, a mobile builder, or a builder that isn't
mobile. **On the screen** is a unit whose position is in the battle rect. **Idle** is a finished unit with no order but
a standing one: `Standby`, `Standby_Mine`, `VTOL_Standby`, `VTOL_LandIfCan`, or a factory's `QMove` and `QPatrol`
(`specs/orders.md`). A key held down acts once. A short click with W, B or Y held is the game's own click. Each key has a
bool setting, on by default: `select_armed`, `idle_builder`, `idle_factory`, `double_click`, `drag_filter` and `hundred`.

**Scale** (`mods/scale/`): larger panels on a dense screen, and a view that zooms.

- At the start of a match, and after a change of its settings, the UI scale is `panel_size` and the zoom `view_size`, so the mod menu changes both
  during the match.
- With `wheel_zoom` on, the wheel over the battle rect multiplies the zoom by 1.15 for each step away from the player and divides it by that for each step
  towards the player, and the place under the pointer stays. The middle button over it gives the zoom of the setting again. Neither while the view is covered.
- Ctrl with plus or minus, those of the number pad too, sets the UI scale to the next or the last multiple of 0.25, from 1. The game doesn't get
  the key.

| Setting | Type | Default |
| --- | --- | --- |
| `panel_size` | choice: 100%, 125%, 150%, 175%, 200%, 250%, 300%, 400% | 150% |
| `view_size` | choice: 50%, 60%, 75%, 100%, 125%, 150%, 175%, 200%, 250%, 300%, 400% | 100% |
| `wheel_zoom` | bool | false |
| `keys` | bool | true |

**Player colours** (`mods/player-colors/`): players in colours the game doesn't have. At the start of a match, and after a change of its
settings, it gives each player whose setting isn't `game` the colour of that name, or for `custom` the one of the three numbers. `player1` is the
player of index 0.

| Setting | Type | Default |
| --- | --- | --- |
| `player1` to `player10` | choice: game, volt (212, 255, 30), orange (255, 128, 0), pink (255, 105, 180), teal (0, 200, 180), lime (170, 255, 0), magenta (220, 0, 200), cyan (0, 220, 255), brown (139, 69, 19), olive (128, 128, 0), lavender (200, 170, 255), peach (255, 190, 150), crimson (150, 0, 40), pine (0, 90, 70), custom | game |
| `custom_red`, `custom_green`, `custom_blue` | int, 0 to 255 | 255 |

**Breeze** (`mods/breeze/`): trees that sway in the wind, by looks (section 4.19). In each frame it bends the features that have energy and no metal and aren't vents, for the view and a margin around it: the way the
wind blows, further the higher they are and the stronger it is, in gusts that go over the map. In a calm it gives no look.

| Setting | Type | Default |
| --- | --- | --- |
| `strength` | int, 0 to 300 | 100 |

**Dusk** (`mods/dusk/`): one shader (section 4.16) that gives the world a low evening light. Dark colours turn blue and bright ones orange, the brightest stay, mist drifts over the
ground near the sea's height, and glints move on the water. What is black stays black.

| Setting | Type | Default |
| --- | --- | --- |
| `strength` | int, 0 to 100 | 100 |
| `mist` | int, 0 to 100 | 60 |

**Low Sun** (`mods/low-sun/`): one shader (section 4.16, version 1.1) that lights the world from a low sun. Each place is as bright as it faces the sun, by `btm_normal`, and flat ground in the open keeps about its brightness; what turns away is dark and a little
blue. Hills throw soft shadows, which it finds along `btm_map_height`, those of hills outside the view too. Shots, explosions, the light that they throw and flames are left as they are, the water and the pictures of features are lit as flat ground, and in the gray the light is gray and half as strong.

| Setting | Type | Default |
| --- | --- | --- |
| `strength` | int, 0 to 100 | 80 |
| `direction` | int, 0 to 359: where the sun stands, 0 up the screen and 90 to the right | 300 |
| `height` | int, 10 to 80 degrees | 32 |
| `shadows` | int, 0 to 100 | 80 |
| `outlines` | bool: a dark line around each unit | false |

**Sparks** (`mods/sparks/`): two shaders that draw shapes (section 4.16, version 1.2), and a script that tells them where. `prints.wgsl`, at "ground", draws what units leave on land where the player sees them move: a vehicle two bands of treads, as far apart as its model is wide, and a walker one foot
after the other. They are pressed into the ground, dark with a bright edge away from the light, and gone after 40 seconds; the last 8192 are kept, a foot or a piece of one track being one each. A walker is a unit with the category word `KBOT`, or one without `TANK` that is at most 2 cells wide, as the commanders are; what hovers leaves nothing. `sparks.wgsl`,
at "world" and with the blend "add", throws 24 sparks from each explosion that isn't a splash, which fall and burn out within 1.5 seconds. The script packs each print once and sends all of them in each frame with `Shader.send`; of an explosion it sends only the place and the time, and the shader finds each spark's way by itself.

| Setting | Type | Default |
| --- | --- | --- |
| `prints` | bool | true |
| `sparks` | bool | true |

**Keep Panel** (`mods/keep-panel/`): `UI.keepPanel(true)` (section 4.17.4), and nothing else. It has no setting.

**Glow** (`mods/glow/`): five effects (section 4.16, version 1.3) that put light around fire, by four pictures of the mod's own. The first finds what gives light: shots, explosions, flames and nano particles, also half transparent ones, and the places of units that are brighter than `threshold`. Two spread it in smaller and smaller pictures, one puts the three widths together, and the last adds the light to the world: none where the fog is black, and half where it is gray.

| Setting | Type | Default |
| --- | --- | --- |
| `strength` | int, 0 to 100 | 50 |
| `threshold` | int, 0 to 99: how bright a place of a unit must be to give light | 75 |

### 4.13 Known gaps

- **True colours in drawings.** The draw functions and images take palette indices, so what a script draws in a replaced player colour is in
  the nearest one of the palette.
- **Player colours outside a match.** The lobby and the menus show the game's ten; only the screens that end a match keep others (section 4.18).
- **Moving a queued order** by dragging it, which TADR has, needs a command that the match doesn't have.
- Keys can't be set freely: a setting is a bool, an integer or a choice.
- A script keeps only one text from one match to the next (`Client.save`).
- A sound of a script can't be changed while it plays, but for its end, and it plays once.
- The option that turns the game's sounds off doesn't reach `Client.sound`, only the volume of the effects does: a mod with sounds has a setting of its own.
- A mod's unsynced data parts can't be switched on or off during a match, and what the mod menu sets isn't kept when the
  program ends.
- Damage flashes of radar contacts on the megamap: the minimap blinks them as it does units in sight, and `View.contacts` has no column for it.
- The menus have no client Lua.
- **Pictures between the frames** (section 4.20) are the battle's alone, and the order lines, the box of the build site, what scripts draw, and the pictures that explosions and smoke are made of change 30 times a second in them too. A part of the view that a menu makes darker stands still between the frames.
- **Looks of other things.** Projectiles, explosions, flying pieces and particles have none (section 4.19), and a unit has one for all its pieces.

### 4.14 The scales

A script can set two scales, apart from each other: the **UI scale**, of the panels, the menus and the text, and the **zoom**, of the
battle view. Both are 1 when a match starts, belong to the player's own display, and change no record, command or hash. The last
action of a kind wins, whichever mod queued it. When the mod that gave a scale last is switched off, dropped or started anew (section 4.10),
that scale is 1 again, until another action gives it.

With *W* × *H* the match's own size (`specs/presentation-interface.md`, section 4.11), *s* the UI scale and *z* the zoom:

- **The screen** is *W* / *s* by *H* / *s* pixels, rounded. The host shows it in the place of a screen of *W* × *H*, so everything on it is *s* times
  as large. The panels are laid out as in a match of that size.
- **The view** is the battle rect in pixels of the match's own size, divided by *z*: one world pixel takes *z* of those pixels each
  way, whatever *s* is. So a change of the UI scale alone leaves the units as large as they are.
- **The limits.** *s* is brought between 0.25 and the largest that leaves the screen 640 by 480, *z* between 0.25 and 4. The screen is
  at most 3840 by 2160, and the view at most what a match of 3840 by 2160 shows, 3712 by 2096. `UI.state()` gives the scales in effect.

**When they take effect.** At once, with the frame's other actions, before `Covers`. While a dialog, a menu of the game or the chat line is open
both wait until it is closed. At a change of the zoom the world pixel at its place stays there, and at a change of the UI scale alone the one
at the middle of the view, each inside the camera's limits. At a change of the screen's size the pointer, and the events that are not
handled yet, keep their place in proportion, and the panels are all drawn anew.

**View coordinates.** While a scale is not 1, the battle is drawn on a surface of its own, on which the battle rect begins at (128, 32) as on the
screen and has the view's size. The positions a script gets and gives are those of that surface: in the state record and `UI.state()`, in
input events, in `UI.toScreen`, `UI.cover` and "selection", and in the draw functions on the ground, world and battle layers. A place of the
screen outside its battle rect has its own coordinates there, but one below the rect is as far below the view's. So a mod
that knows nothing of the scales works at any of them. The screen's own coordinates are those of "drawscreen", of `screenW`, `screenH` and
`minimap`, and of `screenX` and `screenY`. With both scales 1 the two are the same.

A place (x, y) of the screen's battle rect, *w* × *h* pixels, is over the view's pixel floor((2(x − 128) + 1) × *vw* / 2*w*) + 128, and
likewise for y, with *vw* the view's width.

**What is shown.** The screen's battle rect has, in each pixel, the view's pixel that it is over. A host with a window shows a screen that isn't of the match's size filled to the window, which it doesn't make larger for it, and shows the view
there at the window's own resolution instead (`specs/host-window.md`, section 4.4). Where that makes the screen larger, nothing on it is
blended: a window pixel has the colour of the one screen pixel under its middle, so the text has hard edges at every UI scale. The score panel, the messages, the
banners, the game's menus and the mod menu are drawn on the screen, at the UI scale.

**After the match** the screen keeps its size until something sets another, and the next match starts with both scales 1.

### 4.15 The scene

In a match with a script mod the core says with each battle frame **what the frame's draw operations show**: the *scene*. It is for a host's own
renderer, which may use it for effects and for looks (section 4.19) or leave it out. The operations are the same, in the same order, with it and without it, and it is in
no command, record or hash. No script and no module can read it; a mod's shaders are given a part of it (section 4.16). The menus, and a match without a script mod, have none.

The mods build of the presentation tells it through the import group `scene`, major 1. Each call is about the operations from there on:

| Import | Kinds | Meaning |
| --- | --- | --- |
| `scene.View` | `[int, int, int, int, int, int] -> void` | *x0*, *y0*, *x1*, *y1*, *scroll x*, *scroll y*: a scene starts, whose world is drawn on the current target, in this rect (the last two exclusive), from this scroll position |
| `scene.Layer` | `[int] -> void` | a layer starts, and the thing before it ends |
| `scene.Margin` | `[int] -> void` | right after `View`: how much of the rect on each side is room round what the screen shows (section 4.20). Without the call, none |
| `scene.Thing` | `[int, int, int, int, int, int] -> void` | *kind*, *key*, *flags*, *x*, *y*, *z* (16.16): a thing starts, and the one before it ends |

A number that is no layer or kind, and a *key* that names nothing in the view, starts nothing. A call before the frame's `View` does nothing. The
frame's end ends both. A layer or thing with no operations is left out.

**Layers.** Every operation from the first `Layer` to the end of the frame is in one layer, and a layer can come more than once.

| Layer | What is drawn |
| --- | --- |
| 0 | the terrain |
| 1 | what scripts draw on "drawground", and the map's debug marks |
| 2 | the world: particles, features, units, projectiles and explosions, with their selection boxes |
| 3 | the interface's marks in the world: the order lines and the hit point bars |
| 4 | what scripts draw on "drawworld" |
| 5 | the fog, and the black beyond the map's edges |
| 6 | the interface: the panels, the drag box, what scripts draw on "draw" and "drawscreen", and all that lies over the view. In a frame whose view is covered (section 4.6), all of it |

**Things** are in layer 2, but for those of the kinds 11 to 13. *flags* has 1 when only the thing's shadow follows and 2 when the player sees the place now. A model's operation draws its
shadow too, so a model has no thing for it.

| Kind | Thing | Key |
| --- | --- | --- |
| 0 | a unit; a unit that it carries is a thing of its own | its number |
| 1 | a selection box | the unit's number |
| 2 | a feature | its row in the view |
| 3 | a projectile | its row |
| 4 | an explosion's picture, or the flame on a flying face | its row in the debris |
| 5 | a flying face | its row in the debris |
| 6 | a flying piece of a unit | its row |
| 7, 8, 9, 10 | a smoke, flame, nano or wake particle | a number of the presentation's, another for each particle |
| 11 | the hit point bar of a unit, in layer 3 | the unit's number |
| 12 | the box of the build site, in layer 6 | 0 |
| 13 | the drag box, in layer 6 | 0 |

**What the core adds.** A thing gets an **id**, the same in every frame in a row that has it in the view, and never given to another thing in the match. A unit gets a new one when its number
was not in the last frame's view, when its type is another one, or when it is under construction after it was finished: then the number has gone to another unit. Projectiles, debris and pieces have no number in the view and their rows move as others
end or start, but keep their order, so the core follows them by what does not change in the row, by that order and by where they were going. When one ends or starts, one like it nearby can be taken for it. A feature's id is of its type and cell.
A thing gets its **type** also (a unit's, or that of the unit a piece is of, a feature's or a weapon's), a unit its number, and a projectile the place it started from, unless its weapon has `cruise`: the match keeps where that one flies to in that
field (`specs/weapons.md`), and the scene must not tell it.

**What it must not show.** The game draws explosions, flying pieces, wreckage and some smoke where the player sees nothing, and the fog drawn after them covers them. A host that draws more for a
thing puts it under layer 5, or draws it only for things with flag 2, so that an effect shows no player what the game hides.
Flag 2 is about the thing's own place only. The start of a projectile can be under the fog when the projectile is not, and so can parts of a unit, so what a host draws towards
that start, or over a whole unit, goes under layer 5 in any case.

### 4.16 Shaders

A mod's "shader" parts (`specs/mods.md`, section 2) are **effects** or **shapes**. An effect reads the picture of the world and gives another in its place. Shapes are drawn on that picture, as many as the mod's script says, each where the
shader puts it. Both are for a host with a renderer on the graphics adapter (`specs/host-window.md`, section 4.4). A host without one, or whose player hasn't allowed mod shaders, draws the
normal picture and loads the mod all the same. A shader changes only what this player sees: no command, record or hash.

**Allowing them.** Mod shaders are off until the player turns them on, with the renderer itself. A shader that never ends can't be stopped: the
system may then reset the graphics adapter, and btm ends (`specs/host-window.md`, section 4.9). When a mod with shaders is loaded and they are off, the host says so once.

**The version.** `requires` in the mod's manifest must have the key `shaders`, the major version of what this section gives a shader. It is 1. A mod with a shader and without the key, or with
another version, is refused before the match as `specs/mods.md`, section 4.14, says. A later major is for a change that would break a shader; names added to this list
are none, so a mod's own names must not start with `btm_`, `BTM_` or `Btm`. What is added raises a minor version, which this spec alone names: it is 1.3, and no manifest gives it. A script asks for it with
`Shader.version` below. A shader that uses a name which the btm it runs on doesn't have is not valid there, and is off as below. Version 1.1 added `btm_normal`, `btm_kind` and `btm_over` with their constants, `btm_unit`, `btm_sight`,
`btm_ground`, `btm_map_height`, `btm_map_colour`, `btm_map_size` and `Shader.version`. Version 1.2 added shapes, with `btm_shapes` and `BTM_MOD`, the keys `at`, `corners`, `blend` and `solid` of a part, `Shader.rows`, `Shader.time` and the third argument of
`Shader.send`, and made the shaders of a mod 64 where they were 8. Version 1.3 added pictures of a mod's own, with `btm_picture`, `btm_picture_level`, `btm_picture_pixel` and `btm_picture_size`, the key `pictures` of a mod, the keys `into` and `reads` of a part, its `blend`s "add-max" and "set", and `Shader.made`. A manifest that has one of these keys or blends, or more than 8 shaders, is refused by a btm of an earlier version.

**The file** is WGSL text in UTF-8, of at most 65536 bytes. That of an effect defines

    fn effect(at: vec2<f32>) -> vec3<f32>

which gives the new colour of the place `at`. That of shapes defines `corner` and `paint`, as **Shapes** below says. Either may have other functions, constants and types. It is used with these names, which btm adds after the file's own text:

| Name | What it is |
| --- | --- |
| `btm_world(at: vec2<f32>) -> vec3<f32>` | the picture's colour at a place, blended between the four pixels around it; past the edge, the edge's |
| `btm_height(at: vec2<f32>) -> f32` | how high what shows at a place is, in world pixels as the map's heights are; past the edge, the edge's |
| `btm_normal(at: vec2<f32>) -> vec3<f32>` | which way what shows at a place faces: a direction of length 1 in the map's axes, *x* to the right, *y* up and *z* down the map; past the edge, the edge's |
| `btm_kind(at: vec2<f32>) -> i32` | what shows at a place, one of the constants below; past the edge, the edge's |
| `btm_unit(at: vec2<f32>) -> i32` | the number of the unit that shows at a place, its `id` in `View.units` (section 4.5), and 0 where none does; past the edge, the edge's |
| `btm_over(at: vec2<f32>) -> i32` | what lies over what shows at a place and has no height, one of the second list of constants below, and 0 where nothing does; past the edge, the edge's |
| `btm_sight(at: vec2<f32>) -> i32` | 0 where the fog is black, 1 where it is gray, 2 where there is none; past the edge, the edge's |
| `btm_ground(at: vec2<f32>) -> f32` | how high the ground is that shows at a place when nothing stands on it, under the black too; past the edge, the edge's |
| `btm_map_height(point: vec2<f32>) -> f32` | how high the map's ground is at its point (*x*, *z*), in the view or not |
| `btm_map_colour(point: vec2<f32>) -> vec3<f32>` | the colour of the map's own picture at its pixel (*x*, *y*), in the view or not |
| `btm_map_size() -> vec2<f32>` | the size of the map in its pixels, of its picture as of its ground: 16 for each cell |
| `btm_view.camera: vec2<f32>` | the scroll position: the map's point (*x*, *y*, *z*) is at the place (*x*, *z* − *y* / 2) − `camera` |
| `btm_view.size: vec2<f32>` | the size of the battle rect, in world pixels: a zoomed view (section 4.14) has its own |
| `btm_view.time: f32` | the seconds the match has run: its tick / 30. It stands still in a pause |
| `btm_view.sea: f32` | the height of the map's sea |
| `btm_view.scale: f32` | the pixels drawn for each world pixel, each way: 1 or more, whole |
| `btm_setting(n: i32) -> i32` | the value of the mod's setting *n*, as `Client.setting` gives it, from 1; a bool is 0 or 1 and a choice the number of its text from 0; 0 for none |
| `btm_count() -> i32` | how many values the mod's script gave this shader for this frame: 0 to 256, and to 65536 for shapes |
| `btm_data(i: i32) -> vec4<f32>` | the value *i* of them, from 0; zeros when there is none |
| `btm_shapes() -> i32` | only for shapes: how many of them the frame has, 1 to 65536 |
| `btm_picture(k: i32, at: vec2<f32>) -> vec4<f32>` | what the picture *k* of the part's `reads`, from 0, holds at a place, blended between the four pixels around it. See **Pictures of the mod's own** below. Zeros when there is none of that number |
| `btm_picture_level(k: i32, at: vec2<f32>, level: f32) -> vec4<f32>` | the same of one of its smaller levels, where it has some |
| `btm_picture_pixel(k: i32, xy: vec2<i32>) -> vec4<f32>` | what one pixel of it holds, counted from (0, 0) at its top left |
| `btm_picture_size(k: i32) -> vec2<f32>` | how many pixels it is wide and high; 1 by 1 when there is none of that number |

| Constant | Value | What shows |
| --- | --- | --- |
| `BTM_BLACK` | 0 | nothing: the fog is black there, or it is past the map's edge |
| `BTM_GROUND` | 1 | the ground, or the bed of the sea |
| `BTM_UNIT` | 2 | a unit, or one that it carries |
| `BTM_FEATURE` | 3 | a feature, such as a tree, a rock or a wreck that lies there |
| `BTM_SHOT` | 4 | a projectile |
| `BTM_BLAST` | 5 | the picture of an explosion, or a flame |
| `BTM_WRECK` | 6 | a flying face or piece of a unit that broke up |
| `BTM_MOD` | 7 | a solid shape of a mod's shader |

| Constant | Value | What lies over it |
| --- | --- | --- |
| `BTM_SHADOW` | 1 | a shadow |
| `BTM_SMOKE` | 2 | smoke |
| `BTM_FLAME` | 3 | a half transparent flame: a particle of fire, a flame thrower's shot, or a half transparent picture of a shot or an explosion |
| `BTM_SPARK` | 4 | a nano particle |
| `BTM_FOAM` | 5 | a particle of a wake |
| `BTM_LIGHT` | 6 | the light that an explosion throws |
| `BTM_GHOST` | 7 | anything else that is half transparent, such as a cloaked unit, what is left of a burnt tree or what a look (section 4.19) lets something through without `solid`, and the outline of a unit under construction |

They are `i32`. A later minor version may add to both lists. A shader takes a kind it doesn't know for something that stands on the ground, and an unknown value of `btm_over` for something that lies over the place.

A place is in world pixels from the battle rect's top left corner, so an effect looks the same at every scale; the middle of the first pixel is at (0.5, 0.5) at scale 1. A colour is
red, green and blue from 0 to 1, as the palette has them, with no conversion. What `effect` gives is cut to that range: nothing is brighter than white. Every other name that starts with `btm_` is btm's own and may change.

**What faces where.** The ground's direction is that of its slope. At a cell's corner it goes by the heights of the cells on either side of it, 32 pixels apart, or 16 at the map's edge, and between the corners it changes evenly: the ground looks
round, and not made of flat pieces. A model's is that of each of its faces, as the model stands and its pieces have turned, so its edges are sharp. A flying face has its own, to within 3 degrees. A picture has none: a tree, an explosion, a flame, a line or
any other flat drawing faces the viewer, which is the direction (0, 2, 1) / √5, since the points (*x*, *y* + 2*t*, *z* + *t*) all show at one place. Where the kind is `BTM_BLACK` it is straight up, (0, 1, 0). All but a flying face's are to within half a degree, and
flat ground is straight up exactly. The bed of the sea has its own slope and not the water's: a shader that wants the water's surface tests whether the ground's `btm_height` is below `btm_view.sea`.

**What lies over it.** `btm_kind`, `btm_unit`, `btm_height` and `btm_normal` go through what lies over a thing, as through smoke before a unit, and `btm_over` says that it is there: `btm_world` has its colour in it. **What was drawn last at a pixel decides**, in the game's own order. Smoke that is
drawn over a flame gives `BTM_SMOKE`, and nothing says that a flame is under it, even where the smoke lets most of its light through; a flame drawn after the smoke gives `BTM_FLAME`. A thing that has a height sets it back to 0 where it is drawn, so a unit in front of a shadow has none over it, and
a shadow that falls on a unit does. Only the drawn pixels of a picture count, not the empty ones around them. An explosion or a flame whose picture is not half transparent is no such thing but of the kind `BTM_BLAST`. Selection boxes, the layers 1, 3 and 4, and the fog's gray and its dots leave it as it is, and
the black gives 0.

**The map.** Its heights and its picture are in the player's own files (section 4.9), so a shader is given all of both, explored or not. The two have different points. The ground's are (*x*, *z*): a cell's height is that of its corner at (16*cx*, 16*cz*),
and `btm_map_height` blends evenly between the four around a point. The picture's are where the ground is drawn: the ground's point (*x*, *z*) at the height *h* is the picture's pixel (*x*, *z* − *h* / 2), and the picture's pixel `at + btm_view.camera` is at the
place `at`. So `btm_map_colour(at + btm_view.camera)` is the terrain's own colour there, with no fog and nothing on it, and the point of the ground at a place is `at + btm_view.camera + vec2(0, btm_ground(at) / 2)`. `btm_map_colour` blends nothing: it is the
colour of the one pixel that the point is in. Past the map's edge both give the edge's, and `btm_ground` gives 0.

**Shapes.** A file that has no `fn effect`, and has `fn corner` or `fn paint`, is of shapes, and so is a file whose part has one of the keys `corners`, `blend` and `solid`. It defines both of

    fn corner(shape: i32, corner: i32) -> BtmCorner
    fn paint(p: BtmPoint) -> vec4<f32>

btm calls `corner` for each corner of each shape: *shape* counts from 0 to `btm_shapes()` − 1, and *corner* from 0 to the part's `corners` − 1. `corners` is 3 to 36, a multiple of 3, and 6 when left out: each three corners are a triangle, so 6 are a
rectangle or any other four-sided shape. It calls `paint` for each drawn pixel whose middle is in a triangle, whichever way round its corners go. These types are btm's:

    struct BtmCorner { at: vec2<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32> }
    struct BtmPoint { at: vec2<f32>, shape: i32, a: vec4<f32>, b: vec4<f32>, c: vec4<f32> }
    struct BtmSolid { colour: vec4<f32>, height: f32, normal: vec3<f32> }

`BtmCorner.at` is the corner's place, in the battle rect or not: what is outside isn't drawn. A triangle with a corner whose place is not a number, or is further than 1000000 from 0 either way, isn't drawn. So a shape that isn't wanted is put at such a place. `BtmPoint.at` is the
pixel's place and `shape` its shape, and `a`, `b` and `c` are what the three corners gave, blended evenly between them. They mean what the file wants. What `paint` gives is a colour and its alpha, both cut to 0 to 1, the colour not multiplied by its alpha. The part's `blend` says what becomes of the
picture's colour *p* with a colour *c* of the alpha *a*:

| `blend` | The new colour |
| --- | --- |
| `"over"`, or left out | *c* · *a* + *p* · (1 − *a*) |
| `"add"` | *p* + *c* · *a*, at most 1 |
| `"max"` | the larger of *p* and *c* · *a*, for red, green and blue each |

The shapes of a file are drawn in their order, and so are the triangles of a shape: a later one is drawn on what an earlier one gave. How many there are is said by the script (`Shader.rows` and `Shader.send` below). A shader that got none for a frame isn't run in it, and nothing is drawn.

**Solid shapes.** With `"solid": true` in the part, `paint` gives a `BtmSolid` in place of the colour. The shape is drawn as with `"over"`, which is the only blend it can have, and where its alpha is 0.5 or more the picture has a thing of the height
`height` there, which faces along `normal`. `btm_height`, `btm_normal` and `btm_kind` give these, and `BTM_MOD`, to the shaders that run later, as they give those of a unit; `btm_unit` and `btm_over` give 0. A shape that isn't solid changes none of these, so `btm_over` doesn't tell of it. `height` is cut to −32767 to 32767, and one that is no number is 0. `normal` need not be of the length 1; one of no length, or that is no number, is straight up.
What the game or another solid shape draws there later takes its place, however high it is, and the fog covers it as it does the ground. A solid shape doesn't hide itself behind what is higher: `paint` can compare its height with `btm_height` and give an alpha of 0.

**Pictures of the mod's own.** A mod can have pictures that only its own shaders draw into and read, so that a look can be made in several steps, or worked out once and used in many frames. The manifest's `pictures` names them. A part with `into` draws into that picture in place of the world's, and a
part with `reads`, a list of up to 8 of them, reads these: `btm_picture(0, at)` is of the first in the list. A picture has four numbers at each pixel: red, green, blue and alpha when it is a colour, and whatever the mod means by them when it isn't. Another mod's picture of the same name is another picture.

| `format` | What each of the four numbers is |
| --- | --- |
| `"colour"`, or left out | one of the 256 steps from 0 to 1, as in the world's picture. What is less or more is cut |
| `"wide"` | a 16-bit float, from −65504 to 65504: so a light can be brighter than white, and a slope less than 0. What is less or more is cut. It has 11 binary digits, so a place on a large map isn't exact in it |

| `size` | Its pixels | Its places |
| --- | --- | --- |
| `"view"` | as many as the battle rect is drawn in: `btm_view.size * btm_view.scale` | the world's |
| `"world"` | as many as the battle rect has places, `btm_view.size`: the same at every scale, so that what spreads from pixel to pixel reaches as far at each | the world's |
| `"view/2"` or `"world/2"`, and so with 4, 8, 16, 32 and 64 | those of the one before the stroke, each way divided by the number and rounded up | the world's |
| `[w, h]` | *w* by *h*, each from 1 to 4096, whatever the view's size is | its own: one for each pixel, from its top left corner, so that the middle of the first is (0.5, 0.5) |

A picture of the view or the world always covers the whole battle rect and nothing else: the place `at` is at its pixel `at / btm_view.size * btm_picture_size(k)`. In a zoomed view (section 4.14) the size, the scale and the places are those of its own surface. The places are those of the picture that is drawn into or read, for `effect`, for the
`at` of a `BtmCorner` and of a `BtmPoint`, and for `btm_picture`. So a shader that draws into a picture with a size of its own and reads the world, or the other way round, says itself which place is which; for a picture of the whole map, `at / vec2(w, h) * btm_map_size()` is the map's point. `btm_view` is the world's in every shader.

Past its edge a picture has what its edge has. With `"repeat": true` it goes on from its other side instead, as a tile of noise or of waves does, for `btm_picture_pixel` as for the smooth reads. What is drawn over its edge isn't drawn on the other side.

With `"levels": n`, from 1 to 13, a picture has smaller ones of itself: each is half as wide and high as the one before, rounded down and at least 1, and each of its pixels is the mean of what it covers there. They end with one of a single pixel, however large *n* is. `btm_picture_level(k, at, level)` reads the level, 0 being the picture itself, and between two whole ones it blends evenly between what both have at the place; a level past the last gives the last. btm makes them after a shader drew into the picture, before the next one reads it. So a mean over a wide place, as for a soft shadow or a glow, is one read.

- **An effect** with `into` gives the picture anew, all of it. It may have a fourth number: `fn effect(at: vec2<f32>) -> vec4<f32>` is as good there, and only there. With three the fourth is 1.
- **Shapes** with `into` are drawn on what the picture holds, by the part's `blend`. "over" is for colours. With the others the four numbers that `paint` gives are taken as they are, the alpha among them, and it multiplies nothing. So a shape can add, say, a height, foam and a direction at once. The last two are only for a part with `into`, as the world has no alpha:

| `blend` | The new four numbers, with those of the picture *p* and those of the shape *c*, whose alpha is *a* |
| --- | --- |
| `"over"`, or left out | *c* · *a* + *p* · (1 − *a*) for red, green and blue, and *a* + *p* · (1 − *a*) for the alpha. *a* is cut to 0 to 1 |
| `"add"` | *p* + *c* for each |
| `"max"` | the larger of *p* and *c* for each |
| `"add-max"` | *p* + *c* for red, green and blue, and the larger of the two alphas |
| `"set"` | *c* |

  What goes into a picture of the format "colour" is cut to 0 to 1 before it is blended, and what becomes of it after. A sum that is out of the range of "wide" is infinite. A number that is none is drawn as 0. Solid shapes can't be drawn into a picture.
- **What it holds.** At the start of a frame all four numbers are 0 everywhere, and a shader reads what those before it in the frame drew. Nothing is wrong with a picture that none has drawn into: it is 0. A shader may read the picture that it draws into. It then reads what the picture held before that shader, so an effect can move or blur
  what is there, and shapes don't see each other.
- **`"keep": true`.** The picture isn't cleared at the start of a frame: it holds what the last frame left in it. All of it is 0 again in the first frame of a match; when it is of the view or the world and gets another size, as when the window, the zoom or, for "view", the scale changes; when no shader that is switched on draws into it or reads it, as when the mod is switched
  off or found slow; after an error of one of the mod's shaders while they ran; and when the mod's files are read anew (`specs/mods.md`, section 4.20). A frame in which no shader runs, as in a menu or a covered view, changes nothing in it, and nor does one in which none of its shaders has shapes to draw. A shader that writes a 1 somewhere finds a 0 there when it is to start again, and a script asks `Shader.made` below. A step is
  a drawn frame and not a tick, a pause has steps as well, and the view may have moved since the last one: a shader can keep `btm_view.time` and `btm_view.camera` in a picture too. An effect runs in each frame, but shapes only in one for which the script gave some. So what is needed once, such as a map of how far the coast is, can be drawn once, as one shape over the whole picture.

A shader that is to blur can do it in small pictures: each pixel of "world/8" stands for 64 of the world, so a few reads reach far.

**Where they run.** The part's `at` says it. All are on the battle rect and nothing else, and a zoomed view (section 4.14) has them on its own surface, before the screen shows it.

| `at` | When, by the layers of section 4.15 |
| --- | --- |
| `"ground"` | after the last operation of the layers 0 and 1 that comes before the first of the layer 2. So it is on the terrain and on what scripts draw at "drawground", and under all that stands on the ground, shadows included |
| `"world"` | after the last operation of the layer 2 that comes before the first of the layer 5. So it is on the units, shots, explosions and smoke, and under the interface's marks, what scripts draw at "drawworld", and the fog |
| `"end"`, or left out | after the last operation that is not the interface's, and before the first of the interface |

A frame that has none of the operations of "ground" runs those before the first operation that is not the interface's, and one that has none of "world" runs these right after those of "ground". So the three always come in this order, each once in a frame, though a layer may come more than once. Without any
operation but the interface's, no shader runs.

So a shader at "end" changes the terrain, the world, the order lines and hit point bars, what scripts draw on the world, and the fog; and none ever changes the panels, the mod menu, or what lies over the view, which it can't read either.
A frame that the rasteriser draws has none: the menus, a covered view (section 4.6), and the end of a match, whose picture that stays is the last one without the effects.

**The order.** At each of the three, the mods' shaders run in the running order, and a mod's in the order of its parts, each on what the last one gave. So a shader of a later mod at "ground" runs before one of an earlier mod at "world". A part whose `when` is false, and the parts of a mod that is
switched off, are left out. A change in the mod menu counts from the next frame.

**Numbers from a script.** The mod's own unsynced scripts have `Shader.version()`, which gives the minor version of this section as an integer, 3. A btm with version 1.0 has no such function, so a script tests
`Shader.version and Shader.version() >= 1`. They have five more functions. `Shader.time` takes no name, `Shader.made` that of one of the mod's pictures, and the others take the `name` of one of its shader parts first; another name is an error.

- `Shader.send(name, bytes[, shapes])`: the values of that shader's `btm_data` in the frame that is drawn next. *bytes* is a string of 32-bit little-endian floats, four for each value,
  as `string.pack("<ffff", ...)` makes them; a length that isn't a multiple of 16, or over 4096 for an effect and 1048576 for shapes, is an error. *shapes* is how many shapes are drawn, an integer from 0 to 65536, and another number is an error; left out, there is one for each value. An effect draws none and doesn't
  look at it. The last call before the frame counts, for that frame only: with none, both counts are 0.
  A NaN becomes 0, and an infinity the largest float of its sign. The call counts one towards the things drawn of section 4.8, and the more of its values and its shapes besides. A script knows only what its player may see, so its numbers tell a shader no more.
- `Shader.rows(name, n, ...)`: the same as a `Shader.send` of *n* shapes, from columns. *n* is an integer from 0 to 65536, and 1 to 16 more arguments follow, each a list whose first *n* values are numbers, or one number for all rows. A shape's values lie together: with *k* columns it has *m* = ceil(*k* / 4) values, and the column *c*, from 0, of
  the shape *s* is in `btm_data(s * m + c / 4)`, as the component *c* % 4. The components that are left are 0. So with up to 4 columns the shape *s* has `btm_data(s)`. The limits, what becomes of numbers that aren't finite, and what it counts are those of `Shader.send`, and an effect can be given its values so too. A list with less than *n* numbers in it is an error.
- `Shader.state(name)`: what became of the shader, as a string. `"off"`: the player has it switched off, or its `when` is false. `"waiting"`: no frame was drawn since the match began. `"on"`: it runs.
  `"unavailable"`: the host runs no shaders, as with the software renderer or when the player hasn't allowed them. `"failed"` and `"slow"`: it was switched off as below. The host draws after the scripts have run, so a change
  can take a few frames to show here. A frame that no shader runs in, as above, changes nothing in it. It differs between players, and enters nothing but what a client script may do anyway.
- `Shader.made(name)`: how often btm has made the mod's picture of that name, all 0, since the mod was loaded: an integer, 0 before the first shader that draws into it or reads it ran. The name of no picture is an error. For a picture with `keep` it goes up each time that the picture is all 0 again, as **Pictures of the mod's own** says; one without is cleared in each frame, and that doesn't count. As with `Shader.state` the script sees it a few frames later. So a script that draws something once into a kept picture draws it when the number is another than when it drew last, and always in its first frame.
- `Shader.time()`, without a name: how long the graphics adapter took for all of the mod's shaders in one frame, at the three places together, in milliseconds as a float. It is what "A slow one" below goes by, so a script can give its shaders less to do before the mod is slow. It is of one frame and no mean, so it can jump from one to the next:
  the last frame that was timed and whose time has come back, which is mostly two to four frames old. While a time is on its way no other frame is timed. A frame that none of them ran in took 0. It is `nil` while there is none: before the first has come, where the adapter can't time them or the host runs no shaders, and while they are switched off. Like `Shader.state` it differs between players, and it tells nothing of other mods.
- `Shader.limit()`: how many milliseconds the mod's shaders may take in one frame before it counts as slow, as "A slow one" below says, as a float. It is of the adapter and stays the same during a match. It is `nil` before the first frame that was drawn, and where nothing is timed: where the adapter can't or the host runs no shaders. As with `Shader.state` the script sees it a few frames later.

**What a shader can't know.** At "end" the picture has the fog on it already. The heights are of the ground, and of the units, features, projectiles, explosions, flying pieces and faces, and flames with flag 2 of section 4.15. That flag is about a thing's own place, so a unit with only an edge in sight gives none.
Of a unit, a piece and a wreck that is a model they are those of its surface, and of a picture that of its place. Where the fog is black, and past the map's edge, the height is 0. Where the fog is gray it is the ground's, or of a thing with flag 2 that reaches there, which the gray shows as well.
A look (section 4.19) moves the heights of its thing with it, and so its direction, its kind and its number. The direction of a model that it leans or bends is that of its faces as they then stand; a picture faces the viewer however it lies.
What has no height leaves the one behind it: shadows, smoke, nano and wake particles, whatever is half transparent, by a look too if that isn't `solid`, things without flag 2, shapes that aren't solid, and all of the layers 1, 3 and 4.

At "ground" and "world" the heights, directions, kinds and units, and what lies over them, are of what is drawn up to there: at "ground" of the terrain alone, and of solid shapes before it. The fog comes later, so `btm_sight` gives 2 everywhere in the map, and the heights are not 0 where the fog will be black. That tells no more than a script knows: they are of the
ground, and of things whose own place the player sees. But the picture at "world" can show parts of things that the fog will cover, and a shader could draw them somewhere else. So a shader at "world" that uses `btm_world` is not valid, one that draws into a picture of the mod's own included. At "ground" there is nothing but the terrain and what scripts drew, and it may.

A picture of the mod's own could carry what a shader reads at "world" past the fog: to a shader at "end", or, when it is kept, to a later frame, whose fog lies elsewhere. So a picture that a shader at "world" draws into is read by shaders at "world" alone, and can't have `keep`; a manifest with another one is refused (`specs/mods.md`, section 2). What such a shader makes of it is then on the world before the fog, which covers it. All that the pictures of shaders at "ground" and "end" can hold is what the map's file has, what scripts gave, and what this player could see in a frame that was shown. So nothing more has to be cleared from a kept one when a thing goes out of sight, or the view moves.

`btm_normal`, `btm_kind` and `btm_unit` are of the same things as the height, at the same pixels. So a thing without flag 2, which the picture may show in the gray, is the ground to all four, and nothing under the black gives any of them. The kind doesn't
say whose a unit is or of what type. Its number doesn't either, but a script of the mod can look it up in `View.units` and send the shader what it needs with `Shader.send`.

`btm_unit` names only units that `View.units` gives in the same frame, so it tells a mod nothing that its scripts can't read. The scene has a unit as a thing only when `View.units` has it: a unit of the player's, or one in sight, also while it is carried or under
construction in a factory. What a unit carries, and what a factory builds, is a thing of its own with its own number. It is drawn with its carrier and has a height and a kind where that one has, but its number is 0 when it has no flag 2 itself, or
when the view marks it unseen and `View.units` leaves it out. A cloaked unit is half transparent, so it gives what is behind it, also when it is the player's own, unless a look makes it `solid`. A piece that flies off is no unit any more, and a wreck that lies there is a feature: both give 0. A number is given
again after its unit is gone (section 4.15), so what a shader keeps by it from frame to frame, a script has to clear.

`btm_over` is of things with flag 2 too. The smoke, the shadow or the foam of one without it gives nothing, though the picture may show it: a unit that isn't seen in the gray tells no shader of its shadow, also where that reaches out of the gray. The shadow of a unit with flag 2 gives `BTM_SHADOW` where
it falls into the gray. `btm_ground` and the map's names tell only what the map's file does. `btm_sight` is of the fog as it is drawn, with its edges; a match that hides nothing of the map, or nothing that was explored, has no black or no gray.
With the game's option for a dithered fog the gray is drawn as black dots. `btm_sight` is 1 on and between them, and the kind, the direction and the unit's number are of what the dots cover, but the height is 0 on a dot. A zoomed view (section 4.14) has all of these on its own surface, at the pixels it is drawn in.

**A shader that fails.** Each is checked and compiled when its match's first battle frame is drawn, used or not. One that is not valid, lacks `effect`, or `corner` or `paint` of the types above, uses `discard`, an optional WGSL feature or a
resource of its own, has a type of more than 65536 bytes, or that the adapter refuses is off for as long as the mod is loaded. The host writes a line that names the mod, the file and what is wrong, with
the file's line where it is known. The match and the other shaders go on. The same holds when the adapter reports an error while a mod's shaders run, for that mod, and when it can't make the pictures
they work on, for the shaders that need them; in that frame no more shaders run at that place, and what had been drawn may stay. A shader that reads a picture is off as well while one that failed is switched on and draws into that picture, and no other that works does; and so are those that read what it draws in turn. They would show the zeros of a step that is missing. The first time, a line says so for each. When a setting ends that, they run again. A shader that the player has switched off by its `when` does no such thing to others.

**A slow one.** Where the adapter can, the host times each mod's shaders on it. A mod is **slow** in a frame in which they took over the limit, those at all three places together: 20 ms on an adapter that says it is a dedicated one, and 10 ms on any other, such as one that shares the processor's memory. When it has been slow for 3 seconds longer than it was not, counted from 0, its shaders are switched off,
with a line that names it, and the other mods' run on. One slow frame doesn't do that. The next match, and switching the mod off and on, start it again. An adapter that can't time them has no such limit.

**Limits.** A mod has 64 shaders, 64 settings, 48 pictures, of which a shader reads 8, and no other texture or buffer of its own, so no mod takes another's share. For each frame its scripts give an effect at most 256 values, and shapes 65536 values and as many shapes. All that they send for a frame counts together towards the 262144 things of section 4.8, so it is at most 4 MiB. The pictures between the shaders are btm's and are shared: two, as large as the
battle rect is drawn, and three more, as large as the screen or the zoomed view is, when a solid shape reads what it draws on.

What btm gives a shader takes 8 textures and its mod's pictures 8: these are the 16 that a stage has on every adapter, so a shader can use all of them.

A mod's own pictures take at most 768 MiB of the adapter's memory, and those of all mods 1536 MiB. A picture counts 4 bytes for each pixel of all its levels, 8 when it is "wide", and twice that when a shader reads the picture that it draws into. It is made, and counted, in the first frame in which a shader that runs draws into it or reads it, and given back when no shader that is switched on does. One that would pass a limit isn't made: the shaders that draw into it or read it are off, with a line that names the picture, the view's size, and what they would take. When the adapter itself has no memory for one, all shaders of that mod that are switched on and draw into a picture or read one are off, with such a line, and all its pictures are given back, so that the rest of the frame has room. So a mod that is near the limit can run in a small window and not in a large one: "wide" pictures of the view take 63 MiB each at 3840 by 2160. `Shader.state` gives "failed" for these shaders, so a script can have a simpler shader, which needs no such picture, take their place.

### 4.17 Rules for what the game plays and shows

A script sets these once; the host applies them, and no Lua runs for a sound, a message or a feature. They are each mod's own:
they end when the mod is dropped, started anew or switched off, and with the match. Where two running mods have a rule for the
same sound or the same text, the whole rule of the one later in the running order is used. A mod holds at most 256 rules of
each kind, with names and texts of at most 255 bytes. None of them changes a command, a record, a match text or a hash, or what
another player hears or sees.

#### 4.17.1 Sounds

`Client.soundRule(name, play[, gap])`. *name* is a sound as the sound log spells it (`specs/presentation-sound.md`): the name
of a `play` request, or the file of a unit's speech line (`play_file`). It is compared without regard to the case of `A` to `Z`
or to an ending `.wav`. The rule is for both kinds of request. It is not for the loop of the menus, or for a script's own
sounds. *play* is:

| *play* | A request of the sound |
| --- | --- |
| `true` | is made as it is |
| `false` | is left out: silence |
| a name, with or without `.wav` | is made with that name in place of its own, at the same volume and place: for a `play` request a name of the sound table (`specs/presentation-sound.md`, 4.3), for a speech line a file of `sounds/`, which a data part may bring. Printable ASCII, with no directory |
| `nil` or absent | the mod's rule for the name is taken out |

With a *gap* above 0, in ticks, a request is also left out when the same name was asked for fewer than *gap* ticks before,
whether that request was made or not. So a sound that the game asks for again and again, as the "working" line of a builder
that reclaims a feature (`specs/orders.md`, `Reclaim`), is played once, and again only after *gap* ticks without a request.
The names are those of files and not of units, so a rule holds for every unit whose sound category names that file.

The rules are applied to the requests after the presentation made them: its speech queue, cooldowns and random draws are what
they are without them, and so are the counts and digests of its requests (section 4.3, "Sounds"). The sound log holds what is
left.

#### 4.17.2 Messages

`Client.textRule(text, replacement)` gives the message log *replacement* in place of *text*; with no *replacement* the mod's rule
for *text* is taken out. A message matches when it is *text* byte for byte; failing that, when what follows its first `": "`, as
in a unit's line `<name>: <text>`, is, and then only that part is replaced. The result is cut to 63 bytes. A *replacement* of ""
gives the log no message, the speaker's name and all. A rule is for messages added after it is set. No other text of the game
is changed.

#### 4.17.3 The map's walls

The game draws the features with `nodrawundergray`, and the dragon's teeth and fortification walls of the four stock names,
only while their cell is in sight or the viewer's own (`specs/presentation-battle.md`, 4.B.7). With `UI.keepMapFeatures(true)`
of any running mod, those of them that are **the map's** are drawn out of sight too, where they stood, under the fog as other
features are. They are the ones that are on the map, owned by no player, when the match is loaded, and that are drawn as a
picture. A match loaded from a saved game has none, as its map is not the one it started with.

Nothing that the game hides is told by this. From the start of the match, whether or not a mod asks, the host notes each of
these features that the player has seen to be gone: its cell was in sight (4.B.7's two points) or its row was drawn, and no
drawn row of its type was there. Such a feature is never put back. Any other is shown as it was at the start, whether it still
stands, was destroyed out of sight, or has another wall in its place: the view's row for its cell, which the game does not draw,
takes its type and is drawn, or a row is put in for it, in map order. A feature built by a player is never shown by this. The
rows are changed in the player's own view before the frame is drawn, so `View.features` has them too, with `seen` false. The
simulation and the commands do not read them.

#### 4.17.4 The selected units' panel

When a commander dies under the commander-death rule and the match goes on, `SIM_EVENT_POP_TO_GAME_LAYOUT` closes every layer
above the side's main layout, the orders or build page of the selected units among them (`specs/presentation-interface.md`,
section 4.4.8). The units stay selected, and the page stays closed until something else asks for a panel refresh, such as a
click on a unit. 3.1c does the same, and so does btm with no mod that asks for anything else.

With `UI.keepPanel(true)` of any running mod, the page is opened again. This is a deliberate difference from 3.1c that only a
mod can bring about.

- **What closes is what closes without the rule.** The event still closes every dialog and menu that is open, and leaves the
  order mode and the type being placed as they are.
- **When.** After the panel refresh of the frame (`specs/presentation-interface.md`, section 4.4.2), so in the frame of the
  event. While a dialog, a menu, a message box or the chat line is open over the battle, which is one that opened after the
  event, the page waits, and opens once the main layout is the top layer again.
- **What.** The page that a refresh with no focus unit gives for the units selected by then: a builder's build page where it
  had one open, else the orders page; with nothing selected, no page.
- **The order mode.** The button of the mode, when the page has it, is shown pressed.

A match that ends with the event is treated in the same way: the page is back until the match is dropped. The rule changes what
is on the player's own screen and nothing else: no command, record or hash. The select speech isn't said again.

#### 4.17.5 Lines in the message log, and the chat

**`Client.message(text[, player])`** adds a line to the message log of this machine, as an entry of kind 4
(`specs/presentation-battle.md`, 4.A.7) with the tick of the frame that applies the action. With a *player*, 0 to 9, the entry's player is that slot,
so its logo is drawn before the text, and the sound `MessageArrived` is requested, as for a chat line of another player; without one there is
neither. The text is the script's, whole: btm puts no name before it.

- Of the text the first 63 bytes are used, and each control character of them, a byte below 32 or 127, becomes a space. An empty text adds nothing.
- The entry scrolls, expires and is cleared as any other, and the rules of section 4.17.2 are applied to it.
- With `textLines` 0, or a rule that leaves the line out, there is no entry and no sound.
- It is this machine's log alone. Nothing is sent, and no command, record or hash has it. A line that every player is to see comes from a match mod's
  script, which every machine runs, by what every machine has: the mod's `Store`, the match's tick, the chat for everyone.

**"chat"** is called for each chat line for everyone, whether the player at this machine typed it or it came from another player: with a table of
`player`, the slot of the player who wrote it, and `text`, the line as it was typed, without its leading spaces and with no name before it, of which
at most 255 bytes are given. What it returns is not used, and the log's entry is the same whatever a script does.

- A line that is addressed (4.A.7: a digit, `a` or `e`, then `,`, `:` or `;`) is told to no script, not even to those of the player who wrote it, and
  neither is a `+` line. A line that a script adds is no chat, so no callback has it.
- The callbacks run before the "frame" callbacks of the next frame with a view, in the order the lines came, each line for every mod in the running
  order. They run while the match is paused too. Of the lines that come between two frames the first 64 are given.
- Two machines get the same lines of one player in the same order, but not in the same tick, and lines of two players may come to them in
  another order. A script that is to do the same everywhere allows for that. No script can change the match by them.

### 4.18 Player colours

A script can show a player in any red, green and blue, with `Draw.playerColor`. A match still has the game's ten colours, which the menus,
the match's text and `View.players` give by their numbers; a script replaces how one is shown on its own player's machine, and changes no
record, command or hash. The unsynced script of a mod of the set runs on every player's machine, so with synced settings it shows
the same colours to all.

- **Which.** The colour is that of the player of that index, from 0 to 9; another index is an error. It is kept by the player's number of
  colour, so two players of one colour are both shown in the new one. A
  player that has left the match keeps its colour, and can be given one. For a slot that has had no player in the match it does nothing.
- **When.** From the frame of the call on. It stays until the mod gives another, gives it up, is dropped or starts anew (section 4.10),
  or the match ends. The screens that end a match (`specs/presentation-frontend.md`, 4.F) show the colours it was last shown in,
  also when a campaign's briefing has been shown between; the menus don't, and neither do the screens after a match that was left.
  The colour given last wins, whichever mod gave it; when that one is given up, the last of the other mods' is used, else
  the one that the match's host gave that player. The host's colours come with the match to every player's machine and are shown as a
  script's are, by the player's number of colour, in a build without client scripts too.
  A script can give a new one each frame. What the game doesn't draw anew in each frame, the dots of the minimap and the logos of the panels, can take it
  up to a second later, and the dots not before a paused match goes on.
- **What.** Everything the game draws in the player's colour: the player textures of units, buildings and their debris, the logos of the
  panels and the score panel, and the dots of the minimap. A replaced colour keeps the shades that light and texture give it (`specs/host-display.md`, "Replaced player
  colours").
  A mod's effects (section 4.16) read the world in the replaced colours. A picture that stays when the match ends is in the game's own.

### 4.19 Looks

A script can have a unit or a feature drawn in another way than the game's: moved, higher, leaned, bent, in another colour, half transparent, or in two parts, one above the
other. It is for a host with a renderer on the graphics adapter (`specs/host-window.md`, section 4.4); the software renderer draws the game's own picture, and the mod
runs all the same. A look is of the picture alone: the thing stays where it is for orders, clicks, selection, shots and every read, and for its selection box, its bars and what a script draws. It changes no
command, record or hash.

- `Look.unit(id, fields)`: the unit of that number, as `View.units` gives it, in the frame that is drawn next.
- `Look.feature(cx, cz, fields)`: the feature of that cell, as `View.features` gives it.
- `Look.units(ids, columns)` and `Look.features(cxs, czs, columns)`: the same for many at once. *ids*, *cxs* and *czs* are lists, the last two of one length.
- `Look.shadows(on)`: with `false` no unit or feature has a shadow in the frame that is drawn next, and no projectile, piece or anything else either.
- `Look.state()`: what became of the looks, as a string. `"waiting"`: no frame was drawn since the match began. `"on"`: the renderer draws them. `"unavailable"`: it doesn't.
  As with `Shader.state`, it is that of the last frame.

*fields* is a table with a number for each field that is to change. In *columns* each is a number for all the things, or a list with a number for each, whose numbers after the last thing's count for nothing:

| Field | Range | Without it | What it is |
| --- | --- | --- | --- |
| `x`, `y` | −4096 to 4096 | 0 | how far to the right and down on the screen it is drawn, in world pixels, with its shadow |
| `up` | −4096 to 4096 | 0 | how much higher it is, as the map's heights are. A height of 2 is drawn a pixel up. Its shadow stays on the ground |
| `lean` | an angle | 0 | how far it is turned about its foot, in radians. 0 is upright, π/2 lies on the ground |
| `toward` | an angle | 0 | the way it leans, on the map: 0 is east and π/2 south, as `math.atan(z, x)` gives it |
| `bendX`, `bendY` | −4096 to 4096 | 0 | how far its top is moved to the right and down, in world pixels. Its foot stays, and what is at the part *h* of its height goes *h* × (0.7 + 0.3 × *h*) of the way |
| `red`, `green`, `blue` | 0 to 1 | 1 | a colour |
| `tint` | 0 to 1 | 0 | how much of that colour is mixed in: with 1 it is all there is |
| `shade` | 0 to 1 | 0 | how much of the thing's own light and shade that colour has. With 0 it is the same all over, with 1 it is as bright as the thing is at each place |
| `alpha` | 0 to 1 | 1 | how much of the thing shows over what is behind it. With 0 it is not drawn. Its shadow has no part in this |
| `shadow` | 0 to 1 | 1 | how much is left of its shadow |
| `solid` | 0 to 1 | 0 | whether shaders have its height, its direction, its kind and its number where its alpha lets something through too, or all of it: 0 is no and anything else yes. It holds above the split as well |
| `split` | 0 to 1 | none | the part of the thing's height, from its foot, above which it has the `above` fields in place of the colour, the tint, the shade and the alpha. With 1 there is nothing above it, not even a piece that a model's animation raises over its height at rest |
| `aboveRed`, `aboveGreen`, `aboveBlue`, `aboveTint`, `aboveShade`, `aboveAlpha` | 0 to 1 | the thing's own | those, above the split |

**The colours.** Where the thing's own colour is *c*, in its light and with its parts from 0 to 1, and the given one is *g*, it gets *c* × (1 − `tint`) + *g* × (1 − `shade` + `shade` × *b*) × `tint`,
where *b* is the brightness 0.299 × red + 0.587 × green + 0.114 × blue of *c*. What shows is that × `alpha` + what is behind × (1 − `alpha`). So `aboveTint` 1, `aboveShade` 0.87 and `aboveAlpha` 0.38 make
the part above the split a coloured glass that still shows the model's faces.

**Errors.** A call with a field of another name, a number that is infinite, not a number or past a 32-bit float, a list that is too short or holds something else, or an *id* or a cell that is no whole number is an error, which names the line that called.
It gives nothing to any of its things. A number out of its range is brought to the nearer end, and an angle has its whole turns left out.

**Which things.** The scene's units and features (section 4.15). A unit that another carries, or that stands in a factory, is one of its own. A look for a number or a cell that has no thing in the frame does nothing and says nothing: this is no way to
learn of one. So does one for a feature on a cell that the player hasn't explored, where the black covers it and a moved picture would come out from under it. Everything is drawn under layer 5 as before, so what is moved into the fog is
under it. Which things are drawn, and in what order, goes by where they are and not by where a look takes them: one that a look moves from the view's far outside into it isn't drawn.

**When.** A look is for one frame, like the values of `Shader.send`; a script gives it again in each. It can be given from any callback of the frame, before or after the drawing. "frame" is called in a pause too, so a look lasts through one, and an animation
by `Client.tick` stands still in it. In a frame with a covered view (section 4.6), which has no units or features, it does nothing. What is given at the script's load is for the first frame.

**Several calls and several mods.** A look is made of its fields. A later call for the same thing replaces the fields it names and leaves the others, and the fields of a mod later in the running order replace those of an earlier one, so one mod can tint what another moves. The same
order decides between two mods' `Look.shadows`. The looks of a mod end with it: when it is dropped, switched off or started anew (section 4.10).

**Costs.** A call counts one, and each of its things one, towards the things drawn of section 4.8. `Look.shadows` and `Look.state` cost nothing.

**What a model shows.** The lean, and then the bend, move the points of the model itself, so a building's faces are lit as they are turned, its shadow falls from where the points are, and what it hides and what hides it follow. A bend leaves the light as it was. Its shadow gets longer with `lean` and stays where it
is with `up`, as that of an airplane does. What a unit carries goes with it, by the carrier's `x`, `y`, `up`, `lean` and `bend`, and takes none of its colours; a look of its own comes on top. Such a unit has no shadow.
The sea is where it was: what `up` lifts out of it is dry, and what it sinks in it is under more of it. A thing that stands on land or flies has none of the sea over it, however low.

**What a picture shows**, as trees and most wrecks are: the picture is turned or sheared about its foot. A painted tree is seen from above already, so one that lies is 1.3 times as long as it stood, and one that falls towards the viewer or away gets shorter on the way and then longer. Its
shadow's picture is turned to where the top's shadow falls, and a bend takes it half as far as the picture itself. A bent picture is within a quarter of a world pixel of where the table has it.

**The part above the split** is the general form of "what isn't built yet": with `split` at `View.units`' `built` / 1000 and `aboveAlpha` below 1, a site is a ghost that fills from the ground up. For a unit under construction it stands in the place of the game's own effect, its rising bands
and outline; without `split` that effect stays, whatever else the look has. It works for anything else as well, as for a wreck that sinks into the ground or a unit that is half in water of another colour. The height is that of the model at rest or of the picture, so the split goes with what leans.

**With shaders.** A mod's effects (section 4.16) see the picture with the looks. `btm_height` follows a moved, raised or leaned thing, and gives the ground's where a look leaves it half transparent, as for anything else that is.
`btm_normal`, `btm_kind` and `btm_unit` do the same at the same pixels, and `btm_over` gives `BTM_GHOST` where a look lets something through and shows some of the thing. With `solid`
all four give the thing's own there as well, down to an alpha of 0, and `btm_over` gives 0, so an effect can draw on the part that isn't built, or draw a thing itself that a look has taken out of the picture. A cloaked unit has all of them with it too. `solid`
changes no colour. Where some of a thing has an alpha of 0 and another part of it shows there, or what it carries or is carried by, all four are of what shows. A shadow has none of them and gives `BTM_SHADOW`, however little a look leaves of it, and nothing with `shadow` 0.

**What it needs.** The renderer alone. A look runs nothing of the mod on the graphics adapter, so it doesn't need the player's leave for mod shaders. With no look and no `Look.shadows(false)` a frame is drawn as if this section were not there. When the
adapter fails in a frame and the software renderer takes over, that frame is without looks.

### 4.20 Pictures between the frames

The match runs 30 ticks a second and the module draws 30 frames a second (`specs/engine-play.md`, section 4.11). Where the player's setting `frame_rate` asks for more, a host with a renderer on the graphics adapter shows the battle at more
pictures than that: in each, the units, shots, smoke and the scrolling are part of the way from where one frame had them to where the next one has them. It is this player's picture alone. The ticks, the frames, the module's calls, the callbacks
and what a script reads are the same with it and without it, and so is what a command does. A click on a view that scrolls can give another command, as it is judged by what the player saw ("A press or a release", below).
No mod sets the rate or is told of it, and the pictures need no mod.

**The rate.** `frame_rate` is `30`, the default, for the game's own frames alone; `60`; or `display`. `60` is at least so many pictures a second: the host shows each of its pictures for the same number of the screen's, the most that
still gives 60. So it is 60 on a screen of 60 or 120 a second, and 72 on one of 144. With `display` each stays for one of the screen's, so there are as many as the screen has. No setting gives more than that. Where the processor or the adapter doesn't keep up, there are fewer, at a pace as even as it can be, down to the game's own. With `30`, with
the software renderer, and in a covered view (section 4.6), there are only the frames. So it is in the menus.

**What moves.** A thing of the scene (section 4.15) is where it was at the picture's time, by the two ticks around it: its place, and of a model its turn and the places and turns of its pieces, each on a straight line and a turn the short way round. A shot that is new comes from where it started. What
isn't in both ticks, or went more than 200 world pixels in one along an axis, was put there and doesn't slide. The hit point bars go with their units. The view scrolls in the same way; a jump of more than 200 pixels in a frame, as with a click on the minimap, is made at once. The corner of the drag box
that the pointer holds follows the pointer. All else on the screen changes with the frames.

**The time.** At a game speed that isn't a whole number of ticks a frame, a frame shows the part of the next tick that has gone by, and is a tick late for that. A picture can only be drawn when the frame after it is there. So the battle is shown later than without this, by about a frame and what the frame and the picture take to make. The pointer isn't.

**The room round the view.** A picture from before a frame's scroll shows places that the frame's view doesn't. So with a rate the battle is drawn on a surface of its own as a scaled one is (section 4.14), at any scale, and the world there has *m* = 64 more pixels on each side: the
terrain, the things, the marks in the world and the fog are drawn and cut for a view that is *2m* wider and higher and whose scroll is *m* less each way. So the fog hides in that room what it hides in the view. The layers of the scripts and of the interface, and what a script draws for a `selection`, are drawn without it:
their operations have the places of section 4.14, and the host moves them by *m* to the right and down. `scene.View` gives the wide rect and its scroll, and `scene.Margin` *m*. The screen shows the part without the room. View coordinates, `UI.state()`, `UI.toScreen` and all that a script gets are as without it, and
"all units on the screen" are those with some part in the view, not in the room alone.

**A press or a release** of a button in the battle view is for what the player saw. The host sends the scroll of the picture that was on the screen as it came (input kind 67), and the module handles the event with that scroll in the place of its own, unless the mouse scrolls the view or a box is being dragged. Its own scroll is as before after it, but
where the event has moved the view.

**With shaders** (section 4.16). The effects and shapes run in each picture, on the things as they are there. `btm_view.time` is the picture's own time, so it has fractions of a tick. `btm_view.size` and `btm_view.camera` are those of the wide view, whose edge the screen doesn't show. A picture of the mod's own with `keep`
goes on by the frames: a shader that draws into one doesn't run in the pictures between them, and those that read it find what the last frame left. The rows and values of a script are those of the frame. A mod's time is taken as before, of single pictures, so the limit of "A slow one" is for one picture and not for all of a frame.

**When the adapter fails** and the software renderer takes over, the host stops giving a rate with the next frame that is made. In the few frames that were made before, the layers of the scripts and of the interface are *m* pixels too far to the left and up on the battle view.

## 5. Exactness

Nothing here has to be bit for bit the same on two machines, since nothing here enters the match but as commands. The
following are fixed, so that a mod behaves alike everywhere:

- World pixels from 16.16 are the arithmetic shift right by 16. `UI.toScreen` rounds down.
- A site's place in `Order.build` is, for a footprint *fx* by *fz*, x = (*fx* + 2*cx*) × 524288 and
  z = (*fz* + 2*cz*) × 524288 in 16.16, and its height is the one `ClientTest` gives.
- Integer arguments are Lua integers or floats of integral value; another number is an error.
- Rows are in the order of the view's own; `View.contacts` keeps the order of the contacts.

## 6. Quirks

- **Q1.** An event consumed in the frame that covers or uncovers the view is offered before the change is seen: the change
  comes with the frame's step 3.
- **Q2.** `UI.state()` and `UI.selection()` give what the presentation last told: after `UI.select` in the same frame's step 1
  or 2 they still give the old selection.

## 7. Examples

No recording of the kit has a client mod. These follow from the rules above.

1. **A consumed key.** Two mods run, and the first consumes the key X. The frame's events are key down 88, character
   120, move. The first mod is offered the key down and the move, the second only the move; `Input` returns 1, and the
   presentation gets only the move. The later key up is offered to both and reaches the presentation.
2. **A site.** A type of footprint 3 × 3 at cell (10, 20): x is 23 × 524288 = 12058624, which is world pixel 184, and z is
   43 × 524288 = 22544384, world pixel 344.
3. **A chain.** The pointer's site is (10, 20). The first mod's "site" callback returns 12, 20; the second is given
   (12, 20) and returns nothing. `BuildSite` returns 1 with (12, 20), and the preview and the click both use it.
4. **A screen position.** With scroll (1000, 500), a point at (1200, 40, 700) is at x = 1200 − 1000 + 128 = 328 and
   y = 700 − 20 − 500 + 32 = 212.
5. **The same match.** A match recorded with the four mods holds only commands. Replayed with none of them, it gives the
   same sync hashes.

No recording covers any part of this spec; btm's own tests do.

## 8. Kit version

Kit `interfaces-v239` with `reference-traces-v116`, for the kit's names this spec uses: the module ABI and the view. The `client`
group, version 1, and the client Lua API, version 1, are btm's own and are not in the kit.
