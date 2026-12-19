//! Runs a Lua trial module under wasmi or wasmtime and times its exports. Usage: luaspike wasmi|wasmtime MODULE.wasm [errors]

use std::time::Instant;

trait Rt {
    fn call(&mut self, name: &str, args: &[i32]) -> i32;
    fn set_fuel(&mut self);
    fn read_cstr(&mut self, ptr: i32) -> String;
}

struct Wi {
    store: wasmi::Store<()>,
    inst: wasmi::Instance,
}
impl Rt for Wi {
    fn call(&mut self, name: &str, args: &[i32]) -> i32 {
        let f = self.inst.get_func(&self.store, name).unwrap();
        let a: Vec<wasmi::Val> = args.iter().map(|&x| wasmi::Val::I32(x)).collect();
        let mut r = [wasmi::Val::I32(0)];
        f.call(&mut self.store, &a, &mut r).unwrap();
        r[0].i32().unwrap()
    }
    fn set_fuel(&mut self) {
        if let Some(f) = self.inst.get_func(&self.store, "__fuel_set") {
            f.call(&mut self.store, &[wasmi::Val::I64(i64::MAX)], &mut [])
                .unwrap();
        }
    }
    fn read_cstr(&mut self, ptr: i32) -> String {
        let m = self.inst.get_memory(&self.store, "memory").unwrap();
        let d = m.data(&self.store);
        let s = &d[ptr as usize..];
        String::from_utf8_lossy(&s[..s.iter().position(|&b| b == 0).unwrap()]).into_owned()
    }
}

struct Wt {
    store: wasmtime::Store<()>,
    inst: wasmtime::Instance,
}
impl Rt for Wt {
    fn call(&mut self, name: &str, args: &[i32]) -> i32 {
        let f = self.inst.get_func(&mut self.store, name).unwrap();
        let a: Vec<wasmtime::Val> = args.iter().map(|&x| wasmtime::Val::I32(x)).collect();
        let mut r = [wasmtime::Val::I32(0)];
        f.call(&mut self.store, &a, &mut r).unwrap();
        r[0].unwrap_i32()
    }
    fn set_fuel(&mut self) {
        if let Some(f) = self.inst.get_func(&mut self.store, "__fuel_set") {
            f.call(&mut self.store, &[wasmtime::Val::I64(i64::MAX)], &mut [])
                .unwrap();
        }
    }
    fn read_cstr(&mut self, ptr: i32) -> String {
        let m = self.inst.get_memory(&mut self.store, "memory").unwrap();
        let d = m.data(&self.store);
        let s = &d[ptr as usize..];
        String::from_utf8_lossy(&s[..s.iter().position(|&b| b == 0).unwrap()]).into_owned()
    }
}

fn stub_result(name: &str) -> i32 {
    if name == "clock_time_get" {
        0
    } else {
        52
    }
}

fn wasmi_rt(bytes: &[u8]) -> Wi {
    let engine = wasmi::Engine::default();
    let module = wasmi::Module::new(&engine, bytes).unwrap();
    let mut store = wasmi::Store::new(&engine, ());
    let mut linker = wasmi::Linker::<()>::new(&engine);
    for imp in module.imports() {
        if let wasmi::ExternType::Func(ft) = imp.ty() {
            let name = imp.name().to_string();
            let has_result = !ft.results().is_empty();
            linker
                .func_new(
                    imp.module(),
                    imp.name(),
                    ft.clone(),
                    move |mut caller, args, res| {
                        if name == "proc_exit" {
                            return Err(wasmi::Error::new("proc_exit"));
                        }
                        if name == "clock_time_get" {
                            let ptr = args[2].i32().unwrap() as usize;
                            let m = caller.get_export("memory").unwrap().into_memory().unwrap();
                            m.data_mut(&mut caller)[ptr..ptr + 8].fill(0);
                        }
                        if has_result {
                            res[0] = wasmi::Val::I32(stub_result(&name));
                        }
                        Ok(())
                    },
                )
                .unwrap();
        }
    }
    let inst = linker.instantiate_and_start(&mut store, &module).unwrap();
    Wi { store, inst }
}

