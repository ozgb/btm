# Player colours

A client mod (`specs/client-lua.md`, section 4.12) that shows players in colours the game doesn't have.

The settings are in the mod menu, F10, and change while you play:

| Setting | What it does | Default |
| --- | --- | --- |
| `player1` to `player10` | the colour of the player in that slot: `game` for its own, one of the names below, or `custom` | `game` |
| `custom_red`, `custom_green`, `custom_blue` | the colour that `custom` stands for, 0 to 255 each | 255 |

| Name | Colour | Name | Colour |
| --- | --- | --- | --- |
| `volt` | #D4FF1E | `cyan` | #00DCFF |
| `orange` | #FF8000 | `brown` | #8B4513 |
| `pink` | #FF69B4 | `olive` | #808000 |
| `teal` | #00C8B4 | `lavender` | #C8AAFF |
| `lime` | #AAFF00 | `peach` | #FFBE96 |
| `magenta` | #DC00C8 | `crimson` | #960028 |
| | | `pine` | #005A46 |

Only your own screen changes: the other players see the colours they have set, and the match is the same.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/player-colors

A setting is given as `--client-setting D:player1=volt`. After a change to the script, run the tool
with `--fix` before STORE, which corrects the digest in `mod.json`.

## Colours that every player sees

The host of a match started with `--host --map` can give them with no mod at all: `--player-colors D4FF1E,-,FF8000`. This mod wins over them on your
own screen, and `game` brings the host's colour back.

A mod of the set can do the same for everyone: give its settings the scope `synced`, and keep the script unsynced. Every
machine then runs the script with the same values. The one function it needs is `Draw.playerColor(player, red, green, blue)`.
