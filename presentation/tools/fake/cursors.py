"""cursors: the animations of `anims/cursors.gaf` that the order markers show (4.A.6.2).

The marker's frame is `(tick / (2 * duration)) % nframes` of the entry, so the entry's frame count and duration matter: the spec
gives `cursormove` 8 frames of duration 8 and `pathicon` 1 frame of duration 3 (the stored lists show `cursormove:2` at tick 43 of
`ui-scroll-groups`, 43 / 16 = 2). The other entries keep what the lists showed (the base plug-in's frames, duration 3).
"""


def finish(ctx):
    ctx.gaf_entry('anims/cursors.gaf', 'cursormove', frames=8, loop=1, duration=8)
    ctx.gaf_entry('anims/cursors.gaf', 'pathicon', frames=1, loop=1, duration=3)
