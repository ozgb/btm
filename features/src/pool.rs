//! The pool of spots and its three lists.
use crate::block::{game, table};
use btm_abi::Spot;

const NONE: i32 = -1;

/// The number of a spot in the pool.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SpotId(u16);

impl SpotId {
    pub const COUNT: i32 = 2048;

    pub fn new(number: u16) -> Self {
        SpotId(number)
    }

    /// The spot that a list's head or link names.
    fn linked(link: i32) -> Option<Self> {
        (link != NONE).then_some(SpotId(link as u16))
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub fn spot(self) -> Spot {
        table(game().spot_pool().spots().get()).nth(self.0 as u32)
    }
}

/// A list's head or link, as the block and the slots have it.
pub fn link(spot: Option<SpotId>) -> i32 {
    spot.map_or(NONE, |id| id.0 as i32)
}

/// The bits of `Spot.flags`.
pub mod spot_flags {
    pub const BURNING: u8 = 1;
    pub const RECLAIMED: u8 = 1 << 1;
    pub const HAS_SHADOW: u8 = 1 << 2;
    /// The fire doesn't spread.
    pub const NO_SEND: u8 = 1 << 3;
    pub const BIT_4: u8 = 1 << 4;
}

/// The lists, in the order of their heads.
#[derive(Clone, Copy)]
pub enum List {
    Used,
    Rest,
    Free,
}

impl List {
    const ALL: [Self; 3] = [List::Used, List::Rest, List::Free];

    pub fn head(self) -> Option<SpotId> {
        SpotId::linked(game().spot_pool().heads().item(self as usize).get())
    }

    fn set_head(self, spot: Option<SpotId>) {
        game().spot_pool().heads().item(self as usize).set(link(spot));
    }
}

/// The spot after this one, away from the list's head.
pub fn after(spot: Spot) -> Option<SpotId> {
    SpotId::linked(spot.prev().get() as i32)
}

/// Takes the spot off its list and puts it at the head of `target`.
pub fn move_to(id: SpotId, target: List) {
    let spot = id.spot();
    let after = after(spot);
    let before = SpotId::linked(spot.next().get() as i32);
    if let Some(before) = before {
        before.spot().prev().set(link(after) as i16);
    }
    if let Some(after) = after {
        after.spot().next().set(link(before) as i16);
    }
    for list in List::ALL {
        if list.head() == Some(id) {
            list.set_head(after);
        }
    }
    let head = target.head();
    spot.next().set(NONE as i16);
    spot.prev().set(link(head) as i16);
    if let Some(head) = head {
        head.spot().next().set(id.0 as i16);
    }
    target.set_head(Some(id));
}

pub fn is_full() -> bool {
    List::Free.head().is_none()
}

/// Puts a free spot in use. `None` when the pool is full.
pub fn take() -> Option<(SpotId, Spot)> {
    let id = List::Free.head()?;
    move_to(id, List::Used);
    let spot = id.spot();
    spot.flags().set(spot.flags().get() & !spot_flags::BURNING);
    Some((id, spot))
}
