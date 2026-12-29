# Smooth

Shows a battle at 60 or more pictures a second. The match itself stays at its 30 ticks: the pictures between two frames are drawn on this
machine alone, with units, shots, smoke and the scrolling part of the way from one to the next.

- Needs the GPU renderer (`--gpu-renderer`). Without it, or in a btm that doesn't have `UI.frameRate`, the mod does nothing.
- It is a client mod: other players need not have it, and it can't change a match.
- A battle is shown about a thirtieth of a second later than without it, as the next frame has to be known.
- Where the machine doesn't keep up, there are fewer pictures at an even pace.
- Menus, the panels and what other mods draw stay at 30.
