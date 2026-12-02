# Spec questions: weapons

## Q-C: closed
The manifest now types the `SendWeaponFire` points `linear`; the module passes stack `Vec3`s (see the notes).

## Q-D: a moved interceptor whose target died during compaction
Spec "Compacting" re-points a moved entry's target by the target's old compactIndex among entries below the new count.
If the target was dead, nothing matches and the pointer keeps naming the old slot. Should it be cleared to 0? No
recording shows it; the module leaves it. Not blocking.

## Q-H: "the truncated distance cut to 16 bits" for a pitch heading
Spec §"Turning toward a point" and the handlers: the pitch is `heading` of minus *dy*'s whole part and of the truncated
`distance(dx, dz)` cut to 16 bits. The module passes the *whole part* (`>> 16`) of the truncated distance, which is
what the recordings and the in-game runs agree with; read literally the text has no `>> 16`. Not changed.
