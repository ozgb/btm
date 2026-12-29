//! Full sensors and the sight of cloaked units (`specs/los_radar.md`, "The mods build"), which only the `mods` build has.
pub use rules::*;

#[cfg(feature = "mods")]
mod rules {
    use crate::block::{g_region, game, is_alive, slot_of, unit_flags, viewed_player, Pool, SightCache};
    use crate::event::Event;
    use btm_abi::{record, Array, Field, Player, PlayerId, Record, Unit};

    record! {
        /// What the region has past the sight caches. Each word has a bit for each player.
        struct Marks: 6 {
            /// The player has full sensors.
            full: u16 = 0,
            /// `Unit.flags` shows this player, the viewed one, every unit.
            shown: u16 = 2,
            /// The player sees cloaked units. Only the core reads it.
            cloaked: u16 = 4,
        }
    }

    const SET_FULL_SENSORS: u32 = 65539;
    const SET_SEE_CLOAKED: u32 = 65540;

    pub fn region_bytes(slots: i32) -> i32 {
        slots.wrapping_add(Marks::SIZE as i32)
    }

    fn slots() -> u32 {
        game().pool_count().get() as u32
    }

    fn marks() -> Marks {
        // SAFETY: the region has the record after the caches of the pool's slots.
        unsafe { Marks::at(g_region.get().wrapping_add(SightCache::SIZE * slots())) }
    }

    /// By slot: the bits of `unit_flags::DETECTED` as the passes left them for the viewed player, from bit 0.
    fn found() -> Array<u8> {
        // SAFETY: the region has a byte for each slot after the record.
        unsafe { Array::at(marks().addr().wrapping_add(Marks::SIZE)) }
    }

    /// The address of what the region has past all this.
    pub fn end() -> u32 {
        found().nth(slots()).addr()
    }

    fn has(players: Field<u16>, player: PlayerId) -> bool {
        players.get() >> player.index() & 1 != 0
    }

    fn put(players: Field<u16>, player: PlayerId, on: bool) {
        players.update(|bits| bits & !(1 << player.index()) | (on as u16) << player.index());
    }

    /// The flags of a unit as `player` has them. `Unit.flags` has them as the viewed player does.
    #[inline(always)]
    pub fn flags_for(player: Player, unit: Unit) -> u32 {
        let flags = unit.flags().get();
        let player = game().player_id(player);
        if player.is_some_and(|player| has(marks().full(), player)) {
            return flags | unit_flags::DETECTED;
        }
        let viewer = PlayerId::new(viewed_player() as i32);
        if viewer != player && viewer.is_some_and(|viewer| has(marks().shown(), viewer)) {
            return flags & !unit_flags::DETECTED | (found().nth(slot_of(unit)).get() as u32) << 8;
        }
        flags
    }

    /// After the passes for the viewed player: with full sensors, keeps what they found and shows it every unit.
    pub fn show_every_unit(viewer: u8, pool: Pool) {
        let Some(viewer) = PlayerId::new(viewer as i32) else { return };
        let on = has(marks().full(), viewer);
        put(marks().shown(), viewer, on);
        if !on {
            return;
        }
        let found = found();
        for (slot, unit) in pool.from(1) {
            let flags = unit.flags().get();
            let alive = is_alive(unit);
            found.nth(slot).set(if alive { (flags >> 8) as u8 & 3 } else { 0 });
            if alive {
                unit.flags().set(flags | unit_flags::DETECTED);
            }
        }
    }

    /// Forgets what was found of the unit that had the slot before.
    pub fn forget(slot: u32) {
        found().nth(slot).set(0);
    }

    pub fn apply(event: Event, size: i32) -> Option<()> {
        let players = match event.kind().get() {
            SET_FULL_SENSORS => marks().full(),
            SET_SEE_CLOAKED => marks().cloaked(),
            _ => return None,
        };
        if size < 16 {
            return None;
        }
        let player = PlayerId::new(event.change_player().get())?;
        let on = event.change_on().get();
        if on > 1 {
            return None;
        }
        put(players, player, on != 0);
        Some(())
    }
}

#[cfg(not(feature = "mods"))]
mod rules {
    use crate::block::Pool;
    use crate::event::Event;
    use btm_abi::{Player, Unit};

    pub fn region_bytes(_slots: i32) -> i32 {
        0
    }

    pub fn flags_for(_player: Player, unit: Unit) -> u32 {
        unit.flags().get()
    }

    pub fn show_every_unit(_viewer: u8, _pool: Pool) {}

    pub fn forget(_slot: u32) {}

    pub fn apply(_event: Event, _size: i32) -> Option<()> {
        None
    }
}
