//! The canonical-NaN refusal (specs/engine-core.md, section 4.9; docs/module-abi.md, section 3.3): the loader reads every
//! function body of a module as the file holds it and refuses a module whose float operations are not wrapped.
use std::collections::VecDeque;
use wasmparser::{BinaryReaderError, Operator as O, Parser, Payload, TypeRef};

/// The operations a wrap takes after the operation it wraps.
const WRAP: usize = 6;

/// The float operation of the list that `op` is, with the width of its result, and its name.
fn listed(op: &O) -> Option<(bool, &'static str)> {
    Some(match op {
        O::F32Add => (false, "f32.add"),
        O::F32Sub => (false, "f32.sub"),
        O::F32Mul => (false, "f32.mul"),
        O::F32Div => (false, "f32.div"),
        O::F32Sqrt => (false, "f32.sqrt"),
        O::F32Min => (false, "f32.min"),
        O::F32Max => (false, "f32.max"),
        O::F32Ceil => (false, "f32.ceil"),
        O::F32Floor => (false, "f32.floor"),
        O::F32Trunc => (false, "f32.trunc"),
        O::F32Nearest => (false, "f32.nearest"),
        O::F32DemoteF64 => (false, "f32.demote_f64"),
        O::F64Add => (true, "f64.add"),
        O::F64Sub => (true, "f64.sub"),
        O::F64Mul => (true, "f64.mul"),
        O::F64Div => (true, "f64.div"),
        O::F64Sqrt => (true, "f64.sqrt"),
        O::F64Min => (true, "f64.min"),
        O::F64Max => (true, "f64.max"),
        O::F64Ceil => (true, "f64.ceil"),
        O::F64Floor => (true, "f64.floor"),
        O::F64Trunc => (true, "f64.trunc"),
        O::F64Nearest => (true, "f64.nearest"),
        O::F64PromoteF32 => (true, "f64.promote_f32"),
        _ => return None,
    })
}

/// The name of a vector float operation (`f32x4.add`), or None for any other operator.
fn vector_float(op: &O) -> Option<&'static str> {
    Some(match op {
        O::F32x4Add => "f32x4.add",
        O::F32x4Sub => "f32x4.sub",
        O::F32x4Mul => "f32x4.mul",
        O::F32x4Div => "f32x4.div",
        O::F32x4Sqrt => "f32x4.sqrt",
        O::F32x4Min => "f32x4.min",
        O::F32x4Max => "f32x4.max",
        O::F32x4Ceil => "f32x4.ceil",
        O::F32x4Floor => "f32x4.floor",
        O::F32x4Trunc => "f32x4.trunc",
        O::F32x4Nearest => "f32x4.nearest",
        O::F32x4DemoteF64x2Zero => "f32x4.demote_f64x2_zero",
        O::F32x4RelaxedMadd => "f32x4.relaxed_madd",
        O::F32x4RelaxedNmadd => "f32x4.relaxed_nmadd",
        O::F32x4RelaxedMin => "f32x4.relaxed_min",
        O::F32x4RelaxedMax => "f32x4.relaxed_max",
        O::F64x2Add => "f64x2.add",
        O::F64x2Sub => "f64x2.sub",
        O::F64x2Mul => "f64x2.mul",
        O::F64x2Div => "f64x2.div",
        O::F64x2Sqrt => "f64x2.sqrt",
        O::F64x2Min => "f64x2.min",
        O::F64x2Max => "f64x2.max",
        O::F64x2Ceil => "f64x2.ceil",
        O::F64x2Floor => "f64x2.floor",
        O::F64x2Trunc => "f64x2.trunc",
        O::F64x2Nearest => "f64x2.nearest",
        O::F64x2PromoteLowF32x4 => "f64x2.promote_low_f32x4",
        O::F64x2RelaxedMadd => "f64x2.relaxed_madd",
        O::F64x2RelaxedNmadd => "f64x2.relaxed_nmadd",
        O::F64x2RelaxedMin => "f64x2.relaxed_min",
        O::F64x2RelaxedMax => "f64x2.relaxed_max",
        _ => return None,
    })
}

