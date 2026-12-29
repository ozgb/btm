//! The load region (`specs/engine.md`, 4.8).
use crate::block::{head, round_up_to_8, zero};
use crate::fail::{fail, Message};

const REGION: u32 = 0x1010_0000;
const REGION_SIZE: u64 = 67_108_864;

// The kinds of a load that matter here, of `EngineLoadKind`.
const PROCESS_START: i32 = 0;
const MATCH: i32 = 1;

#[no_mangle]
pub extern "C" fn LoadAlloc(size: u32) -> u32 {
    let head = head();
    if head.load_depth().get() == 0 {
        fail(b"load_data: LoadAlloc outside a load");
    }
    let size = round_up_to_8(size).max(8);
    let fill = head.load_fill().get();
    if fill as u64 + size > REGION_SIZE {
        fail(b"load_data: the region is full");
    }
    // SAFETY: the bytes lie in the region, and nothing has them yet.
    unsafe { zero(REGION + fill, size as u32) };
    head.load_fill().set(fill + size as u32);
    REGION + fill
}

#[no_mangle]
pub extern "C" fn LoadBegin(kind: i32) {
    let head = head();
    let depth = head.load_depth().get();
    let mark = head.load_mark().get();
    if depth == 0 && kind == MATCH && mark > 0 {
        head.load_fill().set(mark);
    }
    head.load_depth().set(depth + 1);
}

#[no_mangle]
pub extern "C" fn LoadEnd(kind: i32) {
    let head = head();
    let depth = head.load_depth().get();
    if depth == 0 {
        return;
    }
    head.load_depth().set(depth - 1);
    if depth == 1 && kind == PROCESS_START {
        head.load_mark().set(head.load_fill().get());
    }
}

/// Ends the run for an address that is neither null nor in the used part of the region.
pub fn check_address(address: u32) {
    let end = REGION as u64 + head().load_fill().get() as u64;
    if address != 0 && !(REGION as u64..end).contains(&(address as u64)) {
        Message::new().text(b"load_data: ").hexadecimal(address).text(b" is not a load address").fail();
    }
}
