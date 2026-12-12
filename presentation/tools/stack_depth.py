#!/usr/bin/env python3
# Worst call-chain depth of the shadow stack: the frame sizes of every function summed along the deepest call path.
#   stack_depth.py module.wasm [LIMIT] [-v] [ROOT]     (the arguments may come in any order; LIMIT is the number, ROOT a name part)
# The graph holds every direct `call` and every `call_indirect` (an edge to each table entry whose type is the call's type).
# A call cycle is reported and fails the check, unless the function is in ALLOWED_RECURSION below: a self-recursion with a bound
# the code gives, counted as frame * bound. Nothing else is allowed to recurse.
import re,subprocess,sys

# mangled-name part -> (bound: the most frames of the function on one path, where the bound is in the source)
ALLOWED_RECURSION={
    '1b9scan_tree17': (9,'b.rs scan_tree: `if depth >= 8 return`, depth 0..8'),
}

args=sys.argv[1:]
verbose='-v' in args
rest=[a for a in args if a!='-v']
if not rest: sys.exit("usage: stack_depth.py module.wasm [LIMIT] [-v] [ROOT]")
path=rest[0]; limit=None; roots=[]
for a in rest[1:]:
    if re.fullmatch(r'\d+',a) and limit is None: limit=int(a)
    else: roots.append(a)

txt=subprocess.check_output(['wasm-tools','print',path]).decode()
lines=txt.split('\n')
types={}      # index -> signature text
funcs={}      # name -> {'fr','calls','ind':[type idx]}
table=[]      # table entries (function names), all element segments
cur=None
for line in lines:
    m=re.match(r'\s*\(type \(;(\d+);\) (\(func.*\))\)\s*$',line)
    if m: types[int(m.group(1))]=m.group(2); continue
    m=re.match(r'\s*\(func (\$[^\s)]+)',line)
    if m and 'import' not in line:
        cur=m.group(1); funcs[cur]={'fr':0,'calls':set(),'ind':[],'ty':None}
        t=re.search(r'\(type (\d+)\)',line)
        if t: funcs[cur]['ty']=types.get(int(t.group(1)))
        continue
    m=re.match(r'\s*\(elem .*?func (.*)\)\s*$',line)
    if m: table+=re.findall(r'\$\S+?(?=\s|\)|$)',m.group(1)); cur=None; continue
    if cur is None: continue
    m=re.search(r'\bcall (\$\S+)',line)
    if m: funcs[cur]['calls'].add(m.group(1))
    m=re.search(r'call_indirect (?:\S+ )?\(type (\d+)\)',line)
    if m: funcs[cur]['ind'].append(types.get(int(m.group(1))))
# the table entries of each type
by_type={}
for t in table:
    if t in funcs: by_type.setdefault(funcs[t]['ty'],[]).append(t)
n_ind=0
for f,d in funcs.items():
    for ty in d['ind']:
        n_ind+=1
        d['calls'].update(by_type.get(ty,[]))
# frame: global.get sp; i32.const N; i32.sub (the largest in the function, wherever it is)
cur=None
for i,line in enumerate(lines):
    m=re.match(r'\s*\(func (\$[^\s)]+)',line)
    if m and m.group(1) in funcs: cur=m.group(1); continue
    if cur and 'global.get $__stack_pointer' in line:
        mm=re.search(r'i32.const (\d+)',lines[i+1])
        if mm and 'i32.sub' in lines[i+2]: funcs[cur]['fr']=max(funcs[cur]['fr'],int(mm.group(1)))

def short(f): return re.sub(r'17h[0-9a-f]{16}E?$','',f)
def bound_of(f):
    for k,v in ALLOWED_RECURSION.items():
        if k in f: return v[0]
    return None

# the cycles: strongly connected components of more than one function, or a function that calls itself
sys.setrecursionlimit(100000)
index={};low={};onst=set();st=[];sccs=[];cnt=[0]
def tarjan(v):
    index[v]=low[v]=cnt[0]; cnt[0]+=1; st.append(v); onst.add(v)
    for w in funcs[v]['calls']:
        if w not in funcs: continue
        if w not in index:
            tarjan(w); low[v]=min(low[v],low[w])
        elif w in onst: low[v]=min(low[v],index[w])
    if low[v]==index[v]:
        comp=[]
        while True:
            w=st.pop(); onst.discard(w); comp.append(w)
            if w==v: break
        if len(comp)>1 or v in funcs[v]['calls']: sccs.append(comp)
for f in funcs:
    if f not in index: tarjan(f)
bad=[]; allowed=[]
for comp in sccs:
    if len(comp)==1 and bound_of(comp[0]) is not None: allowed.append(comp[0])
    else: bad.append(comp)

memo={}
def depth(f,path=()):
    # (frames summed, chain); a function with an allowed bound counts its frame bound times
    if f in memo: return memo[f]
    if f in path or f not in funcs: return (0,[f])
    best=(0,[])
    for c in funcs[f]['calls']:
        if c==f: continue
        d=depth(c,path+(f,))
        if d[0]>best[0]: best=d
    mult=bound_of(f) if f in allowed else 1
    r=(funcs[f]['fr']*mult+best[0],[f]+best[1])
    if not any(f in c for c in bad): memo[f]=r   # a result that crossed a cut cycle may depend on the path
    return r
res=sorted(((depth(f)[0],f) for f in funcs),reverse=True)
worst=res[0][0]
if roots:
    cand=[f for f in funcs if roots[0] in f]
    if not cand: sys.exit("no function matches %s"%roots[0])
    chain=max((depth(f) for f in cand),key=lambda d:d[0])
    print('chain of',roots[0],chain[0],file=sys.stderr); chain=chain[1]
else: chain=depth(res[0][1])[1]
if verbose:
    for f in chain:
        k=bound_of(f) if f in allowed else None
        print("%5d %s%s"%(funcs[f]['fr'] if f in funcs else 0,short(f),' x%d'%k if k else ''),file=sys.stderr)
print("%d functions, %d call_indirect sites, %d table entries"%(len(funcs),n_ind,len(table)),file=sys.stderr)
for f in allowed:
    print("bounded recursion: %s x%d (%s)"%(short(f),bound_of(f),[v[1] for k,v in ALLOWED_RECURSION.items() if k in f][0]),file=sys.stderr)
for comp in bad:
    print("CALL CYCLE of %d function(s), no bound: %s%s"%(len(comp),', '.join(short(c) for c in comp[:6]),' ...' if len(comp)>6 else ''),file=sys.stderr)
print("worst stack depth",worst)
if bad: sys.exit("%d call cycle(s) without a bound; the depth above does not count them"%len(bad))
if limit is not None and worst>limit:
    sys.exit("stack deeper than %s"%limit)
