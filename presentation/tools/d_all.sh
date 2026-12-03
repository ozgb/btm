#!/bin/sh
# Every stored recording: the draw counts of chapter 4.D (the lines of the result: scenario, view lines, diffs).
cd "$(dirname "$0")"
for s in $(ls /data/reference/presentation); do
  python3 -I d_export.py "$s" "bins/$s.bin" 2>/dev/null || continue
  python3 -I d_run.py bins/dtest/module.wasm "bins/$s.bin" 2>&1 | grep -E "^speech|view lines|view tick" | head -4 | sed "s|^|$s: |"
done
