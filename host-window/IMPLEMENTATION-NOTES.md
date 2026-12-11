# host-window implementation notes

## What was built

`host-window/` is the windowed Linux host of `specs/host-window.md` (sections 4.1 Starting and 4.2 Pacing are stubs in the
spec and nothing is built for them). It is a library (`host_window`) and the smoke program (`smoke`).

| File | What it holds |
| --- | --- |
| `src/slots.rs` | the slots of `interfaces/host.h` the window host provides, as `#[no_mangle] extern "C"` functions with the header's names and signatures: window, events, key state, cursor, display, frame, palette, the `host_sound_*` missing driver, the mixer lines, the music device, the settings, messages, time |
| `src/winsys.rs` | the window (`winit` 0.30): opening it at the largest whole multiple of 640 by 480 that fits the monitor, the pump of the window system's messages into events, the redraw, the pointer confinement, `SIGINT`/`SIGTERM` as the close request, and the hooks of the check |
| `src/gpu.rs` | the path of a frame to the screen on the adapter (`wgpu` 31): the index texture and the palette table, the conversion pass into the frame texture, the scaling pass into a target (the window's surface, or an off-screen texture for the check), the cursor layer |
| `src/display.rs` | the display slots as plain state: the frames, the palette, what was last shown (no window needed) |
| `src/input.rs`, `src/keys.rs` | the event queue (1024 deep, the four kinds never dropped), the held keys and buttons, `buttons`, the SYS rule, the key state, the virtual-key table, the character table, the pointer mapping of section 4.5 |
| `src/mixer.rs`, `src/sound.rs` | the mixer (a function of the requests and the clock to stereo `i16`, no device needed) and the three layouts of a sound file |
| `src/music.rs` | the music device: tracks `music/0.mp3`..`music/98.mp3` through the files layer, the length of a track from its MPEG frame headers, decoding with `symphonia` |
| `src/audio.rs` | the audio output: the system's default device through `cpal`, or a clock that runs the mixer and drops its output when there is none or when the device fails |
| `src/requests.rs` | what the presentation asks of the host besides frames: the game directory, the sound table, `sound_request` (the fields of a sound-log line), the stream request, the map's size for `dmax` |
| `src/cursor.rs`, `src/listplayer.rs` | the `cursor` line (a frame of the GAF entry drawn as a `sprite` would, its pixels as a layer over the picture shown) and a display list played through the host's own slots |
| `src/bin/smoke.rs`, `smoke.sh` | the windowed smoke check |
| `tests/` | `slots.rs` (the slots with no window, the display slots, the mixer lines), `music.rs` (silent MPEG frames made in the test: lengths, plays, the end notice, stop, pause, with no audio device), `sounds.rs` (requests, counts, `stop_all`, the stream) |

The rasteriser is the gate host's: `host/` now has a library (`btm_raster`, `host/src/lib.rs`) that holds the modules it had
(`formats`, `items`, `model`, `raster`, `tables`, `util`, `vfs`) and a new `run` module with the display-list replay that was in
`main.rs` (`make_renderer`, `advance`, `frame_file`, the `Run` state, and `next_frame`, which stops at every `cursor` line instead
of the first one of a tick). `host/src/main.rs` is the same program calling that library. The gate host's behaviour was checked
as unchanged: all 26 `raster-made` vectors give the answers of the kit with the old executable and with the new one
(`host/tools/cmpmade.py EXE KIT MADE`), and the gate gives the same verdict for both (below).

The interface by which the engine hands the host a display list, the sound requests and the stream request is left open by the
spec (`host-display.md` 2.1); `ListPlayer`, `requests::sound_request` and `requests::stream_request` take them as the spec states
them and are what the engine's live mode (#1703) would call.

## The crates and why

| Crate | Version | Why |
| --- | --- | --- |
| `winit` | 0.30.13 | the window and the input (the spec names 0.30) |
| `wgpu` | 31.0.1 | the conversion and scaling passes (the spec names it); the newest, builds on 1.87 |
| `cpal` | 0.18.2 | the audio output (the spec names it); built with the system's ALSA library |
| `symphonia` (feature `mp3` only) | 0.5.5 | the MPEG audio layer III decoder of the music; pure Rust, seeks |
| `pollster` | 0.4.0 | `block_on` for the adapter and device requests |
| `libc` | 0.2.191 | `SIGINT`/`SIGTERM`, the login name |
| `font8x8` | 0.3.1 | the host's own font for `host_frame_text` |
| `lzma-rs` | 0.3.0 | the smoke program reads the kit's `.xz` frames (no `xz` tool is needed) |

Rust is 1.87 here. `Cargo.toml` has `rust-version = "1.87"` and `resolver = "3"`, so that cargo takes, for each crate, the newest
version that builds on 1.87: `wgpu`, `winit` and `cpal` are the newest of their lines; transitive crates held back by it are
`ordered-float` 5.4.0 (5.5.1 needs 1.90), `encoding_rs` 0.8.35 (0.8.44 needs 1.88), and the direct `pollster` 0.4 and
`symphonia` 0.5 were chosen for API age, not forced. `Cargo.lock` is committed and pinned (the smoke script builds `--locked`).
`.cargo/config.toml` of the crate turns `crt-static` off: on musl, `winit` and `wgpu` load the X libraries and the Vulkan
loader at run time (`dlopen`), which a static musl executable cannot do. The gate host stays static (its own `host/.cargo/config.toml`).

### The gate builds do not depend on `winit`, `wgpu` or `cpal`

`cargo tree` in each (run in this machine, after the library change):

- `/work/host` (the gate host, now with its library): `core v0.1.0 (/work/host)` and nothing under it. `Cargo.lock` has no other package.
- `/work/wind_meteors`: `wind_meteors v0.1.0 (/work/wind_meteors)` and nothing under it.
- `/work/core`: `engine-core v0.1.0` with `serde_json`, `wasm-encoder`, `wasmi` and their dependencies (`itoa`, `memchr`, `serde_core`,
  `zmij`, `leb128fmt`, `wasmparser`, `bitflags`, `hashbrown`, `foldhash`, `spin`, `string-interner`, `wasmi_core`, `wasmi_ir`,
  `wasmi_collections`); `cargo tree | grep -c -E "winit|wgpu|cpal"` gives 0, and so do the three `Cargo.lock` files.
- `/work/host-window` is the only tree with `winit`, `wgpu` and `cpal`; it depends on the gate host's library by path (`btm_raster`), not the other way.

## How to run the smoke check

By hand, in a machine with `xvfb-run`, `xdotool`, `python3`, mesa's software Vulkan driver (lavapipe) and the alsa library:

    BTM_KIT=/data /work/host-window/smoke.sh

`smoke.sh` builds the `smoke` program (`cargo build --release --locked`), makes the game directory with
`python3 -I $BTM_KIT/tools/rastermade.py build`, and runs

    xvfb-run -a -s "-screen 0 2000x1500x24 -fbdir DIR" target/release/smoke --kit $BTM_KIT --made MADE --fbdir DIR --out OUT

`smoke` takes `--kit` (default `/data`), `--made`, `--fbdir` (the directory `Xvfb -fbdir` writes `Xvfb_screen0` in),
`--out` (the events it saw, one line each, in `events-C.txt` and `events-C2.txt`), `--retail DIR` (a retail game directory:
part A also draws the stored lists of `ui-debug-keys`, `ui-scroll-groups` and `load-input`; not run in this machine, which has
none) and `--parts` (default `A,B,B2,C,C2`; `cursor` and `window` are two extra parts of my own, below). It writes
`smoke X: pass` or `smoke X: fail <first difference>` and exits 0 when every part passed. The window opens through
`host_window_open` and the display, frame and palette slots, as the game does.

Output of the last run in this machine (Xvfb, llvmpipe through Vulkan, no sound device):

    smoke: adapter llvmpipe (LLVM 20.1.8, 256 bits) (Vulkan)
    smoke A: pass
    smoke B: pass
    smoke B2: pass
    smoke C: pass
    smoke C2: pass

It ran several times in this machine with the same result, once with four busy loops on the four cores. The CI workflow is
`.github/workflows/host-window.yml` (on every push and pull request: installs `xvfb xdotool mesa-vulkan-drivers libvulkan1
libasound2-dev libxkbcommon-x11-0 libxcursor1 libxi6 python3`, runs `cargo test --locked` and `host-window/smoke.sh`).

What each part does here:

- **A.** The five made lists (`wrap-polygon`, `dither-wide`, `polygon-side-turns-back`, `shard-flat`, `model-noz-unit`) are played
  frame by frame through `ListPlayer` (rasteriser, then `host_frame_lock`, copy, `host_frame_unlock`, `host_palette_create`,
  `host_frame_present`); the frame texture read back (4 bytes a pixel, no cursor, not scaled) must equal the stored
  `reference/rastermade/frames/<name>/20.bin.xz` converted through its palette, and the rasteriser's own frame-dump of the list;
  `host_frame_read` must give the frame presented.
- **B.** A frame holding every index through a palette of 256 different entries (fourth byte not 255) is converted, and the
  texture must be the entries' bytes with alpha 255; the scaling pass into an off-screen target at the factors 1 and 3 must
  give blocks equal to the texture's pixel.
- **B2.** The window is moved to the origin and sized 1500 by 1000 with `xdotool`, `wrap-polygon` is presented, and the
  framebuffer file of Xvfb (XWD, masks read from its header) must show the frame at the factor 2 and offset (110, 20), every
  pixel exactly, and a border of one colour.
- **C.** The `input` lines of the three scenarios are sent with `xdotool` (mouse positions at `(110 + 2x + 1, 20 + 2y + 1)`); the
  host's events are compared in the three groups of the spec, in order. A scripted move to the place the pointer is at makes no
  event on the X server, so a move that repeats the previous position of the script is not expected (the scripts have none; their
  buttons at the previous position are expected with no new move).
- **C2.** The four sizes with the pointer positions of the table, and `Escape`, `space`, `Return`, `bracketleft`, `F10` and `é`
  at the first size.
- `cursor` (extra): a list whose `cursor` line names a GAF entry; the frame texture has no cursor in it, and the screen shows the
  frame with one frame of the entry over it, in blocks of the factor.
- `window` (extra, last: it closes the window): a second open returns the same window; the pointer cannot leave the window;
  `host_cursor_set` moves the pointer to the pixel's centre with no `MOUSE_MOVE`; a waiting `host_pump_events(1)` ends when another
  thread posts an event; `host_post_quit` makes one pump return 0; `SIGTERM` queues `CLOSE`; a palette change shows within 150 ms with
  no new frame; `host_window_close` queues `DESTROY`; the slots work with no window; a new window opens.

Mutations tried to see that the parts judge something: red and blue swapped in the conversion fails A, B and B2; the frame
offset moved by one pixel fails B2 and C2; the SYS rule off fails C and C2.

## Behaviour that the spec leaves to the host, and what was chosen

- The log is kept in memory (`log_lines()`), and appended to the file named by `BTM_HOST_LOG` when that is set.
- The gate host's executable is static; the window host is a dynamic musl program (see above).
- The pump waits in slices of 5 ms of the window system, so a post from another thread or the audio thread is seen within 5 ms.
- The audio device is opened when the audio is first used (a request, a mixer line or the music), not at start. With no device
  (this machine) the audio thread writes one line to the log and runs the mixer from a clock at 44100 Hz.
- A `HOST_EVENT_MOUSE_MOVE` that follows a move at the tail of the queue replaces it (the spec lets the host drop it).
- A sound that is started while a table entry has all four voices playing restarts the one that has played furthest; a new voice
  of an entry is made at the highest free index, as the informative text of `host-display.md` says.

## A review of the first version (by the code-review skill, before the first hand-over)

Fixed: a lost adapter during a redraw no longer deadlocks the exit (`close_silently` uses `try_lock`); a present no longer holds the
display's lock while the window draws and presents (the display's state is copied out as a `Snapshot`); a redraw uploads the frame,
the palette and the cursor only when the display's serial changed (an expose or a resize runs the scaling pass alone); the mixer's
audio callback allocates nothing; a cursor entry's frames are counted once; a music play prepared before the device was closed or
opened again is not started (`commit` checks an epoch).

