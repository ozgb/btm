# Breeze

A client mod (`specs/client-lua.md`, sections 4.12 and 4.19) whose trees sway in the wind of the map. They lean the way the wind
blows and the gusts go over the map, so a wood moves in waves. In a calm they stand still.

| Setting | Default | What it is |
| --- | --- | --- |
| `strength` | 100 | how far they go, in percent, 0 to 300 |

It can be changed during a match in the mod menu (F10).

It needs btm started with `--gpu-renderer`. It has no shader, so it doesn't need `--mod-shaders`. Without the GPU renderer the
trees stand still, as they do without the mod.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/breeze

To try a change to the script, load the folder itself, with `--mod-dir mods/breeze` in place of these two flags: the script starts
anew each time its file is saved.

A setting is given as `--client-setting D:strength=200`. After a change to the script, run the tool with `--fix` before STORE,
which corrects the digest in `mod.json`.
