//! How a client script has units and features drawn (`specs/client-lua.md`, section 4.19): what prelude.lua's `Look` gives for the next
//! frame, and what comes of it for the things of that frame.
use super::api::{self, bad, flag, ints, Columns, Out};
use super::lua::{Arg, Enc};
use super::{running, spend, Cost};
use crate::play::host::Host;
use crate::play::machine::host;
use crate::play::scene::{Kind, Look, ShaderState, Split, Thing};
use crate::wasm::Caller;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

type C<'a, 'b> = &'a mut Caller<'b, Host>;

/// What a number is held to.
enum Held {
    To(f32, f32),
    /// An angle: whole turns are left out of it.
    Turn,
}

/// A place on the screen or a height, in world pixels.
const FAR: Held = Held::To(-4096.0, 4096.0);
const PART: Held = Held::To(0.0, 1.0);
const FIELDS: [(&str, Held); 22] = [
    ("x", FAR),
    ("y", FAR),
    ("up", FAR),
    ("lean", Held::Turn),
    ("toward", Held::Turn),
    ("bendX", FAR),
    ("bendY", FAR),
    ("red", PART),
    ("green", PART),
    ("blue", PART),
    ("tint", PART),
    ("shade", PART),
    ("alpha", PART),
    ("shadow", PART),
    ("solid", PART),
    ("split", PART),
    // in the order from `red` to `alpha`
    ("aboveRed", PART),
    ("aboveGreen", PART),
    ("aboveBlue", PART),
    ("aboveTint", PART),
    ("aboveShade", PART),
    ("aboveAlpha", PART),
];
const SPLIT: usize = 15;

/// The fields that a script gave a thing, a bit for each.
#[derive(Clone, Copy, Default, PartialEq)]
struct Given {
    set: u32,
    v: [f32; FIELDS.len()],
}

impl Given {
    fn put(&mut self, field: usize, v: f32) {
        self.set |= 1 << field;
        self.v[field] = v;
    }

    fn get(&self, field: usize) -> Option<f32> {
        (self.set & 1 << field != 0).then(|| self.v[field])
    }

    /// `later`'s fields in place of these.
    fn over(&mut self, later: &Given) {
        (0..FIELDS.len()).for_each(|f| if let Some(v) = later.get(f) { self.put(f, v) });
    }

    fn look(&self) -> Look {
        let plain = Look::default();
        let or = |f: usize, own: f32| self.get(f).unwrap_or(own);
        let colour = [or(7, plain.colour[0]), or(8, plain.colour[1]), or(9, plain.colour[2])];
        let (tint, shade, alpha) = (or(10, plain.tint), or(11, plain.shade), or(12, plain.alpha));
        Look {
            shift: [or(0, 0.0), or(1, 0.0)],
            up: or(2, 0.0),
            lean: or(3, 0.0),
            toward: or(4, 0.0),
            bend: [or(5, 0.0), or(6, 0.0)],
            colour,
            tint,
            shade,
            alpha,
            shadow: or(13, plain.shadow),
            solid: or(14, 0.0) != 0.0,
            split: self.get(SPLIT).map(|at| Split {
                at,
                colour: std::array::from_fn(|k| or(SPLIT + 1 + k, colour[k])),
                tint: or(SPLIT + 4, tint),
                shade: or(SPLIT + 5, shade),
                alpha: or(SPLIT + 6, alpha),
            }),
        }
    }
}

/// A unit by its number, or a feature by its cell as its id in the scene has it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Unit(u16),
    Feature(u32),
}

/// What a mod's scripts gave for the next frame.
#[derive(Default, PartialEq)]
pub struct Looks {
    things: HashMap<Key, Given>,
    shadows: Option<bool>,
}

