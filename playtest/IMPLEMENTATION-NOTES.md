# btm-playtest implementation notes

## Needs a key of the kit

- `tests/starter_mods.rs`, `the_match_starter_pays_and_pays_more_for_kills` (needs `player0.metal_storage`) and `the_pads_move_a_unit_for_its_owners_energy`
  (needs `player0.energy_storage`): both give a human slot that is not remote a storage capacity, which the old native parser took and
  `Setup` refuses (`docs/scenario-format.md` lists both keys for a remote slot only: "line 10 (status 2)"). They are `#[ignore]`d. A key that sets a
  storage capacity for any slot (`player<N>.metal_storage`, `player<N>.energy_storage` without the remote condition) would give them back. This is ozgb/byte-tactics-moddable#2037, which also covers `player<N>.name` and `player<N>.computer`, blanked by the core before `Setup` (core/NONCONFORMANT.md).
