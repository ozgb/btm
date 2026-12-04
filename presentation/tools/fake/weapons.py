"""Weapon records the stored lists need: the missile of `orders-air-fights` (weapon 108, shot kind 1, model `missile`) and the
explosion of `commander-death` (weapon 122: `anims/commboom.gaf`, `CommBoom`)."""


def build(ctx):
    ctx.weapon(108, 'MISSILE108', rendertype=1, model='missile', weapontimer=5)
    n = 1 + max([int(k.rsplit(':', 1)[1]) for k in ctx.picsizes if k.startswith('anims/commboom.gaf:CommBoom:')] or [0])
    ctx.weapon(122, 'COMMBOOM', explosiongaf='commboom', explosionart='CommBoom')
    ctx.gaf_entry('anims/commboom.gaf', 'CommBoom', frames=n, loop=0, duration=3)
    # entries of anims/fx.gaf whose frame counts the spec gives (4.D.4.3, 4.D.5): the lists show only the frames that were drawn
    for entry, frames in (('smoke 1', 12), ('smoke 2', 16), ('flamestream', 20)):
        ctx.gaf_entry('anims/fx.gaf', entry, frames=frames, loop=0, duration=3)
