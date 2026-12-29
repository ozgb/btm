//! The events of the inbox and what each does.
use crate::block::{conditions, follow, game, pool_unit, reference, sim_globals, slice, ALIVE};
use crate::conditions::{tell, Notice};
use crate::import::{self, Resource};
use crate::{ending, seat};
use btm_abi::{record, BlockRef, Field, Player, PlayerId, Record, Unit};

record! {
    pub struct Header: 8 {
        kind: u32 = 0,
        unit: BlockRef<Unit> = 4,
    }

    struct GiveUnit: 48 {
        unit: BlockRef<Unit> = 4,
        player: i32 = 8,
        record: [u32; 9] = 12,
    }

    struct KillUnits: 12 {
        player: i32 = 8,
    }

    struct Transfer: 28 {
        from: i32 = 8,
        to: i32 = 12,
        resource: u32 = 16,
        amount: f32 = 20,
        announce: i32 = 24,
    }

    struct SetStore: 24 {
        player: i32 = 8,
        resource: u32 = 12,
        add: i32 = 16,
        amount: f32 = 20,
    }

    struct SetType: 16 {
        player: i32 = 8,
        controller: u32 = 12,
    }

    struct EndGame: 12 {
        victory: u32 = 8,
    }

    struct SetCheats: 16 {
        clear: u32 = 8,
        set: u32 = 12,
    }

    /// `PLAYERS_SET_CONTROL` and `PLAYERS_SET_VIEW`.
    struct SetViewer: 12 {
        player: i32 = 8,
    }

    struct SetWatching: 16 {
        player: i32 = 8,
        watching: i32 = 12,
    }
}

const DYING: u32 = 0x4000;

/// Applies an event of `size` bytes. `None` is for one that is refused, the outcome 0.
pub fn apply(event: Header, size: i32) -> Option<()> {
    let size = u32::try_from(size).ok().filter(|&size| size >= Header::SIZE)?;
    match event.kind().get() {
        192 => give_unit(payload(event, size)?),
        193 => kill_units(payload(event, size)?),
        194 => {
            pool_unit(event.unit().get())?;
            conditions().map(|_| ())
        }
        195 => {
            let unit = pool_unit(event.unit().get())?;
            conditions()?;
            tell(Notice::Died, unit);
            Some(())
        }
        196 => transfer(payload(event, size)?),
        197 => set_store(payload(event, size)?),
        198 => set_type(payload(event, size)?),
        199 => {
            let victory = flag(payload::<EndGame>(event, size)?.victory())?;
            ending::end(victory);
            Some(())
        }
        200 => {
            conditions()?.active().set(0);
            Some(())
        }
        201 => set_cheats(payload(event, size)?),
        202 => {
            ending::leave();
            Some(())
        }
        203 => {
            let player = set_view(payload(event, size)?)?;
            game().local_player().set(player.get() as u8);
            Some(())
        }
        204 => set_view(payload(event, size)?).map(|_| ()),
        205 => {
            if sim_globals().rank_compaction().get() != 0 {
                return None;
            }
            seat::compact_ranks();
            Some(())
        }
        206 => set_watching(payload(event, size)?),
        #[cfg(feature = "mods")]
        65536 => allied::set_allied(payload(event, size)?),
        _ => None,
    }
}

/// The event as the record of its kind, when it is as long.
fn payload<R: Record>(event: Header, size: u32) -> Option<R> {
    // SAFETY: the caller's event is `size` bytes.
    (size >= R::SIZE).then(|| unsafe { R::at(event.addr()) })
}

