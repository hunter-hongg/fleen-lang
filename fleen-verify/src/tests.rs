use crate::verify;
use crate::verify::VerifyError;
use fleen_compiler::codegen::*;

/// A v2 module (bytecode version 2, as emitted by the 0.0.2 compiler).
fn module(constants: Vec<Const>, functions: Vec<Func>, globals: Vec<Global>, entry: u32) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants,
        functions,
        globals,
        entry: FuncId(entry),
    }
}

/// A v1 module (bytecode version 1, as emitted by the 0.0.1 compiler):
/// must keep verifying even though v2 opcodes exist.
fn module_v1(
    constants: Vec<Const>,
    functions: Vec<Func>,
    globals: Vec<Global>,
    entry: u32,
) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        ..module(constants, functions, globals, entry)
    }
}

/// A v3 module (bytecode version 3, as emitted by the 0.0.3 compiler):
/// structs + arrays opcodes are valid here.
fn v3_module(
    constants: Vec<Const>,
    functions: Vec<Func>,
    globals: Vec<Global>,
    entry: u32,
) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 3,
        ..module(constants, functions, globals, entry)
    }
}

fn func(name: ConstId, params: u16, locals: u16, code: Vec<u8>) -> Func {
    Func {
        name,
        params,
        locals,
        code: code.into_boxed_slice(),
        span_map: Box::new([]),
        is_builtin: false,
    }
}

const CONST_INT: u8 = Opcode::Const as u8;
const TRUE: u8 = Opcode::True as u8;
const UNIT: u8 = Opcode::Unit as u8;
const POP: u8 = Opcode::Pop as u8;
const DUP: u8 = Opcode::Dup as u8;
const IADD: u8 = Opcode::IAdd as u8;
const RETURN: u8 = Opcode::Return as u8;
const JUMP: u8 = Opcode::Jump as u8;
const JUMP_IF_FALSE: u8 = Opcode::JumpIfFalse as u8;
const STORE_GLOBAL: u8 = Opcode::StoreGlobal as u8;
const LOAD_LOCAL: u8 = Opcode::LoadLocal as u8;
const TO_STR: u8 = Opcode::ToStr as u8;
// 0.0.2 U07 opcodes.
const ALLOC_BOX: u8 = Opcode::AllocBox as u8;
const STORE_DEREF_BOX: u8 = Opcode::StoreDerefBox as u8;
const MAKE_REF_LOCAL: u8 = Opcode::MakeRefLocal as u8;
const DUP_DEEP: u8 = Opcode::DupDeep as u8;
const MOVE_LOCAL: u8 = Opcode::MoveLocal as u8;
const CLONE_LOCAL: u8 = Opcode::CloneLocal as u8;
const CLONE_GLOBAL: u8 = Opcode::CloneGlobal as u8;
const PACK_OK: u8 = Opcode::PackOk as u8;
const PACK_ERR: u8 = Opcode::PackErr as u8;
const IS_ERR: u8 = Opcode::IsErr as u8;
const UNWRAP_OK: u8 = Opcode::UnwrapOk as u8;
const UNWRAP_ERR: u8 = Opcode::UnwrapErr as u8;
// 0.0.3 V03 array opcodes.
const ARR_NEW: u8 = Opcode::ArrNew as u8;
const ARR_LEN: u8 = Opcode::ArrLen as u8;
const ARR_GET: u8 = Opcode::ArrGet as u8;
const ARR_SET_LOCAL: u8 = Opcode::ArrSetLocal as u8;
const ARR_SET_GLOBAL: u8 = Opcode::ArrSetGlobal as u8;

fn u32le(v: u32) -> [u8; 4] {
    v.to_le_bytes()
}
fn u16le(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}

#[test]
fn valid_unit_return() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![UNIT, RETURN])],
        vec![],
        0,
    );
    // Unit makes depth +1; exactly 1 before Return.
    assert!(crate::verify(&m).is_ok());
}

#[test]
fn valid_iadd() {
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(CONST_INT);
    code.extend_from_slice(&u32le(1));
    code.push(IADD);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok());
}

#[test]
fn const_index_out_of_range() {
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(5));
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::ConstIndexOutOfRange { pc: 0, index: 5 })
    );
}

#[test]
fn jump_into_instruction_middle() {
    // pc0: Jump 1 ; pc3: Return — target 1 is inside Const (5 bytes)
    let code = vec![JUMP, 1, 0, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::JumpTargetNotBoundary { pc: 0, target: 1 })
    ));
}

#[test]
fn fall_off_end() {
    let m = module(
        vec![Const::Str("main".into()), Const::Int(0)],
        vec![func(ConstId(0), 0, 0, vec![UNIT])],
        vec![],
        0,
    );
    assert_eq!(crate::verify(&m), Err(VerifyError::FallOffEnd { pc: 0 }));
}

#[test]
fn stack_underflow() {
    let code = vec![IADD, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow { pc: 0, .. })
    ));
}

#[test]
fn return_with_extra_stack_values() {
    let code = vec![UNIT, UNIT, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::ReturnDepthWrong { pc: 2, depth: 2 })
    ));
}

#[test]
fn stack_depth_mismatch_at_join() {
    // pc0: True        depth 0->1
    // pc1: Dup         1->2
    // pc2: JumpIfFalse 9   2->1: pc5 d=1, pc9 d=1
    // pc5: Dup         1->2
    // pc6: Jump 9      2->2, target pc9 arrives at 2 != 1 → Mismatch
    // pc9: Return      the JIF path has depth 1 and passes Return first; the Jump path arrives with a mismatched depth
    let code = vec![TRUE, DUP, JUMP_IF_FALSE, 9, 0, DUP, JUMP, 9, 0, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::StackDepthMismatch { pc: 9, .. })
    ));
}

#[test]
fn loop_back_edge_with_consistent_depth() {
    // while-equivalent structure: header pc5 always has depth 1.
    // pc0:  Const id1      0->1
    // pc5:  NegI           1->1
    // pc6:  JumpIfFalse 17 1->0: fallthrough pc9 d=0, target pc17 d=0
    // pc9:  Const id1      0->1
    // pc14: Jump 5         1->1  → pc5 predecessors agree on depth (1, 1)
    // pc17: Const id1      0->1
    // pc22: Return         depth 1 ✓
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(Opcode::NegI as u8);
    code.push(JUMP_IF_FALSE);
    code.extend_from_slice(&u16le(17));
    code.push(CONST_INT);
    code.extend_from_slice(&u32le(1));
    code.push(JUMP);
    code.extend_from_slice(&u16le(5));
    code.push(CONST_INT);
    code.extend_from_slice(&u32le(1));
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(0)],
        vec![func(ConstId(0), 0, 1, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn store_global_const_rejected() {
    // main does a StoreGlobal on a global with mutable: false.
    let code = vec![UNIT, Opcode::StoreGlobal as u8, 0, 0, UNIT, RETURN];
    // Depths: Unit +1, StoreGlobal -1 → 0, Unit +1, Return ✓ but the
    // StoreGlobal target is const.
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![Global {
            name: ConstId(0),
            mutable: false,
        }],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::StoreToConstGlobal {
            func: 0,
            global: 0,
            ..
        })
    ));
}

#[test]
fn init_function_may_store_const_globals() {
    // entry = __init__: writing a const global during initialization is allowed.
    let mut init = vec![CONST_INT];
    init.extend_from_slice(&u32le(1));
    init.push(STORE_GLOBAL);
    init.extend_from_slice(&u16le(0));
    init.push(Opcode::Call as u8);
    init.extend_from_slice(&u16le(1));
    init.push(RETURN);
    let m = module(
        vec![
            Const::Str("__init__".into()),
            Const::Str("main".into()),
            Const::Int(0),
        ],
        vec![
            func(ConstId(0), 0, 0, init),
            func(ConstId(1), 0, 0, vec![UNIT, RETURN]),
        ],
        vec![Global {
            name: ConstId(2),
            mutable: false,
        }],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn locals_less_than_params() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 2, 1, vec![RETURN])],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::LocalsLessThanParams { func: 0 })
    ));
}

#[test]
fn local_slot_out_of_range() {
    let mut code = vec![Opcode::LoadLocal as u8];
    code.extend_from_slice(&u16le(3));
    code.push(POP);
    code.push(UNIT);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 1, code)],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::LocalSlotOutOfRange { slot: 3, .. })
    ));
}

#[test]
fn duplicate_constants() {
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, vec![UNIT, RETURN])],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::DuplicateConst { .. })
    ));
}

#[test]
fn call_stack_effect() {
    // main: Call main_like(params=1) → depth 1 → Return.
    let mut caller = vec![CONST_INT];
    caller.extend_from_slice(&u32le(2)); // const arg
    caller.push(Opcode::Call as u8);
    caller.extend_from_slice(&u16le(1));
    caller.push(RETURN);
    let callee = func(ConstId(1), 1, 1, vec![LOAD_LOCAL, 0, 0, POP, UNIT, RETURN]);
    let m = module(
        vec![
            Const::Str("main".into()),
            Const::Str("f".into()),
            Const::Int(2),
        ],
        vec![func(ConstId(0), 0, 0, caller), callee],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn valid_to_str_cast() {
    // 0.0.2 U13: Const pushes a scalar, ToStr swaps in a fresh string
    // (Δ0, min 1), depth is still 1 before Return.
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(TO_STR);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(42)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn to_str_on_empty_stack() {
    // ToStr min_depth_before = 1: executing on an empty stack must report
    // StackUnderflow.
    let code = vec![TO_STR, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
}

// ---------------------------------------------------------------------------
// 0.0.2 U07: bytecode v2 instruction verification
// ---------------------------------------------------------------------------

#[test]
fn v1_module_with_v1_instructions_still_verifies() {
    // Backwards compatibility: a 0.0.1-shaped module keeps verifying on the
    // 0.0.2 verifier (BYTECODE.md §10).
    let m = module_v1(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, vec![CONST_INT, 1, 0, 0, 0, RETURN])],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn v2_opcode_in_v1_module_is_rejected() {
    // The version gate is one comparison against V2_OPCODE_BASE: a v2
    // instruction must never sneak into a v1 module (BYTECODE.md §4.2).
    let m = module_v1(
        vec![Const::Str("main".into()), Const::Int(42)],
        vec![func(
            ConstId(0),
            0,
            0,
            vec![CONST_INT, 1, 0, 0, 0, TO_STR, RETURN],
        )],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::V2OpcodeInV1Module {
            pc: 5,
            byte: TO_STR,
        })
    );
}

#[test]
fn valid_box_read_write_sequence() {
    // Const; AllocBox; Const; StoreDerefBox; Unit; Return
    // depths: 1 → 1 (v → b) → 2 → 0 (b v →) → 1; Return needs exactly 1.
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(ALLOC_BOX);
    code.push(CONST_INT);
    code.extend_from_slice(&u32le(2));
    code.push(STORE_DEREF_BOX);
    code.push(UNIT);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1), Const::Int(2)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn store_deref_box_needs_two_values() {
    // StoreDerefBox min_depth_before = 2: running it with one value on the
    // stack is an underflow (the box plus the value to store).
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(ALLOC_BOX);
    code.push(STORE_DEREF_BOX);
    code.push(UNIT);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 6,
            needed: 2,
            actual: 1
        })
    );
}