/// The name of a relaxed SIMD operation that is not a float one (the other twelve of the twenty), or None for any other operator.
fn relaxed_simd(op: &O) -> Option<&'static str> {
    Some(match op {
        O::I8x16RelaxedSwizzle => "i8x16.relaxed_swizzle",
        O::I32x4RelaxedTruncF32x4S => "i32x4.relaxed_trunc_f32x4_s",
        O::I32x4RelaxedTruncF32x4U => "i32x4.relaxed_trunc_f32x4_u",
        O::I32x4RelaxedTruncF64x2SZero => "i32x4.relaxed_trunc_f64x2_s_zero",
        O::I32x4RelaxedTruncF64x2UZero => "i32x4.relaxed_trunc_f64x2_u_zero",
        O::I8x16RelaxedLaneselect => "i8x16.relaxed_laneselect",
        O::I16x8RelaxedLaneselect => "i16x8.relaxed_laneselect",
        O::I32x4RelaxedLaneselect => "i32x4.relaxed_laneselect",
        O::I64x2RelaxedLaneselect => "i64x2.relaxed_laneselect",
        O::I16x8RelaxedQ15mulrS => "i16x8.relaxed_q15mulr_s",
        O::I16x8RelaxedDotI8x16I7x16S => "i16x8.relaxed_dot_i8x16_i7x16_s",
        O::I32x4RelaxedDotI8x16I7x16AddS => "i32x4.relaxed_dot_i8x16_i7x16_add_s",
        _ => return None,
    })
}

/// Whether `rest` starts with the six instructions of the wrap for a result of the given width. The local's type is not compared: a
/// module that validates cannot `local.tee` a value of the wrong type into a local (the loader validates before it scans).
fn wrapped(rest: &[O], wide: bool) -> bool {
    let [O::LocalTee { local_index: l }, c, O::LocalGet { local_index: a }, O::LocalGet { local_index: b }, eq, O::Select, ..] = rest else {
        return false;
    };
    let constant = match (c, wide) {
        (O::F32Const { value }, false) => value.bits() == 0x7fc0_0000,
        (O::F64Const { value }, true) => value.bits() == 0x7ff8_0000_0000_0000,
        _ => false,
    };
    let compare = matches!((eq, wide), (O::F32Eq, false) | (O::F64Eq, true));
    constant && compare && l == a && l == b
}

/// The first reason the module breaks the rule, as the kit words it (`function <n>: <instruction> is not wrapped`):
/// the lowest function index, imported functions first, and the first such operation of its body. None when it keeps the rule.
/// A module whose code cannot be read is refused too (it cannot be shown to keep the rule); the loader validates before it calls this, so
/// for it that case does not arise, and the play machine's own compile would refuse such a module anyway.
pub fn refusal(wasm: &[u8]) -> Option<String> {
    scan(wasm).unwrap_or_else(|e| Some(format!("unreadable code: {e}")))
}

/// True when the binary is a core module (not a component): wasmi cannot compile a component, so the loader judges it `compile`.
pub fn is_core_module(wasm: &[u8]) -> bool {
    matches!(Parser::new(0).parse_all(wasm).next(), Some(Ok(Payload::Version { encoding: wasmparser::Encoding::Module, .. })))
}

/// True for the operators of the prefix 0xfe (the proposals `threads` and `shared_everything_threads`).
fn is_atomic(op: &O) -> bool {
    macro_rules! prefix_of {
        (threads) => {
            true
        };
        (shared_everything_threads) => {
            true
        };
        ($other:ident) => {
            false
        };
    }
    macro_rules! arms {
        ($( @$proposal:ident $name:ident $({ $($arg:ident: $argty:ty),* })? => $visit:ident ($($ann:tt)*) )*) => {
            match op {
                $( O::$name { .. } => prefix_of!($proposal), )*
                _ => false,
            }
        };
    }
    wasmparser::for_each_operator!(arms)
}

/// True when a function the module defines has an instruction of the prefix 0xfe, read as an instruction (an immediate or a data
/// byte of that value is none). The loader refuses such a module as `compile`, before the canonical-NaN check.
pub fn has_atomic(wasm: &[u8]) -> bool {
    for payload in Parser::new(0).parse_all(wasm) {
        if let Ok(Payload::CodeSectionEntry(body)) = payload {
            let Ok(reader) = body.get_operators_reader() else { return false };
            for op in reader {
                match op {
                    Ok(op) if is_atomic(&op) => return true,
                    Ok(_) => {}
                    Err(_) => return false,
                }
            }
        }
    }
    false
}

