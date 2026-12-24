//! Static verification of bytecode modules (BYTECODE.md §8).

use fleen_compiler::codegen::{
    Const, Func, FuncId, MODULE_VERSION_V8, MODULE_VERSION_V9, MODULE_VERSION_V10, Module, Opcode,
    V2_OPCODE_BASE, V3_OPCODE_BASE, V4_OPCODE_BASE, V5_OPCODE_BASE, V6_OPCODE_BASE, V8_OPCODE_BASE,
};

/// A verification failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// Unknown opcode byte at this pc.
    BadOpcode {
        pc: usize,
        byte: u8,
    },
    /// Instruction runs off the end of `code`.
    TruncatedInstruction {
        pc: usize,
    },
    /// Byte stream not fully covered by instruction boundaries.
    BadInstructionStream {
        pc: usize,
    },
    /// Jump target is outside the function body.
    JumpTargetOutOfRange {
        pc: usize,
        target: usize,
    },
    /// Jump target does not land on an instruction boundary.
    JumpTargetNotBoundary {
        pc: usize,
        target: usize,
    },
    /// A path reaches the end of `code` without `Return`.
    FallOffEnd {
        pc: usize,
    },
    /// An index (constant / function / global) is out of range.
    ConstIndexOutOfRange {
        pc: usize,
        index: u32,
    },
    FuncIndexOutOfRange {
        pc: usize,
        index: u16,
    },
    GlobalIndexOutOfRange {
        pc: usize,
        index: u16,
    },
    /// `Return` does not have exactly the return value on the stack.
    ReturnDepthWrong {
        pc: usize,
        depth: i64,
    },
    /// Operand stack underflows before an instruction.
    StackUnderflow {
        pc: usize,
        needed: i64,
        actual: i64,
    },
    /// `TupleNew`'s arity operand is 0 or 1 (0.1.0 A-T11, D1 — there is no
    /// one-tuple; the parser enforces `n ≥ 2` on literals, so this guards
    /// the forged-bytecode route).
    TupleArityBelowTwo {
        pc: usize,
        n: u16,
    },
    /// `ChanClose`'s `u8 payload_is_unit` operand is neither 0 nor 1
    /// (0.1.0 D-T07, D36 §1 / BYTECODE.md §5.24).
    ChanClosePayloadIsUnitInvalid {
        pc: usize,
        flag: u8,
    },
    /// `Select`'s `u16 n` arm-count operand is 0 (0.1.0 D-T07,
    /// BYTECODE.md §5.25 — there must be at least one `when` arm).
    SelectArmCountZero {
        pc: usize,
    },
    /// `Select`'s `u8 has_otherwise` operand is neither 0 nor 1 (0.1.0 D-T08,
    /// BYTECODE.md §5.25).
    SelectHasOtherwiseInvalid {
        pc: usize,
        flag: u8,
    },
    /// Two control-flow predecessors disagree on stack depth.
    StackDepthMismatch {
        pc: usize,
        expected: i64,
        actual: i64,
    },
    /// `StoreGlobal` writes a `mutable: false` global outside `__init__`.
    StoreToConstGlobal {
        pc: usize,
        func: usize,
        global: usize,
    },
    /// Constant pool contains duplicates.
    DuplicateConst {
        first: usize,
        second: usize,
    },
    /// `locals < params`.
    LocalsLessThanParams {
        func: usize,
    },
    /// Local slot operand out of range.
    LocalSlotOutOfRange {
        pc: usize,
        slot: u16,
        locals: u16,
    },
    /// A v2 instruction (opcode >= 0x80) appears in a version-1 module.
    V2OpcodeInV1Module {
        pc: usize,
        byte: u8,
    },
    /// A v3 instruction (opcode >= 0xB0) appears in a v1/v2 module
    /// (0.0.3 V02; the explicit gate — the 0.0.2 U07 lesson).
    V3OpcodeInV1V2Module {
        pc: usize,
        byte: u8,
    },
    /// A v4 instruction (opcode >= 0xC0) appears in a v1–v3 module
    /// (0.0.4 T05; the explicit gate).
    V4OpcodeInV1V2V3Module {
        pc: usize,
        byte: u8,
    },
    /// A v5 instruction (opcode >= 0xC8) appears in a v1–v4 module
    /// (0.0.5 T05; the explicit gate).
    V5OpcodeInV1V2V3V4Module {
        pc: usize,
        byte: u8,
    },
    /// A v6 instruction (opcode >= 0xCB) appears in a v1–v5 module
    /// (0.0.6 T06; the explicit gate).
    V6OpcodeInV1V2V3V4V5Module {
        pc: usize,
        byte: u8,
    },
    /// A v8 instruction (`PartialApply`, 0xCE) appears in a v1–v7
    /// module (0.0.8 T07; the explicit gate, U07 pattern).
    V8OpcodeInV1V2V3V4V5V6V7Module {
        pc: usize,
        byte: u8,
    },
    /// A v9 instruction (`NewMap`, 0xAF) appears in a v1–v8 module
    /// (0.0.11 T05; the explicit gate).
    V9OpcodeInV1V2V3V4V5V6V7V8Module {
        pc: usize,
        byte: u8,
    },
    /// A v10 instruction (the tuple group 0xA7–0xAA and — with boards B/D —
    /// `MapSet` 0xA6 / `MapSetGlobal` 0xAB / `ChanClose` 0xCF / `Select`
    /// 0xD0) appears in a v1–v9 module (0.1.0 A-T11; the explicit set gate —
    /// the 0xA6–0xAB block sits inside the v2 range, so the range rule
    /// cannot catch it, BYTECODE §8).
    V10OpcodeInV1V2V3V4V5V6V7V8V9Module {
        pc: usize,
        byte: u8,
    },
    /// `StructNew` names a struct id outside the `struct_defs` table.
    StructIndexOutOfRange {
        pc: usize,
        index: u16,
    },
    /// `EnumNew` names an enum id outside the `enum_defs` table, or a
    /// variant id outside that enum's variant list.
    EnumIndexOutOfRange {
        pc: usize,
        index: u16,
    },
    /// A function body contains no instructions at all, so it has no
    /// `Return` and falls off the end of the function (BYTECODE.md §8).
    ///
    /// Rejected here rather than left to the stack analysis: an empty body
    /// would leave it with an empty instruction table while it still starts
    /// a worklist at pc 0.
    EmptyFunctionBody {
        func: usize,
    },
    /// Entry function id out of range.
    BadEntry {
        entry: u32,
    },
}