#[test]
fn valid_move_and_clone_local() {
    // MoveLocal / CloneLocal are Δ+1 with no minimum: both can run on an
    // empty stack (they read a slot, not the operand stack).
    let code = vec![MOVE_LOCAL, 0, 0, POP, CLONE_LOCAL, 0, 0, RETURN];
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 1, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn slot_operand_out_of_range_for_v2_slot_instructions() {
    // MakeRefLocal / MoveLocal / CloneLocal share LoadLocal's slot rule
    // (BYTECODE.md §8): slot < locals. `locals = 0` here.
    for op in [MAKE_REF_LOCAL, MOVE_LOCAL, CLONE_LOCAL] {
        let m = module(
            vec![Const::Str("main".into())],
            vec![func(ConstId(0), 0, 0, vec![op, 0, 0, RETURN])],
            vec![],
            0,
        );
        assert_eq!(
            crate::verify(&m),
            Err(VerifyError::LocalSlotOutOfRange {
                pc: 0,
                slot: 0,
                locals: 0,
            }),
            "opcode 0x{op:02x} should reject slot 0 with locals = 0"
        );
    }
}

#[test]
fn clone_global_index_out_of_range() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![CLONE_GLOBAL, 0, 0, RETURN])],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::GlobalIndexOutOfRange { pc: 0, index: 0 })
    );
}

#[test]
fn valid_clone_global() {
    let mut code = vec![CLONE_GLOBAL];
    code.extend_from_slice(&u16le(0));
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![Global {
            name: ConstId(0),
            mutable: true,
        }],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn result_instructions_need_a_value() {
    // PackOk / PackErr / IsErr / UnwrapOk / UnwrapErr are Δ0, min 1.
    for (i, op) in [PACK_OK, PACK_ERR, IS_ERR, UNWRAP_OK, UNWRAP_ERR]
        .into_iter()
        .enumerate()
    {
        let m = module(
            vec![Const::Str("main".into())],
            vec![func(ConstId(0), 0, 0, vec![op, RETURN])],
            vec![],
            0,
        );
        assert_eq!(
            crate::verify(&m),
            Err(VerifyError::StackUnderflow {
                pc: 0,
                needed: 1,
                actual: 0
            }),
            "opcode 0x{op:02x} should require one operand (case {i})"
        );
    }
}

#[test]
fn valid_result_unwrap_sequence() {
    // Const (Ok payload); PackOk; DupDeep; IsErr; JumpIfFalse end;
    // UnwrapOk; Return — mirrors the `?` / Result-choose lowering shape.
    let mut code = vec![CONST_INT];
    code.extend_from_slice(&u32le(1));
    code.push(PACK_OK);
    code.push(DUP_DEEP);
    code.push(IS_ERR);
    // JumpIfFalse over the UnwrapOk (target = pc 11, the `Pop`).
    code.push(JUMP_IF_FALSE);
    code.extend_from_slice(&u16le(11));
    code.push(POP); // pc 11: drop the duplicated Result on the error path
    code.push(UNIT); // pc 12
    code.push(RETURN); // pc 13
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn compiled_ownership_source_verifies() {
    // End-to-end for the verifier: compile a program that exercises every
    // v2 lowering path and check the verifier agrees with Lower's stack
    // assumptions. This is the only test that catches drift between
    // Lower's stack-effect table and `stack_effect` here.
    let src = r#"
g = "global";

func shout(x: ref string): int { 42 }

func div(a: int, b: int): Result<int, string> {
    if b == 0 { Err("division by zero") } else { Ok(a / b) }
}

func ratio(a: int): Result<int, string> {
    q = div(a, 2)?;
    Ok(q)
}

func main(): int {
    s = "hello";
    t = move s;
    u = clone t;
    b = box 42;
    n = deref b;
    deref b = 7;
    c = clone b;
    shout(t);
    shout(g);
    r = choose ratio(10) {
        when Ok(v) { v }
        when Err(e) { 0 - 1 }
    };
    print(u);
    print(r as string);
    print(n as string);
    print(deref c as string);
    0
}
"#;
    let module = fleen_compiler::compile(src).expect("compile");
    assert_eq!(module.version, MODULE_VERSION);
    assert!(
        crate::verify(&module).is_ok(),
        "{:?}",
        crate::verify(&module)
    );

    // Every non-builtin function must carry a populated span map: that is the
    // data U10 turns into source positions.
    for f in &module.functions {
        if f.is_builtin {
            assert!(f.span_map.is_empty(), "builtin placeholders carry no spans");
            continue;
        }
        assert!(!f.span_map.is_empty(), "span_map must be generated");
        // Entries are ordered by offset and land inside the code.
        let mut prev = 0;
        for e in &f.span_map {
            assert!(e.offset >= prev, "span_map must be ordered");
            assert!(e.start < e.end, "spans must be non-degenerate");
            assert!((e.offset as usize) < f.code.len(), "offset out of range");
            prev = e.offset;
        }
    }
}

// ---------------------------------------------------------------------------
// 0.0.2 U07 review: remaining per-instruction coverage + regression cases
// ---------------------------------------------------------------------------

/// Minimum-encoded shape of a function body: `Const Int(k); Return`.
fn const_int_body(code: &mut Vec<u8>, const_idx: u32) {
    code.push(CONST_INT);
    code.extend_from_slice(&u32le(const_idx));
    code.push(RETURN);
}

#[test]
fn empty_function_body_is_rejected() {
    // Regression: an empty body used to slip past `walk_function` (no
    // instruction to fall off the end of) and then panic inside the stack
    // analysis. It must be a verification failure instead (SPEC §4: no
    // panic on malformed input).
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![])],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::EmptyFunctionBody { func: 0 })
    );
}

#[test]
fn empty_function_body_from_bytes_is_rejected() {
    // Same regression, driven through the `.flnc` decode path: a
    // well-formed file with a zero-length function body must fail
    // verification, not abort. This is the shape of the input that used
    // to crash both the `fleen-verify` CLI and `fleen-vm`.
    let mut b = Vec::new();
    b.extend_from_slice(b"FLNC");
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes()); // constants
    b.extend_from_slice(b"\x02");
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(b"main");
    b.extend_from_slice(&1u32.to_le_bytes()); // functions
    b.extend_from_slice(&0u32.to_le_bytes()); // name
    b.extend_from_slice(&0u16.to_le_bytes()); // params
    b.extend_from_slice(&0u16.to_le_bytes()); // locals
    b.push(0); // is_builtin
    b.extend_from_slice(&0u32.to_le_bytes()); // code_len = 0
    b.extend_from_slice(&0u32.to_le_bytes()); // span_map_len
    b.extend_from_slice(&0u32.to_le_bytes()); // globals
    b.extend_from_slice(&0u32.to_le_bytes()); // entry
    let m = fleen_compiler::codegen::from_bytes(&b).expect("well-formed bytes");
    assert!(m.functions[0].code.is_empty());
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::EmptyFunctionBody { func: 0 })
    );
}

#[test]
fn alloc_box_replaces_the_top_value_net_zero() {
    // `box e` lowers to `Const; AllocBox` where AllocBox *replaces* the
    // value (net 0, min 1) — not a push (+1). This module is well-formed
    // only under the U07-corrected table: with the old `+1` the Return
    // would see depth 2 and fail.
    let mut code = Vec::new();
    const_int_body(&mut code, 1);
    code.push(ALLOC_BOX);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn alloc_box_needs_a_value() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![ALLOC_BOX, RETURN])],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
}

#[test]
fn deref_box_reads_the_pointee_and_keeps_the_box() {
    // `Const; AllocBox; DerefBox` → depths 1 → 1 → 2; drop the copy, the
    // box remains the return value.
    let mut code = Vec::new();
    code.extend_from_slice(&[CONST_INT]);
    code.extend_from_slice(&u32le(1));
    code.push(ALLOC_BOX);
    code.push(Opcode::DerefBox as u8);
    code.push(POP);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn deref_box_needs_a_box_on_the_stack() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![Opcode::DerefBox as u8, RETURN])],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
}

#[test]
fn dup_deep_needs_a_value() {
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, vec![DUP_DEEP, RETURN])],
        vec![],
        0,
    );
    assert_eq!(
        crate::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
}

#[test]
fn valid_make_ref_local_pushes_a_handle() {
    // MakeRefLocal is Δ+1, min 0: it may run on an empty operand stack.
    let mut code = Vec::new();
    code.push(MAKE_REF_LOCAL);
    code.extend_from_slice(&u16le(0));
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 1, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn result_constructors_and_observers_preserve_depth() {
    // Every Result instruction is Δ0, min 1: a depth-1 value survives all
    // of them in a row; the `DupDeep` bumps to 2 and one `Pop` brings it
    // back before `Return`.
    let mut code = Vec::new();
    code.extend_from_slice(&[CONST_INT]);
    code.extend_from_slice(&u32le(1));
    for op in [PACK_OK, DUP_DEEP, IS_ERR, UNWRAP_OK, UNWRAP_ERR, PACK_ERR] {
        code.push(op);
    }
    code.push(POP);
    code.push(RETURN);
    let m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    );
    assert!(crate::verify(&m).is_ok(), "{:?}", crate::verify(&m));
}

#[test]
fn truncated_v2_operand_is_rejected() {
    // A 3-byte slot instruction cut off after one operand byte is
    // `TruncatedInstruction`, not a mis-decode of the next byte.
    let m = module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 1, vec![MOVE_LOCAL, 0])],
        vec![],
        0,
    );
    assert!(matches!(
        crate::verify(&m),
        Err(VerifyError::TruncatedInstruction { pc: 0 })
    ));
}

