"""features: the feature definitions of The Pass (4.B.2, 4.B.4) and what the stored lists say of the map's heights.

`features/trees.tdf`, `rocks.tdf` and `smudges.tdf` define the features whose pictures the 14 stored lists show (tools/learn_features.py
wrote fake/features.json: the picture group of each feature index, found by the rule of 4.B.4 from the views' rows and the lists'
items). The indices of the table (4.B.2) are those of the views: the map's seven names are 0 to 6, and the unit types'
`Corpse` keys fill the table from 7 up, one name for each unit type in the order of the unit type table; the names that the
lists need at 231 (`Smudge01`), 233, 235 and at the targets of the trees' `featuredead` are put at their indices by the
corpse of the unit type with the number `index - 6`.

Heights: the 2x2 sums under every feature the lists show give its shade (`sum >> 3`, 4.B.4), so the map's height grid is solved
to agree with them where a unit of the stored views stands (those cells are kept).
"""
import json
from pathlib import Path

HERE = Path(__file__).parent

# map feature index -> (name, footprint, height, pictures, the dying sequence)
TREES = {1: 'Tree1', 2: 'Tree2', 3: 'Tree3', 4: 'Tree4', 5: 'Tree6', 6: 'Tree5'}
DIE = {'Tree1': 'treeboom', 'Tree2': 'treeboom', 'Tree3': 'treeboom', 'Tree4': 'treeboom', 'Tree6': 'Conifboom', 'Tree5': 'Conifboom'}
# table index of the features that are not the map's own, and the definition each has
EXTRA = {231: 'Smudge01', 233: 'Smudge02', 235: 'Smudge03'}


def defs_json():
    return json.load(open(HERE / 'features.json'))


def build(ctx):
    d = defs_json()['defs']
    trees, rocks = [], []
    for idx, name in TREES.items():
        e = d[str(idx)]
        trees.append((name, [('filename', 'trees'), ('seqname', e['seq']), ('seqnameshad', e['shad']), ('seqnamedie', DIE[name]),
                             ('footprintx', 1), ('footprintz', 1), ('height', 40), ('shadtrans', e['shadtrans']), ('animtrans', e['animtrans']),
                             ('animating', 0)]))
    ctx.write('features/trees.tdf', ctx.tdf(trees))
    e = d['0']
    ctx.write('features/rocks.tdf', ctx.tdf([('RockMetal3', [('filename', 'rocks'), ('seqname', e['seq']), ('footprintx', 3),
                                                               ('footprintz', 3), ('height', 4)])]))
    sm = []
    for idx, name in EXTRA.items():
        e = d[str(idx)]
        sm.append((name, [('filename', 'trees'), ('seqname', e['seq']), ('footprintx', 1), ('footprintz', 1), ('height', 0),
                          ('animtrans', e['animtrans'])]))
    ctx.write('features/smudges.tdf', ctx.tdf(sm))
    for e in ('Conifboom', 'treeboom'):
        pass


def finish(ctx):
    # the table: corpse names so that the indices of 4.B.2 step 3 are those of the views
    n = max(ctx.units)
    for j in range(1, n + 1):
        idx = j + 6
        name = EXTRA.get(idx, 'Feat%03d' % idx)
        ctx.units[j].fbi['Corpse'] = name
    solve_heights(ctx)


def solve_heights(ctx):
    m = ctx.maps['The Pass']
    W, H = m.width, m.height
    sh = defs_json()['shades']
    fixed = set()
    for k in ctx.learned['heights']:
        cx, cz = map(int, k.split(','))
        fixed.add((cx, cz))
    g = m.heights
    cons = []
    for cx, cz, shade, n in sh:
        cells = [(cx, cz), (cx + 1, cz), (cx, cz + 1), (cx + 1, cz + 1)]
        cons.append((cells, shade * 8, shade * 8 + 7))
    for _ in range(300):
        bad = 0
        for cells, lo, hi in cons:
            s = sum(g[z][x] for x, z in cells)
            if lo <= s <= hi:
                continue
            bad += 1
            tgt = lo if s < lo else hi
            free = [(x, z) for x, z in cells if (x, z) not in fixed]
            if not free:
                continue
            delta = tgt - s
            for i, (x, z) in enumerate(free):
                part = delta // len(free) + (1 if i < delta % len(free) else 0)
                g[z][x] = max(0, min(255, g[z][x] + part))
        if not bad:
            break
    ctx.heights_unsolved = bad
