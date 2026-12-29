//! The movement classes: where the units of a class can stand (`specs/units.md`, "The movement classes").
use super::import::load_bytes;
use super::tdf::{Section, Tdf};
use super::text::{numbered, until_nul, Bytes};
use crate::block::{is_in_memory, sim_globals};
use btm_abi::{record, Field, MovementClass, Pod, Record};

const CLASSES: u32 = 32;

/// What a `MovementClass` has after its name.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Limits {
    pub footprint: [i16; 2],
    pub max_water_depth: i16,
    pub min_water_depth: i16,
    pub max_slope: u8,
    pub bad_slope: u8,
    pub max_water_slope: u8,
    pub bad_water_slope: u8,
}

// SAFETY: four 16-bit integers and four bytes.
unsafe impl Pod for Limits {}

record! {
    /// An entry of the array that `GetMovementLimits` fills.
    struct MovementLimits: 16 {
        class: u32 = 0,
        limits: Limits = 4,
    }
}

impl Limits {
    /// Those of a unit without a class that sets none itself.
    pub const OPEN: Self = Limits {
        footprint: [0; 2],
        max_water_depth: 10000,
        min_water_depth: -10000,
        max_slope: 255,
        bad_slope: 255,
        max_water_slope: 255,
        bad_water_slope: 255,
    };

    fn field(class: MovementClass) -> Field<Limits> {
        // SAFETY: the limits are the rest of the record.
        unsafe { Field::at(class.footprint().addr()) }
    }

    pub fn of(class: MovementClass) -> Self {
        Self::field(class).get()
    }

    /// The limits that the section sets, and these ones for those that it doesn't.
    pub fn read(self, section: Section) -> Self {
        let max_slope = section.int_or(b"maxslope", self.max_slope as i32) as u8;
        let bad_slope = section.int_or(b"badslope", (max_slope / 2) as i32) as u8;
        let max_water_slope = section.int_or(b"maxwaterslope", self.max_water_slope as i32) as u8;
        let bad_water_slope = section.int_or(b"badwaterslope", (max_water_slope / 2) as i32) as u8;
        let max_slope = max_slope.min(max_water_slope);
        Limits {
            footprint: [section.int(b"FootPrintX") as i16, section.int(b"FootPrintZ") as i16],
            max_water_depth: section.int_or(b"maxwaterdepth", self.max_water_depth as i32) as i16,
            min_water_depth: section.int_or(b"minwaterdepth", self.min_water_depth as i32) as i16,
            max_slope,
            bad_slope: bad_slope.min(max_slope),
            max_water_slope,
            bad_water_slope: bad_water_slope.min(max_water_slope),
        }
    }
}

/// The classes that are used, with their numbers.
fn classes() -> impl Iterator<Item = (u32, MovementClass)> {
    let classes = sim_globals().movement_classes();
    (0..CLASSES).map(move |number| (number, classes.nth(number))).filter(|(_, class)| class.name().get() != 0)
}

/// Loads the classes, whose sections are `CLASS0` to `CLASS31`.
pub fn load(file: Tdf) {
    const NAME_ROOM: usize = 100;
    for number in 0..CLASSES {
        let text = file.clone().find_section(numbered(b"CLASS", number, &mut [0; 20]));
        let Some(text) = text else { continue };
        let section = Section::of(text);
        let class = sim_globals().movement_classes().nth(number);
        let name = load_bytes(NAME_ROOM + 4);
        if let Some(text) = section.text(b"name", NAME_ROOM) {
            name[..text.len()].copy_from_slice(text);
        }
        class.name().set(name.as_ptr() as usize as u32);
        Limits::field(class).set(Limits::of(class).read(section));
    }
}

/// The class with a name, without regard to case.
pub fn find(name: Bytes) -> Option<MovementClass> {
    classes().map(|(_, class)| class).find(|class| {
        // SAFETY: `load` keeps the name for good, with zeroes after it.
        let kept = unsafe { core::slice::from_raw_parts(class.name().get() as usize as *const u8, 100) };
        until_nul(kept).eq_ignore_ascii_case(name)
    })
}

/// Writes the limits of the classes that are used to `out`, as many as it has room for, and counts them.
pub fn movement_limits(out: u32, capacity: i32) -> i32 {
    let mut count = 0;
    for (number, class) in classes().take(capacity.max(0) as usize) {
        let place = out.wrapping_add(MovementLimits::SIZE * count as u32);
        if !is_in_memory(place, MovementLimits::SIZE) {
            break;
        }
        // SAFETY: the caller's array has room for `capacity` entries.
        let entry = unsafe { MovementLimits::at(place) };
        entry.class().set(number);
        entry.limits().set(Limits::of(class));
        count += 1;
    }
    count
}
