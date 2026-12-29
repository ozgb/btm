//! The hooks that units raises (`specs/hooks.md`, section 4.9; `specs/units.md`), and the option that a mod sets. Without the feature
//! `mods` nothing here asks or tells anything, and the engine's own answers stand.
use crate::block::{definition, follow, game, has, plays, ticks, unit_flags, unit_number};
use crate::import::{get_game_type, Effect};
use btm_abi::{Player, Record, Unit, WeaponDef};
use words::{is_active, wants};

pub use words::number_delay;

mod hook {
    pub const UNIT_CREATED: u32 = 4;
    pub const ALLOW_RECLAIM: u32 = 5;
    pub const DEATH_WEAPON: u32 = 10;
    pub const GAME_FRAME: u32 = 11;
    pub const UNIT_FINISHED: u32 = 12;
    pub const UNIT_DESTROYED: u32 = 13;
    pub const UNIT_TRANSFER: u32 = 14;
    pub const GAME_START: u32 = 20;
    pub const PLAYER_DEFEATED: u32 = 21;
    pub const WORK_AMOUNT: u32 = 26;
}

// The arguments of the hooks. A unit is its number, or -1 for none.

#[repr(C)]
struct CreatedArgs {
    unit: i32,
    unit_type: i32,
    player: i32,
}

#[repr(C)]
struct FinishedArgs {
    unit: CreatedArgs,
    builder: i32,
}

#[repr(C)]
struct DestroyedArgs {
    unit: CreatedArgs,
    attacker: i32,
    cause: i32,
}

#[repr(C)]
struct TransferArgs {
    unit: CreatedArgs,
    old_unit: i32,
    old_player: i32,
}

#[repr(C)]
struct ReclaimArgs {
    unit: i32,
    target: i32,
    unit_type: i32,
}

#[repr(C)]
struct DeathWeaponArgs {
    unit: i32,
    is_self_destruct: i32,
    was_carried: i32,
    unit_type: i32,
}

#[repr(C)]
struct WorkArgs {
    unit: i32,
    target: i32,
    unit_type: i32,
    work: i32,
}

// The plain build has no call of it, so its module doesn't import it.
#[link(wasm_import_module = "hooks")]
unsafe extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: u32, args: *const core::ffi::c_void, count: i32, answers: *mut i32) -> i32;
}

/// Raises a hook of one item, and gives its answer. `engine` is the engine's own, which stands when no mod has another.
fn ask<T>(hook: u32, args: &T, engine: i32) -> i32 {
    let mut answer = engine;
    // SAFETY: the engine reads the arguments of one item, and writes its one answer, within the call.
    unsafe { hooks_raise(hook, (&raw const *args).cast(), 1, &mut answer) };
    answer
}

/// Raises a hook that has no answer.
fn tell<T>(hook: u32, args: &T) {
    // SAFETY: as in `ask`, without the answer.
    unsafe { hooks_raise(hook, (&raw const *args).cast(), 1, core::ptr::null_mut()) };
}

#[cfg(feature = "mods")]
mod words {
    use btm_abi::{hook_wanted, record, Record, Word};

    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);
    #[no_mangle]
    pub static g_hookWords: Word = Word::new(0);

    record! {
        /// The start of the mod region: its header, and the options record.
        struct ModRegion: 116 {
            /// How many ticks a dead unit's number is held back.
            unit_number_delay: u32 = 112,
        }
    }

    /// Whether a hook is to be raised for `subject`, one of `range`.
    pub fn wants(hook: u32, subject: i32, range: u32) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words.
        unsafe { hook_wanted(&g_hookWords, hook, subject, range) }
    }

    /// Whether a hook is to be raised for any subject.
    pub fn is_active(hook: u32) -> bool {
        wants(hook, 0, 0)
    }

    pub fn number_delay() -> u32 {
        match g_modRegion.get() {
            0 => 0,
            // SAFETY: the engine sets `g_modRegion` to the mod region.
            region => unsafe { ModRegion::at(region) }.unit_number_delay().get(),
        }
    }
}

#[cfg(not(feature = "mods"))]
mod words {
    #[inline(always)]
    pub fn wants(_hook: u32, _subject: i32, _range: u32) -> bool {
        false
    }

    #[inline(always)]
    pub fn is_active(_hook: u32) -> bool {
        false
    }

    #[inline(always)]
    pub fn number_delay() -> u32 {
        0
    }
}

#[cfg(feature = "mods")]
pub use words::g_modRegion;

fn wants_type(hook: u32, unit: Unit) -> bool {
    wants(hook, type_number(unit), 65536)
}

fn type_number(unit: Unit) -> i32 {
    unit.def_index().get() as i32
}

fn created_args(unit: Unit) -> CreatedArgs {
    CreatedArgs { unit: unit_number(unit), unit_type: type_number(unit), player: unit.player_index().get() as i32 }
}

pub fn created(unit: Unit) {
    if wants_type(hook::UNIT_CREATED, unit) {
        tell(hook::UNIT_CREATED, &created_args(unit));
    }
}

pub fn finished(unit: Unit, builder: Unit) {
    if wants_type(hook::UNIT_FINISHED, unit) {
        tell(hook::UNIT_FINISHED, &FinishedArgs { unit: created_args(unit), builder: unit_number(builder) });
    }
}

pub fn destroyed(unit: Unit, cause: i32) {
    if wants_type(hook::UNIT_DESTROYED, unit) {
        let attacker = follow(unit.attacker().get()).map_or(-1, unit_number);
        tell(hook::UNIT_DESTROYED, &DestroyedArgs { unit: created_args(unit), attacker, cause });
    }
}

