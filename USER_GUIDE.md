# btm user guide

This guide is for players: how to start btm-playtest, its settings, its keys, and how to play with mods. Installing it is in the notes of each [release](https://github.com/ozgb/btm/releases), and the details of multiplayer are in [docs/multiplayer.md](docs/multiplayer.md).

The guide describes the version it is stored with. The notes of a release link to that release's own copy.

- [Starting](#starting)
- [Playing with other people](#playing-with-other-people)
- [Settings file](#settings-file)
- [What btm remembers](#what-btm-remembers)
- [Command line](#command-line)
- [Keys](#keys)
- [Mods](#mods)
- [Making a mod](#making-a-mod)
- [If something goes wrong](#if-something-goes-wrong)

## Starting

You need your own copy of Total Annihilation 3.1c.

```sh
./btm-playtest --game /path/to/totala --size native --fullscreen
```

On Windows the program is `.\btm-playtest.exe`. The examples below use the Linux and macOS form.

`--game` is the directory that holds the `.hpi` files. To leave it out, set `TA_DIR` in the environment or `game_dir` in the settings file. The first of these that is given is used: `--game`, `TA_DIR`, `game_dir`.

## Playing with other people

The recommended way is [btm-lobby](https://github.com/ozgb/btm-lobby/releases), a separate program. It sets up matches over the internet, with rooms, friends and chat, then downloads the room's version of btm-playtest and starts it for you. You still need your own copy of the game.

You can also play without it. On a local network, use **MULTI** in the game's main menu: games hosted on the network are listed there. The same menu and the [command line](#matches-between-people) can host and join over the internet with an invite code.

### Falling behind, coming back and watching

A match does not wait for a slow computer. One that has fallen behind plays the missed time faster, with fewer frames on the screen until it is caught up, and the notice says how far behind it is.

A player who comes back to a match it was dropped from, or someone who joins it to watch, first plays the match up to now. This can take a few minutes for a long match. During it the battle moves fast and in silence, the notice shows how far it has come, and you can look around and select units but not give orders. The window can be closed at any time.

While watching you see the whole map and every unit. You give no orders, you can't pause the match, and nothing you type in the chat is sent. The match ends for you when it ends for the players, without a victory or defeat of your own.

## Settings file

btm-playtest reads your settings from `btm-config.toml` when it exists:

| System | Path |
| --- | --- |
| Linux | `~/.config/btm/btm-config.toml` |
| Windows | `%APPDATA%\btm\btm-config.toml` |
| macOS | `~/Library/Application Support/btm/btm-config.toml` |

Write one with the defaults, then edit it. An existing file is never overwritten.

```sh
./btm-playtest --default-config ~/.config/btm/btm-config.toml
```

This is the Linux path. On macOS use `~/Library/Application\ Support/btm/btm-config.toml`, and in PowerShell `"$env:APPDATA\btm\btm-config.toml"`.

The file is [TOML](https://toml.io):

```toml
game_dir = '/home/me/totala'
size = "native"
fullscreen = true
whole_steps = false
keep_running = false
fps = false
```

| Key | Value | Default | What it does |
| --- | --- | --- | --- |
| `game_dir` | a full path | none | The game's directory. Put a Windows path in single quotes, which keep its backslashes: `game_dir = 'C:\Games\Total Annihilation'` |
| `size` | `"WIDTHxHEIGHT"` or `"native"` | `"640x480"` | The size matches run at, from 640x480 to 3840x2160. A larger size shows more of the map. The menus are always 640x480, scaled up |
| `fullscreen` | `true` or `false` | `false` | Starts in full screen |
| `whole_steps` | `true` or `false` | `false` | Scales the menus and 640x480 matches only by whole steps, unfiltered, with a border |
| `keep_running` | `true` or `false` | `false` | Keeps the game going while its window has no focus |
| `fps` | `true` or `false` | `false` | Starts with the frame-rate counter shown |
| `graphics_card` | `"display"` or `"fast"` | `"display"` | For a PC with two graphics cards, as many laptops have. `"display"` runs btm on the one that the system lists first, which is normally the one that shows the screen. `"fast"` runs it on the fastest, which uses more power: try it when a mod's [shaders](#shaders) are slow or are switched off. The environment variable `WGPU_POWER_PREF`, set to `low` or `high`, goes before this setting: use `low` if `"display"` picks the wrong card |
| `gpu_renderer` | `true` or `false` | `false` | Draws the game on the graphics adapter. The menus look as without it. If you build btm yourself, it needs `--features gpu-renderer` |
| `sharp_units` | `true` or `false` | `false` | With `gpu_renderer`: draws units as sharp as the window allows, sharper than the ground and the pictures around them |
| `mod_shaders` | `true` or `false` | `false` | With `gpu_renderer`: runs the [shaders](#shaders) of the mods you load. Turn it on only for mods you trust: a faulty shader can hang the graphics adapter, which ends btm. |
| `frame_rate` | `"30"`, `"60"` or `"display"` | `"30"` | With `gpu_renderer`: how many pictures a second battles are shown at. `"30"` is the game's own. `"60"` is at least 60 on a screen that has as many, such as 72 on one of 144 Hz. `"display"` is as many as your screen shows. Above 30 units and scrolling move more evenly, and the battle is shown about a thirtieth of a second later. The match itself doesn't change, and other players don't need it. A computer that can't keep up shows fewer, evenly |

A flag on the command line overrides its setting. A setting that btm doesn't know, or a bad value, gives a warning at the start and is left out. `--check-config` lists these problems with their line numbers.

Mods and matches aren't settings: they are given on the command line each time.

## What btm remembers

What you set in the game's own menus stays set the next time you start btm:

- **Options.** Everything on the pages of the Options menu, saved when you press **OK**. **Cancel** saves nothing.
- **Skirmish.** The map, the players with their sides, colours, teams and starting metal and energy, and the other choices on the screen. They are saved when you press **Start**, or **OK** in the Options menu.
- **Campaign.** When a campaign mission ends, won or lost, btm notes your side, difficulty, campaign, won and lost missions and the mission to go on with. The next time you open **New Campaign**, that mission is selected: press **Start** to go on. Starting anything else begins the marks anew, and replaces your progress when that mission ends. Nothing is noted when you leave a mission before it ends.

It is all in one file, `player-settings.bin`, in the folder of the [settings file](#settings-file). To start afresh, close btm and delete it. A file that is damaged, or from a version of btm that keeps something else, is ignored, and the next save replaces it. A file that btm can't read when it starts is not replaced: it is kept as `player-settings.bin.bak`.

The screen size on the Options menu's visuals page is kept only when you pick one there, and only while btm's own `size` stays what it was then: change `size` or `--size` and that wins. The game speed applies to the skirmishes and campaign missions you start, not to matches between people.

## Command line

### General

| Flag | What it does |
| --- | --- |
| `--game DIR` | The game's directory |
| `--size WxH`, `--size native` | The size matches run at; `native` is your monitor's |
| `--fullscreen`, `--whole-steps`, `--keep-running`, `--fps` | Turn on the setting of that name |
| `--no-fullscreen`, `--no-whole-steps`, `--no-keep-running`, `--no-fps` | Turn it off when the settings file has it on |
| `--graphics-card display`, `--graphics-card fast` | The same for `graphics_card` |
| `--gpu-renderer`, `--no-gpu-renderer` | The same for `gpu_renderer` |
| `--sharp-units`, `--no-sharp-units` | The same for `sharp_units` |
| `--mod-shaders`, `--no-mod-shaders` | The same for `mod_shaders` |
| `--frame-rate 30`, `--frame-rate 60`, `--frame-rate display` | The same for `frame_rate` |
| `--config FILE`, `-c FILE` | Reads this settings file in place of the usual one |
| `--player-settings FILE` | Keeps what [btm remembers](#what-btm-remembers) in this file in place of the usual one |
| `--version` | Prints the version and the commit |

These do one thing and exit. Each stands alone on the command line:

| Flag | What it does |
| --- | --- |
| `--default-config FILE` | Writes a settings file with the defaults; `-` in place of a file prints it |
| `--check-config [FILE]` | Says what is wrong with a settings file, by default your own |
| `--config-schema` | Prints the settings as JSON, for other programs |

### Matches between people

[btm-lobby](#playing-with-other-people) gives these flags for you, and the game's **MULTI** menu needs none of them. Use them to start a match by hand.

| Flag | What it does |
| --- | --- |
| `--host --map NAME` | Hosts a match on this map. `--host --scenario FILE` takes the match from a scenario file |
| `--join [CODE]` | Joins a match. With no code the program asks for it, which keeps it out of your shell's history |
| `--name NAME` | Your name |
| `--port P` | The UDP port to use (default: any free one) |
| `--players N` | Host: the number of seats, people and computer players together, 2 to 10 (default 2) |
| `--sides ARM,CORE` | Host: the side of each seat |
| `--teams 1,2` | Host: the team of each seat, 1 to 4, or 0 for none. Players of one team are allies and share their sight and radar |
| `--colors 0,1` | Host: the colour of each seat, 0 to 9, all different |
| `--player-colors D4FF1E,-` | Host: any red, green and blue to show each seat in, as six hex digits, or `-` for the game's own colour. Every player sees them, but a client mod that sets player colours wins on its own player's screen. The statistics screen after the match keeps the colours |
| `--ai 2,3` | Host: the seats of computer players, counted from 0 |
| `--computers -,-,1:raider,-` | Host: the AI of each seat of `--ai`: `-` for the game's own, or a mod's place in the list of match mods, from 1, and the name of one of its AIs. Without it the game's AI plays them all. It needs the mod in the match ([Loading a mod](#loading-a-mod)) |
| `--commander-death 0` or `1` | Host: whether a player whose commander dies is out (1, the default) |
| `--start-positions fixed` or `random` | Host: whether seat 1 starts at the map's first start position and so on (fixed, the default), or everyone at a random one |
| `--mapping mapped` or `unmapped` | Host: whether the map is shown from the start, or is black until explored (unmapped, the default) |
| `--line-of-sight true`, `circular` or `permanent` | Host: what units see: hills block their sight (true, the default), they see everything in a circle around them, or everyone sees the whole of the map they have explored |
| `--difficulty easy`, `medium` or `hard` | Host: how well the game's computer players play (default medium) |
| `--start-metal N`, `--start-energy N` | Host: what each player starts with, 200 to 10000 (default 1000) |
| `--auto-start` | Host: starts as soon as every person has joined, without typing `start` |
| `--lan` | Host: everyone is on your local network |
| `--advertise IP` | Host: puts this address in the invite code |
| `--stun HOST:PORT` | Host: asks this server for your public address. It can be repeated |
| `--no-stun` | Host: asks no server; needs `--lan` or `--advertise` |
| `--secret HEX`, `--secret -` | Host: the session's secret, 10 hex digits; `-` reads it from the first line of the input |
| `--slot N` | Asks for this seat, counted from 0 |
| `--delay N` | Host: the input delay in ticks, up to 60 (default 2) |
| `--rejoin-secs N` | Host: how long a lost player's seat is held, up to 3600 seconds (default 300; 0: not at all) |
| `--rejoin` | With `--join` and the same `--net-out`: come back to the seat you lost |
| `--watchers N` | Host: how many may watch, 0 to 8 (default 0) |
| `--watch-delay SECS` | Host: how far behind the match watchers see it, 0 to 600 seconds (default 120) |
| `--watch` | With `--join`: watch a match that runs |
| `--net-out DIR` | Where the match's record and other files go (default `./btm-net`) |

[docs/multiplayer.md](docs/multiplayer.md) explains hosting, invite codes and firewalls.

#### A computer that can't keep up

A computer that is too slow for a while, such as a laptop on a low battery, stays in the match. It falls behind, plays on and
catches up when it can; the others don't wait for it. From 5 seconds behind, everyone is told: "CubeB is 20 seconds behind". The
slow player is told "You are 20 seconds behind: catching up".

#### Losing the connection and coming back

A player whose connection is lost, whose program crashes or who closes the window keeps the seat for 5 minutes. The units stay
and go on with their orders, nobody waits, and everyone is told how long is left. Leaving by the menu gives the seat up at once.
To come back, start btm-playtest as you did before, with `--rejoin` added and the same `--net-out`; btm-lobby does this for you
if its version can. btm plays the match from the start as fast as your computer can, showing "Catching up: 12:30 of 46:10", and
you give orders again once it has caught up. After a long match this takes some minutes. The `rejoin.txt` that btm writes into
`--net-out` is what proves the seat is yours: don't share it. A player who joined through the MULTI menu comes back with
`btm-playtest --join CODE --rejoin`, naming the same `--net-out` as before (`btm-net` in the folder it was started in, unless given).

#### Watching a match

A host who starts with `--watchers 2` (up to 8) lets that many watch the match while it runs: they run btm-playtest with the
invite code and `--join --watch`. A watcher has no units, gives no orders, is never waited for and can't disturb the match. The
match is shown to them 2 minutes late (`--watch-delay SECS`, 0 to 600), so that they can't tell a player what is happening
now; when the match ends they get the rest. Watching is off unless the host turns it on, and anyone with the invite code can
then watch.

### Mod flags

| Flag | What it does |
| --- | --- |
| `--mod-store DIR` | The folder mods are read from |
| `--mod-set D1,D2,...` | The match's mods by digest, in load order, at most 64 |
| `--mod-dir DIR` | A mod of either kind from its folder, for people who make mods ([Testing a mod](docs/modding.md#testing-a-mod)). It can be repeated |
| `--mod-setting N:NAME=VALUE` | A setting of the `N`th match mod, counted from 1. It can be repeated |
| `--client-mod D` | A client mod of your own, by digest. It can be repeated, up to 16 mods |
| `--client-setting D:NAME=VALUE` | Your value of a client setting of the mod with digest `D`. It can be repeated |
| `--mod-unsynced-off N` | Turns off, for you only, the client parts of the `N`th match mod. It can be repeated |
| `--mod-costs` | Shows what each mod costs from the start, and writes it in the terminal when a match ends |
| `--log-changes` | Writes a line in the terminal for each change of a match: its tick, who sent it and the unit |
| `--check-mods` | Checks the mod flags that follow it, says what they load, and exits. It also says when a mod's shaders won't show with your settings, from your settings file or the one `--config FILE` names. `--json` prints it as JSON |
| `--mod-interfaces` | Prints what a mod may ask of this build, as JSON, and exits |

`--check-mods` and `--mod-interfaces` must come first on the command line.

The flags for scripted runs with no window, such as `--headless`, are in [playtest/README.md](playtest/README.md). A `--headless` run ends with exit code 1 when a mod's script raised an error, and with 0 when all went well.

## Keys

### The program's own keys

| Key | What it does |
| --- | --- |
| Alt+Enter (Option+Return on a Mac) | Switches between full screen and a window |
| F9 | Shows or hides the frame-rate counter |
| F10 | In a match with client mods, opens and closes the [mod menu](#the-mod-menu) |

### In a match

These are the game's own keys. A client mod can take some of them over.

**View and game**

| Key | What it does |
| --- | --- |
| Arrow keys, or the pointer at the window's edge | Scroll the map |
| Ctrl+F5 to Ctrl+F8 | Keep the camera's place in one of four slots |
| F5 to F8 | Go back to the place in that slot |
| N | Go to your next unit |
| T, Shift+T | Follow the next or previous selected unit |
| F3 | Go to the unit of a message |
| F12 | Clear the messages |
| `` ` `` | Show or hide the health bars |
| F1 | Information on the unit or build button under the pointer |
| F2 | Options menu |
| F4 | Show or hide the scores |
| `+`, `-` | Faster or slower game |
| Pause | Pause |
| Enter | Write a chat line or a `+` command. In a match between people everyone sees the line; start it with `a:` for your allies only, `e:` for your enemies, or a player's slot number and a colon (`0:` is the host). A match between people doesn't carry `+` commands |
| Tab | The options menu; in a match between people, the menu with sharing and allies |
| H | In a match between people, share resources |

**Selection**

| Key | What it does |
| --- | --- |
| Ctrl+1 to Ctrl+9 | Make a group of the selected units |
| Alt+1 to Alt+9 | Select that group |
| Ctrl+A | Select all your units |
| Ctrl+S | Select your units on the screen |
| Ctrl+Z | Select all units of the selected types |
| Ctrl+C | Select your commander and follow it |
| Ctrl with another letter, such as Ctrl+B or Ctrl+F | Select the units of that letter's category, as the game's unit files define it. Shift adds them |
| Escape | Give up the picked order, or clear the selection |

**Orders**, for the selected units:

| Key | Order | Key | Order |
| --- | --- | --- | --- |
| M | Move | R | Repair |
| A | Attack | E | Reclaim |
| P | Patrol | C | Capture |
| G | Guard | L, U | Load, unload |
| S | Stop | K | Cloak on or off |
| D | D-gun | X | Unit on or off |
| F | Fire order | V | Move order |
| B, O | Build menu, orders menu | 1 to 9, `,` `.` | Build menu page, previous, next |

Hold Shift while you give an order to queue it. Ctrl+D starts the selected units' self-destruction, and stops it when it is running.

## Mods

A mod changes the game's data, its rules, or what you see and can do. There are two ways to load one:

| | Match mods | Client mods |
| --- | --- | --- |
| Flag | `--mod-set` | `--client-mod` |
| What they change | The match itself: units, weapons, rules | Only your own game: extra views and keys, pictures, sounds |
| Between people | Everyone needs the same mods, order and settings. A guest whose list differs leaves the room, and is told which mod differs | Each player chooses their own |

A client mod can only give orders that you could give yourself. A match mod may have client parts too, which each player can switch off.

In a match with mods, **Ctrl+F11** shows what each one costs: the time in a frame for client scripts, and the steps in a tick for match scripts. An error of a mod is on the screen for a while, and in the terminal that btm was started from.

Without mod flags the game plays as Total Annihilation 3.1c does.

A client mod's own sounds follow the game's effects volume. A client mod can also silence or change the game's sounds and unit messages, and keep the map's walls on the screen out of sight. What a client mod keeps between matches is in the folder `client-saves`, beside the [mod store](#the-mod-store). You can delete it.

### Managing mods with btm-lobby

The recommended way to manage match mods is [btm-lobby](https://github.com/ozgb/btm-lobby/releases) too. It finds and downloads mods into the mod store, and checks before a match that everyone in the room has the same ones. This needs a version of btm-lobby later than 0.1.0, which has no mods.

The rest of this section is for loading mods by hand, which client mods need.

### The mod store

btm reads mods from a **mod store**, a folder on your disk, and never downloads one itself. In the store each file is named by its digest, the SHA-256 hash of its content, and a mod is named by the digest of its manifest. So a digest always means exactly the same mod. btm reads the maps of a map pack when you choose or play one, so leave the store's files as they are while it runs: a match whose map was changed or can't be read doesn't start. A match between people goes back to the lobby; otherwise btm closes. It says why, in the terminal on Linux and macOS. On Windows btm keeps those files open meanwhile.

btm looks for the store in this order: `--mod-store`, then `BTM_MOD_STORE` in the environment, then:

| System | Path |
| --- | --- |
| Linux | `~/.local/share/btm/store` (or `btm/store` under `XDG_DATA_HOME`) |
| Windows | `%LOCALAPPDATA%\btm\store` |
| macOS | `~/Library/Application Support/btm/store` |

### Making a mod of an archive

A mod that comes as an archive (`.hpi`, `.ufo`, `.ccx` or `.gp3`) can be made into a mod in your store with `btm-mod-import`. It isn't in the release's archive: download "Source code" of your release, and with [Rust](https://rustup.rs) installed run this in its `files` folder:

```sh
cargo run --release --features mods --bin btm-mod-import -- /path/to/mod.ufo --store /path/to/store
```

It prints the mod's digest, to give to `--mod-set`. Every player who imports the same archive with the same arguments gets the same digest.

| Argument | What it does |
| --- | --- |
| `--name NAME`, `--version VERSION` | The mod's name and version, in place of the archive's file name and a part of its digest |
| `--leave-out` | Imports the rest when some files can't be, in place of refusing the archive |
| `--rename FROM=TO` | Imports the archive's folder `FROM` as `TO`, for a mod whose own program reads `FROM` where the game reads `TO`. The archive's own files in `TO` are not imported, and are listed |
| `--hide PATH` | Takes a file or folder of the game's own data out of the game, as `hides` in a manifest does |

`--rename` and `--hide` can each be given more than once.

### Loading a mod

You need the mod's folder, the one with `mod.json` in it, and the tool that fills the store. The tool is in btm's source, not in the program's archive: download "Source code" from the same release, and run it with Python 3 in that folder:

```sh
python3 -I tools/mod_store.py ~/.local/share/btm/store path/to/mod
```

This is the Linux path of the store. On macOS use `~/Library/Application\ Support/btm/store`, and in PowerShell `"$env:LOCALAPPDATA\btm\store"`, here and below.

The tool takes one or more mod folders and prints the digest of each, in order. Give a digest to btm:

```sh
./btm-playtest --game /path/to/totala --client-mod DIGEST
```

To see whether the mods load, without starting the game:

```sh
./btm-playtest --check-mods --client-mod DIGEST
```

The mods are chosen when the program starts, and every match you play until you close it has them.

### Example mods

No mods ship with btm. Its source has a few as examples, to try or to start your own from. They aren't part of the game, and may move out of btm's repository.

| Mod | Flag | What it does |
| --- | --- | --- |
| [Megamap](mods/megamap/README.md) | `--client-mod` | Tab or the mouse wheel shows the whole map, to select and give orders on. In a match between people, the game's own Tab menu moves to Shift+Tab; in other matches, use F2 for the options menu |
| [Hook](mods/hook/README.md) | `--client-mod` | With a building picked, hold X and drag to build a line, with Ctrl for rows. Hold X and press on a building to ring it |
| [Snap](mods/snap/README.md) | `--client-mod` | Metal extractors go to the best metal near the pointer, geothermal plants onto the vent near it, and reclaim orders to the wreck near it. Hold Alt to place exactly |
| [Keep Panel](mods/keep-panel/README.md) | `--client-mod` | The orders and build menu of the selected units opens again after a commander dies and the match goes on, which without the mod closes it until you click a unit, as 3.1c does |
| [Weather](mods/examples/weather/main.lua) | `--client-mod` | The match's time, the wind and the tidal strength in a corner of the screen. The corner is a setting in the [mod menu](#the-mod-menu) |
| [Hotkeys](mods/hotkeys/README.md) | `--client-mod` | Ctrl+B and Ctrl+F go to the next idle builder and factory, Ctrl+S selects armed units on the screen, and more |
| [Player colours](mods/player-colors/README.md) | `--client-mod` | Shows players in colours the game doesn't have, true colours included, on your own screen. The colours are in the [mod menu](#the-mod-menu) |
| [Scale](mods/scale/README.md) | `--client-mod` | Makes the panels and the text larger on a dense screen, and the battle view larger or smaller. Both sizes are in the [mod menu](#the-mod-menu). Text looks most even at 200%, 300% or 400%. The mouse wheel can zoom too, with `wheel_zoom` on |
| [Breeze](mods/breeze/README.md) | `--client-mod` | Trees sway in the wind of the map. How far is a setting in the [mod menu](#the-mod-menu). It needs `--gpu-renderer` |
| [Dusk](mods/dusk/README.md) | `--client-mod` | Gives the world a low evening light, with a shader. It needs `--gpu-renderer --mod-shaders` |
| [Low Sun](mods/low-sun/README.md) | `--client-mod` | Lights slopes, buildings and units from one side, and gives the hills long shadows, with a shader. It needs `--gpu-renderer --mod-shaders` |
| [Sparks](mods/sparks/README.md) | `--client-mod` | Units leave tracks and footprints on the ground, and explosions throw sparks, with shaders. Each can be switched off in the [mod menu](#the-mod-menu). It needs `--gpu-renderer --mod-shaders` |
| [Glow](mods/glow/README.md) | `--client-mod` | Puts light around shots, explosions, flames and the brightest places of units, with shaders. How strong it is is in the [mod menu](#the-mod-menu). It needs `--gpu-renderer --mod-shaders` |
| [Starters](mods/starters/README.md) | both | Two small mods to copy: the ranges of the selected units' weapons, and a regular payment of metal |
| [Pads](mods/pads/README.md) | `--mod-set` | Two places on the map. A unit that stands on one is moved to the other, for some of its owner's energy |
| [Rivals](mods/examples/rivals/main.lua) | `--mod-set` | Two AIs for computer players, `settler` and `raider`, to choose with [`--computers`](#matches-between-people) |
| [TADR keys](mods/tadr-keys/README.md) | `--mod-set` | Gives unit and weapon keys of the TADR community patch their effect, for the mods that use them. Load it after those mods |

Each example's page has all of its keys and settings.

### The mod menu

**F10** in a match opens the mod menu, when at least one mod with client scripts or shaders is loaded. The match goes on behind it.

- Click a mod to switch its scripts and shaders on or off.
- Click an on/off setting to change it. Click `<` and `>` to change a number or a choice; Shift changes a number by 10, and Ctrl by 100.
- Turn the wheel when the list is longer than the panel.
- F10, Escape or the cross closes it.

A change starts that mod's scripts again at once. A setting marked "set before a match" can only be given with `--client-setting`. The settings of the match itself aren't shown.

What you change holds until you close the program. To keep it, give it at the start:

```sh
./btm-playtest --client-mod DIGEST --client-setting DIGEST:metal_radius=5
```

An on/off setting is `1` or `0` on the command line.

## Making a mod

To make your first mod, follow [Making mods](docs/modding.md). It has a walkthrough, [starter mods](mods/starters/README.md) to copy, and how to test. The [mod reference](docs/modding-reference.md) lists every function, hook and change. This section is about the manifest.

A mod is a folder with a manifest, `mod.json`, and the files it names. This one is a client mod with one script and one setting:

```json
{
  "format": 1,
  "name": "My mod",
  "version": "0.1",
  "requires": {"client_lua": 1},
  "parts": [
    {"kind": "lua", "name": "main.lua", "synced": false}
  ],
  "settings": [
    {"name": "radius", "type": "int", "scope": "client", "default": 3, "min": 0, "max": 10}
  ]
}
```

Load it straight from the folder while you work on it:

```sh
./btm-playtest --game /path/to/totala --mod-dir my-mod
```

btm works out the digests by itself. While you play alone, client scripts start again when a file changes, and **Ctrl+F12** starts the match again with all of the new files.

To share the mod, `mod_store.py --fix` fills in the digests and puts it in the store. Run it again after each change; the mod's digest changes too. Use your system's store path, as in [Loading a mod](#loading-a-mod).

```sh
python3 -I tools/mod_store.py --fix ~/.local/share/btm/store my-mod
```

The main keys of the manifest are:

| Key | Required | What it is |
| --- | --- | --- |
| `format` | yes | `1` |
| `name`, `version` | yes | What people see. The digest, not these, identifies the mod |
| `description` | no | What the mod does, in one line of up to 500 characters. btm-lobby shows it to players. btm 0.2.0 doesn't know this key and refuses a mod that has it |
| `readme` | no | The path of the mod's README in its folder, such as `README.md`. It is for programs that publish mods; btm doesn't read the file. btm 0.2.0 doesn't know this key and refuses a mod that has it |
| `parts` | yes | The mod's files (below). It may be empty |
| `requires` | no | The versions of btm's interfaces the mod needs, such as `client_lua` |
| `settings` | no | What players can set (below) |
| `options` | no | Built-in options of the match, such as `{"sizes": {"max_units": 1500}}` for the unit limit, the [rules in the manifest](docs/modding.md#rules-in-the-manifest), or `{"build_over_own_units": 1}`: you can place a building where only your own mobile units stand (the box is yellow there), and the builder sends them off |
| `hides` | no | Files and directories of the game's own data to leave out |
| `hooks` | no | The game rules that the mod's scripts answer |
| `computers` | no | The mod's AIs for computer players, up to 16, such as `[{"name": "raider", "title": "Raider"}]`: the name is for `--computers`, and the title is what people see. With `"player": "Raider"` its players have that name in the match in the place of their side's, up to 20 characters, and `"color": "4A1470"` is the colour that a lobby starts its seat with. btm 0.5.3 doesn't know these two and refuses a mod that has them. It goes with the hook `ComputerTurn` ([Adding an AI](docs/modding.md#adding-an-ai)) |
| `sends` | no | The names of the changes that the mod's scripts may make, such as `["ECONOMY_INCOME"]` ([list](docs/modding-reference.md#match-scripts-changes)). Their numbers work too. Without it they can make none |
| `store` | no | How many bytes the mod's match scripts can keep during a match, up to 1048576. Its client scripts can read them. Without it they can keep none |
| `lua_memory` | no | The memory of the mod's match scripts in bytes, from 1048576 to 67108864, a multiple of 65536. Without it they have 4194304 |
| `data_keys` | no | New keys in unit and weapon files that the mod's scripts can read, such as `{"unit": ["mykey"]}` |

btm refuses a manifest with a key it doesn't know.

**A part** has a `kind` and, in the store, its file's `digest`:

- `data` is a game file. Its `path` is where the game looks for it, such as `units/ARMCOM.FBI`, and it replaces the game's file there. In the mod's folder the file is at the same path.
- `lua` is a script, with a `name`. With `"library": true` it is a library, which runs when a script of the mod calls `require` with its name ([mod guide](docs/modding.md#sharing-code-between-scripts-and-mods)).
- `shader` is a [shader](#shaders), with a `name`. It may have `at`, `corners`, `blend`, `solid`, `into` and `reads`, which are explained there.
- `module` is a WebAssembly module that answers hooks, with a `name`, a `fuel_budget` and its `imports` ([mods.md](specs/mods.md), section 2).

`"synced": false` makes a `data` or `lua` part a client part, which only affects the player who has it. A `shader` part always is one, and has no `synced`. A mod for `--client-mod` has only such parts, and only settings of scope `client`. Files that decide the match, such as units, weapons and maps, can't be client parts.

**A setting** has a `name`, a `type` and a `default`. The type is `bool`, `int` (with `min` and `max`) or `choice` (with `choices`, a list of texts). With `"scope": "client"` each player sets it for themselves, and it is in the mod menu. Without it, it belongs to the match and is given with `--mod-setting`.

### Shaders

A mod can change how the world looks with shaders, which are WGSL files:

```json
  "requires": {"shaders": 1},
  "parts": [
    {"kind": "shader", "name": "gray.wgsl", "digest": ""}
  ]
```

`requires` must name the version of the interface, which is `1`. A mod has at most 64 shaders. A `shader` part may have a `when`, the name of an on/off setting of scope `client` that turns it on.

Each file has a function `effect`, which gives the new colour of a place in the battle view. This one takes the colours out:

```wgsl
fn effect(at: vec2<f32>) -> vec3<f32> {
    let c = btm_world(at);
    return vec3<f32>((c.r + c.g + c.b) / 3.0);
}
```

It can also read how high what shows is, which way it faces, what it is and which unit, what smoke or shadow lies over it, where the fog lies, the map's own heights and picture, the camera, the match's time, the mod's settings, and numbers that a script of the mod sends it for each frame ([client-lua.md](specs/client-lua.md), section 4.16). It never changes or reads the panels and menus. [Dusk](mods/dusk/README.md) and [Low Sun](mods/low-sun/README.md) are examples.

A shader can also draw **shapes** on the world: sparks, tracks, rings, smoke, as many as 65536 in a frame. Such a file has two functions in place of `effect`. `corner` says where each corner of each shape is, and `paint` what colour and alpha a pixel in it has. A script of the mod gives each shape its numbers. This one draws a ring around each unit in sight:

```wgsl
fn corner(shape: i32, corner: i32) -> BtmCorner {
    let unit = btm_data(shape); // x, y and z on the map, and the ring's radius
    let side = vec2<f32>(select(-1.0, 1.0, corner == 1 || corner == 3 || corner == 4), select(-1.0, 1.0, corner == 2 || corner == 4 || corner == 5));
    let at = vec2<f32>(unit.x, unit.z - unit.y / 2.0) - btm_view.camera + side * unit.w;
    return BtmCorner(at, vec4<f32>(side, 0.0, 0.0), vec4<f32>(0.0), vec4<f32>(0.0));
}

fn paint(p: BtmPoint) -> vec4<f32> {
    let edge = smoothstep(0.8, 0.9, length(p.a.xy)) * (1.0 - smoothstep(0.9, 1.0, length(p.a.xy)));
    return vec4<f32>(0.3, 0.9, 1.0, edge);
}
```

```lua
Client.on("frame", function()
  local units = View.units({"x", "y", "z"})
  Shader.rows("rings.wgsl", units.n, units.x, units.y, units.z, 24)
end)
```

These keys of a `shader` part say where and how it draws:

| Key | What it is |
| --- | --- |
| `at` | `"ground"`: on the terrain, under everything that stands on it. `"world"`: over the units and explosions, and under the fog. `"end"`, or left out: over all of the world, the fog included |
| `corners` | How many corners a shape has: 6, which is two triangles, or another multiple of 3 up to 36 |
| `blend` | `"over"`: the shape covers what is there by its alpha. `"add"`: it adds its light. `"max"`: the brighter of the two stays |
| `solid` | `true`: other shaders see the shape as a thing with a height. Then `paint` gives a `BtmSolid` |

[Sparks](mods/sparks/README.md) is an example.

Some looks take several steps: a glow finds what is bright, blurs it, and adds it to the world. For that a mod can have **pictures** of its own. One shader draws into a picture, and a later one reads it:

```json
  "pictures": [
    {"name": "light", "size": "world/8"}
  ],
  "parts": [
    {"kind": "shader", "name": "bright.wgsl", "digest": "", "into": "light"},
    {"kind": "shader", "name": "glow.wgsl", "digest": "", "reads": ["light"]}
  ]
```

```wgsl
// bright.wgsl: what is very bright, and black elsewhere
fn effect(at: vec2<f32>) -> vec3<f32> {
    return btm_world(at) * smoothstep(0.7, 1.0, btm_world(at).r);
}
```

```wgsl
// glow.wgsl: the world, and the light on it. The picture is small, so it is soft when it is read
fn effect(at: vec2<f32>) -> vec3<f32> {
    return btm_world(at) + btm_picture(0, at).rgb;
}
```

A picture can be as large as the view, a part of it, or of a size of its own, it can repeat like a tile, and it can keep what earlier frames drew ([the reference](docs/modding-reference.md#shaders)). [Glow](mods/glow/README.md) is an example.

Shaders run only with `--gpu-renderer --mod-shaders`; without them the mod loads and the picture is the normal one. A shader with a mistake is switched off, with a message in the terminal, and the match goes on. So are the shaders of a mod that takes too long to draw, where the graphics adapter can time it.

The full rules are in the specs: [mods.md](specs/mods.md) for the manifest, [client-lua.md](specs/client-lua.md) for client scripts, and [hooks.md](specs/hooks.md) and [lua.md](specs/lua.md) for scripts that change the match. The [example mods](#example-mods) show both kinds.

## If something goes wrong

- **"no game directory"**: check `--game`, `TA_DIR` or `game_dir`. The directory must exist.
- **A setting has no effect**: run `--check-config`, and look for a flag that overrides it.
- **A mod doesn't load**: run `--check-mods` with the same mod flags. It names the mod and what is wrong.
- **F10 does nothing**: no mod with client scripts or shaders is loaded, or a dialog or the chat line is open.
- **A mod is "Stopped by an error"** in the mod menu: its errors were on the screen, and are in the terminal that btm was started from. Switch it off and on to start it again.
- **A mod's shader does nothing**: it needs `--gpu-renderer` and `--mod-shaders`. The terminal that btm was started from says when a shader is off, and why, and which graphics adapter the shaders run on. On a PC with two, `--graphics-card fast` gives heavy shaders the faster one.
- **A match between people fails**: see [docs/multiplayer.md](docs/multiplayer.md#if-something-goes-wrong).

When you report a problem, include the line that `--version` prints.
