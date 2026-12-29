//! `LoadTntMap`: the map from its file.
use crate::block::{game, map_flags, offset_of};
use crate::cells::{close, make_bare, Map, ROW_HEIGHT};
use crate::import::{
    allocate_buckets, fatal_error, init_feature_anim_pool, load_feature_type, name_slot, place_mission_features, read_file, sim_alloc_tagged,
    stamp_feature_metal, text, MissionFile, MissionParams, PlaceFeature, Publish, TntInfo, WindLimits,
};
use crate::{height_grid, los_tables};
use btm_abi::{record, BlockArray, BlockRef, Cell, Eye, Record, Table, Text};

record! {
    struct TntHeader: 68 {
        whole: TntInfo = 0,
        version: u32 = 0,
        width: u32 = 4,
        height: u32 = 8,
        /// The offsets in the file of the cells' attributes and of the features' names.
        attributes: u32 = 16,
        feature_count: u32 = 28,
        feature_names: u32 = 32,
        sea_level: u8 = 36,
        min_wind: i32 = 40,
        max_wind: i32 = 44,
        gravity: i32 = 52,
    }

    struct FeatureName: 132 {
        /// The first byte of a text.
        first: u8 = 4,
    }

    /// The attributes of a cell in a file of version 0x2000.
    struct Attributes: 4 {
        height: u8 = 0,
        feature: u16 = 1,
    }

    /// The attributes of a cell in a file of version 0x1020.
    struct OldAttributes: 8 {
        height: u8 = 0,
        feature: u8 = 2,
        metal: u8 = 6,
    }
}

/// The attributes of the cells, by the version of the file. The mission's figures count only with the newer one.
#[derive(Clone, Copy)]
enum Attribute {
    New(Table<Attributes>),
    Old(Table<OldAttributes>),
}

/// The values of `Attributes.feature` from here on are not the number of a feature.
const SPECIAL: u16 = 0xfffb;
/// Published as it is, before the features.
const EARLY: u16 = 0xfffc;
/// The same as `SPECIAL` for `OldAttributes.feature`.
const OLD_SPECIAL: u8 = 0xfc;

const CELL_FLAGS: u8 = 0x50;
const EYE_CAPACITY: u32 = 20;

pub fn load_map() {
    let params = MissionParams::now();
    let Some((file, _)) = read_file(name_slot(MissionFile::Terrain)) else {
        return fatal_error(text(c"missing map file"));
    };
    // SAFETY: a map file starts with the header.
    let header = unsafe { TntHeader::at(file) };
    let attributes = file.wrapping_add(header.attributes().get());
    let attributes = match header.version().get() {
        // SAFETY: a map file has the attributes of its version for each cell.
        0x2000 => Attribute::New(unsafe { Table::at(attributes) }),
        // SAFETY: as above.
        0x1020 => Attribute::Old(unsafe { Table::at(attributes) }),
        _ => return fatal_error(text(c"unknown map version")),
    };

    publish_wind(&params, header, attributes);
    set_scalars(&params, header, attributes);
    let cell_count = (header.width().get() * header.height().get()) as i32;
    let cells = sim_alloc_tagged(text(c"PLOT MEMORY"), Cell::SIZE as i32 * cell_count);
    game().cells().set(BlockRef::new(offset_of(cells)));
    let map = Map::now();
    let metal = match attributes {
        Attribute::New(_) if params.surface_metal >= 0 => params.surface_metal as u8,
        _ => 0,
    };
    for index in 0..cell_count {
        let cell = map.nth(index);
        make_bare(cell);
        cell.metal().set(metal);
    }

    init_feature_anim_pool(&header.whole().get());
    // SAFETY: a map file has the names of its features.
    let names = unsafe { Table::<FeatureName>::at(file.wrapping_add(header.feature_names().get())) };
    for index in 0..header.feature_count().get() {
        // SAFETY: a name ends with a NUL.
        load_feature_type(unsafe { Text::at(names.nth(index).first().addr()) });
    }
    place_features(&map, attributes, cell_count);

    los_tables::build();
    let map = Map::now();
    for y in 0..map.height - 1 {
        for x in 0..map.width - 1 {
            map.fold_heights(x, y);
        }
    }
    allocate_buckets();
    height_grid::build();
    close_border(&map);
    if MissionParams::now().lava_world != 0 {
        let sea = header.sea_level().get();
        for index in 0..cell_count {
            let cell = map.nth(index);
            if cell.low().get() <= sea {
                close(cell);
            }
        }
    }

    let mask = sim_alloc_tagged(text(c"MAPPED MEMORY"), (cell_count as u32 * 2 / 4) as i32);
    game().visibility_mask().set(BlockArray::new(offset_of(mask)));
    stamp_feature_metal();
    game().eye_count().set(0);
    let eyes = sim_alloc_tagged(text(c"EYEBALL MEMORY"), (Eye::SIZE * EYE_CAPACITY) as i32);
    game().eyes().set(BlockRef::new(offset_of(eyes)));
    game().map_flags().update(|flags| flags & !map_flags::REDRAW_FOG);
}

