"""Runs d_harness.js on a scenario, adding the speech part's one draw to the frames where the stored `view` counts show one
(the test build has no game files, so the sound part's speech lines do not play): the loop stops when no more is missing.

    python3 -I d_run.py MODULE.wasm BIN [FILES.json]
"""
import os
import subprocess
import sys

extra = []
for _ in range(200):
    env = dict(os.environ, EXTRA=','.join(str(x) for x in extra))
    r = subprocess.run(['node', 'd_harness.js'] + sys.argv[1:], capture_output=True, text=True, env=env)
    nxt = [l for l in r.stdout.splitlines() if l.startswith('NEXT ')]
    if not nxt or int(nxt[0].split()[1]) in extra:
        break
    extra.append(int(nxt[0].split()[1]))
print('speech draws injected at frames', extra)
print('\n'.join(l for l in r.stdout.splitlines() if not l.startswith('NEXT ')))
print(r.stderr[-2000:])
