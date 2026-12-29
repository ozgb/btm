//! Shared sight (`specs/los_radar.md`, "Shared sight"), which only the `mods` build has.
pub use rules::*;

#[cfg(feature = "mods")]
mod rules {
    use crate::block::{follow, game, half_size, is_allied, player_at};
    use crate::sight::Sight;
    use crate::full_sensors;
    use btm_abi::{record, Array, Player, PlayerId, Record, Unit, Word};

    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);

    record! {
        /// The options record of `specs/mods.md`, section 3.3, which lies in the mods' region.
        struct ModRegion: 120 {
            no_allied_jamming: u32 = 116,
        }
    }

    /// Whether `player` shares its sight with the player `to`, which is 10 while nobody is viewed.
    pub fn shares_sight(player: Player, to: u8) -> bool {
        to <= PlayerId::COUNT && player.share_los().item(to as usize).get() != 0
    }

    fn shares_any(player: Player) -> bool {
        (0..PlayerId::COUNT).any(|to| shares_sight(player, to))
    }

    /// Calls `visit` with the sight as its own player's, then as that of each player it is shared with.
    #[inline(always)]
    pub fn each_viewer(sight: &Sight, visit: impl Fn(&Sight)) {
        visit(sight);
        for id in PlayerId::all() {
            let player = game().player(id);
            if player.addr() != sight.player.addr() && shares_sight(sight.player, id.index() as u8) {
                visit(&sight.of_player(player));
            }
        }
    }

    /// Whether the jammer `unit` spares the viewed player, whose index is `viewer`: by the option for allies, or by a shared sight.
    pub fn spares(unit: Unit, viewer: u8) -> bool {
        let Some(player) = follow(unit.player().get()) else { return false };
        let region = g_modRegion.get();
        // SAFETY: the engine sets `g_modRegion` to the mods' region, or to 0 when there is none.
        let spares_allies = region != 0 && unsafe { ModRegion::at(region) }.no_allied_jamming().get() != 0;
        spares_allies && is_allied(player, viewer) || shares_sight(player, viewer)
    }

    /// The other players who share their sight with the player `viewer`.
    #[inline(always)]
    pub fn sharers_with(viewer: u8) -> impl Iterator<Item = Player> {
        PlayerId::all().filter(move |id| id.index() as u8 != viewer).map(|id| game().player(id)).filter(move |player| shares_sight(*player, viewer))
    }

    fn cells_of_a_map() -> i32 {
        let [columns, rows] = half_size();
        columns.wrapping_mul(rows)
    }

    /// The bytes of the region for the wide counts: a u16 a cell for each player up to the last who shares.
    pub fn region_bytes() -> i32 {
        let last = (0..PlayerId::COUNT).rev().find(|index| shares_any(player_at(*index)));
        last.map_or(0, |last| cells_of_a_map().wrapping_mul(2).wrapping_mul(last as i32 + 1))
    }

    /// The counts of the explored map of a player who shares its sight: a team's can go past a byte.
    #[inline(always)]
    pub fn wide_counts(player: Player) -> Option<Array<u16>> {
        if !shares_any(player) {
            return None;
        }
        let maps_before = player.index().get() as u32;
        let first = full_sensors::end().wrapping_add(maps_before.wrapping_mul(cells_of_a_map().wrapping_mul(2) as u32));
        // SAFETY: the region has the counts of each player up to the last who shares.
        Some(unsafe { Array::at(first) })
    }

    pub fn fill_wide_counts(player: Player, count: u8) {
        if let Some(counts) = wide_counts(player) {
            for cell in 0..cells_of_a_map() as u32 {
                counts.nth(cell).set(count as u16);
            }
        }
    }
}

#[cfg(not(feature = "mods"))]
mod rules {
    use crate::sight::Sight;
    use btm_abi::{Array, Player, Unit};

    pub fn shares_sight(_player: Player, _to: u8) -> bool {
        false
    }

    #[inline(always)]
    pub fn each_viewer(sight: &Sight, visit: impl Fn(&Sight)) {
        visit(sight);
    }

    pub fn spares(_unit: Unit, _viewer: u8) -> bool {
        false
    }

    pub fn sharers_with(_viewer: u8) -> impl Iterator<Item = Player> {
        core::iter::empty()
    }

    pub fn region_bytes() -> i32 {
        0
    }

    pub fn wide_counts(_player: Player) -> Option<Array<u16>> {
        None
    }

    pub fn fill_wide_counts(_player: Player, _count: u8) {}
}
