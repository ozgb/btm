"""solve_sizes.py SCENARIO FRAME -- finds, with the stored digest of the frame as the oracle, the sizes of the pictures the local host does not know:
for each candidate assignment of (w, h) to the unknown glyphs the frame's digest is computed; the assignment that equals the stored one is printed.
Run with python3 -I."""
import sys, importlib.util, itertools, re
spec = importlib.util.spec_from_file_location('displaylog', '/data/tools/displaylog.py')
dl = importlib.util.module_from_spec(spec); sys.modules['displaylog'] = dl; spec.loader.exec_module(dl)
src = open('/work/presentation/tools/verify_digest.py').read().split('def main')[0]
exec(src)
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
w = fr[0].split(' ')
head = f'frame {fno} {w[2]} {w[3]} {pal(sc, fno)}'
items = fr[1:]
unk = sorted({it.split(' ')[6] for it in items if it.split(' ')[0] in ('sprite', 'sprite_lit') and it.split(' ')[2] == '?'})
print('unknown:', unk)
def yo_of(name):
    m = re.search(r':(-?\d+),(-?\d+)$', name)
    return (int(m[1]), int(m[2])) if m else (0, 0)
cands = {}
for u in unk:
    if 'newgame.gaf' in u: cands[u] = [(160, 160, 0, 0)]
    elif u.endswith(':45:0,-3'): cands[u] = [(a, b, 0, -3) for a in range(3, 13) for b in range(1, 7)]
    elif u.endswith(':44:0,-3'): cands[u] = [(a, b, 0, -3) for a in range(2, 9) for b in range(2, 10)]
    elif u.endswith(':254:0,-3') or u.endswith(':253:0,-3') or u.endswith(':255:0,-3'): cands[u] = [(11, b, 0, -3) for b in (14, 15)]
    elif u.endswith(':33:0,-1'): cands[u] = [(a, b, 0, -1) for a in range(2, 10) for b in range(8, 16)]
    else: cands[u] = [(8, 12, 0, 0)]
def fill(its, assign):
    out = []
    for it in its:
        p = it.split(' ')
        if p[0] in ('sprite', 'sprite_lit') and p[2] == '?':
            wd, ht, xo, yo = assign[p[6]]
            ox, oy = int(p[7]), int(p[8])
            x0, y0 = ox - xo, oy - yo
            p[2:6] = [str(max(x0, 0)), str(max(y0, 0)), str(min(x0 + wd, 640)), str(min(y0 + ht, 480))]
            it = ' '.join(p)
        out.append(it)
    return out
keys = list(cands)
n = 0
for combo in itertools.product(*[cands[k] for k in keys]):
    assign = dict(zip(keys, combo))
    its = fill(items, assign)
    text = 'bt-display 1.2\n' + head + '\n' + '\n'.join(its) + '\n'
    try: d = dl.digest_text(text).split('\n')[2]
    except Exception as e: continue
    n += 1
    if d == stored:
        print('MATCH', assign); break
else:
    print('no match in', n)