impl std::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadOpcode { pc, byte } => {
                write!(f, "unknown opcode 0x{byte:02x} at pc {pc}")
            }
            Self::TruncatedInstruction { pc } => {
                write!(f, "instruction at pc {pc} runs past end of code")
            }
            Self::BadInstructionStream { pc } => {
                write!(
                    f,
                    "code bytes not covered by instruction boundaries at pc {pc}"
                )
            }
            Self::JumpTargetOutOfRange { pc, target } => {
                write!(f, "jump at pc {pc} targets {target}, outside function body")
            }
            Self::JumpTargetNotBoundary { pc, target } => {
                write!(
                    f,
                    "jump at pc {pc} targets {target}, not an instruction boundary"
                )
            }
            Self::FallOffEnd { pc } => {
                write!(
                    f,
                    "instruction at pc {pc} falls off the end of the function"
                )
            }
            Self::ConstIndexOutOfRange { pc, index } => {
                write!(
                    f,
                    "Const at pc {pc} references constant index {index}, out of range"
                )
            }
            Self::FuncIndexOutOfRange { pc, index } => {
                write!(
                    f,
                    "instruction at pc {pc} references function index {index}, out of range"
                )
            }
            Self::GlobalIndexOutOfRange { pc, index } => {
                write!(
                    f,
                    "global access at pc {pc} references index {index}, out of range"
                )
            }
            Self::ReturnDepthWrong { pc, depth } => {
                write!(f, "Return at pc {pc} expects stack depth 1, found {depth}")
            }
            Self::StackUnderflow { pc, needed, actual } => {
                write!(
                    f,
                    "stack underflow at pc {pc}: needs {needed}, has {actual}"
                )
            }
            Self::TupleArityBelowTwo { pc, n } => {
                write!(
                    f,
                    "TupleNew at pc {pc} has arity {n}, below the minimum 2 (there is no one-tuple)"
                )
            }
            Self::ChanClosePayloadIsUnitInvalid { pc, flag } => {
                write!(
                    f,
                    "ChanClose at pc {pc} has payload_is_unit {flag}, expected 0 or 1"
                )
            }
            Self::SelectArmCountZero { pc } => {
                write!(f, "Select at pc {pc} has 0 arms, minimum is 1")
            }
            Self::SelectHasOtherwiseInvalid { pc, flag } => {
                write!(
                    f,
                    "Select at pc {pc} has_otherwise operand is {flag}, expected 0 or 1"
                )
            }
            Self::StackDepthMismatch {
                pc,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "stack depth mismatch at pc {pc}: predecessor expects {expected}, got {actual}"
                )
            }
            Self::StoreToConstGlobal { pc, func, global } => {
                write!(
                    f,
                    "StoreGlobal at pc {pc} in function {func} writes const global {global}"
                )
            }
            Self::DuplicateConst { first, second } => {
                write!(
                    f,
                    "constant pool entries {first} and {second} are duplicates"
                )
            }
            Self::LocalsLessThanParams { func } => {
                write!(f, "function {func}: locals < params")
            }
            Self::LocalSlotOutOfRange { pc, slot, locals } => {
                write!(
                    f,
                    "local slot {slot} at pc {pc} out of range (locals = {locals})"
                )
            }
            Self::V2OpcodeInV1Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v2, module is v1"
                )
            }
            Self::V3OpcodeInV1V2Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v3, module is v1/v2"
                )
            }
            Self::V4OpcodeInV1V2V3Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v4, module is v1/v2/v3"
                )
            }
            Self::V5OpcodeInV1V2V3V4Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v5, module is v1/v2/v3/v4"
                )
            }
            Self::V6OpcodeInV1V2V3V4V5Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v6, module is v1/v2/v3/v4/v5"
                )
            }
            Self::V8OpcodeInV1V2V3V4V5V6V7Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v8, module is v1/v2/v3/v4/v5/v6/v7"
                )
            }
            Self::V9OpcodeInV1V2V3V4V5V6V7V8Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v9, module is v1/v2/v3/v4/v5/v6/v7/v8"
                )
            }
            Self::V10OpcodeInV1V2V3V4V5V6V7V8V9Module { pc, byte } => {
                write!(
                    f,
                    "opcode 0x{byte:02x} at pc {pc} requires bytecode v10, module is v1–v9"
                )
            }
            Self::StructIndexOutOfRange { pc, index } => {
                write!(
                    f,
                    "StructNew at pc {pc} references struct id {index}, out of range"
                )
            }
            Self::EnumIndexOutOfRange { pc, index } => {
                write!(
                    f,
                    "EnumNew at pc {pc} references enum/variant id {index}, out of range"
                )
            }
            Self::EmptyFunctionBody { func } => {
                write!(f, "function {func} has an empty body: no Return")
            }
            Self::BadEntry { entry } => write!(f, "entry function id {entry} out of range"),
        }
    }
}

