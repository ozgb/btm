# ProTA

Plays ProTA 4.8 on btm. ProTA is a data archive and a changed game program. The archive becomes a mod of
data files, made on your machine from your own copy; this folder is a second mod with the program's rules, as Lua. No ProTA file is in
this repository.

    mods/prota/install.sh ProTA4.8.zip STORE

puts both in the mod store `STORE` and prints the flags to play with, `--mod-store STORE --mod-set DATA,RULES`, for `btm-playtest` and
`core play` (builds with the `mods` feature). Every player who installs the same archive gets the same digests.

| File | What it is |
| --- | --- |
| `install.sh` | imports the archive with the names ProTA's program reads (`weaponp` as `weapons`, and so on), and this folder |
| `mod.json` | the manifest of the rules, naming each script by its SHA-256 digest |
| `workingfire.lua` | on `WeaponSlotsForOrder`: units fire while they build, assist, repair, reclaim or capture (ProTA 4.6) |
| `aiincome.lua` | on `ResourceIncome`: computer players' income is 0.5, 1 and 4 times at easy, medium and hard (ProTA 4.8) |

The rules are stated in `specs/mods.md`, section 4.18. A change to a script changes its digest, which `mod.json` must then name:
`core/tests/prota.rs` checks it.

## What is missing

| ProTA's program | State |
| --- | --- |
| 1500 units a player | needs the `sizes` option (PR #345); btm's limit stands |
| computer players: nukes and antinukes, no endless stockpiles, switching off what drains energy, 10 builders before repair patrol | needs hooks in the ai module |
| megamap, clock and weather, metal and wreck snap, build previews, extra buttons and hotkeys | needs unsynced Lua (#289) and presentation hooks (#336) |
| builders that make way for a build order, and stay put after guarding a factory | needs order hooks |
| neutral features drawn outside the line of sight; sounds and the scoreboard corrected | needs presentation hooks (#336) |
| battle-room commands and buttons | btm has a lobby of its own |

The cloakable fusion plants, the factories' stances, the rotated Berthas and the amphibious tanks need nothing here: ProTA's data does
them.