Not changed, with the reason:

- *Counted starts are duplicated when a finished voice is restarted.* This is what `host-display.md` states (section Audio, "The count of
  sounds": a start that restarts a voice that is still counted for an earlier start counts twice; Q6.1, Q6.2).
- *No key code for a letter or a digit key on a layout whose base character is not ASCII.* Section 4.6 says so: a layout that has the
  letters or the digits of the game's keys on no key gives no key event for them, and "this is intended".
- *The next track's decoder is opened in the audio callback at a track boundary.* The open (the probe and the first packet) takes a few
  milliseconds; a gap at a track change is within what section 2.5 leaves free. The device keeps the mixer locked while it does it.
- *`ListPlayer::play_next` splits the list's text each frame.* It is the glue of the check and of a replay of a stored list, not the
  live path; the cost is a scan of the text per frame.
- *`host_pump_events(1)` on a thread that did not open the window returns at once.* Section 4.3 gives the messages to the thread that
  opened the window, and says that with no window the call never waits.

## Verdicts, in order

1. req1 (commit `fe3f17b`, the gate host with its rasteriser in a library): `raster-made` equal (26 vectors); `raster` differs: 52 of
   54 vectors equal and `view-anti-alias-off` and `view-shading-off` differ at tick 28; every other group `failed` (no output
   file), as expected, and not judged.
2. req2 (the executable as it was before the library change, same module): the same answer, the same two vectors at the same pixel.
   So the library change moved nothing, and the two differences are older than this branch. They come from a contradiction between
   the spec and the kit (the `a` and `l` letters of the lists), recorded in `SPEC-QUESTIONS.md` Q1. The gate host was not changed
   to answer them: the spec says the host draws with both options on.
3. req3 (the gate host at the last commit, the same executable as req1, sha256 `c4257203...`): the same answer as req1 and req2.

## Where the spec or the kit was unclear

`SPEC-QUESTIONS.md` has them: Q1 (the lists carry `a` and `l`; the spec says they do not; the gate judges the two vectors), Q2 (where the
kit is in CI), Q3 (which slots are "the rest of the host's"), Q4 (the 100 ms of a write to the frame on the screen), Q5 (`xdotool type`
and the keymap race), Q6 (the monitor before the window exists), Q7 (part A with a retail directory could not be run), Q8 (the Alt Gr).
