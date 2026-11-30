# Spec questions for `scripts`

Questions 0 to 2 and the checksum question of the old kit are answered by the spec and the kit of interfaces-v101
(the budgets are not needed for a blocked entry, the checksum is `services.GetCobChecksum`, the table pointers
are addresses). What is open:

## A. (RESOLVED: the gate's length reading was fixed; req1 of the new session is `equal`) Every recording differs before the module runs (verdict req1 and req2)

req1 (the module of this branch) and req2 (the same module with `RunScripts` returning at once) got the same
verdict: `differs` on all four recordings at call 0, phase `RunScripts`, field `CobScript#1.statics`,
value `0 elements` (kit in the verdict: interfaces-v102, reference-traces-v64; the kit I hold is v101/v63).
The recorded call is `r CobScript#1.table UnitDef#34`, then `r CobScript#1.statics [16] 0:...`; the schema
gives `statics` the length `table->staticCount*4`, and the file's `staticCount` is 4. A module that does
nothing in the slot changes nothing the call reads, so the verdict does not depend on what my `RunScripts`
does. My local replayer (`tools/replay.js`, which puts each script in the `load_data` region as the
format's "A script in the memory of a WASM module" says) is equal on all calls of the four recordings.
Question: is the length of `statics` (and `pieces`) read from the copy of the script in the module's memory,
and could the replayer's copy of the table (header words at 4, 8, 16) differ from what `docs/module-abi.md`
7.1 lists (44-byte table, `staticCount` at 16) in v102? What does `0 elements` mean here: the replayed
array's length, or the recorded one?
