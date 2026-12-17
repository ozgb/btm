//! Translates every `../modules/*.wasm` to Rust (`$OUT_DIR/gen.rs`): one `mod` per module, each function a Rust function over the shared
//! memory, with the module's float results made canonical (`../src/nan.rs`) and its fuel meter left out.
#[path = "../src/nan.rs"]
#[allow(dead_code)]
mod nan;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use wasmparser::{BlockType, FuncType, Operator as Op, Parser, Payload, ValType};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Ty {
    I,
    L,
    F,
    D,
}

impl Ty {
    fn of(v: ValType) -> Result<Ty, String> {
        Ok(match v {
            ValType::I32 => Ty::I,
            ValType::I64 => Ty::L,
            ValType::F32 => Ty::F,
            ValType::F64 => Ty::D,
            o => return Err(format!("value type {o:?}")),
        })
    }
    fn c(self) -> char {
        match self {
            Ty::I => 'i',
            Ty::L => 'l',
            Ty::F => 'f',
            Ty::D => 'd',
        }
    }
    fn rust(self) -> &'static str {
        match self {
            Ty::I => "i32",
            Ty::L => "i64",
            Ty::F => "f32",
            Ty::D => "f64",
        }
    }
    fn code(self) -> u8 {
        match self {
            Ty::I => 0,
            Ty::L => 1,
            Ty::F => 2,
            Ty::D => 3,
        }
    }
    fn zero(self) -> &'static str {
        match self {
            Ty::I => "0",
            Ty::L => "0",
            Ty::F => "0.0",
            Ty::D => "0.0",
        }
    }
    /// The expression of a value of this type as raw bits (u64).
    fn to_bits(self, e: &str) -> String {
        match self {
            Ty::I => format!("({e} as u32 as u64)"),
            Ty::L => format!("({e} as u64)"),
            Ty::F => format!("({e}.to_bits() as u64)"),
            Ty::D => format!("({e}.to_bits())"),
        }
    }
    fn from_bits(self, e: &str) -> String {
        match self {
            Ty::I => format!("({e} as u32 as i32)"),
            Ty::L => format!("({e} as i64)"),
            Ty::F => format!("f32::from_bits({e} as u32)"),
            Ty::D => format!("f64::from_bits({e})"),
        }
    }
}

struct Sig {
    params: Vec<Ty>,
    results: Vec<Ty>,
}

fn sig_of(f: &FuncType) -> Result<Sig, String> {
    Ok(Sig { params: f.params().iter().map(|v| Ty::of(*v)).collect::<Result<_, _>>()?, results: f.results().iter().map(|v| Ty::of(*v)).collect::<Result<_, _>>()? })
}

struct Module {
    types: Vec<Sig>,
    imports: Vec<(String, String, u32)>,
    funcs: Vec<u32>, // type index of each defined function
    globals: Vec<(Ty, bool, i64)>,
    exports: Vec<(String, u32)>,
    elems: Vec<(u32, Vec<u32>)>,
    bodies: Vec<Vec<u8>>, // placeholder: the function bodies are read again from the bytes
}

fn const_i64(e: &wasmparser::ConstExpr) -> Result<i64, String> {
    let mut r = e.get_operators_reader();
    let mut v = None;
    while !r.eof() {
        match r.read().map_err(|e| e.to_string())? {
            Op::I32Const { value } => v = Some(value as i64),
            Op::I64Const { value } => v = Some(value),
            Op::F32Const { value } => v = Some(value.bits() as i64),
            Op::F64Const { value } => v = Some(value.bits() as i64),
            Op::End => {}
            o => return Err(format!("const expr {o:?}")),
        }
    }
    v.ok_or_else(|| "empty const expr".to_string())
}

fn parse(wasm: &[u8]) -> Result<(Module, Vec<(usize, usize)>), String> {
    let mut m = Module { types: vec![], imports: vec![], funcs: vec![], globals: vec![], exports: vec![], elems: vec![], bodies: vec![] };
    let mut ranges = Vec::new();
    for p in Parser::new(0).parse_all(wasm) {
        match p.map_err(|e| e.to_string())? {
            Payload::TypeSection(r) => {
                for g in r {
                    for st in g.map_err(|e| e.to_string())?.types() {
                        match &st.composite_type.inner {
                            wasmparser::CompositeInnerType::Func(f) => m.types.push(sig_of(f)?),
                            _ => return Err("non-function type".into()),
                        }
                    }
                }
            }
            Payload::ImportSection(r) => {
                for i in r {
                    let i = i.map_err(|e| e.to_string())?;
                    if let wasmparser::TypeRef::Func(t) = i.ty {
                        m.imports.push((i.module.to_string(), i.name.to_string(), t));
                    }
                }
            }
            Payload::FunctionSection(r) => {
                for t in r {
                    m.funcs.push(t.map_err(|e| e.to_string())?);
                }
            }
            Payload::GlobalSection(r) => {
                for g in r {
                    let g = g.map_err(|e| e.to_string())?;
                    m.globals.push((Ty::of(g.ty.content_type)?, g.ty.mutable, const_i64(&g.init_expr)?));
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    if let wasmparser::ExternalKind::Func = e.kind {
                        m.exports.push((e.name.to_string(), e.index));
                    }
                }
            }
            Payload::ElementSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    if let wasmparser::ElementKind::Active { offset_expr, .. } = e.kind {
                        let off = const_i64(&offset_expr)? as u32;
                        let mut v = Vec::new();
                        match e.items {
                            wasmparser::ElementItems::Functions(f) => {
                                for x in f {
                                    v.push(x.map_err(|e| e.to_string())?);
                                }
                            }
                            _ => return Err("element expressions".into()),
                        }
                        m.elems.push((off, v));
                    }
                }
            }
            Payload::CodeSectionEntry(b) => {
                ranges.push((b.range().start, b.range().end));
            }
            _ => {}
        }
    }
    Ok((m, ranges))
}

