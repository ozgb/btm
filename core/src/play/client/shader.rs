//! What a client script has of its mod's shaders (`specs/client-lua.md`, section 4.16): `Shader.send`, `Shader.state` and `Shader.version`.
use super::api::{bad, text, Out};
use super::lua::{Arg, Enc};
use super::{running, spend, Client, Cost};
use crate::play::host::Host;
use crate::play::machine::host;
use crate::play::scene::{ModShaders, Shader, ShaderState};
use crate::wasm::Caller;

type C<'a, 'b> = &'a mut Caller<'b, Host>;

/// The most a script gives a shader for a frame: 256 `vec4<f32>`.
const MAX_SENT: usize = 256 * 16;

/// The minor version of what shaders and these functions have. The major one is `requires.shaders` of a mod's manifest.
const MINOR: i32 = 1;

/// The place of the shader that argument 1 names among the running mod's.
fn named(c: C, a: &[Arg]) -> Out<usize> {
    let name = text(a, 0)?;
    let cl = running(host(c)).0;
    match cl.mods[cl.cur].def.shaders.iter().position(|s| s.name.as_bytes() == name) {
        Some(i) => Ok(i),
        None => bad(format!("the mod has no shader {}", String::from_utf8_lossy(name))),
    }
}

/// The numbers that the shader has in the next frame.
pub fn send(c: C, a: &[Arg], _: &mut Enc) -> Out {
    let i = named(c, a)?;
    let data = text(a, 1)?;
    if data.len() > MAX_SENT || data.len() % 16 != 0 {
        return bad("a shader takes up to 256 times 16 bytes: four 32-bit floats each");
    }
    spend(c, Cost::Items, 1 + data.len() / 16)?;
    // a shader may count on numbers: what isn't one is 0, and the infinities are the largest there are
    let clean = |b: &[u8; 4]| match f32::from_le_bytes(*b) {
        v if v.is_nan() => 0.0,
        v => v.clamp(f32::MIN, f32::MAX),
    };
    let data = data.as_chunks::<4>().0.iter().flat_map(|b| clean(b).to_le_bytes()).collect();
    let cl = running(host(c)).0;
    let m = &mut cl.mods[cl.cur];
    m.sent.resize(m.def.shaders.len(), Vec::new());
    m.sent[i] = data;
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
        let shaders = d.shaders.iter().map(|s| Shader { name: s.name.clone(), text: s.text.clone(), on: d.uses(s), data: sent.next().unwrap_or_default(), shown: s.shown.clone() });
        out.push(ModShaders { name: d.name.clone(), shaders: shaders.collect(), settings: d.settings.iter().map(|s| s.word as i32).collect() });
    }
    out
}
