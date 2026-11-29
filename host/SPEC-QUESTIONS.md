
## Name separators in the archives (files gate vs host-display 4.4/4.5)

`reference/files/lookup.json`, vector `separators`: `units/core.fbi` is a miss (the archives hold `units\core.fbi`), `a/b.txt`
is found (an archive entry whose name holds a literal `/`), `a\b.txt` is a miss. host-display.md says `/` and `\` are the
same separator for the files the host reads. The host reads `/` names (`textures/..`, `fonts/..`), so it splits at both; the
two readings only differ for names the raster does not use. Which one does the raster's gate use for an archive name with `/`?

## The shadow's origin when the frame has no `terrain` item (host-display 4.7, "Drawing a `model` item", step 1)

The spec says `G = ground(wx, wz) = -1` with no `terrain` item, so `G >> 1 = -1` and `Y = oy + (Wy >> 1) + 1`. The stored
frames of `raster-made` (`model-noz-unit`, `model-noz-structure`, `model-disk-order`, ...) show the shadow (the silhouette of a
unit, the shadow picture of a structure) one row higher: `Y = oy + (Wy >> 1)`, as if `G >> 1` were 0 (or `G / 2` truncated
toward zero). With `+ 1` 13 of the 15 vectors differ (a one-row shift of the shadow); without it, all 15 are equal. The program
uses `G >> 1 = 0` when the frame has no `terrain` item and keeps `G >> 1` for a map (an off-map -1 included, since the
stored retail frames agreed with it). Please state which of the two the original does for an off-map -1.

## `cache` `-` on the path of a model without `z` (host-display "A model without `z`")

The spec calls the `cache` `-` "unreached" and says nothing of it on this path. The stored frame of `model-noz-cache` shows: no
shadow, and every visible piece (the kept ones too) drawn live on the target, in the order of the fields (the faces of a kept
piece overlap differently from the kept picture's). The program does that.

## The shade row of a lit textured fill with no depth plane (Q5.7)

"Ignores the shade row" is read as the neutral row 15 (the `model-noz-lit-textured` frame matches it; the interpolated row is
15 in that list too, so the stored frame does not tell the two readings apart, but the raw texel and row 0 do differ).

## Q5.7 (merged spec a77ffb7): "writes each texel as it is, with no shade row" against the stored frame

Drawing the raw texel in a lit textured fill with no depth plane makes `model-noz-lit-textured` differ from the stored frame at
15 pixels (bbox 181,217 to 216,225, first at 190,217 of the item); with `shade[15*256 + texel]` all 15 vectors are equal. So the
frame says row 15 (not an identity row of the retail palette), not the raw texel. The program keeps row 15.
