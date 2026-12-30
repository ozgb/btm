# Decisions that may not conform

The setup slots (`SetupPlayerSlot`, `InitPlayerResources`, `RebuildAIFeatureCells`, `NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`) have no recording (spec K14), so the gate cannot confirm any of them; each follows the spec text.

- **Null and out-of-range arguments are passed over.** `SetupPlayerSlot` ignores a slot above 10; `RegisterConditions` and `FreeConditions` do nothing for a null object, and `RegisterConditions` for a null file; `NewConditions` returns 0 and writes nothing when `SimAlloc` gives null. The spec puts these outside the contract (K16 and the slot texts).
- **A null `info` record in `SetupPlayerSlot`** skips the writes to `info` (`kind`, `bit5`), and a type-2 name then reads side 0 (`Arm`). The spec does not define a slot without `info`.
- **A null `Game.options` in `InitPlayerResources` (game type 2)** writes nothing for the player (the spec says the case is outside the contract, K11). In game type 3 a host without `info` writes nothing either.
- **`SetupPlayerSlot` compares the argument `type` with 3 as the full sign-extended int**, not its low byte; the two agree for every value a caller passes.
- **Text keys of `RegisterConditions` are parsed leniently.** A comma that is missing is skipped (the next field is read from where the text stands, so `CORFAV 8000 4700 400` gives x 8000, z 4700, radius 400) and an integer that is missing reads as 0; a name of 32 characters or more is cut to 31 and a NUL (K16 leaves both undefined). A list is capped at 16 conditions (a 17th is not added; no mission has more than 18 keys).
- **`PlayerInfo.memory` is not written** (K13): no import gives the machine's memory.
- **The names `Player`, `Arm` and `Core` are the English texts** (K12).
- **`InitPlayers` frees a non-null `explored` before it allocates** (K9); no recording holds that case.
- **In the core (not the module):** `Game.options` (and `Game.fogGrid`) hold a linear address, as `kit:docs/module-abi.md` section 7.1 says of a raw pointer field; the options table `Game.options` points at has the spec's entries (24 bytes, six ints: controller, side, ally group, metal, energy, colour) in place of the core's earlier 32-byte entries with floats, so that the module reads what the spec says (K11). The core answers the `TdfRecord_*` imports of `RegisterConditions` from its parsed mission header, not from the engine module's records.
- **Two core tests fail on `main` and fail here** (`eslots_mission::tests::campaign_mission_load_and_queries`, `size_tier_checksum_and_translation`); CI skips them.
