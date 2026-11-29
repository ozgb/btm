# host-display implementation notes

## What was built

`/work/host` is a static (musl) x86_64 Rust executable that answers `CORE raster --game DIR CALLS OUT`
(`draw` and `frame-dump`, one run per vector). Any other group exits with status 0 and writes nothing.

- `src/vfs.rs`: the game directory (loose files first, then the archives of the mount sequence: `rev31.gp3`, `*.ccx`,
  `*.ufo`, `*.hpi`, at most 10 `.hpi`; HAPI header, key, directory tree, stored / LZ77 / zlib chunks with the chunk
  obfuscation). A later entry of a name replaces an earlier one inside one archive directory; an earlier archive wins.
  Checked against the `load` calls of the files gate vectors on the kit's fixtures (`tools/vfscheck.py`).
- `src/formats.rs`: GAF (frames, layers, compressed rows), 3DO (with the primitive reordering and the mirror), the
  `.fnt` font, the `.tnt` map (tile grid, tile set, ground height).
- `src/tables.rs`: the palette tables (blend, shade, light, gray, tint) built from `palettes/PALETTE.PAL` by the spec's
  rules. The SHA-256 of all five equal the ones in the spec ("Example values").
- `src/raster.rs`, `src/items.rs`: targets, the line, circle, polygon and quad scan conversion, every 2D kind, the
  picture kinds, text and terrain.
- `src/model.rs`: `model`, `cargo`, `projectile`, `debris`, `shard` (pose, kept picture with its lit mode, shadow,
  composite, build effect, cargo, texture clock).
- `src/util.rs`: SHA-256 and inflate (no crates are used at all).

No crates from crates.io: SHA-256, inflate and the archive reader are small and written here, so nothing is fetched.

## Tests made here

The kit holds no game file, so the stored frames were checked with the pixels of unknown items masked out
(`tools/fakecheck.py`): every item that needs a game file draws random bytes (`RASTER_FAKE=<seed>`), the frame is made
with 8 seeds, and a pixel that is the same in all of them must equal the stored frame. For the 20 stored frames this gave 0
wrong pixels apart from 4 pixels of `combat-deaths` 870 that a debris draws (a debris is skipped in that mode).
`RASTER_PAL=<frame.bin>` gives the palette in that mode. The 3D items, the fonts, the GAF pictures and the terrain could
not be tested here at all; they are written from the spec alone.

## Verdicts

1. req1 (commit fae0c8e): `raster` equal on all 14 vectors (combat-deaths, commander-death, display-chat-dither,
   display-debug-overlay, display-tab-menu, orders-air-fights, orders-factory, ui-antinuke-range, ui-build-menu,
   ui-click-select, ui-debug-keys, ui-dialogs, ui-scroll-groups, ui-share-chat). The other groups were `failed`
   (no output file), as expected: this program answers `raster` only.

## Spec and kit notes

No question to the spec was needed. Places that were unclear and how they were read:

- The lookup of a file name inside an archive: the files gate fixtures show that the later of two entries of one name
  in a directory wins (a file named like a directory replaces it); the spec of the raster does not say it.
- `textures/*.gaf` has to be listed to find a texture name; the listing is the union of the disk and every archive.
- The `.tnt` words 3 to 6 (grid, attributes, tile set, tile count) were used as the spec gives them.
