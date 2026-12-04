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
    # weapon 16 of `view-overlays` (a Peewee's shell, shot kind 4, colour 2: the entry PlasmaMd)
    ctx.weapon(16, 'ARMPW_WEAPON', rendertype=4, color=2, range=180, areaofeffect=8)
    # beams (shot kind 0): the pairs of colours the spec lists (4.D.5)
    ctx.weapon(88, 'BEAM88', rendertype=0, color=208, color2=0)
    ctx.weapon(20, 'BEAM20', rendertype=0, color=232, color2=234)
    ctx.weapon(0, 'NOWEAPON', range=16)
    # the Peewee's weapon key (the ring of its area of effect, `view-overlays` frames 143 to 156)
    for i, u in ctx.units.items():
        if u.name.lower() == 'armpw':
            u.fbi['weapon1'] = 'ARMPW_WEAPON'
    # the laser tower's weapon (ID 80, `view-follow-structure`): a beam
    ctx.weapon(80, 'LLT_LASER', rendertype=0, color=232, color2=234, range=300)
    for i, u in ctx.units.items():
        if u.name.lower() == 'armllt':
            u.fbi['weapon1'] = 'LLT_LASER'
