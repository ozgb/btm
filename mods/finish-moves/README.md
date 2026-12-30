# Finish Moves

A match mod (`specs/mods.md`, section 4.18) that ends a move order which can no longer be finished, because friends stand
where the unit was sent.

A move is to one cell, and a unit that has stopped gives way to nobody. When friends stand on that cell or all round it,
the game's order stays for the rest of the match: every second or two the unit looks for a way there and finds none. With
this mod the order ends once the unit has stood still close to its goal for a while, and the unit is idle again.

| Setting | Default | What it is |
| --- | --- | --- |
| `reach` | 6 | how close to the goal the unit must stand, in cells of 16 pixels, 1 to 32 |
| `patience` | 300 | how long it must have stood there, in ticks (30 a second), 30 to 900. With less than 300 some moves end that the unit would still have finished |

It ends only the move on the ground or water (`Move_Ground`), and only when no order is queued behind it: with one, the
game goes on to it by itself. Attack, patrol, guard, build and aircraft orders are left alone, and so is a unit that
stands farther off, such as one whose goal it can't reach at all. A unit that is stunned or held up near its goal for that
long loses its move order too. It applies to every player's units, computers' included.

It doesn't find better ways: a unit ends up about as close to its goal as without the mod, and armies that meet in a narrow
pass block each other as before.

To play it, give every player of the match the mod, as with any mod that changes the match: put it in a mod store and name
the digest that the tool prints in `--mod-set`:

    python3 -I tools/mod_store.py STORE mods/finish-moves

or load the folder with `--mod-dir mods/finish-moves`.
