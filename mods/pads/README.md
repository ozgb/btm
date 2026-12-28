# Pads

An example match mod. There are two pads on the map, shown as circles. A unit that stands on one for a second is moved to the other one, and its owner pays energy for it.

- The mod only moves a unit when the other pad is empty and its owner has the energy.
- After a trip both pads rest for some seconds.
- A unit loses its orders when it is moved. It isn't moved back until it has left the pad and come again.
- Aircraft in the air aren't moved, and neither is what was built on a pad.

Every player needs the mod: load it with `--mod-set`, as [Loading a mod](../../USER_GUIDE.md#loading-a-mod) shows.

| Setting | Default | What it does |
| --- | --- | --- |
| `first_x`, `first_z` | 25, 30 | The place of the first pad, in hundredths of the map's width and height |
| `second_x`, `second_z` | 75, 70 | The place of the second pad |
| `price` | 500 | The energy for one trip |
| `rest` | 10 | How many seconds both pads rest after a trip, at normal speed |

Choose places on open ground for the map you play. The mod doesn't look for a free place, so a pad can be in a lake or among trees.

## How it works

`main.lua` is the match script. It sends its changes by name with `Mod.change`, from one line each:

```lua
Mod.change("UNITS_SET_POSITION", {unit = unit, pos = {x, height, z}, mode = 1})
```

`mod.json` lists the same names in `sends`. The [mod reference](../../docs/modding-reference.md#match-scripts-changes) has all the changes. `draw.lua` draws the circles, and runs on each player's own computer.
