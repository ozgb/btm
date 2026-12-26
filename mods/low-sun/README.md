# Low Sun

A client mod with one shader (`specs/client-lua.md`, sections 4.12 and 4.16) that lights the world from a low sun. Slopes, buildings
and units are bright on the side that faces it and dark on the other, and hills throw long, soft shadows. Shots, flames, explosions
and the ground that they light up keep their own light, and the panels and the menus stay as they are.

| Setting | Default | What it is |
| --- | --- | --- |
| `strength` | 80 | how much of the light, 0 to 100 |
| `direction` | 300 | where the sun stands: 0 is up the screen, 90 to the right, 180 down and 270 to the left |
| `height` | 32 | how high it stands, 10 to 80 degrees |
| `shadows` | 80 | how dark the hills' shadows are, 0 to 100 |
| `outlines` | off | a dark line around each unit |

All can be changed during a match in the mod menu (F10).

It needs btm started with `--gpu-renderer` and `--mod-shaders`, and version 1.1 of what shaders can read, which came after btm 0.4.0.
Without them the world looks as it does without the mod.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/low-sun

To try a change to the shader, load the folder itself, with `--mod-dir mods/low-sun` in place of these two flags: the shader
starts anew each time its file is saved.

A setting is given as `--client-setting D:direction=90`. After a change to the shader, run the tool with `--fix` before STORE,
which corrects the digest in `mod.json`.
