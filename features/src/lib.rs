//! The features module (`specs/features.md`): the slots of its manifest entry.
#![no_std]

mod block;
mod event;
mod felling;
mod fire;
mod hooks;
mod import;
mod load;
mod placing;
mod pool;
mod setup;
mod update;

use block::{content, feature_type, feature_types, footprint, game, marker, offsets, origin_of_covered, type_on, Content, Vec3};
use btm_abi::{record, Cell, Feature, Record, Text, Word};
use import::map_cell;
use pool::{link, List, SpotId};

#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn() -> i32 = FeatureTypeCount;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    pub struct Position: 12 {
        xyz: Vec3 = 0,
    }

    /// A `Point16`: a column and a row.
    pub struct Point: 4 {
        xz: [i16; 2] = 0,
    }

    /// A `TntInfo`, of which nothing is read.
    pub struct MapInfo: 4 {}
}

fn given<R: Record>(argument: R) -> Option<R> {
    (argument.addr() != 0).then_some(argument)
}

#[no_mangle]
pub extern "C" fn UpdateFeatures() {
    feature_types().for_each(update::animate);
    update::scan();
    let mut next = List::Used.head();
    while let Some(id) = next {
        next = update::update(id);
    }
}

#[no_mangle]
pub extern "C" fn FeatureTypeCount() -> i32 {
    game().feature_count().get()
}

#[no_mangle]
pub extern "C" fn AnimateFeatureType(number: i32) {
    if (0..game().feature_count().get()).contains(&number) {
        update::animate(feature_type(number as u16));
    }
}

#[no_mangle]
pub extern "C" fn ScanFeatureCell() {
    update::scan();
}

#[no_mangle]
pub extern "C" fn FirstFeatureSpot() -> i32 {
    link(List::Used.head())
}

#[no_mangle]
pub extern "C" fn UpdateFeatureSpot(number: i32) -> i32 {
    let id = (0..SpotId::COUNT).contains(&number).then(|| SpotId::new(number as u16));
    link(id.and_then(update::update))
}

#[no_mangle]
pub extern "C" fn GetCellFeature(cell: Cell) -> i32 {
    let feature = given(cell).map_or(marker::NONE, |cell| match content(cell) {
        Content::Origin(number) => number,
        Content::Covered => origin_of_covered(cell).feature().get(),
        Content::Marker => marker::NONE,
    });
    feature as i32
}

#[no_mangle]
pub extern "C" fn GetFootprintCentre(cell: Point, feature: Feature, out: Position) {
    if let (Some(cell), Some(feature), Some(out)) = (given(cell), given(feature), given(out)) {
        let [x, z] = cell.xz().get().map(i32::from);
        out.xyz().set(placing::centre(footprint(feature), x, z));
    }
}

/// `cell` and `size` may be null.
#[no_mangle]
pub extern "C" fn FindFeatureAtPos(pos: Position, cell: Point, size: Point) -> i32 {
    find_feature(pos, cell, size).unwrap_or(marker::NONE) as i32
}

fn find_feature(pos: Position, cell_out: Point, size_out: Point) -> Option<u16> {
    let [x, _, z] = given(pos)?.xyz().get();
    let (mut x, mut z) = ((x >> 20) as i16, (z >> 20) as i16);
    let mut cell = map_cell(x as i32, z as i32)?;
    if let Content::Covered = content(cell) {
        let (columns, rows) = offsets(cell);
        x = x.wrapping_sub(columns as i16);
        z = z.wrapping_sub(rows as i16);
        cell = map_cell(x as i32, z as i32)?;
    }
    let number = type_on(cell)?;
    if let Some(out) = given(cell_out) {
        out.xz().set([x, z]);
    }
    if let Some(out) = given(size_out) {
        out.xz().set(feature_type(number).footprint().get());
    }
    Some(number)
}

#[no_mangle]
pub extern "C" fn Apply(event: event::Header, size: i32) -> i32 {
    event::apply(event, size) as i32
}

#[no_mangle]
pub extern "C" fn Place(event: event::Placement) -> i32 {
    event::place_event(event) as i32
}

#[no_mangle]
pub extern "C" fn LoadFeatureFileList() {
    load::list_files();
}

#[no_mangle]
pub extern "C" fn NopAfterFeatureEnum() {}

#[no_mangle]
pub extern "C" fn FreeFeatureFileList() {
    load::forget_files();
}

#[no_mangle]
pub extern "C" fn InitFeatureAnimPool(_info: MapInfo) {
    setup::init_pool();
}

#[no_mangle]
pub extern "C" fn LoadFeatureType(name: Text) -> i32 {
    load::load_type(load::bytes_of(name)) as i32
}

#[no_mangle]
pub extern "C" fn FindOrLoadFeatureType(name: Text) -> i32 {
    load::find_or_load(load::bytes_of(name)) as i32
}

#[no_mangle]
pub extern "C" fn ResolveFeatureLinks() {
    load::link_types();
}

#[no_mangle]
pub extern "C" fn PlaceMissionFeatures() {
    setup::place_mission_features();
}

#[no_mangle]
pub extern "C" fn StampFeatureMetal() {
    setup::stamp_metal();
}
