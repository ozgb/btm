//! The search for a target, of `FindWeaponTarget` and `FindBestTargetIfFireAtWill`.
use crate::block::{follow, game, sub};
use crate::hooks;
use crate::import;
use btm_abi::{BlockRef, Static, Unit, UnitTypeSet};

const MAX_PICKS: usize = 50;

const ALIVE: u32 = 0x1000_0000;
const KILL_PENDING: u32 = 0x4000;
/// Of `Unit.activate_flags`.
const HIDDEN: u8 = 0x10;
/// Of `UnitDef.flags1`: a target that anyone's units may choose.
const ALWAYS_A_TARGET: u32 = 0x8000;
/// Of `UnitDef.flags1`: a shooter that doesn't ask whether it reaches.
const SKIPS_REACH: u32 = 0x1000_0000;
/// Of `Game.ui_option_flags`: units of people choose targets as those of computer players do.
const CHOOSE_ANY: u16 = 0x400;
const PARALYZER: u32 = 0x80;

/// The candidates of a search. Too many for the stack, and all null between calls: the engine hashes a module's statics each tick.
static CANDIDATES: Static<[BlockRef<Unit>; 6144]> = Static::new([BlockRef::new(0); 6144]);

/// The nearest pick so far, by its drawn distance.
#[derive(Default)]
struct Nearest(Option<(Unit, i32)>);

impl Nearest {
    fn offer(&mut self, unit: Unit, distance: i32) {
        if self.0.is_none_or(|(_, nearest)| distance < nearest) {
            self.0 = Some((unit, distance));
        }
    }
}

pub fn search(unit: Unit, weapon: u32, use_range: bool) -> Option<Unit> {
    let def = follow(unit.def().get())?;
    let radius = if use_range { import::weapon_range(unit, weapon as i32) } else { def.range().get() as i32 };
    // SAFETY: the one borrow of the candidates, in a function that doesn't call itself.
    let candidates = import::visible_enemies(unit, radius, unsafe { CANDIDATES.borrow() });
    hooks::mark_refused(unit, weapon, candidates);

    let any_target = follow(unit.player().get()).is_some_and(|player| player.is_computer()) || game().ui_option_flags().get() & CHOOSE_ANY != 0;
    let skips_reach = def.flags1().get() & SKIPS_REACH != 0;
    let never = follow(def.categories().get());
    let last_resort = follow(def.weapon_categories().get()[weapon as usize]);
    let paralyzer = follow(unit.weapon(weapon).weapon().get()).is_some_and(|weapon| weapon.flags().get() & PARALYZER != 0);
    let contains = |set: Option<UnitTypeSet>, unit_type| set.is_some_and(|set| set.contains(unit_type));

    let mut preferred = Nearest::default();
    let mut fallback = Nearest::default();
    let mut left = candidates.len();
    for _ in 0..MAX_PICKS {
        if left == 0 {
            break;
        }
        let pick = import::random_int(left as i32) as usize;
        let candidate = candidates[pick];
        left -= 1;
        candidates[pick] = candidates[left];

        let (candidate, refused) = hooks::unmark(candidate);
        let Some(target) = follow(candidate) else { continue };
        let flags = target.flags().get();
        if flags & ALIVE == 0 || flags & KILL_PENDING != 0 {
            continue;
        }
        if !any_target && follow(target.def().get()).is_none_or(|def| def.flags1().get() & ALWAYS_A_TARGET == 0) {
            continue;
        }
        if !skips_reach && import::weapon_can_reach(unit, target, weapon as i32) == 0 {
            continue;
        }
        let unit_type = target.def_index().get();
        let hidden = target.activate_flags().get() & HIDDEN != 0;
        if (!use_range && contains(never, unit_type)) || (paralyzer && hidden) || refused {
            continue;
        }
        let [dx, _, dz] = sub(unit.pos().get(), target.pos().get());
        let distance = import::random_int(square_high(dx).wrapping_add(square_high(dz)));
        if contains(last_resort, unit_type) {
            fallback.offer(target, distance);
        } else {
            preferred.offer(target, distance);
        }
    }
    candidates.fill(BlockRef::new(0));
    preferred.0.or(fallback.0).map(|(unit, _)| unit)
}

/// The high half of the square of `a`.
fn square_high(a: i32) -> i32 {
    ((a as i64 * a as i64) >> 32) as i32
}
