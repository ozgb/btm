//! The economy module (`specs/economy.md`): the slots of its manifest entry.
#![no_std]

mod account;
mod float;
mod handicap;
mod hooks;
mod settle;
mod share;
mod world;

use account::{game, player_record, unit_record, Account, Resource, UNIT_SLOTS};
use btm_abi::{record, Field, PlayerId, Record, UnitResources, Word};
use handicap::Handicap;
use world::{Extractor, TypeId, TypeInfo, UnitInfo, UnitRef};

#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
/// The bytes `tdf\0`: also what gives the module the data segment the gate asks for.
#[no_mangle]
pub static g_extTdf: Word = Word::new(u32::from_le_bytes(*b"tdf\0"));

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn() -> u32 = Shutdown;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

record! {
    pub struct MapInfo: 8 {
        unit_slots: u32 = 0,
    }

    /// An event of the inbox, or the argument of `Spend`. The fields from 12 on are there when the event's size has them.
    pub struct Event: 60 {
        kind: u32 = 0,
        player: i32 = 4,
        unit: UnitRef = 8,
        account: [u32; 12] = 12,
        resources: u32 = 12,
        energy: f32 = 16,
        metal: f32 = 20,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EventKind {
    Reset,
    Load,
    Request,
    Income,
}

impl EventKind {
    /// The kind of an event whose payload is long enough for it.
    fn of(event: Event, size: i32) -> Option<Self> {
        const HEADER: i32 = 12;
        if size < HEADER {
            return None;
        }
        let (kind, needed) = match event.kind().get() {
            0 => (EventKind::Reset, HEADER),
            1 => (EventKind::Load, 60),
            2 => (EventKind::Request, 24),
            4 => (EventKind::Income, 24),
            _ => return None,
        };
        (size >= needed).then_some(kind)
    }
}

impl Event {
    fn amount(self, resource: Resource) -> f32 {
        let field: Field<f32> = match resource {
            Resource::Energy => self.energy(),
            Resource::Metal => self.metal(),
        };
        field.get()
    }

    fn target(self, player: PlayerId) -> Option<Account> {
        let unit = self.unit().get();
        if unit.is_null() {
            Account::of_player(player)
        } else {
            Account::of_unit(unit)
        }
    }
}

#[no_mangle]
pub extern "C" fn RegionSize(map: MapInfo) -> u32 {
    map.unit_slots().get().wrapping_mul(Account::SIZE)
}

#[no_mangle]
pub extern "C" fn Init(map: MapInfo, _world: u32, _region: u32, _size: u32) {
    UNIT_SLOTS.set(map.unit_slots().get());
}

#[no_mangle]
pub extern "C" fn Shutdown() -> u32 {
    account::g_region.get()
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: i32) -> i32 {
    apply(event, size).unwrap_or(false) as i32
}

/// The event's outcome, or `None` for one that is refused.
fn apply(event: Event, size: i32) -> Option<bool> {
    let kind = EventKind::of(event, size)?;
    let player = PlayerId::new(event.player().get())?;
    let of_player = event.unit().get().is_null();
    if kind == EventKind::Load && of_player {
        return None;
    }
    let account = event.target(player)?;
    match kind {
        EventKind::Reset => {
            account.words().set([0; 12]);
            if of_player {
                reset_player(player, account);
            }
        }
        EventKind::Load => account.words().set(event.account().get()),
        EventKind::Request => return Some(request(account, event)),
        EventKind::Income => {
            let handicap = Handicap::of(player.get(), &mut None);
            for (bit, resource) in Resource::ALL.into_iter().enumerate() {
                if event.resources().get() & 1 << bit != 0 {
                    handicap.earn(account.ledger(resource), event.amount(resource) as f64);
                }
            }
        }
    }
    Some(true)
}

fn reset_player(player: PlayerId, account: Account) {
    let index = player_record(player).index().get();
    // SAFETY: a player's account begins its `UnitResources`.
    let econ = unsafe { UnitResources::at(account.addr()) };
    econ.player().set(game().player_ref(index, account::g_blockBase.get()));
}

fn request(account: Account, event: Event) -> bool {
    let resources = Resource::named(event.resources().get());
    for &resource in resources {
        account.ledger(resource).used().add(event.amount(resource));
    }
    let granted = resources.iter().all(|&resource| account.ledger(resource).allows());
    if granted {
        for &resource in resources {
            account.ledger(resource).paid().add(event.amount(resource));
        }
    }
    granted
}

#[no_mangle]
pub extern "C" fn Spend(spend: Event) -> i32 {
    self::spend(spend).unwrap_or(false) as i32
}

fn spend(spend: Event) -> Option<bool> {
    let player = PlayerId::new(spend.player().get())?;
    let account = spend.target(player)?;
    let stock = |resource| account::Purse::of(player, resource).stock;
    let resources = Resource::named(spend.resources().get());
    let paid = resources.iter().all(|&resource| stock(resource).get() >= spend.amount(resource));
    if paid {
        for &resource in resources {
            stock(resource).sub(spend.amount(resource));
            account.ledger(resource).used().add(spend.amount(resource));
        }
    }
    Some(paid)
}

#[no_mangle]
pub extern "C" fn UpdatePlayerEconomy(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        settle::update(player);
    }
}

#[no_mangle]
pub extern "C" fn UpdateMetalExtraction(id: UnitRef) {
    let (unit, _) = UnitInfo::of(id);
    let extracts = TypeInfo::of(unit.unit_type).extracts_metal;
    if extracts > 0.0 {
        let metal = footprint_metal(&unit);
        // Written before the `Emit`, whose subscriber reads it.
        unit_record(id).extraction().set((extracts as f64 * metal as f64) as f32);
        if unit.has_script.is_set() {
            world::emit(&Extractor::new(unit.player, id, metal));
        }
    }
}

/// The metal under a unit. The sum wraps at 16 bits (Q9).
fn footprint_metal(unit: &UnitInfo) -> i16 {
    let mut sum: i16 = 0;
    // A footprint with no columns has no rows to go through, however many it claims.
    let rows = if unit.footprint_x > 0 { unit.footprint_y } else { 0 };
    for dy in 0..rows {
        for dx in 0..unit.footprint_x {
            let metal = world::cell_metal(unit.cell_x.wrapping_add(dx), unit.cell_y.wrapping_add(dy));
            if metal >= 0 {
                sum = sum.wrapping_add(metal.wrapping_add(1) as i16);
            }
        }
    }
    sum
}

#[no_mangle]
pub extern "C" fn UpdateResourceSharing(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        share::update(player);
    }
}

#[no_mangle]
pub extern "C" fn RequestGranted(unit: UnitRef, resources: u32) -> i32 {
    let granted = |account: Account| Resource::named(resources).iter().all(|&resource| account.ledger(resource).allows());
    Account::of_unit(unit).is_some_and(granted) as i32
}

#[no_mangle]
pub extern "C" fn GetEnergyUse(unit_type: TypeId) -> f64 {
    let kind = TypeInfo::of(unit_type);
    if kind.energy_use != 0.0 {
        kind.energy_use as f64
    } else if kind.wind_generator > 0.0 {
        -(world::wind() as f64 * kind.wind_generator as f64)
    } else if kind.tidal_generator > 0.0 {
        -(world::tide() as f64 * kind.tidal_generator as f64)
    } else {
        0.0
    }
}

#[no_mangle]
pub extern "C" fn UnitAccount(unit: UnitRef, out: Account) {
    if let Some(account) = Account::of_unit(unit) {
        out.words().set(account.words().get());
    }
}
