# Sync hash benchmark: SHA-256 vs BLAKE3

For the per-tick sync hash with mods on (#251). Content addresses (file, mod and mod-set digests) are
SHA-256 already; this asks which hash the sync hash should use.

> **Outcome (2026-12-21):** the sync hash `H_sync` is BLAKE3. Arenas are not all hashed on the 30th tick: each is hashed once every 30 ticks, spread over the window by mod index (tick *t* hashes the mods with *i* mod 30 = *t* mod 30), and only up to its allocator's in-use mark. The per-tick input is one contiguous span of the mod region. The final rule is in `specs/mods.md` (#282, sections 3.5 and 5.3); the conclusion below predates it. This branch is kept for reference and re-running, not for merging.

## Setup

- Intel Core Ultra 9 275HX (8 P-cores + 16 E-cores, 24 threads), has SHA-NI, AVX2, no AVX-512. Fedora 44.
  Single-threaded runs pinned to one P-core (`taskset -c 2`); frequency not fixed.
- rustc 1.100.1 (20ddd0171 2026-11-25); node v24.24.0 (V8, standing in for a browser JIT); blake3 1.8.9, sha2 0.10.9, ring 0.17.14, rayon-core 1.13.0.
- Harness (`src/main.rs`, `wasm.mjs`): each case calibrated to about 150 ms a run, one warm-up run, 7 runs,
  median; inputs behind `black_box`. MB/s is 10^6 bytes per second, per core. `./run.sh` reproduces everything.
- Variants, each its own build because Cargo unifies features:
  - **SHA-256 SHA-NI**: `sha2 0.10` default; `cpufeatures` picks the SHA-NI path at run time.
  - **SHA-256 soft**: `sha2` feature `force-soft`, the portable code every CPU without SHA extensions runs
    (older x86, ARM cores without the crypto extension) and the same code wasm gets.
  - **ring SHA-256**: `ring 0.17` (assembly). Native only: on wasm32-unknown-unknown it needs `getrandom`'s
    `js` feature, and its wasm path is portable C anyway, so it is not measured there.
  - **BLAKE3 SIMD**: `blake3 1` default (C/assembly, AVX2 picked at run time).
  - **BLAKE3 `pure`**: what `net` and `netplay` use. `pure` only drops the C and assembly: the Rust
    SSE4.1/AVX2 intrinsics are still picked at run time, so it is still SIMD.
  - **BLAKE3 portable**: `pure` plus `no_sse2,no_sse41,no_avx2,no_avx512`: no SIMD at all.
  - **wasm**: the same code built for `wasm32-unknown-unknown` and run under node. **wasm simd128**: built with
    `-C target-feature=+simd128` and blake3's `wasm32_simd` feature (828 v128 instructions in the module,
    none in the plain one). simd128 does nothing for SHA-256 (identical numbers), so it is shown once.

## Throughput (MB/s, one core)

| size | SHA-256 SHA-NI | SHA-256 soft | ring SHA-256 | BLAKE3 SIMD | BLAKE3 `pure` | BLAKE3 portable | wasm SHA-256 | wasm BLAKE3 | wasm BLAKE3 simd128 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 64 B | 1823 | 292 | 1257 | 1860 | 1808 | 1270 | 253 | 1026 | 1495 |
| 1 KiB | 4495 | 576 | 4306 | 1594 | 1556 | 1388 | 515 | 1286 | 1410 |
| 1048 B | 4607 | 593 | 4413 | 1500 | 1432 | 1244 | 521 | 1161 | 1296 |
| 16 KiB | 4994 | 592 | 4991 | 7047 | 5992 | 1317 | 553 | 1227 | 2804 |
| 64 KiB | 5004 | 546 | 5013 | 7179 | 6140 | 1309 | 539 | 1227 | 2818 |
| 1 MiB | 5039 | 529 | 5022 | 7213 | 6228 | 1308 | 535 | 1226 | 2806 |
| 4 MiB | 5043 | 532 | 5020 | 7088 | 6144 | 1307 | 535 | 1225 | 2742 |
| 64 MiB | 4142 | 532 | 4237 | 6400 | 5347 | 1296 | 534 | 1212 | 2471 |

