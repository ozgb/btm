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
# frame: first i32.const after global.get sp then i32.sub
body={}
cur=None;lines=txt.split('\n')
for i,line in enumerate(lines):
    m=re.match(r'\s*\(func (\$[^\s)]+)',line)
    if m and cur!=m.group(1) and m.group(1) in funcs:
        cur=m.group(1)
        for j in range(i,min(i+25,len(lines))):
            if 'global.get $__stack_pointer' in lines[j]:
                k=lines[j+1]; 
                mm=re.search(r'i32.const (\d+)',k)
                if mm and 'i32.sub' in lines[j+2]: funcs[cur]['fr']=int(mm.group(1))
                break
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
print("worst stack depth",worst)
if len(sys.argv)>2 and worst>int(sys.argv[2]):
    sys.exit("stack deeper than %s"%sys.argv[2])
