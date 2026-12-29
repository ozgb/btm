//! The hooks that orders raises (`specs/orders.md`, "The hooks"; `specs/hooks.md`, section 4.9). `nohooks.rs` has the same functions for the
//! build without them.
use crate::block::{
    first_order, game, has, is_built, is_mobile, mark, record_of, same, slot, target, unit_by_number, Cell2, Vec3,
};
use crate::effect::{self, ALL_WEAPONS};
use crate::event::orders_dirty;
use crate::group::{GroupCommand, Item, Range, BUILD, RANGE};
use crate::import::number;
use crate::kind::script_number;
use crate::list::{add_marks, add_order, delete, is_marked, marks, Making};
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::run::Run;
use crate::scratch::{long_words, LONG};
use btm_abi::{hook_wanted, Field, Order, Record, Table, Unit, Word};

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
    CanTarget = 1,
    CanReachOutOfWater = 7,
    VeterancyLevel = 9,
    WeaponSlotsForOrder = 18,
    AllowCommand = 23,
    AllowBuild = 24,
    AllowPatrolWork = 34,
    AllowGuardMove = 35,
    AllowSiteClearing = 36,
}

const WEAPONS: u32 = 256;
const UNIT_TYPES: u32 = 65536;
const COMMANDS: u32 = 32;

/// Marks of `Order.flags_42` that the engine uses for nothing: an attack that the unit gave itself, and a guard that has given its unit
/// work.
const OWN_ATTACK: u32 = 0x200_0000;
const WORKED: u32 = 0x400_0000;

fn wanted(hook: Hook, subject: i32, range: u32) -> bool {
    // SAFETY: the engine sets `g_hookWords` to the hook words.
    unsafe { hook_wanted(&g_hookWords, hook as u32, subject, range) }
}

/// Whether the hook has any handler.
fn is_heard(hook: Hook) -> bool {
    // SAFETY: the hook words have one for each hook.
    unsafe { Field::<u32>::at(g_hookWords.get() + 4 * hook as u32) }.get() != 0
}

/// Raises a hook of one item, with the engine's answer.
fn ask<const N: usize>(hook: Hook, args: [i32; N], engine: i32) -> i32 {
    let mut answer = engine;
    // SAFETY: the engine reads the arguments of one call and writes one answer, within the call.
    unsafe { hooks_raise(hook, args.as_ptr(), 1, &mut answer) };
    answer
}

fn unit_type(unit: Unit) -> i32 {
    unit.def_index().get() as i32
}

fn weapon_id(unit: Unit, weapon: u32) -> i32 {
    let def = record_of(unit.weapon(weapon).weapon().get());
    game().weapon_id(def).map_or(-1, |id| id as i32)
}

fn has_weapon(unit: Unit, weapon: u32) -> bool {
    unit.weapon(weapon).flags().get() & slot::HAS_WEAPON != 0
}

/// Whether a water weapon of a hovering unit may be ordered at a target above the water (`CanReachOutOfWater`), which the engine refuses.
pub fn reaches_out_of_water(unit: Unit, weapon: u32, target: Unit) -> bool {
    if !has_weapon(unit, weapon) {
        return false;
    }
    let id = weapon_id(unit, weapon);
    wanted(Hook::CanReachOutOfWater, id, WEAPONS) && ask(Hook::CanReachOutOfWater, [number(unit), weapon as i32, id, number(target)], 2) != 0
}

/// Whether a weapon may take a target that the engine chose (`CanTarget`).
pub fn can_target(unit: Unit, weapon: u32, target: Unit) -> bool {
    if !has_weapon(unit, weapon) {
        return true;
    }
    let id = weapon_id(unit, weapon);
    !wanted(Hook::CanTarget, id, WEAPONS) || ask(Hook::CanTarget, [number(unit), weapon as i32, id, number(target)], 1) != 0
}

/// Whether a unit may give itself an attack order: `CanTarget` of its first weapon, the one that `ChooseWeapon` gives the order.
pub fn can_attack(unit: Unit, target: Unit) -> bool {
    (0..ALL_WEAPONS).find(|weapon| has_weapon(unit, *weapon)).is_none_or(|weapon| can_target(unit, weapon, target))
}

