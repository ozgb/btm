# Making mods

This guide is for people who know a little Lua and want to change btm. You need a btm release, Total Annihilation's files, Python 3 and a text editor.

- [Client mod or match mod?](#client-mod-or-match-mod)
- [Start from a starter mod](#start-from-a-starter-mod)
- [Walkthrough: your first match mod](#walkthrough-your-first-match-mod)
- [I want to...](#i-want-to)
- [Testing a mod](#testing-a-mod)
- [What makes a match go out of sync](#what-makes-a-match-go-out-of-sync)
- [What isn't possible yet](#what-isnt-possible-yet)

The [mod reference](modding-reference.md) lists every function, hook and change. The user guide explains [the manifest](../USER_GUIDE.md#making-a-mod) and [the mod store](../USER_GUIDE.md#the-mod-store).

## Client mod or match mod?

| | Client mod | Match mod |
| --- | --- | --- |
| Is for | What you see and press: drawing, keys, selecting, giving orders | The rules: damage, income, who may shoot whom, new units and weapons |
| Who has it | Only you. The other players need nothing | Every player, the same one |
| Knows | What you could see on your screen | The whole match |
| Can do | What you could do yourself with the mouse and keys | What the hooks and changes allow |
| Its script is a part | with `"synced": false` | without `synced` |
| You load it with | `--client-mod` | `--mod-set` |

If a client mod can do it, make a client mod. It is easier, and it can't make a match go out of sync.

## Start from a starter mod

btm's source has two small mods to copy: `mods/starters/client` draws the weapon ranges of the selected units, and `mods/starters/match` is the mod of the walkthrough below. [Their page](../mods/starters/README.md) says how to use them.

The [example mods](../USER_GUIDE.md#example-mods) do more, and are longer.

## Walkthrough: your first match mod

The mod pays each player metal every ten seconds, and more for the units of other players they destroyed. An ally's units count too: a match script can't ask who is allied.

### 1. Get the tool

Download "Source code" from the page of [your release](https://github.com/ozgb/btm/releases) and unpack it. Open a terminal in that folder. All the commands below run there.

On Windows, Python's command may be `py` or `python` instead of `python3`.

### 2. Make the folder and the manifest

Make an empty folder, `payday`. Put a file `mod.json` in it:

```json
{
  "format": 1,
  "name": "Payday",
  "version": "0.1",
  "requires": {"hooks": 1, "lua": 1},
  "parts": [
    {"kind": "lua", "name": "main.lua", "digest": ""}
  ],
  "hooks": [
    {"hook": "UnitDestroyed", "part": "main.lua"},
    {"hook": "GameFrame", "part": "main.lua"}
  ],
  "sends": [4],
  "store": 1024,
  "settings": [
    {"name": "pay", "type": "int", "default": 50, "min": 0, "max": 1000},
    {"name": "bonus", "type": "int", "default": 25, "min": 0, "max": 1000},
    {"name": "seconds", "type": "int", "default": 10, "min": 1, "max": 600}
  ]
}
```

- `parts` names the script. Leave the digest empty: the tool fills it in.
- `hooks` lists the moments that btm calls the script at. A hook that isn't listed here can't be used.
- `sends` lists the changes that the script may make. Number 4 is income. The [reference](modding-reference.md#match-scripts-changes) has the numbers.
- `store` is how many bytes the script may keep during a match.
- `settings` are the numbers that people can choose.

### 3. Write the script

Put a file `main.lua` beside it:

```lua
-- Payday: every few seconds each player is paid metal, and more for the units of others they destroyed since the last payday.

-- The settings of mod.json, by their place in its list.
local PAY, BONUS, SECONDS = Mod.setting(1), Mod.setting(2), Mod.setting(3)

local TICKS = 30        -- ticks in a second at normal speed
local DAMAGE = 1        -- the kill type of a unit that was shot or blown up
local INCOME = 4        -- the change ECONOMY_INCOME, which mod.json lists in "sends"
local METAL = 2         -- its "resources": 1 energy, 2 metal, 3 both

-- The units each player destroyed are kept in the mod's store.
local function load() return Store.load() or {} end

Mod.on("UnitDestroyed", function(unit, unitType, owner, attacker, killType)
  if killType ~= DAMAGE or attacker < 0 then return end
  local by = Unit.player(attacker)
  if not by or by == owner then return end
  local kills = load()
  kills[by] = (kills[by] or 0) + 1
  Store.save(kills)
end)

-- The filter asks for a call once a second and not every tick.
Mod.on("GameFrame", function(tick)
  if tick == 0 or tick % (SECONDS * TICKS) ~= 0 then return end
  local kills = load()
  for player = 0, 9 do
    if Player.metal(player) then
      local metal = PAY + BONUS * (kills[player] or 0)
      -- kind, player, unit (0: the pay is the player's own), resources, energy, metal
      Mod.send(string.pack("<I4I4I4I4ff", INCOME, player, 0, METAL, 0, metal))
    end
  end
  Store.save({})
end, {subjects = {0}})
```

- The script runs once when a match loads. It only tells btm which functions to call, with `Mod.on`.
- A script can't change the match directly. It sends a change with `Mod.send`, and btm makes it. `string.pack` turns the change into bytes, and the reference says which.
- What the script must remember goes in the store, with `Store.save` and `Store.load`.

### 4. Put it in the mod store

On Linux:

```sh
python3 -I tools/mod_store.py --fix ~/.local/share/btm/store payday
```

On Windows, in PowerShell:

```powershell
python3 -I tools/mod_store.py --fix "$env:LOCALAPPDATA\btm\store" payday
```

On macOS the store is `~/Library/Application\ Support/btm/store`.

The tool prints the mod's digest, 64 letters and numbers. btm knows the mod by it.

### 5. Check it and play

Use your digest in place of `DIGEST`, and run these in the folder that btm is in:

```sh
./btm-playtest --check-mods --mod-set DIGEST
./btm-playtest --game /path/to/totala --mod-set DIGEST
```

The first command says whether the mod can be loaded. The second starts the game. Begin a skirmish and build something, because a full store can't take more metal. Every ten seconds your metal goes up by 50.

To try other numbers, name the mod by its place in the set, from 1:

```sh
./btm-playtest --game /path/to/totala --mod-set DIGEST --mod-setting 1:pay=500 --mod-setting 1:seconds=2
```

### 6. Change it

After each change to a file, run the tool of step 4 again. **The digest changes too**, so use the new one. Then start btm again.

## I want to...

In a client mod:

| I want to | Use | See |
| --- | --- | --- |
| draw on the battle view | `Client.on("drawworld", ...)`, `UI.toScreen` and `Draw` | [the client starter](../mods/starters/client/main.lua) |
| draw over the whole screen | `Client.on("drawscreen", ...)` | [Megamap](../mods/megamap/main.lua) |
| do something at a key | `Client.on("input", ...)` | [Hotkeys](../mods/hotkeys/main.lua) |
| know the units in sight | `View.units` | [Hotkeys](../mods/hotkeys/main.lua) |
| know what a unit or a weapon is like | `UnitDefs`, `WeaponDefs` | [the client starter](../mods/starters/client/main.lua) |
| show the match's time, the wind and the tides | `Client.tick`, `View.wind`, `Map.windRange`, `Map.tidal` | [Weather](../mods/examples/weather/main.lua) |
| select units or give orders | `UI.select`, `Order` | [Hook](../mods/hook/main.lua) |
| change where a building or an order goes | `Client.on("site", ...)`, `Client.on("point", ...)` | [Snap](../mods/snap/main.lua) |
| let the player choose something | `settings` with `"scope": "client"`, and `Client.setting` | [the client starter](../mods/starters/client/mod.json) |
| make the panels or the view larger | `UI.scale`, `UI.zoom` | [Scale](../mods/scale/main.lua) |
| play a sound | `Client.sound`, with the WAV file as a `data` part with `"synced": false` | [the reference](modding-reference.md#client-scripts-functions) |
| silence or change a sound of the game, or a message | `Client.soundRule`, `Client.textRule` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| play a sound when the match is won or lost | `View.result`, `Client.sound` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| see the map's own walls out of sight | `UI.keepMapFeatures` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| keep something for the next match | `Client.save`, `Client.saved` | [the reference](modding-reference.md#client-scripts-functions) |
| change the light, the colours or the weather | No script: a `shader` part. The player must have mod shaders on | [Dusk](../mods/dusk/dusk.wgsl), [the reference](modding-reference.md#shaders) |

In a match mod:

| I want to | Use | See |
| --- | --- | --- |
| change a unit, weapon or map | No script: a `data` part with the changed file | [the manifest](../USER_GUIDE.md#making-a-mod) |
| raise the unit limit | No script: `options` in the manifest | [Choosing a unit limit](#choosing-a-unit-limit) |
| hold back a dead unit's number, or stop allies' jamming | No script: `options` in the manifest | [Rules in the manifest](#rules-in-the-manifest) |
| do something every second | `GameFrame` with `{subjects = {0}}` | the walkthrough |
| know when a unit is made, built or lost | `UnitCreated`, `UnitFinished`, `UnitDestroyed` | the walkthrough |
| give metal, energy or a unit | `Mod.send` | [the reference](modding-reference.md#match-scripts-changes) |
| keep a value during a match | `store` in the manifest, `Store.save` and `Store.load` | the walkthrough |
| let people choose a number for the match | `settings` in the manifest, and `Mod.setting` | the walkthrough |
| say who wins, and when the match ends | `MatchResult` | [who wins](modding-reference.md#who-wins) |
| make players allies or enemies | `Mod.send` | [the reference](modding-reference.md#match-scripts-changes) |
| do something when a player leaves, such as give their units away | `PlayerLeft` | [the reference](modding-reference.md#match-scripts-hooks) |
| change the damage of a hit | `DamageAmount` | below |
| change how much a player earns | `ResourceIncome` | [the reference](modding-reference.md#match-scripts-hooks) |
| say what a weapon may shoot at | `CanTarget` and `CanFire` | [TADR keys](../mods/tadr-keys/nottoair.lua) |
| say what may be built, where and when | `AllowBuild` | below |
| let shots pass through a unit, or end without going off | `ProjectileHit` | [the reference](modding-reference.md#the-causes-of-projectilehit) |
| turn, move or end a shot in the air | `ProjectileCreated` and `Mod.send` | [the reference](modding-reference.md#steering-a-shot) |
| change how fast a unit builds, repairs or heals | `WorkAmount` | [the reference](modding-reference.md#match-scripts-hooks) |
| steer what computer players build, and have them stockpile nuclear missiles | `AIBuildRating`, `AIBuilderLimit` and `AIStockpile` | [the reference](modding-reference.md#computer-players) |
| say what patrolling builders look for, whether guards follow, and whether idle units leave a building site | `AllowPatrolWork`, `AllowGuardMove`, `AllowSiteClearing` | [the reference](modding-reference.md#builders) |
| refuse an order, or a gift to another player | `AllowCommand` | [the reference](modding-reference.md#the-commands-of-allowcommand) |
| use a new key of my own in a unit's file | `data_keys` in the manifest, and `UnitDefs[type].custom` | [TADR keys](../mods/tadr-keys/mod.json) |

This script halves all damage to commanders of the Arm and the Core. Its manifest lists the hook `DamageAmount`, and no `sends` or `store`:

```lua
local types = {}
for _, name in ipairs({"ARMCOM", "CORCOM"}) do
  types[#types + 1] = Unit.findType(name) -- adds nothing when the game has no such unit
end

if #types > 0 then
  Mod.on("DamageAmount", function(unit, unitType, attacker, damageKind, amount)
    return amount // 2
  end, {subjects = types})
end
```

The filter matters. btm calls the function only for these two types, so the others cost no time. An empty list would mean every type, so the script checks for that.

This one lets each player have three units of the types whose files have the key `limited`, and no more. Its manifest lists the hook `AllowBuild`, and `limited` in `data_keys`:

```lua
Mod.on("AllowBuild", function(player, builder, unitType)
  local count = 0
  for _, unit in ipairs(Unit.all(player)) do
    if Unit.type(unit) == unitType then count = count + 1 end
  end
  return count < 3
end, {key = "limited"})
```

btm asks when the building would begin, so the player can still place it. When the answer is no, the builder says that it can't and goes on to its next order.

### Building over your own units

`"options": {"build_over_own_units": 1}` in the manifest lets a player place a building where only their own mobile units stand. The placement box is yellow there, and the units make room when the builder arrives. See [builders](modding-reference.md#builders).

### Choosing a unit limit

`"options": {"sizes": {"max_units": 1500}}` in the manifest lets each player have 1500 units, as [large-armies](../mods/examples/large-armies/manifest.json) does. The game's own limit is 250, and the highest a mod can set is 6553.

**Pick the lowest number your mod needs.** What makes a match slow is the units of all players together. A tick has 33 ms at normal speed, and on one fast PC it took:

| Units in the match | Time of a tick |
| ---: | ---: |
| 2,800, all fighting | about 27 ms |
| 5,600, all fighting | about 57 ms |
| 13,106, all marching | about 63 ms |

So plan for about 3,000 units in the whole match: 1500 each for two players, or 750 each for four. A match with more still plays, but slower than normal, and a slower computer reaches that point sooner. In a match between people, everyone's computer has to keep up.

A limit above 1638 also takes more memory, up to about 585 MiB at 6553.

### Rules in the manifest

Two rules of the game need no script:

```json
"requires": {"options": 1},
"options": {"unit_number_delay": 150, "no_allied_jamming": 1}
```

- `unit_number_delay` is for how many ticks (30 a second) the number of a dead unit stays unused, from 0 to 18000. The game gives the next new unit the lowest free number of its player, so without this a number can be taken again at once. When every free number is still held back, the new unit gets the one that has been free longest: the unit limit stays what it was.
- `no_allied_jamming`: with 1, an ally's radar or sonar jammer no longer hides anything from your radar and sonar. An enemy's still does, and your own never did.

Everyone in a match has the same numbers, as with all match mods. When two mods set one, the larger counts.

### Sharing code between scripts and mods

A library is a Lua file that doesn't run by itself. A script asks for it by name with `require`, and gets what the library returns. This one, `timers.lua`, calls a function some ticks later:

```lua
local timers, waiting = {}, {}

function timers.after(ticks, fn)
  waiting[#waiting + 1] = {at = Game.tick() + ticks, fn = fn}
end

-- to be called in each tick
function timers.run()
  local now = waiting
  waiting = {}
  for _, t in ipairs(now) do
    if t.at <= Game.tick() then t.fn() else waiting[#waiting + 1] = t end
  end
end

return timers
```

List it in the manifest's `parts` with `"library": true`:

```json
{"kind": "lua", "name": "main.lua", "digest": ""},
{"kind": "lua", "name": "timers.lua", "digest": "", "library": true}
```

The script then uses it:

```lua
local timers = require("timers.lua")

Mod.on("GameFrame", timers.run)
Mod.on("UnitFinished", function(unit, unitType, player)
  timers.after(300, function() pay(player) end)
end)
```

- To use a library of someone else, put its file in your mod's folder and list it like your own. Your mod keeps the version that it was made with, whatever other mods use.
- Each mod has its own copy of what a library keeps. Two mods with the same library don't see each other's values.
- Client scripts can use the libraries too. A client mod lists them with `"synced": false`.

## Testing a mod

**Look at the terminal.** Start btm from a terminal and watch it. A script's error is there, with the mod, the file and the line. An error while a match script loads leaves the mod out of that match, so look there first when a mod does nothing.

**Check first.** `--check-mods` finds a wrong manifest or a missing file. It doesn't run the scripts, so it finds no mistake in them.

**See a value.** In a client mod, `Client.log(text)` writes to the terminal. A match script has no such function yet. While you test, stop it with an error that has the value: `error("kills " .. n)`. The changes that this call sent are then lost, so take the line out again.

**Watch a match from a client mod.** Load a client mod beside your match mod, with `--client-mod`, and let it log what `View.players` or `View.units` say. It sees only what you see: another player's metal is 0 there.

**Look up a name.** A unit's name in `Unit.findType` is its `unitname`, such as `ARMCOM`, not the name that players see. When there is no such unit, you get `nil`.

**Without a window.** `--headless` plays a match from a script of keys and clicks, and writes pictures of it. It is good for trying the same thing again after each change. [playtest/README.md](../playtest/README.md) shows how, and `--scenario` starts it in a match with the units you want.

**With two players.** Do this before you give a match mod to others. One computer is enough, with two terminals and the same mod flags in both:

```sh
./btm-playtest --game /path/to/totala --host --lan --map "Painted Desert" --mod-set DIGEST
./btm-playtest --game /path/to/totala --join --mod-set DIGEST
```

The first prints a code, which the second asks for. Type `start` in the first when the second has joined. [multiplayer.md](multiplayer.md) has the rest. Fight for some minutes, so that all of your script runs.

## What makes a match go out of sync

In a match between people, each computer plays the whole match by itself. Only the players' orders go between them. So a match script must do exactly the same on every computer. When the computers don't agree, btm stops the match and says so. That is a *desync*.

btm keeps you from most of the causes:

- Everyone must have the same match mods, in the same order, with the same settings. btm refuses a player who doesn't, before the match starts.
- A match script can't ask for the time, for files, or for who is sitting at this computer. Those differ.
- `math.random` and the order of `pairs` are the same for everyone.

What is left to you:

- **Keep what you remember in the store**, not in a variable. btm compares the stores more often than the variables, so it finds a difference sooner.
- **Send only changes that you understand.** The ones with an example in the reference are safe. Many of the others are btm's own.
- **Don't do too much.** A function that takes too long is stopped. It is stopped at the same point for everyone, but your mod then misses that call. When the time went into heavy `string` or `table` work, btm can drop the whole mod for the rest of the match.

A client mod can't cause a desync, because it can only do what its player could.

If it happens, each computer has written a folder `desync-...`. [multiplayer.md](multiplayer.md#if-something-goes-wrong) says where. First take your mod out and see whether it still happens.

## What isn't possible yet

These are ideas with an open issue. None is promised.

| Not possible yet | Issue |
| --- | --- |
| Messages between a client script and a match script, such as a button that changes the match, or a client script that reads the match script's store | [#289](https://github.com/ozgb/btm/issues/289) |
| Reading everything about a unit in a match script. Today there are only the functions of the reference | [#426](https://github.com/ozgb/btm/issues/426) |
| Moving, healing, destroying or ordering a certain unit from a match script, and sending changes by name | [#427](https://github.com/ozgb/btm/issues/427) |
| Watching the changes that btm itself makes, beyond the hooks | [#21](https://github.com/ozgb/btm/issues/21) |
| Giving one unit other numbers than the rest of its type | [#429](https://github.com/ozgb/btm/issues/429) |
| Client scripts in the menus | [#289](https://github.com/ozgb/btm/issues/289) |
| Changing how the game draws a thing | [#336](https://github.com/ozgb/btm/issues/336) |
| Sharing Lua files between mods, and reading files in a match script | [#431](https://github.com/ozgb/btm/issues/431) |
| Saving a match and going back to it | [#432](https://github.com/ozgb/btm/issues/432) |
| More than three weapons on a unit | [#433](https://github.com/ozgb/btm/issues/433) |
| Loading a mod straight from its folder, and seeing its errors in the game | [#434](https://github.com/ozgb/btm/issues/434) |
| Replacing one of btm's modules | [#11](https://github.com/ozgb/btm/issues/11) |
| Player colours other than the game's ten | [#421](https://github.com/ozgb/btm/pull/421) |
| Effects such as smoke and light from a client mod | [#405](https://github.com/ozgb/btm/pull/405) |
