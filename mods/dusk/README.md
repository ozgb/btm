# Dusk

A client mod with one shader (`specs/client-lua.md`, sections 4.12 and 4.16) that gives the world a low evening light, with
mist over low ground and glints on the water. The panels and the menus stay as they are.

| Setting | Default | What it is |
| --- | --- | --- |
| `strength` | 100 | how much of the evening light, 0 to 100 |
| `mist` | 60 | how thick the mist is, 0 to 100 |

Both can be changed during a match in the mod menu (F10).

It needs btm started with `--gpu-renderer` and `--mod-shaders`. Without them the
world looks as it does without the mod.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/dusk

To try a change to the shader, load the folder itself, with `--mod-dir mods/dusk` in place of these two flags: the shader
starts anew each time its file is saved.

A setting is given as `--client-setting D:mist=20`. After a change to the shader, run the tool with `--fix` before STORE,
which corrects the digest in `mod.json`.
