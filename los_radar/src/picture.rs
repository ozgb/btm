//! The two snapshots for the radar picture (`kit:docs/sim-events.md`).
use crate::block::{array, color, follow, game, half_size, has_map_flag, is_on, map_flags, mask_bit, player_at, screen_row, table};
use crate::block::{unit_flags, viewed_player, Pool, MAP_CHANGED};
use crate::import::{capture, SimEvent};
use crate::visible;
use btm_abi::{record, Array, Player, Projectile, Record, Table, Unit};

record! {
    /// What a snapshot of the units starts with. The units follow, then the projectiles.
    struct UnitsHeader: 8 {
        units: u32 = 0,
        projectiles: u32 = 4,
    }

    struct UnitDot: 48 {
        slot: u16 = 0,
        id: u16 = 2,
        x: i16 = 4,
        row: i32 = 8,
        color: u8 = 12,
        flags: u8 = 13,
        /// The distances of the radar, the sonar and the jammers of each.
        distances: [i16; 4] = 14,
    }

    /// A weapon of a unit that has interceptors.
    struct WeaponRing: 8 {
        coverage: i32 = 0,
        is_interceptor: u8 = 4,
        is_stocked: u8 = 5,
    }

    struct ProjectileDot: 12 {
        x: i32 = 0,
        row: i32 = 4,
        kind: u8 = 8,
        color: u8 = 9,
    }

    /// What a snapshot of the map starts with. A byte for each of its `count` cells follows.
    struct MappedHeader: 12 {
        width: i32 = 0,
        height: i32 = 4,
        count: u32 = 8,
    }
}

impl UnitDot {
    fn weapons(self) -> Table<WeaponRing> {
        // SAFETY: the record ends with the rings of the three weapons.
        unsafe { Table::at(self.addr() + 24) }
    }
}

/// The bits of `UnitDot.flags`.
mod dot_flags {
    pub const DAMAGED: u8 = 1;
    pub const ON: u8 = 2;
    pub const HAS_INTERCEPTORS: u8 = 4;
}

/// Of `UnitDef.flags1`.
const HAS_INTERCEPTORS: u32 = 1 << 29;
/// Of `UnitDef.flags2`.
const CAN_SWITCH: u32 = 4;

/// The bits of `WeaponDef.flags`.
mod weapon_flags {
    pub const NO_RADAR: u32 = 1 << 6;
    pub const TARGETABLE: u32 = 1 << 29;
    pub const INTERCEPTOR: u32 = 1 << 30;
}

/// What the viewed player's radar shows.
struct Radar {
    viewer: Player,
    viewer_index: u8,
    shows_every_unit: bool,
}

impl Radar {
    fn now() -> Self {
        const SHOW_ALL: u8 = 2;
        let viewer_index = viewed_player();
        let no_fog = !has_map_flag(map_flags::MAPPING | map_flags::LINE_OF_SIGHT);
        Radar {
            viewer: player_at(viewer_index),
            viewer_index,
            shows_every_unit: no_fog || game().match_flags().get() & SHOW_ALL != 0,
        }
    }

    fn shows(&self, unit: Unit) -> bool {
        let is_detected = || unit.flags().get() & unit_flags::DETECTED != 0;
        unit.def_index().get() != 0 && (self.shows_every_unit || is_detected() || unit.player_index().get() == self.viewer_index)
    }

    /// The kind and the colour of a projectile's dot, when it has one.
    #[inline(always)]
    fn dot(&self, projectile: Projectile) -> Option<(u8, u8)> {
        let flags = follow(projectile.weapon().get())?.flags().get();
        let is_seen = || visible::sees(self.viewer, projectile.pos().get());
        if flags & (weapon_flags::TARGETABLE | weapon_flags::INTERCEPTOR) == 0 {
            let shown = flags & weapon_flags::NO_RADAR == 0 && (projectile.owner().get() == self.viewer_index || is_seen());
            return shown.then_some((1, 0));
        }
        let is_own = || follow(projectile.attacker().get()).is_some_and(|unit| unit.player_index().get() == self.viewer_index);
        (is_seen() || is_own()).then(|| (2, color(projectile.owner().get())))
    }
}

