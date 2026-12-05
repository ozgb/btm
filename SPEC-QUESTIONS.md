# Spec questions of the battle view (third battle session, spec 1.9 / kit interfaces-v169, reference-traces-v85)

(The sound part's older questions are in `presentation/SPEC-QUESTIONS.md`; this file only adds sections.)

## B-Q1. The text of speech line 43 and the length of a log line (4.A.7, 4.A.8 "the glyph text")

`view-bars-builds` frame 253 (and every later frame to 302) stores the log line of the construction kbot's speech line
`Construction KBot: Waiting for target area to clear` with 43 glyph items. `docs/sim-events.md`, "Speech texts", gives line 43 as
`Waiting for target area to clear.` with a final period: the 52nd character, the period, has no glyph item (the last glyph, `r`, ends at
x = 499; the period would end at 504). I first cut a line at a pixel limit (x > 500) and then at 51 characters; both broke other
lines (`long-greenhaven` frame 9104 has a longer one). The module now has line 43 without the period and no limit, which equals every stored
list. So either the table of the game has no period in 43, or lines have a width limit between 499 and the longest stored line. Which is it?

## B-Q2. The height of a build order's place in its trail (4.A.6.2, A-U25)

4.A.6.2 says the module takes the view's `y` (0) for the end of the trail of a build order (kinds 25 and 54) and records the gap
(#1604). With `y` 0, 36 of the 40 frames 27 to 66 of `view-bars-builds` differ. I take the ground height of the order's place
(`defs::ground`, the map's interpolated height, 1 at (600, 408), which is the 65536 the spec names) when the order's `y` is 0, and
all 40 frames then equal the stored list in my local replay. Is the ground height the game's rule, or only the one value the stored
frames show? (If the game's rule is another one, such as the build site's own height, the module is wrong for every other site.)

## B-Q3. `view-shadow-again`: what the menu's clicks do to the battle frame (4.C.9, 4.A.2)

Frame 31 (the first frame with items before the terrain that the page flow makes), frame 36 (the shadows switch) and frame 42
(Undo Changes) are made by the in-game options menu, which is #1288's. Two things the page leaves open for the battle part:
(a) the `set` digest of frame 42 cannot be equal for any module (7.U.C, ozgb/byte-tactics-moddable#1603: the host keys the two
`VISUALRT.GUI` surfaces by name), so the scenario is not judgeable in `battle`; (b) the `set` of frame 31 needs the exact
chain of `blit` items that the page changes make before the terrain (reads of `screen` change the layers of every battle item after
them). The spec lists their areas (4.A.2) but not their sources and targets, which `ui-dialogs` frame 36 shows to matter: my
first version of that frame had one `blit` too few (a copy of the preferences page into `SAVE UNDER`) and differed in `set`. I
made the chain of `ui-dialogs` frame 36 exact and left the shadow-menu flow of `view-shadow-again` to #1288.

## B-Q4. The view-stream draws of a frame's drawing: lightning before the exploded pieces (4.D.2.1, 4.D.6.3)

4.D.2.1 puts the lightning draws of a frame's drawing before the smoke puffs' and flames' of its exploded pieces. 4.D.6.3 says the
creations are made "each frame drawn" without a place among the stages of 4.A.2; the earlier version of my code made them before
stage 1. `view-los-off-shots` frame 152 (the first frame with lightning and exploded pieces together) showed the order of 4.D.2.1 is
the one: I now make the pieces' creations at the start of the explosion pass of stage 11, after the projectiles. Suggest saying so
in 4.D.6.3 ("at stage 11, after the projectiles").

## B-Q5. `Text` items in the gate's host (open)

The first frame with the debug text (`display-debug-overlay` 14, `ui-debug-keys` 44) and the first frame with a group digit in
`view-overlays` (21) differ in `battle` by `count`, always short by exactly the `Text` items of the frame. My replay of the same
recordings with my own host equals the stored lists. What I tried (each as one gate request, the probes use only the module's own
state): the spelling of the text, an explicit `Clip` before the text, the font name (`console`, `comix`, the side font), a different
`y`, a dummy `Fill` item to see whether the host counts items at all (it does; only the `Text` items are missing), the palette call and
a target reset before the text. Nothing changed the count. Which rule of the host drops a `Text` item? (4.A.1's rule that an item with
an empty area is dropped, and the rule that a `Text` whose box is not inside the clip is dropped, are the only ones I know; the
boxes of these texts are inside `Clip(0,0,640,480)`.)

## B-Q6. The mission scenarios (answered by the gate)

The 13 game type 1 scenarios differed at frame 4. The cause was the file `camps/useonly/<UseOnlyUnits>.tdf`: the mission's
`UseOnlyUnits` value carries a directory and an extension in some missions (and 4.B.2 does not say how the name is turned into a
file). The module now takes the base name (strips directory and `.tdf`) and tries `trim(name)` and `name + ".tdf"` as fallbacks;
all 13 are `equal` in `battle` and the four `sound` scenarios of the missions are `equal` since. Suggest that 4.B.2 says so.
