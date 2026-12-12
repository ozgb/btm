"""solve_sizes2.py SCENARIO FRAME -- like solve_sizes.py, and the width of an unknown glyph also moves the glyphs after it in its run (the made-up
font gave it another advance): the runs are shifted by the candidate's width minus the made-up one. Run with python3 -I."""
import sys, importlib.util, itertools, re
sys.path.insert(0, '/work/presentation/tools/fake')
from _guikit import glyph_default, glyph_table
spec = importlib.util.spec_from_file_location('displaylog', '/data/tools/displaylog.py')
dl = importlib.util.module_from_spec(spec); sys.modules['displaylog'] = dl; spec.loader.exec_module(dl)
exec(open('/work/presentation/tools/verify_digest.py').read().split('def main')[0])
sc, fno = sys.argv[1], int(sys.argv[2])
stored = None
for l in open(f'/data/reference/display/{sc}.txt'):
    w = l.split()
    if len(w) == 5 and w[0].isdigit() and int(w[0]) == fno: stored = l.strip()
frames = []; cur = None
for l in open(f'/tmp/work/out/{sc}.display.txt', encoding='latin-1'):
    l = l.rstrip('\n')
    if l.startswith('frame '): cur = [l]; frames.append(cur)
    elif cur is not None: cur.append(l)
fr = [f for f in frames if int(f[0].split()[1]) == fno][0]
w0 = fr[0].split(' ')
head = f'frame {fno} {w0[2]} {w0[3]} {pal(sc, fno)}'
items = fr[1:]
GL = re.compile(r'anims/hattfont12\.gaf:Haettenschweiler%20\(120\):(\d+):(-?\d+),(-?\d+)')
unk = {}
for it in items:
    p = it.split(' ')
    if p[0] == 'sprite' and p[2] == '?' and GL.match(p[6]):
        unk[int(GL.match(p[6])[1])] = p[6]
print('unknown codes', sorted(unk))
tbl = glyph_table(12)
fakew = {c: (tbl.get(c) or glyph_default(12, c))[0] for c in unk}
def cand(c):
    if c in (253, 254, 255): return [(11, h) for h in (14, 15)]
    if c == 44: return [(a, b) for a in range(2, 9) for b in range(2, 10)]
    if c == 45: return [(a, b) for a in range(3, 13) for b in range(1, 7)]
    if c == 33: return [(a, b) for a in range(2, 10) for b in range(8, 16)]
    return [(8, 12)]
codes = sorted(unk)
def build(assign):
    out = []; shift = 0; run = None
    for it in items:
        p = it.split(' ')
        isg = p[0] == 'sprite' and GL.match(p[6])
        if isg:
            key = (p[1], p[8])
            if key != run: run = key; shift = 0
            m = GL.match(p[6]); code = int(m[1]); xo, yo = int(m[2]), int(m[3])
            if p[2] == '?':
                wt, ht = assign[code]
                ox, oy = int(p[7]) + shift, int(p[8])
                x0, y0 = ox - xo, oy - yo
                p[2:6] = [str(x0), str(y0), str(x0 + wt), str(y0 + ht)]
                p[7] = str(ox)
                shift += wt - fakew[code]
            else:
                for k in (2, 4, 7):
                    p[k] = str(int(p[k]) + shift)
        else:
            run = None
        out.append(' '.join(p))
    return out
n = 0
for combo in itertools.product(*[cand(c) for c in codes]):
    assign = dict(zip(codes, combo))
    its = build(assign)
    text = 'bt-display 1.2\n' + head + '\n' + '\n'.join(its) + '\n'
    try: d = dl.digest_text(text).split('\n')[2]
    except Exception as e: continue
    n += 1
    if d == stored:
        print('MATCH', assign); break
else:
    print('no match in', n)