fn fill_unit(dot: UnitDot, slot: u32, unit: Unit) {
    let Some(def) = follow(unit.def().get()) else { return };
    let pos = unit.pos().get();
    dot.slot().set(slot as u16);
    dot.id().set(unit.id().get());
    dot.x().set((pos[0] >> 16) as i16);
    dot.row().set(screen_row(pos));
    dot.color().set(color(unit.player_index().get()));
    let mut flags = 0;
    if unit.recently_damaged().get() != 0 {
        flags |= dot_flags::DAMAGED;
    }
    if is_on(unit) || def.flags2().get() & CAN_SWITCH == 0 {
        flags |= dot_flags::ON;
    }
    let has_interceptors = def.flags1().get() & HAS_INTERCEPTORS != 0;
    if has_interceptors {
        flags |= dot_flags::HAS_INTERCEPTORS;
    }
    dot.flags().set(flags);
    let (radar, sonar) = (def.radar_distance().get(), def.sonar_distance().get());
    dot.distances().set([radar, sonar, def.radar_jam_distance().get(), def.sonar_jam_distance().get()]);
    if !has_interceptors {
        return;
    }
    for number in 0..3 {
        let slot = unit.weapon(number);
        if let Some(weapon) = follow(slot.weapon().get()) {
            let ring = dot.weapons().nth(number);
            ring.coverage().set(weapon.coverage().get());
            ring.is_interceptor().set((weapon.flags().get() & weapon_flags::INTERCEPTOR != 0) as u8);
            ring.is_stocked().set((slot.stockpile().get() != 0) as u8);
        }
    }
}

/// Records the units and the projectiles on the viewed player's radar.
pub fn record_units() {
    let radar = Radar::now();
    let pool = Pool::now();
    let projectiles = table(game().projectiles().get());
    let projectile_count = game().projectile_count().get().max(0) as u32;
    let unit_dots = pool.from(0).filter(|(_, unit)| radar.shows(*unit)).count() as u32;
    let projectile_dots = (0..projectile_count).filter(|index| radar.dot(projectiles.nth(*index)).is_some()).count() as u32;
    let size = UnitsHeader::SIZE + UnitDot::SIZE * unit_dots + ProjectileDot::SIZE * projectile_dots;
    let Some((address, snapshot)) = capture(size) else { return };

    // SAFETY: the snapshot has room for the header and the dots that were counted.
    let (header, units) = unsafe { (UnitsHeader::at(address), Table::<UnitDot>::at(address + UnitsHeader::SIZE)) };
    // SAFETY: as above.
    let dots = unsafe { Table::<ProjectileDot>::at(units.nth(unit_dots).addr()) };
    header.units().set(unit_dots);
    header.projectiles().set(projectile_dots);
    let mut next = 0;
    for (slot, unit) in pool.from(0) {
        if next == unit_dots {
            break;
        }
        if radar.shows(unit) {
            fill_unit(units.nth(next), slot, unit);
            next += 1;
        }
    }
    let mut next = 0;
    for index in 0..projectile_count {
        let projectile = projectiles.nth(index);
        if let Some((kind, color)) = radar.dot(projectile) {
            let (dot, pos) = (dots.nth(next), projectile.pos().get());
            dot.x().set(pos[0] >> 16);
            dot.row().set(screen_row(pos));
            dot.kind().set(kind);
            dot.color().set(color);
            next += 1;
        }
    }
    SimEvent::RadarUnits(snapshot).record();
}

/// Records what the viewed player has seen of the map, when that changed.
pub fn record_mapped() {
    const NEVER_SEEN: u8 = 0;
    const IN_SIGHT: u8 = 1;
    const SEEN_BEFORE: u8 = 2;
    let dirty = game().view_dirty_flags();
    if dirty.get() & MAP_CHANGED == 0 {
        return;
    }
    dirty.update(|flags| flags & !MAP_CHANGED);
    let [columns, rows] = half_size();
    let count = columns.wrapping_mul(rows) as u32;
    let Some((address, snapshot)) = capture(MappedHeader::SIZE + count) else { return };

    // SAFETY: the snapshot has room for the header and a byte for each cell.
    let (header, cells) = unsafe { (MappedHeader::at(address), Array::<u8>::at(address + MappedHeader::SIZE)) };
    header.width().set(game().width().get());
    header.height().set(game().height().get());
    header.count().set(count);
    let mask = array(game().visibility_mask().get());
    let explored = array(player_at(viewed_player()).explored().get());
    let bit = mask_bit(viewed_player());
    for cell in 0..count {
        cells.nth(cell).set(if mask.nth(cell).get() & bit == 0 {
            NEVER_SEEN
        } else if explored.nth(cell).get() != 0 {
            IN_SIGHT
        } else {
            SEEN_BEFORE
        });
    }
    SimEvent::RadarMapped(snapshot).record();
}