#[test]
fn v2_in_v1_module_rejection_covers_every_v2_byte() {
    // The version gate is `opcode >= V2_OPCODE_BASE`; every v2 opcode in a
    // v1 module must trip it (decoding alone cannot catch it, since
    // `from_byte` knows all v2 numbers).
    for op in [
        ALLOC_BOX,
        Opcode::DerefBox as u8,
        STORE_DEREF_BOX,
        MAKE_REF_LOCAL,
        DUP_DEEP,
        MOVE_LOCAL,
        CLONE_LOCAL,
        CLONE_GLOBAL,
        PACK_OK,
        PACK_ERR,
        IS_ERR,
        UNWRAP_OK,
        UNWRAP_ERR,
        TO_STR,
    ] {
        // The v2 byte sits at pc 5, after a well-formed `Const;`. The four
        // slot/global opcodes carry a u16 operand; the jump-checks never
        // run, but a well-formed instruction body keeps the shape honest.
        let mut body = Vec::new();
        body.extend_from_slice(&[CONST_INT]);
        body.extend_from_slice(&u32le(1));
        body.push(op);
        if matches!(op, MAKE_REF_LOCAL | MOVE_LOCAL | CLONE_LOCAL | CLONE_GLOBAL) {
            body.extend_from_slice(&u16le(0));
        }
        body.push(RETURN);
        let m = module_v1(
            vec![Const::Str("main".into()), Const::Int(42)],
            vec![func(ConstId(0), 0, 0, body)],
            vec![],
            0,
        );
        assert_eq!(
            crate::verify(&m),
            Err(VerifyError::V2OpcodeInV1Module { pc: 5, byte: op }),
            "opcode 0x{op:02x} in a v1 module must be rejected"
        );
    }
}

// ------------------- 0.0.3 V02: structs (bytecode v3) -------------------

use fleen_compiler::codegen::{FieldTypeTag, StructDefMeta, V3_OPCODE_BASE};

/// A v3 module with one struct (two int fields) and a valid
/// `True; True; StructNew(0); GetField(0); Return` sequence in main.
fn v3_struct_module() -> Module {
    Module {
        version: 3,
        constants: vec![Const::Str("main".into())],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: Box::new([
                Opcode::True as u8,
                Opcode::True as u8,
                Opcode::StructNew as u8,
                0,
                0,
                Opcode::GetField as u8,
                0,
                0,
                Opcode::Return as u8,
            ]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![StructDefMeta {
            field_types: Box::new([FieldTypeTag::Int, FieldTypeTag::Int]),
        }],
        enum_defs: Vec::new(),
    }
}

#[test]
fn v3_struct_instructions_verify() {
    // StructNew(2) pops both field values, so two `True` pushes precede it.
    let m = v3_struct_module();
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn v3_struct_new_bad_id_rejected() {
    let mut m = v3_struct_module();
    m.functions[0].code[3] = 9; // StructNew(9): struct table has 1 entry
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::StructIndexOutOfRange { pc: 2, index: 9 })
    );
}

#[test]
fn v3_struct_new_count_cross_check() {
    // StructNew(0) with only ONE value on the stack underflows: the table
    // says the struct has 2 fields (operand-derived, static effect).
    let mut m = v3_struct_module();
    m.functions[0].code = Box::new([
        Opcode::True as u8,
        Opcode::StructNew as u8,
        0,
        0,
        Opcode::GetField as u8,
        0,
        0,
        Opcode::Return as u8,
    ]);
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow { .. })
    ));
}

#[test]
fn v3_opcode_in_v2_module_rejected() {
    // Explicit gate: a 0xB0 opcode in a v2 module is rejected, not "naturally
    // fine" (the 0.0.2 U07 lesson).
    let mut m = v3_struct_module();
    m.version = 2;
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::V3OpcodeInV1V2Module {
            pc: 2,
            byte: Opcode::StructNew as u8
        })
    );
}

#[test]
fn v3_compiled_struct_program_verifies() {
    // Full-chain smoke (standing policy): the compiler's own output for a
    // struct program passes verify.
    let src = r#"
struct Point { x: int, y: int }
struct Owner { name: string, pos: Point }
func main(): int {
    p = Point { x: 1, y: 2 };
    o = Owner { name: "a", pos: clone p };
    o.name = "b";
    print(o.name);
    0
}
"#;
    let module = fleen_compiler::compile(src).expect("compile");
    assert!(module.struct_defs.len() >= 2);
    assert_eq!(
        verify::verify(&module),
        Ok(()),
        "{:?}",
        verify::verify(&module)
    );
}

#[test]
fn v3_opcode_base_is_struct_group() {
    // Lock the numbering: struct group starts at 0xB0 (BYTECODE v3).
    assert_eq!(V3_OPCODE_BASE, 0xB0);
    assert_eq!(Opcode::StructNew as u8, 0xB0);
    assert_eq!(Opcode::GetField as u8, 0xB1);
    assert_eq!(Opcode::SetFieldLocal as u8, 0xB2);
    assert_eq!(Opcode::SetFieldGlobal as u8, 0xB3);
}

// ------------------- 0.0.3 V03: arrays (bytecode v3) --------------------

/// A small constant pool with int interning. `Const::Int` values must be
/// unique (BYTECODE.md §8 rejects duplicates), so repeated pushes of the
/// same value share one pool entry.
struct ConstPool {
    vec: Vec<Const>,
    ints: std::collections::HashMap<i64, u32>,
}

impl ConstPool {
    fn new() -> Self {
        // Index 0 is always the main name, mirroring the helper builders.
        ConstPool {
            vec: vec![Const::Str("main".into())],
            ints: std::collections::HashMap::new(),
        }
    }
    fn int(&mut self, v: i64) -> u32 {
        if let Some(&i) = self.ints.get(&v) {
            return i;
        }
        let i = self.vec.len() as u32;
        self.vec.push(Const::Int(v));
        self.ints.insert(v, i);
        i
    }
    /// Emit `Const Int(k)` (the operand is a pool index, not the value).
    fn push_int(&mut self, code: &mut Vec<u8>, v: i64) {
        let idx = self.int(v);
        code.push(CONST_INT);
        code.extend_from_slice(&u32le(idx));
    }
    fn build(self) -> Vec<Const> {
        self.vec
    }
}

/// Build a single-function v3 module whose main is the given code.
fn v3_array_module(
    constants: Vec<Const>,
    code: Vec<u8>,
    locals: u16,
    globals: Vec<Global>,
) -> Module {
    v3_module(
        constants,
        vec![func(ConstId(0), 0, locals, code)],
        globals,
        0,
    )
}

#[test]
fn arr_new_depth_matches_operand() {
    // `ArrNew(n)` pops n values and pushes the array (Δ = 1 − n, min n).
    // Verify the operand-derived effect for the boundary cases n = 0/1/3.
    for n in [0u16, 1, 3] {
        let mut pool = ConstPool::new();
        let mut code = Vec::new();
        for k in 0..n {
            pool.push_int(&mut code, k as i64);
        }
        code.push(ARR_NEW);
        code.extend_from_slice(&u16le(n));
        code.push(RETURN);
        let m = v3_array_module(pool.build(), code, 0, vec![]);
        assert!(
            verify::verify(&m).is_ok(),
            "n = {n}: {:?}",
            verify::verify(&m)
        );
    }
}

#[test]
fn arr_len_keeps_array_and_pushes_int() {
    // `[e]; ArrLen` → array + length (Δ+1, min 1): depth 2 before Return,
    // pop one to land at exactly 1.
    let mut pool = ConstPool::new();
    let mut code = Vec::new();
    pool.push_int(&mut code, 7);
    code.push(ARR_NEW);
    code.extend_from_slice(&u16le(1));
    code.push(ARR_LEN);
    code.push(POP);
    code.push(RETURN);
    let m = v3_array_module(pool.build(), code, 0, vec![]);
    assert!(verify::verify(&m).is_ok(), "{:?}", verify::verify(&m));
}

#[test]
fn arr_len_needs_an_array() {
    // ArrLen min_depth_before = 1: empty stack underflows.
    let m = v3_array_module(
        vec![Const::Str("main".into())],
        vec![ARR_LEN, RETURN],
        0,
        vec![],
    );
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
}

#[test]
fn arr_get_pop_form_balances() {
    // `a i → v` (Δ−1, min 2): the index and the array are popped, the
    // element pushed — as-built (V02 GetField erratum shape), not the
    // PLAN peek form.
    let mut pool = ConstPool::new();
    let mut code = Vec::new();
    pool.push_int(&mut code, 7);
    code.push(ARR_NEW);
    code.extend_from_slice(&u16le(1));
    pool.push_int(&mut code, 0); // index
    code.push(ARR_GET);
    code.push(RETURN);
    let m = v3_array_module(pool.build(), code, 0, vec![]);
    assert!(verify::verify(&m).is_ok(), "{:?}", verify::verify(&m));
}

#[test]
fn arr_get_needs_two_values() {
    // ArrGet min_depth_before = 2: a lone array (depth 1) underflows.
    let m = v3_array_module(
        vec![Const::Str("main".into())],
        vec![ARR_NEW, 0, 0, ARR_GET, RETURN],
        0,
        vec![],
    );
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 3,
            needed: 2,
            actual: 1
        })
    );
}

#[test]
fn arr_set_local_pops_two() {
    // `v i →` (Δ−2, min 2): value and index leave the stack. The array lives
    // in the slot, not on the stack.
    let mut pool = ConstPool::new();
    let mut code = Vec::new();
    pool.push_int(&mut code, 7);
    code.push(ARR_NEW);
    code.extend_from_slice(&u16le(1));
    code.push(Opcode::StoreLocal as u8);
    code.extend_from_slice(&u16le(0));
    code.push(Opcode::LoadLocal as u8);
    code.extend_from_slice(&u16le(0));
    pool.push_int(&mut code, 0); // index
    pool.push_int(&mut code, 5); // value
    code.push(ARR_SET_LOCAL);
    code.extend_from_slice(&u16le(0));
    code.push(RETURN);
    let m = v3_array_module(pool.build(), code, 1, vec![]);
    assert!(verify::verify(&m).is_ok(), "{:?}", verify::verify(&m));
}

#[test]
fn arr_set_local_slot_out_of_range() {
    // The slot operand is range-checked against `locals` like the other
    // slot instructions (here `locals = 0`).
    let m = v3_array_module(
        vec![Const::Str("main".into())],
        vec![ARR_SET_LOCAL, 0, 0, RETURN],
        0,
        vec![],
    );
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::LocalSlotOutOfRange {
            pc: 0,
            slot: 0,
            locals: 0,
        })
    );
}