#[derive(PartialEq)]
enum Kind {
    Func,
    Block,
    Loop,
    If,
}

struct Ctrl {
    kind: Kind,
    label: usize,
    base: usize,
    results: Vec<Ty>,
    /// the code after the frame's end is reachable by a branch to it or by falling out
    has_else: bool,
}

struct Fn<'a> {
    m: &'a Module,
    out: String,
    stack: Vec<Ty>,
    ctrl: Vec<Ctrl>,
    locals: Vec<Ty>,
    used: BTreeSet<(usize, Ty)>,
    dead: bool,
    skip: usize,
    next_label: usize,
    ret: Vec<Ty>,
    n_imports: usize,
    mutable_global: Vec<Option<usize>>,
}

fn var(d: usize, t: Ty) -> String {
    format!("s{}{}", d, t.c())
}

impl<'a> Fn<'a> {
    fn push(&mut self, t: Ty) -> String {
        let d = self.stack.len();
        self.stack.push(t);
        self.used.insert((d, t));
        var(d, t)
    }
    fn pop(&mut self) -> Result<(String, Ty), String> {
        let t = self.stack.pop().ok_or("stack underflow")?;
        Ok((var(self.stack.len(), t), t))
    }
    fn top(&self, k: usize) -> (String, Ty) {
        let d = self.stack.len() - 1 - k;
        (var(d, self.stack[d]), self.stack[d])
    }
    fn emit(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }
    fn blocktype(&self, bt: BlockType) -> Result<Vec<Ty>, String> {
        Ok(match bt {
            BlockType::Empty => vec![],
            BlockType::Type(t) => vec![Ty::of(t)?],
            BlockType::FuncType(i) => {
                let s = &self.m.types[i as usize];
                if !s.params.is_empty() || s.results.len() > 1 {
                    return Err("multi-value block".into());
                }
                s.results.clone()
            }
        })
    }

    /// The statement that makes branch `depth` (0 the innermost frame): copies the results to the frame's slots, then jumps.
    fn branch(&mut self, depth: u32) -> Result<String, String> {
        let idx = self.ctrl.len() - 1 - depth as usize;
        let (kind_loop, label, base, results) = {
            let c = &self.ctrl[idx];
            (c.kind == Kind::Loop, c.label, c.base, c.results.clone())
        };
        let mut s = String::new();
        if self.ctrl[idx].kind == Kind::Func {
            if let Some(&t) = results.first() {
                let (v, _) = self.top(0);
                let _ = t;
                write!(s, "return {v};").unwrap();
            } else {
                s.push_str("return;");
            }
            return Ok(s);
        }
        if !kind_loop {
            // the results: the top values to the frame's base slots
            let n = results.len();
            let sp = self.stack.len();
            for (k, t) in results.iter().enumerate() {
                let from = sp - n + k;
                let to = base + k;
                if from != to {
                    self.used.insert((to, *t));
                    write!(s, "{} = {}; ", var(to, *t), var(from, *t)).unwrap();
                }
            }
            write!(s, "break 'L{label};").unwrap();
        } else {
            write!(s, "continue 'L{label};").unwrap();
        }
        Ok(s)
    }

    fn bin(&mut self, t: Ty, rt: Ty, f: &str) -> Result<(), String> {
        let (b, _) = self.pop()?;
        let (a, _) = self.pop()?;
        let r = self.push(rt);
        let e = f.replace("{a}", &a).replace("{b}", &b);
        self.emit(&format!("{r} = {e};"));
        let _ = t;
        Ok(())
    }
    fn un(&mut self, rt: Ty, f: &str) -> Result<(), String> {
        let (a, _) = self.pop()?;
        let r = self.push(rt);
        let e = f.replace("{a}", &a);
        self.emit(&format!("{r} = {e};"));
        Ok(())
    }
    fn load(&mut self, rt: Ty, ty: &str, cast: &str, off: u64) -> Result<(), String> {
        let (a, _) = self.pop()?;
        let r = self.push(rt);
        self.emit(&format!("{r} = ld::<{ty}>(m, len, {a} as u32, {off}u32) {cast};"));
        Ok(())
    }
    fn store(&mut self, ty: &str, conv: &str, off: u64) -> Result<(), String> {
        let (v, _) = self.pop()?;
        let (a, _) = self.pop()?;
        self.emit(&format!("st::<{ty}>(m, len, {a} as u32, {off}u32, {v}{conv});"));
        Ok(())
    }

    fn call_expr(&mut self, f: u32) -> Result<(), String> {
        let (params, results) = if (f as usize) < self.n_imports {
            let t = self.m.imports[f as usize].2;
            let s = &self.m.types[t as usize];
            (s.params.clone(), s.results.clone())
        } else {
            let t = self.m.funcs[f as usize - self.n_imports];
            let s = &self.m.types[t as usize];
            (s.params.clone(), s.results.clone())
        };
        let mut args = Vec::new();
        for _ in 0..params.len() {
            args.push(self.pop()?.0);
        }
        args.reverse();
        if results.len() > 1 {
            return Err("multi-value call".into());
        }
        let call = if (f as usize) < self.n_imports {
            let bits: Vec<String> = args.iter().zip(params.iter()).map(|(a, t)| t.to_bits(a)).collect();
            let n = results.len();
            let mut s = format!("{{ let a = [{}]; let mut r = [0u64; {}]; cx.h.call({f}, &a, &mut r);", bits.join(", "), n.max(1));
            if let Some(&t) = results.first() {
                let r = self.push(t);
                write!(s, " {r} = {}; }}", t.from_bits("r[0]")).unwrap();
            } else {
                s.push_str(" }");
            }
            s
        } else {
            let mut a = vec!["cx".to_string()];
            a.extend(args);
            if let Some(&t) = results.first() {
                let r = self.push(t);
                format!("{r} = f{f}({});", a.join(", "))
            } else {
                format!("f{f}({});", a.join(", "))
            }
        };
        self.emit(&call);
        Ok(())
    }

