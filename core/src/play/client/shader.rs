//! What a client script has of its mod's shaders (`specs/client-lua.md`, section 4.16): `Shader.send`, `Shader.state` and `Shader.version`.
use super::api::{bad, opt_int, text, Out};
use super::lua::{Arg, Enc};
use super::{running, spend, Client, Cost};
use crate::play::host::Host;
use crate::play::machine::host;
use crate::play::scene::{ModShaders, Sent, Shader, ShaderState};
use crate::wasm::Caller;

type C<'a, 'b> = &'a mut Caller<'b, Host>;

/// The most `vec4<f32>` that a script gives an effect for a frame, and a shader that draws shapes.
const MAX_SENT: usize = 256;
const MAX_SENT_SHAPES: usize = 65536;
/// The most shapes that a shader draws in a frame.
const MAX_SHAPES: i32 = 65536;

/// The minor version of what shaders and these functions have. The major one is `requires.shaders` of a mod's manifest.
const MINOR: i32 = 2;

/// The place of the shader that argument 1 names among the running mod's.
fn named(c: C, a: &[Arg]) -> Out<usize> {
    let name = text(a, 0)?;
    let cl = running(host(c)).0;
    match cl.mods[cl.cur].def.shaders.iter().position(|s| s.name.as_bytes() == name) {
        Some(i) => Ok(i),
        None => bad(format!("the mod has no shader {}", String::from_utf8_lossy(name))),
    }
}

/// Whether the running mod's shader `i` draws shapes.
fn draws_shapes(c: C, i: usize) -> bool {
    let cl = running(host(c)).0;
    cl.mods[cl.cur].def.shaders[i].part.shapes.is_some()
}

/// The numbers that the shader has in the next frame, and how many shapes it draws.
pub fn send(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let i = named(c, a)?;
    let data = text(a, 1)?;
    let of_shapes = draws_shapes(c, i);
    let most = if of_shapes { MAX_SENT_SHAPES } else { MAX_SENT };
    if data.len() > 16 * most || data.len() % 16 != 0 {
        return bad(format!("{} up to {most} times 16 bytes: four 32-bit floats each", if of_shapes { "a shader of shapes takes" } else { "a shader takes" }));
    }
    let values = data.len() / 16;
    let shapes = match opt_int(a, 2) {
        _ if !of_shapes => 0,
        Ok(None) => values as u32,
        Ok(Some(n @ 0..=MAX_SHAPES)) => n as u32,
        _ => return bad(format!("argument 3 is not a number of shapes from 0 to {MAX_SHAPES}")),
    };
    spend(c, Cost::Items, 1 + values.max(shapes as usize))?;
    // a shader may count on numbers: what isn't one is 0, and the infinities are the largest there are
    let clean = |b: &[u8; 4]| match f32::from_le_bytes(*b) {
        v if v.is_nan() => 0.0,
        v => v.clamp(f32::MIN, f32::MAX),
    };
    let data = data.as_chunks::<4>().0.iter().flat_map(|b| clean(b).to_le_bytes()).collect();
    let cl = running(host(c)).0;
    let m = &mut cl.mods[cl.cur];
    m.sent.resize(m.def.shaders.len(), Sent::default());
    m.sent[i] = Sent { data, shapes };
    Ok(())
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
        out.push(ModShaders { name: d.name.clone(), shaders: shaders.collect(), settings: d.settings.iter().map(|s| s.word as i32).collect() });
    }
    out
}
