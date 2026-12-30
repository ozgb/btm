# Making mods

This guide is for people who know a little Lua and want to change btm. You need a btm release, Total Annihilation's files, Python 3 and a text editor.

- [Client mod or match mod?](#client-mod-or-match-mod)
- [Start from a starter mod](#start-from-a-starter-mod)
- [Walkthrough: your first match mod](#walkthrough-your-first-match-mod)
- [I want to...](#i-want-to)
- [Showing what a match script knows](#showing-what-a-match-script-knows)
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

The mod pays each player metal every ten seconds, and more for the units of other players they destroyed. An ally's units count too, to keep the script short. `Read.player(by, "allied")[owner]` would tell them apart.

### 1. Make the folder and the manifest

Make an empty folder, `payday`. Put a file `mod.json` in it:

```json
{
  "format": 1,
  "name": "Payday",
  "version": "0.1",
  "requires": {"hooks": 1, "lua": 1},
  "parts": [
    {"kind": "lua", "name": "main.lua"}
  ],
  "hooks": [
    {"hook": "UnitDestroyed", "part": "main.lua"},
    {"hook": "GameFrame", "part": "main.lua"}
  ],
  "sends": ["ECONOMY_INCOME"],
  "store": 1024,
  "settings": [
    {"name": "pay", "type": "int", "default": 50, "min": 0, "max": 1000},
    {"name": "bonus", "type": "int", "default": 25, "min": 0, "max": 1000},
    {"name": "seconds", "type": "int", "default": 10, "min": 1, "max": 600}
  ]
}
```

- `parts` names the script.
- `hooks` lists the moments that btm calls the script at. A hook that isn't listed here can't be used.
- `sends` lists the changes that the script may make, by name. The [reference](modding-reference.md#match-scripts-changes) has them all.
- `store` is how many bytes the script may keep during a match.
- `settings` are the numbers that people can choose.

### 2. Write the script

Put a file `main.lua` beside it:

```lua
-- Payday: every few seconds each player is paid metal, and more for the units of others they destroyed since the last payday.

-- The settings of mod.json, by their place in its list.
local PAY, BONUS, SECONDS = Mod.setting(1), Mod.setting(2), Mod.setting(3)

local TICKS = 30        -- ticks in a second at normal speed
local DAMAGE = 1        -- the kill type of a unit that was shot or blown up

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
      Mod.change("ECONOMY_INCOME", {player = player, metal = PAY + BONUS * (kills[player] or 0)})
    end
  end
  Store.save({})
end, {subjects = {0}})
```

- The script runs once when a match loads. It only tells btm which functions to call, with `Mod.on`.
- A script can't change the match directly. It asks for a change with `Mod.change`, by its name and a table of its fields, and btm makes it after the function has ended.
- What the script must remember goes in the store, with `Store.save` and `Store.load`.

### 3. Check it and play

Run these in the folder that btm is in:

```sh
./btm-playtest --check-mods --mod-dir path/to/payday
./btm-playtest --game /path/to/totala --mod-dir path/to/payday
```

The first command says whether the mod can be loaded. The second starts the game. Begin a skirmish and build something, because a full store can't take more metal. Every ten seconds your metal goes up by 50.

To try other numbers, name the mod by its place in the set, from 1:

```sh
./btm-playtest --game /path/to/totala --mod-dir path/to/payday --mod-setting 1:pay=500 --mod-setting 1:seconds=2
```

### 4. Change it

Leave the game open, and change a file. A line on the screen says that the mod has changed. Press **Ctrl+F12**: the match starts again from its beginning, with the new files.

A client mod is even quicker: its scripts start again by themselves in the match that runs, as soon as you save a file.

### 5. Put it in the mod store

When the mod is ready for others, put it in the [mod store](../USER_GUIDE.md#the-mod-store). The tool for that is in btm's source: download "Source code" from the page of [your release](https://github.com/ozgb/btm/releases), unpack it, and open a terminal in that folder. On Windows, Python's command may be `py` or `python` instead of `python3`.

On Linux:

```sh
python3 -I tools/mod_store.py --fix ~/.local/share/btm/store payday
```

On Windows, in PowerShell:

```powershell
python3 -I tools/mod_store.py --fix "$env:LOCALAPPDATA\btm\store" payday
```

On macOS the store is `~/Library/Application\ Support/btm/store`.

The tool prints the mod's digest, 64 letters and numbers. btm knows the mod by it. Use it in place of `DIGEST`:

```sh
./btm-playtest --game /path/to/totala --mod-set DIGEST
```

After each change to a file, run the tool again. **The digest changes too**, so use the new one.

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
| show what the mod's match script keeps | `Store.load` | [below](#showing-what-a-match-script-knows) |
| play a sound | `Client.sound`, with the WAV file as a `data` part with `"synced": false` | [the reference](modding-reference.md#client-scripts-functions) |
| silence or change a sound of the game, or a message | `Client.soundRule`, `Client.textRule` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| write a line in the chat, or answer one | `Client.message`, `Client.on("chat", ...)` | [the reference](modding-reference.md#lines-in-the-chat) |
| play a sound when the match is won or lost | `View.result`, `Client.sound` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| see the map's own walls out of sight | `UI.keepMapFeatures` | [the reference](modding-reference.md#sounds-messages-and-walls-of-the-game) |
| keep the selected units' panel open when a commander dies | `UI.keepPanel` | [Keep Panel](../mods/keep-panel/main.lua) |
| keep something for the next match | `Client.save`, `Client.saved` | [the reference](modding-reference.md#client-scripts-functions) |
| move, turn, tint or hide a unit or a tree on the screen, or let it sway | `Look`. The player must have the GPU renderer on | [Breeze](../mods/breeze/main.lua), [the reference](modding-reference.md#looks-of-units-and-features) |
| change the light, the colours or the weather | No script: a `shader` part. The player must have mod shaders on | [Dusk](../mods/dusk/dusk.wgsl), [Low Sun](../mods/low-sun/sun.wgsl), [the reference](modding-reference.md#shaders) |
| draw many small things on the world, such as tracks, sparks or rings | `Shader.rows` or `Shader.send`, and a `shader` part that draws shapes. The player must have mod shaders on | [Sparks](../mods/sparks/main.lua), [the reference](modding-reference.md#shaders) |
| make a look in several steps, such as a glow or a blur, or have a shader remember something | `pictures` in the manifest, and `shader` parts with `into` and `reads`. The player must have mod shaders on | [Glow](../mods/glow/mod.json), [the reference](modding-reference.md#shaders) |

In a match mod:

| I want to | Use | See |
| --- | --- | --- |
| change a unit, weapon or map | No script: a `data` part with the changed file | [the manifest](../USER_GUIDE.md#making-a-mod) |
| raise the unit limit | No script: `options` in the manifest | [Choosing a unit limit](#choosing-a-unit-limit) |
| hold back a dead unit's number, or stop allies' jamming | No script: `options` in the manifest | [Rules in the manifest](#rules-in-the-manifest) |
| do something every second | `GameFrame` with `{subjects = {0}}` | the walkthrough |
| know something about a unit, a type, a player or the map | `Read`, by the [name of the field](modding-reference.md#match-scripts-fields) | below |
| find the units near a place | `Read.cell` and `Read.unit`, with the game's own unit grid | [near-units](../mods/examples/near-units/main.lua) |
| know when a unit is made, built or lost | `UnitCreated`, `UnitFinished`, `UnitDestroyed` | the walkthrough |
| give metal, energy or a unit | `Mod.change` with `ECONOMY_INCOME` or `UNITS_CREATE` | [the reference](modding-reference.md#match-scripts-changes) |
| make a player pay for something | `Player.energy` or `Player.metal` to see whether they can, and `Mod.change` with `ECONOMY_REQUEST` | [Pads](../mods/pads/main.lua) |
| move, heal, destroy or order a unit | `Mod.change` with `UNITS_SET_POSITION`, `UNITS_SET_HEALTH`, `UNITS_KILL` or `ORDERS_COMMAND` | [Pads](../mods/pads/main.lua) |
| keep a value during a match | `store` in the manifest, `Store.save` and `Store.load` | the walkthrough |
| let people choose a number for the match | `settings` in the manifest, and `Mod.setting` | the walkthrough |
| say who wins, and when the match ends | `MatchResult` | [who wins](modding-reference.md#who-wins) |
| make players allies or enemies | `Mod.change` with `PLAYERS_SET_ALLIED` | [the reference](modding-reference.md#match-scripts-changes) |
| show a player units under water and past jammers, for example one who is out and watches | `Mod.change` with `LOS_RADAR_SET_FULL_SENSORS` | [the reference](modding-reference.md#match-scripts-changes) |
| show a player cloaked units as their owner sees them | `Mod.change` with `LOS_RADAR_SET_SEE_CLOAKED` | [the reference](modding-reference.md#match-scripts-changes) |
| do something when a player leaves, such as give their units away | `PlayerLeft` | [the reference](modding-reference.md#match-scripts-hooks) |
| change the damage of a hit | `DamageAmount` | below |
| change how much a player earns | `ResourceIncome` | [the reference](modding-reference.md#match-scripts-hooks) |
| say what a weapon may shoot at | `CanTarget` and `CanFire` | [TADR keys](../mods/tadr-keys/nottoair.lua) |
| say what may be built, where and when | `AllowBuild` | below |
| let shots pass through a unit, or end without going off | `ProjectileHit` | [the reference](modding-reference.md#the-causes-of-projectilehit) |
| turn, move or end a shot in the air | `ProjectileCreated` and `Mod.send` | [the reference](modding-reference.md#steering-a-shot) |
| change how fast a unit builds, repairs or heals | `WorkAmount` | [the reference](modding-reference.md#match-scripts-hooks) |
| steer what computer players build, and have them stockpile nuclear missiles | `AIBuildRating`, `AIBuilderLimit` and `AIStockpile` | [the reference](modding-reference.md#computer-players) |
| add an AI that a computer player of the match can be given, beside the game's and other mods' | `computers` in the manifest, and `ComputerTurn` | [Adding an AI](#adding-an-ai), [Rivals](../mods/examples/rivals/main.lua) |
| play for every computer player in the game's place | `AllowComputerPlay`, and `Mod.change` with `ORDERS_COMMAND` | [the reference](modding-reference.md#computer-players) |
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

Reading by name needs no hook. Each function of `Read` takes a number and then the names of the [fields](modding-reference.md#match-scripts-fields) you want:

```lua
local speed, unitType, owner = Read.unit(unit, "speed", "type", "owner") -- speed is nil for a building
local fastest = Read.unitType(unitType, "maxSpeed")
local income = Read.player(owner, "metalIncome")
```

To look at every unit, ask once for all of them. It is about twice as fast as one call for each:

```lua
local units, xs, zs = Read.units({"x", "z"})
for i = 1, #units do
  -- units[i] is at xs[i], zs[i]
end
```

### Adding an AI

A mod can bring AIs of its own, and a match gives each computer player to one of them or to the game's. So the AIs of several mods can play in one match. List yours in the manifest, up to 16, with a `name` for the match and a `title` for people:

```json
"hooks": [{"hook": "ComputerTurn", "part": "main.lua"}],
"computers": [
  {"name": "easy", "title": "Easy"},
  {"name": "hard", "title": "Hard"}
],
"sends": ["ORDERS_COMMAND"]
```

An AI can also have a `player`, the name its players have in the match in the place of "Arm" or "Core", and a `color`, six hex digits, which a lobby starts its seat with: `{"name": "hard", "title": "Hard", "player": "Rex", "color": "D4FF1E"}`. btm 0.5.3 doesn't know these two and refuses a mod that has them.

btm calls the function of `ComputerTurn` once a tick for each player that the match gave to one of your AIs, and never for another. It gets the player and the place of the AI in the list, from 0. This AI sends each unit that has nothing to do to a unit of another player, and the hard one looks six times as often:

```lua
local MOVE = 26 -- on the ground, from the order type table of specs/orders.md

Mod.on("ComputerTurn", function(player, index)
  local every = index == 0 and 180 or 30
  if Game.tick() % every ~= player then return end -- not each player in the same tick
  local target
  for _, unit in ipairs(Unit.all()) do
    if Unit.player(unit) ~= player then target = unit end
  end
  if not target then return end
  local x, y, z = Unit.position(target)
  for _, unit in ipairs(Unit.all(player)) do
    local order = Read.order(unit, 1, "name")
    if Read.unit(unit, "speed") and (not order or order == "Standby") then
      Mod.change("ORDERS_COMMAND", {unit = unit, type = MOVE, queue = false, pos = {x, y, z}})
    end
  end
end)
```

[Rivals](../mods/examples/rivals/main.lua) is a whole one, with two AIs that build and attack.

Start a match against one with [`--ai` and `--computers`](../USER_GUIDE.md#matches-between-people), a value for each seat: `-` for the game's AI, or the mod's place in the list of mods and the AI's name. This is you against both AIs of Rivals and the game's:

```sh
./btm-playtest --game /path/to/totala --mod-dir mods/examples/rivals --host --lan --auto-start \
  --map "Painted Desert" --players 4 --ai 1,2,3 --computers -,1:settler,1:raider,-
```

In a scenario file the line `player1.computer 1 raider` does it. btm's own menus and battle room can't choose an AI yet: there the game's plays.

- The game gives such a player's units no orders at all. They only shoot at what comes near and fight back, as a person's do.
- The orders can't tell what a unit can't do: see the [order type table](../specs/orders.md) for what each needs.
- A script that stops with an error loses that turn. When btm drops the mod, as for a script that never ends, the game's AI plays on for its players.
- Keep it light: look at the units once a second and not in every tick. An AI that needs more can be a [WebAssembly module](../specs/hooks.md) that answers `ComputerTurn`.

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

Three rules of the game need no script. These are two of them:

```json
"requires": {"options": 1},
"options": {"unit_number_delay": 150, "no_allied_jamming": 1}
```

- `unit_number_delay` is for how many ticks (30 a second) the number of a dead unit stays unused, from 0 to 18000. The game gives the next new unit the lowest free number of its player, so without this a number can be taken again at once. When every free number is still held back, the new unit gets the one that has been free longest: the unit limit stays what it was.
- `no_allied_jamming`: with 1, an ally's radar or sonar jammer no longer hides anything from your radar and sonar. An enemy's still does, and your own never did.

The third is `"options": {"pass_own_units": 1}`, as [Right of Way](../mods/right-of-way/README.md) has it: a player's own units get past each other. Units that meet head on in a narrow road drive through each other, an idle unit near a goal changes places with the one that comes, and a unit whose spot is taken settles beside it. Buildings, wrecks and the units of allies and enemies block as ever. See the [spec](../specs/movement.md) for the exact rules.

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

## Showing what a match script knows

A match mod can have a client script too, as a part with `"synced": false`. Everyone who plays the match gets both. The client script can read the store that the match script writes, and so show it on the screen. It can't write it.

This one shows how many units you destroyed since the last payday of the walkthrough. Save it as `panel.lua` in the folder `payday`:

```lua
local kills, seen = {}, -1

Client.on("frame", function()
  if Client.tick() == seen then return end -- there can be more pictures than ticks
  seen = Client.tick()
  kills = Store.load() or {}
end)

Client.on("drawscreen", function()
  Draw.text(UI.state().screenW - 160, 60, "Destroyed: " .. (kills[View.player()] or 0), 255)
end)
```

Then add it to the `parts` in `mod.json`, and start btm again:

```json
{"kind": "lua", "name": "panel.lua", "synced": false}
```

- A client script reads the store of its own mod only. In a mod that you load with `--client-mod` there is none, and `Store.load` gives `nil`.
- **The store holds no secrets.** Every computer in the match has the whole store. This script shows you your own number, but one that shows the others' is as easy to write.
- To send something the other way, from a client script to a match script, isn't possible yet.

## Testing a mod

**Load it from its folder.** `--mod-dir FOLDER` loads a mod of either kind, with no store and no digests. It can be repeated, and goes together with `--mod-set` and `--client-mod`. While you play alone, client scripts and shaders start again when you save a file, and **Ctrl+F12** starts the match again with the match scripts as they are now.

**Look at the screen and the terminal.** A script's error is on the screen for a while, with the mod, the file and the line. It is in the terminal too, the one that you started btm from. An error that comes again and again is told only the first time. An error while a match script loads leaves the mod out of that match, so look there first when a mod does nothing.

**Check first.** `--check-mods` finds a wrong manifest or a missing file. It doesn't run the scripts, so it finds no mistake in them.

**See a value.** `Client.log(text)` in a client mod and `Mod.log(text)` in a match mod write to the terminal: `Mod.log("kills " .. n)`. `Mod.log` adds the tick. Everyone in a match has the lines of its match mods, so take them out again when you are done.

**See what changes.** `--log-changes` writes a line in the terminal for each change of the match: the tick, the change by name, who sent it, the number of the unit, and `applied` or `refused`, which is what `Mod.outcome` gives. When a `Mod.send` seems to do nothing, look for your mod's name there.

**See what it costs.** **Ctrl+F11** in a match shows what each mod costs. For client scripts it is the time in a frame. For match scripts it is the steps in a tick, and each Lua instruction takes one step or more: a call may take at most 110000000. `--mod-costs` shows it from the start, and writes the average and the most in the terminal when a match ends.

**Watch a match from a client mod.** Load a client mod beside your match mod, with `--client-mod`, and let it log what `View.players` or `View.units` say. It sees only what you see: another player's metal is 0 there.

**Look up a name.** A unit's name in `Unit.findType` is its `unitname`, such as `ARMCOM`, not the name that players see. When there is no such unit, you get `nil`.

**Without a window.** `--headless` plays a match from a script of keys and clicks, and writes pictures of it. It is good for trying the same thing again after each change. [playtest/README.md](../playtest/README.md) shows how, and `--scenario` starts it in a match with the units you want. The program ends with the exit code 1 when a script raised an error, so a test can tell.

**With two players.** Do this before you give a match mod to others. One computer is enough, with two terminals and the same mod flags in both:

```sh
./btm-playtest --game /path/to/totala --host --lan --map "Painted Desert" --mod-set DIGEST
./btm-playtest --game /path/to/totala --join --mod-set DIGEST
```

`--mod-dir` works here too, when both have the same files. A folder is then read once, when the room opens, and not again during the match.

The first prints a code, which the second asks for. Type `start` in the first when the second has joined. [multiplayer.md](multiplayer.md) has the rest. Fight for some minutes, so that all of your script runs.

## What makes a match go out of sync

In a match between people, each computer plays the whole match by itself. Only the players' orders go between them. So a match script must do exactly the same on every computer. When the computers don't agree, btm stops the match and says so. That is a *desync*.

btm keeps you from most of the causes:

- Everyone must have the same match mods, in the same order, with the same settings. btm refuses a player who doesn't, before the match starts.
- A match script can't ask for the time, for files, or for who is sitting at this computer. Those differ.
- `math.random` and the order of `pairs` are the same for everyone.

What is left to you:

- **Keep what you remember in the store**, not in a variable. btm compares the stores more often than the variables, so it finds a difference sooner.
- **Send only changes that you understand.** The ones in the reference's first table are safe. Many of the others are btm's own.
- **Don't do too much.** A function that takes too long is stopped. It is stopped at the same point for everyone, but your mod then misses that call. When the time went into heavy `string` or `table` work, btm can drop the whole mod for the rest of the match.

A client mod can't cause a desync, because it can only do what its player could.

If it happens, each computer has written a folder `desync-...`. [multiplayer.md](multiplayer.md#if-something-goes-wrong) says where. First take your mod out and see whether it still happens.

## What isn't possible yet

These are ideas with an open issue. None is promised.

| Not possible yet | Issue |
| --- | --- |
| Messages from a client script to a match script, such as a button that changes the match | [#289](https://github.com/ozgb/btm/issues/289) |
| Watching the changes that btm itself makes, beyond the hooks | [#21](https://github.com/ozgb/btm/issues/21) |
| Giving one unit other numbers than the rest of its type | [#429](https://github.com/ozgb/btm/issues/429) |
| Client scripts in the menus | [#289](https://github.com/ozgb/btm/issues/289) |
| Changing how the game draws a thing | [#336](https://github.com/ozgb/btm/issues/336) |
| Sharing Lua files between mods, and reading files in a match script | [#431](https://github.com/ozgb/btm/issues/431) |
| Saving a match and going back to it | [#432](https://github.com/ozgb/btm/issues/432) |
| More than three weapons on a unit | [#433](https://github.com/ozgb/btm/issues/433) |
| Replacing one of btm's modules | [#11](https://github.com/ozgb/btm/issues/11) |
| Player colours other than the game's ten | [#421](https://github.com/ozgb/btm/pull/421) |
| Effects such as smoke and light from a client mod | [#405](https://github.com/ozgb/btm/pull/405) |