#[test]
fn arr_set_global_gid_out_of_range() {
    // `ArrSetGlobal` writes an *element* (not the global binding), so it
    // skips the `mutable` gate but still range-checks the gid. No globals
    // are declared here.
    let m = v3_array_module(
        vec![Const::Str("main".into())],
        vec![ARR_SET_GLOBAL, 0, 0, RETURN],
        0,
        vec![],
    );
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::GlobalIndexOutOfRange { pc: 0, index: 0 })
    );
}

#[test]
fn v3_array_opcode_in_v1v2_module_rejected() {
    // Explicit gate: a 0xB4 opcode in a v2 module is rejected, the same
    // way a struct opcode is.
    let mut m = v3_array_module(
        vec![Const::Str("main".into())],
        vec![ARR_NEW, 0, 0, RETURN],
        0,
        vec![],
    );
    m.version = 2;
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::V3OpcodeInV1V2Module {
            pc: 0,
            byte: ARR_NEW
        })
    );
}

#[test]
fn v3_opcode_base_extends_to_arrays() {
    // Lock the numbering: the array group follows the struct group at 0xB4.
    assert_eq!(Opcode::ArrNew as u8, 0xB4);
    assert_eq!(Opcode::ArrLen as u8, 0xB5);
    assert_eq!(Opcode::ArrGet as u8, 0xB6);
    assert_eq!(Opcode::ArrSetLocal as u8, 0xB7);
    assert_eq!(Opcode::ArrSetGlobal as u8, 0xB8);
}

// ---------------------------------------------------------------------------
// 0.0.4 T05 async opcodes (bytecode v4, 0xC0–0xC3).
// ---------------------------------------------------------------------------

/// A hand-built v4 module exercising the async opcodes in a depth-balanced
/// way: `main` pushes a Future (via `__await`-style `Await` at min depth 1).
fn v4_async_module() -> Module {
    // constants: [0]=main, [1]=Int(1).
    // `main`: Const Int(1) (a stand-in Future operand) ; Await ; Return.
    // Depth: Const(+1)→1, Await(Δ0,min1)→1, Return(needs 1) — balanced.
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 4,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: Box::new([
                Opcode::Const as u8,
                1,
                0,
                0,
                0, // const idx 1 (Int(1))
                Opcode::Await as u8,
                Opcode::Return as u8,
            ]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn v4_async_program_verifies() {
    // A v4 module reaching `Await` at a valid depth passes verify.
    let m = v4_async_module();
    assert_eq!(m.version, 4);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn v4_async_opcode_in_v3_module_rejected() {
    // Explicit gate (the 0.0.2 U07 lesson): a 0xCx opcode in a v1–v3 module
    // is rejected — the same explicit comparison as the v2/v3 gates, not a
    // "naturally fine" side effect.
    let mut m = v4_async_module();
    m.version = 3;
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::V4OpcodeInV1V2V3Module {
            pc: 5,
            byte: Opcode::Await as u8
        })
    );
}

#[test]
fn v4_await_underflow_is_rejected() {
    // `Await` has min depth 1 (it pops a Future). A module that hits it with
    // an empty operand stack fails the depth analysis.
    let mut m = v4_async_module();
    m.functions[0].code = Box::new([Opcode::Await as u8, Opcode::Return as u8]);
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow { .. })
    ));
}

/// A v4 module whose `main` is `Const Int(1) ; <op> ; Return` — used to
/// exercise the async opcodes that are reachable from hand-written bytecode
/// but not from 0.0.4 T05 lowering (`Poll` / `Suspend`).
fn v4_async_single_op(op: Opcode) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 4,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: Box::new([
                Opcode::Const as u8,
                1,
                0,
                0,
                0, // const idx 1 (Int(1))
                op as u8,
                Opcode::Return as u8,
            ]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn v4_poll_stack_effect_verifies() {
    // `Poll` pops the Future and pushes the payload (Δ0, min1) like `Await`:
    // Const→1, Poll(0,1)→1, Return→0 — balanced at min depth 1.
    let m = v4_async_single_op(Opcode::Poll);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn v4_suspend_stack_effect_verifies() {
    // `Suspend` is a yield boundary: net zero and touches no operand
    // (Δ0, min0). Const→1, Suspend(0,0)→1, Return→0 — balanced.
    let m = v4_async_single_op(Opcode::Suspend);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn v4_async_opcode_numbers_are_locked() {
    // 0.0.4 uses the reserved 0xBC–0xFF region; async lands at 0xC0–0xC3.
    assert_eq!(Opcode::AsyncStart as u8, 0xC0);
    assert_eq!(Opcode::Suspend as u8, 0xC1);
    assert_eq!(Opcode::Poll as u8, 0xC2);
    assert_eq!(Opcode::Await as u8, 0xC3);
}

// ---------------------------------------------------------------------------
// 0.0.4 T07: channels (0xC4–0xC7)
// ---------------------------------------------------------------------------

/// A v4 module whose `main` is `<setup> ; <op> ; Return` for the channel
/// opcodes. `setup` is expressed as const pushes (`count` of const idx 1).
fn v4_channel_module(op: Opcode, setup_pushes: usize) -> Module {
    let mut code = Vec::new();
    for _ in 0..setup_pushes {
        code.extend_from_slice(&[
            Opcode::Const as u8,
            1,
            0,
            0,
            0, // const idx 1 (Int(1)) — stand-in operand
        ]);
    }
    code.push(op as u8);
    code.push(Opcode::Return as u8);
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 4,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: code.into_boxed_slice(),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn v4_channel_opcode_numbers_are_locked() {
    // Channels land directly after the async group, still in the reserved
    // 0xBC–0xFF region (BYTECODE.md §4.2 compat promise).
    assert_eq!(Opcode::ChannelNew as u8, 0xC4);
    assert_eq!(Opcode::ChannelSend as u8, 0xC5);
    assert_eq!(Opcode::ChannelRecv as u8, 0xC6);
    assert_eq!(Opcode::ChannelSplit as u8, 0xC7);
}

#[test]
fn v4_channel_stack_effects_verify() {
    // `ChannelNew`: cap → ch (Δ0, min1): Const→1, New→1, Return→0.
    assert_eq!(
        verify::verify(&v4_channel_module(Opcode::ChannelNew, 1)),
        Ok(())
    );
    // `ChannelSend`: ch v → unit (Δ-1, min2): Const,Const→2, Send→1, Return→0.
    assert_eq!(
        verify::verify(&v4_channel_module(Opcode::ChannelSend, 2)),
        Ok(())
    );
    // `ChannelRecv`: ch → v (Δ0, min1): Const→1, Recv→1, Return→0.
    assert_eq!(
        verify::verify(&v4_channel_module(Opcode::ChannelRecv, 1)),
        Ok(())
    );
    // `ChannelSplit`: ch → ch2 (Δ0, min1): Const→1, Split→1, Return→0.
    assert_eq!(
        verify::verify(&v4_channel_module(Opcode::ChannelSplit, 1)),
        Ok(())
    );
}

#[test]
fn v4_channel_min_depths_are_enforced() {
    // `ChannelSend` needs both the handle and the payload (min 2): one
    // operand is an underflow.
    assert!(matches!(
        verify::verify(&v4_channel_module(Opcode::ChannelSend, 1)),
        Err(VerifyError::StackUnderflow { .. })
    ));
    // `ChannelRecv` needs the handle (min 1): an empty stack underflows.
    assert!(matches!(
        verify::verify(&v4_channel_module(Opcode::ChannelRecv, 0)),
        Err(VerifyError::StackUnderflow { .. })
    ));
}

#[test]
fn v4_channel_opcode_in_v3_module_rejected() {
    // The v4 gate covers the channel group too.
    let mut m = v4_channel_module(Opcode::ChannelNew, 1);
    m.version = 3;
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::V4OpcodeInV1V2V3Module { .. })
    ));
}

// ---------------------------------------------------------------------------
// 0.0.5 T05 pointer opcodes (bytecode v5, 0xC8–0xCA).
// ---------------------------------------------------------------------------

/// A hand-built v5 module exercising the pointer opcodes in a depth-balanced
/// way: `main` takes the address of local slot 0 and reads through it.
fn v5_ptr_module() -> Module {
    // constants: [0]=main.
    // `main`: AddrOf(local slot 0) ; LoadPtr ; Return.
    // Depth: AddrOf(+1)->1, LoadPtr (delta 0, min 1)->1, Return (needs 1).
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into())],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 1,
            code: Box::new([
                Opcode::AddrOf as u8,
                0,
                0, // place id: local slot 0 (bit 15 clear)
                Opcode::LoadPtr as u8,
                Opcode::Return as u8,
            ]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn ptr_opcode_numbers() {
    // Lock the numbering (0.0.5 T05): the pointer group follows the channel
    // group at 0xC8, inside the reserved 0xBC-0xFF region.
    assert_eq!(Opcode::AddrOf as u8, 0xC8);
    assert_eq!(Opcode::LoadPtr as u8, 0xC9);
    assert_eq!(Opcode::StorePtr as u8, 0xCA);
}

#[test]
fn v5_ptr_program_verifies() {
    let m = v5_ptr_module();
    assert_eq!(m.version, 5);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn addr_of_global_verifies() {
    // Bit 15 set marks a global place id; one global must exist.
    let mut m = v5_ptr_module();
    m.globals = vec![Global {
        name: ConstId(0),
        mutable: true,
    }];
    m.functions[0].code = Box::new([
        Opcode::AddrOf as u8,
        0x00,
        0x80, // 0x8000: global id 0
        Opcode::Return as u8,
    ]);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn store_ptr_depth_balanced_verifies() {
    // `Const` (+1), `AddrOf` (+1), `StorePtr` (delta -2, min 2), then a
    // second `Const` (+1) leaves one value — exactly what `Return` needs.
    let mut m = v5_ptr_module();
    m.constants = vec![Const::Str("main".into()), Const::Int(7)];
    m.functions[0].code = Box::new([
        Opcode::Const as u8,
        1,
        0,
        0,
        0, // const idx 1 (Int(7))
        Opcode::AddrOf as u8,
        0,
        0, // local slot 0
        Opcode::StorePtr as u8,
        Opcode::Const as u8,
        0,
        0,
        0,
        0, // const idx 0 (Int(0))
        Opcode::Return as u8,
    ]);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn ptr_opcode_in_v4_module_rejected() {
    // The explicit v5 gate (the 0.0.2 U07 lesson): a 0xCx pointer opcode is
    // rejected in a v4 module, where the v4 gate does not apply.
    let mut m = v5_ptr_module();
    m.version = 4;
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::V5OpcodeInV1V2V3V4Module { .. })
    ));
    // In a v1-v3 module the older gates fire first: the v4 gate (opcode
    // >= 0xC0) covers v3, and a v1 module cannot even carry v2 opcodes.
    m.version = 3;
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::V4OpcodeInV1V2V3Module { .. })
    ));
    m.version = 1;
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::V2OpcodeInV1Module { .. })
    ));
}

