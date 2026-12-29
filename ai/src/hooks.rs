//! The hooks that ai raises (`specs/ai.md`, "The hooks"; `specs/hooks.md`, section 4.9). `nohooks.rs` has the same functions for the build
//! without them.
use crate::block::{follow, game, has, is_built, is_live, reference, ticks, weapon};
use crate::effect::{order_rounds, BUILD_WEAPON};
use btm_abi::{hook_wanted, record, Field, Player, Record, Table, Unit, Word};

#[link(wasm_import_module = "hooks")]
unsafe extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: Hook, args: *const i32, count: i32, answers: *mut i32) -> i32;
}

#[no_mangle]
pub static g_modRegion: Word = Word::new(0);
#[no_mangle]
pub static g_hookWords: Word = Word::new(0);

#[repr(u32)]
#[derive(Clone, Copy)]
enum Hook {
    AIBuildRating = 31,
    AIBuilderLimit = 32,
    AIStockpile = 33,
    AllowComputerPlay = 37,
    ComputerTurn = 38,
}

const UNIT_TYPES: u32 = 65536;
const PLAYERS: u32 = 32;

record! {
    /// The start of the mod region (`specs/mods.md`).
    struct ModRegion: 64 {
        section_count: u32 = 56,
        /// The offset of the directory, `section_count` of `Section`.
        directory: u32 = 60,
    }

    struct Section: 16 {
        id: u32 = 0,
        offset: u32 = 4,
    }

    /// Who plays a player (`specs/hooks.md`, section 3.6).
    struct Played: 16 {
        /// The offset of the mod's hook state record, or 0 for no mod.
        state: u32 = 0,
        /// The number of the AI in the mod's `computers`.
        computer: i32 = 8,
    }

    /// A mod's hook state record.
    struct HookState: 1048 {
        /// 0 until the mod is dropped.
        status: u32 = 0,
    }
}

fn wanted(hook: Hook, subject: i32, range: u32) -> bool {
    // SAFETY: the engine sets `g_hookWords` to the hook words.
    unsafe { hook_wanted(&g_hookWords, hook as u32, subject, range) }
}

/// Raises a hook of one item, with the engine's answer.
fn ask<const N: usize>(hook: Hook, args: [i32; N], engine: i32) -> i32 {
    let mut answer = engine;
    // SAFETY: the engine reads the arguments of one call and writes one answer, within the call.
    unsafe { hooks_raise(hook, args.as_ptr(), 1, &mut answer) };
    answer
}

fn number(unit: Unit) -> i32 {
    reference(unit).number(game().units().get())
}

fn index(player: Player) -> i32 {
    player.index().get() as i32
}

/// The rating of a unit type in the build choice of `unit`.
pub fn build_rating(player: Player, unit: Unit, unit_type: u16, engine: i32) -> i32 {
    const MOST: i32 = 1_000_000;
    let subject = unit_type as i32;
    if !wanted(Hook::AIBuildRating, subject, UNIT_TYPES) {
        return engine;
    }
    let rating = ask(Hook::AIBuildRating, [index(player), number(unit), subject], engine);
    if rating == engine { rating } else { rating.clamp(0, MOST) }
}

/// The number, in its mod's `computers`, of the AI that plays a computer player in the game's place. `None` without one, and once its mod
/// is dropped.
fn computer(player: i32) -> Option<i32> {
    const PLAYED: u32 = 20;
    // SAFETY: the hook words have one for each hook. With a handler of the hook there is a mod region, whose directory gives the
    // sections, and the played players' section has an entry for each player.
    unsafe {
        if Field::<u32>::at(g_hookWords.get() + 4 * Hook::ComputerTurn as u32).get() == 0 {
            return None;
        }
        let region = ModRegion::at(g_modRegion.get());
        let sections = Table::<Section>::at(region.addr() + region.directory().get());
        let section = (0..region.section_count().get()).map(|place| sections.nth(place)).find(|section| section.id().get() == PLAYED)?;
        let played = Table::<Played>::at(region.addr() + section.offset().get()).nth(player as u32);
        let state = played.state().get();
        let plays = state != 0 && HookState::at(region.addr() + state).status().get() == 0;
        plays.then(|| played.computer().get())
    }
}

/// Whether the game takes this computer player's turn of the tick. If a mod's AI plays the player, it is told to take it.
pub fn takes_turn(player: Player) -> bool {
    let id = index(player);
    let Some(computer) = computer(id) else { return is_allowed(id) };
    // at tick 0 this is the end of the match load
    if ticks() != 0 && wanted(Hook::ComputerTurn, id, PLAYERS) {
        // SAFETY: as in `ask`, and the hook has no answer.
        unsafe { hooks_raise(Hook::ComputerTurn, [id, computer].as_ptr(), 1, core::ptr::null_mut()) };
    }
    false
}

/// Whether the game plays for this computer player. If not, ai treats its units as a person's.
pub fn plays(player: Player) -> bool {
    computer(index(player)).is_none() && is_allowed(index(player))
}

fn is_allowed(player: i32) -> bool {
    !wanted(Hook::AllowComputerPlay, player, PLAYERS) || ask(Hook::AllowComputerPlay, [player], 1) != 0
}

/// Below how many units that build a computer player's commander builds.
pub fn builder_limit(player: Player, builders: i32) -> i32 {
    const ENGINE: i32 = 5;
    let id = index(player);
    if !wanted(Hook::AIBuilderLimit, id, PLAYERS) {
        return ENGINE;
    }
    ask(Hook::AIBuilderLimit, [id, builders], ENGINE)
}

/// Asks how many rounds to order for each stockpiled weapon of a computer player's unit, and orders them.
pub fn stockpile(player: Player, unit: Unit) {
    const MOST: i32 = 200;
    if !is_live(unit.flags().get()) || !is_built(unit) {
        return;
    }
    let unit_type = unit.def_index().get() as i32;
    for slot in 0..3 {
        let weapon = unit.weapon(slot);
        let has_stock = follow(weapon.weapon().get()).is_some_and(|weapon| has(weapon.flags().get(), weapon::STOCKPILE));
        // One order at a time: two orders for a weapon would both charge.
        if !has_stock || !wanted(Hook::AIStockpile, unit_type, UNIT_TYPES) || makes_rounds(unit, slot) {
            continue;
        }
        let args = [index(player), number(unit), unit_type, slot as i32, weapon.stockpile().get() as i32];
        let rounds = ask(Hook::AIStockpile, args, 0).clamp(0, MOST);
        if rounds > 0 {
            order_rounds(unit, slot, rounds);
        }
    }
}

/// Whether one of the unit's orders makes rounds for the weapon.
fn makes_rounds(unit: Unit, weapon: u32) -> bool {
    let mut order = follow(unit.second_list().get());
    while let Some(now) = order {
        if now.kind().get() == BUILD_WEAPON && now.ticks().get() as u32 == weapon {
            return true;
        }
        order = follow(now.next().get());
    }
    false
}
