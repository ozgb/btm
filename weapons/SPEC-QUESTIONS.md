# Spec questions: weapons

## Q-C: block-typed arguments of `network.SendWeaponFire`
The manifest types all five arguments as `block`, but the muzzle (and the aim point) of a shot is computed and has no
place in the state block. The module passes stack addresses for them (`u + pos` and the new projectile's fields where
those carry the same value). No recording is a network game, so nothing checks it. Which block address should carry a
muzzle? Not blocking.

## Q-D: a moved interceptor whose target died during compaction
Spec "Compacting" re-points a moved entry's target by the target's old compactIndex among entries below the new count.
If the target was dead, nothing matches and the pointer keeps naming the old slot. Should it be cleared to 0? No
recording shows it; the module leaves it. Not blocking.
