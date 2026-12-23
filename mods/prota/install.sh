#!/bin/sh
# install.sh ProTA4.8.zip|ProTA.gp3 STORE: puts ProTA in the mod store STORE and prints the flags that play it.
set -e
[ $# -eq 2 ] || { echo "usage: $0 ProTA4.8.zip|ProTA.gp3 STORE" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
archive=$1
mkdir -p "$2"
store=$(cd "$2" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
case "$archive" in
  *.zip) unzip -q -j -o "$archive" '*ProTA.gp3' -d "$work"; archive=$work/ProTA.gp3 ;;
esac
# RUSTC_WRAPPER is emptied because a build cache may give back a program without its execute bit.
import() { RUSTC_WRAPPER= cargo run --quiet --release --manifest-path "$here/../../files/Cargo.toml" --features mods --bin btm-mod-import -- "$@"; }
# ProTA's own program reads these directories in place of the game's. The hidden ones are the game's build buttons and weapons,
# which ProTA's lists replace.
data=$(import "$archive" --store "$store" --name ProTA --version 4.8 \
  --rename weaponp=weapons --rename guip=guis --rename gamedatp=gamedata --rename unitpicsp=unitpics \
  --hide download --hide weapons)
rules=$(import "$here" --store "$store")
echo "--mod-store \"$store\" --mod-set $data,$rules"
