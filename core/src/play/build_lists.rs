//! What a player may order a unit to build in a match between people (`specs/engine-play.md`, section 4.15).
//!
//! The interface offers what the menu files give a type's build pages, and nothing after it asks whether the type builds that: a
//! changed program could have a commander build any unit. So every machine holds each build order to the same files before it is given.

use super::cmds::{type_name, units_base};
use super::host::Host;
use super::iface_cmds::{REF_OFFSET, REF_STRIDE};
use super::layout_gen as L;
use super::routes::kind as K;
use files::vfs::{FindSource, GameFiles, LoadOutcome};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Names in upper case.
type Names = BTreeSet<Vec<u8>>;

/// The unit types that each type of the loaded match may be ordered to build, by the type's number. Made before the first tick and
/// never read anew: what an order is held to is what the peers compared.
#[derive(Default)]
pub struct BuildLists(Vec<Names>);

/// The menu files, read once for all the types.
struct Menus<'a> {
    files: &'a GameFiles,
    /// Whether a loose file on this machine's disk comes before the archives, as the interface reads them.
    loose: bool,
    /// The builder, the page (the first is 1) and the unit of each entry of `download\*.TDF`; and those of the sides' `CANBUILD`
    /// lists, by which the computer players build, on page 0.
    entries: Vec<(Vec<u8>, i32, Vec<u8>)>,
    /// The buttons of the panels that the types share: `<prefix>GEN` and `<prefix>DL` of each side.
    shared: Names,
}

const SIDES: &[u8] = b"gamedata\\sidedata.tdf";

/// The interface takes the prefixes of so many sides, and so many bytes of each.
const MAX_SIDES: usize = 6;
const MAX_PREFIX: usize = 7;

/// A click on a button with one of these in its name turns the panel's page and orders no unit, though `CORBUILD` is a unit too.
const PAGE_BUTTONS: [&[u8]; 4] = [b"PREV", b"NEXT", b"ORDERS", b"BUILD"];

/// The first gadget of a file is the panel itself, which may be named as a unit type is (`<prefix>GEN`).
const THE_PANEL: usize = 1;

/// The most pages the interface opens for a type.
const MAX_PAGES: i32 = 30_000;

impl Menus<'_> {
    fn new(files: &GameFiles, loose: bool) -> Result<Menus<'_>, String> {
        let mut menus = Menus { files, loose, entries: Vec::new(), shared: Names::new() };
        let sides = sections(&menus.file(&[SIDES])?.unwrap_or_default());
        for builder in &sides {
            let units = builder.fields.iter().filter(|(key, _)| key.to_ascii_uppercase().starts_with(b"CANBUILD"));
            menus.entries.extend(units.map(|(_, unit)| (builder.name.clone(), 0, unit.clone())));
        }
        // an archived file that a loose one hides isn't in the listing by itself, so the name is looked up whatever its source
        let names: Names = files.find(b"download\\*.TDF", -1, 1).iter().filter(|e| !e.is_dir()).map(|e| e.name.to_ascii_uppercase()).collect();
        for name in names {
            let Some(text) = menus.file(&[b"download\\", &name])? else { continue };
            for entry in sections(&text).iter().filter(|s| s.depth == 1) {
                if let (Some(builder), Some(unit)) = (entry.get(b"UNITMENU"), entry.get(b"UNITNAME")) {
                    let page = entry.get(b"MENU").map_or(0, files::tdf::parse_tdf_integer);
                    menus.entries.push((builder.to_vec(), page, unit.to_vec()));
                }
            }
        }
        // not the match's `SideDef.nameprefix`, which has room for three letters
        for number in 0..MAX_SIDES {
            let name = format!("SIDE{number}");
            let Some(side) = sides.iter().find(|s| s.depth == 1 && s.name.eq_ignore_ascii_case(name.as_bytes())) else { break };
            let prefix = side.get(b"NAMEPREFIX").unwrap_or_default();
            for panel in [&b"GEN"[..], b"DL"] {
                let buttons = menus.panel(&prefix[..prefix.len().min(MAX_PREFIX)], panel, THE_PANEL)?.unwrap_or_default();
                menus.shared.extend(buttons);
            }
        }
        Ok(menus)
    }

    /// The text of a file, None when it isn't there. One that is there and can't be read is an error, as it is wherever the load
    /// reads a file: a list without its units would refuse orders that the other machines give.
    fn file(&self, path: &[&[u8]]) -> Result<Option<Vec<u8>>, String> {
        let path = path.concat();
        match if self.loose { self.files.load(&path) } else { self.files.load_packed(&path) } {
            LoadOutcome::Data(text) => Ok(Some(text)),
            LoadOutcome::Nothing => Ok(None),
            LoadOutcome::Fatal => Err(format!("{}: an archived chunk could not be unpacked", String::from_utf8_lossy(&path))),
        }
    }

    /// The names in `guis\<owner><page>.GUI`, `after` as many gadgets. A click goes by the name alone, whatever else the button
    /// says; a mod's order goes by the buttons with the build attribute.
    fn panel(&self, owner: &[u8], page: &[u8], after: usize) -> Result<Option<Names>, String> {
        let Some(text) = self.file(&[b"guis\\", owner, page, b".GUI"])? else { return Ok(None) };
        let (mut names, mut gadgets) = (Names::new(), 0);
        for section in sections(&text) {
            gadgets += (section.depth == 1) as usize;
            let Some(name) = section.get(b"NAME").filter(|_| gadgets > after) else { continue };
            let has = |part: &[u8]| name.windows(part.len()).any(|w| w.eq_ignore_ascii_case(part));
            let builds = section.get(b"COMMONATTRIBS").is_some_and(|v| files::tdf::parse_tdf_integer(v) & 4 != 0);
            if builds || !PAGE_BUTTONS.iter().any(|part| has(part)) {
                add(&mut names, name);
            }
        }
        Ok(Some(names))
    }

    /// What the build pages of the type named `builder` have (`specs/presentation-interface.md`, 4.4.1 and 4.4.5).
    fn buttons(&self, builder: &[u8]) -> Result<Names, String> {
        let mut names = self.shared.clone();
        let mut has = |page: i32| -> Result<bool, String> {
            let buttons = self.panel(builder, page.to_string().as_bytes(), 0)?;
            Ok(buttons.map(|n| names.extend(n)).is_some())
        };
        has(0)?;
        let mut page = 2;
        if has(1)? {
            while page < MAX_PAGES && has(page)? {
                page += 1;
            }
        }
        // an entry of a downloaded unit makes the pages up to its own
        let entries = || self.entries.iter().filter(|(b, ..)| b.eq_ignore_ascii_case(builder));
        let last = entries().map(|(_, page, _)| *page).max().unwrap_or(0).min(MAX_PAGES);
        for page in page..last {
            has(page)?;
        }
        for (_, _, unit) in entries() {
            add(&mut names, unit);
        }
        Ok(names)
    }
}

