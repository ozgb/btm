//! The setup slots of the conditions: the object of a mission, what its file says, and the freeing of both.
use crate::block::g_blockBase;
use crate::conditions::{add_default_defeat, add_default_victory, class_word};
use crate::import;
use btm_abi::{
    AllOfTypeKilled, AnyUnitPasses, BlockRef, Field, MissionCondition, MissionConditions, Name, Record, TimerRunsOut, UnitTypeKilled,
    UnitTypePasses, VictoryMoveUnitToRadius,
};

/// `NewConditions()`: an empty, active object. Its address, or 0 when nothing could be allocated.
pub fn new_conditions() -> u32 {
    let Some(conditions) = import::alloc::<MissionConditions>() else { return 0 };
    conditions.active().set(1);
    conditions.addr()
}

/// Frees each condition of the victory list and then of the defeat list.
fn free_all(conditions: MissionConditions) {
    let lists = [
        (conditions.victory_count().get(), conditions.victory()),
        (conditions.defeat_count().get(), conditions.defeat()),
    ];
    for (count, list) in lists {
        for index in 0..count.clamp(0, 16) as usize {
            let entry = list.item(index).get();
            if !entry.is_null() {
                import::sim_free(g_blockBase.get().wrapping_add(entry.offset()));
            }
        }
    }
}

/// `FreeConditions(conditions)`: each condition of both lists, and not the object.
pub fn free_conditions(conditions: MissionConditions) {
    free_all(conditions);
}

/// `DeleteConditions(conditions)`: as `FreeConditions`, then the object. Null is passed over.
pub fn delete_conditions(address: u32) {
    if address == 0 {
        return;
    }
    // SAFETY: the caller passes the object `NewConditions` made.
    let conditions = unsafe { MissionConditions::at(address) };
    free_all(conditions);
    import::sim_free(address);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Victory,
    Defeat,
}

/// Makes a condition of `size` bytes of the class `entry` (and `base`, a second class word at 12) at the end of a list.
fn make(conditions: MissionConditions, side: Side, size: i32, entry: u32, base: Option<u32>) -> Option<u32> {
    let (list, count) = match side {
        Side::Victory => (conditions.victory(), conditions.victory_count()),
        Side::Defeat => (conditions.defeat(), conditions.defeat_count()),
    };
    let at = count.get();
    if !(0..16).contains(&at) {
        return None;
    }
    let address = import::sim_alloc(size);
    if address == 0 {
        return None;
    }
    // SAFETY: the allocation is `size` zeroed bytes, at least those of a `MissionCondition`.
    let condition = unsafe { MissionCondition::at(address) };
    condition.class_word().set(class_word(entry));
    if let Some(base) = base {
        // SAFETY: a class with a base is at least 16 bytes.
        unsafe { Field::<u32>::at(address + 12) }.set(class_word(base));
    }
    list.item(at as usize).set(BlockRef::new(address.wrapping_sub(g_blockBase.get())));
    count.set(at + 1);
    Some(address)
}

/// A condition's address as one of a record type.
fn at<R: Record>(address: u32) -> R {
    // SAFETY: the address is that of a condition made with the size of its class.
    unsafe { R::at(address) }
}

/// A text key's value, read as the shapes of the spec's `N,a` and `N,a,b,c`.
struct Text<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Text<'_> {
    fn peek(&self) -> u8 {
        self.bytes.get(self.at).copied().unwrap_or(0)
    }

    /// The longest prefix of letters.
    fn name(&mut self) -> &[u8] {
        let start = self.at;
        while self.peek().is_ascii_alphabetic() {
            self.at += 1;
        }
        &self.bytes[start..self.at]
    }

    fn comma(&mut self) {
        if self.peek() == b',' {
            self.at += 1;
        }
    }

    /// An integer as C's `strtol` with base 0 reads one, wrapped to 32 bits.
    fn int(&mut self) -> i32 {
        while matches!(self.peek(), b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            self.at += 1;
        }
        let negative = self.peek() == b'-';
        if matches!(self.peek(), b'-' | b'+') {
            self.at += 1;
        }
        let digit = |byte: u8, base: u32| (byte as char).to_digit(base);
        let mut base = 10;
        if self.peek() == b'0' {
            let next = self.bytes.get(self.at + 1).copied().unwrap_or(0);
            if matches!(next, b'x' | b'X') && self.bytes.get(self.at + 2).is_some_and(|&byte| digit(byte, 16).is_some()) {
                base = 16;
                self.at += 2;
            } else {
                base = 8;
            }
        }
        let mut value: u32 = 0;
        while let Some(d) = digit(self.peek(), base) {
            value = value.wrapping_mul(base).wrapping_add(d);
            self.at += 1;
        }
        if negative {
            value = value.wrapping_neg();
        }
        value as i32
    }
}

fn name_of(text: &[u8]) -> Name {
    let mut name = [0; 32];
    let length = text.len().min(31);
    name[..length].copy_from_slice(&text[..length]);
    name
}

/// The name of a radius or passes text: empty for `ANYTYPE` in any case.
fn type_name(text: &[u8]) -> Name {
    if text.eq_ignore_ascii_case(b"ANYTYPE") {
        [0; 32]
    } else {
        name_of(text)
    }
}

fn whole_text(buffer: &[u8; 256]) -> &[u8] {
    let end = buffer.iter().position(|&byte| byte == 0).unwrap_or(255);
    &buffer[..end]
}

