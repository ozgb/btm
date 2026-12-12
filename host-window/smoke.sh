#!/bin/sh
# The windowed smoke check of specs/host-window.md, section 7.1: build, make the game directory, run under Xvfb.
#
#   BTM_KIT=/data ./smoke.sh [extra smoke arguments, e.g. --retail DIR --parts A,B]
#
# Needs xvfb-run, Xvfb, xdotool, python3, mesa's software Vulkan driver (lavapipe) and the alsa library.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# The kit: the data kit of the machine (/data) or the repository's own copy of it.
if [ -z "${BTM_KIT:-}" ]; then
    if [ -d /data/reference ]; then BTM_KIT=/data; else BTM_KIT=$(cd "$here/.." && pwd); fi
fi
kit=$BTM_KIT
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Cargo reads .cargo/config.toml (the -crt-static of the musl host) from the directory it runs in.
(cd "$here" && cargo build --release --locked --bin smoke)
python3 -I "$kit/tools/rastermade.py" build "$work/made" > /dev/null
mkdir "$work/fb" "$work/out"

# A machine with no xdotool gets the stand-in of tools/ (the commands the check uses, through libX11 and libxcb-xtest).
if ! command -v xdotool > /dev/null 2>&1; then PATH="$here/tools:$PATH"; export PATH; fi

# A screen of 2000 by 1500 with a framebuffer file (-fbdir), the software adapter, and no sound device.
WGPU_BACKEND=vulkan \
xvfb-run -a -s "-screen 0 2000x1500x24 -fbdir $work/fb" \
    "$here/target/release/smoke" --kit "$kit" --made "$work/made" --fbdir "$work/fb" --out "$work/out" "$@"