/// The interface keeps 16 bytes of a button's name, and compares a longer one of the file whole for a mod.
fn add(names: &mut Names, name: &[u8]) {
    let name = name.to_ascii_uppercase();
    if name.len() > 16 {
        names.insert(name[..16].to_vec());
    }
    names.insert(name);
}

/// Makes the lists of the loaded match, and gives a hash of them, 0 with no list. Peers with other menu files would judge an order
/// differently, so it is part of the hash that they compare before the first tick. A loose menu file counts beside the archived one
/// that it hides.
pub fn read(h: &mut Host) -> Result<u64, String> {
    // the match's files, not what the player's own mods show of them
    #[cfg(feature = "mods")]
    super::machine::view_files(h);
    let types: Vec<Vec<u8>> = (1..h.g32(L::Game::unitDefCount)).map(|def| type_name(h, def).to_ascii_uppercase()).collect();
    let units: BTreeSet<&Vec<u8>> = types.iter().collect();
    let Some(files) = h.files.as_ref() else { return Ok(0) };
    let mut readings = vec![Menus::new(files, false)?];
    let is_loose = |path: &[u8]| files.find(path, -1, 0).iter().any(|e| e.source == FindSource::Disk && !e.is_dir());
    if [&b"guis\\*.GUI"[..], b"download\\*.TDF", SIDES].into_iter().any(is_loose) {
        readings.push(Menus::new(files, true)?);
    }
    // type 0 is no unit's
    let (mut lists, mut text) = (vec![Names::new()], Vec::new());
    for builder in &types {
        let mut names = Names::new();
        for menus in &readings {
            names.extend(menus.buttons(builder)?);
        }
        // the other gadgets' names order nothing
        names.retain(|name| units.contains(name));
        for unit in &names {
            text.extend([builder, &b":"[..], unit, b"\n"].concat());
        }
        lists.push(names);
    }
    h.build_lists = BuildLists(lists);
    Ok(if text.is_empty() { 0 } else { super::present::fnv1a(&text) })
}

/// Whether a player may have a unit of the type numbered `def` build the type named.
fn builds(h: &Host, def: u32, name: &[u8]) -> bool {
    h.build_lists.0.get(def as usize).is_some_and(|names| names.contains(name))
}

fn word(p: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([p[at], p[at + 1], p[at + 2], p[at + 3]])
}

/// The number of the type a group command has its units build, None for one that builds nothing. The orders module reads one byte of
/// the mode and of the order's number, and two of the type.
fn built_by_group(p: &[u8]) -> Option<u32> {
    const BUILD_MODE: u32 = 14;
    // `BuildingBuild`, `MobileBuild` and `VtolMobileBuild` of `specs/orders.md`, section 3
    const BUILD_ORDERS: [u32; 3] = [12, 25, 54];
    let (mode, order) = (word(p, 8), word(p, 12) & 0xff);
    let builds = word(p, 0) == K::ORDERS_GROUP_BUILD || mode & 0xff == BUILD_MODE || (mode == 0 && BUILD_ORDERS.contains(&order));
    builds.then(|| word(p, 40) & 0xffff)
}