/// `RegisterConditions(conditions, mission)`: the conditions the mission file's record lists, in the order of the spec's table.
pub fn register_conditions(conditions: MissionConditions, mission: u32) {
    // SAFETY: `mission` is a `TdfFile`; its second word is the current record's handle.
    let record = unsafe { Field::<u32>::at(mission + 4) }.get();
    let mut buffer = [0u8; 256];
    let int = |key: &'static [u8], default| import::tdf_int(record, key, default);
    use Side::{Defeat, Victory};

    if int(b"KillEnemyCommander\0", 0) != 0 {
        make(conditions, Victory, 12, 39, None);
    }
    if int(b"DestroyAllUnits\0", 0) != 0 {
        make(conditions, Victory, 12, 34, None);
    }
    if int(b"KillAllMobileUnits\0", 0) != 0 {
        make(conditions, Victory, 20, 35, Some(36));
    }
    if import::tdf_text(record, b"BuildUnitType\0", &mut buffer) {
        if let Some(a) = make(conditions, Victory, 50, 31, Some(32)) {
            at::<btm_abi::VictoryBuildUnitType>(a).name().set(name_of(whole_text(&buffer)));
        }
    }
    if import::tdf_text(record, b"CaptureUnitType\0", &mut buffer) {
        if let Some(a) = make(conditions, Victory, 44, 33, None) {
            at::<btm_abi::VictoryCaptureUnitType>(a).name().set(name_of(whole_text(&buffer)));
        }
    }
    if import::tdf_text(record, b"KillAllOfType\0", &mut buffer) {
        if let Some(a) = make(conditions, Victory, 54, 37, Some(38)) {
            at::<AllOfTypeKilled>(a).name().set(name_of(whole_text(&buffer)));
        }
    }
    if import::tdf_text(record, b"KillUnitType\0", &mut buffer) {
        if let Some(a) = make(conditions, Victory, 48, 40, None) {
            let mut text = Text { bytes: whole_text(&buffer), at: 0 };
            let name = name_of(text.name());
            text.comma();
            let goal = at::<UnitTypeKilled>(a);
            goal.name().set(name);
            goal.num_left_to_kill().set(text.int());
        }
    }
    if import::tdf_text(record, b"MoveUnitToRadius\0", &mut buffer) {
        if let Some(a) = make(conditions, Victory, 64, 41, Some(42)) {
            let mut text = Text { bytes: whole_text(&buffer), at: 0 };
            let name = type_name(text.name());
            text.comma();
            let x = text.int();
            text.comma();
            let z = text.int();
            text.comma();
            let radius = text.int();
            let goal = at::<VictoryMoveUnitToRadius>(a);
            goal.name().set(name);
            goal.pos().set([x, 0x1234_5678, z]);
            goal.radius().set(radius << 16);
        }
    }
    for (key, entry, base) in [(&b"UnitTypePassesX\0"[..], 44, 45), (&b"UnitTypePassesZ\0"[..], 46, 47)] {
        if import::tdf_text(record, key, &mut buffer) {
            if let Some(a) = make(conditions, Victory, 52, entry, Some(base)) {
                let mut text = Text { bytes: whole_text(&buffer), at: 0 };
                let name = type_name(text.name());
                text.comma();
                let line = text.int() >> 4;
                let goal = at::<UnitTypePasses>(a);
                goal.name().set(name);
                goal.line().set(line);
            }
        }
    }
    let t = int(b"VictoryTimerRunsOut\0", 0);
    if t > 0 {
        if let Some(a) = make(conditions, Victory, 16, 43, None) {
            at::<TimerRunsOut>(a).end_tick().set((t as u32).wrapping_mul(30));
        }
    }
    if int(b"CommanderKilled\0", 0) != 0 {
        make(conditions, Defeat, 12, 14, None);
    }
    if int(b"AllUnitsKilled\0", 0) != 0 {
        make(conditions, Defeat, 16, 6, Some(7));
    }
    if import::tdf_text(record, b"AllUnitsKilledOfType\0", &mut buffer) {
        if let Some(a) = make(conditions, Defeat, 54, 8, Some(9)) {
            at::<AllOfTypeKilled>(a).name().set(name_of(whole_text(&buffer)));
        }
    }
    if import::tdf_text(record, b"UnitTypeKilled\0", &mut buffer) {
        if let Some(a) = make(conditions, Defeat, 48, 16, None) {
            let mut text = Text { bytes: whole_text(&buffer), at: 0 };
            let name = name_of(text.name());
            text.comma();
            let goal = at::<UnitTypeKilled>(a);
            goal.name().set(name);
            goal.num_left_to_kill().set(text.int());
        }
    }
    let t = int(b"DeathTimerRunsOut\0", 0);
    if t > 0 {
        if let Some(a) = make(conditions, Defeat, 16, 15, None) {
            at::<TimerRunsOut>(a).end_tick().set((t as u32).wrapping_mul(30));
        }
    }
    for (key, entry, base) in [(&b"AnyUnitPassesX\0"[..], 10, 11), (&b"AnyUnitPassesZ\0"[..], 12, 13)] {
        let t = int(key, -1);
        if t >= 0 {
            if let Some(a) = make(conditions, Defeat, 20, entry, Some(base)) {
                at::<AnyUnitPasses>(a).line().set(t >> 4);
            }
        }
    }
    if conditions.victory_count().get() == 0 {
        add_default_victory(conditions);
    }
    if conditions.defeat_count().get() == 0 {
        add_default_defeat(conditions);
    }
}