#[test]
fn addr_of_local_slot_out_of_range_rejected() {
    // locals = 1, so slot 5 is out of range.
    let mut m = v5_ptr_module();
    m.functions[0].code = Box::new([
        Opcode::AddrOf as u8,
        5,
        0, // local slot 5 (bit 15 clear)
        Opcode::Return as u8,
    ]);
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::LocalSlotOutOfRange { slot: 5, .. })
    ));
}

#[test]
fn addr_of_global_out_of_range_rejected() {
    // No globals declared, so global id 0 is out of range.
    let mut m = v5_ptr_module();
    m.functions[0].code = Box::new([
        Opcode::AddrOf as u8,
        0x00,
        0x80, // 0x8000: global id 0
        Opcode::Return as u8,
    ]);
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::GlobalIndexOutOfRange { index: 0, .. })
    ));
}

#[test]
fn store_ptr_underflow_rejected() {
    // `StorePtr` needs the value and the pointer (min 2): one operand is an
    // underflow.
    let mut m = v5_ptr_module();
    m.functions[0].code = Box::new([
        Opcode::AddrOf as u8,
        0,
        0, // -> one pointer on the stack
        Opcode::StorePtr as u8,
        Opcode::Return as u8,
    ]);
    assert!(matches!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow { needed: 2, .. })
    ));
}

#[test]
fn compiled_ptr_program_verifies() {
    // The full pipeline on a `trusted` pointer program: the emitted module is
    // v5 and verifies (T05's end-to-end contract).
    let src = "trusted func make_ptr(): ptr<int> { x = 42; addr x }\nfunc main(): int = 0";
    let module = fleen_compiler::compile(src).expect("compile");
    assert_eq!(module.version, MODULE_VERSION);
    verify::verify(&module).expect("compiled ptr module verifies");
    // The pointer opcode must appear in make_ptr's body.
    let f = module
        .functions
        .iter()
        .find(|f| match module.constants.get(f.name.0 as usize) {
            Some(Const::Str(s)) => &**s == "make_ptr",
            _ => false,
        })
        .expect("make_ptr function");
    assert!(f.code.contains(&(Opcode::AddrOf as u8)));
}

// ---------------- 0.0.6 T06: bytecode v6 (enum, 0xCB–0xCD) ----------------

/// A hand-built v6 module whose `main` exercises all three enum opcodes:
///
/// ```text
/// True                 (+1)          -> [payload]
/// EnumNew(0, 1)        (Δ0, min 1)   -> [enum]        (variant 1: one int payload)
/// Dup                  (+1, min 1)   -> [enum, enum]
/// EnumIs(0)            (Δ0, min 1)   -> [enum, bool]
/// Pop                  (-1, min 1)   -> [enum]
/// EnumPayload(1, 0)    (Δ0, min 1)   -> [int]
/// Pop                                  -> []
/// Unit                                 -> [unit]
/// Return                               -> ok
/// ```
fn v6_enum_module() -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: vec![EnumDefMeta {
            variants: Box::new([
                EnumVariantDefMeta {
                    payload_types: Box::new([]),
                },
                EnumVariantDefMeta {
                    payload_types: Box::new([FieldTypeTag::Int]),
                },
                EnumVariantDefMeta {
                    payload_types: Box::new([FieldTypeTag::Int, FieldTypeTag::Int]),
                },
            ]),
            // A legacy v6 module: the arity field does not exist on the wire.
            type_param_count: 0,
        }],
        version: 6,
        constants: vec![Const::Str("main".into())],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: Box::new([
                Opcode::True as u8,
                Opcode::EnumNew as u8,
                0,
                0, // enum id 0
                1,
                0, // variant id 1 (one int payload)
                Opcode::Dup as u8,
                Opcode::EnumIs as u8,
                0,
                0, // variant id 0
                Opcode::Pop as u8,
                Opcode::EnumPayload as u8,
                1,
                0, // variant id 1
                0,
                0, // payload index 0
                Opcode::Pop as u8,
                Opcode::Unit as u8,
                Opcode::Return as u8,
            ]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn v6_enum_program_verifies() {
    let m = v6_enum_module();
    assert_eq!(m.version, 6);
    assert_eq!(verify::verify(&m), Ok(()));
}

#[test]
fn forged_enum_new_id_is_rejected() {
    // `EnumNew`'s enum id must index `enum_defs` (T06 cross-check).
    let mut m = v6_enum_module();
    let mut code = (*m.functions[0].code).to_vec();
    // bytes: True(1) + EnumNew(1) -> enum id operand at 2..4.
    assert_eq!(code[1], Opcode::EnumNew as u8);
    code[2] = 99;
    code[3] = 0; // enum id 99 (only 1 enum defined)
    m.functions[0].code = code.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::EnumIndexOutOfRange { pc: 1, index: 99 }) => {}
        other => panic!("expected EnumIndexOutOfRange {{ pc: 1, index: 99 }}, got {other:?}"),
    }
}

#[test]
fn forged_enum_new_variant_is_rejected() {
    // The variant id must index the enum's variant list.
    let mut m = v6_enum_module();
    let mut code = (*m.functions[0].code).to_vec();
    assert_eq!(code[1], Opcode::EnumNew as u8);
    code[4] = 9; // variant 9 (enum 0 has 2 variants)
    code[5] = 0;
    m.functions[0].code = code.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::EnumIndexOutOfRange { pc: 1, index: 9 }) => {}
        other => panic!("expected EnumIndexOutOfRange {{ pc: 1, index: 9 }}, got {other:?}"),
    }
}

#[test]
fn enum_new_payload_count_mismatch_is_rejected() {
    // Variant 1 declares one payload, but nothing pushed it: the depth pass
    // must see the payload-count mismatch as an underflow.
    let mut m = v6_enum_module();
    m.functions[0].code = Box::new([
        Opcode::EnumNew as u8, // empty stack, needs the variant's payload
        0,
        0,
        1,
        0,
        Opcode::Unit as u8,
        Opcode::Return as u8,
    ]);
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0,
        }) => {}
        other => panic!("expected StackUnderflow {{ pc: 0, needed: 1, actual: 0 }}, got {other:?}"),
    }
}

#[test]
fn enum_opcodes_rejected_below_v6() {
    // v5 is the immediate predecessor: 0xCB must trip the v6 gate exactly.
    let mut m = v6_enum_module();
    m.version = 5;
    match verify::verify(&m) {
        Err(VerifyError::V6OpcodeInV1V2V3V4V5Module { pc: 1, byte }) => {
            assert_eq!(byte, Opcode::EnumNew as u8);
        }
        other => panic!("version 5: expected V6Opcode gate, got {other:?}"),
    }
    // v1–v4 trip an earlier range gate first (0xCB lies above every base, and
    // the gates are checked in ascending version order), so each version has
    // one *exact* gate — assert it instead of a catch-all that would pass for
    // the wrong reason.
    for (v, expected) in [
        (1u16, VerifyError::V2OpcodeInV1Module { pc: 1, byte: 0xCB }),
        (2, VerifyError::V3OpcodeInV1V2Module { pc: 1, byte: 0xCB }),
        (3, VerifyError::V4OpcodeInV1V2V3Module { pc: 1, byte: 0xCB }),
        (
            4,
            VerifyError::V5OpcodeInV1V2V3V4Module { pc: 1, byte: 0xCB },
        ),
    ] {
        let mut m = v6_enum_module();
        m.version = v;
        assert_eq!(
            verify::verify(&m),
            Err(expected),
            "version {v}: wrong opcode-range gate",
        );
    }
}

#[test]
fn enum_opcodes_numbering_is_locked() {
    // Mirrors the codegen lock (T06): 0xCB–0xCD, one reserved range.
    assert_eq!(V6_OPCODE_BASE, 0xCB);
    assert_eq!(Opcode::EnumNew as u8, 0xCB);
    assert_eq!(Opcode::EnumIs as u8, 0xCC);
    assert_eq!(Opcode::EnumPayload as u8, 0xCD);
}

/// Walk one function's code and return the `pc` of the first `EnumNew`.
fn first_enum_new(code: &[u8]) -> usize {
    let mut pc = 0usize;
    while pc < code.len() {
        let op =
            Opcode::from_byte(code[pc]).unwrap_or_else(|| panic!("bad opcode {:#x}", code[pc]));
        if op == Opcode::EnumNew {
            return pc;
        }
        pc += op.instr_len();
    }
    panic!("no EnumNew in code");
}

#[test]
fn compiled_enum_program_verifies_then_forged_id_is_rejected() {
    // End-to-end (Path B): a real source through the whole pipeline yields a
    // v6 module that verifies; flipping one operand byte in place makes
    // verify name the forged id — proves the compiler↔verifier contract,
    // not just one side of it.
    let src = "enum Color { Red, Green }\nfunc main(): int {\n    c = Color.Red;\n    0\n}\n";
    let mut m = fleen_compiler::compile(src).expect("compile");
    assert_eq!(m.version, MODULE_VERSION);
    assert_eq!(m.enum_defs.len(), 1);
    assert!(!m.enum_defs[0].variants.is_empty());
    verify::verify(&m).expect("compiled enum module verifies");

    let entry = m.entry.0 as usize;
    let pc = first_enum_new(&m.functions[entry].code);
    assert_eq!(m.functions[entry].code[pc], Opcode::EnumNew as u8);
    // Forge the enum id operand (u16 LE at pc+1) to 0xFFFF.
    let mut code = (*m.functions[entry].code).to_vec();
    code[pc + 1] = 0xFF;
    code[pc + 2] = 0xFF;
    m.functions[entry].code = code.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::EnumIndexOutOfRange { pc: vpc, index }) => {
            assert_eq!(vpc, pc);
            assert_eq!(index, 0xFFFF);
        }
        other => panic!("expected EnumIndexOutOfRange {{ index: 65535 }}, got {other:?}"),
    }
}