impl std::error::Error for VerifyError {}

/// One decoded instruction.
#[derive(Debug, Clone, Copy)]
pub struct Decoded {
    pub pc: usize,
    pub opcode: Opcode,
    pub len: usize,
}

fn u8_at(code: &[u8], pc: usize) -> Result<u8, VerifyError> {
    code.get(pc + 1)
        .copied()
        .ok_or(VerifyError::TruncatedInstruction { pc })
}

fn u16_at(code: &[u8], pc: usize) -> Result<u16, VerifyError> {
    if pc + 2 > code.len() {
        return Err(VerifyError::TruncatedInstruction { pc });
    }
    Ok(u16::from_le_bytes([code[pc], code[pc + 1]]))
}

fn u32_at(code: &[u8], pc: usize) -> Result<u32, VerifyError> {
    if pc + 4 > code.len() {
        return Err(VerifyError::TruncatedInstruction { pc });
    }
    Ok(u32::from_le_bytes([
        code[pc],
        code[pc + 1],
        code[pc + 2],
        code[pc + 3],
    ]))
}

/// Resolve the `EnumNew` at `d` against `module.enum_defs`, returning its
/// variant's payload count.
///
/// Both the structural walk (`walk_function`) and the stack-effect pass call
/// this one check, so a forged enum/variant id can never be reported with a
/// different `index` depending on which pass notices it first.
fn enum_new_payload_count(code: &[u8], d: &Decoded, module: &Module) -> Result<i64, VerifyError> {
    let enum_id = u16_at(code, d.pc + 1)?;
    let variant_idx = u16_at(code, d.pc + 3)?;
    let enum_def =
        module
            .enum_defs
            .get(enum_id as usize)
            .ok_or(VerifyError::EnumIndexOutOfRange {
                pc: d.pc,
                index: enum_id,
            })?;
    let variant =
        enum_def
            .variants
            .get(variant_idx as usize)
            .ok_or(VerifyError::EnumIndexOutOfRange {
                pc: d.pc,
                index: variant_idx,
            })?;
    Ok(variant.payload_types.len() as i64)
}

/// Decode the instruction starting at `pc`.
pub fn decode(code: &[u8], pc: usize) -> Result<Decoded, VerifyError> {
    let byte = *code
        .get(pc)
        .ok_or(VerifyError::TruncatedInstruction { pc })?;
    let opcode = Opcode::from_byte(byte).ok_or(VerifyError::BadOpcode { pc, byte })?;
    let len = opcode.instr_len();
    if pc + len > code.len() {
        return Err(VerifyError::TruncatedInstruction { pc });
    }
    Ok(Decoded { pc, opcode, len })
}

/// Operand accessors.
pub fn const_index(code: &[u8], d: &Decoded) -> Result<u32, VerifyError> {
    u32_at(code, d.pc + 1)
}
pub fn func_index(code: &[u8], d: &Decoded) -> Result<u16, VerifyError> {
    u16_at(code, d.pc + 1)
}
pub fn slot_index(code: &[u8], d: &Decoded) -> Result<u16, VerifyError> {
    u16_at(code, d.pc + 1)
}
/// The `u16` operand of an instruction whose number names no table slot —
/// `TupleNew`'s arity, for example (0.1.0 A-T11, BYTECODE.md §5.21), or
/// `Select`'s arm count (D-T07). The reader is the same width as the index
/// readers above; the name states what the number means at the use site.
pub fn u16_operand(code: &[u8], d: &Decoded) -> Result<u16, VerifyError> {
    u16_at(code, d.pc + 1)
}
pub fn global_index(code: &[u8], d: &Decoded) -> Result<u16, VerifyError> {
    u16_at(code, d.pc + 1)
}
pub fn jump_target(code: &[u8], d: &Decoded) -> Result<usize, VerifyError> {
    Ok(u16_at(code, d.pc + 1)? as usize)
}
pub fn call_value_argc(code: &[u8], d: &Decoded) -> Result<u8, VerifyError> {
    u8_at(code, d.pc)
}

