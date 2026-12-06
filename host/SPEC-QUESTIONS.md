
## The side walk of a polygon fill on a self-intersecting face

Spec, "The edges" (section 4.7): the left side is the edges from vertex `i` to `i - 1` "for `i` from `imin` through decreasing
indices ... until `imax`", `imax` being the first index whose `y` is the greatest. For a face rounded to a bow-tie (the shard
`textures/armcamo.gaf:Juncam04:0` of `view-bars-builds` line 62514, tick 260, face (5,6,7,8): points (325,263) (327,264)
(321,263) (320,264)) the walk from `imin` 0 passes vertex 3 (already at the greatest `y`) and goes on to the edge 2 to 1, which
rewrites row 263; the face then draws x 321 to 324. The first submission, which did so, differed from the stored frame there
(and in `view-los-off-shots` tick 199); stopping each side at the first vertex of the walk with the greatest `y` made all 30 equal.
Please state the walk that way (it is the same for every convex face).


**Answered (fourteenth session).** The spec's "A side that turns back" (section `quad`) states the walk: all edges up to `imax`, records matched to rows in walk order, record `k` to the `k`-th row from the cut `ymin`. Implemented; nothing unclear remains.

## Gate answers `missing or not a regular file: module.wasm` (session 18)

Both req1 and req2 (outbox holds `core` and `ready`, no `subsystem`, as the task states) got
`{"error": "missing or not a regular file: module.wasm", "gate": "oraclegate"}` and no per-group verdict. `docs/core-gate.md`
says the raster groups are run on the executable `core`; nothing there asks for a `module.wasm`. I did not build one. Please say
whether the gate is mis-configured for this task or the submission needs another file.
