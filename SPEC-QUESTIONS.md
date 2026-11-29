# Spec questions: weapons

None open. Q-A (the model's faces) was a bounds error in the module: the model copy lies in `load_data`, as spec v89 and ABI 7.1 say.
Q-B's points were answered by the spec's later versions.

## Q-C: block-typed arguments of `network.SendWeaponFire`
The spec lists all five arguments as `block`, but the muzzle (and the aim point) of a shot is computed and has no
place in the state block. The module passes stack addresses. No recording is a network game, so nothing checks it.
Which block address should carry a muzzle? Not blocking.