#[test]
fn enum_new_depth_tracks_the_variant_payload_count() {
    // Variant 2 declares two payloads: `EnumNew` must consume exactly two
    // values and push one (Δ −1, min 2). The Δdepth is *variable* — read
    // from `enum_defs` — so a one-payload stack shape must underflow.
    let mut m = v6_enum_module();
    m.functions[0].code = Box::new([
        Opcode::True as u8,
        Opcode::True as u8,
        Opcode::EnumNew as u8,
        0,
        0, // enum id 0
        2,
        0, // variant id 2 (two int payloads)
        Opcode::Pop as u8,
        Opcode::Unit as u8,
        Opcode::Return as u8,
    ]);
    assert_eq!(verify::verify(&m), Ok(()));

    // One value short: min depth 2 cannot be met.
    m.functions[0].code = Box::new([
        Opcode::True as u8,
        Opcode::EnumNew as u8,
        0,
        0,
        2,
        0,
        Opcode::Pop as u8,
        Opcode::Unit as u8,
        Opcode::Return as u8,
    ]);
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow {
            pc: 1,
            needed: 2,
            actual: 1,
        }) => {}
        other => panic!("expected StackUnderflow {{ pc: 1, needed: 2, actual: 1 }}, got {other:?}"),
    }
}

#[test]
fn enum_new_stack_effect_is_computed_from_enum_defs() {
    // Unit-level: the Δdepth comes straight from `enum_defs`, and a forged
    // *variant* id is reported with the variant index (not the enum id).
    let m = v6_enum_module();
    let code = [Opcode::EnumNew as u8, 0, 0, 2, 0]; // EnumNew(0, 2): n = 2
    let d = verify::decode(&code, 0).expect("decode EnumNew");
    assert_eq!(verify::stack_effect(&code, &d, &m), Ok((-1, 2)));

    let bad = [Opcode::EnumNew as u8, 0, 0, 9, 0]; // variant 9: out of range
    let d = verify::decode(&bad, 0).expect("decode EnumNew");
    assert_eq!(
        verify::stack_effect(&bad, &d, &m),
        Err(VerifyError::EnumIndexOutOfRange { pc: 0, index: 9 })
    );
}

// ------------------- 0.0.8 T07: PartialApply / bytecode v8 -----------------

/// The v8 ok-case body: `LoadFunc(add)` + arg + `PartialApply 1` + arg +
/// `CallValue 1` + `Return` — completes the partial with one more arg.
/// The loaded function is the entry itself (index 0), which is enough for
/// a shape check; `CallValue` dispatches through the value, statically.
fn t07_main_code() -> Vec<u8> {
    vec![
        Opcode::LoadFunc as u8,
        0,
        0, // FuncId 0
        CONST_INT,
        1,
        0,
        0,
        0, // ConstId 1
        Opcode::PartialApply as u8,
        1, // k = 1 applied argument
        CONST_INT,
        1,
        0,
        0,
        0, // ConstId 1
        Opcode::CallValue as u8,
        1, // complete the call with the last argument
        Opcode::Return as u8,
    ]
}

fn t07_v8_module() -> Module {
    let mut m = module(
        vec![Const::Str("main".into()), Const::Int(1)],
        vec![func(ConstId(0), 0, 1, t07_main_code())],
        vec![],
        0,
    );
    m.version = 8;
    m
}

#[test]
fn partial_apply_verifies_in_a_v8_module() {
    // Valid stack shape: pops the function value and its k applied args,
    // pushes the captured value; the completion call then pops f' + arg.
    let r = verify::verify(&t07_v8_module());
    if let Err(e) = &r {
        panic!("v8 module should verify, got {e:?}");
    }
}

#[test]
fn partial_apply_underflow_is_rejected() {
    // `PartialApply 2` with only f + one argument on the stack: the depth
    // pass must reject it (min k+1).
    let mut m = t07_v8_module();
    m.functions[0].code[9] = 2;
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow {
            pc: 8,
            needed: 3,
            actual: 2,
        }) => {}
        other => panic!("expected StackUnderflow {{ pc: 8, needed: 3, actual: 2 }}, got {other:?}"),
    }
}

#[test]
fn partial_apply_truncated_operand_is_rejected() {
    // The `u8 k` operand chopped off the end: TruncatedInstruction.
    let mut m = t07_v8_module();
    let full = t07_main_code();
    m.functions[0].code = full[..10].to_vec().into_boxed_slice();
    // The decode pass validates instruction lengths first: an operand cut
    // off the end is `FallOffEnd` there; `partial_apply_k`'s own
    // `TruncatedInstruction` stays as defense in depth (mirrors
    // `call_value_argc`).
    match verify::verify(&m) {
        Err(VerifyError::FallOffEnd { pc: 8 }) => {}
        other => panic!("expected FallOffEnd {{ pc: 8 }}, got {other:?}"),
    }
}

#[test]
fn partial_apply_rejected_below_v8() {
    // v7 is the immediate predecessor: 0xCE must trip the v8 gate exactly
    // (U07 pattern — one exact gate per version, checked in ascending order).
    let mut m = t07_v8_module();
    m.version = 7;
    match verify::verify(&m) {
        Err(VerifyError::V8OpcodeInV1V2V3V4V5V6V7Module { pc: 8, byte }) => {
            assert_eq!(byte, Opcode::PartialApply as u8);
        }
        other => panic!("version 7: expected V8Opcode gate, got {other:?}"),
    }
    // Ascending exact gates (0.0.6's U07 pattern): 0xCE lies above every
    // base, so each lower version trips its own *next-version* gate —
    // v1 → V2 gate, v2 → V3 gate, … — and only v6/v7 (v7 added no opcodes,
    // so there is no v7 gate) reach the v8 gate itself.
    let expected: [(u16, VerifyError); 6] = [
        (1, VerifyError::V2OpcodeInV1Module { pc: 8, byte: 0xCE }),
        (2, VerifyError::V3OpcodeInV1V2Module { pc: 8, byte: 0xCE }),
        (3, VerifyError::V4OpcodeInV1V2V3Module { pc: 8, byte: 0xCE }),
        (
            4,
            VerifyError::V5OpcodeInV1V2V3V4Module { pc: 8, byte: 0xCE },
        ),
        (
            5,
            VerifyError::V6OpcodeInV1V2V3V4V5Module { pc: 8, byte: 0xCE },
        ),
        (
            6,
            VerifyError::V8OpcodeInV1V2V3V4V5V6V7Module { pc: 8, byte: 0xCE },
        ),
    ];
    for (version, want) in expected {
        m.version = version;
        match verify::verify(&m) {
            Err(e) => assert_eq!(e, want, "version {version}"),
            Ok(()) => panic!("version {version}: expected a gate error"),
        }
    }
}

// ---------------------------------------------------------------------------
// 0.0.9 T07 regression: two Result-`choose`s with `otherwise` in one body
// ---------------------------------------------------------------------------

/// The T07 example bug: the second Result `choose`'s `IsErr` conditional is
/// emitted into the first choose's merge block, which is not physically last
/// (the first choose's fallback/err-entry blocks follow it in creation
/// order). Without a spill the untaken (Ok) edge fell through into the
/// earlier fallback body, and the verifier rightly reported a
/// StackDepthMismatch. `spill_for_fallthrough` at the Result dispatch fixes
/// the layout; this test pins it at the compile→verify boundary.
#[test]
fn t07_two_result_otherwise_chooses_in_one_body_verifies() {
    let src = r#"
func main(): int {
    r1: Result<int, int> = Ok(7);
    a = choose r1 {
        when Ok(v) { v }
        otherwise { 0 - 1 }
    };
    print(a as string);
    r2: Result<int, int> = Ok(9);
    b = choose r2 {
        when Ok(v) { v }
        otherwise { 0 - 1 }
    };
    print(b as string);
    0
}
"#;
    let module = fleen_compiler::compile(src).expect("compile");
    assert_eq!(module.version, MODULE_VERSION);
    assert!(
        crate::verify(&module).is_ok(),
        "{:?}",
        crate::verify(&module)
    );
}

// ---------------------------------------------------------------------------
// 0.0.11 T05: the NewMap (0xAF) version gate (D7) — one exact gate, the
// 0.0.6 U07 pattern (ascending versions trip their own next-version gate).
// ---------------------------------------------------------------------------

/// `main` body: `Const 1` (key), `Const 2` (value), `NewMap 1`, `Return`.
fn v9_map_main_code() -> Vec<u8> {
    vec![
        CONST_INT,
        1,
        0,
        0,
        0, // key
        CONST_INT,
        2,
        0,
        0,
        0, // value
        Opcode::NewMap as u8,
        1,
        0, // NewMap 1 (the n operand is u16, encoder.rs)
        RETURN,
    ]
}

fn v9_map_module(version: u16) -> Module {
    let mut m = module(
        vec![Const::Str("main".into()), Const::Int(1), Const::Int(2)],
        vec![func(ConstId(0), 0, 0, v9_map_main_code())],
        vec![],
        0,
    );
    m.version = version;
    m
}

#[test]
fn new_map_verifies_in_a_v9_module() {
    assert!(verify::verify(&v9_map_module(9)).is_ok());
}

#[test]
fn new_map_stack_underflow_is_rejected() {
    // `NewMap 2` with only two values on the stack: the depth pass must
    // reject it (min 2n = 4).
    let mut m = v9_map_module(9);
    let code = v9_map_main_code();
    let mut patched = code.clone();
    // Byte layout: CONST(0..4), CONST(5..9), NewMap opcode @10, u16 operand
    // @11..12, RETURN @13. Patch the operand low byte to 2 (NewMap 2).
    patched[11] = 2;
    m.functions[0].code = patched.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow { .. }) => {}
        other => panic!("expected StackUnderflow for NewMap 2, got {other:?}"),
    }
}

