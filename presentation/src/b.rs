//! Chapter 4.B: the features, the fog of war, the sight test and the animation clock (4.B).
#![allow(dead_code)]

/// The first view of a match: builds the feature table (4.B.2).
pub unsafe fn match_start() {}

/// Stage `B.F1`: the features of pass 1 in the window.
pub unsafe fn stage_f1() {}

/// Stage `B.F2(r)`: the features of pass 2 of map row `r`.
pub unsafe fn stage_f2(_row: i32) {}

/// Stage `B.Fog`.
pub unsafe fn stage_fog() {}

/// `B-Sight`: the point (16.16 coordinates) is in sight (4.B.7).
pub unsafe fn in_sight(_x: i32, _y: i32, _z: i32) -> bool {
    true
}

/// The feature definition `idx` of the feature table: its name and its `object` key (the 3DO file), as the files spell them;
/// None when the index has no definition. Used by chapter C's `draw_feature_model` (4.C.8).
pub unsafe fn feature_def_names(_idx: u32) -> Option<(&'static [u8], &'static [u8])> {
    None
}