/// Has an order that works on a unit hold all weapons, or with `WeaponSlotsForOrder` refused none, which releases those that an earlier
/// order held.
pub fn claim_for_work(run: &Run) {
    let unit = run.unit;
    let subject = unit_type(unit);
    let kind = script_number(run.order.kind().get());
    if !wanted(Hook::WeaponSlotsForOrder, subject, UNIT_TYPES) || ask(Hook::WeaponSlotsForOrder, [number(unit), kind, subject], 1) != 0 {
        effect::claim(unit, ALL_WEAPONS);
    } else {
        effect::release(unit);
    }
}

/// Whether a unit may start one of a type at the order's place (`AllowBuild`).
pub fn can_build(unit: Unit, order: Order, unit_type: u16) -> bool {
    let subject = unit_type as i32;
    let [x, _, z] = order.pos().get().map(|at| at >> 16);
    !wanted(Hook::AllowBuild, subject, UNIT_TYPES) || ask(Hook::AllowBuild, [unit.player_index().get() as i32, number(unit), subject, x, z], 1) != 0
}

/// The work that a patrol looks for.
#[repr(i32)]
pub enum Work {
    Repair = 1,
    HelpBuild = 2,
    Reclaim = 3,
}

/// Whether a patrolling unit may look for a kind of work (`AllowPatrolWork`).
pub fn may_work(unit: Unit, work: Work) -> bool {
    let subject = unit_type(unit);
    // No function gives a script the stance.
    let (move_order, _) = crate::block::stance(unit);
    !wanted(Hook::AllowPatrolWork, subject, UNIT_TYPES)
        || ask(Hook::AllowPatrolWork, [number(unit), work as i32, subject, move_order as i32], 1) != 0
}

/// Marks a guard order that gives its unit work.
pub fn guard_worked(order: Order) {
    if is_heard(Hook::AllowGuardMove) {
        add_marks(order, WORKED);
    }
}

/// Whether a unit may take up its place beside the one that its order guards (`AllowGuardMove`).
pub fn may_guard_move(unit: Unit, guarded: Unit, order: Order) -> bool {
    let subject = unit_type(unit);
    !wanted(Hook::AllowGuardMove, subject, UNIT_TYPES)
        || ask(Hook::AllowGuardMove, [number(unit), number(guarded), subject, is_marked(order, WORKED) as i32], 1) != 0
}

/// The veteran level with which a unit resists its capture.
pub fn capture_level(unit: Unit) -> i32 {
    level(unit, 5)
}

/// The factor of a builder's veteran level in what it takes in.
pub fn reclaim_factor(unit: Unit) -> i32 {
    level(unit, 6) + 1
}

/// The veteran level for one of the uses of `VeterancyLevel`.
fn level(unit: Unit, usage: i32) -> i32 {
    let engine = unit.kill_count().get() as i32 / 5;
    let subject = unit_type(unit);
    if !wanted(Hook::VeterancyLevel, subject, UNIT_TYPES) {
        return engine;
    }
    ask(Hook::VeterancyLevel, [number(unit), usage, subject], engine).clamp(0, 1000)
}

/// Gives an order the mark of the one it goes on with.
pub fn carry_mark(order: Order, from: Order) {
    add_marks(order, marks(from) & OWN_ATTACK);
}

/// Marks an attack that the run of the order `from` made. Against the target of `from` itself it takes that order's mark: `VTOL_SeekAttack`
/// goes on with the target of the attack before it, which may be a player's. Without a handler of `CanTarget` no order is marked, so
/// that the match stays the one without the mod.
pub fn mark_attack(order: Order, from: Option<Order>, goal: Unit) {
    match from.filter(|from| target(*from).is_some_and(|target| same(target, goal))) {
        Some(from) => carry_mark(order, from),
        None if is_heard(Hook::CanTarget) => add_marks(order, OWN_ATTACK),
        None => {}
    }
}

/// Whether the target of an attack that the unit gave itself is refused now.
pub fn is_refused(unit: Unit, order: Order) -> bool {
    is_marked(order, OWN_ATTACK) && target(order).is_some_and(|target| !can_attack(unit, target))
}

/// Ends the unit's first order while that is an attack it gave itself, or the evasion of one, on a target that is refused now.
/// `VTOL_SeekAttack` stays: it goes on to search for another target.
pub fn end_refused(unit: Unit) {
    while let Some(order) = first_order(unit).filter(|order| is_refused(unit, *order)) {
        if order.kind().get() == Kind::VtolSeekAttack.number() {
            return;
        }
        delete(unit, order);
    }
}

/// The most units on one site that are asked about.
const MOST_ON_SITE: usize = 64;

