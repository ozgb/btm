# Offline replay of the recordings

The gate of `docs/presentation-gate.md` was not available (every request was answered with an error), so the module was
checked against the stored recordings and sound logs with a host of my own.

    mkdir bins; for s in $(ls /data/reference/presentation); do python3 -I export.py $s bins/$s.bin; done
    python3 -I gen_files.py && cp files.json files_base.json && python3 calib.py   # synthetic game files
    ./runall.sh                                                                     # one line a scenario

- `export.py SCENARIO OUT`: the frames of a recording (inputs, sim events, the view's header, units and orders) and the
  stored `scopes.txt` counts and sound log, in a form `harness.js` reads. Needs the kit's `tools/presentationrec.py`.
- `harness.js MODULE BIN FILES [--files] [--nospeech] [--dump]`: hosts the module on the frames like the gate does
  (the input at the scratch base, the view at the view region, the sound calls logged and stamped with the frame's tick)
  and compares the log with the stored one (a stamp may be the frame's tick or the tick before) and the count of each frame.
- `gen_files.py`: the game files, made up (the kit has none): the named sounds, a weapons file that gives the stored
  indices, one sound category and unit definition for each of 400 unit definitions.
- `calib.py`: drops the speech kinds a category lacks (found from the stored logs) from the made-up `sound.tdf`. It needed
  a build that logged speech lines with `Wav`; that feature was removed (the spec says the module never makes `Wav`), so calib.py no longer runs.
  The made-up files are only as right as that.

## Chapter 4.D (particles, projectiles, explosions)

`d_*` check the draw counts (`View` records) and the items of `src/d.rs` against the stored ui logs and display lists. They need a
test build: a copy of the crate whose `e.rs` shakes, adds the speech draw at `0x1008` and reads the scroll from `0x1000`, and whose
`a::draw_frame` calls the `d::` stages (`tools/bins/` is not committed).

    python3 -I d_export.py combat-deaths bins/combat-deaths.bin     # frames, view tables, stored view counts and items
    python3 -I d_files.py combat-deaths bins/files-cb.json          # made-up textures, unit models, weapons the list names
    python3 -I d_run.py bins/dtest/module.wasm bins/combat-deaths.bin bins/files-cb.json
    python3 -I d_shadow.py 1402                                     # the shadow pictures' hashes (7.D E6)
    python3 -I d_synth.py bins/synth.bin                            # made-up events of the kinds no recording has