fn wasmtime_rt(bytes: &[u8]) -> Wt {
    let engine = wasmtime::Engine::default();
    let module = wasmtime::Module::new(&engine, bytes).unwrap();
    let mut store = wasmtime::Store::new(&engine, ());
    let mut linker = wasmtime::Linker::<()>::new(&engine);
    for imp in module.imports() {
        if let wasmtime::ExternType::Func(ft) = imp.ty() {
            let name = imp.name().to_string();
            let has_result = ft.results().len() > 0;
            linker
                .func_new(
                    imp.module(),
                    imp.name(),
                    ft.clone(),
                    move |mut caller, args, res| {
                        if name == "proc_exit" {
                            return Err(wasmtime::Error::msg("proc_exit"));
                        }
                        if name == "clock_time_get" {
                            let ptr = args[2].unwrap_i32() as usize;
                            let m = caller.get_export("memory").unwrap().into_memory().unwrap();
                            m.data_mut(&mut caller)[ptr..ptr + 8].fill(0);
                        }
                        if has_result {
                            res[0] = wasmtime::Val::I32(stub_result(&name));
                        }
                        Ok(())
                    },
                )
                .unwrap();
        }
    }
    let inst = linker.instantiate(&mut store, &module).unwrap();
    Wt { store, inst }
}

fn bench(rt: &mut dyn Rt, errors: bool, scale: u32) {
    rt.set_fuel();
    assert_eq!(rt.call("spike_init", &[]), 0, "init");
    let n = 200000 / scale as i32;
    let t = Instant::now();
    let mut c: i64 = 0;
    for _ in 0..n {
        c += rt.call("spike_raise", &[1, 64, 0]) as i64;
    }
    println!(
        "raise_early {:.3} us/raise sum {}",
        t.elapsed().as_secs_f64() / n as f64 * 1e6,
        c
    );
    let n = 2000 / scale as i32;
    let t = Instant::now();
    let mut c: i64 = 0;
    for _ in 0..n {
        c += rt.call("spike_raise", &[0, 1024, 0]) as i64;
    }
    println!(
        "loop_c {:.2} ns/cand sum {}",
        t.elapsed().as_secs_f64() / (n as f64 * 1024.0) * 1e9,
        c * scale as i64
    );
    let t = Instant::now();
    let mut c: i64 = 0;
    for _ in 0..n {
        c += rt.call("spike_raise", &[0, 1024, 1]) as i64;
    }
    println!(
        "loop_t {:.2} ns/cand sum {}",
        t.elapsed().as_secs_f64() / (n as f64 * 1024.0) * 1e9,
        c * scale as i64
    );
    let k = 200000 / scale as i32;
    let t = Instant::now();
    let c = rt.call("spike_pcall", &[k]);
    println!(
        "pcall_ok {:.3} us/call sum {}",
        t.elapsed().as_secs_f64() / k as f64 * 1e6,
        c
    );
    if errors {
        let k = 100000 / scale as i32;
        let t = Instant::now();
        let c = rt.call("spike_err", &[k]);
        println!(
            "pcall_err {:.3} us/call sum {}",
            t.elapsed().as_secs_f64() / k as f64 * 1e6,
            c
        );
    }
    let r = 20 / scale as i32;
    let t = Instant::now();
    let mut c: i64 = 0;
    for _ in 0..r.max(1) {
        c += rt.call("spike_cpu", &[1000000]) as i64;
    }
    println!(
        "cpu {:.2} ms/run sum {}",
        t.elapsed().as_secs_f64() / r.max(1) as f64 * 1e3,
        c
    );
    let p = rt.call("spike_det", &[]);
    println!("det {}", rt.read_cstr(p));
    // The tests raise errors, which trap in the build without asyncify.
    if errors {
        let p = rt.call("spike_test", &[]);
        println!("test {}", rt.read_cstr(p));
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[2]).unwrap();
    let errors = a.get(3).map(|s| s == "errors").unwrap_or(false);
    match a[1].as_str() {
        "wasmi" => {
            let mut r = wasmi_rt(&bytes);
            bench(&mut r, errors, 4)
        }
        _ => {
            let mut r = wasmtime_rt(&bytes);
            bench(&mut r, errors, 1)
        }
    }
}
