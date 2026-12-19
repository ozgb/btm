# Lua as a module: findings of the trial

Mod scripts run in PUC Lua 5.4, built as a WebAssembly module and run by the engine like any other module: under wasmi, or wasmtime with the `jit` feature, with fuel, in the module sandbox, and named by digest in a replay. The human decided this on 2026-12-19 (#251). Native Lua in the host was ruled out.

This page records the trial that showed it works, and what the game's Lua module still needs. The trial's code is in `tools/luaspike/`. It is throwaway code, and nothing in the game builds it.

## Summary

- Lua 5.4.9 builds for wasm32 and runs under wasmi 2.0.3 and wasmtime 51, the versions `core` uses.
- **Errors work without wasm exception handling**, which wasmi lacks (wasmi issue #1037). A throw starts a Binaryen Asyncify unwind, and the unwind stops at the one function left out of Asyncify. Nothing is ever rewound. See "How errors unwind".
- Coroutines, `pcall`, `xpcall`, errors raised from C, both kinds of stack overflow, to-be-closed variables and garbage collection give **byte-identical** results on native Lua, wasmi and wasmtime. So do number formatting, the maths functions and the order `pairs` walks a table.
- **Speed:** on wasmi, with Asyncify and fuel, one hook call costs about 1.2 µs, and one `nottoair` check inside a batched hook costs 140 to 400 ns. With `jit`, the figures are 0.3 µs and 20 to 50 ns. Batched hooks (#199, part 4) are essential: one call per check would cost more than a whole tick in a large battle.
- **Determinism needs six settings in the build**, listed under "Determinism". One of them, the C call limit, must be 100 and not Lua's 200, or wasmi traps where the other runtimes raise a catchable error.
- The module is 458 KB with Asyncify and fuel (149 KB gzipped), against 243 KB without Asyncify.

## Reproducing it

Tools: clang 22 with the wasm32 target (22.1.8 here), `wasm-opt` from Binaryen 133, `wasm-tools`, python3, curl and cargo.

```sh
tools/luaspike/build.sh run
```

The script downloads three files into `tools/luaspike/work/` and checks their SHA-256 sums:

- Lua 5.4.9;
- the wasi-sdk 35 sysroot (wasi-libc);
- wasi-sdk 35's `libclang_rt` builtins.

It then builds and runs:

| Build | What it is |
| --- | --- |
| `native` | Lua and the benchmark as a native program, the reference |
| `plain.opt.wasm` | The module without Asyncify. Any error traps, so it measures what Asyncify costs |
| `async.opt.wasm` | The module with Asyncify unwinding |
| `async.fuel.wasm` | The same, stripped and metered by `tools/wasm_fuel.py` (rule v1). This is the configuration the game would ship |

The harness (`tools/luaspike/harness`) loads a module, gives each WASI import a stub (the clock reads 0, everything else answers "not supported"), and times calls into the module's exports. It runs the wasmi build with a quarter of the iterations.

## The build recipe

### Sources

Compiled: `lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm lundump lvm lzio lauxlib lbaselib lcorolib lmathlib lstrlib ltablib lutf8lib`.

Left out: `lua.c`, `luac.c`, `linit.c` and the io, os, package and debug libraries. `bench.c` opens base, table, string, math and coroutine itself.

### Configuration

`tools/luaspike/src/spike.h` is force-included into every Lua source file (`-include`). Lua checks `#if !defined(...)` before each of these, so no Lua source file is edited.

| Macro | Value | Why |
| --- | --- | --- |
| `luai_makeseed` | a constant | Stock Lua seeds string hashing from the time and from addresses |
| `l_randomizePivot` | `0` | Stock `table.sort` picks its pivot from `clock()` and `time()` |
| `lua_getlocaledecpoint` | `'.'` | The decimal point must not follow a locale |
| `strcoll` | `strcmp` | String comparison must not follow a locale |
| `LUAI_MAXCCALLS` | `100` | See "Determinism" |
| `l_noret` | `void` | With `noreturn`, clang may place `unreachable` after a throw, and the Asyncify throw returns while unwinding |
| `LUAI_THROW`, `LUAI_TRY`, `luai_jmpbuf` | `rt.c`'s functions | See "How errors unwind" |
| `l_signalT` | `int` | wasi-libc has no `<signal.h>` |

`src/shim/setjmp.h` is an empty header found before the sysroot's: `ldo.c` includes `<setjmp.h>`, which wasi-libc refuses without exception handling.

### Compiling and linking

- Compile: `--target=wasm32-wasip1 --sysroot=<wasi-sysroot> -O2 -mcpu=mvp -msign-ext -mbulk-memory -mmutable-globals`.
- Link: `-nostartfiles -Wl,--no-entry`, one `-Wl,--export=` per entry point, and `-Wl,-z,stack-size=1048576`. `-resource-dir` points at a directory where clang finds the builtins under `lib/wasm32-unknown-wasip1/`.
- `src/sp.s` reads and writes `__stack_pointer`, which C can't name.

### Binaryen and fuel

```sh
wasm-opt async.wasm --asyncify \
  --pass-arg=asyncify-removelist@spike_try \
  --pass-arg=asyncify-imports@wasi_snapshot_preview1.none \
  -O3 -o async.opt.wasm
wasm-opt async.opt.wasm --strip-debug --strip-producers -o async.strip.wasm
tools/wasm_fuel.py async.strip.wasm -o async.fuel.wasm
```

- `--asyncify` must run before any `wasm-opt` inlining, in the same command, so that `spike_try` still exists by name.
- `asyncify-imports` names the imports that may unwind. Naming one that doesn't exist means none may, so the WASI imports don't widen the instrumentation. In the game, the module's engine imports must stay off this list too.
- Metering runs last, so that its counts follow rule v1 on the final code.

## How errors unwind

Lua raises an error with `LUAI_THROW` and catches it with `LUAI_TRY`, normally `longjmp` and `setjmp`. In wasm, `setjmp` needs the exception-handling proposal, and wasmi 2.0.3 doesn't implement it. The trial replaces both (`src/rt.c`):

1. `LUAI_TRY` calls `spike_try(f, L, ud)`, which records `__stack_pointer` and calls `f(L, ud)`. Lua uses `LUAI_TRY` in one place only, `luaD_rawrunprotected`, where `f` and `ud` are its locals.
2. `LUAI_THROW` calls `spike_throw()`, which sets a flag and calls `asyncify.start_unwind`. `luaD_throw` has already stored the status.
3. Asyncify returns from every instrumented frame, saving its locals in a buffer.
4. `spike_try` is in `asyncify-removelist`, so it isn't instrumented, and the unwind ends when `f` returns to it. It sees the flag, calls `asyncify.stop_unwind`, restores `__stack_pointer` (the unwound frames never ran their epilogues), and returns. `luaD_rawrunprotected` then returns the status, as it would after a `longjmp`.

What follows from this:

- **Nothing is rewound.** The saved locals are discarded, so the rewind half of Asyncify is never used. An error costs only the unwind.
- **Yields work too.** A Lua 5.4 coroutine yields from inside C by throwing to its `resume`, so yields use the same path.
- **The buffer bounds the unwind.** It must hold the locals of every frame between the throw and the nearest `spike_try`. That is bounded by `LUAI_MAXCCALLS`. The trial uses 1 MiB. Asyncify traps if the buffer overflows.
- **`spike_try` must stay a real function:** `noinline` in C, and named in the removelist.
- **The cost is spread over every call.** Lua calls C functions and its allocator through function pointers, and Asyncify must assume any indirect call can unwind. So almost the whole interpreter is instrumented, and every call pays a state check afterwards. This is the +15 to 100% in the table below.

## Results

One machine: an Intel Core Ultra 9 275HX, on Fedora 44 with Linux 7.2. Repeated runs vary by 10 to 30%, so read the ratios, not the last digit.

The benchmark is a `nottoair`-style hook (#196). `FilterTargets(weapon, n)` looks up `WeaponDefs[weapon].custom.nottoair` once per call. For a `nottoair` weapon, it then checks each of *n* candidates.

| Measurement | Native | wasmtime, no Asyncify | wasmtime, Asyncify | wasmtime, Asyncify and fuel | wasmi, no Asyncify | wasmi, Asyncify | wasmi, Asyncify and fuel |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| One raise: host call, `pcall`, early return | 0.03 µs | 0.25 µs | 0.29 µs | 0.30 µs | 0.68 µs | 0.99 µs | 1.17 µs |
| Per candidate, one C call each (`flying(i)`, `answer(i, v)`) | 17 ns | 32 ns | 46 ns | 49 ns | 248 ns | 383 ns | 395 ns |
| Per candidate, read from a Lua table | 6 ns | 10 ns | 19 ns | 20 ns | 101 ns | 126 ns | 138 ns |
| `pcall` with no error | 0.02 µs | 0.04 µs | 0.06 µs | 0.07 µs | 0.33 µs | 0.49 µs | 0.58 µs |
| `pcall` that catches an error | 0.09 µs | traps | 0.15 µs | 0.17 µs | traps | 3.4 µs | 3.9 µs |
| General Lua: a loop, a sort, strings, tables | 10 ms | 13 ms | 18 ms | 19 ms | 89 ms | 114 ms | 121 ms |

**An example, with assumed numbers, not measured ones:** a large battle makes 30,000 candidate checks a tick, in 1,500 hook raises.

| | Batched | One raise per check |
| --- | ---: | ---: |
| wasmi | 1,500 × 1.2 µs + 30,000 × 140 ns ≈ 6 ms | 30,000 × 1.2 µs ≈ 36 ms |
| wasmtime (`jit`) | about 1 ms | |

A tick lasts 33 ms at 30 ticks a second, and the whole simulation takes about 0.83 ms a tick on wasmi today (#233). So one raise per check costs more than the whole tick, and batching is essential. The real number of checks still has to be measured in the engine (#196).

Reading candidates from a Lua table was three times faster than one C call per candidate. But the trial filled the table once, at load. What it costs the engine to fill a table each raise wasn't measured. That cost decides how a batched hook should hand its list to Lua.

## Determinism

Byte-identical on native Lua (x86-64, glibc), wasmi and wasmtime:

- `string.format('%.17g')` of `0.1`, `1/3`, `π × 10¹⁰`, `2⁵³ + 1`, `-0`, `inf` and `123456789.123`;
- `tostring(0.1)`, and the smallest denormal;
- `math.sin(1)`, `math.exp(1.5)`, `math.log(10)` and `1.1 ^ 7.3`;
- the order `pairs` walks a table with 20 string keys;
- every result of the error and coroutine tests.

Inside the module, the maths and formatting come from wasi-libc, so they don't depend on the host. Native Lua happened to agree here. On another libm it may not, which is one reason native Lua was ruled out.

What the build has to fix:

| Source of difference | Fix in the trial | In the game |
| --- | --- | --- |
| String-hash seed | `luai_makeseed` is a constant | The same. A constant also fixes `pairs` order for string keys |
| `table.sort` pivot | `l_randomizePivot` is `0` | The same |
| `math.random`'s first seed (`time(NULL)` in `lmathlib.c`) | The harness's clock reads 0 | Draw from the synced hook stream (#199). Synced scripts must not seed from anything else |
| Locale: `strcoll`, the decimal point | `strcmp`, `'.'` | The same |
| C call depth | `LUAI_MAXCCALLS` 100 | The same, and stated in the spec. See below |
| NaN bit patterns | Not handled | Run core's NaN rewrite (`crate::nan`) on this module, as on the others |

**Why `LUAI_MAXCCALLS` must be 100.** Each nested C-level call (a `pcall` calling a `pcall`, say) costs several wasm frames. wasmi's default limit, which `core` keeps, is 1,000 frames. At Lua's default of 200, and also at 150, the deep-recursion test traps on wasmi, while wasmtime and native Lua raise Lua's catchable "C stack overflow". The same script would then end differently on different hosts. At 100, Lua's own error comes first everywhere. Scripts can see this limit, so it is behaviour, and the spec must state it.

## What the game's Lua module still needs

In rough order. Each item is a decision for `specs/hooks.md` (#199) or for the module's own spec, so that the module can be rebuilt from `specs/` alone.

1. **Where Lua's memory lives.** The trial gave Lua its own wasm memory, grown with `memory.grow`. The game's modules share one memory, each with a fixed window and a 4,096-byte stack (`core/manifest.json`). The trial needed a 1 MiB stack, and Lua's heap runs to megabytes. There are two ways:
   - **its own memory:** a separate instance memory, reading engine state through imports. It is simple, but it sits outside the shared memory that saves and hashes cover today;
   - **an arena in the shared memory:** a region sized when the mod set is resolved (#249, and #11's mod state), with `lua_newstate` given an allocator over that arena and no `memory.grow`. It fits the module ABI, saves and hashing, but the region's size becomes part of the mod set.

   Either way, the module's manifest declares a much larger stack than 4,096 bytes.
2. **No WASI imports.** The trial's module still imports 12 WASI functions: `clock_time_get`, `fd_close`, `fd_fdstat_get`, `fd_fdstat_set_flags`, `fd_prestat_get`, `fd_prestat_dir_name`, `fd_read`, `fd_renumber`, `fd_seek`, `fd_write`, `path_open` and `proc_exit`. They come from `lauxlib.c`'s file loading, `print`, `time()` and `abort()`. The game module should import only engine services. Leave out or replace `luaL_loadfilex` and `print`, and seed `math.random` from the hook stream.
3. **libc built with the module flags.** The wasi-sdk sysroot is built with clang's default wasm features, which include non-trapping float-to-int. The modules build with `-mno-nontrapping-fptoint` (`core/manifest.json`). Build wasi-libc, or a smaller libc with only what Lua uses (allocator, strings, `snprintf`, `strtod`, maths), with the module flags, and pin it.
4. **Limits.**
   - **Instruction limit:** a count hook (`lua_sethook` with `LUA_MASKCOUNT`) raises a catchable Lua error after a fixed number of Lua instructions. It counts the same on every host.
   - **Fuel** stays as the backstop. A fuel trap stops the module partway through Lua code, so Lua's heap can't be trusted afterwards. The spec must say what happens then: restore the module's memory from before the call, or drop the mod for the rest of the match. Either way the hook takes the engine's answer.
   - **Memory limit:** the allocator refuses past a fixed size, which gives a catchable "not enough memory" error.
5. **Libraries and loading.** Say which libraries synced scripts get and which unsynced scripts get. Load only text chunks (`load` with mode `"t"`): Lua's binary chunks aren't safe to load from untrusted sources.
6. **One Lua state or several.** One state per mod isolates mods and makes "a mod writes only its own data" (#199) natural. One state for all of them, with an environment per mod, uses less memory.
7. **The hook entry points.** One export per hook kind, taking a list in memory and writing a list of answers (#199, parts 1 and 4). Measure how much it costs to fill a Lua table from the list, against per-item calls, before fixing the API.
8. **Saves and hashes.** With an arena, a save copies it whole, which also keeps `pairs` order. Say what the sync hash covers: the whole arena, or only the script store (#199, part 5).
9. **Pinned tools.** Lua 5.4.9, clang 22.1.8, Binaryen 133 and the libc version. A replay names the built module by digest, so the pins matter for rebuilding the module and checking its digest, not for playing a replay.

## Not covered by the trial

- Running inside the engine, with real hooks, real state reads and a real large battle.
- The browser host. It runs the same module, so it should give the same results, but nobody ran it there.
- aarch64 hosts. The module is the same bytes, but nobody ran it there.
- The cost of building Lua tables from engine data each raise.
- Save and load in the middle of a match.

## Files

| Path | What it is |
| --- | --- |
| `tools/luaspike/build.sh` | Downloads, builds and, with `run`, runs everything |
| `tools/luaspike/src/spike.h` | Lua configuration, force-included |
| `tools/luaspike/src/rt.c`, `sp.s` | Asyncify error unwinding, and stack pointer access |
| `tools/luaspike/src/shim/setjmp.h` | An empty `<setjmp.h>` |
| `tools/luaspike/src/bench.c` | The module's exports, the benchmark script and the tests |
| `tools/luaspike/src/native_main.c` | The native reference program |
| `tools/luaspike/harness/` | A Rust program that runs a module under wasmi or wasmtime |
