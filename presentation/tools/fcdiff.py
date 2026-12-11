import sys,lzma
sc=sys.argv[1]; lim=int(sys.argv[2]) if len(sys.argv)>2 else 40
st={}
for l in lzma.open(f'/data/reference/presentation/{sc}/scopes.txt.xz','rt'):
    t=l.split()
    if t and t[0].isdigit(): st[int(t[0])]=(int(t[1]),int(t[2]),int(t[5]),int(t[8]),int(t[11]))
me={}
for l in open(f'/tmp/work/out/{sc}.scopes.txt'):
    t=l.split()
    if t and t[0].isdigit() and len(t)>=7: me[int(t[0])]=(int(t[1]),int(t[2]),int(t[4]),int(t[5]),int(t[6]))
n=0
print('fields: tick bc ic fc sc')
for f in sorted(st):
    if st[f]!=me.get(f):
        n+=1
        if n<=lim: print(f,'stored',st[f],'mine',me.get(f))
print('differing frames',n,'of',len(st))