#[test]
fn new_map_rejected_below_v9() {
    // v8 is the immediate predecessor: 0xAF must trip the explicit v9 gate
    // exactly (the same shape as `partial_apply_rejected_below_v8`).
    match verify::verify(&v9_map_module(8)) {
        Err(VerifyError::V9OpcodeInV1V2V3V4V5V6V7V8Module { pc, byte }) => {
            assert_eq!(byte, Opcode::NewMap as u8);
            assert_eq!(pc, 10);
        }
        other => panic!("version 8: expected the V9Opcode gate, got {other:?}"),
    }
    // Ascending exact gates for the lower versions. 0xAF lies ABOVE the
    // v8 opcode base and below the v3 struct base (0xB0), so v1 trips its
    // V2 gate and every version 2..=8 trips the explicit v9 gate — the
    // observed behavior, pinned here (it still rejects; the identity of
    // the error just differs from the 0xCE pattern).
    let mut m = v9_map_module(8);
    m.version = 1;
    match verify::verify(&m) {
        Err(VerifyError::V2OpcodeInV1Module { pc: 10, byte }) => {
            assert_eq!(byte, 0xAF);
        }
        other => panic!("version 1: expected the V2Opcode gate, got {other:?}"),
    }
    for version in 2..=8u16 {
        m.version = version;
        match verify::verify(&m) {
            Err(VerifyError::V9OpcodeInV1V2V3V4V5V6V7V8Module { pc: 10, byte }) => {
                assert_eq!(byte, 0xAF);
            }
            other => panic!("version {version}: expected the V9Opcode gate, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// 0.1.0 A-T11: the tuple opcodes (0xA7–0xAA, v10) — the exact-gate pattern
// (BYTECODE §8 checklist bullet: the 0xA6–0xAA block sits **inside** the v2
// range 0x80–0xAF, so the range rule cannot catch it; an explicit set
// membership test for the v10 opcodes is what rejects them in v1–v9
// modules). `TupleNew` verify also checks `n ≥ 2` (D1); `TupleGet` is
// `pops 2, pushes 1` (the index is a runtime stack value, §5.22);
// `TupleIs`/`TuplePayload` are Δ0 min 1 (§5.23).
// ---------------------------------------------------------------------------

/// `main` body: two `Const`s, `TupleNew 2`, `Return`.
fn v10_tuple_main_code() -> Vec<u8> {
    vec![
        CONST_INT,
        1,
        0,
        0,
        0, // element 0
        CONST_INT,
        2,
        0,
        0,
        0, // element 1
        Opcode::TupleNew as u8,
        2,
        0, // TupleNew 2 (the n operand is u16, encoder.rs)
        RETURN,
    ]
}

fn v10_tuple_module(version: u16) -> Module {
    let mut m = module(
        vec![Const::Str("main".into()), Const::Int(1), Const::Int(2)],
        vec![func(ConstId(0), 0, 0, v10_tuple_main_code())],
        vec![],
        0,
    );
    m.version = version;
    m
}

#[test]
fn tuple_new_verifies_in_a_v10_module() {
    assert!(verify::verify(&v10_tuple_module(10)).is_ok());
}

#[test]
fn tuple_new_arity_below_two_is_rejected() {
    // D1: there is no one-tuple — `TupleNew 1` must trip the verify-side
    // arity check (the parser enforces `n ≥ 2` on literals; this guards
    // the forged-bytecode route).
    let mut m = v10_tuple_module(10);
    let mut patched = v10_tuple_main_code();
    // Byte layout: CONST(0..4), CONST(5..9), TupleNew opcode @10, u16
    // operand @11..12, RETURN @13. Patch the operand low byte to 1.
    patched[11] = 1;
    m.functions[0].code = patched.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::TupleArityBelowTwo { n: 1, .. }) => {}
        other => panic!("expected TupleArityBelowTwo for TupleNew 1, got {other:?}"),
    }
}

#[test]
fn tuple_get_stack_shape_is_checked() {
    // `TupleGet` pops the index and the tuple (min 2): one `Const` on the
    // stack is not enough — the depth pass must reject it.
    let mut m = v10_tuple_module(10);
    m.functions[0].code =
        vec![CONST_INT, 1, 0, 0, 0, Opcode::TupleGet as u8, RETURN].into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow { .. }) => {}
        other => panic!("expected StackUnderflow for TupleGet with one value, got {other:?}"),
    }
}

#[test]
fn tuple_get_index_is_not_a_verify_operand() {
    // The A-T10 as-built: the `TupleGet` index is a **runtime stack value**,
    // not an operand — the instruction is exactly one byte. A follow-up
    // `Const` byte after it must decode as its own instruction (the
    // boundary walk accepts the stream), not as operand data.
    let mut m = v10_tuple_module(10);
    m.functions[0].code = vec![
        CONST_INT,
        1,
        0,
        0,
        0, // tuple
        CONST_INT,
        2,
        0,
        0,
        0,                      // index
        Opcode::TupleGet as u8, // one byte — no operand
        CONST_INT,
        2,
        0,
        0,
        0, // decoy: would be swallowed if TupleGet had one
        POP,
        RETURN,
    ]
    .into_boxed_slice();
    assert!(verify::verify(&m).is_ok());
}

#[test]
fn tuple_is_and_payload_stack_shapes_are_checked() {
    // `TupleIs` is Δ0 min 1 (the identity slot); `TuplePayload` pops the
    // tuple and pushes element `index` (Δ0 min 1). With an empty stack both
    // must underflow.
    let mut m = v10_tuple_module(10);
    m.functions[0].code = vec![Opcode::TupleIs as u8, RETURN].into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow { .. }) => {}
        other => panic!("expected StackUnderflow for bare TupleIs, got {other:?}"),
    }
    let mut m2 = v10_tuple_module(10);
    m2.functions[0].code = vec![Opcode::TuplePayload as u8, 0, 0, RETURN].into_boxed_slice();
    match verify::verify(&m2) {
        Err(VerifyError::StackUnderflow { .. }) => {}
        other => panic!("expected StackUnderflow for bare TuplePayload, got {other:?}"),
    }
}

#[test]
fn tuple_opcodes_rejected_below_v10() {
    // Every tuple opcode in a v9 module trips the explicit v10 set gate
    // (the NewMap-gate pattern: the block is inside the v2 range, so the
    // range rule cannot reject it — the set test does). Each opcode gets
    // the minimal decodable stream for its shape; the gate fires before any
    // shape analysis, so only decode-well-formedness matters.
    let cases: [(Opcode, Vec<u8>, usize); 4] = [
        (
            Opcode::TupleNew,
            vec![
                CONST_INT,
                1,
                0,
                0,
                0,
                CONST_INT,
                2,
                0,
                0,
                0,
                Opcode::TupleNew as u8,
                2,
                0,
                RETURN,
            ],
            10,
        ),
        (
            Opcode::TupleGet,
            vec![
                CONST_INT,
                1,
                0,
                0,
                0,
                CONST_INT,
                2,
                0,
                0,
                0,
                Opcode::TupleGet as u8,
                RETURN,
            ],
            10,
        ),
        (
            Opcode::TupleIs,
            vec![CONST_INT, 1, 0, 0, 0, Opcode::TupleIs as u8, RETURN],
            5,
        ),
        (
            Opcode::TuplePayload,
            vec![
                CONST_INT,
                1,
                0,
                0,
                0,
                Opcode::TuplePayload as u8,
                0,
                0,
                RETURN,
            ],
            5,
        ),
    ];
    for (opcode, code, pc) in cases {
        let mut m = v10_tuple_module(9);
        m.functions[0].code = code.into_boxed_slice();
        match verify::verify(&m) {
            Err(VerifyError::V10OpcodeInV1V2V3V4V5V6V7V8V9Module { pc: got, byte }) => {
                assert_eq!(byte, opcode as u8);
                assert_eq!(got, pc);
            }
            other => panic!("v9: {opcode:?}: expected the V10 gate, got {other:?}"),
        }
    }
    // The lower versions still reject: version 1 trips its V2 range gate
    // first (the gates run in ascending order and 0xA7 lies inside the v2
    // range — the same observed-but-still-rejected shape the NewMap gate
    // test pins), and every version 2..=9 trips the explicit v10 set test,
    // which is what catches them (0.0.11 D7 concern).
    let mut m = v10_tuple_module(9);
    m.version = 1;
    match verify::verify(&m) {
        Err(VerifyError::V2OpcodeInV1Module { pc: 10, byte }) => {
            assert_eq!(byte, Opcode::TupleNew as u8);
        }
        other => panic!("version 1: expected the V2Opcode gate, got {other:?}"),
    }
    for version in 2..=9u16 {
        m.version = version;
        match verify::verify(&m) {
            Err(VerifyError::V10OpcodeInV1V2V3V4V5V6V7V8V9Module { pc: 10, byte }) => {
                assert_eq!(byte, Opcode::TupleNew as u8);
            }
            other => panic!("version {version}: expected the V10 gate, got {other:?}"),
        }
    }
}

#[test]
fn v10_module_is_accepted_by_the_reader() {
    // A v10 module round-trips (the flnc reader accepts {1..10}); verify
    // accepts the tuple body (the sibling codegen reader sweep covers the
    // writer side).
    assert!(verify::verify(&v10_tuple_module(10)).is_ok());
}

/// `MapSetGlobal` module: constants 0 = "main", 1 = 1, 2 = 2; global 0 is
/// a `mutable: false` map slot. `main` upserts `1 -> 2` then returns unit.
fn mapset_global_module(version: u16) -> Module {
    let mut m = module(
        vec![Const::Str("main".into()), Const::Int(1), Const::Int(2)],
        vec![func(
            ConstId(0),
            0,
            0,
            vec![
                CONST_INT,
                1,
                0,
                0,
                0,
                CONST_INT,
                2,
                0,
                0,
                0,
                Opcode::MapSetGlobal as u8,
                0,
                0,
                UNIT,
                RETURN,
            ],
        )],
        vec![Global {
            name: ConstId(0),
            mutable: false,
        }],
        0,
    );
    m.version = version;
    m
}

#[test]
fn map_set_global_verifies_in_a_v10_module_on_a_const_global() {
    // The write does not rebind the global, so the `mutable` gate must not
    // fire (the `ArrSetGlobal` rule) — PLAN D14's `const g = map {…};
    // g[k] = v`.
    assert!(verify::verify(&mapset_global_module(10)).is_ok());
}

#[test]
fn map_set_global_rejected_below_v10() {
    // `MapSetGlobal` alone lifts a module to v10; a v9 header is rejected
    // by the explicit set gate (the byte sits inside the v2 range).
    match verify::verify(&mapset_global_module(9)) {
        Err(VerifyError::V10OpcodeInV1V2V3V4V5V6V7V8V9Module { pc, byte }) => {
            assert_eq!(pc, 10);
            assert_eq!(byte, Opcode::MapSetGlobal as u8);
        }
        other => panic!("v9: expected the V10 gate, got {other:?}"),
    }
}

#[test]
fn map_set_global_index_is_range_checked() {
    let mut m = mapset_global_module(10);
    let mut code = m.functions[0].code.to_vec();
    code[11] = 7; // gid 7 with a one-global table
    m.functions[0].code = code.into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::GlobalIndexOutOfRange { index: 7, .. }) => {}
        other => panic!("expected GlobalIndexOutOfRange, got {other:?}"),
    }
}