fn scan(wasm: &[u8]) -> Result<Option<String>, BinaryReaderError> {
    let mut index = 0u32;
    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::ImportSection(imports) => {
                for import in imports {
                    if matches!(import?.ty, TypeRef::Func(_)) {
                        index += 1;
                    }
                }
            }
            Payload::CodeSectionEntry(body) => {
                // a window of the operation and the six after it, so a body is never held whole
                let mut ops = body.get_operators_reader()?.into_iter();
                let mut window = VecDeque::with_capacity(WRAP + 1);
                loop {
                    while window.len() <= WRAP {
                        match ops.next() {
                            Some(op) => window.push_back(op?),
                            None => break,
                        }
                    }
                    let Some(op) = window.pop_front() else { break };
                    if let Some((wide, name)) = listed(&op) {
                        if !wrapped(window.make_contiguous(), wide) {
                            return Ok(Some(format!("function {index}: {name} is not wrapped")));
                        }
                    } else if let Some(name) = vector_float(&op) {
                        return Ok(Some(format!("function {index}: {name} is a vector float operation")));
                    } else if let Some(name) = relaxed_simd(&op) {
                        return Ok(Some(format!("function {index}: {name} is a relaxed SIMD operation")));
                    }
                }
                index += 1;
            }
            _ => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::refusal;

    /// A module of one function `() -> ()` whose body is `code` (the locals header and the final `end` are added).
    fn module(code: &[u8]) -> Vec<u8> {
        let mut body = vec![0u8];
        body.extend_from_slice(code);
        body.push(0x0b);
        let mut m = b"\0asm\x01\0\0\0".to_vec();
        m.extend_from_slice(&[1, 4, 1, 0x60, 0, 0, 3, 2, 1, 0, 10, body.len() as u8 + 2, 1, body.len() as u8]);
        m.extend_from_slice(&body);
        m
    }

    /// `v128.const 0` three times, then the relaxed operation with the given opcode bytes, then `drop`.
    fn relaxed(op: &[u8]) -> Vec<u8> {
        let mut c = Vec::new();
        for _ in 0..3 {
            c.extend_from_slice(&[0xfd, 0x0c]);
            c.extend_from_slice(&[0; 16]);
        }
        c.push(0xfd);
        c.extend_from_slice(op);
        c.push(0x1a);
        module(&c)
    }

    #[test]
    fn every_relaxed_opcode_from_0x100_to_0x113_is_refused_by_value() {
        // the instruction named by each opcode, in opcode order
        let names = [
            "i8x16.relaxed_swizzle", "i32x4.relaxed_trunc_f32x4_s", "i32x4.relaxed_trunc_f32x4_u", "i32x4.relaxed_trunc_f64x2_s_zero",
            "i32x4.relaxed_trunc_f64x2_u_zero", "f32x4.relaxed_madd", "f32x4.relaxed_nmadd", "f64x2.relaxed_madd", "f64x2.relaxed_nmadd",
            "i8x16.relaxed_laneselect", "i16x8.relaxed_laneselect", "i32x4.relaxed_laneselect", "i64x2.relaxed_laneselect",
            "f32x4.relaxed_min", "f32x4.relaxed_max", "f64x2.relaxed_min", "f64x2.relaxed_max", "i16x8.relaxed_q15mulr_s",
            "i16x8.relaxed_dot_i8x16_i7x16_s", "i32x4.relaxed_dot_i8x16_i7x16_add_s",
        ];
        for op in 0x100u32..=0x113 {
            let (lo, hi) = ((op & 0x7f) as u8 | 0x80, (op >> 7) as u8);
            let name = names[(op - 0x100) as usize];
            for bytes in [vec![lo, hi], vec![lo, hi | 0x80, 0]] {
                let said = refusal(&relaxed(&bytes)).unwrap_or_default();
                assert!(said.contains(name) && said.starts_with("function 0: "), "{op:#x}: {said}");
            }
        }
    }

    #[test]
    fn integer_vector_operations_are_not_refused() {
        // i32x4.add (0xae) and its padded form
        let mut c = Vec::new();
        for _ in 0..2 {
            c.extend_from_slice(&[0xfd, 0x0c]);
            c.extend_from_slice(&[0; 16]);
        }
        let mut a = c.clone();
        a.extend_from_slice(&[0xfd, 0xae, 0x01, 0x1a]);
        let mut b = c;
        b.extend_from_slice(&[0xfd, 0xae, 0x81, 0x00, 0x1a]);
        assert_eq!(refusal(&module(&a)), None);
        assert_eq!(refusal(&module(&b)), None);
    }
}
