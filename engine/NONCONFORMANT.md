# Decisions of the engine module that may not conform

- **Where `Setup`'s state lives.** The spec says the match keys are "words of the module's own part of the block" and gives no offset. The module reserves a
  fixed area (`SETUP_AT`, block offset 576, the size of `scenario::State`, about 40 KiB) between the allocator's 128 free lists and its live map, so the live map
  and the first allocation start after it. `Setup` allocates nothing and writes only this area, `Game.localPlayer` and `Game.playerIndex`. A zeroed block is a
  valid empty state. `Setup` clears the whole area on every call (also `Next`'s progress, its results and its allocation offsets, which are forgotten, not
  freed); a refused `Setup` leaves `Next` returning 0. Whether the block's hash rows see the area is a gap of the kit.
- **The script lines are kept only as the facts the whole-file checks need** (tick, slot, line, input kind and position), in fixed arrays of 256, 256, 256 and
  1024 entries; nothing of their text is kept (the spec: "checked and dropped").
- **`char <c>`**: a word of one byte is that byte (so `char 0` is accepted); any longer word is a number from 1 to 255. The spec's "`256` and `0` are
  refused" reads as the numbers only; no vector has `char 0`.
- **`f`-keys of `input key`** are the lower-case `f` only (`F1` is a two-letter word, then a number, so refused).
- **The decided-list key `player<N>.`** with an empty field is an unknown key (as the spec says of `player0.`) also in a load-ahead file.
- **`quirks_reach`** with a tick above 32 bits clamps to 4294967295 before the sign is applied; a later line whose tick is 0 is refused before its word is
  looked at, even when an earlier line named a flag. Both are outside every vector.
- **A line is cut at 511 bytes counting its LF** (an `fgets` buffer of 512); the spec's wording allows both readings and no vector has a long line.
- **`record` windows** are read as decimal digits with an optional sign, clamped at 4294967295, and `<last>` below `<first>` is compared as unsigned numbers.
- **`Next` writes the `seat` and `start units` lines nowhere** (they are the core's lines); `Next` with a `cap` outside 44 to 327680 is clamped, outside
  the contract.
- **A `Setup` that sees `Game` unset (`g_game` 0) writes no seat**; the host sets `g_game` before the call.
