//! The sim events (`specs/orders.md`, section 4, "Speech, particles and scripts").
use crate::block::{flag, unit_has, Vec3};
use crate::import;
use btm_abi::Unit;

#[repr(i32)]
enum Kind {
    UnitSpeech = 1,
    NanoParticles = 3,
    ReverseNanoParticles = 4,
    TeleportParticles = 5,
    SelectionOrdersDirty = 15,
    BuildMenuUpdate = 16,
}

/// The arguments are records of 32-bit words.
fn record<Args>(kind: Kind, args: Args) {
    // SAFETY: the engine reads the arguments within the call.
    unsafe { import::record_sim_event(kind as i32, 0, (&raw const args).cast(), (size_of::<Args>() / 4) as i32) }
}

/// The number of a unit, as events have it.
fn number(unit: Unit) -> u32 {
    unit.id().get() as u32
}

/// Has the order panel read the unit again.
pub fn orders_dirty(unit: Unit) {
    record(Kind::SelectionOrdersDirty, number(unit));
}

pub fn build_menu_update(unit: Unit) {
    record(Kind::BuildMenuUpdate, number(unit));
}

/// The kinds of speech lines, each with a sound of the unit's.
#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Voice {
    Ok = 5,
    Arrived = 6,
    Cant = 7,
    UnitComplete = 8,
    Build = 9,
    Repair = 10,
    Working = 11,
    Load = 12,
    Unload = 13,
    Capture = 16,
    CancelDestruct = 23,
}

/// The texts of speech lines.
#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Text {
    /// The kind's own.
    None = 0,
    Attacking = 1,
    Building = 2,
    BuildingComplete = 3,
    CaptureFailed = 4,
    Capturing = 5,
    ConstructionStopped = 6,
    ConstructionTerminated = 7,
    ConstructionTerminatedByHostileAction = 8,
    Guarding = 9,
    CantGetThere = 10,
    CantReachSite = 11,
    Landing = 12,
    LandingAborted = 13,
    AllPadsOccupied = 14,
    NoPadsAvailable = 15,
    LandingFailed = 16,
    Loading = 17,
    LoadingUnit = 18,
    Patrolling = 19,
    PreparingForTransport = 20,
    Reclaiming = 21,
    ReclamationFailed = 22,
    RepairAborted = 23,
    Repairing = 24,
    RepairMissionFailed = 25,
    RepairsUnsuccessful = 26,
    /// Of a corpse of no unit type.
    NoSuchCorpse = 27,
    ResurrectionComplete = 28,
    ResurrectionFailed = 29,
    StartingConstruction = 30,
    TargetAreaBlocked = 31,
    CannotBeCaptured = 32,
    CannotBeReclaimed = 33,
    CloudOfVapor = 34,
    TransportMissionFailed = 35,
    NoMoreUnits = 36,
    UnableToUnload = 37,
    TooHeavyToTransport = 38,
    TooLargeToTransport = 39,
    UnitRepaired = 40,
    Unloading = 41,
    UnloadingNonOptimally = 42,
    WaitingForTargetArea = 43,
}

/// Says a line, but for a unit that is dead or dying.
pub fn speak(unit: Unit, voice: Voice, text: Text) {
    say(unit, voice as u32, text);
}

/// Says how many seconds are left. The kinds have the numbers from five down, and with more the line is of another kind.
pub fn count_down(unit: Unit, left: i32) {
    const COUNT_0: i32 = 22;
    say(unit, (COUNT_0 - left) as u32, Text::None);
}

fn say(unit: Unit, voice: u32, text: Text) {
    if unit_has(unit, flag::ALIVE) && !unit_has(unit, flag::DYING) {
        record(Kind::UnitSpeech, [number(unit), voice, text as u32]);
    }
}

/// The lowest and the highest corner of a box.
#[derive(Clone, Copy)]
pub struct Bounds {
    pub low: Vec3,
    pub high: Vec3,
}

#[repr(C)]
struct Particles<const N: usize, const M: usize> {
    points: [Vec3; N],
    rest: [i32; M],
}

/// The spray from a builder's point to what it builds.
pub fn spray(from: Vec3, Bounds { low, high }: Bounds) {
    record(Kind::NanoParticles, Particles { points: [from, low, high], rest: [6] });
}

/// The spray from what a builder takes in to its point.
pub fn reverse_spray(Bounds { low, high }: Bounds, to: Vec3) {
    record(Kind::ReverseNanoParticles, Particles { points: [low, high, to], rest: [6] });
}

pub fn teleport(from: Vec3, to: Vec3) {
    record(Kind::TeleportParticles, Particles { points: [from, to], rest: [30, 5] });
}
