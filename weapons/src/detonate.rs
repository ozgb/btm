//! Detonations and the damage they do to an area.
use crate::block::{
    cell_after, covered_offsets, feature_on, follow, game, known, minus, player, plus, reference, reference_or_null, refers_to, sea_level,
    spot_position, unit_at, weapon_flags, weapon_has, weapon_number, whole, Vec3,
};
use crate::damage::{damage_by_weapon, is_remote};
use crate::explosion::{add_explosion, Flash};
use crate::import::{announce_detonation, cell_under, cell_under_point, footprint_centre, map_cell, play_sound, Effect, MissionParams, SimEvent};
use crate::math::{square_distance, whole_length};
use crate::projectile::{end, entry, is_dead};
use btm_abi::{BlockRef, Cell, Projectile, Static, Unit, WeaponDef};

/// What detonates, and where.
pub struct Blast {
    pub weapon: WeaponDef,
    pub centre: Vec3,
    /// The number of the player whose units its damage counts as friendly.
    pub owner: u8,
    pub attacker: Option<Unit>,
}

impl Blast {
    fn of(shot: Projectile) -> Self {
        Blast {
            weapon: known(shot.weapon().get()),
            centre: shot.pos().get(),
            owner: shot.owner().get(),
            attacker: follow(shot.attacker().get()),
        }
    }
}

/// The square of the distance from which the weapon reaches another projectile.
pub fn radius_squared(weapon: WeaponDef) -> i32 {
    let area = weapon.area_of_effect().get() as i32;
    area.wrapping_mul(area)
}

/// Detonates a projectile, on the unit it met or on none.
pub fn detonate(shot: Projectile, hit: Option<Unit>) {
    if let Some(blast) = go_off(shot, hit) {
        damage_area(blast, reference(shot));
    }
}

/// Detonates a weapon that no projectile brought.
pub fn detonate_weapon(blast: Blast) {
    let cell = cell_under_point(&blast.centre);
    if explode(&blast, cell, None, None) {
        damage_area(blast, BlockRef::new(0));
    }
}

/// A projectile's detonation up to its area damage, which is given back when it has one.
fn go_off(shot: Projectile, hit: Option<Unit>) -> Option<Blast> {
    let blast = Blast::of(shot);
    let cell = cell_under(shot.pos());
    explode(&blast, cell, Some(shot), hit).then_some(blast)
}

/// Shows an explosion and damages the unit it hit. Whether there is an area to damage.
fn explode(blast: &Blast, cell: Option<Cell>, shot: Option<Projectile>, hit: Option<Unit>) -> bool {
    /// Up to this area a weapon damages only the unit it hits.
    const NO_AREA: u16 = 16;
    let weapon = blast.weapon;
    let in_water = cell.is_some_and(|cell| (cell.high().get() as i32) < sea_level());
    let sinks = in_water && hit.is_none();
    if !weapon_has(weapon, weapon_flags::NO_EXPLODE) {
        shot.inspect(|&shot| end(shot));
    }
    if MissionParams::now().ignores_sea() && sinks {
        shot.inspect(|&shot| end(shot));
        return false;
    }
    SimEvent::ScreenShake { magnitude: weapon.shake_magnitude().get(), duration: weapon.shake_duration().get() }.record();
    if sinks {
        play_sound(weapon.sound_water().get(), &blast.centre);
        add_explosion(&blast.centre, weapon.splash().get(), Flash::Small, false);
    } else {
        play_sound(weapon.sound_hit().get(), &blast.centre);
        if weapon_has(weapon, weapon_flags::END_SMOKE) {
            SimEvent::WhiteSmoke(blast.centre).record();
        } else {
            add_explosion(&blast.centre, weapon.explosion().get(), Flash::Small, !in_water);
        }
    }
    if is_remote(player(blast.owner)) {
        return false;
    }
    let Some(hit) = hit.filter(|_| weapon.area_of_effect().get() <= NO_AREA) else { return true };
    let amount = damage_by_weapon(weapon, &blast.centre, blast.attacker, hit, 1.0) & 0xffff;
    let is_friendly = blast.owner == hit.player_index().get();
    report(blast.attacker, if is_friendly { Totals { enemy: 0, friendly: amount } } else { Totals { enemy: amount, friendly: 0 } });
    false
}

/// The damage to enemies and to the owner's units.
#[repr(C)]
#[derive(Clone, Copy)]
struct Totals {
    enemy: i32,
    friendly: i32,
}

