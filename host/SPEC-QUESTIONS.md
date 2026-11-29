
## Name separators in the archives (files gate vs host-display 4.4/4.5)

`reference/files/lookup.json`, vector `separators`: `units/core.fbi` is a miss (the archives hold `units\core.fbi`), `a/b.txt`
is found (an archive entry whose name holds a literal `/`), `a\b.txt` is a miss. host-display.md says `/` and `\` are the
same separator for the files the host reads. The host reads `/` names (`textures/..`, `fonts/..`), so it splits at both; the
two readings only differ for names the raster does not use. Which one does the raster's gate use for an archive name with `/`?

## A structure without `z`, with `h` and `v` (host-display 4.7, "A model without `z`")

The spec says a structure with `h` takes the rule of a unit or a feature, and that `v` leaves a structure's shadow unaffected.
For a structure with both `h` and `v` and no `z` the two sentences give different shadows (the unit rule drops it with `v`, the
structure rule keeps it). The program follows the first (the unit rule). No stored frame (`model-noz-structure-h` has no `v`)
tells them apart. Which one is meant?
