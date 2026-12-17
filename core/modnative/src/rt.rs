//! The runtime of the translated modules.

/// The payload a trap unwinds with.
#[derive(Debug, Clone, Copy)]
pub struct Trap(pub &'static str);

/// What a translated module calls for an import: the host's function number `idx` (the order of the module's imports of functions), the
/// arguments and results as raw bits (an i32 as its u32, a float as its bits).
pub trait ImportHost {
    fn call(&mut self, idx: u32, args: &[u64], res: &mut [u64]);
}

/// The state a call runs on: the shared memory, the host, the module's table (function numbers, `u32::MAX` for none) and its mutable globals.
pub struct Cx<'a> {
    pub m: *mut u8,
    pub len: u64,
    pub h: &'a mut dyn ImportHost,
    pub t: &'a [u32],
    pub g: *mut i64,
}

/// A function import of a module: its group, name and the types of its parameters and results (0 i32, 1 i64, 2 f32, 3 f64).
pub struct ImportDesc {
    pub group: &'static str,
    pub name: &'static str,
    pub params: &'static [u8],
    pub results: &'static [u8],
}

/// A translated module.
pub struct Desc {
    pub name: &'static str,
    pub imports: &'static [ImportDesc],
    /// exported functions: name and function number
    pub exports: &'static [(&'static str, u32)],
    /// the types of the parameters and results of an exported function, by function number
    pub sig: fn(u32) -> (&'static [u8], &'static [u8]),
    /// the initial values of the globals (mutable ones are copied to `Cx::g` by the index the translation uses)
    pub globals: fn() -> [i64; 16],
    /// the active element segments: offset in the table and function numbers
    pub elems: &'static [(u32, &'static [u32])],
    pub call: for<'a> fn(&mut Cx<'a>, u32, &[u64], &mut [u64]),
}

#[cold]
#[inline(never)]
pub fn trap(msg: &'static str) -> ! {
    std::panic::resume_unwind(Box::new(Trap(msg)))
}

#[cold]
#[inline(never)]
pub fn oob() -> ! {
    trap("out of bounds memory access")
}

#[inline(always)]
pub fn ld<T: Copy>(m: *mut u8, len: u64, a: u32, off: u32) -> T {
    let ea = a as u64 + off as u64;
    if ea + std::mem::size_of::<T>() as u64 > len {
        oob()
    }
    unsafe { (m.add(ea as usize) as *const T).read_unaligned() }
}

#[inline(always)]
pub fn st<T: Copy>(m: *mut u8, len: u64, a: u32, off: u32, v: T) {
    let ea = a as u64 + off as u64;
    if ea + std::mem::size_of::<T>() as u64 > len {
        oob()
    }
    unsafe { (m.add(ea as usize) as *mut T).write_unaligned(v) }
}

#[inline(always)]
pub fn mem_fill(m: *mut u8, len: u64, d: u32, v: u32, n: u32) {
    if d as u64 + n as u64 > len {
        oob()
    }
    unsafe { std::ptr::write_bytes(m.add(d as usize), v as u8, n as usize) }
}

#[inline(always)]
pub fn mem_copy(m: *mut u8, len: u64, d: u32, s: u32, n: u32) {
    if d as u64 + n as u64 > len || s as u64 + n as u64 > len {
        oob()
    }
    unsafe { std::ptr::copy(m.add(s as usize), m.add(d as usize), n as usize) }
}

#[inline(always)]
pub fn div_s32(a: i32, b: i32) -> i32 {
    if b == 0 {
        trap("integer divide by zero")
    }
    if a == i32::MIN && b == -1 {
        trap("integer overflow")
    }
    a / b
}
#[inline(always)]
pub fn div_u32(a: i32, b: i32) -> i32 {
    if b == 0 {
        trap("integer divide by zero")
    }
    ((a as u32) / (b as u32)) as i32
}
#[inline(always)]
pub fn rem_s32(a: i32, b: i32) -> i32 {
    if b == 0 {
        trap("integer divide by zero")
    }
    a.wrapping_rem(b)
}
#[inline(always)]
pub fn rem_u32(a: i32, b: i32) -> i32 {
    if b == 0 {
        trap("integer divide by zero")
    }
    ((a as u32) % (b as u32)) as i32
}
#[inline(always)]
pub fn div_s64(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("integer divide by zero")
    }
    if a == i64::MIN && b == -1 {
        trap("integer overflow")
    }
    a / b
}
#[inline(always)]
pub fn div_u64(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("integer divide by zero")
    }
    ((a as u64) / (b as u64)) as i64
}
#[inline(always)]
pub fn rem_s64(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("integer divide by zero")
    }
    a.wrapping_rem(b)
}
#[inline(always)]
pub fn rem_u64(a: i64, b: i64) -> i64 {
    if b == 0 {
        trap("integer divide by zero")
    }
    ((a as u64) % (b as u64)) as i64
}

#[inline(always)]
pub fn fmin32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}
#[inline(always)]
pub fn fmax32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b { a } else { b }
}
#[inline(always)]
pub fn fmin64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
}
#[inline(always)]
pub fn fmax64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b { a } else { b }
}

#[cold]
#[inline(never)]
fn bad_conv(nan: bool) -> ! {
    if nan { trap("invalid conversion to integer") } else { trap("integer overflow") }
}

macro_rules! trunc_fn {
    ($name:ident, $f:ty, $i:ty, $lo:expr, $hi:expr) => {
        #[inline(always)]
        pub fn $name(x: $f) -> $i {
            if x.is_nan() {
                bad_conv(true)
            }
            if !(x > $lo && x < $hi) {
                bad_conv(false)
            }
            x as $i
        }
    };
}
trunc_fn!(trunc_f32_i32, f32, i32, -2147483904.0f32, 2147483648.0f32);
trunc_fn!(trunc_f32_u32, f32, u32, -1.0f32, 4294967296.0f32);
trunc_fn!(trunc_f64_i32, f64, i32, -2147483649.0f64, 2147483648.0f64);
trunc_fn!(trunc_f64_u32, f64, u32, -1.0f64, 4294967296.0f64);
trunc_fn!(trunc_f32_i64, f32, i64, -9223373136366403584.0f32, 9223372036854775808.0f32);
trunc_fn!(trunc_f32_u64, f32, u64, -1.0f32, 18446744073709551616.0f32);
trunc_fn!(trunc_f64_i64, f64, i64, -9223372036854777856.0f64, 9223372036854775808.0f64);
trunc_fn!(trunc_f64_u64, f64, u64, -1.0f64, 18446744073709551616.0f64);

#[cold]
#[inline(never)]
pub fn bad_indirect() -> ! {
    trap("indirect call to a null or missing table entry")
}
