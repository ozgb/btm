//! The modules translated to Rust (`modnative`) run in place of the wasmi instances: a slot call runs the translated function on the shared
//! memory; an import of the module is answered by the same wasmi function the instance would have called.
use super::host::Host;
use super::machine::host;
use super::routes::Module;
use modnative::{Cx, Desc, ImportHost, Trap};
use std::collections::HashMap;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use wasmi::{AsContextMut, Func, Val, ValType};

pub struct ImportFn {
    pub fast: Option<super::worlds::FastFn>,
    pub func: Func,
    pub params: Vec<ValType>,
    pub results: Vec<ValType>,
}

pub struct NativeMod {
    pub desc: &'static Desc,
    pub g: Box<[i64; 16]>,
    pub table: Vec<u32>,
    pub imports: Vec<ImportFn>,
    pub exports: HashMap<String, u32>,
}

impl NativeMod {
    pub fn new(desc: &'static Desc, table_size: usize, imports: Vec<ImportFn>) -> NativeMod {
        let mut table = vec![u32::MAX; table_size];
        for (off, fs) in desc.elems {
            for (i, f) in fs.iter().enumerate() {
                if let Some(e) = table.get_mut(*off as usize + i) {
                    *e = *f;
                }
            }
        }
        NativeMod { desc, g: Box::new((desc.globals)()), table, imports, exports: desc.exports.iter().map(|(n, f)| (n.to_string(), *f)).collect() }
    }
}

fn to_bits(v: &Val) -> u64 {
    match v {
        Val::I32(x) => *x as u32 as u64,
        Val::I64(x) => *x as u64,
        Val::F32(x) => x.to_bits() as u64,
        Val::F64(x) => x.to_bits(),
        _ => 0,
    }
}

fn from_bits(t: &ValType, b: u64) -> Val {
    match t {
        ValType::I32 => Val::I32(b as u32 as i32),
        ValType::I64 => Val::I64(b as i64),
        ValType::F32 => Val::F32(f32::from_bits(b as u32).into()),
        ValType::F64 => Val::F64(f64::from_bits(b).into()),
        _ => Val::I32(0),
    }
}

struct Imp<'a, C: AsContextMut<Data = Host>> {
    c: &'a mut C,
    imports: *const [ImportFn],
}

impl<C: AsContextMut<Data = Host>> ImportHost for Imp<'_, C> {
    fn call(&mut self, idx: u32, args: &[u64], res: &mut [u64]) {
        let f = unsafe { &(&*self.imports)[idx as usize] };
        if let Some(fast) = f.fast {
            if fast(host(self.c), args, res) {
                return;
            }
        }
        let mut a: [Val; 12] = std::array::from_fn(|_| Val::I32(0));
        for (i, t) in f.params.iter().enumerate() {
            a[i] = from_bits(t, args[i]);
        }
        let mut r: [Val; 2] = [Val::I32(0), Val::I32(0)];
        match f.func.call(&mut *self.c, &a[..f.params.len()], &mut r[..f.results.len()]) {
            Ok(()) => {
                for (i, v) in r[..f.results.len()].iter().enumerate() {
                    res[i] = to_bits(v);
                }
            }
            Err(e) => {
                // the error stays with the host (its `fatal` message); the translated frames unwind to the slot call
                let msg: &'static str = Box::leak(e.to_string().into_boxed_str());
                resume_unwind(Box::new(Trap(msg)))
            }
        }
    }
}

/// Calls the exported function `slot` of a translated module.
pub fn call<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, slot: &str, args: &[Val], results: &mut [Val]) -> Result<(), wasmi::Error> {
    let h = host(c);
    let (mp, len) = h.mem.raw();
    let nm = h.mods[m as usize].native.as_mut().expect("a translated module");
    let Some(&fidx) = nm.exports.get(slot) else {
        return Err(super::machine::err(format!("{}: no slot {}", m.name(), slot)));
    };
    let (ps, rs) = (nm.desc.sig)(fidx);
    let mut raw = [0u64; 12];
    for (i, v) in args.iter().enumerate().take(ps.len()) {
        raw[i] = to_bits(v);
    }
    let mut res = [0u64; 2];
    let imports: *const [ImportFn] = &nm.imports[..];
    let table: *const [u32] = &nm.table[..];
    let g: *mut i64 = nm.g.as_mut_ptr();
    let call_fn = nm.desc.call;
    let mut imp = Imp { c: &mut *c, imports };
    let mut cx = Cx { m: mp, len, h: &mut imp, t: unsafe { &*table }, g };
    let out = catch_unwind(AssertUnwindSafe(|| call_fn(&mut cx, fidx, &raw[..ps.len()], &mut res)));
    match out {
        Ok(()) => {
            for (i, r) in rs.iter().enumerate() {
                if i < results.len() {
                    let t = match r {
                        0 => ValType::I32,
                        1 => ValType::I64,
                        2 => ValType::F32,
                        _ => ValType::F64,
                    };
                    results[i] = from_bits(&t, res[i]);
                }
            }
            Ok(())
        }
        Err(p) => match p.downcast::<Trap>() {
            Ok(t) => Err(super::machine::err(format!("wasm trap: {}", t.0))),
            Err(p) => resume_unwind(p),
        },
    }
}
