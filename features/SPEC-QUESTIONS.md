# Spec questions

Three of the six recordings are `equal` (commander-death, console-features, orders-reclaim-feature). The other three
differ at the first call that uses a pointer to an object that the replay restored, in two places. I found no
change of the module that moves either one, and I believe the cause is on the replay side. Each probe below was a
submission (req3 to req8) with one import call added to read a value; the verdict prints the module's own import and
arguments.

## Q-A: `scripts.ObjectStateSize(T.object)` names an unknown object

Recordings: `mission-build-unit` (call 131, tick 1), `orders-air-fights` (call 408, tick 709). Section 4, D9, and
section 2 say the argument is `Feature.object`, "the address of the type's model, load data".

- The module passes the 32 bits it reads at `Feature` + 152. The verdict: `scripts.ObjectStateSize Object3do#256`
  (`#380` in the other file). The recording has `Object3do#22` (`#304`). 256 and 380 are the next number after the
  last one the recording names (255 and 379), so the replayer found no object at that address.
- The value is 0x03e8fff8 (mission) and 0x03e09ed8 (air-fights). It is in the block's range, not in the load data
  (0x10100000 and up, where `Feature.seqburn` and `Spot.anim.src` point: 0x10100108 for the spot's cursor). The next
  feature's object is 64 bytes above it, and the words at the address read 0.
- Adding the block base (req2), adding or subtracting 8 (req4), subtracting the block base (req6) or adding 0x10000
  gave an unknown object each time. Passing 0 gives `null` (req7), so the argument is compared and named.

Question: what must the module pass for `Object3do#22`? ABI 7.1's table of load-data pointers does not list
`Feature.object`, and `layout.json` types it `void *`, not `Ref`. Is the replayer's copy of a `ptr` to an `Object3do`
expected to be reachable by the address stored in the field, and does this replayer name it?

## Q-B: `services.GetGafSequenceFrame` of a burning spot's `anim` cursor is not an import for the replayer

Recording: `edges-targeting-lead` (call 787, tick 117, the first smoke). D16, "The smoke": `GetGroundHeight`, then
`GetGafSequenceFrame(address of s.anim)`, then two `GameRand(0)`. The recording has the three in that order, and ABI
section 15 says `GetGafSequenceFrame` stays in the recorded order.

- With the call as the spec has it, the verdict is `import 1 services.GameRand main`: the module's `GameRand` is
  its import 1, so its `GetGafSequenceFrame` call was not counted as an import (req1).
- Probes (req4, req5): a `RandomInt(1)` after the call is import 1, and one between the `GetGroundHeight` and the call is
  import 1 too. The call returns 0 (req6: the result printed by a `RandomInt` after it).
- The same call on the cursor `s.shadow` (address + 16, `src` 0) is an import: `import 1 services.GetGafSequenceFrame
  Spot#0.shadow` (req7). So the host does take the call as an import when the cursor has no animation.
- The cursor's `anim.src` (spot + 12) is 0x10100108, in the load data (req8), and its address is
  the spot's + 4, as `InitGafSequence` and `StepGafSequence` on it (which are imports, and equal) use.

Question: ABI section 7.3's contract for a malformed argument says the call "returns 0 and writes nothing". Is
`Spot#0.anim` at tick 117 counted as one (a frame table copy with no frames)? If not, what makes the host answer from
the recorded `i` line, as for `Spot#0.shadow`?

Until these two are answered the module cannot pass these three recordings, and what follows the first difference of
each recording is not shown by the verdict.