    fn op(&mut self, op: Op) -> Result<(), String> {
        if self.dead {
            match op {
                Op::Block { .. } | Op::Loop { .. } | Op::If { .. } => {
                    self.skip += 1;
                    return Ok(());
                }
                Op::End if self.skip > 0 => {
                    self.skip -= 1;
                    return Ok(());
                }
                Op::Else if self.skip > 0 => return Ok(()),
                Op::End | Op::Else => {}
                _ => return Ok(()),
            }
        }
        match op {
            Op::Nop => {}
            Op::Unreachable => {
                self.emit("trap(\"unreachable\");");
                self.dead = true;
            }
            Op::Block { blockty } => {
                let results = self.blocktype(blockty)?;
                let label = self.next_label;
                self.next_label += 1;
                self.emit(&format!("'L{label}: {{"));
                self.ctrl.push(Ctrl { kind: Kind::Block, label, base: self.stack.len(), results, has_else: false });
            }
            Op::Loop { blockty } => {
                let results = self.blocktype(blockty)?;
                let label = self.next_label;
                self.next_label += 1;
                self.emit(&format!("'L{label}: loop {{"));
                self.ctrl.push(Ctrl { kind: Kind::Loop, label, base: self.stack.len(), results, has_else: false });
            }
            Op::If { blockty } => {
                let results = self.blocktype(blockty)?;
                let (c, _) = self.pop()?;
                let label = self.next_label;
                self.next_label += 1;
                self.emit(&format!("'L{label}: {{ if {c} != 0 {{"));
                self.ctrl.push(Ctrl { kind: Kind::If, label, base: self.stack.len(), results, has_else: false });
            }
            Op::Else => {
                let c = self.ctrl.last_mut().ok_or("else")?;
                c.has_else = true;
                let base = c.base;
                self.stack.truncate(base);
                self.dead = false;
                self.skip = 0;
                self.emit("} else {");
            }
            Op::End => {
                let c = self.ctrl.pop().ok_or("end")?;
                match c.kind {
                    Kind::Func => {
                        if !self.dead {
                            if let Some(&t) = self.ret.first() {
                                let (v, _) = self.top(0);
                                let _ = t;
                                self.emit(&v);
                            }
                        }
                        return Ok(());
                    }
                    Kind::Block => self.emit("}"),
                    Kind::Loop => {
                        if !self.dead {
                            self.emit(&format!("break 'L{};", c.label));
                        }
                        self.emit("}");
                    }
                    Kind::If => {
                        self.emit("} }");
                    }
                }
                self.stack.truncate(c.base);
                for t in &c.results {
                    self.push(*t);
                }
                self.dead = false;
            }
            Op::Br { relative_depth } => {
                let s = self.branch(relative_depth)?;
                self.emit(&s);
                self.dead = true;
            }
            Op::BrIf { relative_depth } => {
                let (c, _) = self.pop()?;
                let s = self.branch(relative_depth)?;
                self.emit(&format!("if {c} != 0 {{ {s} }}"));
            }
            Op::BrTable { targets } => {
                let (c, _) = self.pop()?;
                let mut arms = String::new();
                let ts: Vec<u32> = targets.targets().collect::<Result<_, _>>().map_err(|e| e.to_string())?;
                for (i, t) in ts.iter().enumerate() {
                    let s = self.branch(*t)?;
                    write!(arms, "{i} => {{ {s} }} ").unwrap();
                }
                let s = self.branch(targets.default())?;
                write!(arms, "_ => {{ {s} }}").unwrap();
                self.emit(&format!("match {c} as u32 {{ {arms} }}"));
                self.dead = true;
            }
            Op::Return => {
                let s = self.branch(self.ctrl.len() as u32 - 1)?;
                self.emit(&s);
                self.dead = true;
            }
            Op::Call { function_index } => self.call_expr(function_index)?,
            Op::CallIndirect { type_index, .. } => {
                let (idx, _) = self.pop()?;
                let sig = &self.m.types[type_index as usize];
                let (params, results) = (sig.params.clone(), sig.results.clone());
                let mut args = Vec::new();
                for _ in 0..params.len() {
                    args.push(self.pop()?.0);
                }
                args.reverse();
                let mut a = vec!["cx".to_string(), format!("*cx.t.get({idx} as u32 as usize).unwrap_or(&u32::MAX)")];
                a.extend(args);
                if let Some(&t) = results.first() {
                    let r = self.push(t);
                    self.emit(&format!("{r} = ci{type_index}({});", a.join(", ")));
                } else {
                    self.emit(&format!("ci{type_index}({});", a.join(", ")));
                }
            }
            Op::Drop => {
                self.pop()?;
            }
            Op::Select | Op::TypedSelect { .. } => {
                let (c, _) = self.pop()?;
                let (b, _) = self.pop()?;
                let (a, t) = self.pop()?;
                let r = self.push(t);
                self.emit(&format!("{r} = if {c} != 0 {{ {a} }} else {{ {b} }};"));
            }
            Op::LocalGet { local_index } => {
                let t = self.locals[local_index as usize];
                let r = self.push(t);
                self.emit(&format!("{r} = l{local_index};"));
            }
            Op::LocalSet { local_index } => {
                let (v, _) = self.pop()?;
                self.emit(&format!("l{local_index} = {v};"));
            }
            Op::LocalTee { local_index } => {
                let (v, _) = self.top(0);
                self.emit(&format!("l{local_index} = {v};"));
            }
            Op::GlobalGet { global_index } => {
                let (t, mutable, init) = self.m.globals[global_index as usize];
                let r = self.push(t);
                if mutable {
                    let slot = self.mutable_global[global_index as usize].ok_or("mutable global slot")?;
                    let gv = format!("unsafe {{ *cx.g.add({slot}) }}");
                    let e = match t {
                        Ty::I => format!("{gv} as i32"),
                        Ty::L => gv,
                        Ty::F => format!("f32::from_bits({gv} as u32)"),
                        Ty::D => format!("f64::from_bits({gv} as u64)"),
                    };
                    self.emit(&format!("{r} = {e};"));
                } else {
                    let e = match t {
                        Ty::I => format!("{}i32", init as i32),
                        Ty::L => format!("{}i64", init),
                        Ty::F => format!("f32::from_bits({}u32)", init as u32),
                        Ty::D => format!("f64::from_bits({}u64)", init as u64),
                    };
                    self.emit(&format!("{r} = {e};"));
                }
            }
            Op::GlobalSet { global_index } => {
                let (v, t) = self.pop()?;
                let slot = self.mutable_global[global_index as usize].ok_or("global.set of an immutable global")?;
                let e = match t {
                    Ty::I => format!("{v} as i64"),
                    Ty::L => v.clone(),
                    Ty::F => format!("{v}.to_bits() as i64"),
                    Ty::D => format!("{v}.to_bits() as i64"),
                };
                self.emit(&format!("unsafe {{ *cx.g.add({slot}) = {e}; }}"));
            }
            Op::I32Load { memarg } => self.load(Ty::I, "i32", "", memarg.offset)?,
            Op::I64Load { memarg } => self.load(Ty::L, "i64", "", memarg.offset)?,
            Op::F32Load { memarg } => self.load(Ty::F, "f32", "", memarg.offset)?,
            Op::F64Load { memarg } => self.load(Ty::D, "f64", "", memarg.offset)?,
            Op::I32Load8S { memarg } => self.load(Ty::I, "i8", "as i32", memarg.offset)?,
            Op::I32Load8U { memarg } => self.load(Ty::I, "u8", "as i32", memarg.offset)?,
            Op::I32Load16S { memarg } => self.load(Ty::I, "i16", "as i32", memarg.offset)?,
            Op::I32Load16U { memarg } => self.load(Ty::I, "u16", "as i32", memarg.offset)?,
            Op::I64Load8S { memarg } => self.load(Ty::L, "i8", "as i64", memarg.offset)?,
            Op::I64Load8U { memarg } => self.load(Ty::L, "u8", "as i64", memarg.offset)?,
            Op::I64Load16S { memarg } => self.load(Ty::L, "i16", "as i64", memarg.offset)?,
            Op::I64Load16U { memarg } => self.load(Ty::L, "u16", "as i64", memarg.offset)?,
            Op::I64Load32S { memarg } => self.load(Ty::L, "i32", "as i64", memarg.offset)?,
            Op::I64Load32U { memarg } => self.load(Ty::L, "u32", "as i64", memarg.offset)?,
            Op::I32Store { memarg } => self.store("i32", "", memarg.offset)?,
            Op::I64Store { memarg } => self.store("i64", "", memarg.offset)?,
            Op::F32Store { memarg } => self.store("f32", "", memarg.offset)?,
            Op::F64Store { memarg } => self.store("f64", "", memarg.offset)?,
            Op::I32Store8 { memarg } => self.store("u8", " as u8", memarg.offset)?,
            Op::I32Store16 { memarg } => self.store("u16", " as u16", memarg.offset)?,
            Op::I64Store8 { memarg } => self.store("u8", " as u8", memarg.offset)?,
            Op::I64Store16 { memarg } => self.store("u16", " as u16", memarg.offset)?,
            Op::I64Store32 { memarg } => self.store("u32", " as u32", memarg.offset)?,
            Op::MemorySize { .. } => {
                let r = self.push(Ty::I);
                self.emit(&format!("{r} = (len / 65536) as i32;"));
            }
            Op::MemoryGrow { .. } => {
                let (_, _) = self.pop()?;
                let r = self.push(Ty::I);
                self.emit(&format!("{r} = -1;"));
            }
            Op::MemoryFill { .. } => {
                let (n, _) = self.pop()?;
                let (v, _) = self.pop()?;
                let (d, _) = self.pop()?;
                self.emit(&format!("mem_fill(m, len, {d} as u32, {v} as u32, {n} as u32);"));
            }
            Op::MemoryCopy { .. } => {
                let (n, _) = self.pop()?;
                let (s, _) = self.pop()?;
                let (d, _) = self.pop()?;
                self.emit(&format!("mem_copy(m, len, {d} as u32, {s} as u32, {n} as u32);"));
            }
            Op::I32Const { value } => {
                let r = self.push(Ty::I);
                self.emit(&format!("{r} = {value}i32;"));
            }
            Op::I64Const { value } => {
                let r = self.push(Ty::L);
                self.emit(&format!("{r} = {value}i64;"));
            }
            Op::F32Const { value } => {
                let r = self.push(Ty::F);
                self.emit(&format!("{r} = f32::from_bits({}u32);", value.bits()));
            }
            Op::F64Const { value } => {
                let r = self.push(Ty::D);
                self.emit(&format!("{r} = f64::from_bits({}u64);", value.bits()));
            }
            // i32 comparisons
            Op::I32Eqz => self.un(Ty::I, "({a} == 0) as i32")?,
            Op::I32Eq => self.bin(Ty::I, Ty::I, "({a} == {b}) as i32")?,
            Op::I32Ne => self.bin(Ty::I, Ty::I, "({a} != {b}) as i32")?,
            Op::I32LtS => self.bin(Ty::I, Ty::I, "({a} < {b}) as i32")?,
            Op::I32LtU => self.bin(Ty::I, Ty::I, "(({a} as u32) < ({b} as u32)) as i32")?,
            Op::I32GtS => self.bin(Ty::I, Ty::I, "({a} > {b}) as i32")?,
            Op::I32GtU => self.bin(Ty::I, Ty::I, "(({a} as u32) > ({b} as u32)) as i32")?,
            Op::I32LeS => self.bin(Ty::I, Ty::I, "({a} <= {b}) as i32")?,
            Op::I32LeU => self.bin(Ty::I, Ty::I, "(({a} as u32) <= ({b} as u32)) as i32")?,
            Op::I32GeS => self.bin(Ty::I, Ty::I, "({a} >= {b}) as i32")?,
            Op::I32GeU => self.bin(Ty::I, Ty::I, "(({a} as u32) >= ({b} as u32)) as i32")?,
            Op::I64Eqz => self.un(Ty::I, "({a} == 0) as i32")?,
            Op::I64Eq => self.bin(Ty::L, Ty::I, "({a} == {b}) as i32")?,
            Op::I64Ne => self.bin(Ty::L, Ty::I, "({a} != {b}) as i32")?,
            Op::I64LtS => self.bin(Ty::L, Ty::I, "({a} < {b}) as i32")?,
            Op::I64LtU => self.bin(Ty::L, Ty::I, "(({a} as u64) < ({b} as u64)) as i32")?,
            Op::I64GtS => self.bin(Ty::L, Ty::I, "({a} > {b}) as i32")?,
            Op::I64GtU => self.bin(Ty::L, Ty::I, "(({a} as u64) > ({b} as u64)) as i32")?,
            Op::I64LeS => self.bin(Ty::L, Ty::I, "({a} <= {b}) as i32")?,
            Op::I64LeU => self.bin(Ty::L, Ty::I, "(({a} as u64) <= ({b} as u64)) as i32")?,
            Op::I64GeS => self.bin(Ty::L, Ty::I, "({a} >= {b}) as i32")?,
            Op::I64GeU => self.bin(Ty::L, Ty::I, "(({a} as u64) >= ({b} as u64)) as i32")?,
            Op::F32Eq => self.bin(Ty::F, Ty::I, "({a} == {b}) as i32")?,
            Op::F32Ne => self.bin(Ty::F, Ty::I, "({a} != {b}) as i32")?,
            Op::F32Lt => self.bin(Ty::F, Ty::I, "({a} < {b}) as i32")?,
            Op::F32Gt => self.bin(Ty::F, Ty::I, "({a} > {b}) as i32")?,
            Op::F32Le => self.bin(Ty::F, Ty::I, "({a} <= {b}) as i32")?,
            Op::F32Ge => self.bin(Ty::F, Ty::I, "({a} >= {b}) as i32")?,
            Op::F64Eq => self.bin(Ty::D, Ty::I, "({a} == {b}) as i32")?,
            Op::F64Ne => self.bin(Ty::D, Ty::I, "({a} != {b}) as i32")?,
            Op::F64Lt => self.bin(Ty::D, Ty::I, "({a} < {b}) as i32")?,
            Op::F64Gt => self.bin(Ty::D, Ty::I, "({a} > {b}) as i32")?,
            Op::F64Le => self.bin(Ty::D, Ty::I, "({a} <= {b}) as i32")?,
            Op::F64Ge => self.bin(Ty::D, Ty::I, "({a} >= {b}) as i32")?,
            // i32 arithmetic
            Op::I32Clz => self.un(Ty::I, "{a}.leading_zeros() as i32")?,
            Op::I32Ctz => self.un(Ty::I, "{a}.trailing_zeros() as i32")?,
            Op::I32Popcnt => self.un(Ty::I, "{a}.count_ones() as i32")?,
            Op::I32Add => self.bin(Ty::I, Ty::I, "{a}.wrapping_add({b})")?,
            Op::I32Sub => self.bin(Ty::I, Ty::I, "{a}.wrapping_sub({b})")?,
            Op::I32Mul => self.bin(Ty::I, Ty::I, "{a}.wrapping_mul({b})")?,
            Op::I32DivS => self.bin(Ty::I, Ty::I, "div_s32({a}, {b})")?,
            Op::I32DivU => self.bin(Ty::I, Ty::I, "div_u32({a}, {b})")?,
            Op::I32RemS => self.bin(Ty::I, Ty::I, "rem_s32({a}, {b})")?,
            Op::I32RemU => self.bin(Ty::I, Ty::I, "rem_u32({a}, {b})")?,
            Op::I32And => self.bin(Ty::I, Ty::I, "{a} & {b}")?,
            Op::I32Or => self.bin(Ty::I, Ty::I, "{a} | {b}")?,
            Op::I32Xor => self.bin(Ty::I, Ty::I, "{a} ^ {b}")?,
            Op::I32Shl => self.bin(Ty::I, Ty::I, "{a}.wrapping_shl({b} as u32)")?,
            Op::I32ShrS => self.bin(Ty::I, Ty::I, "{a}.wrapping_shr({b} as u32)")?,
            Op::I32ShrU => self.bin(Ty::I, Ty::I, "(({a} as u32).wrapping_shr({b} as u32)) as i32")?,
            Op::I32Rotl => self.bin(Ty::I, Ty::I, "({a} as u32).rotate_left(({b} as u32) & 31) as i32")?,
            Op::I32Rotr => self.bin(Ty::I, Ty::I, "({a} as u32).rotate_right(({b} as u32) & 31) as i32")?,
            // i64 arithmetic
            Op::I64Clz => self.un(Ty::L, "{a}.leading_zeros() as i64")?,
            Op::I64Ctz => self.un(Ty::L, "{a}.trailing_zeros() as i64")?,
            Op::I64Popcnt => self.un(Ty::L, "{a}.count_ones() as i64")?,
            Op::I64Add => self.bin(Ty::L, Ty::L, "{a}.wrapping_add({b})")?,
            Op::I64Sub => self.bin(Ty::L, Ty::L, "{a}.wrapping_sub({b})")?,
            Op::I64Mul => self.bin(Ty::L, Ty::L, "{a}.wrapping_mul({b})")?,
            Op::I64DivS => self.bin(Ty::L, Ty::L, "div_s64({a}, {b})")?,
            Op::I64DivU => self.bin(Ty::L, Ty::L, "div_u64({a}, {b})")?,
            Op::I64RemS => self.bin(Ty::L, Ty::L, "rem_s64({a}, {b})")?,
            Op::I64RemU => self.bin(Ty::L, Ty::L, "rem_u64({a}, {b})")?,
            Op::I64And => self.bin(Ty::L, Ty::L, "{a} & {b}")?,
            Op::I64Or => self.bin(Ty::L, Ty::L, "{a} | {b}")?,
            Op::I64Xor => self.bin(Ty::L, Ty::L, "{a} ^ {b}")?,
            Op::I64Shl => self.bin(Ty::L, Ty::L, "{a}.wrapping_shl({b} as u32)")?,
            Op::I64ShrS => self.bin(Ty::L, Ty::L, "{a}.wrapping_shr({b} as u32)")?,
            Op::I64ShrU => self.bin(Ty::L, Ty::L, "(({a} as u64).wrapping_shr({b} as u32)) as i64")?,
            Op::I64Rotl => self.bin(Ty::L, Ty::L, "({a} as u64).rotate_left(({b} as u32) & 63) as i64")?,
            Op::I64Rotr => self.bin(Ty::L, Ty::L, "({a} as u64).rotate_right(({b} as u32) & 63) as i64")?,
            // floats
            Op::F32Abs => self.un(Ty::F, "{a}.abs()")?,
            Op::F32Neg => self.un(Ty::F, "-{a}")?,
            Op::F32Ceil => self.un(Ty::F, "{a}.ceil()")?,
            Op::F32Floor => self.un(Ty::F, "{a}.floor()")?,
            Op::F32Trunc => self.un(Ty::F, "{a}.trunc()")?,
            Op::F32Nearest => self.un(Ty::F, "{a}.round_ties_even()")?,
            Op::F32Sqrt => self.un(Ty::F, "{a}.sqrt()")?,
            Op::F32Add => self.bin(Ty::F, Ty::F, "{a} + {b}")?,
            Op::F32Sub => self.bin(Ty::F, Ty::F, "{a} - {b}")?,
            Op::F32Mul => self.bin(Ty::F, Ty::F, "{a} * {b}")?,
            Op::F32Div => self.bin(Ty::F, Ty::F, "{a} / {b}")?,
            Op::F32Min => self.bin(Ty::F, Ty::F, "fmin32({a}, {b})")?,
            Op::F32Max => self.bin(Ty::F, Ty::F, "fmax32({a}, {b})")?,
            Op::F32Copysign => self.bin(Ty::F, Ty::F, "{a}.copysign({b})")?,
            Op::F64Abs => self.un(Ty::D, "{a}.abs()")?,
            Op::F64Neg => self.un(Ty::D, "-{a}")?,
            Op::F64Ceil => self.un(Ty::D, "{a}.ceil()")?,
            Op::F64Floor => self.un(Ty::D, "{a}.floor()")?,
            Op::F64Trunc => self.un(Ty::D, "{a}.trunc()")?,
            Op::F64Nearest => self.un(Ty::D, "{a}.round_ties_even()")?,
            Op::F64Sqrt => self.un(Ty::D, "{a}.sqrt()")?,
            Op::F64Add => self.bin(Ty::D, Ty::D, "{a} + {b}")?,
            Op::F64Sub => self.bin(Ty::D, Ty::D, "{a} - {b}")?,
            Op::F64Mul => self.bin(Ty::D, Ty::D, "{a} * {b}")?,
            Op::F64Div => self.bin(Ty::D, Ty::D, "{a} / {b}")?,
            Op::F64Min => self.bin(Ty::D, Ty::D, "fmin64({a}, {b})")?,
            Op::F64Max => self.bin(Ty::D, Ty::D, "fmax64({a}, {b})")?,
            Op::F64Copysign => self.bin(Ty::D, Ty::D, "{a}.copysign({b})")?,
            // conversions
            Op::I32WrapI64 => self.un(Ty::I, "{a} as i32")?,
            Op::I32TruncF32S => self.un(Ty::I, "trunc_f32_i32({a})")?,
            Op::I32TruncF32U => self.un(Ty::I, "trunc_f32_u32({a}) as i32")?,
            Op::I32TruncF64S => self.un(Ty::I, "trunc_f64_i32({a})")?,
            Op::I32TruncF64U => self.un(Ty::I, "trunc_f64_u32({a}) as i32")?,
            Op::I64ExtendI32S => self.un(Ty::L, "{a} as i64")?,
            Op::I64ExtendI32U => self.un(Ty::L, "({a} as u32) as i64")?,
            Op::I64TruncF32S => self.un(Ty::L, "trunc_f32_i64({a})")?,
            Op::I64TruncF32U => self.un(Ty::L, "trunc_f32_u64({a}) as i64")?,
            Op::I64TruncF64S => self.un(Ty::L, "trunc_f64_i64({a})")?,
            Op::I64TruncF64U => self.un(Ty::L, "trunc_f64_u64({a}) as i64")?,
            Op::F32ConvertI32S => self.un(Ty::F, "{a} as f32")?,
            Op::F32ConvertI32U => self.un(Ty::F, "({a} as u32) as f32")?,
            Op::F32ConvertI64S => self.un(Ty::F, "{a} as f32")?,
            Op::F32ConvertI64U => self.un(Ty::F, "({a} as u64) as f32")?,
            Op::F32DemoteF64 => self.un(Ty::F, "{a} as f32")?,
            Op::F64ConvertI32S => self.un(Ty::D, "{a} as f64")?,
            Op::F64ConvertI32U => self.un(Ty::D, "({a} as u32) as f64")?,
            Op::F64ConvertI64S => self.un(Ty::D, "{a} as f64")?,
            Op::F64ConvertI64U => self.un(Ty::D, "({a} as u64) as f64")?,
            Op::F64PromoteF32 => self.un(Ty::D, "{a} as f64")?,
            Op::I32ReinterpretF32 => self.un(Ty::I, "{a}.to_bits() as i32")?,
            Op::I64ReinterpretF64 => self.un(Ty::L, "{a}.to_bits() as i64")?,
            Op::F32ReinterpretI32 => self.un(Ty::F, "f32::from_bits({a} as u32)")?,
            Op::F64ReinterpretI64 => self.un(Ty::D, "f64::from_bits({a} as u64)")?,
            Op::I32Extend8S => self.un(Ty::I, "({a} as i8) as i32")?,
            Op::I32Extend16S => self.un(Ty::I, "({a} as i16) as i32")?,
            Op::I64Extend8S => self.un(Ty::L, "({a} as i8) as i64")?,
            Op::I64Extend16S => self.un(Ty::L, "({a} as i16) as i64")?,
            Op::I64Extend32S => self.un(Ty::L, "({a} as i32) as i64")?,
            Op::I32TruncSatF32S => self.un(Ty::I, "{a} as i32")?,
            Op::I32TruncSatF32U => self.un(Ty::I, "({a} as u32) as i32")?,
            Op::I32TruncSatF64S => self.un(Ty::I, "{a} as i32")?,
            Op::I32TruncSatF64U => self.un(Ty::I, "({a} as u32) as i32")?,
            Op::I64TruncSatF32S => self.un(Ty::L, "{a} as i64")?,
            Op::I64TruncSatF32U => self.un(Ty::L, "({a} as u64) as i64")?,
            Op::I64TruncSatF64S => self.un(Ty::L, "{a} as i64")?,
            Op::I64TruncSatF64U => self.un(Ty::L, "({a} as u64) as i64")?,
            o => return Err(format!("unsupported operator {o:?}")),
        }
        Ok(())
    }
}

