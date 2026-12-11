#!/usr/bin/env python3
# Worst call-chain depth of the shadow stack (the frame sizes of every function summed along the deepest call path).
import re,subprocess,sys
txt=subprocess.check_output(['wasm-tools','print',sys.argv[1]]).decode()
funcs={}; cur=None
for line in txt.split('\n'):
    m=re.match(r'\s*\(func (\$[^\s)]+)',line)
    if m and 'import' not in line:
        cur=m.group(1); funcs[cur]={'fr':0,'calls':set(),'ind':False}; continue
    if cur is None: continue
    if 'global.get $__stack_pointer' in line: pass
    m=re.search(r'call (\$\S+)',line)
    if m and 'call_indirect' not in line: funcs[cur]['calls'].add(m.group(1))
    if 'call_indirect' in line: funcs[cur]['ind']=True
# frame: global.get sp; i32.const N; i32.sub (the largest in the function, wherever it is)
cur=None;lines=txt.split('\n')
for i,line in enumerate(lines):
    m=re.match(r'\s*\(func (\$[^\s)]+)',line)
    if m and m.group(1) in funcs: cur=m.group(1); continue
    if cur and 'global.get $__stack_pointer' in line:
        mm=re.search(r'i32.const (\d+)',lines[i+1])
        if mm and 'i32.sub' in lines[i+2]: funcs[cur]['fr']=max(funcs[cur]['fr'],int(mm.group(1)))
memo={}
cut=[False]
def depth(f,path=()):
    # a result computed while a cycle was cut is not cached (it depends on the path)
    if f in memo: return memo[f]
    if f in path or f not in funcs:
        if f in path: cut[0]=True
        return (0,[f])
    best=(0,[]); saved=cut[0]; cut[0]=False
    for c in funcs[f]['calls']:
        d=depth(c,path+(f,))
        if d[0]>best[0]: best=d
    r=(funcs[f]['fr']+best[0],[f]+best[1])
    if not cut[0]: memo[f]=r
    cut[0]=cut[0] or saved
    return r
res=sorted(((depth(f)[0],f) for f in funcs),reverse=True)[:5]
pass
worst=res[0][0]
roots=[a for a in sys.argv[3:] if a!='-v']
if roots:
    cand=[f for f in funcs if roots[0] in f]
    print('chain of',roots[0],max(depth(f)[0] for f in cand),file=sys.stderr)
    chain=max((depth(f) for f in cand),key=lambda d:d[0])[1]
else: chain=depth(res[0][1])[1]
if '-v' in sys.argv:
    for f in chain: print("%5d %s"%(funcs[f]['fr'] if f in funcs else 0,f),file=sys.stderr)
print("worst stack depth",worst)
if len(sys.argv)>2 and worst>int(sys.argv[2]):
    sys.exit("stack deeper than %s"%sys.argv[2])