/// The `u8 k` operand of `PartialApply` — the number of arguments applied
/// at the partial-application site (0.0.8 T07, BYTECODE.md §5.18).
pub fn partial_apply_k(code: &[u8], d: &Decoded) -> Result<u8, VerifyError> {
    u8_at(code, d.pc)
}

/// Jump targets of an instruction (absolute byte offsets).
pub fn jump_targets(code: &[u8], d: &Decoded) -> Result<Vec<usize>, VerifyError> {
    match d.opcode {
        Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfTrue => Ok(vec![jump_target(code, d)?]),
        _ => Ok(vec![]),
    }
}

/// The sequential fall-through successor, if any.
pub fn fallthrough(d: &Decoded, code_len: usize) -> Option<usize> {
    match d.opcode {
        Opcode::Jump | Opcode::Return => None,
        _ => {
            let next = d.pc + d.len;
            (next < code_len).then_some(next)
        }
    }
}

/// Static stack effect of an instruction: `(delta, min_depth_before)`.
///
/// `Call` needs the callee's `params` and `StructNew` the struct table's
/// field count to compute its effect, hence the module. Corresponds to the
/// table in BYTECODE.md §5.
pub fn stack_effect(code: &[u8], d: &Decoded, module: &Module) -> Result<(i64, i64), VerifyError> {
    Ok(match d.opcode {
        Opcode::Const
        | Opcode::True
        | Opcode::False
        | Opcode::Unit
        | Opcode::LoadLocal
        | Opcode::LoadGlobal
        | Opcode::LoadFunc => (1, 0),
        Opcode::Pop => (-1, 1),
        Opcode::Dup => (1, 1),
        Opcode::StoreLocal | Opcode::StoreGlobal => (-1, 1),
        Opcode::IAdd
        | Opcode::ISub
        | Opcode::IMul
        | Opcode::IDiv
        | Opcode::IMod
        | Opcode::FAdd
        | Opcode::FSub
        | Opcode::FMul
        | Opcode::FDiv
        | Opcode::Eq
        | Opcode::Ne
        | Opcode::Lt
        | Opcode::Gt
        | Opcode::Le
        | Opcode::Ge => (-1, 2),
        Opcode::Not | Opcode::NegI | Opcode::NegF => (0, 1),
        // 0.0.2 U07: box / ref (BYTECODE.md §5.9).
        // `AllocBox` is `v → b`: the value is consumed and replaced by the
        // box, so its net effect is 0 — not +1 as the §8 draft table said.
        Opcode::AllocBox => (0, 1),       // v → b
        Opcode::DerefBox => (1, 1),       // b → b v
        Opcode::StoreDerefBox => (-2, 2), // b v →
        Opcode::MakeRefLocal => (1, 0),   // → ref
        // 0.0.2 U07: move / clone (BYTECODE.md §5.10).
        Opcode::DupDeep => (1, 1),     // v → v v
        Opcode::MoveLocal => (1, 0),   // → v
        Opcode::CloneLocal => (1, 0),  // → v
        Opcode::CloneGlobal => (1, 0), // → v
        // 0.0.2 U07: Result / error handling (BYTECODE.md §5.11).
        Opcode::PackOk => (0, 1),    // v → ok(v)
        Opcode::PackErr => (0, 1),   // v → err(e)
        Opcode::IsErr => (0, 1),     // r → bool
        Opcode::UnwrapOk => (0, 1),  // r → v
        Opcode::UnwrapErr => (0, 1), // r → e
        // 0.0.2 U13: ToStr pops a scalar and pushes a fresh string (Δ0, min 1).
        Opcode::ToStr => (0, 1),
        Opcode::Jump => (0, 0),
        Opcode::JumpIfFalse | Opcode::JumpIfTrue => (-1, 1),
        Opcode::Call => {
            let t = func_index(code, d)? as usize;
            let callee = module
                .functions
                .get(t)
                .ok_or(VerifyError::FuncIndexOutOfRange {
                    pc: d.pc,
                    index: t as u16,
                })?;
            let p = callee.params as i64;
            (1 - p, p)
        }
        Opcode::CallValue => {
            let argc = call_value_argc(code, d)? as i64;
            (-argc, argc + 1)
        }
        // 0.0.8 T07 (BYTECODE.md §5.18): `PartialApply` pops the function
        // value and its `k` applied arguments, pushes the captured function
        // value — the same shape as `CallValue` with the operand as count.
        Opcode::PartialApply => {
            let k = partial_apply_k(code, d)? as i64;
            (-k, k + 1)
        }
        Opcode::BindMatch => (0, 1),
        Opcode::Return => (0, 1), // treated as path termination; depth equality is checked separately in the analysis
        // 0.0.3 V02: structs (BYTECODE v3). `StructNew`'s field count comes
        // from the `struct_defs` table (static — the count is the table
        // entry). `GetField` pops the struct and pushes the field copy (Δ0,
        // min 1); `SetField*` pop the value only — the field offset is an
        // operand, not a stack item (PLAN §5.1's `v →`).
        Opcode::StructNew => {
            let id = slot_index(code, d)?;
            let n = module
                .struct_defs
                .get(id as usize)
                .ok_or(VerifyError::StructIndexOutOfRange {
                    pc: d.pc,
                    index: id,
                })?
                .field_types
                .len() as i64;
            (1 - n, n)
        }
        Opcode::EnumNew => {
            let n = enum_new_payload_count(code, d, module)?;
            (1 - n, n)
        }
        Opcode::EnumIs => (0, 1),      // e -> bool (consumes)
        Opcode::EnumPayload => (0, 1), // e -> p (consumes)
        Opcode::GetField => (0, 1),    // s → v
        Opcode::SetFieldLocal | Opcode::SetFieldGlobal => (-1, 1), // v →
        // 0.0.3 V03: arrays (BYTECODE v3). `ArrNew`'s element count is the
        // operand (static — no abstract interpretation); `ArrLen`/`ArrGet`
        // keep the array and push a value (Δ+1, min 1); `ArrSet*` pop the
        // value and the index (Δ−2, min 2).
        Opcode::ArrNew => {
            let n = slot_index(code, d)? as i64;
            (1 - n, n)
        }
        Opcode::ArrLen => (1, 1), // a → a int (peek)
        // As-built (the V02 `GetField` erratum shape): `ArrGet` **pops** the
        // index and the array and pushes the element copy (`a i → v`,
        // Δ−1, min 2) — PLAN §5.1/§5.2's peek form (`a i → a v`, "+1 min 1")
        // leaves the array stranded under the element with no
        // remove-below-top instruction, and `a[i][j]` chains + the V04
        // for-desugar require the pop.
        Opcode::ArrGet => (-1, 2),
        Opcode::ArrSetLocal | Opcode::ArrSetGlobal => (-2, 2), // v i →
        // 0.1.0 B-T05/B-T06: map write (0xA6; §5.20). Pop `v` (top), `k`,
        // `m`; upsert and push the map back — `m k v → m` (Δ−2, min 3).
        Opcode::MapSet => (-2, 3),
        // 0.1.0 board B: the global in-place upsert (0xAB). Pop `v`, `k`;
        // no map is pushed back — `k v →` (Δ−2, min 2).
        Opcode::MapSetGlobal => (-2, 2),
        // 0.0.11 T05: map (bytecode 0xAF, v9). `NewMap` pops 2n values
        // (keys/values in source order) and pushes one map (Δ 1-2n, min 2n).
        Opcode::NewMap => {
            let n = slot_index(code, d)? as i64;
            (1 - 2 * n, 2 * n)
        }
        // 0.1.0 A-T11: tuples (bytecode v10, 0xA7–0xAA; §5.21–§5.23).
        // `TupleNew` pops the n elements and pushes the tuple (Δ 1-n, min n);
        // the `n ≥ 2` arity check is the walk pass's job (D1 — there is no
        // one-tuple). `TupleGet` pops the runtime index and the tuple and
        // pushes the element copy (`t i → v`, Δ−1, min 2 — the index is a
        // runtime stack value, not an operand, so verify can only check the
        // shape; the 0 ≤ i < n range check is the VM's). `TupleIs` is the
        // identity slot (`t → t`, Δ0, min 1). `TuplePayload` pops the tuple
        // and pushes element `index` (`t → v`, Δ0, min 1).
        Opcode::TupleNew => {
            let n = slot_index(code, d)? as i64;
            (1 - n, n)
        }
        Opcode::TupleGet => (-1, 2),
        Opcode::TupleIs => (0, 1),
        Opcode::TuplePayload => (0, 1),
        // 0.0.3 V04: range (BYTECODE v3, 0xB9–0xBB). `MakeRange` pops the two
        // int bounds and pushes the Range (start end → r, Δ−1, min 2);
        // `RangeStart`/`RangeEnd` are peek-shaped like `ArrLen` (r → r int,
        // Δ+1, min 1) — they read the bounds once, before the `for` loop, and
        // leave the Range on the stack for the `Pop` the desugar emits.
        Opcode::MakeRange => (-1, 2),
        Opcode::RangeStart | Opcode::RangeEnd => (1, 1), // r → r int (peek)
        // 0.0.4 T05: async (BYTECODE v4, 0xC0–0xC3).
        // `AsyncStart` (the head of an `async func` body) packages the frame's
        // parameters into a not-yet-started coroutine frame and returns it,
        // leaving the body to be driven later by `Await`; inside the body the
        // net operand effect is 0, so the body is verified as a fresh call.
        Opcode::AsyncStart => (0, 0),
        // `Suspend` yields `Pending` to a driver. Unreachable from any verified
        // 0.0.4 T05 program (no suspension source yet); its effect is fixed by
        // the T06 executor / T07 channels.
        Opcode::Suspend => (0, 0),
        // `Await` (and `Poll`, which drives a future to completion in T05):
        // pop the Future, push the unwrapped payload `F → T` (Δ0, min 1).
        Opcode::Poll | Opcode::Await => (0, 1),
        // 0.0.4 T07: channels (BYTECODE v4, 0xC4–0xC7).
        // `ChannelNew`: cap → ch (Δ0, min 1).
        Opcode::ChannelNew => (0, 1),
        // `ChannelSend`: ch v → unit (Δ-1, min 2). May suspend.
        Opcode::ChannelSend => (-1, 2),
        // `ChannelRecv`: ch → v (Δ0, min 1). May suspend.
        Opcode::ChannelRecv => (0, 1),
        // `ChannelSplit`: ch → ch2 (Δ0, min 1).
        Opcode::ChannelSplit => (0, 1),
        // 0.1.0 D-T07: channel close / select (v10, 0xCF–0xD0; §5.24–§5.25).
        // `ChanClose`: ch → unit (Δ0, min 1); its u8 operand is a static
        // discriminant and does not affect the stack shape.
        Opcode::ChanClose => (0, 1),
        // `Select`: ch₁…chₙ → tag (Δ 1 - n, min n), with `n ≥ 1` enforced
        // by the operand pass so `1 - n` can never be positive.
        Opcode::Select => {
            let n = u16_operand(code, d)? as i64;
            (1 - n, n)
        }
        // 0.0.5 T05: pointers (BYTECODE v5, 0xC8–0xCA).
        // `AddrOf`: → ptr (Δ+1, min 0).
        Opcode::AddrOf => (1, 0),
        // `LoadPtr`: ptr → v (Δ0, min 1).
        Opcode::LoadPtr => (0, 1),
        // `StorePtr`: v ptr → (Δ−2, min 2) — pops the value and the pointer.
        Opcode::StorePtr => (-2, 2),
    })
}

