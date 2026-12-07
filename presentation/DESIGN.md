# The battle view of the presentation module: design

Source: `specs/presentation-battle.md` (the spec; chapters 4.A to 4.E), `specs/presentation-sound.md` (the sound part, already in
`src/lib.rs`), the kit in `/data` (`docs/presentation-interface.md`, `docs/presentation-gate.md`, `docs/display-log.md`,
`docs/files-gate.md`, `docs/module-abi.md` section 17, `interfaces/presentation.h`, `interfaces/view.h`).

The module is `no_std` Rust for wasm32 (`build.sh`). It makes display calls (`crate::display::*`), sound calls, interface calls
(`Scroll`, `View`) from the frame input. The gate compares the `battle` scope (items on `screen` with a clip inside
`128 32 640 448`) frame by frame: count, ordered digest, set digest. Names go to the host spelled raw (a space is a space: the host
writes `%20`).

## Hard limits

* **The window** is 32 KiB (data, bss, stack 4096) at 688128..720896. It holds the sound part's tables and **every string literal
  and const table of the module**. `build.sh` prints `__stack_pointer`; it must stay inside the window. About 10 KB are free for
  the battle view: do not add `static` arrays; keep literals short; build names with `mem::Sb`. **The stack is 4096 bytes**: no big
  local arrays (use `mem::tmp_alloc` or a region), no deep recursion.
* **All state lives in the presentation memory** (`mem::PM`, 64 MiB at 0x151a0000, zero at the start): each part has a region
  (`R_A`, `R_B`, `R_C`, `R_E`, `R_D`, see `mem.rs`) at whose start it puts its state struct (`#[repr(C)]`, accessed through a
  `&'static mut` made from the address); big tables come from the permanent arena `mem::alloc` (zeroed, reset when a match is set
  up) and scratch from `mem::tmp_alloc` with `tmp_mark`/`tmp_release`. State that has to be reset at a match start is reset by the
  part's `match_start`.
* **Fuel** (1 per function entry and per loop iteration, 2^31 a call) is no concern, but the files service costs host time: read a
  file once (`fs::cached` keeps it for the match), never in a per-frame loop.
* Integer widths and rounding are the spec's (section 5): wrapping 32-bit arithmetic (`wrapping_*`) where positions are 16.16.

## Files of the crate

| File | What |
|---|---|
| `lib.rs` | the sound part (specs/presentation-sound.md), the imports, `Load`, `Frame`, `Shutdown`; `draw()` is the view stream |
| `frame.rs` | the order of a frame (4.D.1) and accessors of the frame input; calls the parts' hooks |
| `mem.rs` | the memory map, `G` (the globals: frame, tick, steps, view, map name, draw counts), readers/writers at addresses, arenas, `Sb` |
| `view.rs` | byte offsets of every field of `PlayerView` and its row structs (`V_*`, `U_*`, `F_*` ...) |
| `fs.rs` | whole-file reads, the cache, directory listings |
| `tdf.rs` | TDF files as a tree (`Tdf::sec`, `get`, `int`; the last value of a key wins) |
| `formats.rs` | GAF (`Gaf`, `GafEntry`), 3DO (`Tdo`, `Piece`, `walk`), COB (`Cob`) readers |
| `defs.rs` | unit type table (`unit(idx)`, `model(idx)`, `has_script`), movement classes, weapons by `ID`, the mission file and its schema, the map's height grid and `ground(x, z)` |
| `math.rs` | `sqrt` (correctly rounded), `sincos`, `ScaleSin/Cos`, `turn2/turn3`, `whole`, `s16` |
| `a.rs` | chapter 4.A: frame order, terrain, selection boxes, order overlays, message log, debug text, banners |
| `b.rs` | chapter 4.B: feature table and drawing, fog, sight test, animation clock |
| `c.rs` | chapter 4.C: units' `model`/`cargo` items, pose angles, kept pictures |
| `d.rs` | chapter 4.D: particles, projectiles, explosions, debris, exploded pieces |
| `e.rs` | chapter 4.E: camera, input queues, minimap |

## The frame (frame.rs)

`Frame` (lib.rs) fills `mem::g()` (`frame`, `tick`, `steps`, `base = tick - steps`, `view`, `match_event`, `input`), calls
`FrameBegin`, the sound part's match-load stop, then `frame::run()`:

1. the load's frame (the first frame with tick-0 events and no view) calls `battle_load_frame()`: `perm_reset`, then each part's
   `match_start()`; the first frame with a view calls `battle_first_view()`: `defs::build_all()` (unit table by game type,
   map heights, schema), `b::match_start()`, `e::first_view()`;
2. the events with `tick <= base` (step 0) go through `dispatch`: `sound_event`, then `a::event`, `d::event`, `e::event` (each takes
   the kinds it owns);
3. `speech_and_inputs()` (sound part), `e::frame_start()`, `a::inputs()`, `c::apply_poses()`;
4. for each tick `t` of the frame: its events through `dispatch`, `e::camera_step(t)` (follow, approach, shake with its two
   draws, clamp, the `Scroll` record), `d::step(t)` (the particle step), then the `View(t, draws)` record when the count of
   draws changed;
5. `e::frame_keys()`, then, when the frame has a view, `d::frame_creations()` and `a::draw_frame()`, then `a::frame_end()`.

Every draw from the view stream is `crate::draw()` (it counts into `g().draws`; `frame.rs` reports the total at the end of each
tick, so draws made outside a tick fall into the next tick's record as the spec wants).

`a::draw_frame()` (4.A.2 stage table) calls the parts' stage functions in order: `b::stage_f1`, `d::draw_layer(n)`,
`b::stage_f2(row)`, `c::draw_unit(row_addr)`, `d::draw_projectiles()`, `d::draw_explosions()`, `b::stage_fog()`.

## Conventions

* Addresses are `usize`; view rows are read with `r8/r16/r32/ri32` at `view() + V_UNITS + i * U_SIZE + U_X` and so on (`view.rs`).
* Sim events: `frame::ev_kind(ev)`, `ev_arg(ev, i)` (arguments 6 to 11 are read from the continuation record that follows).
* Display names: build with `Sb` (`Sb::new().s(b"anims/").lower(file).s(b".gaf:")...`), pass `sb.ptr()`; at most 64 live at
  once.
* A GAF picture name is `<file path lower case with />:<entry as the file spells it>:<frame>`.
* `unsafe` everywhere is fine; keep functions small (the stack).
* Verify against `reference/displaylists` (`tools/`), not by guessing; when the spec and the data disagree, write the question
  in `/work/presentation/SPEC-QUESTIONS.md` (a new section) and say so in the report.