/// Whether the mod set's options have the units on a site go without a hook.
fn sites_are_cleared() -> bool {
    const OPTIONS: u32 = 64;
    const CLEAR_SITES: u32 = OPTIONS + 4 * 14;
    // SAFETY: the engine sets `g_modRegion` to the region, whose header the options follow.
    unsafe { Field::<u32>::at(g_modRegion.get() + CLEAR_SITES) }.get() != 0
}

/// The footprint of what is to be built.
#[derive(Clone, Copy)]
struct Site {
    first: [i32; 2],
    size: [i32; 2],
}

impl Site {
    /// The numbers of the units on the site, each once, and how many there are.
    fn units(self) -> ([u16; MOST_ON_SITE], usize) {
        let game = game();
        let (width, height) = (game.width().get(), game.height().get());
        // SAFETY: the game's cells, of which the loop asks for those of the map.
        let cells = unsafe { Table::at(record_of(game.cells().get()).addr()) };
        let mut found = [0; MOST_ON_SITE];
        let mut count = 0;
        for z in self.first[1].max(0)..(self.first[1] + self.size[1]).min(height) {
            for x in self.first[0].max(0)..(self.first[0] + self.size[0]).min(width) {
                let cell: btm_abi::Cell = cells.nth((z * width + x) as u32);
                let unit = cell.unit().get();
                if unit != 0 && count < MOST_ON_SITE && !found[..count].contains(&unit) {
                    found[count] = unit;
                    count += 1;
                }
            }
        }
        (found, count)
    }

    /// The middle, in whole world units.
    fn middle(self) -> [i32; 2] {
        [0, 1].map(|axis| (self.first[axis] * 16 + self.size[axis] * 8) << 16 >> 16)
    }
}

/// Sends the idle units of the builder's player off a site that they block, when a mod says so (`AllowSiteClearing`).
pub fn clear_site(builder: Unit, unit_type: u16, cell: Cell2, size: Cell2, tries: i32) {
    const YES: i32 = 1;
    const NO_UNLESS_ASKED: i32 = 2;
    let subject = unit_type as i32;
    let engine = if sites_are_cleared() { YES } else { NO_UNLESS_ASKED };
    let asked = wanted(Hook::AllowSiteClearing, subject, UNIT_TYPES);
    if engine != YES && !asked {
        return;
    }
    let site = Site { first: cell.map(i32::from), size: size.map(i32::from) };
    let player = builder.player_index().get();
    let (found, count) = site.units();
    for number_on_site in &found[..count] {
        let unit = unit_by_number(*number_on_site);
        if same(unit, builder) || unit.def_index().get() == 0 || unit.player_index().get() != player {
            continue;
        }
        // One that has something to do moves, or stays, by its own order.
        let is_idle = first_order(unit).is_none_or(|first| is_marked(first, mark::IDLE));
        if !is_mobile(unit) || !is_built(unit) || !is_idle {
            continue;
        }
        let [x, z] = site.middle();
        let args = [player as i32, number(builder), subject, x, z, number(unit), tries];
        if (if asked { ask(Hook::AllowSiteClearing, args, engine) } else { engine }) != YES {
            continue;
        }
        if let Some(pos) = beside(unit, site, tries) {
            let kind = order_type(Mode::Move, unit, None, (&pos).into());
            if kind != 0 {
                add_order(unit, Making::numbered(kind).at(pos), false);
            }
        }
    }
}

/// A place straight along x or z where a unit stands a cell clear of the site: the nearest one on the map, and with each try that has
/// failed the next one, as the nearer one may be out of its reach. `None` when none is on the map.
fn beside(unit: Unit, site: Site, tries: i32) -> Option<Vec3> {
    let map = [game().width().get(), game().height().get()];
    let pos = unit.pos().get();
    let footprint = unit.footprint().get();
    let mut places = [(0, 0, 0); 4];
    let mut count = 0;
    for axis in 0..2 {
        let half = footprint[axis] as i32 * 8 + 16;
        let now = pos[2 * axis] >> 16;
        for to in [site.first[axis] * 16 - half, (site.first[axis] + site.size[axis]) * 16 + half] {
            if (0..map[axis] * 16).contains(&to) {
                let far = (to - now).abs();
                // After those as near, so that the first of equals stays first.
                let index = places[..count].iter().rposition(|place| place.0 <= far).map_or(0, |last| last + 1);
                places.copy_within(index..count, index + 1);
                places[index] = (far, axis, to);
                count += 1;
            }
        }
    }
    if count == 0 {
        return None;
    }
    let (_, axis, to) = places[tries as usize % count];
    let mut place = pos;
    place[2 * axis] = to << 16;
    Some(place)
}

