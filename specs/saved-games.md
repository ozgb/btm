# saved-games

Saved games are btm's own: the file isn't 3.1c's `.SAV`, and neither program reads the other's. This spec says what a saved game holds,
when one can be made and loaded, and how the presentation module asks for it. The screens are `specs/presentation-frontend.md`, 4.G.8;
what a save of a match with mods holds of them is also in `specs/mods.md`, 4.9.

## 1. Role

A player saves the match they play alone or against computer players, and goes on with it later, in the same run of btm or in another. A
campaign's next mission can be saved from the end mission screen. Matches between people aren't saved.

Terms:

- **The match load**: what builds a match from its record, before tick 1 (`specs/engine-play.md`).
- **The state**: every byte that a later tick reads and that the match load doesn't make again.
- **A state save** holds a match with its state; **a mission save** holds only which mission to start.

## 2. What a saved game promises

A match that goes on from a state save is the match that was saved: given the same orders at the same ticks, each later tick has the
sync hash it would have had without the save. That holds in another process, and with mods (`specs/mods.md`, 5.3, for their part of
the hash).

It covers the match, not the player's side of it. The presentation starts afresh, as at a match's start, with the camera where it was: the
selection, the messages on the screen and the open menus aren't kept. Client scripts start as in any match, with `Client.startTick` the
save's tick (`specs/client-lua.md`, 4.1).

## 3. The state

The state is taken between two ticks, with every event of the last tick delivered. It has, by address, the bytes of:

- the shared memory below the scratch area, but for the presentation module's window: the modules' own words;
- the block in use, and its extension in use in a match that has one;
- the event queue and the radar arena, where a match above the default unit limit has them outside the block;
- the mod region, whole, with a set other than the base set.

With it go the tick, the address of each module's part of the block, and the players whose `Leave` hook was delivered (`specs/hooks.md`).

The load region isn't in it: no tick writes there, and the match load makes it again from the game's files. The state has its hash.

To load a state save, btm:

1. starts from a new memory, and does the match load of the saved match's record again, with the save's seeds and the words that the session
   before it had left (the random streams, both game speeds and the interface's options);
2. compares the hash of the load region with the state's;
3. puts the state in the place of the match's own, and drops the events of the match load;
4. compares the sync hash with the one that was saved, and goes on at the tick after the save's.

If a comparison fails, or the match can't be loaded, btm goes to the main menu, as at its start, and says why there. The match that the load was asked
from is over by then.

A mission save has no state: its mission starts as from the menus of a new run, with the default game speed and the interface's options of a session's
start, whatever the match had that the load was asked from.

The presentation starts with pictures of the radar's units and of the seen map that are of the save's tick, taken without a change of the state.

## 4. The file

A file `NAME.btmsave` in the folder of the saved games. A name has 1 to 20 letters, digits, spaces, `_` and `'`, and isn't one that Windows keeps for
a device (`CON`, `PRN`, `AUX`, `NUL`, `COM` or `LPT` with a digit), on any system. Spaces at either end are dropped. A save replaces the one of its
name. A file is written beside its place, to the disk, and then moved there, so that a crash or a full disk leaves the old one.

| Bytes | What |
| --- | --- |
| 8 | `btmsave1` |
| 4 | the length of the header, little endian, at most 1 MiB |
| that many | the header, JSON |
| the rest | of a state save, the state's bytes as a zlib stream: runs of address (4), length (4) and bytes. Pages that are all 0 are left out |

The header has the build, the game data (the names and sizes of its archives), the mod set's canonical encoding (`specs/mods.md`, 5.1), the
match's record, what the list shows (side, mission or map), the camera's place, the module's own bytes (section 5), and for a state save the
seeds and words of section 3 and the state's own fields. It has no path and nothing about the computer or its user.

**What a load refuses**, with the match or menu it was asked from still there:

| Code | When |
| --- | --- |
| 1 | the file isn't a saved game, or is damaged, or names a mission that the game doesn't have |
| 2 | a state save of another build of btm, or the game's archives have changed since |
| 3 | a state save with another mod set: the first mod that differs is named |

The build is the version of btm with the bytes of its modules: another build's modules keep other things at other places. A mission save has
no state, so any build with the same format loads it, with the mods that this run has.

A file that someone made or changed can't write outside the match's areas, and unpacks to at most 1 GiB. What it writes inside them is only as
trustworthy as its sender: the modules can end the match over it, as over any broken state, and never reach outside their memory.

## 5. The import group `saves`

Only the multiplayer build of the presentation module, which `btm-playtest` loads, imports it, and the core has it only for that build: the
plain build and every run without the menus are as they were. Numbers are 32-bit, text is Latin-1.

| Call | What |
| --- | --- |
| `List(buf, cap) -> len` | the saved games, newest first, at most 500, in rows of 256 bytes. The length of all; written only if it fits `cap`. 0 with no folder |
| `Save(name, len, x, z, rec) -> code` | `rec` 0: a state save of the match that runs, with the camera at `x`, `z`. Else a mission save of the `PresentationMatch` at `rec`, which must be a campaign's |
| `Load(name, len) -> code` | 0: the session goes to the saved game after this frame |
| `Delete(name, len) -> ok` | 1: the file is gone |
| `Loaded(buf, cap) -> len` | in a match from a state save, 12 bytes: the save's tick, and the camera's `x` and `z`. Else 0 |
| `Keep(buf, len) -> ok` | up to 1024 bytes of the module's own for the next `Save` |
| `Kept(buf, cap) -> len` | those bytes, from the `Load` that was accepted to the end of the match it leads to |
| `Why(buf, cap) -> len` | why the last `Save` or `Load` wasn't done, for the player: at most 255 bytes. At the menus that follow a saved game that could not go on (section 3), why not, until the next `Save` or `Load` |
| `Can() -> flags` | 1: there is a folder for saved games, and this isn't a match between people; 2: the match that runs can be saved |

A row: the name (32 bytes, ended by a 0, as every text here), the game type (4; 1 campaign, 2 skirmish), the players (4; 1 for a campaign), the difficulty (4), the
tick (4; 0 for a mission save), the side (32), the mission's or map's name (64), the map file's name without its extension (64), then 48 bytes 0.

Codes beside those of section 4: 0 done; 4 not possible here (no folder, no match, a match between people); 5 the file can't be written;
6 the name isn't one.

`Load` from a match leaves it with no question. A load ends like a match that starts from the menus: the module's memory goes on
as it was after the frame, and the two loading frames follow.

## 6. The folder

`btm-playtest` has the folder `saves` beside `btm-config.toml`, or the one `--saves` names. A `--headless` run has one only with `--saves`, and
a run with neither has no saved games.

## 7. Not covered

- 3.1c's own saved games are neither written nor read.
- A mod author's "start again" in a match from a save starts that match from its beginning.
- A state save doesn't outlive an update of btm that changes its version or a module.
