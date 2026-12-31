#!/bin/sh
# Runs two cores on the same scenarios over one game directory (four at a time) and lists the scenarios whose output files differ.
#   sh cmp_old_new.sh OLD NEW GAME OUTROOT [SCENARIO...]
old=$1; new=$2; game=$3; root=$4; shift 4
here=$(dirname "$0")
list="$*"
[ -z "$list" ] && list=$(ls /data/reference/scenarios | sed 's/\.txt$//' | grep -v '^load-')
mkdir -p "$root"
for s in $list; do echo "$s"; done | xargs -P 4 -I{} sh "$here/cmp_one.sh" "$old" "$new" "$game" "$root" {}