/// One raise of `AllowCommand` in the long list: the fixed words and two for each unit, then the answers. The kinds of the range's units, by
/// their place in it, are at its end, which the orders given later leave alone.
const FIXED: usize = 8;
const ANSWERS: usize = FIXED + 2 * RANGE as usize;
const KINDS: usize = LONG - RANGE as usize;
const _: () = assert!(ANSWERS + RANGE as usize <= KINDS);

/// Beside a kind: the order takes one like it out of the unit's list.
const TAKES_OUT: u32 = 0x100;

/// What a script may refuse.
#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    Order = 1,
    Build = 2,
    Cancel = 4,
}

fn word(index: usize) -> Field<u32> {
    long_words().nth(index as u32)
}

fn put(index: usize, value: i32) {
    word(index).set(value as u32);
}

fn kind_word(index: i32) -> Field<u32> {
    word(KINDS + index as usize)
}

/// Raises `AllowCommand` for a group command: `item` is what a unit of the range is to get. False when no handler hears it, else
/// [`command_kind`] has the kind that is left to each unit.
pub fn ask_command(command: GroupCommand, range: Range, target: Option<Unit>, item: impl Fn(i32, Unit) -> Option<Item>) -> bool {
    let given = if command.kind().get() == BUILD { Asked::Build } else { Asked::Order };
    let [hears_given, hears_cancel] = [given, Asked::Cancel].map(|asked| wanted(Hook::AllowCommand, asked as i32, COMMANDS));
    if !hears_given && !hears_cancel {
        return false;
    }
    for (index, unit) in range.units() {
        let word = item(index, unit).map_or(0, |(kind, takes_out)| kind as u32 | if takes_out { TAKES_OUT } else { 0 });
        kind_word(index).set(word);
    }
    if hears_given {
        ask_units(command, range, target, given);
    }
    if hears_cancel {
        ask_units(command, range, target, Asked::Cancel);
    }
    true
}

/// The kind of the order that a unit still gets, 0 for none.
pub fn command_kind(index: i32) -> u8 {
    kind_word(index).get() as u8
}

/// One raise for the units that get an order, or for `Cancel` those that lose one. The kind of a refused unit becomes 0.
fn ask_units(command: GroupCommand, range: Range, target: Option<Unit>, asked: Asked) {
    // A slot whose unit is gone gets its order as ever, and is no item.
    let items = || {
        range.units().filter(move |(index, unit)| {
            let word = kind_word(*index).get();
            word as u8 != 0 && has(word, TAKES_OUT) == (asked == Asked::Cancel) && unit.def_index().get() != 0
        })
    };
    let mut count = 0;
    let mut player = 0;
    for (index, unit) in items() {
        player = unit.player_index().get() as i32;
        put(FIXED + 2 * count, number(unit));
        put(FIXED + 2 * count + 1, script_number(command_kind(index)));
        put(ANSWERS + count, 1);
        count += 1;
    }
    if count == 0 {
        return;
    }
    let param = command.ticks().get();
    let (about, amount) = match asked {
        Asked::Order => (command.mode().get() as i32 & 0xff, param),
        Asked::Build => (param & 0xffff, 1),
        Asked::Cancel => (-1, 0),
    };
    let place = if command.has_pos().get() != 0 { command.pos().get().map(|at| at >> 16) } else { [-1; 3] };
    let target = target.map_or(-1, number);
    let queued = (command.queued().get() != 0) as i32;
    let fixed: [i32; FIXED] = [player, asked as i32, place[0], place[2], target, about, amount, queued];
    // SAFETY: the words are the module's, and nothing borrows them.
    unsafe { Field::at(word(0).addr()) }.set(fixed);
    let (args, answers) = (word(0).addr() as *const i32, word(ANSWERS).addr() as *mut i32);
    // SAFETY: the engine reads the arguments of `count` items and writes as many answers, within the call.
    unsafe { hooks_raise(Hook::AllowCommand, args, count as i32, answers) };
    let mut is_shown = false;
    for ((index, unit), answer) in items().zip(0..) {
        if word(ANSWERS + answer).get() == 0 {
            kind_word(index).set(0);
            // The order panel may show the order as given, and one mark has it read every selected unit.
            if !is_shown {
                orders_dirty(unit);
            }
            is_shown = true;
        }
    }
}
