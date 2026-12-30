# Performance

What makes the game run faster, and how to measure it. Nothing here changes what the game computes: a run of either
build writes the same trace, events and display files.

## Compiled modules (`jit`)

The feature `jit`, on by default in the core, the play-test and the netplay peer, has a play session compile the modules
to machine code (wasmtime, Cranelift), as the releases do. The gate groups (`host`, `loader`, `runtime`) keep the
interpreter (wasmi). `--no-default-features` builds the interpreter for play sessions too:

    cargo build --release --manifest-path core/Cargo.toml                          # compiled
    cargo build --release --manifest-path core/Cargo.toml --no-default-features    # interpreted

`core/src/wasm.rs` names the runtime in use and holds the calls in which the two differ. The compiled code of each module is
kept in a cache directory (`core/src/wasm/cache.rs`: `BTM_CACHE`, else the user's cache directory), so only the first start
of a build compiles.

The compiled runtime has back ends for x86_64, aarch64, riscv64 and s390x only: a build for any other architecture (32-bit
ARM, i686, ...) always interprets, with or without the feature.

## Measuring

`bench/duel.txt` is two computer players on Painted Desert for 9000 ticks (five minutes of play):

    CORE_TIMES=1 core play --game DIR bench/duel.txt --out OUT               # with the presentation module
    CORE_NOPRES=1 CORE_TIMES=1 core play --game DIR bench/duel.txt --out OUT  # the simulation alone

`CORE_TIMES` prints the session's time without the per-call clock of `CORE_PROFILE`, which costs more than a short engine
call does. On the desktop the work was measured on, per tick, without the state hash of the trace:

| | interpreter | compiled |
| --- | ---: | ---: |
| simulation alone | 0.83 ms | 0.27 ms |
| with the presentation module | 2.17 ms | 0.87 ms |

Both builds wrote identical `trace.txt`, `events.txt`, `display.txt`, `ui.txt`, `sound.txt` and `commands.txt`.

`bench/battle.txt` is a large fight instead: 40 ARMSTUMP against 40 CORRAID spawned on Painted Desert and ordered into
each other, 1800 ticks. It is the case a player notices (btm#222), and where the modules' own maths costs most.
`bench/air-battle.txt` adds 16 aircraft a side to a mixed fight of 40 ground units a side; the ignored test `cost` of
`core/tests/tadr_keys.rs` measures the `nottoair` script of `mods/tadr-keys` in it.

## The engine module

What it costs to have the engine's services (the random numbers, the allocators and the event queue) in the engine module
(btm#363, measured for btm#366): `bench/duel.txt` on the core of `main` before the module (b57d623) and on the pull
request's last head (38603bb), the median of five runs each, on a Ryzen 7 9800X3D with Windows. As `CORE_TIMES` prints it, per tick:

| | before | after | |
| --- | ---: | ---: | ---: |
| interpreter, simulation alone | 0.545 ms | 0.558 ms | +2.4% |
| compiled, simulation alone | 0.186 ms | 0.198 ms | +6.5% |
| interpreter, with the presentation module | 1.260 ms | 1.276 ms | +1.3% |
| compiled, with the presentation module | 0.584 ms | 0.594 ms | +1.7% |

That figure is the whole session's time over its ticks, so the load of the match is in it, and most of the loss is there:
391,607 of the 391,659 `GameRand` calls of the run come before the second tick. With the time of a run of one tick
(the median of five runs or more) taken off:

| | load before | load after | tick before | tick after | |
| --- | ---: | ---: | ---: | ---: | ---: |
| interpreter, simulation alone | 2306 ms | 2373 ms | 0.289 ms | 0.294 ms | +1.9% |
| compiled, simulation alone | 901 ms | 982 ms | 0.086 ms | 0.089 ms | +3.5% |
| interpreter, with the presentation module | 2442 ms | 2512 ms | 0.989 ms | 0.997 ms | +0.8% |
| compiled, with the presentation module | 963 ms | 1043 ms | 0.477 ms | 0.478 ms | +0.2% |

The load's 80 ms over those calls is about 0.2 us for each `GameRand`, against the 11 ns of a call from one module to
another. `CORE_PROFILE=1` gives these calls, simulation alone. Its clock is in the times, and after the change it is in them twice, once
for the import and once for the module's slot, so they show which call is dear and not what it costs:

| | calls | interpreter, before | after | compiled, before | after |
| --- | ---: | ---: | ---: | ---: | ---: |
| `GameRand` | 391,659 | 28 ns | 298 ns | 25 ns | 399 ns |
| `RecordSimEvent` | 16,486 | 109 ns | 872 ns | 105 ns | 539 ns |
| `LoadAlloc` | 4,386 | 436 ns | 954 ns | 439 ns | 1008 ns |

Before and after, and on both runtimes, the runs wrote identical files.

## The frames of a live match

A run of the play-test with no window measures each frame: the game's work on it, apart from its wait, and the drawing.
`BTM_FRAME_TIMES=FILE` writes a line for each frame,

    frame tick steps game_us draw_us wait_us operations

where `steps` is the ticks run for the frame and `wait_us` how long the drawing side waited for it, and prints the
median, the 99th percentile and the longest of both times at the end. The percentiles leave out the frames before tick 2,
which load the match; their lines are in the file. A frame that hitches is found there, and `CORE_PROFILE=1` then says
what was called. A frame that follows another with no wait between them, as while a match loads, has a game time
that counts from the same start, so it includes the earlier frame's: the two lines of the load are not to be added.

`bench/brawl150.txt` is 150 units a side fighting in the first player's view from the first tick (in a live match the
`order` lines of the other scenarios are not applied, and the view starts away from their fights):

    BTM_FRAME_TIMES=frames.txt btm-playtest --game DIR --headless --scenario bench/brawl150.txt --size 1920x1080 --frames 600

With `--gpu-renderer --frame-rate 60` and `BTM_SMOOTH=N`, each frame of the battle is drawn in *N* pictures
(`specs/client-lua.md`, section 4.20), without their pacing to a screen. The run then says at the end how long the frames and the pictures
between them took until they were sent, and until the graphics adapter had finished them; a `shot` line takes one of each.

### What a picture costs

The same fight at 1920x1080, 200 frames with `BTM_SMOOTH=2`, before the changes of December 2026 and after them. An i7-10750H,
medians of three runs in milliseconds:

| | Intel UHD Graphics | | GTX 1650 Ti | |
| --- | ---: | ---: | ---: | ---: |
| | before | after | before | after |
| a frame: sent | 6.98 | 4.24 | 6.67 | 4.16 |
| a frame: finished | 10.58 | 8.52 | 6.92 | 4.62 |
| a picture between two: sent | 2.84 | 1.86 | 2.91 | 1.82 |
| a picture between two: finished | 7.66 | 5.73 | 4.01 | 2.75 |

On the processor most of it is reading the operations' text, so an operation is read once for a frame and all its pictures. On an
integrated adapter it is the pixels of the terrain and the models: a shader that asks a texture for its size or divides for each pixel
shows here, and so does blending what lets nothing through.

## Where the modules' time goes

`CORE_PROFILE=1` times each call into a module and each engine call, so it tells which slot is costly but not which
function inside it. The feature `guest-profile` (it implies `jit`, and so needs one of those architectures) samples the modules' wasm stacks instead:

    cargo build --release --manifest-path core/Cargo.toml --features guest-profile
    BTM_GUEST_PROFILE=prof.txt CORE_NOPRES=1 core play --game DIR bench/battle.txt --out OUT

Every `BTM_GUEST_PROFILE_US` microseconds (default 50) of the modules' own code, the stack is taken; `prof.txt` lists each
function with the samples where it was the innermost frame (self) and those where it was anywhere on the stack
(inclusive), by self. A tick that comes while the host runs (an engine call, or the host between module calls) is
dropped, so the samples are module time only. The clock is a thread that spins, so the run takes a core of its own while
it lasts. The game computes the same: the trace of a profiled run is that of an unprofiled one. The engine it makes
differs from the `jit` one (it checks the clock), and the compiled-code cache keeps the two apart.

A module whose build strips its function names (`units` and `weapons` today) shows as `?:#<index>`; the index is that
of the function in the module's own `target/wasm32-unknown-unknown/release/<module>.wasm`, whose name section is
whole (`wasm-tools print` lists the functions with their indices).