fn flag(word: Field<u32>) -> Option<bool> {
    match word.get() {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn stored(player: PlayerId, resource: Resource) -> Field<f32> {
    let player = game().player(player);
    match resource {
        Resource::Energy => player.energy(),
        Resource::Metal => player.metal(),
    }
}

fn is_alive(unit: Unit) -> bool {
    unit.flags().get() & (ALIVE | DYING) == ALIVE
}

fn is_run_here(owner: Option<Player>) -> bool {
    owner.is_some_and(|owner| seat::is_active(owner) && seat::runs_here(owner))
}

fn give_unit(event: GiveUnit) -> Option<()> {
    let unit = pool_unit(event.unit().get())?;
    let to = PlayerId::new(event.player().get())?;
    conditions()?;
    let receiver = game().player(to);
    let owner = follow(unit.player().get());
    if owner.is_some_and(|owner| owner.addr() == receiver.addr()) || !is_alive(unit) {
        return None;
    }
    let owned_here = is_run_here(owner);
    let receives = seat::is_active(receiver);
    let receiver_is_remote = seat::Controller::of(receiver) == Some(seat::Controller::Remote);
    let received_here = is_run_here(Some(receiver));
    tell(Notice::Captured, unit);
    if owned_here && receives && receiver_is_remote {
        import::emit_send_unit(reference(unit), to);
    } else if received_here {
        import::emit_capture_unit(reference(unit), to, event.record().get());
    } else {
        return None;
    }
    Some(())
}

fn kill_units(event: KillUnits) -> Option<()> {
    let player = match event.player().get() {
        10 => game().no_player(),
        player => game().player(PlayerId::new(player)?),
    };
    if player.unit_count().get() != 0 {
        for unit in slice(player).filter(|&unit| is_alive(unit)) {
            let self_destruct = !is_run_here(follow(unit.player().get()));
            import::emit_kill_unit(reference(unit), self_destruct);
        }
    }
    Some(())
}

fn transfer(event: Transfer) -> Option<()> {
    let from = PlayerId::new(event.from().get())?;
    let to = PlayerId::new(event.to().get())?;
    let resource = Resource::new(event.resource().get())?;
    let announced = event.announce().get() != 0;
    let mut amount = event.amount().get();
    if announced {
        let store = stored(from, resource).get();
        // Not `min`: a NaN on either side leaves the amount.
        if amount > store {
            amount = store;
        }
    }
    if amount == 0.0 {
        return None;
    }
    if announced {
        import::spend(from, resource, amount);
    }
    import::emit_income(to.get(), None, resource, amount);
    if announced {
        // Each announces the other resource (Q1).
        match resource {
            Resource::Energy => import::send_share_metal(from.get(), to.get(), amount),
            Resource::Metal => import::send_share_energy(from.get(), to.get(), amount),
        }
    }
    Some(())
}

#[inline(always)]
fn set_store(event: SetStore) -> Option<()> {
    let player = PlayerId::new(event.player().get())?;
    let store = stored(player, Resource::new(event.resource().get())?);
    let amount = event.amount().get();
    if event.add().get() == 0 {
        store.set(amount);
    } else {
        store.add(amount);
    }
    Some(())
}

#[inline(always)]
fn set_type(event: SetType) -> Option<()> {
    const REMOTE: u32 = 3;
    let player = game().player(PlayerId::new(event.player().get())?);
    let controller = event.controller().get();
    player.controller().set(controller as u8);
    if controller != REMOTE {
        if let Some(info) = seat::info(player) {
            info.kind().set(controller as u8);
        }
    }
    Some(())
}

fn set_cheats(event: SetCheats) -> Option<()> {
    const CHEATS: u32 = 0x788;
    let (clear, set) = (event.clear().get(), event.set().get());
    if (clear | set) & !CHEATS != 0 {
        return None;
    }
    let flags = game().ui_option_flags();
    flags.set(flags.get() & !(clear as u16) | set as u16);
    Some(())
}

#[inline(always)]
fn set_view(event: SetViewer) -> Option<PlayerId> {
    let player = PlayerId::new(event.player().get()).filter(|&player| seat::plays(game().player(player)))?;
    game().viewed_player().set(player.get() as u8);
    Some(player)
}

#[inline(always)]
fn set_watching(event: SetWatching) -> Option<()> {
    let player = game().player(PlayerId::new(event.player().get())?);
    let info = seat::info(player).filter(|_| seat::is_active(player))?;
    let others = info.flags_9b().get() & !seat::WATCHING_ALLOWED;
    info.flags_9b().set(if event.watching().get() != 0 { others | seat::WATCHING_ALLOWED } else { others });
    import::broadcast_player_info();
    Some(())
}

#[cfg(feature = "mods")]
mod allied {
    use super::{flag, game, seat, PlayerId};
    use btm_abi::record;

    record! {
        pub struct SetAllied: 20 {
            from: i32 = 8,
            to: i32 = 12,
            allied: u32 = 16,
        }
    }

    /// Player `from` holds player `to` an ally, or doesn't. The other way round is an event of its own.
    pub fn set_allied(event: SetAllied) -> Option<()> {
        let from = PlayerId::new(event.from().get())?;
        let to = PlayerId::new(event.to().get())?;
        let allied = flag(event.allied())? as u8;
        let (holder, held) = (game().player(from), game().player(to));
        if from == to || !seat::plays(holder) || !seat::plays(held) {
            return None;
        }
        holder.allied().item(to.index()).set(allied);
        held.allied_by().item(from.index()).set(allied);
        Some(())
    }
}