/// Tells an attacker what its detonation did.
fn report(attacker: Option<Unit>, Totals { enemy, friendly }: Totals) {
    if let Some(attacker) = attacker {
        Effect::Hit { attacker, enemy, friendly }.publish();
    }
}

/// An interceptor's detonation that looks for projectiles to take along.
#[repr(C)]
#[derive(Clone, Copy)]
struct Sweep {
    weapon: BlockRef<WeaponDef>,
    centre: Vec3,
    attacker: BlockRef<Unit>,
    totals: Totals,
    /// The entry to look at next, and the count of them when the sweep started.
    next: i32,
    count: i32,
    /// The projectile it has just detonated, whose announcement is due.
    detonated: BlockRef<Projectile>,
    /// The projectile that is its own detonation, or null for one of an event.
    own: BlockRef<Projectile>,
}

impl Sweep {
    const NONE: Self = Sweep {
        weapon: BlockRef::new(0),
        centre: [0; 3],
        attacker: BlockRef::new(0),
        totals: Totals { enemy: 0, friendly: 0 },
        next: 0,
        count: 0,
        detonated: BlockRef::new(0),
        own: BlockRef::new(0),
    };

    /// The next projectile in reach.
    fn find(&mut self) -> Option<Projectile> {
        let reach = radius_squared(known(self.weapon));
        while self.next < self.count {
            let shot = entry(self.next);
            self.next += 1;
            if !is_dead(shot) && !refers_to(self.own, shot) && square_distance(shot.pos().get(), self.centre) < reach {
                return Some(shot);
            }
        }
        None
    }
}

/// The sweeps that run, each started by a projectile that the one before it detonated. They are not on the stack, which has no room for a
/// chain of 300. The module's memory is the same after a call as before, so a sweep that ends leaves zeroes.
struct Sweeps {
    all: [Sweep; Sweeps::MOST],
    running: usize,
}

impl Sweeps {
    /// Room for a chain through every projectile. One of weapons that don't explode can be longer, and is cut here.
    const MOST: usize = 304;
}

static SWEEPS: Static<Sweeps> = Static::new(Sweeps { all: [Sweep::NONE; Sweeps::MOST], running: 0 });

/// Reads or changes the sweeps. An import can call the module again, so `access` calls none.
fn with_sweeps<T>(access: impl FnOnce(&mut Sweeps) -> T) -> T {
    // SAFETY: the reference ends with `access`, which starts no other and calls no import.
    access(unsafe { SWEEPS.borrow() })
}

/// The area damage of a detonation, and of those that an interceptor's sweep adds, depth first.
pub fn damage_area(blast: Blast, own: BlockRef<Projectile>) {
    // A call while a sweep runs, from an import, has its own sweeps above that one's.
    let below = with_sweeps(|sweeps| sweeps.running);
    let mut running = below;
    let mut started = Some((blast, own));
    loop {
        if let Some((blast, own)) = started.take() {
            let totals = damage_cells(&blast);
            if weapon_has(blast.weapon, weapon_flags::INTERCEPTOR) && running < Sweeps::MOST {
                let sweep = Sweep {
                    weapon: reference(blast.weapon),
                    centre: blast.centre,
                    attacker: reference_or_null(blast.attacker),
                    totals,
                    next: 0,
                    count: game().projectile_count().get(),
                    detonated: BlockRef::new(0),
                    own,
                };
                with_sweeps(|sweeps| {
                    sweeps.all[running] = sweep;
                    sweeps.running = running + 1;
                });
                running += 1;
            } else {
                report(blast.attacker, totals);
            }
        }
        if running == below {
            return;
        }
        let mut sweep = with_sweeps(|sweeps| sweeps.all[running - 1]);
        let attacker = follow(sweep.attacker);
        if !sweep.detonated.is_null() {
            announce_detonation(attacker, sweep.detonated);
            announce_detonation(attacker, sweep.own);
        }
        if let Some(shot) = sweep.find() {
            sweep.detonated = reference(shot);
            with_sweeps(|sweeps| sweeps.all[running - 1] = sweep);
            started = go_off(shot, None).map(|blast| (blast, reference(shot)));
        } else {
            report(attacker, sweep.totals);
            running -= 1;
            with_sweeps(|sweeps| {
                sweeps.all[running] = Sweep::NONE;
                sweeps.running = running;
            });
        }
    }
}

/// The things a sweep of cells has met, since each is damaged once. What doesn't fit is forgotten.
struct Met<const N: usize> {
    all: [u32; N],
    count: usize,
}

