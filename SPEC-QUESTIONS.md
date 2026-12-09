# Spec questions of the interface part (third session)

The earlier questions of the presentation module (the sound part, the battle view, the interface part's J-Q1 to J-Q7) are in
`presentation/SPEC-QUESTIONS.md`; this file adds a new section and keeps them as they are.

## K-Q1. Eight scenarios differ in `ordered` at the first draw of a layer whose `.GUI` file the kit does not give; every local check says equal

**What the gate says.** req4, req5, req6 (`all`) and req7 (`tier`) give the same first differences in `interface`, all `ordered` (the count of the
scope equal): `ui-dialogs` frame 108 (tick 61), `ui-held-timers` 179 (176), `ui-share-chat` 19 (16), and `view-anti-alias-off`,
`view-picture-again`, `view-shading-off`, `view-shadow-again`, `view-shadows-off` frame 31 (21). Each is the frame that opens a layer for the first
time in that scenario from a file whose fields no list shows: `YESORNO.GUI` (the exit question, 4.8.4), `SHARE.GUI` (4.8.6) and the merged
`VISUALRT.GUI` (4.8.3). Every other frame of these scenarios up to the first difference is equal, `ui-message-keys` and `ui-score-panel` (which open the
options panel and the speed page) are `equal`.

**What the local check says.** `presentation/tools` replays a recording through a host of my own with made-up game files (`tools/fake`, written from the
spec's statements and the stored lists) and compares with the stored lists. For the eight frames the module's items equal the stored items one by one,
areas included where the local host knows the picture sizes (`tools/cmpiface.py`, `tools/cmplist.py --area`, `tools/cmplayer.py`), the cursor lines equal, and
the counts of the spec's draws agree (247 interface items in frame 108, 464 in frame 31 of the view scenarios, 446 in frame 19 of `ui-share-chat`).
The strongest check is `tools/hbcheck2.py`: it builds what the gate builds, the `io` digest of the interface scope (the frame line, the interface
items in the order drawn, the cursor line, `HB` as `docs/display-log.md` gives it), with the stored areas put where the local host has none, and compares it
with the `io` column of the stored `scopes.txt`. For `ui-dialogs` it is equal in 120 of 121 frames from 4 to 124, frame 108 included; the one that is not,
frame 33, differs only in the `pixels FLIPSURFACE` line, whose hash the local host does not compute (the gate has it equal). Function and block coverage of the
module (`tools/covinstr.py`) shows that frame 108 runs one function that no earlier frame of the scenario ran, `open_question`, and nothing else new but the
exit menu's `EXITGAME` branch.

So with the data I can build, the module's output is the stored output, and the gate's answer differs; the difference is in something the module reads
that I cannot see: the stock files (or the host). I cannot find it by guessing against the gate (each guess is a submission).

**What would settle it** (any of these):

1. The gadget tables of the stock `guis/YESORNO.GUI`, `SHARE.GUI`, `VISUALRT.GUI` and `EXITMENU.GUI` (and `ARMOPT.GUI`, `PREFS.GUI`, `SPEEDSRT.GUI`) in the form
   the frontend spec gives for the frontend's files (4.G.4.1 gives `YESORNO.GUI`: `HEADER` 112, 118, 400 x 100, `CHOICE1`/`CHOICE2` 95 x 20, `TITLE` 25, 25, 350 x 20,
   `attribs` 2): kind, name, x, y, w, h, `attribs`, `assoc`, `colorf`, `colorb`, `status`, `stages`, `quickkey`, `grayedout`, `link`, `text` of each gadget and the panel's
   `panel`, `crdefault`, `escdefault`, `defaultfocus`. The interface spec's 4.8.3, 4.8.4 and 4.8.6 give the positions and the order, not these fields, and the module
   reads them (a label's `attribs` 1 / 2 / 4 and `colorb`, a slider's `assoc`, a button's `quickkey`).
2. A statement of the first item in which the module's frame 108 (or 31, or 19) differs from the stored list, which is what the gate's `ordered` does not say.
3. A statement that a rule of the widget kit that the spec writes for the three files is not the whole rule (4.3.9, the label: the frontend spec's 7.A.4 measures the
   width of `v3.1` for a label with x -1 in the large font `hattfont12` although the label is drawn in the small one; 4.3.9 does not say which font the width of
   the x -1 rule is measured in, nor whether the x is made again at each draw or only once).

**What the module does meanwhile** (so that the answer can be checked against it): a label with x -1 is placed at floor((panel w - W) / 2) at each draw, W in the small
font; a label with `attribs` bit 1 keeps its file width (the frontend spec's selector, 4.C.7, wraps a label marked `shrinks` at its file width of 235); the other label rules are 4.3.9's.