fn publish_wind(params: &MissionParams, header: TntHeader, attributes: Attribute) {
    let or_default = |figure: i32, default: i32| if figure >= 0 { figure } else { default };
    let limits = match attributes {
        Attribute::New(_) => WindLimits::new(or_default(params.min_wind, 100), or_default(params.max_wind, 2000)),
        Attribute::Old(_) => WindLimits::new(header.min_wind().get(), header.max_wind().get()),
    };
    limits.publish();
}

fn set_scalars(params: &MissionParams, header: TntHeader, attributes: Attribute) {
    const DEFAULT_GRAVITY: i32 = 0x1fdb;
    const DEFAULT_TIDE: f32 = 0.5;
    let game = game();
    let gravity = match attributes {
        Attribute::New(_) => Some(params.gravity).filter(|gravity| *gravity >= 0),
        Attribute::Old(_) => Some(header.gravity().get()).filter(|gravity| *gravity != 0),
    };
    let gravity = gravity.map_or(DEFAULT_GRAVITY, |gravity| ((gravity as f64 * 65536.0) * 0.0011111111111111111f64) as i64 as i32);
    game.gravity().set(gravity);
    let tide = params.tidal_strength;
    game.tidal().set(if tide >= 0.0 { tide } else { DEFAULT_TIDE });
    game.sea_level().set(header.sea_level().get());
    let (width, height) = (header.width().get() as i32, header.height().get() as i32);
    game.width().set(width);
    game.height().set(height);
    game.base_x().set(width * 16);
    game.base_y().set(height * 16);
}

/// Gives the cells their attributes, and publishes the features on them.
fn place_features(map: &Map, attributes: Attribute, cell_count: i32) {
    let publish = |index: i32, feature: u16| {
        PlaceFeature::new([(index % map.width) as u32, (index / map.width) as u32], feature).publish();
    };
    for index in 0..cell_count {
        let cell = map.nth(index);
        cell.flags().set(CELL_FLAGS);
        match attributes {
            Attribute::New(attributes) => {
                let attributes = attributes.nth(index as u32);
                cell.height().set(attributes.height().get());
                if attributes.feature().get() == EARLY {
                    publish(index, EARLY);
                }
            }
            Attribute::Old(attributes) => {
                let attributes = attributes.nth(index as u32);
                cell.height().set(attributes.height().get());
                cell.metal().set(attributes.metal().get());
            }
        }
    }
    for index in 0..cell_count {
        let feature = match attributes {
            Attribute::New(attributes) => Some(attributes.nth(index as u32).feature().get()).filter(|feature| *feature < SPECIAL),
            Attribute::Old(attributes) => {
                let feature = attributes.nth(index as u32).feature().get();
                (feature < OLD_SPECIAL).then_some(feature as u16)
            }
        };
        if let Some(feature) = feature {
            publish(index, feature);
        }
    }
    if let Attribute::New(_) = attributes {
        place_mission_features();
    }
}

/// Closes the cells that the screen shows past the edges of the map.
fn close_border(map: &Map) {
    let map_height = map.height * ROW_HEIGHT - 128;
    game().map_width().set(map.width * 16 - 32);
    game().map_height().set(map_height);
    for y in 0..map.height {
        close(map.cell(map.width - 2, y));
        close(map.cell(map.width - 1, y));
    }
    let shown_row = |x: i32, y: i32| ROW_HEIGHT * y - (map.cell(x, y).height().get() as i32 >> 1);
    for x in 0..map.width {
        for y in 0..map.height {
            if shown_row(x, y) >= 0 {
                break;
            }
            close(map.cell(x, y));
        }
    }
    for x in 0..map.width {
        for y in (1..map.height).rev() {
            if shown_row(x, y) <= map_height {
                break;
            }
            close(map.cell(x, y - 1));
        }
    }
}
