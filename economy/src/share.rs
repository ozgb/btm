//! `UpdateResourceSharing`: what a player gives its remote allies.
use crate::account::{Purse, Resource};
use crate::float::{at_most, below};
use crate::world::{self, PlayerInfo, Share, NO_INDEX};
use btm_abi::PlayerId;

/// A third, as the 32-bit float nearest it.
const METAL_SHARE: f64 = f32::from_bits(0x3eaaaaab) as f64;
const ENERGY_SHARE: f64 = 0.5;

pub fn update(player: PlayerId) {
    if !world::sharing_enabled().is_set() {
        return;
    }
    let me = PlayerInfo::of(player.get());
    if world::tick().is_multiple_of(60) {
        if me.share_metal.is_set() {
            share(player, &me, Resource::Metal);
        }
        if me.share_energy.is_set() {
            share(player, &me, Resource::Energy);
        }
    }
    if world::tick().is_multiple_of(450) && me.share_mapping.is_set() {
        share_map(player, &me);
    }
}

/// The info of `other` when it is a remote ally of `player`.
fn partner(player: PlayerId, other: PlayerId) -> Option<PlayerInfo> {
    let info = PlayerInfo::of(other.get());
    let remote = info.is_remote() && info.index != NO_INDEX && info.in_game.is_set() && info.human.is_set();
    (remote && world::allied(player.get(), other.get()).is_set()).then_some(info)
}

fn share(player: PlayerId, me: &PlayerInfo, resource: Resource) {
    let mine = Purse::of(player, resource);
    let stock = mine.stock.get();
    let kept = mine.share_above.get();
    if at_most(stock, kept) {
        return;
    }
    let mut recipient = None;
    for other in PlayerId::all() {
        if let Some(info) = partner(player, other) {
            if below(Purse::of(other, resource).stock.get(), stock) {
                recipient = Some((other, info.index));
            }
        }
    }
    // The last who qualifies, even when that is the player: then nothing is shared (Q3).
    let Some((other, to)) = recipient.filter(|(other, _)| *other != player) else { return };
    let theirs = Purse::of(other, resource);
    let room = theirs.capacity.get() as f64 - theirs.stock.get() as f64;
    let surplus = stock as f64 - kept as f64;
    let amount = |factor: f64| {
        let share = surplus * factor;
        (if below(share, room) { share } else { room }) as f32
    };
    world::emit(&match resource {
        Resource::Energy => Share::energy(me.index, amount(ENERGY_SHARE), to),
        Resource::Metal => Share::metal(me.index, amount(METAL_SHARE), to),
    });
}

fn share_map(player: PlayerId, me: &PlayerInfo) {
    let from = me.index & 0xff;
    for other in PlayerId::all() {
        if let Some(info) = partner(player, other) {
            let to = info.index & 0xff;
            if from != NO_INDEX && to != NO_INDEX {
                world::send_share_map_info(from, to);
            }
        }
    }
}