BLAKE3 multi-threaded (`update_rayon`, 24 threads, not pinned, native only):

| size | time | MB/s |
|---|---:|---:|
| 4 MiB | 99.8 µs | 42035 |
| 64 MiB | 1.34 ms | 50099 |

## Time per call

| size | SHA-256 SHA-NI | SHA-256 soft | ring SHA-256 | BLAKE3 SIMD | BLAKE3 `pure` | BLAKE3 portable | wasm SHA-256 | wasm BLAKE3 | wasm BLAKE3 simd128 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 64 B | 35 ns | 219 ns | 51 ns | 34 ns | 35 ns | 50 ns | 253 ns | 62 ns | 43 ns |
| 1 KiB | 228 ns | 1.8 µs | 238 ns | 643 ns | 658 ns | 738 ns | 2.0 µs | 796 ns | 726 ns |
| 1048 B | 228 ns | 1.8 µs | 238 ns | 699 ns | 732 ns | 842 ns | 2.0 µs | 903 ns | 809 ns |
| 16 KiB | 3.3 µs | 27.7 µs | 3.3 µs | 2.3 µs | 2.7 µs | 12.4 µs | 29.6 µs | 13.4 µs | 5.8 µs |
| 64 KiB | 13.1 µs | 120.1 µs | 13.1 µs | 9.1 µs | 10.7 µs | 50.1 µs | 121.6 µs | 53.4 µs | 23.3 µs |
| 1 MiB | 208.1 µs | 1.98 ms | 208.8 µs | 145.4 µs | 168.4 µs | 801.8 µs | 1.96 ms | 854.9 µs | 373.7 µs |
| 4 MiB | 831.7 µs | 7.88 ms | 835.5 µs | 591.8 µs | 682.7 µs | 3.21 ms | 7.83 ms | 3.42 ms | 1.53 ms |
| 64 MiB | 16.20 ms | 126.12 ms | 15.84 ms | 10.49 ms | 12.55 ms | 51.77 ms | 125.60 ms | 55.35 ms | 27.16 ms |

## The per-tick hash, measured (µs)

The mod-set digest (32 B), base sync hash (8 B), then per mod its 1048-byte hook state record and 32-byte
cached store digest. *Streamed* feeds each piece to the hasher in turn; *contiguous* hashes the same bytes
laid out side by side in one call. BLAKE3 only uses SIMD across 1 KiB chunks it is given at once, so it needs
the contiguous layout; SHA-256 does not care.

| mods (bytes) | layout | SHA-256 SHA-NI | SHA-256 soft | BLAKE3 SIMD | BLAKE3 `pure` | BLAKE3 portable | wasm SHA-256 | wasm BLAKE3 | wasm BLAKE3 simd128 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 (1120 B) | streamed | 0.27 | 1.97 | 0.78 | 0.79 | 0.92 | 2.16 | 1.01 | 0.92 |
| 1 (1120 B) | contiguous | 0.24 | 1.87 | 0.72 | 0.76 | 0.88 | 2.18 | 0.95 | 0.84 |
| 8 (8680 B) | streamed | 1.87 | 15.25 | 5.70 | 5.86 | 6.80 | 16.23 | 7.38 | 6.64 |
| 8 (8680 B) | contiguous | 1.75 | 14.27 | 1.57 | 1.81 | 6.63 | 16.23 | 7.14 | 3.38 |
| 64 (69160 B) | streamed | 14.76 | 120.92 | 45.37 | 46.43 | 54.13 | 128.99 | 59.53 | 52.69 |
| 64 (69160 B) | contiguous | 13.75 | 122.46 | 10.81 | 13.11 | 52.77 | 128.94 | 56.58 | 26.08 |

## Scenario cost (ms per tick; budget 33 ms a tick, the whole simulation about 0.83 ms on wasmi)

(a) is the best of the two layouts above. (b) is added to (a) on a tick that writes the store. (c) and (d)
hash each arena whole on every 30th tick; *amortised* is that cost spread over 30 ticks (what spreading the
work over the window would cost every tick).