/// What is given of a payload that `validate` let through: a build order only to those of its units that the player may have build
/// it, and not at all when there is none. A pure function of the payload, the state and the files the peers have alike.
pub fn admit<'a>(h: &Host, p: &'a [u8]) -> Result<Cow<'a, [u8]>, &'static str> {
    const REFUSED: &str = "the unit does not build that";
    // the type of the unit a slot holds, 0 for an empty one: its unit can have died since the order was given
    let def_of = |h: &Host, slot: u32| h.mem.r16(units_base(h) + L::Unit::SIZE * slot + L::Unit::unitDefIndex) as u32;
    let first = |p: &[u8]| (word(p, 4) - REF_OFFSET) / REF_STRIDE;
    match word(p, 0) {
        K::ORDERS_QUEUE_BUILD => {
            // the last byte is not read as part of the name
            let field = &p[12..43];
            let is_weapon = [b"MAKENUKE", b"MAKEANTI"].iter().any(|weapon| field.windows(8).any(|part| part == *weapon));
            let takes_out = word(p, 8) as i32 <= 0;
            let def = def_of(h, first(p));
            if is_weapon || takes_out || def == 0 {
                return Ok(Cow::Borrowed(p));
            }
            let name = field.split(|b| *b == 0).next().unwrap_or(field).to_ascii_uppercase();
            builds(h, def, &name).then_some(Cow::Borrowed(p)).ok_or(REFUSED)
        }
        K::ORDERS_GROUP_BUILD | K::ORDERS_GROUP_COMMAND => {
            let Some(built) = built_by_group(p) else { return Ok(Cow::Borrowed(p)) };
            if built == 0 || built >= h.g32(L::Game::unitDefCount) {
                return Err("no such unit type");
            }
            let name = type_name(h, built).to_ascii_uppercase();
            let (mut kept, mut can, mut cannot) = (p.to_vec(), false, false);
            for i in 0..512u32 {
                let (byte, bit) = (48 + (i / 8) as usize, 1 << (i % 8));
                if p[byte] & bit == 0 {
                    continue;
                }
                match def_of(h, first(p) + i) {
                    0 => {}
                    def if builds(h, def, &name) => can = true,
                    _ => {
                        cannot = true;
                        kept[byte] &= !bit;
                    }
                }
            }
            match (can, cannot) {
                (_, false) => Ok(Cow::Borrowed(p)),
                (true, true) => Ok(Cow::Owned(kept)),
                (false, true) => Err(REFUSED),
            }
        }
        _ => Ok(Cow::Borrowed(p)),
    }
}

/// A section of a menu file: its name, how deep it is, the file itself being 0, and its own fields.
struct Section {
    name: Vec<u8>,
    depth: usize,
    fields: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Section {
    /// The last value a key was given.
    fn get(&self, key: &[u8]) -> Option<&[u8]> {
        self.fields.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_slice())
    }
}

/// The sections of a TDF text as the interface reads one (`presentation/src/tdf.rs`). It makes do with a text that `files::tdf`
/// refuses, so a button of a badly written page is offered and must be found here too.
fn sections(text: &[u8]) -> Vec<Section> {
    let text = without_comments(text);
    let until = |from: usize, ends: &[u8]| text[from..].iter().position(|b| ends.contains(b)).map_or(text.len(), |n| from + n);
    let mut all = vec![Section { name: Vec::new(), depth: 0, fields: Vec::new() }];
    let mut open = vec![0];
    let mut name = Vec::new();
    let mut at = 0;
    while at < text.len() {
        match text[at] {
            b'[' => {
                let end = until(at, b"]");
                name = trimmed(&text[at + 1..end]);
                at = end + 1;
            }
            b'{' => {
                all.push(Section { name: std::mem::take(&mut name), depth: open.len(), fields: Vec::new() });
                open.push(all.len() - 1);
                at += 1;
            }
            b'}' => {
                if open.len() > 1 {
                    open.pop();
                }
                at += 1;
            }
            b if b <= b' ' || b == b';' => at += 1,
            _ => {
                let end = until(at, b"=;}{[");
                if text.get(end) != Some(&b'=') {
                    at = end;
                    continue;
                }
                let to = until(end + 1, b";}");
                all[*open.last().unwrap_or(&0)].fields.push((trimmed(&text[at..end]), trimmed(&text[end + 1..to])));
                at = to;
            }
        }
    }
    all
}

fn trimmed(text: &[u8]) -> Vec<u8> {
    let is_space = |b: &u8| *b <= b' ';
    let from = text.iter().position(|b| !is_space(b)).unwrap_or(text.len());
    let to = text.iter().rposition(|b| !is_space(b)).map_or(from, |n| n + 1);
    text[from..to].to_vec()
}

fn without_comments(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with(b"//") {
            at = rest.iter().position(|b| *b == b'\n').map_or(text.len(), |n| at + n);
        } else if rest.starts_with(b"/*") {
            at = rest[2..].windows(2).position(|w| w == b"*/").map_or(text.len(), |n| at + n + 4);
            out.push(b' ');
        } else {
            out.push(text[at]);
            at += 1;
        }
    }
    out
}
