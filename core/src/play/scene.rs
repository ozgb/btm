//! What a frame's operations show: the scene beside `Packet::ops` (`specs/client-lua.md`, section 4.15). A renderer may use it or not;
//! the operations are the same with and without it, and nothing here is read by the match, hashed or recorded.
//!
//! It describes only operations that are in the list. Places are the map's, 16.16.
use std::ops::Range;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

/// A part of the frame, by what is drawn in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Terrain,
    /// What client scripts draw on the ground.
    Ground,
    World,
    /// The interface's marks in the world, under the fog: order lines and hit point bars.
    Marks,
    /// What client scripts draw over the world, under the fog.
    Scripts,
    /// The fog of war, and the black where the map ends.
    Fog,
    Interface,
}

impl Layer {
    pub(super) const ALL: [Layer; 7] = [Layer::Terrain, Layer::Ground, Layer::World, Layer::Marks, Layer::Scripts, Layer::Fog, Layer::Interface];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Unit,
    /// The box around a selected unit.
    Selection,
    Feature,
    Shot,
    /// The picture of an explosion or a splash.
    Blast,
    /// A flying face of a shattered piece; its flame is a `Blast` of the same `id`.
    Shard,
    /// A whole piece of a unit that flies off.
    Piece,
    Smoke,
    Flame,
    Nano,
    /// Wakes and bubbles.
    Wake,
    /// The hit point bar and the group number of a unit, of that unit's `id`.
    Bar,
    /// The box of the build site, and that of the drag, whose one corner follows the pointer. They are over the fog and on the map.
    Site,
    Drag,
}

impl Kind {
    pub(super) const ALL: [Kind; 14] =
        [Kind::Unit, Kind::Selection, Kind::Feature, Kind::Shot, Kind::Blast, Kind::Shard, Kind::Piece, Kind::Smoke, Kind::Flame, Kind::Nano, Kind::Wake, Kind::Bar, Kind::Site, Kind::Drag];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    /// Its operations in `Packet::ops`, never none. One thing may have several entries.
    pub ops: Range<usize>,
    /// Those of them that a script drew for a `Selection`: as the layers of the scripts, they are drawn as if the view had no room round it.
    pub script: Range<usize>,
    pub kind: Kind,
    /// Only its shadow. A model draws its own shadow and has no entry for it.
    pub shadow: bool,
    /// The player sees the place now. The game draws explosions, wreckage and some smoke that the fog then hides.
    pub seen: bool,
    /// The same in each frame while the thing is in the player's view, and no other thing's before or after.
    pub id: u64,
    /// Its type: of a unit or a piece the unit type, of a feature the feature type, of a shot the weapon.
    pub of: Option<u16>,
    /// The number that a unit has in the match, as the scripts know it.
    pub unit: Option<u16>,
    pub at: [i32; 3],
    /// Where a shot started; a beam runs from there to `at`. `seen` doesn't cover it: it can be under the fog. None for a `cruise` weapon.
    pub from: Option<[i32; 3]>,
}

/// The place of the world in the frame. The map's point (x, y, z) is drawn at `rect`'s corner + (x, z - y / 2) - `camera`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// The target it is drawn on: the screen, or the surface of a scaled view.
    pub target: String,
    /// x0, y0, x1, y1, the last two exclusive.
    pub rect: [i32; 4],
    pub camera: (i32, i32),
    /// How much of `rect` on each side is room round what the screen shows, for a picture from a little further back. The layers of the
    /// scripts and of the interface are drawn as if there were none, their places this much to the left and up.
    pub margin: i32,
}

/// How a renderer is to draw a unit or a feature in place of the game's way, as client scripts have it (`specs/client-lua.md`, section
/// 4.19). It is of this player's picture alone. The numbers are finite and in the ranges of that section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// To the right and down on the screen, in world pixels.
    pub shift: [f32; 2],
    /// Higher above its place, in the map's heights. The shadow stays on the ground.
    pub up: f32,
    /// How far it has turned about its foot from upright, towards the direction `toward` on the map, in radians: 0 is east, and a
    /// quarter turn south.
    pub lean: f32,
    pub toward: f32,
    /// How far its top is moved to the right and down. What is lower goes less far, by the curve of that section.
    pub bend: [f32; 2],
    /// The colour that its own are mixed with, and how much of it there is.
    pub colour: [f32; 3],
    pub tint: f32,
    /// How much of the thing's own light and shade that colour has.
    pub shade: f32,
    pub alpha: f32,
    /// How much is left of its shadow.
    pub shadow: f32,
    /// It gives its height to the shaders of mods where its alpha lets the world through too.
    pub solid: bool,
    /// Another colour for what is above a part of its height. It stands in for the game's effect on a unit under construction too.
    pub split: Option<Split>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// The part of the height, 0 to 1.
    pub at: f32,
    pub colour: [f32; 3],
    pub tint: f32,
    pub shade: f32,
    pub alpha: f32,
}

