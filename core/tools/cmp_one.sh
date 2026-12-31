#!/bin/sh
# One scenario on two cores: sh cmp_one.sh OLD NEW GAME OUTROOT SCENARIO
old=$1; new=$2; game=$3; root=$4; s=$5
for w in old new; do
  bin=$old; [ $w = new ] && bin=$new
  d=$root/${w}_$s; rm -rf "$d"; mkdir -p "$d"
  timeout 300 $bin play --game "$game" /data/reference/scenarios/$s.txt --out "$d" > "$d/stderr" 2>&1
done
res=same
for f in trace events display ui sound commands; do
  cmp -s $root/old_$s/$f.txt $root/new_$s/$f.txt || res="$res DIFF:$f"
done
echo "$s $res $(tail -1 $root/new_$s/stderr | cut -c1-100)"