| | SHA-256 SHA-NI | SHA-256 soft | BLAKE3 SIMD | BLAKE3 `pure` | BLAKE3 portable | wasm SHA-256 | wasm BLAKE3 | wasm BLAKE3 simd128 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| (a) 1 mod, no store write | 0.0002 | 0.0019 | 0.0007 | 0.0008 | 0.0009 | 0.0022 | 0.0009 | 0.0008 |
| (a) 8 mods, no store write | 0.0017 | 0.014 | 0.0016 | 0.0018 | 0.0066 | 0.016 | 0.0071 | 0.0034 |
| (a) 64 mods, no store write | 0.014 | 0.12 | 0.011 | 0.013 | 0.053 | 0.13 | 0.057 | 0.026 |
| (b) + one 64 KiB store digest | 0.013 | 0.12 | 0.0091 | 0.011 | 0.050 | 0.12 | 0.053 | 0.023 |
| (b) + one 1 MiB store digest | 0.21 | 2.0 | 0.15 | 0.17 | 0.80 | 2.0 | 0.85 | 0.37 |
| (c) 1 × 4 MiB arena, 30th tick | 0.83 | 7.9 | 0.59 | 0.68 | 3.2 | 7.8 | 3.4 | 1.5 |
| (c) 8 × 4 MiB arena, 30th tick | 6.7 | 63 | 4.7 | 5.5 | 26 | 63 | 27 | 12 |
| (c) 64 × 4 MiB arena, 30th tick | 53 | 504 | 38 | 44 | 205 | 501 | 219 | 98 |
| (c) 1 × 4 MiB arena, amortised /30 | 0.028 | 0.26 | 0.020 | 0.023 | 0.11 | 0.26 | 0.11 | 0.051 |
| (c) 8 × 4 MiB arena, amortised /30 | 0.22 | 2.1 | 0.16 | 0.18 | 0.86 | 2.1 | 0.91 | 0.41 |
| (c) 64 × 4 MiB arena, amortised /30 | 1.8 | 17 | 1.3 | 1.5 | 6.8 | 17 | 7.3 | 3.3 |
| (d) one 64 MiB arena, 30th tick | 16 | 126 | 10 | 13 | 52 | 126 | 55 | 27 |
| (d) one 64 MiB arena, amortised /30 | 0.54 | 4.2 | 0.35 | 0.42 | 1.7 | 4.2 | 1.8 | 0.91 |

## Conclusion

1. Per-tick work without arenas is negligible either way: 64 mods cost 0.01-0.13 ms, a 1 MiB store rewrite 0.15-2 ms. Hook records are small, where SHA-NI is 3x faster than BLAKE3, and that only covers native hosts that have SHA-NI.
2. Whole arenas every 30th tick dominate and break the 33 ms budget with any hash: 64 x 4 MiB costs 38 ms native BLAKE3, 53 ms SHA-NI, about 100 ms wasm BLAKE3 simd128, 500 ms software or wasm SHA-256. So arena hashing needs a mitigation whatever the hash: spread each arena over the 30-tick window, hash only the part of the arena in use, or keep per-page digests recomputed only for written pages (the same idea as the store's cached digest).
3. On large inputs BLAKE3 is 1.4x faster than SHA-NI, 11-13x faster than software SHA-256 on SIMD-capable native hosts, and 2.3x (plain) to 5.1x (simd128) faster in the browser, where no SHA hardware is reachable. With spreading, 64 x 4 MiB costs 3.3 ms a tick on wasm simd128 BLAKE3 against 17 ms on wasm SHA-256 (half the tick).
4. Recommendation: **BLAKE3 for the sync hash** (feed the mod region contiguously, build the browser core with simd128), SHA-256 for content addresses, and arena hashing spread or dirty-page based in either case. If one hash is a hard requirement, SHA-256 works only with the dirty-page mitigation, and the browser stays about 5x slower on arenas.
5. Trade-off: two hashes mean two algorithms in the core and in specs/ (an implementor needs both), but no new crate for btm: `blake3` is in `net` and `netplay` and `sha2` in `files` already. The sync hash is never published, so it need not be Nostr-native; one hash would only save that spec and code surface, at a 2.3-5x cost on browser arenas and 11-13x on non-SHA-NI CPUs.
