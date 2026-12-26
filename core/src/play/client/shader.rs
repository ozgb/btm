//! What a client script has of its mod's shaders (`specs/client-lua.md`, section 4.16): `Shader.send`, `Shader.state`,
//! `Shader.time`, `Shader.limit`, `Shader.made`, `Shader.version`, and what the prelude's `Shader.rows` calls.
use super::api::{bad, int, opt_int, text, Columns, Out};
use super::lua::{Arg, Enc};
use super::{running, spend, Client, Cost};
use crate::play::host::Host;
use crate::play::machine::host;
use crate::play::scene::{ModShaders, Sent, Shader, ShaderState, Took};
use crate::wasm::Caller;

type C<'a, 'b> = &'a mut Caller<'b, Host>;

/// The most `vec4<f32>` that a script gives an effect for a frame, and a shader that draws shapes.
const MAX_SENT: usize = 256;
const MAX_SENT_SHAPES: usize = 65536;
/// The most shapes that a shader draws in a frame.
const MAX_SHAPES: i32 = 65536;

/// The minor version of what shaders and these functions have. The major one is `requires.shaders` of a mod's manifest.
const MINOR: i32 = 3;

/// The place of the shader that argument 1 names among the running mod's.
fn named(c: C, a: &[Arg]) -> Out<usize> {
    let name = text(a, 0)?;
    let cl = running(host(c)).0;
    match cl.mods[cl.cur].def.shaders.iter().position(|s| s.name.as_bytes() == name) {
        Some(i) => Ok(i),
        None => bad(format!("the mod has no shader {}", String::from_utf8_lossy(name))),
    }
}

/// Takes `values` numbers of four floats each for the running mod's shader `i`, which has them in the next frame and draws this many
/// shapes. `None` of these is one for each value. An effect draws none, whatever is asked for.
fn give(c: C, i: usize, values: usize, shapes: Out<Option<i32>>, data: impl Iterator<Item = f32>) -> Out {
    let cl = running(host(c)).0;
    let of_shapes = cl.mods[cl.cur].def.shaders[i].part.shapes.is_some();
    let (what, most) = if of_shapes { ("a shader of shapes", MAX_SENT_SHAPES) } else { ("an effect", MAX_SENT) };
    if values > most {
        return bad(format!("{what} takes up to {most} values of 16 bytes, four 32-bit floats each"));
    }
    let shapes = match shapes {
        _ if !of_shapes => 0,
        Ok(None) => values as u32,
        Ok(Some(n @ 0..=MAX_SHAPES)) => n as u32,
        _ => return bad(format!("a shader draws from 0 to {MAX_SHAPES} shapes")),
    };
    spend(c, Cost::Items, 1 + values.max(shapes as usize))?;
    // a shader may count on numbers: what isn't one is 0, and the infinities are the largest there are
    let clean = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(f32::MIN, f32::MAX) };
    let mut all = Vec::with_capacity(16 * values);
    data.for_each(|v| all.extend(clean(v).to_le_bytes()));
    let cl = running(host(c)).0;
    let m = &mut cl.mods[cl.cur];
    m.sent.resize(m.def.shaders.len(), Sent::default());
    m.sent[i] = Sent { data: all, shapes };
    Ok(())
}

/// The numbers that the shader has in the next frame, and how many shapes it draws.
pub fn send(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let i = named(c, a)?;
    let data = text(a, 1)?;
    if data.len() % 16 != 0 {
        return bad("argument 2 is not a multiple of 16 bytes: four 32-bit floats for each value");
    }
    give(c, i, data.len() / 16, opt_int(a, 2), data.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)))
}

/// The same from columns with a number for each row, or one for all of them. A row has a value for every 4 columns, and is a shape.
pub fn rows(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let i = named(c, a)?;
    let n = int(a, 1)?;
    let rows = n.max(0) as usize;
    let columns = Columns::read(a, 2, rows)?;
    let (given, wide) = (columns.len(), columns.len().next_multiple_of(4));
    let one = |row, k| if k < given { columns.at(k, row) } else { 0.0 };
    give(c, i, rows * wide / 4, Ok(Some(n)), (0..rows).flat_map(|row| (0..wide).map(move |k| one(row, k))))
}

pub fn state(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let i = named(c, a)?;
    let cl = running(host(c)).0;
    let def = &cl.defs[cl.cur];
    let s = &def.shaders[i];
    let state = match s.shown.get() {
        _ if !def.uses(s) => "off",
        ShaderState::Waiting => "waiting",
        ShaderState::On => "on",
        ShaderState::Unavailable => "unavailable",
        ShaderState::Failed => "failed",
        ShaderState::Slow => "slow",
    };
    o.str(state.as_bytes());
    Ok(())
}

fn milliseconds(t: &Took, o: &mut Enc) -> Out {
    match t.get() {
        Some(ms) => o.float(ms as f64),
        None => o.nil(),
    };
    Ok(())
}

pub fn time(c: C, _: &[Arg], o: &mut Enc) -> Out {
    let cl = running(host(c)).0;
    milliseconds(&cl.defs[cl.cur].took, o)
}

/// How long they may take before the mod counts as slow.
pub fn limit(c: C, _: &[Arg], o: &mut Enc) -> Out {
    let cl = running(host(c)).0;
    milliseconds(&cl.defs[cl.cur].may_take, o)
}

/// How often the picture of that name was made, all 0.
pub fn made(c: C, a: &[Arg], o: &mut Enc) -> Out {
    let name = text(a, 0)?;
    let cl = running(host(c)).0;
    match cl.mods[cl.cur].def.pictures.iter().find(|p| p.name.as_bytes() == name) {
        Some(p) => {
            o.int(p.made.get() as i32);
            Ok(())
        }
        None => bad(format!("the mod has no picture {}", String::from_utf8_lossy(name))),
    }
}

pub fn version(_: C, _: &[Arg], o: &mut Enc) -> Out {
    o.int(MINOR);
    Ok(())
}

/// The mods' shaders for the frame that is over, as the player has them set now. What the scripts sent goes with them.
pub fn of_frame(cl: &mut Client) -> Vec<ModShaders> {
    let mut out = Vec::new();
    for (k, d) in cl.defs.iter().enumerate().filter(|(_, d)| !d.shaders.is_empty()) {
        let mut sent = cl.mods.get_mut(k).map_or(Vec::new(), |m| std::mem::take(&mut m.sent)).into_iter();
        let shaders = d.shaders.iter().map(|s| Shader { name: s.name.clone(), text: s.text.clone(), part: s.part, on: d.uses(s), sent: sent.next().unwrap_or_default(), shown: s.shown.clone() });
        out.push(ModShaders { name: d.name.clone(), shaders: shaders.collect(), pictures: d.pictures.clone(), settings: d.settings.iter().map(|s| s.word as i32).collect(), took: d.took.clone(), may_take: d.may_take.clone() });
    }
    out
}
