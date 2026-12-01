# Spec questions: weapons

## Q-C: closed
The manifest now types the `SendWeaponFire` points `linear`; the module passes stack `Vec3`s (see the notes).

## Q-D: a moved interceptor whose target died during compaction
Spec "Compacting" re-points a moved entry's target by the target's old compactIndex among entries below the new count.
If the target was dead, nothing matches and the pointer keeps naming the old slot. Should it be cleared to 0? No
recording shows it; the module leaves it. Not blocking.

## Q-E: which speed gates the time of a line-of-sight / vertical-launch projectile
Spec "The line-of-sight projectile": "`time` is `(the weapon's range << 16) ÷ its speed + tick` when that speed is not 0 and
`noAutoRange` is clear". The module reads "its speed" as the weapon's `speed`. The selected speed (`startSpeed`, else `speed`
when `acceleration` is 0, else 0) is the other reading. They differ only for `startSpeed` 0, `acceleration` != 0, `speed` != 0,
`noAutoRange` clear; the weapons that have that (30, 32, 122, 130) all set `noAutoRange`, so no recording pins it. Open.

## Q-F: the debris normal's "single divisions"
Spec §5: the three results are "single divisions". Read as double division rounded to single (`(n as f64 / len) as f32`); the other
reading is `n / (len as f32)` in single. They differ in the last bit for about half of random faces. Recorded faces are
axis-aligned. Open.

## Q-G: rounding of a shattered piece's `size`
Spec §4 "half the unit's motion `velocity` per axis" gives no rounding. The module now divides by 2 (truncation toward zero,
spec §5's division rule); it was an arithmetic shift. They differ for a negative odd velocity. The only recorded shatter has velocity 0. Open.
