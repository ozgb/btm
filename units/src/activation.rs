//! The activation bits of a unit, and what a change of them starts.
use crate::block::{activation_flags as bit, is_simulated};
use crate::import::{send_activate_flags, speak, start, SimEvent, Speech};
use crate::references::notify;
use btm_abi::Unit;

/// Sets or clears the bits of `mask` in the unit's `activateFlags`.
pub fn change(unit: Unit, mask: u8, is_set: bool) {
    /// What the orders at a unit that cloaks are told.
    const TARGET_CLOAKED: u32 = 0x10000;
    let old = unit.activate_flags().get();
    let new = if is_set { old | mask } else { old & !mask };
    unit.activate_flags().set(new);
    if new == old {
        return;
    }
    let (gained, lost) = (new & !old, old & !new);
    if gained & bit::ON != 0 {
        start(unit, c"Activate");
        speak(unit, Speech::SwitchedOn);
    }
    if lost & bit::ON != 0 {
        start(unit, c"Deactivate");
        speak(unit, Speech::SwitchedOff);
    }
    if gained & bit::BUILDING != 0 {
        start(unit, c"StartBuilding");
    }
    if lost & bit::BUILDING != 0 {
        start(unit, c"StopBuilding");
    }
    if gained & bit::CLOAKED != 0 {
        speak(unit, Speech::Cloaked);
        notify(unit, TARGET_CLOAKED);
    }
    if lost & bit::CLOAKED != 0 {
        speak(unit, Speech::Uncloaked);
    }
    SimEvent::SelectionOrdersDirty(unit).record();
    if is_simulated(unit) {
        send_activate_flags(unit);
    }
}