impl<const N: usize> Met<N> {
    fn new() -> Self {
        Met { all: [0; N], count: 0 }
    }

    /// Whether this is the first time.
    fn add(&mut self, thing: u32) -> bool {
        if (0..self.count).any(|index| self.all[index] == thing) {
            return false;
        }
        if self.count < N {
            self.all[self.count] = thing;
            self.count += 1;
        }
        true
    }
}

/// Damages the units and features in the area.
///
/// Not inlined, so that its lists are off the stack before a hit nests another call.
#[inline(never)]
fn damage_cells(blast: &Blast) -> Totals {
    let radius = blast.weapon.area_of_effect().get() as i32 / 2;
    let reach = radius / 16 + 1;
    let (width, height) = (game().width().get(), game().height().get());
    let first = |centre: i32| whole(centre) / 16 - reach;
    let (left, top) = (first(blast.centre[0]), first(blast.centre[2]));
    let columns = left.max(0).min(width)..(left + 2 * reach).max(0).min(width);
    let rows = top.max(0).min(height)..(top + 2 * reach).max(0).min(height);
    let mut units = Met::<20>::new();
    let mut features = Met::<64>::new();
    let mut totals = Totals { enemy: 0, friendly: 0 };
    for z in rows {
        let Some(row) = map_cell(columns.start, z) else { continue };
        for x in columns.clone() {
            let cell = cell_after(row, x - columns.start);
            let (first, second) = (cell.unit().get(), cell.unit2().get());
            if first != 0 {
                damage_unit(blast, radius, first, &mut units, &mut totals);
            }
            if second != 0 {
                damage_unit(blast, radius, second, &mut units, &mut totals);
            }
            if !weapon_has(blast.weapon, weapon_flags::UNITS_ONLY) {
                damage_feature(blast, radius, cell, x, z, &mut features);
            }
        }
    }
    totals
}

/// Damages a unit on a cell, when it is in the radius and wasn't met before.
#[inline(always)]
fn damage_unit(blast: &Blast, radius: i32, number: u16, met: &mut Met<20>, totals: &mut Totals) {
    let unit = unit_at(number as u32);
    if refers_to(reference_or_null(blast.attacker), unit) || !met.add(number as u32) {
        return;
    }
    let distance = distance_to_box(blast.centre, unit);
    if distance >= radius {
        return;
    }
    let scale = share_at(distance, radius, blast.weapon.edge_damage().get());
    let amount = damage_by_weapon(blast.weapon, &blast.centre, blast.attacker, unit, scale);
    let total = if blast.owner == unit.player_index().get() { &mut totals.friendly } else { &mut totals.enemy };
    *total = total.wrapping_add(amount);
}

/// The whole distance from a point to the box around a unit's model.
fn distance_to_box(point: Vec3, unit: Unit) -> i32 {
    let def = known(unit.def().get());
    let pos = unit.pos().get();
    let (low, high) = (plus(pos, def.model_min().get()), plus(pos, def.model_max().get()));
    let outside = |axis: usize| {
        if point[axis] < low[axis] {
            low[axis].wrapping_sub(point[axis])
        } else if point[axis] > high[axis] {
            point[axis].wrapping_sub(high[axis])
        } else {
            0
        }
    };
    whole_length([outside(0), outside(1), outside(2)])
}

/// The share of the damage at a distance: all of it in the middle, and down to `edge` at the radius.
fn share_at(distance: i32, radius: i32, edge: f32) -> f32 {
    if distance == 0 {
        return 1.0;
    }
    let edge = edge as f64;
    let inward = distance as f64 / radius as f64 - 1.0;
    ((1.0 - edge) * (inward * inward) + edge) as f32
}

/// Damages the feature on the cell at (x, z), when it has one in the radius that wasn't met before.
fn damage_feature(blast: &Blast, radius: i32, cell: Cell, x: i32, z: i32, met: &mut Met<64>) {
    let (mut origin, mut place) = (cell, (x, z));
    if let Some((columns, rows)) = covered_offsets(cell) {
        place = (x - columns, z - rows);
        let Some(first) = map_cell(place.0, place.1) else { return };
        origin = first;
    }
    let Some(feature) = feature_on(origin) else { return };
    let centre = spot_position(cell).unwrap_or_else(|| footprint_centre(feature, x, z));
    if whole_length(minus(blast.centre, centre)) < radius && met.add(reference(origin).offset()) {
        Effect::FeatureDamage { x: place.0, z: place.1, weapon: weapon_number(blast.weapon) }.publish();
    }
}
