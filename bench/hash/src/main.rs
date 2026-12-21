//! Native harness: prints one TSV row per (algorithm, case).
//! Each case is calibrated to about `RUN_MS` per run, warmed up once, then run `RUNS` times;
//! the row reports the median run.

use hash_bench::*;
use std::hint::black_box;
use std::time::Instant;

const RUNS: usize = 7;
const RUN_MS: f64 = 150.0;

fn median_ns_per_call(mut f: impl FnMut(u32) -> u32) -> f64 {
    let mut iters = 1u32;
    loop {
        let t = Instant::now();
        black_box(f(iters));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if ms >= RUN_MS / 4.0 || iters >= 1 << 30 {
            iters = ((iters as f64 * RUN_MS / ms.max(1e-6)).ceil() as u32).max(1);
            break;
        }
        iters *= 4;
    }
    black_box(f(iters));
    let mut runs: Vec<f64> = (0..RUNS)
        .map(|_| {
            let t = Instant::now();
            black_box(f(iters));
            t.elapsed().as_secs_f64() * 1e9 / iters as f64
        })
        .collect();
    runs.sort_by(f64::total_cmp);
    runs[RUNS / 2]
}

fn main() {
    let variant = std::env::args().nth(1).unwrap_or_else(|| "native".into());
    let only: Option<Vec<String>> = std::env::args().nth(2).map(|s| s.split(',').map(String::from).collect());
    let mut big = vec![0u8; *SIZES.last().unwrap()];
    fill(&mut big, 1);
    let mut records = vec![0u8; MAX_MODS * HOOK_RECORD];
    fill(&mut records, 2);
    let mut stores = vec![0u8; MAX_MODS * 32];
    fill(&mut stores, 3);

    println!("variant\talg\tcase\tbytes\tns_per_call\tMB_per_s");
    for alg in available() {
        if only.as_ref().is_some_and(|o| !o.iter().any(|n| n == name(alg))) {
            continue;
        }
        for &size in SIZES {
            if alg == BLAKE3_RAYON && size < (4 << 20) {
                continue;
            }
            let data = &big[..size];
            let ns = median_ns_per_call(|n| {
                let mut acc = 0u32;
                for _ in 0..n {
                    acc = acc.wrapping_add(hash(alg, black_box(data)) as u32);
                }
                acc
            });
            println!("{variant}\t{}\thash\t{size}\t{ns:.1}\t{:.0}", name(alg), size as f64 / ns * 1e3);
        }
        if alg == BLAKE3_RAYON {
            continue;
        }
        for mods in [1usize, 8, 64] {
            let ns = median_ns_per_call(|n| {
                let mut acc = 0u32;
                for _ in 0..n {
                    acc = acc.wrapping_add(tick(alg, mods, black_box(&records), black_box(&stores)) as u32);
                }
                acc
            });
            let bytes = 40 + mods * (HOOK_RECORD + 32);
            println!("{variant}\t{}\ttick{mods}\t{bytes}\t{ns:.1}\t{:.0}", name(alg), bytes as f64 / ns * 1e3);
            let ns = median_ns_per_call(|n| {
                let mut acc = 0u32;
                for _ in 0..n {
                    acc = acc.wrapping_add(tick_contiguous(alg, mods, black_box(&big)) as u32);
                }
                acc
            });
            println!("{variant}\t{}\ttickc{mods}\t{bytes}\t{ns:.1}\t{:.0}", name(alg), bytes as f64 / ns * 1e3);
        }
    }
}