pub fn transferred(unit: Unit, old: Unit) {
    if wants_type(hook::UNIT_TRANSFER, unit) {
        let (old_unit, old_player) = (unit_number(old), old.player_index().get() as i32);
        tell(hook::UNIT_TRANSFER, &TransferArgs { unit: created_args(unit), old_unit, old_player });
    }
}

/// The hooks at the start of a tick: `GameStart` in the first one, and `GameFrame`.
pub fn tick() {
    const FIRST_TICK: u32 = 1;
    // The game type is an import, which a hook that nobody wants doesn't make.
    if is_active(hook::GAME_START) && ticks() == FIRST_TICK {
        let game_type = get_game_type();
        if wants(hook::GAME_START, game_type, 32) {
            tell(hook::GAME_START, &game_type);
        }
    }
    let phase = (ticks() % 30) as i32;
    if wants(hook::GAME_FRAME, phase, 32) {
        tell(hook::GAME_FRAME, &[ticks() as i32, phase]);
    }
}

/// A player lost its last unit. Nobody is told of one that doesn't play, nor at the end of a match, whose units all die.
pub fn defeated(player: Player, slot: u8) {
    /// Bit 2 of `Game.netGameFlags`.
    const IN_PROGRESS: u8 = 4;
    let slot = slot as i32;
    if wants(hook::PLAYER_DEFEATED, slot, 32) && game().net_game_flags().get() & IN_PROGRESS != 0 && plays(player) {
        tell(hook::PLAYER_DEFEATED, &slot);
    }
}

/// What a unit works at.
#[derive(Clone, Copy, PartialEq)]
pub enum Work {
    Build = 0,
    Repair = 1,
    HealItself = 2,
}

/// How many steps of its work the builder makes now, or `None` when a mod has it wait. The answer is in thousandths of a step for each time
/// it works, and the parts go by the tick, so none is lost.
pub fn work_steps(builder: Option<Unit>, unit: Unit, work: Work) -> Option<i32> {
    const STEP: i32 = 1000;
    let Some(builder) = builder.filter(|&builder| wants_type(hook::WORK_AMOUNT, builder)) else { return Some(1) };
    let args =
        WorkArgs { unit: unit_number(builder), target: unit_number(unit), unit_type: type_number(builder), work: work as i32 };
    let answer = ask(hook::WORK_AMOUNT, &args, STEP).clamp(0, 1000 * STEP) as u64;
    // a unit heals itself in each eighth tick
    let turn = if work == Work::HealItself { ticks() >> 3 } else { ticks() } as u64;
    let done = |turns: u64| turns * answer / STEP as u64;
    (answer > 0).then(|| (done(turn + 1) - done(turn)) as i32)
}

/// Whether the unit may reclaim the target, by the engine's rule or by a mod's answer. No answer lets it reclaim what is out of reach.
pub fn allow_reclaim(unit: Unit, target: Unit, is_in_reach: bool, can_reclaim: bool) -> i32 {
    /// The engine's no, which a mod can overrule.
    const REFUSED: i32 = 2;
    if !wants_type(hook::ALLOW_RECLAIM, unit) {
        return (is_in_reach && can_reclaim) as i32;
    }
    let args = ReclaimArgs { unit: unit_number(unit), target: unit_number(target), unit_type: type_number(unit) };
    let engine = match (is_in_reach, can_reclaim) {
        (false, _) => 0,
        (true, false) => REFUSED,
        (true, true) => 1,
    };
    ask(hook::ALLOW_RECLAIM, &args, engine)
}

/// The `transportPiece` of a unit that was dying when its dying transport let it go. Only a carried unit's is read as a piece.
const LET_GO: i8 = -2;

/// Whether a dying unit counts as carried. A dying transport lets its cargo go before the cargo dies, so the mark stands for it.
pub fn is_carried(unit: Unit) -> bool {
    !unit.carrier().get().is_null() || unit.transport_piece().get() == LET_GO
}

/// Marks a unit that a dying transport let go, when it is dying too.
pub fn mark_let_go(cargo: Unit) {
    if cfg!(feature = "mods") && has(cargo, unit_flags::KILL_PENDING) {
        cargo.transport_piece().set(LET_GO);
    }
}

/// Sets off the weapon of a death, or the one that `DeathWeapon` answers with.
pub fn detonate(unit: Unit, is_self_destruct: bool, was_carried: bool) {
    const NONE: i32 = -1;
    /// From here on the selections are the numbers of weapons.
    const FIRST_WEAPON: i32 = 2;
    let mut selection = is_self_destruct as i32;
    if wants_type(hook::DEATH_WEAPON, unit) {
        let unit_type = definition(unit);
        let weapon = if is_self_destruct { unit_type.self_destruct_as() } else { unit_type.explode_as() };
        let engine = follow(weapon.get()).map_or(NONE, weapon_number);
        let args = DeathWeaponArgs {
            unit: unit_number(unit),
            is_self_destruct: is_self_destruct as i32,
            was_carried: was_carried as i32,
            unit_type: type_number(unit),
        };
        let answer = ask(hook::DEATH_WEAPON, &args, engine);
        if answer == NONE {
            return;
        }
        if answer != engine && (0..256).contains(&answer) {
            selection = answer + FIRST_WEAPON;
        }
    }
    Effect::Detonate { unit, selection }.publish();
}

fn weapon_number(weapon: WeaponDef) -> i32 {
    (weapon.addr().wrapping_sub(game().weapon(0).addr()) / WeaponDef::SIZE) as i32
}
