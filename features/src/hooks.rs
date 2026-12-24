//! The hook raise of `specs/features.md`, "The hook": with the feature `mods` a feature that is destroyed raises `FeatureDestroyed`, and
//! without it nothing here does anything.

/// What destroys a feature: the last three words of the raise.
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "mods"), allow(dead_code))]
pub enum By {
    /// A hit by the weapon of this ID.
    Hit(i32),
    /// A fire that has burnt out.
    Fire,
    /// A reclaim by the unit at this address.
    Reclaim(u32),
}

#[cfg(feature = "mods")]
mod raise {
    use super::By;
    use core::ptr::read_volatile;

    #[link(wasm_import_module = "hooks")]
    extern "C" {
        #[link_name = "Raise"]
        fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
    }

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static mut g_modRegion: u32 = 0;
    #[no_mangle]
    pub static mut g_hookWords: u32 = 0;

    const HOOK: u32 = 22;

    /// The test of specs/hooks.md, section 4.1. A feature type's number is always in the subject's range.
    fn wanted(ty: u32) -> bool {
        let word = |a: u32| crate::r32(a) as u32;
        let words = unsafe { read_volatile(&raw const g_hookWords) };
        if word(words + 4 * HOOK) == 0 {
            return false;
        }
        let bits = word(words + 4 * (word(words) + HOOK));
        crate::r8(bits + ty / 8) >> (ty % 8) & 1 != 0
    }

    pub fn destroyed(c: u32, x: i32, z: i32, by: By) {
        let ty = crate::c_feature(c);
        // a marker is no feature, and an indestructible feature stays whatever is done to it (bit 9 of its type's flags)
        if ty >= 0xfffb || !wanted(ty) || crate::t_flags(crate::ftype(ty)) & (1 << 9) != 0 {
            return;
        }
        // a sprite with a spot that doesn't burn is in its death animation, and was raised when that began
        if crate::t_sprite(crate::ftype(ty)) && crate::c_flag0(c) && crate::r8(crate::spot(crate::r16(c + 10) as i32) + 47) & 1 == 0 {
            return;
        }
        let (cause, weapon, unit) = match by {
            By::Hit(w) => (0, w, -1),
            By::Fire => (1, -1, -1),
            By::Reclaim(u) => (2, -1, (u.wrapping_sub(crate::base().wrapping_add(crate::gi(crate::G_UNITS) as u32)) / 280) as i32),
        };
        let args = [ty as i32, x, z, cause, weapon, unit];
        unsafe { hooks_raise(HOOK as i32, args.as_ptr() as u32, 1, 0) };
    }
}

/// The feature whose origin is the cell (x, z), at the address `c`, is about to be destroyed: called before anything of it is written.
#[inline(always)]
pub fn destroyed(_c: u32, _x: i32, _z: i32, _by: By) {
    #[cfg(feature = "mods")]
    raise::destroyed(_c, _x, _z, _by);
}