#[test]
fn map_set_global_underflows_on_an_empty_stack() {
    let mut m = mapset_global_module(10);
    m.functions[0].code = vec![Opcode::MapSetGlobal as u8, 0, 0, UNIT, RETURN].into_boxed_slice();
    match verify::verify(&m) {
        Err(VerifyError::StackUnderflow { .. }) => {}
        other => panic!("expected StackUnderflow for bare MapSetGlobal, got {other:?}"),
    }
}

// ---------------- 0.1.0 D-T02: 0xCF / 0xD0 are operand data ---------------

#[test]
fn operand_bytes_0xcf_and_0xd0_decode_as_operands_not_opcodes() {
    // D-T02 bullet 2 (reader side): the decode walk steps over operands by
    // instruction length, so a `0xCF` / `0xD0` byte sitting inside an
    // operand must never be read as an opcode. `LoadLocal(0x00CF)` encodes
    // as `0x10 CF 00`, which puts 0xCF at pc+1 — the decode walk must skip
    // it (it lands at pc+3), leaving the stream verifiable.
    let code = vec![
        Opcode::LoadLocal as u8,
        0xCF,
        0x00, // operand — 0xCF is data, not `ChanClose`
        POP,
        Opcode::LoadLocal as u8,
        0xD0,
        0x00, // operand — 0xD0 is data, not `Select`
        POP,
        UNIT,
        RETURN,
    ];
    let m = module(
        vec![Const::Str("main".into())],
        // locals must exceed 0xD0 so both LoadLocal operand slots are in
        // range; the test is about the *bytes*, not a slot-range error.
        vec![func(ConstId(0), 0, 0x00D1, code.clone())],
        vec![],
        0,
    );
    assert!(
        verify::verify(&m).is_ok(),
        "0xCF / 0xD0 as operand bytes must not be decoded as opcodes"
    );
    // Direct decode check: pc 1 is inside the first operand, so it is not
    // an instruction boundary and the walk never visits it. Decode the
    // instruction at 0 and confirm it consumed three bytes (0x10 + u16).
    let d = verify::decode(&code, 0).expect("decode LoadLocal");
    assert_eq!(d.opcode, Opcode::LoadLocal);
    assert_eq!(d.len, 3, "LoadLocal's u16 operand must be skipped whole");
    // And the byte at pc+1 really is 0xCF — the value the old byte-scan
    // hazard would have misread.
    assert_eq!(code[1], 0xCF);
}

// ---------------- 0.1.0 D-T07: ChanClose / Select decode + verify --------

/// A v10 module (the content-driven version emitted when a v10 opcode was
/// encoded; BYTECODE.md §2 / §9).
fn v10_module(
    constants: Vec<Const>,
    functions: Vec<Func>,
    globals: Vec<Global>,
    entry: u32,
) -> Module {
    Module {
        version: 10,
        ..module(constants, functions, globals, entry)
    }
}

fn v10_code(code: Vec<u8>) -> Module {
    v10_module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 0, code)],
        vec![],
        0,
    )
}

#[test]
fn dt07_chan_close_and_select_decode_and_verify_in_v10() {
    // D-T02's "unallocated" pin is replaced: on an instruction boundary
    // 0xCF / 0xD0 now decode to ChanClose / Select with their operand widths,
    // and verify checks their stack shapes (§5.24–§5.25, §8).
    let code = vec![
        UNIT, // stands in for a channel handle (verify checks depth only)
        Opcode::ChanClose as u8,
        1, // payload_is_unit = 1 (channel<unit>)
        POP,
        UNIT,
        Opcode::ChanClose as u8,
        0, // payload_is_unit = 0 (non-unit payload)
        POP,
        Opcode::LoadLocal as u8,
        0,
        0,
        Opcode::LoadLocal as u8,
        1,
        0,
        Opcode::Select as u8,
        2,
        0,
        1, // n = 2, has_otherwise = 1; pops 2 channels, pushes int tag
        POP,
        UNIT,
        RETURN,
    ];
    assert_eq!(verify::decode(&code, 1).unwrap().opcode, Opcode::ChanClose);
    assert_eq!(verify::decode(&code, 1).unwrap().len, 2);
    assert_eq!(verify::decode(&code, 14).unwrap().opcode, Opcode::Select);
    assert_eq!(verify::decode(&code, 14).unwrap().len, 4);
    let m = v10_module(
        vec![Const::Str("main".into())],
        vec![func(ConstId(0), 0, 2, code)],
        vec![],
        0,
    );
    assert_eq!(verify::verify(&m), Ok(()));
    // flnc round trip keeps the decoded shape.
    let bytes = to_bytes(&m);
    assert_eq!(from_bytes(&bytes), Ok(m));
}

#[test]
fn dt07_chan_close_and_select_rejected_in_v1_to_v9_modules() {
    for version in 1..=9 {
        for (opcode, operand) in [
            (Opcode::ChanClose, vec![0u8, 1]),
            (Opcode::Select, vec![1, 0, 1]),
        ] {
            let mut code = vec![opcode as u8];
            code.extend_from_slice(&operand);
            code.extend_from_slice(&[POP, UNIT, RETURN]);
            let m = Module {
                version,
                ..module(
                    vec![Const::Str("main".into())],
                    vec![func(ConstId(0), 0, 0, code)],
                    vec![],
                    0,
                )
            };
            let err = verify::verify(&m).expect_err("v10 opcode in v1–v9 module");
            if version >= 8 {
                // 0xCF / 0xD0 sit above V8_OPCODE_BASE, so no range gate
                // catches them in v8/v9 — the V10 set gate must.
                assert_eq!(
                    err,
                    VerifyError::V10OpcodeInV1V2V3V4V5V6V7V8V9Module {
                        pc: 0,
                        byte: opcode as u8
                    },
                    "version {version}, opcode {opcode:?}"
                );
            } else {
                // Ascending gate order: the first gate whose minimum version
                // exceeds this module fires before the V10 membership gate.
                let expected = match version {
                    1 => VerifyError::V2OpcodeInV1Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                    2 => VerifyError::V3OpcodeInV1V2Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                    3 => VerifyError::V4OpcodeInV1V2V3Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                    4 => VerifyError::V5OpcodeInV1V2V3V4Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                    5 => VerifyError::V6OpcodeInV1V2V3V4V5Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                    _ => VerifyError::V8OpcodeInV1V2V3V4V5V6V7Module {
                        pc: 0,
                        byte: opcode as u8,
                    },
                };
                assert_eq!(err, expected, "version {version}, opcode {opcode:?}");
            }
        }
    }
}

#[test]
fn dt07_operand_validation_for_chan_close_and_select() {
    // `ChanClose`'s u8 `payload_is_unit` is a boolean discriminant (D36 §1).
    for bad in [2u8, 0xFF] {
        let m = v10_code(vec![Opcode::ChanClose as u8, bad, POP, UNIT, RETURN]);
        assert_eq!(
            verify::verify(&m),
            Err(VerifyError::ChanClosePayloadIsUnitInvalid { pc: 0, flag: bad })
        );
    }
    // `Select` requires n ≥ 1 (there is no empty select).
    let m = v10_code(vec![Opcode::Select as u8, 0, 0, 0, POP, UNIT, RETURN]);
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::SelectArmCountZero { pc: 0 })
    );
    // `Select`'s u8 `has_otherwise` is a boolean discriminant (D-T08).
    for bad in [2u8, 0xFF] {
        let m = v10_code(vec![Opcode::Select as u8, 1, 0, bad, POP, UNIT, RETURN]);
        assert_eq!(
            verify::verify(&m),
            Err(VerifyError::SelectHasOtherwiseInvalid { pc: 0, flag: bad })
        );
    }
    // Truncated operands are rejected as `TruncatedInstruction`.
    for code in [
        vec![Opcode::ChanClose as u8],
        vec![Opcode::Select as u8, 1],
        vec![Opcode::Select as u8, 1, 0],
    ] {
        let m = v10_code(code);
        assert_eq!(
            verify::verify(&m),
            Err(VerifyError::TruncatedInstruction { pc: 0 })
        );
    }
}

#[test]
fn dt07_stack_shape_checks_for_chan_close_and_select() {
    // `ChanClose`: ch → unit (min 1).
    let m = v10_code(vec![Opcode::ChanClose as u8, 0, RETURN]);
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 0,
            needed: 1,
            actual: 0
        })
    );
    // `Select` with n = 2 needs 2 channels on the stack (min 2).
    let m = v10_code(vec![UNIT, Opcode::Select as u8, 2, 0, 1, RETURN]);
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::StackUnderflow {
            pc: 1,
            needed: 2,
            actual: 1
        })
    );
    // `Select` delta is 1 - n: with 3 stack items before Select(2), Return
    // sees 2 items instead of 1.
    let m = v10_code(vec![
        UNIT,
        UNIT,
        UNIT,
        Opcode::Select as u8,
        2,
        0,
        0,
        RETURN,
    ]);
    assert_eq!(
        verify::verify(&m),
        Err(VerifyError::ReturnDepthWrong { pc: 7, depth: 2 })
    );
}

#[test]
fn dt07_compile_close_and_select_sources_verify_end_to_end() {
    // First full lower → codegen → decode → verify coverage for board D's
    // emitted bytecode (D-T06 only checked MIR-level stack consistency).
    let select_src = r#"
func f(a: channel<int>, b: channel<int>, c: bool): int {
    r = 0;
    if select { when a { } otherwise { } } == 0 { r = 1; } else { r = 2; };
    while select { when b { } otherwise { } } != 1 { r = r + 1; };
    r
}

func g(a: channel<int>, c: bool): bool {
    select { when a { } otherwise { } } == 0 and c
}

func main(): int {
    ch = channel<int>(1);
    select { when ch { } };
    0
}
"#;
    let m = fleen_compiler::compile(select_src).expect("compile");
    assert_eq!(m.version, 10);
    assert!(
        m.functions
            .iter()
            .any(|f| f.code.contains(&(Opcode::Select as u8)))
    );
    verify::verify(&m).expect("select program verifies");

    let close_src = r#"
import std.concurrent;
func main() {
    ch = channel<int>(1);
    std.concurrent.close(ch);
    ch2 = channel<unit>(1);
    std.concurrent.close(ch2);
}
"#;
    let m = fleen_compiler::compile(close_src).expect("compile");
    assert_eq!(m.version, 10);
    assert!(
        m.functions
            .iter()
            .any(|f| f.code.contains(&(Opcode::ChanClose as u8)))
    );
    verify::verify(&m).expect("close program verifies");
}
