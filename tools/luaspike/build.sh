#!/usr/bin/env bash
# Builds and runs the Lua-as-a-module trial (docs/lua-module.md). Usage: tools/luaspike/build.sh [run]
# Needs clang 22 with the wasm32 target, wasm-opt (Binaryen 133), wasm-tools, python3, curl and cargo.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
work=$here/work
dl=$work/dl
b=$work/build
mkdir -p "$dl" "$b"

fetch() { # name url sha256
  if [ ! -f "$dl/$1" ]; then curl -sSfL -o "$dl/$1.part" "$2" && mv "$dl/$1.part" "$dl/$1"; fi
  echo "$3  $dl/$1" | sha256sum -c --quiet
}
wsdk=https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-35
fetch lua-5.4.9.tar.gz https://www.lua.org/ftp/lua-5.4.9.tar.gz 2335b6c582a52654f94612bf10d2f4672805d05329aa6568b1d8cd9e5c6fb8e6
fetch wasi-sysroot.tar.gz "$wsdk/wasi-sysroot-35.0%2Bm.tar.gz" 44eae14c5093874a6f1166107a78ee07422dfd054ba9be3d13763852eab2b3e5
fetch libclang_rt.tar.gz "$wsdk/libclang_rt-35.0%2Bm.tar.gz" 3c0d73943ef0404621f9ed15fde5d954f3b984c594bf8e8ba30c15633501fd85
[ -d "$dl/lua-5.4.9" ] || tar -xzf "$dl/lua-5.4.9.tar.gz" -C "$dl"
[ -d "$dl/wasi-sysroot-35.0+m" ] || tar -xzf "$dl/wasi-sysroot.tar.gz" -C "$dl"
[ -d "$dl/libclang_rt-35.0+m" ] || tar -xzf "$dl/libclang_rt.tar.gz" -C "$dl"
lua=$dl/lua-5.4.9/src
sys=$dl/wasi-sysroot-35.0+m
# clang looks for the builtins under <resource dir>/lib/<triple>/
mkdir -p "$dl/res/lib"
ln -sfn "$dl/libclang_rt-35.0+m/wasm32-unknown-wasip1" "$dl/res/lib/wasm32-unknown-wasip1"

# Left out: lua.c, luac.c, linit.c, and the io, os, package and debug libraries.
core="lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm lundump lvm lzio
      lauxlib lbaselib lcorolib lmathlib lstrlib ltablib lutf8lib"
srcs=$(for f in $core; do printf '%s ' "$lua/$f.c"; done)
exports="spike_init spike_raise spike_err spike_pcall spike_cpu spike_det spike_test spike_mem"

# shellcheck disable=SC2086
clang -O2 -include "$here/src/spike.h" -I"$lua" $srcs "$here/src/bench.c" "$here/src/native_main.c" -lm -o "$b/native"

build_wasm() { # name extra-cflags...
  local name=$1; shift
  local o=$b/$name
  rm -rf "$o" && mkdir -p "$o"
  local cflags=(--target=wasm32-wasip1 --sysroot="$sys" -O2 -mcpu=mvp -msign-ext -mbulk-memory -mmutable-globals
                -DSPIKE_WASM "$@" -I"$here/src/shim" -include "$here/src/spike.h" -I"$lua")
  for s in $srcs "$here/src/bench.c" "$here/src/rt.c"; do
    clang "${cflags[@]}" -c "$s" -o "$o/$(basename "${s%.c}").o" &
  done
  wait
  clang --target=wasm32-wasip1 -c "$here/src/sp.s" -o "$o/sp.o"
  local exp=()
  for e in $exports; do exp+=("-Wl,--export=$e"); done
  clang --target=wasm32-wasip1 --sysroot="$sys" -resource-dir="$dl/res" -nostartfiles -Wl,--no-entry "${exp[@]}" \
    -Wl,-z,stack-size=1048576 "$o"/*.o -o "$b/$name.wasm"
}
build_wasm plain -DSPIKE_NOASYNC
build_wasm async

wasm-opt "$b/plain.wasm" -O3 -o "$b/plain.opt.wasm"
wasm-opt "$b/async.wasm" --asyncify --pass-arg=asyncify-removelist@spike_try \
  --pass-arg=asyncify-imports@wasi_snapshot_preview1.none -O3 -o "$b/async.opt.wasm"
# Metering runs last, so that its counts (rule v1) are those of the final code.
wasm-opt "$b/async.opt.wasm" --strip-debug --strip-producers -o "$b/async.strip.wasm"
python3 "$repo/tools/wasm_fuel.py" "$b/async.strip.wasm" -o "$b/async.fuel.wasm"
python3 "$repo/tools/wasm_fuel.py" "$b/async.fuel.wasm" --check
wasm-opt "$b/plain.opt.wasm" --strip-debug --strip-producers -o "$b/plain.strip.wasm"
ls -l "$b/plain.strip.wasm" "$b/async.strip.wasm" "$b/async.fuel.wasm"

(cd "$here/harness" && RUSTC_WRAPPER= cargo build --release --locked --quiet)

if [ "${1:-}" = run ]; then
  h=$here/harness/target/release/luaspike
  echo "== native"; "$b/native"
  for rt in wasmtime wasmi; do
    echo "== $rt, plain (an error traps)"; "$h" "$rt" "$b/plain.opt.wasm"
    echo "== $rt, asyncify"; "$h" "$rt" "$b/async.opt.wasm" errors
    echo "== $rt, asyncify and fuel"; "$h" "$rt" "$b/async.fuel.wasm" errors
  done
fi