/// `Prelude.look(ids, zs, names, columns)`: units by their numbers with `zs` nil, else features by their cells; each named field's column
/// has a number for each of them, or one for all.
pub fn give(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let xs = ints(a, 0)?;
    let zs = if a.get(1) == Some(&Arg::Nil) { None } else { Some(ints(a, 1)?) };
    if zs.is_some_and(|zs| zs.len() != xs.len()) {
        return bad("the lists are not of one length");
    }
    let mut fields = Vec::new();
    let names: &[Vec<u8>] = if let Some(Arg::Strs(n)) = a.get(2) { n } else { &[] };
    for name in names {
        match FIELDS.iter().position(|(n, _)| n.as_bytes() == name) {
            Some(f) => fields.push(f),
            None => return bad(format!("a look has no field {}", String::from_utf8_lossy(name))),
        }
    }
    let columns = Columns::read(a, 3, xs.len())?;
    for (k, f) in fields.iter().enumerate() {
        if (0..columns.rows(k)).any(|row| !columns.at(k, row).is_finite()) {
            return bad(format!("the field {} has a number that is infinite, not a number or too large", FIELDS[*f].0));
        }
    }
    spend(c, Cost::Items, 1 + xs.len())?;
    let cl = running(host(c)).0;
    let things = &mut cl.mods[cl.cur].looks.things;
    for (row, x) in xs.iter().enumerate() {
        let key = match zs {
            None => u16::try_from(*x).ok().map(Key::Unit),
            Some(zs) => u16::try_from(*x).ok().zip(u16::try_from(zs[row]).ok()).map(|(x, z)| Key::Feature(x as u32 | (z as u32) << 16)),
        };
        // no thing has another number
        let Some(key) = key else { continue };
        let given = things.entry(key).or_default();
        for (k, f) in fields.iter().enumerate() {
            let v = columns.at(k, row);
            given.put(*f, match FIELDS[*f].1 {
                Held::To(from, to) => v.clamp(from, to),
                // from half a turn to the left to half a turn to the right
                Held::Turn => (v + PI).rem_euclid(TAU) - PI,
            });
        }
    }
    Ok(())
}

/// `Look.shadows(on)`
pub fn shadows(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let cl = running(host(c)).0;
    cl.mods[cl.cur].looks.shadows = Some(flag(a, 0));
    Ok(())
}

/// `Look.state()`
pub fn state(c: C, _: &[Arg], o: &mut Enc) -> Out {
    let state = match running(host(c)).0.looked.get() {
        ShaderState::Waiting => "waiting",
        ShaderState::On => "on",
        _ => "unavailable",
    };
    o.str(state.as_bytes());
    Ok(())
}

/// The looks of the things of the frame that is over, by their places in the list, and whether things have shadows. What the scripts gave
/// goes with it, the later mod's in the running order in place of an earlier one's, field by field. A thing that isn't among them is left
/// out, and so is a feature on a cell that the player hasn't explored, which the black covers: moved from under it, it would show.
pub fn of_frame(h: &mut Host, things: &[Thing]) -> (Vec<(usize, Look)>, bool) {
    let Some(cl) = h.client.as_deref_mut() else { return (Vec::new(), true) };
    let given: Vec<Looks> = cl.mods.iter_mut().map(|m| std::mem::take(&mut m.looks)).collect();
    let shadows = given.iter().rev().find_map(|l| l.shadows).unwrap_or(true);
    let mut looks = Vec::new();
    if given.iter().all(|l| l.things.is_empty()) {
        return (looks, shadows);
    }
    for (i, t) in things.iter().enumerate() {
        let key = match t.kind {
            Kind::Unit => t.unit.map(Key::Unit),
            Kind::Feature => Some(Key::Feature(t.id as u32)),
            _ => None,
        };
        let mut all = Given::default();
        given.iter().filter_map(|l| l.things.get(&key?)).for_each(|g| all.over(g));
        let look = all.look();
        if look != Look::default() && (t.kind == Kind::Unit || api::explored(h, t.id as u16, (t.id >> 16) as u16)) {
            looks.push((i, look));
        }
    }
    (looks, shadows)
}