impl Default for Look {
    /// As the game draws it.
    fn default() -> Look {
        Look { shift: [0.0; 2], up: 0.0, lean: 0.0, toward: 0.0, bend: [0.0; 2], colour: [1.0; 3], tint: 0.0, shade: 0.0, alpha: 1.0, shadow: 1.0, solid: false, split: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub view: View,
    /// In the order of the operations, without gaps from the first layer's start to the frame's end. A layer may come more than once.
    pub layers: Vec<(Layer, Range<usize>)>,
    /// In the order of the operations.
    pub things: Vec<Thing>,
    /// The mods that have shaders, in the running order.
    pub shaders: Vec<ModShaders>,
    /// The things that client scripts have drawn in another way, by their places in `things`, in that order. A carried unit's is its own,
    /// and what moves its carrier moves it too.
    pub looks: Vec<(usize, Look)>,
    /// False: the shadows of all things are left out.
    pub shadows: bool,
    /// Where the renderer says whether it draws the looks.
    pub looked: Status,
}

/// A mod's shaders, for a renderer that runs them on the world (`specs/client-lua.md`, section 4.16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModShaders {
    pub name: String,
    /// In the manifest's order.
    pub shaders: Vec<Shader>,
    /// The pictures of its own that they draw into and read, in the manifest's order.
    pub pictures: Vec<Picture>,
    /// Its settings' values now, in declaration order.
    pub settings: Vec<i32>,
    /// Where the renderer says how long they take, and how long they may take before they count as slow.
    pub took: Took,
    pub may_take: Took,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shader {
    pub name: String,
    /// The file. It is the same `Arc` as long as the mod is loaded.
    pub text: Arc<Vec<u8>>,
    pub part: ShaderPart,
    /// The player has it switched on.
    pub on: bool,
    /// What the mod's script sent it for this frame.
    pub sent: Sent,
    /// Where the renderer says what became of it.
    pub shown: Status,
}

/// Where in a frame a shader runs, and what it draws, as its part in the manifest and its file say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShaderPart {
    pub at: ShaderAt,
    /// How many corners each shape has, and how they are put on the picture. None: it gives the whole picture anew.
    pub shapes: Option<(u32, ShaderBlend)>,
    /// The place in the mod's pictures of the one that it draws into. None: the world.
    pub into: Option<u8>,
    /// Those of the ones that it reads, the first ones here.
    pub reads: [Option<u8>; READS],
}

/// The most pictures that a shader reads.
pub const READS: usize = 8;

/// A picture of a mod's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub name: String,
    pub size: PictureSize,
    /// Of 16-bit floats, over 1 and below 0 too, and not of 8 bits from 0 to 1.
    pub wide: bool,
    /// It holds what was drawn into it in earlier frames.
    pub keep: bool,
    /// It goes on from the other side past its edge.
    pub repeat: bool,
    /// How many it is, each with half of the sides of the one before: 1 or more.
    pub levels: u32,
    pub made: Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureSize {
    /// The view as it is drawn, with each side divided by this.
    View(u32),
    /// The view in pixels of the world, which is as large at every scale, with each side divided by this.
    World(u32),
    /// Its width and height.
    Fixed(u32, u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShaderAt {
    /// After the terrain and what scripts draw on the ground.
    Ground,
    /// After the things of the world.
    World,
    /// After all but the interface.
    #[default]
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShaderBlend {
    #[default]
    Over,
    Add,
    Max,
    /// The colour is added, and the larger alpha stays. Only into a picture of the mod's.
    AddMax,
    /// It takes the place of what is there, the alpha as well. Only into a picture of the mod's.
    Set,
    /// Over, and with a height.
    Solid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    /// Little-endian `vec4<f32>`, with no NaN and no infinity: at most 256, or 65536 for shapes.
    pub data: Vec<u8>,
    /// How many shapes are drawn.
    pub shapes: u32,
}

/// What became of a shader, as the renderer that was given it last said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderState {
    /// No frame was drawn yet.
    Waiting,
    /// It runs on the frames it is for.
    On,
    /// The renderer runs none.
    Unavailable,
    /// It is not valid, or the graphics adapter refused it.
    Failed,
    /// The mod's shaders took too long and were switched off.
    Slow,
}

/// How long a mod's shaders took in the last frame that was timed, or may take, in milliseconds: a place that is shared as `Status` is.
#[derive(Clone, Debug)]
pub struct Took(Arc<AtomicU32>);

impl Took {
    pub fn get(&self) -> Option<f32> {
        Some(f32::from_bits(self.0.load(Ordering::Relaxed))).filter(|ms| !ms.is_nan())
    }

    pub fn set(&self, ms: Option<f32>) {
        self.0.store(ms.unwrap_or(f32::NAN).to_bits(), Ordering::Relaxed);
    }
}

impl Default for Took {
    fn default() -> Took {
        Took(Arc::new(AtomicU32::new(f32::NAN.to_bits())))
    }
}

impl PartialEq for Took {
    fn eq(&self, other: &Took) -> bool {
        self.get() == other.get()
    }
}

impl Eq for Took {}

/// A place for `ShaderState` that the match and the renderer share, each on its own thread.
#[derive(Clone, Debug, Default)]
pub struct Status(Arc<AtomicU8>);

impl Status {
    const ALL: [ShaderState; 5] = [ShaderState::Waiting, ShaderState::On, ShaderState::Unavailable, ShaderState::Failed, ShaderState::Slow];

    pub fn get(&self) -> ShaderState {
        Status::ALL[self.0.load(Ordering::Relaxed) as usize]
    }

    pub fn set(&self, s: ShaderState) {
        self.0.store(s as u8, Ordering::Relaxed);
    }
}

impl PartialEq for Status {
    fn eq(&self, other: &Status) -> bool {
        self.get() == other.get()
    }
}

impl Eq for Status {}

/// How often the renderer made a picture, which is all 0 then. The match and the renderer share it, each on its own thread.
#[derive(Clone, Debug, Default)]
pub struct Count(Arc<AtomicU32>);

impl Count {
    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn add(&self, n: u32) {
        self.0.fetch_add(n, Ordering::Relaxed);
    }
}

impl PartialEq for Count {
    fn eq(&self, other: &Count) -> bool {
        self.get() == other.get()
    }
}

impl Eq for Count {}
