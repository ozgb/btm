#!/bin/sh
# Builds every variant and prints all results as TSV. Single-threaded runs are pinned to CPU ${CPU:-2}
# (a P-core on the machine in RESULTS.md); pick one of your own fastest cores.
set -eu
cd "$(dirname "$0")"
CPU=${CPU:-2}
NODE=${NODE:-node}
export RUSTC_WRAPPER=
cargo build --release --features ring,rayon --target-dir target/fast
cargo build --release --features sha2-soft,blake3-pure --target-dir target/soft
cargo build --release --features blake3-portable --target-dir target/portable
cargo build --release --lib --target wasm32-unknown-unknown --target-dir target/wasm
RUSTFLAGS='-C target-feature=+simd128' \
  cargo build --release --lib --target wasm32-unknown-unknown --features blake3-wasm-simd --target-dir target/wasm-simd
taskset -c "$CPU" target/fast/release/hash-bench native sha256,blake3,ring-sha256
target/fast/release/hash-bench native blake3-rayon | tail -n +2
taskset -c "$CPU" target/soft/release/hash-bench native-soft | tail -n +2
taskset -c "$CPU" target/portable/release/hash-bench native-portable blake3 | tail -n +2
taskset -c "$CPU" "$NODE" wasm.mjs wasm target/wasm/wasm32-unknown-unknown/release/hash_bench.wasm | tail -n +2
taskset -c "$CPU" "$NODE" wasm.mjs wasm-simd128 target/wasm-simd/wasm32-unknown-unknown/release/hash_bench.wasm | tail -n +2
