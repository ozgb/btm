//! The network group, as outside a net game: nothing is sent and nothing is written.
use btm_abi::{Player, Unit, WeaponDef, WeaponSlot};

#[no_mangle]
pub extern "C" fn BroadcastPlayerInfo() {}

#[no_mangle]
pub extern "C" fn SendNewUnit(_unit: Unit) {}

#[no_mangle]
pub extern "C" fn SendBuilderLink(_builder: Unit, _constructed: Unit) {}

#[no_mangle]
pub extern "C" fn SendUnitKilled(_unit: Unit, _severity: i32, _wreckage: i32, _kill: i32) {}

#[no_mangle]
pub extern "C" fn SendUnitDamage(_source: Unit, _target: Unit, _amount: i32, _kind: i32, _extra: i32) {}

#[no_mangle]
pub extern "C" fn SendAttach(_unit: Unit, _carrier: Unit, _piece: i32, _mode: i32) {}

#[no_mangle]
pub extern "C" fn SendOwnershipTransfer(_unit: Unit, _owner: Player) {}

#[no_mangle]
pub extern "C" fn SendActivateFlags(_unit: Unit) {}

#[no_mangle]
pub extern "C" fn SendWeaponFire(_shooter: Unit, _slot: WeaponSlot, _target: Unit, _origin: u32, _aim: u32) {}

#[no_mangle]
pub extern "C" fn SendWeaponFireAt(_weapon: i32, _origin: u32, _aim: u32) {}

#[no_mangle]
pub extern "C" fn SendProjectileDetonated(_attacker: Unit, _projectile: u32) {}

#[no_mangle]
pub extern "C" fn SendFeatureHit(_weapon: WeaponDef, _x: i32, _z: i32) {}

#[no_mangle]
pub extern "C" fn SendFeatureKilled(_x: i32, _z: i32) {}

#[no_mangle]
pub extern "C" fn SendFeatureBurning(_x: i32, _z: i32) {}

#[no_mangle]
pub extern "C" fn SendFeatureReclaimed(_reclaimer: Unit, _x: i32, _z: i32) {}

#[no_mangle]
pub extern "C" fn SendScriptCall(_unit: Unit, _index: i32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SendScriptCallByName(_unit: Unit, _name: u32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SendShareMetal(_from: i32, _to: i32, _amount: f32) {}

#[no_mangle]
pub extern "C" fn SendShareEnergy(_from: i32, _to: i32, _amount: f32) {}

#[no_mangle]
pub extern "C" fn SendShareMapInfo(_from: i32, _to: i32) {}

#[no_mangle]
pub extern "C" fn BroadcastPlayerEconomy(_player: Player) {}

#[no_mangle]
pub extern "C" fn SendUnitStates(_owner: Player) {}
