// Wasm harness: node wasm.mjs <variant> <file.wasm>. Same calibration and TSV rows as src/main.rs.
import { readFileSync } from 'node:fs';

const [variant, path] = process.argv.slice(2);
const { instance } = await WebAssembly.instantiate(readFileSync(path), {});
const w = instance.exports;
const NAMES = ['sha256', 'blake3', 'ring-sha256', 'blake3-rayon'];
const SIZES = [64, 1024, 1048, 16 << 10, 64 << 10, 1 << 20, 4 << 20, 64 << 20];
const RUNS = 7, RUN_MS = 150, MAX_MODS = 64, HOOK_RECORD = 1048;

function medianNsPerCall(f) {
  let iters = 1;
  for (;;) {
    const t = performance.now();
    f(iters);
    const ms = performance.now() - t;
    if (ms >= RUN_MS / 4 || iters >= 2 ** 30) {
      iters = Math.max(1, Math.ceil(iters * RUN_MS / Math.max(ms, 1e-6)));
      break;
    }
    iters *= 4;
  }
  f(iters);
  const runs = [];
  for (let i = 0; i < RUNS; i++) {
    const t = performance.now();
    f(iters);
    runs.push((performance.now() - t) * 1e6 / iters);
  }
  runs.sort((a, b) => a - b);
  return runs[RUNS >> 1];
}

const big = w.alloc(SIZES.at(-1));
const records = w.alloc(MAX_MODS * HOOK_RECORD);
const stores = w.alloc(MAX_MODS * 32);
const mask = w.algs();
console.log('variant\talg\tcase\tbytes\tns_per_call\tMB_per_s');
for (let alg = 0; alg < NAMES.length; alg++) {
  if (!(mask & (1 << alg))) continue;
  for (const size of SIZES) {
    const ns = medianNsPerCall((n) => w.run(alg, big, size, n));
    console.log([variant, NAMES[alg], 'hash', size, ns.toFixed(1), (size / ns * 1e3).toFixed(0)].join('\t'));
  }
  for (const mods of [1, 8, 64]) {
    const ns = medianNsPerCall((n) => w.run_tick(alg, mods, records, stores, n));
    const bytes = 40 + mods * (HOOK_RECORD + 32);
    console.log([variant, NAMES[alg], 'tick' + mods, bytes, ns.toFixed(1), (bytes / ns * 1e3).toFixed(0)].join('\t'));
    const nsc = medianNsPerCall((n) => w.run_tickc(alg, mods, big, n));
    console.log([variant, NAMES[alg], 'tickc' + mods, bytes, nsc.toFixed(1), (bytes / nsc * 1e3).toFixed(0)].join('\t'));
  }
}
