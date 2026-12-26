# Glow

A client mod with five shaders (`specs/client-lua.md`, sections 4.12 and 4.16) that puts light around shots, explosions,
flames, nano particles and the brightest places of units. It shows how a look is made in several steps, with pictures of the
mod's own that one shader draws and the next reads. The panels and the menus stay as they are.

| Step | File | Reads | Draws into |
| --- | --- | --- | --- |
| 1 | `bright.wgsl` | the world | `near`, half as wide and high as the world in the view: what gives light |
| 2 | `mid.wgsl` | `near` | `mid`, an eighth: the light, spread a little |
| 3 | `far.wgsl` | `mid` | `far`, a thirty-second: the light, spread far |
| 4 | `halo.wgsl` | `near`, `mid`, `far` | `halo`, a quarter: the three together, smoothed |
| 5 | `glow.wgsl` | the world, `halo` | the world |

A blur in small pictures needs few reads, so that this costs far less than one shader that reads the world as far around. The pictures go by
the world's pixels and not by the screen's, so the light reaches as far at every scale.

| Setting | Default | What it is |
| --- | --- | --- |
| `strength` | 50 | how strong the light is, 0 to 100 |
| `threshold` | 75 | how bright a place of a unit must be to give light, 0 to 99 |

Both can be changed during a match in the mod menu (F10).

It needs btm started with `--gpu-renderer` and `--mod-shaders`, and version 1.3 of what shaders can do, which came after btm 0.4.0.
Without the flags the world looks as it does without the mod. An older btm refuses the mod.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/glow

To try a change to a shader, load the folder itself, with `--mod-dir mods/glow` in place of these two flags: the shaders
start anew each time one of the files is saved.

A setting is given as `--client-setting D:strength=80`. After a change to a file, run the tool with `--fix` before STORE,
which corrects the digests in `mod.json`.
