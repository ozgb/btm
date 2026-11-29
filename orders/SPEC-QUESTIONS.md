# Spec questions for the orders module

None of these blocks the recordings route (every recording is `equal`); they are points where
the spec or kit leaves a choice that no recording settles. Each was resolved the way stated.

1. **`map.PickRandomReclaimableResourcesInRadius` is not an import of the entry** (spec section 7,
   "Gaps in the kit"). The reclaim pick of `RepairPatrol` and `VTOL_RepairPatrol` answers "none".
   `economy.RequestGranted` is now imported and called (commit `ce211bf`); `BuildWeapon` uses its answer.
2. **`ReclaimUnit` state 5, BUSY (900).** The row reads "when `radius` >= 15: DAMAGE (V, `ticks`, 5);
   BUSY (900); the nano point of U; ...". It is not clear whether BUSY belongs to the `radius` >= 15
   condition. The module publishes BUSY on every pulse of the row (as `Capture` and `Reclaim` do
   for each spray); `VTOL_ReclaimUnit` lists none. No recording reaches the row.
3. **`VTOL_Follow` circle row.** The row says "when `c` has any of 0xe0: `RandomInt(0x2000)`; the move
   goal (...)". The example in section 7 (code 0, no draw, a move goal made, `flags` 0xf9) shows the
   move goal is made whatever the code; the module draws and adjusts `ticks` only when `c` has 0xe0.
   The same reading is used for `VTOL_SeekGuard` step 3.
4. **`SelfDestruct` voice slots for `selfdestructcountdown` 6 and 7** are not given (spec gap). The
   module uses 22 - k for every k.
5. **Reads through a null target.** `AirToAir` state 1, `Ground_Unload` state 2, `AttackUType`'s unit
   scan, mode 8 of `GetOrderType` and `ReclaimUnit` state 5's second `UnitRefGet` read a record at
   block offset 0 when the pointer is 0 (the spec says so for the last three); the module reads the
   record at the block base in each case.
6. **Name pointer of the order type table** (`OrderTableEntry.name`): `MissionTypeFromName` reads it
   as a linear address (what the replayer stores for a `char *`). No recording calls the slot.
7. **Open, waits on the kit: the table `name` words of a replay hold no readable addresses.** Review
   finding 1 (order kinds decided through `MissionTypeFromName`, spec section 3 "Order type names") needs
   the names of the order type table. In a replay the `name` words of `OrderTableEntry` are not addresses
   at which the module can read the names, so every attempt at it was judged `differs`. Not fixed; the
   module keeps the kind numbers of the recordings' table. The kit's maintainers are to supply readable names.
