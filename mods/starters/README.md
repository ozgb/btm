# Starter mods

Two small mods to copy and change. The [mod guide](../../docs/modding.md) explains them.

| Folder | Flag | What it does |
| --- | --- | --- |
| [client](client/main.lua) (Ranges) | `--client-mod` | Draws the weapon ranges of the selected units. Q shows and hides them |
| [match](match/main.lua) (Payday) | `--mod-set` | Pays each player metal every ten seconds, and more for the units of other players they destroyed |

1. Copy the folder and give the copy a name of its own.
2. Change `name` in `mod.json`, and what you like in `main.lua`.
3. Run `python3 -I tools/mod_store.py --fix STORE FOLDER` in btm's source, with your [mod store](../../USER_GUIDE.md#the-mod-store) and the copy. It prints the mod's digest.
4. Start btm with the flag of the table and the digest: `--client-mod DIGEST` or `--mod-set DIGEST`.

Do steps 3 and 4 again after each change, because the digest changes too.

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
