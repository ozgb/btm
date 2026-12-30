//! `FindMissionUnit`: the unit made for a mission's unit of a name (`specs/units.md`, "`FindMissionUnit`").
use super::text::callers_text;
use crate::block::{block_base, is_in_memory};
use btm_abi::{Array, Record, Text};

/// What `GetMissionUnit` writes (`kit:interfaces/mission.h`, 36 bytes), of which the module reads the texts of the first two words.
#[repr(C)]
#[derive(Default)]
struct MissionUnitInfo {
    name: u32,
    ident: u32,
    unread: [u32; 7],
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "CountMissionUnits"]
    safe fn count_mission_units() -> i32;
    #[link_name = "GetMissionUnit"]
    safe fn get_mission_unit(index: i32, out: &mut MissionUnitInfo) -> i32;
}

/// The address of the unit, in the table of `count` block offsets, whose mission unit is named `name`, from the one after `after`, which
/// is 0 or the address of a unit of the table. 0 for none.
pub fn find_mission_unit(name: Text, units: u32, count: i32, after: u32) -> u32 {
    let count = count.min(count_mission_units());
    // The entry of the table, or `None` for one that is not in the memory.
    let entry = |index: i32| {
        let at = units.checked_add(4 * index as u32).filter(|&at| is_in_memory(at, 4))?;
        // SAFETY: the word is in the memory.
        Some(unsafe { Array::<u32>::at(at) }.nth(0).get())
    };
    let address = |word: u32| block_base().wrapping_add(word);
    let mut start = 0;
    if after != 0 {
        let found = (0..count).find(|&index| entry(index).is_some_and(|word| word != 0 && address(word) == after));
        let Some(found) = found else { return 0 };
        start = found + 1;
    }
    if !is_in_memory(name.addr(), 1) {
        return 0;
    }
    let want = callers_text(name.addr());
    let is_named = |text: u32| is_in_memory(text, 1) && callers_text(text).eq_ignore_ascii_case(want);
    for index in start..count {
        let mut info = MissionUnitInfo::default();
        get_mission_unit(index, &mut info);
        let Some(word) = entry(index) else { return 0 };
        if word != 0 && (is_named(info.ident) || is_named(info.name)) {
            return address(word);
        }
    }
    0
}
