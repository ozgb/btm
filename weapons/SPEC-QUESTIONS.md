# Spec questions: weapons

## Q-C: block-typed arguments of `network.SendWeaponFire`
The manifest types all five arguments as `block`, but the muzzle (and the aim point) of a shot is computed and has no
place in the state block. The module passes stack addresses for them (`u + pos` and the new projectile's fields where
those carry the same value). No recording is a network game, so nothing checks it. Which block address should carry a
muzzle? Not blocking.