/// Walk every instruction in `code` (structural decode from 0).
///
/// Returns the list of decoded instructions. Fails on an empty body, bad
/// opcodes, truncation, trailing garbage, or a jump target that is out of
/// range / not on an instruction boundary. Also validates operand
/// index ranges and local slot bounds.
fn walk_function(
    func: &Func,
    func_idx: usize,
    module: &Module,
    allow_const_global_store: bool,
) -> Result<Vec<Decoded>, VerifyError> {
    if func.locals < func.params {
        return Err(VerifyError::LocalsLessThanParams { func: func_idx });
    }
    let code = &func.code;
    if code.is_empty() {
        return Err(VerifyError::EmptyFunctionBody { func: func_idx });
    }
    let mut at = Vec::new();
    let mut boundaries = Vec::new();
    let mut pc = 0;
    while pc < code.len() {
        let d = decode(code, pc)?;
        boundaries.push(pc);
        at.push(d);
        pc += d.len;
    }
    if pc != code.len() {
        return Err(VerifyError::BadInstructionStream { pc });
    }
    let is_boundary = |t: usize| boundaries.binary_search(&t).is_ok();

    // Version gates (0.0.2 U07 pattern, 0.1.0 A-T11 generalized): one table,
    // checked per instruction in ascending version order. A gate either owns a
    // contiguous block at or above a base byte (the v2–v8 layout,
    // BYTECODE.md §4.2) or an explicit set the range rule cannot express — the
    // v10 tuple block 0xA7–0xAA sits **inside** the v2 range 0x80–0xAF
    // (BYTECODE.md §8 checklist). An explicit comparison, not something that
    // holds "naturally" (the 0.0.2 U07 lesson); v7 added no opcodes, so it has
    // no entry. The error constructors stay as the public `VerifyError`
    // variants; the table only drives the checks.
    enum VersionGate {
        // Every opcode at or above this byte.
        From(u8),
        // Explicit members, for a content-driven bump whose opcodes sit
        // inside an earlier gate's range.
        Only(&'static [Opcode]),
    }
    // The v10 block, mirroring `codegen::is_v10_trigger` (A-T15). Boards B/D
    // own `MapSet` / `MapSetGlobal` / `ChanClose` / `Select`: `MapSet` (0xA6)
    // and `MapSetGlobal` (0xAB) landed with B-T05; `ChanClose` (0xCF) /
    // `Select` (0xD0) sit above `V8_OPCODE_BASE` (0xCE), where no base byte
    // separates them from v8's `PartialApply`, so they join the list with
    // D-T07 instead of getting a range gate.
    const V10_OPCODES: [Opcode; 8] = [
        Opcode::MapSet,
        Opcode::MapSetGlobal,
        Opcode::TupleNew,
        Opcode::TupleGet,
        Opcode::TupleIs,
        Opcode::TuplePayload,
        Opcode::ChanClose,
        Opcode::Select,
    ];
    // The fn-pointer tuple trips clippy's type-complexity lint; the shape is
    // intentional (one entry per gated version), so the lint is allowed here
    // rather than the table being restructured.
    #[allow(clippy::type_complexity)]
    const VERSION_GATES: [(u16, VersionGate, fn(usize, u8) -> VerifyError); 8] = [
        (2, VersionGate::From(V2_OPCODE_BASE), |pc, byte| {
            VerifyError::V2OpcodeInV1Module { pc, byte }
        }),
        (3, VersionGate::From(V3_OPCODE_BASE), |pc, byte| {
            VerifyError::V3OpcodeInV1V2Module { pc, byte }
        }),
        (4, VersionGate::From(V4_OPCODE_BASE), |pc, byte| {
            VerifyError::V4OpcodeInV1V2V3Module { pc, byte }
        }),
        (5, VersionGate::From(V5_OPCODE_BASE), |pc, byte| {
            VerifyError::V5OpcodeInV1V2V3V4Module { pc, byte }
        }),
        (6, VersionGate::From(V6_OPCODE_BASE), |pc, byte| {
            VerifyError::V6OpcodeInV1V2V3V4V5Module { pc, byte }
        }),
        (
            MODULE_VERSION_V8,
            VersionGate::From(V8_OPCODE_BASE),
            |pc, byte| VerifyError::V8OpcodeInV1V2V3V4V5V6V7Module { pc, byte },
        ),
        (
            MODULE_VERSION_V9,
            VersionGate::Only(&[Opcode::NewMap]),
            |pc, byte| VerifyError::V9OpcodeInV1V2V3V4V5V6V7V8Module { pc, byte },
        ),
        (
            MODULE_VERSION_V10,
            VersionGate::Only(&V10_OPCODES),
            |pc, byte| VerifyError::V10OpcodeInV1V2V3V4V5V6V7V8V9Module { pc, byte },
        ),
    ];

    for d in &at {
        for (min_version, gate, err) in VERSION_GATES {
            if module.version >= min_version {
                continue;
            }
            let gated = match gate {
                VersionGate::From(base) => (d.opcode as u8) >= base,
                VersionGate::Only(members) => members.contains(&d.opcode),
            };
            if gated {
                return Err(err(d.pc, d.opcode as u8));
            }
        }
        match d.opcode {
            // 0.0.3 V02: `StructNew`'s struct id must index the
            // `struct_defs` table; the field count is cross-checked via the
            // operand-derived stack effect.
            Opcode::StructNew => {
                let id = slot_index(code, d)?;
                if id as usize >= module.struct_defs.len() {
                    return Err(VerifyError::StructIndexOutOfRange {
                        pc: d.pc,
                        index: id,
                    });
                }
            }
            Opcode::EnumNew => {
                // Structural cross-check: the id/variant must index enum_defs.
                // The stack-effect pass reuses the same helper below.
                enum_new_payload_count(code, d, module)?;
            }
            Opcode::TupleNew => {
                // D1 (there is no one-tuple): the arity operand must be ≥ 2.
                // The parser enforces this on literals; this guards the
                // forged-bytecode route (BYTECODE §5.21). The check lives in
                // the operand pass because it is about the operand, not the
                // runtime stack (the stack-effect pass independently checks
                // the `min n` depth).
                let n = u16_operand(code, d)?;
                if n < 2 {
                    return Err(VerifyError::TupleArityBelowTwo { pc: d.pc, n });
                }
            }
            Opcode::ChanClose => {
                // D36 §1 / BYTECODE §5.24: the static `payload_is_unit`
                // discriminant is a boolean encoded as 0 or 1.
                let flag = u8_at(code, d.pc)?;
                if flag > 1 {
                    return Err(VerifyError::ChanClosePayloadIsUnitInvalid { pc: d.pc, flag });
                }
            }
            Opcode::Select => {
                // BYTECODE §5.25: `select {}` is a parse error, so forged
                // bytecode must not slip through with `n = 0`. The stack-
                // effect pass independently checks the `min n` depth.
                let n = u16_operand(code, d)?;
                if n == 0 {
                    return Err(VerifyError::SelectArmCountZero { pc: d.pc });
                }
                // D-T08 added `u8 has_otherwise` (0/1) after `u16 n` so the VM
                // distinguishes `otherwise` (`-1`) from suspension.
                let flag = code
                    .get(d.pc + 3)
                    .copied()
                    .ok_or(VerifyError::TruncatedInstruction { pc: d.pc })?;
                if flag > 1 {
                    return Err(VerifyError::SelectHasOtherwiseInvalid { pc: d.pc, flag });
                }
            }
            Opcode::Const => {
                let idx = const_index(code, d)?;
                if idx as usize >= module.constants.len() {
                    return Err(VerifyError::ConstIndexOutOfRange {
                        pc: d.pc,
                        index: idx,
                    });
                }
            }
            Opcode::Call | Opcode::LoadFunc => {
                let idx = func_index(code, d)?;
                if idx as usize >= module.functions.len() {
                    return Err(VerifyError::FuncIndexOutOfRange {
                        pc: d.pc,
                        index: idx,
                    });
                }
            }
            Opcode::LoadGlobal | Opcode::StoreGlobal => {
                let idx = global_index(code, d)?;
                let g =
                    module
                        .globals
                        .get(idx as usize)
                        .ok_or(VerifyError::GlobalIndexOutOfRange {
                            pc: d.pc,
                            index: idx,
                        })?;
                if d.opcode == Opcode::StoreGlobal && !g.mutable && !allow_const_global_store {
                    return Err(VerifyError::StoreToConstGlobal {
                        pc: d.pc,
                        func: func_idx,
                        global: idx as usize,
                    });
                }
            }
            // 0.0.2 U07: `CloneGlobal` is a read, so only the index range is
            // checked (BYTECODE.md §5.10). `ArrSetGlobal` (0.0.3 V03) and
            // `MapSetGlobal` (0.1.0 B-T05) write into the global's container,
            // which does not rebind it — so like `SetFieldGlobal` they skip the
            // `mutable` gate and only the index range is checked.
            Opcode::CloneGlobal | Opcode::ArrSetGlobal | Opcode::MapSetGlobal => {
                let idx = global_index(code, d)?;
                if idx as usize >= module.globals.len() {
                    return Err(VerifyError::GlobalIndexOutOfRange {
                        pc: d.pc,
                        index: idx,
                    });
                }
            }
            Opcode::LoadLocal
            | Opcode::StoreLocal
            | Opcode::BindMatch
            | Opcode::MakeRefLocal
            | Opcode::MoveLocal
            | Opcode::CloneLocal
            | Opcode::ArrSetLocal
            | Opcode::AddrOf => {
                let place = slot_index(code, d)?;
                let global = place & 0x8000 != 0;
                let id = place & 0x7FFF;
                if global {
                    if id as usize >= module.globals.len() {
                        return Err(VerifyError::GlobalIndexOutOfRange {
                            pc: d.pc,
                            index: id,
                        });
                    }
                } else if id as usize >= func.locals as usize {
                    return Err(VerifyError::LocalSlotOutOfRange {
                        pc: d.pc,
                        slot: id,
                        locals: func.locals,
                    });
                }
            }
            Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfTrue => {
                let target = jump_target(code, d)?;
                if target >= code.len() {
                    return Err(VerifyError::JumpTargetOutOfRange { pc: d.pc, target });
                }
                if !is_boundary(target) {
                    return Err(VerifyError::JumpTargetNotBoundary { pc: d.pc, target });
                }
            }
            _ => {}
        }
        // Rule 3 (structural part): only `Return` and `Jump` may end the
        // stream — anything else would fall off the end of the function.
        if d.pc + d.len == code.len() {
            match d.opcode {
                Opcode::Return | Opcode::Jump => {}
                _ => return Err(VerifyError::FallOffEnd { pc: d.pc }),
            }
        }
    }
    Ok(at)
}

/// Verify a whole module. Runs all rules in BYTECODE.md §8.
pub fn verify(module: &Module) -> Result<(), VerifyError> {
    // Rule 6: constant pool has no duplicates.
    for i in 0..module.constants.len() {
        for j in (i + 1)..module.constants.len() {
            if module.constants[i] == module.constants[j] {
                return Err(VerifyError::DuplicateConst {
                    first: i,
                    second: j,
                });
            }
        }
    }

    if module.entry.0 as usize >= module.functions.len() {
        return Err(VerifyError::BadEntry {
            entry: module.entry.0,
        });
    }

    // `__init__` is identified by its well-known name.
    let entry_name = function_name(module, module.entry);
    let entry_is_init = entry_name == Some("__init__");

    for (i, func) in module.functions.iter().enumerate() {
        let allow = i == module.entry.0 as usize && entry_is_init;
        let at = walk_function(func, i, module, allow)?;
        crate::stack_analysis::analyze(func, module, &at)?;
    }
    Ok(())
}

/// Resolve a function's display name through the constant pool.
fn function_name(module: &Module, id: FuncId) -> Option<&str> {
    let func = module.functions.get(id.0 as usize)?;
    match module.constants.get(func.name.0 as usize) {
        Some(Const::Str(s)) => Some(s),
        _ => None,
    }
}
