#!/bin/sh
# The windowed smoke check of specs/host-window.md, section 7.1: build, make the game directory, run under Xvfb.
#
#   BTM_KIT=/data ./smoke.sh [extra smoke arguments, e.g. --retail DIR --parts A,B]
#
# Needs xvfb-run, Xvfb, xdotool, python3, mesa's software Vulkan driver (lavapipe) and the alsa library.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
kit=${BTM_KIT:-/data}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --release --locked --manifest-path "$here/Cargo.toml" --bin smoke
python3 -I "$kit/tools/rastermade.py" build "$work/made" > /dev/null
mkdir "$work/fb" "$work/out"

# A screen of 2000 by 1500 with a framebuffer file (-fbdir), the software adapter, and no sound device.
WGPU_BACKEND=vulkan \
xvfb-run -a -s "-screen 0 2000x1500x24 -fbdir $work/fb" \
    "$here/target/release/smoke" --kit "$kit" --made "$work/made" --fbdir "$work/fb" --out "$work/out" "$@"
