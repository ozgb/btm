//! Canonical NaNs (docs/module-abi.md, section 3.2): a module is rewritten so that every float result that can be a NaN
//! is replaced by the canonical NaN when it is one, whatever the runtime's hardware produced.
use wasm_encoder::reencode::{Error, Reencode};
use wasm_encoder::{CodeSection, Instruction as I, ValType};
use wasmparser::{Parser, Payload};

struct Canon {
    strip_fuel: bool,
    type_params: Vec<u32>,
    func_types: Vec<u32>,
    next_body: usize,
}

#[derive(Debug)]
pub struct Unsupported;

impl Reencode for Canon {
    type Error = Unsupported;

    fn parse_function_body(&mut self, code: &mut CodeSection, func: wasmparser::FunctionBody<'_>) -> Result<(), Error<Unsupported>> {
        let ty = self.func_types[self.next_body] as usize;
        self.next_body += 1;
        let mut declared = 0u32;
        let mut locals = Vec::new();
        for pair in func.get_locals_reader()? {
            let (cnt, t) = pair?;
            declared = declared.checked_add(cnt).ok_or(Error::UserError(Unsupported))?;
            locals.push((cnt, self.val_type(t)?));
        }
        let first = self.type_params[ty] + declared;
        locals.push((1, ValType::F32));
        locals.push((1, ValType::F64));
        let (t32, t64) = (first, first + 1);
        let mut f = wasm_encoder::Function::new(locals);
        let mut reader = func.get_operators_reader()?;
        let mut body: Vec<I<'_>> = Vec::new();
        while !reader.eof() {
            body.push(self.parse_instruction(&mut reader)?);
        }
        let mut at = 0;
        while at < body.len() {
            if self.strip_fuel && is_meter(&body[at..]) {
                at += METER_LEN;
                continue;
            }
            let ins = body[at].clone();
            at += 1;
            f.instruction(&ins);
            match ins {
                I::F32Add | I::F32Sub | I::F32Mul | I::F32Div | I::F32Sqrt | I::F32Min | I::F32Max | I::F32Ceil | I::F32Floor
                | I::F32Trunc | I::F32Nearest | I::F32DemoteF64 => {
                    f.instruction(&I::LocalTee(t32));
                    f.instruction(&I::F32Const(f32::from_bits(0x7fc00000).into()));
                    f.instruction(&I::LocalGet(t32));
                    f.instruction(&I::LocalGet(t32));
                    f.instruction(&I::F32Eq);
                    f.instruction(&I::Select);
                }
                I::F64Add | I::F64Sub | I::F64Mul | I::F64Div | I::F64Sqrt | I::F64Min | I::F64Max | I::F64Ceil | I::F64Floor
                | I::F64Trunc | I::F64Nearest | I::F64PromoteF32 => {
                    f.instruction(&I::LocalTee(t64));
                    f.instruction(&I::F64Const(f64::from_bits(0x7ff8000000000000).into()));
                    f.instruction(&I::LocalGet(t64));
                    f.instruction(&I::LocalGet(t64));
                    f.instruction(&I::F64Eq);
                    f.instruction(&I::Select);
                }
                _ => {}
            }
        }
        code.function(&f);
        Ok(())
    }
}

const METER_LEN: usize = 10;

/// The fuel meter of `tools/wasm_fuel.py` (`global.get g; i64.const 1; i64.sub; global.set g; global.get g; i64.const 0; i64.lt_s; if; unreachable; end`).
fn is_meter(ins: &[I<'_>]) -> bool {
    if ins.len() < METER_LEN {
        return false;
    }
    let (I::GlobalGet(g), I::I64Const(1), I::I64Sub, I::GlobalSet(g2), I::GlobalGet(g3), I::I64Const(0), I::I64LtS, I::If(wasm_encoder::BlockType::Empty), I::Unreachable, I::End) =
        (&ins[0], &ins[1], &ins[2], &ins[3], &ins[4], &ins[5], &ins[6], &ins[7], &ins[8], &ins[9])
    else {
        return false;
    };
    g == g2 && g == g3
}

/// Returns the module with canonicalised float results, or None when it cannot be read. With `strip_fuel` the fuel meter is left out of every
/// function (a run that sets the counter to a budget it cannot spend never sees it trap).
pub fn canonicalize(wasm: &[u8], strip_fuel: bool) -> Option<Vec<u8>> {
    let mut c = Canon { strip_fuel, type_params: Vec::new(), func_types: Vec::new(), next_body: 0 };
    for p in Parser::new(0).parse_all(wasm) {
        match p.ok()? {
            Payload::TypeSection(r) => {
                for g in r {
                    for st in g.ok()?.types() {
                        match &st.composite_type.inner {
                            wasmparser::CompositeInnerType::Func(f) => c.type_params.push(f.params().len() as u32),
                            _ => c.type_params.push(0),
                        }
                    }
                }
            }
            Payload::FunctionSection(r) => {
                for t in r {
                    c.func_types.push(t.ok()?);
                }
            }
            _ => {}
        }
    }
    let mut module = wasm_encoder::Module::new();
    wasm_encoder::reencode::utils::parse_core_module(&mut c, &mut module, Parser::new(0), wasm).ok()?;
    Some(module.finish())
}
