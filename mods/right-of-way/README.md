# Right of Way

A match mod that lets the units of a player get past each other. It has no script: it sets the option `pass_own_units`
(`specs/movement.md`, "Units that get past each other").

In the game a unit that has stopped gives way to nobody. Two columns that meet in a narrow road stay there, a group that is
sent into a full base stands at its edge, and a unit whose spot is taken goes on trying for the rest of the match. With this
mod:

- your units that come towards each other and are stuck drive through each other;
- a unit near its goal that finds an idle unit in its way takes that one's place, and the idle one drives on to the goal;
- a unit whose spot is taken by a friend takes a free place beside it, and its move order ends;
- a unit that has come within six cells of its goal and finds no way on for some ten seconds stays there, and its move order
  ends;
- a unit that is stopped at a corner slides along it;
- a unit for which no way is found, because friends stand in the road, keeps the way it had.

What to expect:

- Units of one group often end on each other's places in the formation.
- While they drive through each other, two units are drawn in one place for a moment.
- Only your own units give way. Allies, enemies, buildings, wrecks and the ground block as ever, and aircraft fly as ever.
- A unit on hold position is never asked to make room.
- A unit that was asked to make room obeys a new order, Stop included, at once.
- An idle unit that closes a narrow road far from the goal still closes it: the search for a way takes units that have stood
  for a second for walls.
- Changing places and settling beside a taken spot are only for a move order with no order queued behind it. Attack, patrol,
  guard and build orders go on as they did, but their units too drive through others that come towards them.
- It applies to every player's units, computers' included.

To play it, give every player of the match the mod, as with any mod that changes the match: put it in a mod store and name
the digest that the tool prints in `--mod-set`:

    python3 -I tools/mod_store.py STORE mods/right-of-way

or load the folder with `--mod-dir mods/right-of-way`. A mod of your own can set the option too: see
[rules in the manifest](../../docs/modding.md#rules-in-the-manifest).
