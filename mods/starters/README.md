# Starter mods

Two small mods to copy and change. The [mod guide](../../docs/modding.md) explains them.

| Folder | Kind | What it does |
| --- | --- | --- |
| [client](client/main.lua) (Ranges) | client mod | Draws the weapon ranges of the selected units. Q shows and hides them |
| [match](match/main.lua) (Payday) | match mod | Pays each player metal every ten seconds, and more for the units of other players they destroyed |

1. Copy the folder and give the copy a name of its own.
2. Change `name` in `mod.json`, and what you like in `main.lua`.
3. Start btm with `--mod-dir FOLDER`, for either kind. After a change to a file, the client mod starts again by itself while you play alone, and Ctrl+F12 starts the match again with the match mod.

To give a mod to others, [put it in the mod store](../../docs/modding.md#5-put-it-in-the-mod-store).

There is no starter for a mod with both a client and a match script. The client script can show [what the match script knows](../../docs/modding.md#showing-what-a-match-script-knows), but it can't tell it anything yet ([#289](https://github.com/ozgb/btm/issues/289)).

Their settings:

| Mod | Setting | Default | What it does |
| --- | --- | --- | --- |
| Ranges | `key` | q | The key: q, j or y, which the game doesn't use |
| Ranges | `shown` | on | Whether the ranges are shown at the start |
| Ranges | `color` | 255 | The colour, by its number in the game's palette |
| Payday | `pay` | 50 | The metal of a payday |
| Payday | `bonus` | 25 | The metal added for each unit destroyed since the last one |
| Payday | `seconds` | 10 | The time between paydays, at normal speed |
