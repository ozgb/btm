# Sparks

A client mod with two shaders that draw shapes (`specs/client-lua.md`, sections 4.12 and 4.16), and a script that tells them where.
Units leave tracks and footprints on the ground, under everything that stands on it, and explosions throw sparks, which fall back and
burn out. It is short, to be read and changed: `main.lua` collects the places, `prints.wgsl` and `sparks.wgsl` draw them.

| Setting | Default | What it is |
| --- | --- | --- |
| `prints` | on | the tracks and footprints of the units you see |
| `sparks` | on | the sparks of explosions |

Both can be changed during a match in the mod menu (F10).

It needs btm started with `--gpu-renderer` and `--mod-shaders`, and version 1.2 of what shaders can do, which came after btm 0.4.1.
Without the flags the world looks as it does without the mod. An older btm refuses the mod.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/sparks

To try a change, load the folder itself, with `--mod-dir mods/sparks` in place of these two flags: the mod starts anew each time one of
its files is saved.

A setting is given as `--client-setting D:prints=false`. After a change to a file, run the tool with `--fix` before STORE,
which corrects the digests in `mod.json`.