fn gen_module(name: &str, wasm: &[u8]) -> Result<String, String> {
    let (m, ranges) = parse(wasm)?;
    let n_imports = m.imports.len();
    // the mutable globals take slots of the context's array
    let mut mutable_global = Vec::new();
    let mut slots = 0usize;
    for (_, mutable, _) in &m.globals {
        if *mutable {
            mutable_global.push(Some(slots));
            slots += 1;
        } else {
            mutable_global.push(None);
        }
    }
    if slots > 16 {
        return Err("more than 16 mutable globals".into());
    }
    let mut out = String::new();
    writeln!(out, "pub mod {name} {{\nuse crate::rt::*;\n#[allow(unused_imports)] use std::primitive::*;").unwrap();
    // the call_indirect dispatchers, by type
    let mut used_types: BTreeSet<u32> = BTreeSet::new();
    let mut bodies = String::new();
    let all_funcs = n_imports + m.funcs.len();
    for (k, (s, e)) in ranges.iter().enumerate() {
        let fi = n_imports + k;
        let ty = m.funcs[k] as usize;
        let sig = &m.types[ty];
        let body = wasmparser::FunctionBody::new(wasmparser::BinaryReader::new(&wasm[*s..*e], *s));
        let mut locals: Vec<Ty> = sig.params.clone();
        let mut declared = Vec::new();
        for l in body.get_locals_reader().map_err(|e| e.to_string())? {
            let (cnt, t) = l.map_err(|e| e.to_string())?;
            for _ in 0..cnt {
                declared.push(Ty::of(t)?);
            }
        }
        locals.extend(declared.iter().copied());
        let mut g = Fn { m: &m, out: String::new(), stack: vec![], ctrl: vec![], locals: locals.clone(), used: BTreeSet::new(), dead: false, skip: 0, next_label: 0, ret: sig.results.clone(), n_imports, mutable_global: mutable_global.clone() };
        g.ctrl.push(Ctrl { kind: Kind::Func, label: usize::MAX, base: 0, results: sig.results.clone(), has_else: false });
        let mut r = body.get_operators_reader().map_err(|e| e.to_string())?;
        while !r.eof() {
            let op = r.read().map_err(|e| e.to_string())?;
            g.op(op).map_err(|e| format!("function {fi}: {e}"))?;
        }
        if sig.results.len() > 1 {
            return Err("multi-value function".into());
        }
        let mut head = String::new();
        let mut params = vec!["cx: &mut Cx".to_string()];
        for (i, t) in sig.params.iter().enumerate() {
            params.push(format!("mut l{i}: {}", t.rust()));
        }
        let ret = sig.results.first().map(|t| format!(" -> {}", t.rust())).unwrap_or_default();
        writeln!(head, "#[allow(unused)]\nfn f{fi}({}){ret} {{\n let m = cx.m; let len = cx.len;", params.join(", ")).unwrap();
        for (i, t) in declared.iter().enumerate() {
            writeln!(head, " let mut l{}: {} = {};", sig.params.len() + i, t.rust(), t.zero()).unwrap();
        }
        for (d, t) in &g.used {
            writeln!(head, " let mut {}: {} = {};", var(*d, *t), t.rust(), t.zero()).unwrap();
        }
        bodies.push_str(&head);
        bodies.push_str(&g.out);
        bodies.push_str("}\n");
    }
    // the indirect-call types used
    for p in Parser::new(0).parse_all(wasm) {
        let _ = p;
        break;
    }
    for t in 0..m.types.len() as u32 {
        used_types.insert(t);
    }
    out.push_str(&bodies);
    for t in used_types {
        let sig = &m.types[t as usize];
        let mut params = vec!["cx: &mut Cx".to_string(), "f: u32".to_string()];
        let mut args = vec!["cx".to_string()];
        for (i, p) in sig.params.iter().enumerate() {
            params.push(format!("a{i}: {}", p.rust()));
            args.push(format!("a{i}"));
        }
        let ret = sig.results.first().map(|t| format!(" -> {}", t.rust())).unwrap_or_default();
        let mut arms = String::new();
        for k in 0..all_funcs {
            let ft = if k < n_imports { m.imports[k].2 } else { m.funcs[k - n_imports] };
            let fs = &m.types[ft as usize];
            if fs.params == sig.params && fs.results == sig.results {
                if k < n_imports {
                    let bits: Vec<String> = sig.params.iter().enumerate().map(|(i, p)| p.to_bits(&format!("a{i}"))).collect();
                    let call = format!("{{ let a = [{}]; let mut r = [0u64; {}]; cx.h.call({k}, &a, &mut r); {} }}", bits.join(", "), sig.results.len().max(1), sig.results.first().map(|t| t.from_bits("r[0]")).unwrap_or_default());
                    writeln!(arms, "  {k} => {call},").unwrap();
                } else {
                    writeln!(arms, "  {k} => f{k}({}),", args.join(", ")).unwrap();
                }
            }
        }
        writeln!(out, "#[allow(unused)]\nfn ci{t}({}){ret} {{\n match f {{\n{arms}  _ => bad_indirect(),\n }}\n}}", params.join(", ")).unwrap();
    }
    // the table of descriptions
    write!(out, "pub static IMPORTS: &[ImportDesc] = &[").unwrap();
    for (g, n, t) in &m.imports {
        let s = &m.types[*t as usize];
        let ps: Vec<String> = s.params.iter().map(|x| x.code().to_string()).collect();
        let rs: Vec<String> = s.results.iter().map(|x| x.code().to_string()).collect();
        write!(out, "ImportDesc {{ group: {g:?}, name: {n:?}, params: &[{}], results: &[{}] }}, ", ps.join(","), rs.join(",")).unwrap();
    }
    writeln!(out, "];").unwrap();
    write!(out, "pub static EXPORTS: &[(&str, u32)] = &[").unwrap();
    for (n, i) in &m.exports {
        write!(out, "({n:?}, {i}), ").unwrap();
    }
    writeln!(out, "];").unwrap();
    writeln!(out, "fn sig(f: u32) -> (&'static [u8], &'static [u8]) {{ match f {{").unwrap();
    for f in 0..all_funcs {
        let ft = if f < n_imports { m.imports[f].2 } else { m.funcs[f - n_imports] };
        let s = &m.types[ft as usize];
        let ps: Vec<String> = s.params.iter().map(|x| x.code().to_string()).collect();
        let rs: Vec<String> = s.results.iter().map(|x| x.code().to_string()).collect();
        writeln!(out, "  {f} => (&[{}], &[{}]),", ps.join(","), rs.join(",")).unwrap();
    }
    writeln!(out, "  _ => (&[], &[]) }} }}").unwrap();
    // globals: the mutable ones by slot
    write!(out, "fn globals() -> [i64; 16] {{ let mut g = [0i64; 16]; ").unwrap();
    for (i, (_, mutable, init)) in m.globals.iter().enumerate() {
        if *mutable {
            write!(out, "g[{}] = {init}i64; ", mutable_global[i].unwrap()).unwrap();
        }
    }
    writeln!(out, "g }}").unwrap();
    write!(out, "pub static ELEMS: &[(u32, &[u32])] = &[").unwrap();
    for (o, v) in &m.elems {
        let items: Vec<String> = v.iter().map(|x| x.to_string()).collect();
        write!(out, "({o}, &[{}]), ", items.join(",")).unwrap();
    }
    writeln!(out, "];").unwrap();
    // the export dispatcher
    writeln!(out, "fn call(cx: &mut Cx, f: u32, args: &[u64], res: &mut [u64]) {{\n match f {{").unwrap();
    let mut seen = BTreeSet::new();
    for (_, f) in &m.exports {
        if (*f as usize) < n_imports || !seen.insert(*f) {
            continue;
        }
        let ft = m.funcs[*f as usize - n_imports];
        let s = &m.types[ft as usize];
        let args: Vec<String> = s.params.iter().enumerate().map(|(i, t)| t.from_bits(&format!("args[{i}]"))).collect();
        let mut a = vec!["cx".to_string()];
        a.extend(args);
        match s.results.first() {
            Some(t) => writeln!(out, "  {f} => {{ let r = f{f}({}); res[0] = {}; }}", a.join(", "), t.to_bits("r")).unwrap(),
            None => writeln!(out, "  {f} => {{ f{f}({}); }}", a.join(", ")).unwrap(),
        }
    }
    writeln!(out, "  _ => trap(\"no such export\"),\n }}\n}}").unwrap();
    writeln!(out, "pub static DESC: Desc = Desc {{ name: {name:?}, imports: IMPORTS, exports: EXPORTS, sig, globals, elems: ELEMS, call }};\n}}").unwrap();
    let _ = m.bodies;
    Ok(out)
}

fn main() {
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../modules");
    println!("cargo:rerun-if-changed=../modules");
    println!("cargo:rerun-if-changed=../src/nan.rs");
    let mut names: Vec<String> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("wasm") {
                names.push(p.file_stem().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    names.sort();
    let mut gen = String::new();
    for n in &names {
        let wasm = std::fs::read(dir.join(format!("{n}.wasm"))).unwrap();
        println!("cargo:rerun-if-changed=../modules/{n}.wasm");
        let canon = nan::canonicalize(&wasm, true).unwrap_or_else(|| panic!("{n}: nan rewrite"));
        match gen_module(n, &canon) {
            Ok(s) => gen.push_str(&s),
            Err(e) => panic!("{n}: {e}"),
        }
    }
    gen.push_str("pub fn find(name: &str) -> Option<&'static Desc> {\n match name {\n");
    for n in &names {
        writeln!(gen, "  {n:?} => Some(&{n}::DESC),").unwrap();
    }
    gen.push_str("  _ => None,\n }\n}\n");
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("gen.rs"), gen).unwrap();
}
