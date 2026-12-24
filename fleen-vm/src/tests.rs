//! Unit tests for the VM: hand-written bytecode modules.

use super::diag::line_col;
use super::error::{RuntimeError, RuntimeErrorKind};
use super::value::{MapKey, PayloadKind, Value};
use super::vm::Vm;
use fleen_compiler::codegen::{
    Const, ConstId, EnumDefMeta, EnumVariantDefMeta, FieldTypeTag, Func, FuncId, MODULE_VERSION,
    Module, Opcode, SpanEntry,
};

fn enc(ops: &[(Opcode, Vec<u8>)]) -> Box<[u8]> {
    let mut code = Vec::new();
    for (op, args) in ops {
        code.push(*op as u8);
        code.extend_from_slice(args);
    }
    code.into_boxed_slice()
}

fn u16b(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn u32b(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn func(code: Box<[u8]>, params: u16, locals: u16) -> Func {
    Func {
        name: ConstId(0),
        params,
        locals,
        code,
        span_map: Box::new([]),
        is_builtin: false,
    }
}

fn module_with_entry(entry_code: Box<[u8]>) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(entry_code, 0, 0)],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn returns_const() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(42)],
        functions: vec![func(
            enc(&[(Opcode::Const, u32b(0)), (Opcode::Return, vec![])]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(42));
}

#[test]
fn int_add_and_store_local() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(3)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(0)),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::LoadLocal, u16b(0)),
                (Opcode::Const, u32b(0)),
                (Opcode::IAdd, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(6));
}

#[test]
fn division_by_zero() {
    let m = module_with_entry(enc(&[
        (Opcode::Const, u32b(0)),
        (Opcode::Const, u32b(1)),
        (Opcode::IDiv, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Int(1), Const::Int(0)],
        ..m
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::DivisionByZero
    );
}

#[test]
fn call_and_return() {
    let add = func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(1)),
            (Opcode::IAdd, vec![]),
            (Opcode::Return, vec![]),
        ]),
        2,
        2,
    );
    let main = func(
        enc(&[
            (Opcode::Const, u32b(0)),
            (Opcode::Const, u32b(1)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(4), Const::Int(5)],
        functions: vec![main, add],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(9));
}

#[test]
fn indirect_call() {
    let double = func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::IAdd, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
        1,
    );
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(0)),
            (Opcode::CallValue, vec![1]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(7)],
        functions: vec![main, double],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(14));
}

#[test]
fn jump_if_false() {
    let mut code = Vec::new();
    code.push(Opcode::False as u8);
    code.push(Opcode::JumpIfFalse as u8);
    code.extend_from_slice(&12u16.to_le_bytes()); // → Const 2
    code.push(Opcode::Const as u8);
    code.extend_from_slice(&u32b(0));
    code.push(Opcode::Jump as u8);
    code.extend_from_slice(&17u16.to_le_bytes()); // → Return
    code.push(Opcode::Const as u8); // offset 12:
    code.extend_from_slice(&u32b(1));
    code.push(Opcode::Return as u8);
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(1), Const::Int(2)],
        functions: vec![func(code.into_boxed_slice(), 0, 0)],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(2));
}

#[test]
fn immutable_global_rejected() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Int(1)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(0)),
                (Opcode::StoreGlobal, u16b(0)),
                (Opcode::Unit, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![fleen_compiler::codegen::Global {
            name: ConstId(0),
            mutable: false,
        }],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ImmutableGlobal(fleen_compiler::codegen::GlobalId(0))
    );
}

// ---------------------------------------------------------------------------
// 0.0.5 T05: pointer opcodes pass the version-5 gate, but their VM execution
// lands with T06 — each dispatch arm must report `Unimplemented` rather than
// silently mis-executing or ignoring the instruction.
// ---------------------------------------------------------------------------

#[test]
fn v5_module_runs_pre_v5_instruction_streams() {
    // The version-5 gate accepts a module whose body uses no v5 opcode.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        ..v2_module(enc(&[(Opcode::Unit, vec![]), (Opcode::Return, vec![])]))
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Unit));
}

#[test]
fn v6_addr_of_local_load_store_roundtrip() {
    // T06: `AddrOf` promotes local slot 0 to a stable heap cell; a pointer
    // handle loads/stores through it. The function stores 42, writes 43
    // through the pointer, and returns the value read back.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(42), Const::Int(1)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 42
                (Opcode::StoreLocal, u16b(0)), // slot0 = 42
                (Opcode::AddrOf, u16b(0)),     // promote slot0, push ptr
                (Opcode::StoreLocal, u16b(1)), // slot1 = ptr
                (Opcode::LoadLocal, u16b(1)),  // push ptr
                (Opcode::LoadPtr, vec![]),     // push 42
                (Opcode::Const, u32b(2)),      // push 1
                (Opcode::IAdd, vec![]),        // 43
                (Opcode::LoadLocal, u16b(1)),  // push ptr
                (Opcode::StorePtr, vec![]),    // *ptr = 43
                (Opcode::LoadLocal, u16b(1)),  // push ptr
                (Opcode::LoadPtr, vec![]),     // push 43
                (Opcode::Return, vec![]),
            ]),
            0,
            2,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(43)));
}

#[test]
fn v6_promotion_is_transparent_to_local_access() {
    // A normal local write after `AddrOf` must land in the cell (a pointer
    // sees it) and a normal local read must read the cell, so the value
    // before and after promotion is unchanged.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(42), Const::Int(43)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 42
                (Opcode::StoreLocal, u16b(0)), // slot0 = 42
                (Opcode::AddrOf, u16b(0)),     // promote slot0
                (Opcode::Pop, vec![]),         // drop the ptr handle
                (Opcode::Const, u32b(2)),      // 43
                (Opcode::StoreLocal, u16b(0)), // write through the cell
                (Opcode::LoadLocal, u16b(0)),  // read through the cell
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(43)));
}

#[test]
fn v6_pointer_backstop_on_corrupted_handle() {
    // `LoadPtr` on a non-pointer value is a malformed-bytecode backstop.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(7)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::LoadPtr, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::PtrExpected);

    // `StorePtr`: the top value is an int, not a pointer handle.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(7), Const::Int(9)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::Const, u32b(2)),
                (Opcode::StorePtr, vec![]),
                (Opcode::Unit, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::PtrExpected);
}

#[test]
fn v6_addr_promoted_local_survives_suspend_resume() {
    // T06 note: `Value::Cell` must keep frames movable — the promoted cell is
    // an `Rc` heap cell, not a stack index, so it survives a suspend snapshot.
    // The worker takes `addr` of a local, suspends, resumes at a different
    // depth, and reads through the pointer.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(40), Const::Int(1)],
        functions: vec![
            func(
                enc(&[(Opcode::Unit, vec![]), (Opcode::Return, vec![])]),
                0,
                0,
            ),
            func(
                enc(&[
                    (Opcode::Const, u32b(1)),      // 40
                    (Opcode::StoreLocal, u16b(0)), // slot0 = 40
                    (Opcode::AddrOf, u16b(0)),     // promote slot0
                    (Opcode::StoreLocal, u16b(1)), // slot1 = ptr
                    (Opcode::LoadLocal, u16b(1)),  // push ptr
                    (Opcode::LoadPtr, vec![]),     // push 40
                    (Opcode::Const, u32b(2)),      // push 1
                    (Opcode::IAdd, vec![]),        // 41
                    (Opcode::Return, vec![]),
                ]),
                0,
                2,
            ),
        ],
        globals: vec![],
        entry: FuncId(0),
    };
    let mut vm = Vm::new(m);
    vm.call(FuncId(1), 0).unwrap();
    // Const, StoreLocal(0), AddrOf(0), StoreLocal(1) — suspend after the ptr
    // is stored, before the load-through-pointer reads it.
    for _ in 0..4 {
        vm.step().unwrap();
    }
    let frame = vm.suspend_top_frame(14).unwrap();
    match &frame.locals[0] {
        Value::Cell(cell) => assert_eq!(*cell.borrow(), Value::Int(40)),
        other => panic!("slot0 must be a promoted Cell, got {other:?}"),
    }
    assert!(matches!(&frame.locals[1], Value::Ptr(_)));
    // Pollute the stack depth so the resume cannot reuse the old base; the
    // cell handle travels with the snapshot rather than as a stack index.
    vm.stack.push(Value::Int(-1));
    vm.resume_frame(frame).unwrap();
    drive_frames(&mut vm).unwrap();
    assert_eq!(vm.stack.pop().unwrap(), Value::Int(41));
}

#[test]
fn v6_addr_of_global_roundtrip_and_transparency() {
    // T06 bit-15 path: `AddrOf` on a global id promotes the global's slot to
    // a stable cell; plain global loads/stores dereference it and the pointer
    // opcodes write/read through it, so the value is consistent across the
    // plain name and the pointer.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(42),
            Const::Int(1),
            Const::Int(43),
        ],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),       // 42
                (Opcode::StoreGlobal, u16b(0)), // g = 42
                (Opcode::AddrOf, u16b(0x8000)), // promote global 0 (bit 15), push ptr
                (Opcode::StoreLocal, u16b(0)),  // slot0 = &g
                (Opcode::LoadGlobal, u16b(0)),  // plain global read sees the cell
                (Opcode::Const, u32b(3)),       // 43
                (Opcode::StoreGlobal, u16b(0)), // plain global write lands in the cell
                (Opcode::LoadLocal, u16b(0)),   // push &g
                (Opcode::LoadPtr, vec![]),      // ptr sees 43
                (Opcode::Const, u32b(2)),       // 1
                (Opcode::IAdd, vec![]),         // 44
                (Opcode::LoadLocal, u16b(0)),   // push &g
                (Opcode::StorePtr, vec![]),     // *&g = 44
                (Opcode::LoadGlobal, u16b(0)),  // plain global read -> 44
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![fleen_compiler::codegen::Global {
            name: ConstId(0),
            mutable: true,
        }],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(44)));
}

#[test]
fn v6_field_write_through_promoted_struct() {
    // `addr s` promotes a struct local's slot; a plain field write
    // (`SetFieldLocal`) must dereference the cell and mutate the struct
    // inside it (the with_slot_mut path), so the promoted slot and the
    // pointer stay consistent.
    let code: Vec<u8> = [
        vec![Opcode::Const as u8],
        u32b(1).to_vec(), // 1
        vec![Opcode::Const as u8],
        u32b(2).to_vec(),                    // 2
        vec![Opcode::StructNew as u8, 0, 0], // struct {1, 2}
        vec![Opcode::StoreLocal as u8, 0, 0],
        vec![Opcode::AddrOf as u8, 0, 0], // promote slot 0
        vec![Opcode::Pop as u8],          // drop the ptr handle
        vec![Opcode::Const as u8],
        u32b(3).to_vec(),                              // 9
        vec![Opcode::SetFieldLocal as u8, 0, 0, 0, 0], // s.a = 9 (through the cell)
        vec![Opcode::LoadLocal as u8, 0, 0],
        vec![Opcode::GetField as u8, 0, 0],
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 5,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(1),
            Const::Int(2),
            Const::Int(9),
        ],
        functions: vec![func(code.into_boxed_slice(), 0, 1)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(9)));
}

#[test]
fn v6_element_write_through_promoted_array() {
    // `addr a` promotes an array local's slot; a plain element write
    // (`ArrSetLocal`) dereferences the cell (the with_slot_mut path), so the
    // element write lands in the cell and a subsequent read sees it.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(99),
            Const::Int(0),
        ],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),       // 10
                (Opcode::Const, u32b(2)),       // 20
                (Opcode::ArrNew, u16b(2)),      // a = [10, 20]
                (Opcode::StoreLocal, u16b(0)),  // slot0 = a
                (Opcode::AddrOf, u16b(0)),      // promote slot 0
                (Opcode::Pop, vec![]),          // drop the ptr handle
                (Opcode::Const, u32b(3)),       // 99
                (Opcode::Const, u32b(4)),       // 0 (index)
                (Opcode::ArrSetLocal, u16b(0)), // a[0] = 99 (through the cell)
                (Opcode::LoadLocal, u16b(0)),   // push a (through the cell)
                (Opcode::Const, u32b(4)),       // 0
                (Opcode::ArrGet, vec![]),       // a[0] -> 99
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(99)));
}

#[test]
fn v6_move_local_on_promoted_slot() {
    // `move x` on an addr-promoted slot moves the pointee out of the cell
    // (the cell stays as the slot marker, now holding Unit) and pushes it —
    // the MoveLocal Cell arm.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(42)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 42
                (Opcode::StoreLocal, u16b(0)), // x = 42
                (Opcode::AddrOf, u16b(0)),     // promote slot 0
                (Opcode::StoreLocal, u16b(1)), // slot1 = &x
                (Opcode::MoveLocal, u16b(0)),  // move x (42) out of the cell
                (Opcode::Return, vec![]),      // 42
            ]),
            0,
            2,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(42)));
}

#[test]
fn v6_clone_local_on_promoted_slot() {
    // `clone x` on an addr-promoted slot reads through the cell (CloneLocal
    // dereferences it) and pushes the value — same as LoadLocal.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(42)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 42
                (Opcode::StoreLocal, u16b(0)), // x = 42
                (Opcode::AddrOf, u16b(0)),     // promote slot 0
                (Opcode::Pop, vec![]),         // drop the ptr handle
                (Opcode::CloneLocal, u16b(0)), // clone x -> 42
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(42)));
}

#[test]
fn v6_addr_idempotent_same_cell() {
    // `addr x` twice reuses the same promoted cell: a write through the first
    // pointer is visible through the second (promote_slot's already-Cell arm).
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(42), Const::Int(99)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 42
                (Opcode::StoreLocal, u16b(0)), // x = 42
                (Opcode::AddrOf, u16b(0)),     // promote slot 0 -> p1
                (Opcode::StoreLocal, u16b(1)), // slot1 = p1
                (Opcode::AddrOf, u16b(0)),     // promote again -> p2 (same cell)
                (Opcode::StoreLocal, u16b(2)), // slot2 = p2
                (Opcode::Const, u32b(2)),      // 99
                (Opcode::LoadLocal, u16b(1)),  // push p1
                (Opcode::StorePtr, vec![]),    // *p1 = 99
                (Opcode::LoadLocal, u16b(2)),  // push p2
                (Opcode::LoadPtr, vec![]),     // read *p2 -> 99
                (Opcode::Return, vec![]),
            ]),
            0,
            3,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(99)));
}

#[test]
fn v6_clone_container_with_ptr_rejected() {
    // A `ptr` buried in an array would alias the cell on copy; `CloneLocal`
    // must reject it (`PtrNotClonable`) rather than silently Rc-bump the
    // handle (the deep_fork backstop, mirroring Future/Channel).
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 5,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),      // 1
                (Opcode::StoreLocal, u16b(0)), // x = 1
                (Opcode::AddrOf, u16b(0)),     // promote slot 0, push p
                (Opcode::ArrNew, u16b(1)),     // [p]
                (Opcode::StoreLocal, u16b(1)), // slot1 = [p]
                (Opcode::CloneLocal, u16b(1)), // clone [p] -> PtrNotClonable
                (Opcode::Return, vec![]),
            ]),
            0,
            2,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::PtrNotClonable);
}

// ---------------------------------------------------------------------------
// 0.0.2 U07/U09: v2 opcodes. U07 locked their loud failure while only encoded;
// U09 replaces that with real dispatch — the per-opcode behavior now lives in
// the dedicated execution tests below. What remains here is the module-level
// gate: version 2 runs v1 instruction streams, unknown versions are rejected.
// ---------------------------------------------------------------------------

fn v2_module(code: Box<[u8]>) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(code, 0, 0)],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn v2_module_gate() {
    // A v2 module whose body contains only v1 instructions still runs:
    // `run` accepts module versions {1, 2}.
    let m = v2_module(enc(&[(Opcode::Unit, vec![]), (Opcode::Return, vec![])]));
    assert_eq!(Vm::new(m).run(), Ok(Value::Unit));

    // `ToStr` (0xA5, U13) is executed.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(7)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::ToStr, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert!(matches!(Vm::new(m).run(), Ok(Value::Str(_))));

    // Unknown module versions are rejected before execution. v10 stopped
    // being a future version in 0.1.0 A-T11 (the run gate widened to
    // 1..=10 for the tuple opcodes), so probe v11.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 11,
        ..v2_module(enc(&[(Opcode::Return, vec![])]))
    };
    assert_eq!(
        Vm::new(m).run(),
        Err(RuntimeError::new(RuntimeErrorKind::UnsupportedVersion(11)))
    );
}

// ---------------------------------------------------------------------------
// 0.0.2 U09: box / ref execution (BYTECODE.md §5.9).
// ---------------------------------------------------------------------------

#[test]
fn box_alloc_and_deref_roundtrip() {
    // box 42; deref b → 42 (the box stays below the pushed copy).
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::AllocBox, vec![]),
        (Opcode::DerefBox, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(42)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(42));
}

#[test]
fn box_deref_read_leaves_box_on_stack() {
    // `b → b v`: after DerefBox the box is still underneath, so a second
    // read works — pinning the peek (not pop) contract.
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::AllocBox, vec![]),
        (Opcode::DerefBox, vec![]),
        (Opcode::Pop, vec![]),
        (Opcode::DerefBox, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(9)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(9));
}

#[test]
fn nested_box_deref_reads_through() {
    // box box 42 → two DerefBox reach 42; nested boxes clone deeply.
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::AllocBox, vec![]),
        (Opcode::AllocBox, vec![]),
        (Opcode::DerefBox, vec![]),
        (Opcode::DerefBox, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(42)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(42));
}

#[test]
fn store_deref_box_writes_through_handle() {
    // MakeRefLocal + StoreDerefBox: the write lands in the handle's target
    // slot — the only form of `StoreDerefBox` with persistent effect.
    // (The compiler's own deref-write lowering emits AllocBox+StoreLocal;
    // this pins the opcode's value-level contract for hand-written modules.)
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(7)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::AllocBox, vec![]),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::MakeRefLocal, u16b(0)),
                (Opcode::Const, u32b(2)),
                (Opcode::StoreDerefBox, vec![]),
                (Opcode::LoadLocal, u16b(0)),
                (Opcode::DerefBox, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(7));
}

#[test]
fn clone_box_is_independent_after_write() {
    // b = box 1; c = clone b; write b (AllocBox+StoreLocal, the compiler's
    // deref-write shape); deref c must still be 1.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(99)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::AllocBox, vec![]),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::CloneLocal, u16b(0)),
                (Opcode::StoreLocal, u16b(1)),
                (Opcode::Const, u32b(2)),
                (Opcode::AllocBox, vec![]),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::LoadLocal, u16b(1)),
                (Opcode::DerefBox, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            2,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(1));
}

#[test]
fn clone_box_copies_pointee_deeply() {
    // c = clone b must deep-copy: after the clone, writing b's box replaces
    // only b's slot — and the cloned box holds the same pointee value.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::AllocBox, vec![]),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::CloneLocal, u16b(0)),
                (Opcode::StoreLocal, u16b(1)),
                // Write through b's slot: replace the box wholesale.
                (Opcode::Const, u32b(1)),
                (Opcode::AllocBox, vec![]),
                (Opcode::StoreLocal, u16b(0)),
                // Read c.
                (Opcode::LoadLocal, u16b(1)),
                (Opcode::DerefBox, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            2,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(5));
}

// ---------------------------------------------------------------------------
// 0.0.2 U09: move / clone execution (BYTECODE.md §5.10).
// ---------------------------------------------------------------------------

#[test]
fn move_local_returns_value() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::MoveLocal, u16b(0)),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(5));
}

#[test]
fn move_local_clears_slot_to_unit() {
    // After MoveLocal the slot reads Unit — the value's release is not
    // deferred to frame destruction.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::MoveLocal, u16b(0)),
                (Opcode::Pop, vec![]),
                (Opcode::LoadLocal, u16b(0)),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Unit);
}

#[test]
fn clone_global_reads_global_slot() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Str("owned".into())],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::StoreGlobal, u16b(0)),
                (Opcode::CloneGlobal, u16b(0)),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![fleen_compiler::codegen::Global {
            name: ConstId(0),
            mutable: true,
        }],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("owned".into()));
}

// ---------------------------------------------------------------------------
// 0.0.2 U09: ref handles — forwarding, dereferencing at consumption points.
// ---------------------------------------------------------------------------

#[test]
fn ref_handle_forwards_through_call_chain() {
    // main passes a handle to f; f's slot holds the handle, and f passing it
    // on must FORWARD the original (MakeRefLocal on a slot that already
    // holds one re-pushes it) — g's CloneLocal deep-copies the ultimate
    // target, not an intermediate handle.
    let f = func(
        enc(&[
            (Opcode::MakeRefLocal, u16b(0)),
            (Opcode::Call, u16b(2)),
            (Opcode::Return, vec![]),
        ]),
        1,
        1,
    );
    let g = func(
        enc(&[(Opcode::CloneLocal, u16b(0)), (Opcode::Return, vec![])]),
        1,
        1,
    );
    let main = func(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::MakeRefLocal, u16b(0)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
        functions: vec![main, f, g],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("hi".into()));
}

#[test]
fn eq_dereferences_borrow_handles() {
    // `s == "hi"` with s a borrowed parameter: Eq must compare the target,
    // not the handles (derived PartialEq on Ref is tests-only).
    let f = func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(1)),
            (Opcode::Eq, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
        1,
    );
    let main = func(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::MakeRefLocal, u16b(0)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
        functions: vec![main, f],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));
}

#[test]
fn eq_compares_box_pointees() {
    // Two separately allocated boxes with equal pointees compare equal
    // (BYTECODE.md §3.2), exercising DupDeep on a Boxed operand.
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::AllocBox, vec![]),
        (Opcode::DupDeep, vec![]),
        (Opcode::Eq, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(3)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));
}

#[test]
fn print_builtin_dereferences_handle_argument() {
    // print(s) with a borrowed argument must print the target, not `<ref>`.
    let print_fn = Func {
        name: ConstId(0),
        params: 1,
        locals: 1,
        code: Box::new([]),
        span_map: Box::new([]),
        is_builtin: true,
    };
    let main = func(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::MakeRefLocal, u16b(0)),
            (Opcode::Call, u16b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![
            Const::Str("print".into()),
            Const::Str("x".into()),
            Const::Int(0),
        ],
        functions: vec![main, print_fn],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(0));
}

// ---------------------------------------------------------------------------
// 0.0.2 U09: Result execution (BYTECODE.md §5.11). The `?` / choose-Result
// lowering shape is `<r> Dup/DupDeep IsErr JumpIfTrue L_err` — IsErr pops the
// duplicate, the matching Unwrap consumes the original on each branch.
// ---------------------------------------------------------------------------

/// `<payload>; Pack<k>; DupDeep; IsErr; JumpIfTrue L; Unwrap<other>; Return;
/// L: Unwrap<k>; Return` — round-trips the payload through the branch shape.
fn result_branch_module(payload: Const, pack: Opcode, unwrap_err_branch: Opcode) -> Module {
    let consts = vec![Const::Str("main".into()), payload];
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: consts,
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (pack, vec![]),
                (Opcode::DupDeep, vec![]),
                (Opcode::IsErr, vec![]),
                // Jump target 13 = the L_err `Unwrap<other>` below.
                (Opcode::JumpIfTrue, u16b(13)),
                (Opcode::UnwrapOk, vec![]),
                (Opcode::Return, vec![]),
                (unwrap_err_branch, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn result_ok_roundtrip_through_branch_shape() {
    let m = result_branch_module(Const::Int(5), Opcode::PackOk, Opcode::UnwrapErr);
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(5));
}

#[test]
fn result_err_roundtrip_through_branch_shape() {
    let m = result_branch_module(
        Const::Str("boom".into()),
        Opcode::PackErr,
        Opcode::UnwrapErr,
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("boom".into()));
}

#[test]
fn unwrap_mismatch_is_defensive_error() {
    // UnwrapOk on Err / UnwrapErr on Ok fire ResultMismatch — the branch
    // jumps make this unreachable from compiled code, the VM must not
    // silently degrade.
    let ok_then_unwrap_err = enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::PackOk, vec![]),
        (Opcode::UnwrapErr, vec![]),
        (Opcode::Return, vec![]),
    ]);
    let m = v2_module(ok_then_unwrap_err);
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        ..m
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ResultMismatch
    );

    let err_then_unwrap_ok = enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::PackErr, vec![]),
        (Opcode::UnwrapOk, vec![]),
        (Opcode::Return, vec![]),
    ]);
    let m = v2_module(err_then_unwrap_ok);
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        ..m
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ResultMismatch
    );
}

#[test]
fn is_err_classifies_variants() {
    let ok_case = enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::PackOk, vec![]),
        (Opcode::IsErr, vec![]),
        (Opcode::Return, vec![]),
    ]);
    let m = v2_module(ok_case);
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(false));

    let err_case = enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::PackErr, vec![]),
        (Opcode::IsErr, vec![]),
        (Opcode::Return, vec![]),
    ]);
    let m = v2_module(err_case);
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));
}

#[test]
fn borrow_out_of_range_is_defensive() {
    // A handle whose target left the live stack fires BorrowOutOfRange at
    // the consumption point. The compiler cannot produce this (typeck keeps
    // handles below the current frame and they cannot be stored), so it is
    // built by hand: `f` stores a handle to its own slot into a global and
    // returns — the frame truncation destroys the target, and `main`'s
    // later DupDeep dereference must fail loudly instead of reading garbage.
    let f = func(
        enc(&[
            (Opcode::MakeRefLocal, u16b(2)),
            (Opcode::StoreGlobal, u16b(0)),
            (Opcode::Unit, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
        3,
    );
    let main = func(
        enc(&[
            (Opcode::Call, u16b(1)),
            (Opcode::CloneGlobal, u16b(0)),
            (Opcode::DupDeep, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into())],
        functions: vec![main, f],
        globals: vec![fleen_compiler::codegen::Global {
            name: ConstId(0),
            mutable: true,
        }],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::BorrowOutOfRange
    );
}

#[test]
fn dup_deep_on_handle_copies_target() {
    // DupDeep with a handle on top must push a copy of the handle's target,
    // never the handle itself (the clone of a borrowed value). Returns the
    // copied target directly — a returned handle would read as `<ref>`.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::MakeRefLocal, u16b(0)),
                (Opcode::DupDeep, vec![]),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("hi".into()));
}

#[test]
fn ord_dereferences_borrow_handles() {
    // `s < "hi"` with s a borrowed parameter: Lt must compare the target
    // strings, same discipline as Eq.
    let f = func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(1)),
            (Opcode::Lt, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
        1,
    );
    let main = func(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::MakeRefLocal, u16b(0)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
        functions: vec![main, f],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(false));
}

#[test]
fn eq_ok_vs_err_is_false() {
    // Ok(5) and Err(5) are never equal, even with identical payloads
    // (BYTECODE.md §3.2: the variant is part of the value's identity).
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::PackOk, vec![]),
        (Opcode::Const, u32b(1)),
        (Opcode::PackErr, vec![]),
        (Opcode::Eq, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(false));
}

#[test]
fn store_deref_box_consumes_its_box_operand() {
    // Plain-Boxed path (no handle): StoreDerefBox writes the pointee of the
    // box it pops and then *discards that box* — the original box below is
    // untouched. The compiler no longer emits this opcode, but the
    // value-level contract must hold for hand-written modules.
    let m = v2_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::AllocBox, vec![]),
        // DupDeep clones the box; the write below lands in the clone.
        (Opcode::DupDeep, vec![]),
        (Opcode::Const, u32b(2)),
        (Opcode::StoreDerefBox, vec![]),
        // The operand was discarded; the original still reads 1.
        (Opcode::DerefBox, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(7)],
        ..m
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(1));
}

#[test]
fn handle_discipline_enforced_at_runtime() {
    // Boxing or packing a borrow handle fires BorrowOutOfRange in *any*
    // build (unreachable from compiled code; the backstop exists because
    // `fleen-verify` has no value-type view of the stack).
    for (op, name) in [
        (Opcode::AllocBox, "AllocBox"),
        (Opcode::PackOk, "PackOk"),
        (Opcode::PackErr, "PackErr"),
    ] {
        let code = enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::MakeRefLocal, u16b(0)),
            (op, vec![]),
            (Opcode::Return, vec![]),
        ]);
        let m = Module {
            struct_defs: Vec::new(),
            enum_defs: Vec::new(),
            version: 2,
            constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
            functions: vec![func(code, 0, 1)],
            globals: vec![],
            entry: FuncId(0),
        };
        assert_eq!(
            Vm::new(m).run().unwrap_err().kind,
            RuntimeErrorKind::BorrowOutOfRange,
            "{name} on a borrow handle must fail loudly"
        );
    }
}

// ---------------------------------------------------------------------------
// 0.0.2 U08: Value ownership representation (BYTECODE.md §3.2). Strings are
// exclusively owned now; `Boxed`/`Ref`/`Ok`/`Err` are defined ahead of U09's
// instruction dispatch, which is the only place that can produce them.
// ---------------------------------------------------------------------------

#[test]
fn value_display_new_variants() {
    // `Boxed` prints the inner value; `Ref` is opaque; Result payloads are
    // wrapped in `Ok(...)` / `Err(...)` (TICKETS U08).
    assert_eq!(Value::Boxed(Box::new(Value::Int(3))).to_string(), "3");
    assert_eq!(Value::Ref { base: 0, slot: 1 }.to_string(), "<ref>");
    assert_eq!(Value::Ok(Box::new(Value::Int(1))).to_string(), "Ok(1)");
    assert_eq!(
        Value::Err(Box::new(Value::Str("boom".into()))).to_string(),
        "Err(boom)"
    );
}

#[test]
fn value_partial_eq_and_clone_semantics() {
    // `Str` still compares by content under `Box<str>` — the switch from
    // shared-reference strings must not change v1 equality behavior.
    assert_eq!(Value::Str("a".into()), Value::Str("a".into()));
    // `Boxed` compares the inner value (Rust `Box: PartialEq`), matching
    // the `Eq` semantics specified in BYTECODE.md §3.2.
    assert_eq!(
        Value::Boxed(Box::new(Value::Int(1))),
        Value::Boxed(Box::new(Value::Int(1)))
    );
    // Nested boxes clone deeply and stay structurally equal (mutation paths
    // such as `StoreDerefBox` arrive with U09; this pins the derive
    // behavior the `Eq` instruction will build on).
    let nested = Value::Boxed(Box::new(Value::Boxed(Box::new(Value::Str("deep".into())))));
    assert_eq!(nested, nested.clone());
}

#[test]
fn reserved_error_display_messages() {
    // U08 pre-reserves these two variants for U09's dispatch; pin their
    // user-facing text so a wording change is a deliberate act. The
    // `ResultMismatch` message stays variant-symmetric: U09 fires it for
    // `UnwrapErr` on `Ok` too.
    assert_eq!(
        RuntimeError::new(RuntimeErrorKind::ResultMismatch).to_string(),
        "unwrap opcode applied to mismatched Result variant"
    );
    assert_eq!(
        RuntimeError::new(RuntimeErrorKind::BorrowOutOfRange).to_string(),
        "borrow handle out of range"
    );
}

#[test]
fn string_return_through_call() {
    // Strings now flow through `Return` under exclusive ownership; the old
    // return plumbing cloned the value on every call, which would have
    // become a hidden deep copy. Behavior is unchanged — this pins it.
    let f = func(
        enc(&[(Opcode::Const, u32b(1)), (Opcode::Return, vec![])]),
        0,
        0,
    );
    let main = func(
        enc(&[(Opcode::Call, u16b(1)), (Opcode::Return, vec![])]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Str("main".into()), Const::Str("hi".into())],
        functions: vec![main, f],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("hi".into()));
}

// ---------------------------------------------------------------------------
// 0.0.2 U10: diagnostics — runtime errors carry source location.
// ---------------------------------------------------------------------------

#[test]
fn runtime_error_carries_source_span() {
    let src = "func main(): int {\n    a = 1;\n    b = 0;\n    q = a / b;\n    q\n}\n";
    let err = Vm::new(fleen_compiler::compile(src).unwrap())
        .run()
        .unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::DivisionByZero);
    let (start, end) = err.span.expect("span_map must supply a span");
    // Binary expression AST nodes carry no span of their own (`Expr::span`
    // delegates to the lhs), so the `IDiv` instruction records `a`, not the
    // whole `a / b`. Widening that span is a compiler-side change (TICKETS
    // U10 implementation notes); this pins today's contract so widening it
    // later is a deliberate act.
    assert_eq!(&src[start as usize..end as usize], "a");
    // 1-based line/column of the span start (`a` of `a / b` on line 4).
    assert_eq!(line_col(src, start), (4, 9));
    assert_eq!(err.func.as_deref(), Some("main"));
    assert!(err.pc.is_some());
}

#[test]
fn call_path_error_span_points_at_call_site() {
    // `CallDepthExceeded` surfaces before the callee's frame is pushed, and
    // `Call`/`CallValue` rewind the caller's ip on failure, so the location
    // comes from the caller's frame: the deepest recursive call site, not
    // the callee's body and not the instruction after the call.
    let src = concat!(
        "func f(n: int): int {\n",
        "    if n <= 0 { 0 } else { f(n - 1) }\n",
        "}\n",
        "func main(): int {\n",
        "    f(100000)\n",
        "}\n",
    );
    let err = Vm::new(fleen_compiler::compile(src).unwrap())
        .run()
        .unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::CallDepthExceeded);
    let (start, end) = err.span.expect("span attached");
    // Same lhs-span convention as `runtime_error_carries_source_span`: the
    // `Call` instruction records the callee expression's head, here `f`.
    assert_eq!(&src[start as usize..end as usize], "f");
    assert_eq!(err.func.as_deref(), Some("f"));
}

#[test]
fn call_path_error_picks_the_call_entry_not_the_next_instruction() {
    // Regression for the U10 review finding: the caller's ip is advanced
    // past the `Call` before `call` runs, so without the rewind the span
    // lookup (`closest entry at or before ip`) would land on the *next*
    // instruction's entry. Synthetic spans make the two entries
    // distinguishable: the call site's span is (7, 8), the following
    // `Const`'s is (20, 21); the error must report the former.
    let builtin = Func {
        name: ConstId(1),
        params: 0,
        locals: 0,
        code: Box::new([]),
        span_map: Box::new([]),
        is_builtin: true,
    };
    let main_code = enc(&[
        (Opcode::Call, u16b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::Return, vec![]),
    ]);
    let main_fn = Func {
        name: ConstId(0),
        params: 0,
        locals: 0,
        code: main_code,
        span_map: Box::new([
            SpanEntry {
                offset: 0,
                start: 7,
                end: 8,
            },
            SpanEntry {
                offset: 3,
                start: 20,
                end: 21,
            },
        ]),
        is_builtin: false,
    };
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 2,
        constants: vec![
            Const::Str("main".into()),
            Const::Str("nope".into()),
            Const::Int(1),
        ],
        functions: vec![main_fn, builtin],
        globals: vec![],
        entry: FuncId(0),
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::UnknownBuiltin("nope".into()));
    // The call site's span, not the following `Const`'s.
    assert_eq!(err.span, Some((7, 8)));
    // The ip was rewound to the `Call` itself.
    assert_eq!(err.pc, Some(0));
}

#[test]
fn error_without_span_map_entries_degrades() {
    // Hand-written v1-style module (empty span_map): no span, but the
    // function name and pc are still attached and nothing panics.
    let m = module_with_entry(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::IDiv, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        // Const 0 stays the function's name so `func` can be attached.
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(0)],
        ..m
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::DivisionByZero);
    assert_eq!(err.span, None);
    assert_eq!(err.func.as_deref(), Some("main"));
    // The failing `IDiv` sits at offset 10 (two 5-byte `Const` instructions).
    assert_eq!(err.pc, Some(10));
}

#[test]
fn unsupported_version_has_no_location() {
    // No frame is ever pushed, so no location can be attached.
    // Probe v11 now that v10 is accepted (0.1.0 A-T11 widened the gate to
    // 1..=10 for the tuple opcodes).
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 11,
        ..v2_module(enc(&[(Opcode::Return, vec![])]))
    };
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(
        err,
        RuntimeError::new(RuntimeErrorKind::UnsupportedVersion(11))
    );
}

// ---------------------------------------------------------------------------
// 0.0.3 V02: structs. Value::Struct semantics: fields are copied out
// (GetField), overwrites release the old field, deep clone independence,
// and defensive failures for shape violations legal bytecode never emits.
// ---------------------------------------------------------------------------

fn fleenc_struct_def(n: usize) -> fleen_compiler::codegen::StructDefMeta {
    fleen_compiler::codegen::StructDefMeta {
        field_types: vec![fleenc_int_tag(); n].into_boxed_slice(),
    }
}

fn fleenc_int_tag() -> fleen_compiler::codegen::FieldTypeTag {
    fleen_compiler::codegen::FieldTypeTag::Int
}

#[test]
fn struct_field_copy_independence() {
    // p = {1, 2}; q = p (Copy struct → LoadLocal); q.a = 9; p.a must stay 1.
    // main returns p.a via GetField(0).
    let code: Vec<u8> = [
        vec![Opcode::Const as u8],
        u32b(1).to_vec(), // 1
        vec![Opcode::Const as u8],
        u32b(1).to_vec(), // 1
        vec![Opcode::StructNew as u8, 0, 0],
        vec![Opcode::StoreLocal as u8, 0, 0], // p (slot 0)
        vec![Opcode::LoadLocal as u8, 0, 0],  // q = p (Copy load)
        vec![Opcode::StoreLocal as u8, 1, 0], // q (slot 1)
        vec![Opcode::Const as u8],
        u32b(1).to_vec(), // 9
        vec![Opcode::Const as u8],
        u32b(1).to_vec(),
        vec![Opcode::StructNew as u8, 0, 0],  // {9, 9}
        vec![Opcode::StoreLocal as u8, 1, 0], // q = {9, 9}
        vec![Opcode::LoadLocal as u8, 0, 0],  // p
        vec![Opcode::GetField as u8, 0, 0],   // p.a
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(9)],
        functions: vec![func(code.into_boxed_slice(), 0, 2)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(1)));
}

#[test]
fn struct_setfield_overwrites_field() {
    // p = {1, 2}; p.a = 9; return p.a → 9 (SetFieldLocal path).
    let code: Vec<u8> = [
        vec![Opcode::Const as u8],
        u32b(1).to_vec(),
        vec![Opcode::Const as u8],
        u32b(1).to_vec(),
        vec![Opcode::StructNew as u8, 0, 0],
        vec![Opcode::StoreLocal as u8, 0, 0],
        vec![Opcode::Const as u8],
        u32b(2).to_vec(), // 9
        vec![Opcode::Dup as u8],
        vec![Opcode::SetFieldLocal as u8, 0, 0, 0, 0],
        vec![Opcode::Pop as u8],
        vec![Opcode::LoadLocal as u8, 0, 0],
        vec![Opcode::GetField as u8, 0, 0],
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(9)],
        functions: vec![func(code.into_boxed_slice(), 0, 1)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(9)));
}

#[test]
fn struct_eq_is_defensive_error() {
    // `Eq` on two struct values is a typeck-level error; a hand-written
    // module must fail loudly (TypeMismatch), not compare.
    let code: Vec<u8> = [
        vec![Opcode::True as u8],
        vec![Opcode::True as u8],
        vec![Opcode::StructNew as u8, 0, 0],
        vec![Opcode::True as u8],
        vec![Opcode::True as u8],
        vec![Opcode::StructNew as u8, 0, 0],
        vec![Opcode::Eq as u8],
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(code.into_boxed_slice(), 0, 0)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert!(matches!(
        Vm::new(m).run(),
        Err(RuntimeError {
            kind: RuntimeErrorKind::ArithTypeMismatch,
            ..
        })
    ));
}

#[test]
fn struct_new_out_of_range_id() {
    // StructNew(9) with an empty struct table (defensive; verify rejects it
    // before execution — this pins the VM backstop).
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(
            enc(&[(Opcode::StructNew, vec![9, 0]), (Opcode::Return, vec![])]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
    };
    assert!(matches!(
        Vm::new(m).run(),
        Err(RuntimeError {
            kind: RuntimeErrorKind::StructOutOfRange(9),
            ..
        })
    ));
}

#[test]
fn struct_getfield_out_of_range_offset() {
    // GetField(5) on a 2-field struct: defensive FieldOutOfRange (verify
    // cannot check offsets statically — the encoding carries no struct id).
    let code: Vec<u8> = [
        vec![Opcode::True as u8],
        vec![Opcode::True as u8],
        vec![Opcode::StructNew as u8, 0, 0],
        vec![Opcode::GetField as u8, 5, 0],
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(code.into_boxed_slice(), 0, 0)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert!(matches!(
        Vm::new(m).run(),
        Err(RuntimeError {
            kind: RuntimeErrorKind::FieldOutOfRange { index: 5, len: 2 },
            ..
        })
    ));
}

#[test]
fn struct_setfield_out_of_range_offset() {
    // SetFieldLocal(slot 0, offset 5) on a 2-field struct: defensive
    // FieldOutOfRange (verify cannot check offsets statically — the encoding
    // carries no struct id); the GetField sibling is covered above.
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(
            enc(&[
                (Opcode::True, vec![]),
                (Opcode::True, vec![]),
                (Opcode::StructNew, u16b(0)),
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::True, vec![]),
                (Opcode::SetFieldLocal, vec![0, 0, 5, 0]),
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(2)],
        enum_defs: Vec::new(),
    };
    assert!(matches!(
        Vm::new(m).run(),
        Err(RuntimeError {
            kind: RuntimeErrorKind::FieldOutOfRange { index: 5, len: 2 },
            ..
        })
    ));
}

#[test]
fn struct_deep_clone_via_dupdeep() {
    // A struct holding a box: DupDeep must deep-copy (pointee independence).
    // p = {box 1}; q = DupDeep(p); write through q's box; p's box unchanged.
    let code: Vec<u8> = [
        vec![Opcode::Const as u8],
        u32b(1).to_vec(),
        vec![Opcode::AllocBox as u8],
        vec![Opcode::StructNew as u8, 0, 0], // 1-field struct: box
        vec![Opcode::DupDeep as u8],         // q = clone p
        vec![Opcode::StoreLocal as u8, 0, 0], // p (slot 0)
        vec![Opcode::StoreLocal as u8, 1, 0], // q (slot 1)
        vec![Opcode::Const as u8],
        u32b(2).to_vec(), // 9
        vec![Opcode::AllocBox as u8],
        vec![Opcode::SetFieldLocal as u8, 1, 0, 0, 0], // q.field0 = box 9
        // Read p's box pointee: LoadLocal p (slot 0), GetField(0), DerefBox
        // leaves box copy + pointee copy; park the pointee, pop the box.
        vec![Opcode::LoadLocal as u8, 0, 0],
        vec![Opcode::GetField as u8, 0, 0],
        vec![Opcode::DerefBox as u8],
        vec![Opcode::StoreLocal as u8, 2, 0],
        vec![Opcode::Pop as u8],
        vec![Opcode::LoadLocal as u8, 2, 0],
        vec![Opcode::Return as u8],
    ]
    .concat();
    let m = Module {
        version: 3,
        constants: vec![Const::Str("main".into()), Const::Int(1), Const::Int(9)],
        functions: vec![func(code.into_boxed_slice(), 0, 3)],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: vec![fleenc_struct_def(1)],
        enum_defs: Vec::new(),
    };
    // q's write reached only q: p's pointee is still 1.
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(1)));
}

// ---------------------------------------------------------------------------
// 0.0.3 V03: arrays (bytecode v3, 0xB4–0xB8). `ArrGet` bounds failures are a
// real runtime check (D3), not a defensive backstop: `a[i]` is bounds-checked
// at runtime by design. `ArrSet*` take the array from the slot/global, so the
// operand stack only carries the value and the index (value below, index on
// top — the VM pops the index first). `CloneLocal(slot)` reads the *source*
// slot and pushes a deep copy.
// ---------------------------------------------------------------------------

fn v3_array_module(constants: Vec<Const>, code: Box<[u8]>, locals: u16) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 3,
        constants,
        functions: vec![func(code, 0, locals)],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn arr_new_get_set_execution() {
    // a = [10, 20]; a[0] = 99; return a[0] → 99.
    let m = v3_array_module(
        vec![
            Const::Str("main".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(99),
            Const::Int(0),
        ],
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::ArrNew, u16b(2)),
            (Opcode::StoreLocal, u16b(0)),
            // a[0] = 99 (array lives in slot 0; stack carries value then index)
            (Opcode::Const, u32b(3)),
            (Opcode::Const, u32b(4)),
            (Opcode::ArrSetLocal, u16b(0)),
            // return a[0]
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(4)),
            (Opcode::ArrGet, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
    );
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(99)));
}

#[test]
fn arr_len_of_new_array() {
    // `[10, 20, 30]` → ArrLen → 3. ArrLen is a peek (`a → a int`): the length
    // is pushed on top of the array, so a second slot stashes the length and
    // `Pop` drops the array below it before Return.
    let m = v3_array_module(
        vec![
            Const::Str("main".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
        ],
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::Const, u32b(3)),
            (Opcode::ArrNew, u16b(3)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::ArrLen, vec![]),
            (Opcode::StoreLocal, u16b(1)), // length → slot 1, array remains
            (Opcode::Pop, vec![]),         // drop the array
            (Opcode::LoadLocal, u16b(1)),  // length
            (Opcode::Return, vec![]),
        ]),
        2,
    );
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(3)));
}

#[test]
fn arr_get_negative_index_is_out_of_range() {
    // `a[-1]` must be an out-of-range error, never a huge usize index — the
    // sign check precedes the cast.
    let m = v3_array_module(
        vec![Const::Str("main".into()), Const::Int(10), Const::Int(-1)],
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::ArrNew, u16b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(2)), // -1
            (Opcode::ArrGet, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
    );
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::IndexOutOfRange { index: -1, len: 1 }
    );
}

#[test]
fn arr_index_out_of_range_carries_span() {
    // End-to-end: the `IndexOutOfRange` runtime error points at the whole
    // `a[5]` expression (the span now covers the closing `]`), matching the
    // design intent and the lower-span contract.
    let src = "func main(): int {\n    a = [10, 20];\n    a[5]\n}\n";
    let err = Vm::new(fleen_compiler::compile(src).unwrap())
        .run()
        .unwrap_err();
    assert_eq!(
        err.kind,
        RuntimeErrorKind::IndexOutOfRange { index: 5, len: 2 }
    );
    let (start, end) = err.span.expect("span_map must supply a span");
    assert_eq!(&src[start as usize..end as usize], "a[5]");
    assert_eq!(err.func.as_deref(), Some("main"));
    assert!(err.pc.is_some());
}

#[test]
fn arr_deep_clone_independence() {
    // b = clone a (deep copy of the owned array); writing b[0] must not
    // disturb a — the clone copies the element values, not the binding.
    let m = v3_array_module(
        vec![
            Const::Str("main".into()),
            Const::Str("x".into()),
            Const::Str("y".into()),
            Const::Str("z".into()),
            Const::Int(0),
        ],
        enc(&[
            (Opcode::Const, u32b(1)), // "x"
            (Opcode::Const, u32b(2)), // "y"
            (Opcode::ArrNew, u16b(2)),
            (Opcode::StoreLocal, u16b(0)), // a
            (Opcode::CloneLocal, u16b(0)), // push copy of a (slot 0 is source)
            (Opcode::StoreLocal, u16b(1)), // b
            // b[0] = "z"
            (Opcode::Const, u32b(3)), // "z"
            (Opcode::Const, u32b(4)), // index 0
            (Opcode::ArrSetLocal, u16b(1)),
            // return a[0]
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(4)),
            (Opcode::ArrGet, vec![]),
            (Opcode::Return, vec![]),
        ]),
        2,
    );
    assert_eq!(Vm::new(m).run(), Ok(Value::Str("x".into())));
}

#[test]
fn empty_array_len_is_zero() {
    // `[ ]` (ArrNew 0) has length 0. ArrLen is a peek (`a → a int`): stash the
    // length in a slot and `Pop` the array before Return.
    let m = v3_array_module(
        vec![Const::Str("main".into())],
        enc(&[
            (Opcode::ArrNew, u16b(0)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::ArrLen, vec![]),
            (Opcode::StoreLocal, u16b(1)),
            (Opcode::Pop, vec![]),
            (Opcode::LoadLocal, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
    );
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(0)));
}

#[test]
fn eq_on_two_arrays_is_defensive_error() {
    // `==` on two array values is a typeck-level error; the VM must not
    // silently compare (arrays are not `Eq`-able in Fleen).
    let m = v3_array_module(
        vec![
            Const::Str("main".into()),
            Const::Str("x".into()),
            Const::Str("x".into()),
        ],
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::ArrNew, u16b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::ArrNew, u16b(1)),
            (Opcode::Eq, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
    );
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ArithTypeMismatch
    );
}

#[test]
fn value_tuple_display() {
    // `Value::Tuple` renders `(a, b)` — positional, in source order, deep
    // elements rendered recursively (the `Struct` / `Arr` shape). Reachable
    // from VM diagnostics and tests only: typeck rejects `as string` on a
    // tuple (A-T11).
    assert_eq!(
        Value::Tuple(Box::new([Value::Int(1), Value::Int(2)])).to_string(),
        "(1, 2)"
    );
    assert_eq!(
        Value::Tuple(Box::new([
            Value::Str("x".into()),
            Value::Arr(Box::new([Value::Int(1)])),
        ]))
        .to_string(),
        "(x, [1])"
    );
}

#[test]
fn value_arr_display() {
    // `Value::Arr` renders `[a, b]` (deep elements rendered recursively).
    assert_eq!(
        Value::Arr(Box::new([Value::Int(1), Value::Int(2)])).to_string(),
        "[1, 2]"
    );
    assert_eq!(
        Value::Arr(Box::new([Value::Str("x".into())])).to_string(),
        "[x]"
    );
    assert_eq!(Value::Arr(Box::new([])).to_string(), "[]");
}

// ---------------------------------------------------------------------------
// 0.0.3 V06: VM intrinsics (std.io, std.str, std.num, std.os, std.time,
// std.arr).  These exercise `exec_builtin` by name — each test builds a v3
// module with one `is_builtin` function and a `Call` to it, following the
// pattern of `print_builtin_dereferences_handle_argument`.
// ---------------------------------------------------------------------------

/// Build a v3 module whose `main` function (FuncId 0) calls a single builtin
/// (FuncId 1).  `constants[0]` must be the builtin name string; user
/// constants follow at indices 1..  `argc` sets the builtin's `params`
/// field, which `Call` peeks to determine how many stack values to pop.
///
/// The `Call` opcode pops `params` values and reverses them (last-pushed =
/// args[argc-1]), so push arg[0] first (bottom) and arg[argc-1] last (top).
fn builtin_call_module(main_code: Box<[u8]>, argc: u16, constants: Vec<Const>) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 3,
        constants,
        functions: vec![
            func(main_code, 0, 0),
            Func {
                name: ConstId(0),
                params: argc,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    }
}

/// Build a module whose `main` calls a zero-arity builtin.
fn builtin_noarg_module(name: &str) -> Module {
    builtin_call_module(
        enc(&[(Opcode::Call, u16b(1)), (Opcode::Return, vec![])]),
        0,
        vec![Const::Str(name.into())],
    )
}

#[test]
fn std_os_exit_propagates_exit_code() {
    // std.os.exit(3) → Exit(3), surfaced as RuntimeError by Vm::run.
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)), // 3
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.os.exit".into()), Const::Int(3)],
    );
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::Exit(3));
}

#[test]
fn std_os_exit_non_integer_arg_is_stack_error() {
    // Malformed bytecode: exit given a non-int argument.
    let m = builtin_call_module(
        enc(&[
            (Opcode::Unit, vec![]),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.os.exit".into())],
    );
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::StackShape);
}

#[test]
fn std_io_println_returns_unit() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)), // "hello"
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![
            Const::Str("std.io.println".into()),
            Const::Str("hello".into()),
        ],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Unit);
}

#[test]
fn std_str_len_counts_unicode_chars() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.str.len".into()), Const::Str("héllo".into())],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(5));
}

#[test]
fn std_str_len_empty_string_is_zero() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.str.len".into()), Const::Str("".into())],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(0));
}

#[test]
fn std_str_concat_joins_strings() {
    // Push arg[0] first (bottom), arg[1] second (top) → after pop+reverse
    // args=[arg0, arg1] = ["foo", "bar"], VM does foo.push_str(bar).
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)), // "foo" (arg 0, bottom)
            (Opcode::Const, u32b(2)), // "bar" (arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.str.concat".into()),
            Const::Str("foo".into()),
            Const::Str("bar".into()),
        ],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("foobar".into()));
}

#[test]
fn std_str_split_keeps_empty_segments() {
    // split(subject, sep) = split("a,,b", ",") → ["a", "", "b"]
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)), // "a,,b" (subject, arg 0, bottom)
            (Opcode::Const, u32b(2)), // "," (separator, arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.str.split".into()),
            Const::Str("a,,b".into()),
            Const::Str(",".into()),
        ],
    );
    let result = Vm::new(m).run().unwrap();
    assert_eq!(
        result,
        Value::Arr(Box::new([
            Value::Str("a".into()),
            Value::Str("".into()),
            Value::Str("b".into()),
        ]))
    );
}

// ---------------------------------------------------------------------------
// 0.0.9 T05 (D3): the std.str intrinsic batch. All eight take string
// arguments, so one helper drives `exec_builtin` for every case; Result
// returns are asserted as Ok/Err values.
// ---------------------------------------------------------------------------

/// Run one builtin by name over arbitrary constant arguments and return the
/// result value (arg[0] pushed first, matching `Call`'s pop-and-reverse).
fn const_call(name: &str, args: &[Const]) -> Value {
    let mut constants = vec![Const::Str(name.into())];
    let mut code: Vec<(Opcode, Vec<u8>)> = Vec::new();
    for a in args {
        constants.push(a.clone());
        code.push((Opcode::Const, u32b(constants.len() as u32 - 1)));
    }
    code.push((Opcode::Call, u16b(1)));
    code.push((Opcode::Return, vec![]));
    let m = builtin_call_module(enc(&code), args.len() as u16, constants);
    Vm::new(m).run().unwrap()
}

#[test]
fn std_str_parse_int_accepts_decimal_with_sign() {
    assert_eq!(
        const_call("std.str.parse_int", &[Const::Str("42".into())]),
        Value::Ok(Box::new(Value::Int(42)))
    );
    assert_eq!(
        const_call("std.str.parse_int", &[Const::Str("-17".into())]),
        Value::Ok(Box::new(Value::Int(-17)))
    );
    assert_eq!(
        const_call("std.str.parse_int", &[Const::Str("+5".into())]),
        Value::Ok(Box::new(Value::Int(5)))
    );
}

#[test]
fn std_str_parse_int_errors_are_values() {
    // Non-numeric input, the empty string, surrounding whitespace, and i64
    // overflow are all `Err` values with an actionable message — never a
    // panic or a wrap (D3's checked-overflow posture).
    assert_eq!(
        const_call("std.str.parse_int", &[Const::Str("4x2".into())]),
        Value::Err(Box::new(Value::Str("invalid int: 4x2".into())))
    );
    assert!(matches!(
        const_call("std.str.parse_int", &[Const::Str("".into())]),
        Value::Err(_)
    ));
    assert!(matches!(
        const_call("std.str.parse_int", &[Const::Str(" 42".into())]),
        Value::Err(_)
    ));
    assert_eq!(
        const_call(
            "std.str.parse_int",
            &[Const::Str("9223372036854775808".into())]
        ),
        Value::Err(Box::new(Value::Str(
            "invalid int: 9223372036854775808".into()
        )))
    );
}

#[test]
fn std_str_parse_float_ok_and_err() {
    assert_eq!(
        const_call("std.str.parse_float", &[Const::Str("2.5".into())]),
        Value::Ok(Box::new(Value::Float(2.5)))
    );
    assert_eq!(
        const_call("std.str.parse_float", &[Const::Str("x1".into())]),
        Value::Err(Box::new(Value::Str("invalid float: x1".into())))
    );
}

#[test]
fn std_str_trim_removes_unicode_whitespace() {
    assert_eq!(
        const_call("std.str.trim", &[Const::Str("  hi  ".into())]),
        Value::Str("hi".into())
    );
    // NBSP is Unicode whitespace (`char::is_whitespace`).
    assert_eq!(
        const_call("std.str.trim", &[Const::Str("\u{a0}héllo\u{a0}".into())]),
        Value::Str("héllo".into())
    );
}

#[test]
fn std_str_contains_reports_membership() {
    assert_eq!(
        const_call(
            "std.str.contains",
            &[Const::Str("hello".into()), Const::Str("ell".into())]
        ),
        Value::Bool(true)
    );
    assert_eq!(
        const_call(
            "std.str.contains",
            &[Const::Str("hello".into()), Const::Str("z".into())]
        ),
        Value::Bool(false)
    );
    // Empty needle: contained in every string (Rust-consistent, T05).
    assert_eq!(
        const_call(
            "std.str.contains",
            &[Const::Str("hello".into()), Const::Str("".into())]
        ),
        Value::Bool(true)
    );
}

#[test]
fn std_str_starts_with_and_ends_with() {
    assert_eq!(
        const_call(
            "std.str.starts_with",
            &[Const::Str("hello".into()), Const::Str("he".into())]
        ),
        Value::Bool(true)
    );
    assert_eq!(
        const_call(
            "std.str.starts_with",
            &[Const::Str("hello".into()), Const::Str("el".into())]
        ),
        Value::Bool(false)
    );
    assert_eq!(
        const_call(
            "std.str.starts_with",
            &[Const::Str("hello".into()), Const::Str("".into())]
        ),
        Value::Bool(true)
    );
    assert_eq!(
        const_call(
            "std.str.ends_with",
            &[Const::Str("hello".into()), Const::Str("lo".into())]
        ),
        Value::Bool(true)
    );
    assert_eq!(
        const_call(
            "std.str.ends_with",
            &[Const::Str("hello".into()), Const::Str("he".into())]
        ),
        Value::Bool(false)
    );
    assert_eq!(
        const_call(
            "std.str.ends_with",
            &[Const::Str("hello".into()), Const::Str("".into())]
        ),
        Value::Bool(true)
    );
}

#[test]
fn std_str_index_of_reports_scalar_index() {
    // "héllo" finds "l" at byte offset 3 but scalar index 2 — the result
    // unit is Unicode scalar values, not bytes (D3).
    assert_eq!(
        const_call(
            "std.str.index_of",
            &[Const::Str("héllo".into()), Const::Str("l".into())]
        ),
        Value::Ok(Box::new(Value::Int(2)))
    );
}

#[test]
fn std_str_index_of_not_found_is_err() {
    assert_eq!(
        const_call(
            "std.str.index_of",
            &[Const::Str("hello".into()), Const::Str("z".into())]
        ),
        Value::Err(Box::new(Value::Str("substring not found: z".into())))
    );
}

#[test]
fn std_str_index_of_empty_needle_is_zero() {
    assert_eq!(
        const_call(
            "std.str.index_of",
            &[Const::Str("hello".into()), Const::Str("".into())]
        ),
        Value::Ok(Box::new(Value::Int(0)))
    );
}

#[test]
fn std_str_replace_replaces_all_occurrences() {
    assert_eq!(
        const_call(
            "std.str.replace",
            &[
                Const::Str("aaa".into()),
                Const::Str("a".into()),
                Const::Str("b".into())
            ]
        ),
        Value::Str("bbb".into())
    );
    assert_eq!(
        const_call(
            "std.str.replace",
            &[
                Const::Str("héllo".into()),
                Const::Str("é".into()),
                Const::Str("e".into())
            ]
        ),
        Value::Str("hello".into())
    );
}

#[test]
fn std_str_replace_empty_pattern_is_no_op() {
    // T05 empty-needle decision: an empty pattern replaces nothing. Rust's
    // `str::replace` would insert "X" at every char boundary — deliberately
    // not that (pinned here and in `std/str.fln`'s doc comment).
    assert_eq!(
        const_call(
            "std.str.replace",
            &[
                Const::Str("abc".into()),
                Const::Str("".into()),
                Const::Str("X".into())
            ]
        ),
        Value::Str("abc".into())
    );
}

#[test]
fn std_str_substring_ok_and_end_exclusive() {
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("hello".into()), Const::Int(1), Const::Int(3)]
        ),
        Value::Ok(Box::new(Value::Str("el".into())))
    );
    // Scalar indices, not byte offsets: "héllo"[1..3] is "él".
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("héllo".into()), Const::Int(1), Const::Int(3)]
        ),
        Value::Ok(Box::new(Value::Str("él".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(2), Const::Int(2)]
        ),
        Value::Ok(Box::new(Value::Str("".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(0), Const::Int(3)]
        ),
        Value::Ok(Box::new(Value::Str("abc".into())))
    );
}

#[test]
fn std_str_substring_d35_check_order() {
    // D35: end < start wins over the start bound.
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(5), Const::Int(3)]
        ),
        Value::Err(Box::new(Value::Str("invalid range: 5..3".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(-1), Const::Int(5)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: -1".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(0), Const::Int(4)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: 4".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(4), Const::Int(4)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: 4".into())))
    );
    assert_eq!(
        const_call(
            "std.str.substring",
            &[Const::Str("abc".into()), Const::Int(0), Const::Int(-1)]
        ),
        Value::Err(Box::new(Value::Str("invalid range: 0..-1".into())))
    );
}

#[test]
fn std_str_slice_ok_and_scalar_indices() {
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("hello".into()), Const::Int(1), Const::Int(3)]
        ),
        Value::Ok(Box::new(Value::Str("ell".into())))
    );
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("héllo".into()), Const::Int(1), Const::Int(1)]
        ),
        Value::Ok(Box::new(Value::Str("é".into())))
    );
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(2), Const::Int(0)]
        ),
        Value::Ok(Box::new(Value::Str("".into())))
    );
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(0), Const::Int(3)]
        ),
        Value::Ok(Box::new(Value::Str("abc".into())))
    );
}

#[test]
fn std_str_slice_d35_check_order_and_overflow() {
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(0), Const::Int(-1)]
        ),
        Value::Err(Box::new(Value::Str("negative length: -1".into())))
    );
    // Negative start wins over the upper-bound check (D35).
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(-1), Const::Int(1)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: -1".into())))
    );
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(-1), Const::Int(5)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: -1".into())))
    );
    assert_eq!(
        const_call(
            "std.str.slice",
            &[Const::Str("abc".into()), Const::Int(2), Const::Int(2)]
        ),
        Value::Err(Box::new(Value::Str("index out of range: 4".into())))
    );
    // start + len overflows i64: reported as the saturated end, never a panic.
    assert_eq!(
        const_call(
            "std.str.slice",
            &[
                Const::Str("abc".into()),
                Const::Int(i64::MAX),
                Const::Int(1)
            ]
        ),
        Value::Err(Box::new(Value::Str(
            format!("index out of range: {}", i64::MAX).into()
        )))
    );
}

#[test]
fn std_str_chars_splits_per_scalar() {
    assert_eq!(
        const_call("std.str.chars", &[Const::Str("héllo".into())]),
        Value::Arr(
            vec![
                Value::Str("h".into()),
                Value::Str("é".into()),
                Value::Str("l".into()),
                Value::Str("l".into()),
                Value::Str("o".into()),
            ]
            .into_boxed_slice()
        )
    );
    assert_eq!(
        const_call("std.str.chars", &[Const::Str("".into())]),
        Value::Arr(Box::new([]))
    );
    // D23: no grapheme clustering — a ZWJ sequence splits per scalar.
    assert_eq!(
        const_call("std.str.chars", &[Const::Str("a👍🏽".into())]),
        Value::Arr(
            vec![
                Value::Str("a".into()),
                Value::Str("👍".into()),
                Value::Str("🏽".into()),
            ]
            .into_boxed_slice()
        )
    );
}

#[test]
fn std_num_sqrt_of_225_is_1_5() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.num.sqrt".into()), Const::Float(2.25)],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Float(1.5));
}

#[test]
fn std_num_floor_drops_fractional_part() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![Const::Str("std.num.floor".into()), Const::Float(3.7)],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(3));
}

#[test]
fn std_os_args_returns_program_args_as_array() {
    let m = builtin_noarg_module("std.os.args");
    let mut vm = Vm::with_args(m, vec!["alpha".to_string(), "beta".to_string()]);
    assert_eq!(
        vm.run().unwrap(),
        Value::Arr(Box::new([
            Value::Str("alpha".into()),
            Value::Str("beta".into()),
        ]))
    );
}

#[test]
fn std_os_args_empty_when_no_program_args() {
    let m = builtin_noarg_module("std.os.args");
    assert_eq!(Vm::new(m).run().unwrap(), Value::Arr(Box::new([])));
}

#[test]
fn std_time_now_millis_is_positive() {
    let m = builtin_noarg_module("std.time.now_millis");
    let result = Vm::new(m).run().unwrap();
    let Value::Int(t) = result else {
        panic!("expected Int, got {result:?}");
    };
    assert!(t > 0, "now_millis should be positive, got {t}");
}

#[test]
fn std_arr_len_returns_array_length() {
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)), // 10
            (Opcode::Const, u32b(2)), // 20
            (Opcode::Const, u32b(3)), // 30
            (Opcode::ArrNew, u16b(3)),
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![
            Const::Str("std.arr.len".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
        ],
    );
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(3));
}

#[test]
fn std_arr_get_in_bounds_returns_ok_value() {
    // get([10, 20, 30], 1) → Ok(20)
    // Push array (arg 0, bottom) then index (arg 1, top).
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 10
            (Opcode::Const, u32b(2)),  // 20
            (Opcode::Const, u32b(3)),  // 30
            (Opcode::ArrNew, u16b(3)), // array (arg 0)
            (Opcode::Const, u32b(4)),  // 1 (index, arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.arr.get".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
            Const::Int(1),
        ],
    );
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Ok(Box::new(Value::Int(20)))
    );
}

#[test]
fn std_arr_get_out_of_bounds_returns_err_value() {
    // get([10, 20, 30], 9) → Err("index 9 out of range (array length 3)")
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 10
            (Opcode::Const, u32b(2)),  // 20
            (Opcode::Const, u32b(3)),  // 30
            (Opcode::ArrNew, u16b(3)), // array (arg 0)
            (Opcode::Const, u32b(4)),  // 9 (index, arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.arr.get".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
            Const::Int(9),
        ],
    );
    let result = Vm::new(m).run().unwrap();
    let Value::Err(e) = result else {
        panic!("expected Err, got {result:?}");
    };
    let Value::Str(s) = *e else {
        panic!("expected Str payload, got {e:?}");
    };
    assert_eq!(&*s, "index 9 out of range (array length 3)");
}

#[test]
fn std_arr_set_out_of_bounds_is_runtime_error() {
    // set([10, 20], 5, 99) → IndexOutOfRange (NOT an Err value).
    // Push array (arg 0), index (arg 1), value (arg 2, top).
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 10
            (Opcode::Const, u32b(2)),  // 20
            (Opcode::ArrNew, u16b(2)), // array (arg 0)
            (Opcode::Const, u32b(4)),  // 5 (index, arg 1)
            (Opcode::Const, u32b(3)),  // 99 (value, arg 2, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        3,
        vec![
            Const::Str("std.arr.set".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(99),
            Const::Int(5),
        ],
    );
    let err = Vm::new(m).run().unwrap_err();
    assert_eq!(
        err.kind,
        RuntimeErrorKind::IndexOutOfRange { index: 5, len: 2 }
    );
}

#[test]
fn std_arr_set_in_bounds_returns_new_array() {
    // set([10, 20, 30], 1, 99) → [10, 99, 30]
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 10
            (Opcode::Const, u32b(2)),  // 20
            (Opcode::Const, u32b(3)),  // 30
            (Opcode::ArrNew, u16b(3)), // array (arg 0)
            (Opcode::Const, u32b(5)),  // 1 (index, arg 1)
            (Opcode::Const, u32b(4)),  // 99 (value, arg 2, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        3,
        vec![
            Const::Str("std.arr.set".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
            Const::Int(99),
            Const::Int(1),
        ],
    );
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(Box::new([Value::Int(10), Value::Int(99), Value::Int(30),]))
    );
}

#[test]
fn std_arr_push_appends_element() {
    // push([10, 20], 30) → [10, 20, 30]
    // Push array (arg 0) then element (arg 1, top).
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 10
            (Opcode::Const, u32b(2)),  // 20
            (Opcode::ArrNew, u16b(2)), // array (arg 0)
            (Opcode::Const, u32b(3)),  // 30 (element, arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.arr.push".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
        ],
    );
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(Box::new([Value::Int(10), Value::Int(20), Value::Int(30),]))
    );
}

#[test]
fn std_arr_concat_appends_second_array() {
    // concat([1, 2], [3]) → [1, 2, 3] (0.0.6 T07, D5): a fresh array, the
    // second appended after the first, neither argument mutated.
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 1
            (Opcode::Const, u32b(2)),  // 2
            (Opcode::ArrNew, u16b(2)), // [1, 2] (arg 0, bottom)
            (Opcode::Const, u32b(3)),  // 3
            (Opcode::ArrNew, u16b(1)), // [3] (arg 1, top)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        2,
        vec![
            Const::Str("std.arr.concat".into()),
            Const::Int(1),
            Const::Int(2),
            Const::Int(3),
        ],
    );
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(Box::new([Value::Int(1), Value::Int(2), Value::Int(3)]))
    );
}

#[test]
fn std_arr_flatten_removes_one_level() {
    // flatten([[1], [2, 3]]) → [1, 2, 3] (0.0.6 T07, D5): one level of
    // nesting removed; the outer array is ArrNew over two inner arrays.
    let m = builtin_call_module(
        enc(&[
            (Opcode::Const, u32b(1)),  // 1
            (Opcode::ArrNew, u16b(1)), // [1]
            (Opcode::Const, u32b(2)),  // 2
            (Opcode::Const, u32b(3)),  // 3
            (Opcode::ArrNew, u16b(2)), // [2, 3]
            (Opcode::ArrNew, u16b(2)), // [[1], [2, 3]] (arg 0)
            (Opcode::Call, u16b(1)),
            (Opcode::Return, vec![]),
        ]),
        1,
        vec![
            Const::Str("std.arr.flatten".into()),
            Const::Int(1),
            Const::Int(2),
            Const::Int(3),
        ],
    );
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(Box::new([Value::Int(1), Value::Int(2), Value::Int(3)]))
    );
}

// ---------------------------------------------------------------------------
// 0.0.4 T04 (D1): coroutine frame save/restore.
//
// No opcode drives these yet — `Suspend` lands with T05 — so the tests call
// `suspend_top_frame` / `resume_frame` directly, exactly as the T05 dispatch
// and the T06 executor will.
// ---------------------------------------------------------------------------

/// Byte offset of the instruction after the suspension point in
/// `async_worker_func` — the `Const 1` that follows the first `IAdd`.
const WORKER_RESUME_PC: usize = 9;

/// The suspendable body the coroutine tests snapshot: with `params = 1`,
/// `locals = 2` it computes `arg + 5` (the suspension point), then `+ 1`, then
/// returns.
///
/// ```text
/// 0: LoadLocal 0
/// 3: Const 5
/// 8: IAdd        <- suspend here, resume_pc = 9
/// 9: Const 1
/// 14: IAdd
/// 15: Return
/// ```
fn async_worker_func() -> Func {
    func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(1)),
            (Opcode::IAdd, vec![]),
            (Opcode::Const, u32b(2)),
            (Opcode::IAdd, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
        2,
    )
}

/// `locals = 1`, `params = 0`: loads slot 0 and returns it.  Used to prove a
/// nested `Value::Future` travels through a snapshot untouched.
fn async_host_func() -> Func {
    // T08: the host reads its slot back out with a *move* — a plain load
    // would clone the `Value`, which the nested-future test parks in the
    // slot, and cloning a Future is the backstopped fork path.
    func(
        enc(&[(Opcode::MoveLocal, u16b(0)), (Opcode::Return, vec![])]),
        0,
        1,
    )
}

/// `[0] = unused entry, [1] = worker, [2] = host`.
fn async_fixture() -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 1,
        constants: vec![Const::Str("main".into()), Const::Int(5), Const::Int(1)],
        functions: vec![
            func(
                enc(&[(Opcode::Unit, vec![]), (Opcode::Return, vec![])]),
                0,
                0,
            ),
            async_worker_func(),
            async_host_func(),
        ],
        globals: vec![],
        entry: FuncId(0),
    }
}

/// Run the live frames until the innermost one returns.
fn drive_frames(vm: &mut Vm) -> Result<(), RuntimeErrorKind> {
    while !vm.frames.is_empty() {
        vm.step()?;
    }
    Ok(())
}

#[test]
fn suspend_snapshots_locals_and_operands_and_detaches_frame() {
    let mut vm = Vm::new(async_fixture());
    vm.stack.push(Value::Int(10));
    vm.call(FuncId(1), 1).expect("worker frame");
    vm.step().unwrap(); // LoadLocal 0
    vm.step().unwrap(); // Const 5
    vm.step().unwrap(); // IAdd -> operand 15

    let frame = vm.suspend_top_frame(WORKER_RESUME_PC).unwrap();

    assert_eq!(frame.func, FuncId(1));
    assert_eq!(frame.resume_pc, WORKER_RESUME_PC);
    // The local area (slot 0 = the argument) and the operand suffix are both
    // captured, in their own slots.
    assert_eq!(frame.locals, vec![Value::Int(10), Value::Unit]);
    assert_eq!(frame.operands, vec![Value::Int(15)]);
    assert_eq!(frame.state, super::frame::FutureState::Resumable);
    // Moved, not copied: the VM stack no longer holds the frame's region.
    assert!(vm.stack.is_empty(), "frame region must leave the stack");
    assert!(vm.frames.is_empty());
}

#[test]
fn resume_rebuilds_frame_at_a_different_stack_depth() {
    let mut vm = Vm::new(async_fixture());
    vm.stack.push(Value::Int(10));
    vm.call(FuncId(1), 1).unwrap();
    for _ in 0..3 {
        vm.step().unwrap();
    }
    let frame = vm.suspend_top_frame(WORKER_RESUME_PC).unwrap();

    // Pollute the stack so the resume cannot land at the old base: the frame
    // stores no `stack_base`, so slot addressing must be recomputed.
    vm.stack.push(Value::Str("poller depth".into()));
    vm.resume_frame(frame).unwrap();
    assert_eq!(vm.frames.len(), 1);
    assert_eq!(vm.frames[0].stack_base, 1);
    assert_eq!(vm.frames[0].ip, WORKER_RESUME_PC);

    drive_frames(&mut vm).unwrap();
    // (10 + 5) + 1 — the value computed before the suspend survived it.
    assert_eq!(vm.stack.pop().unwrap(), Value::Int(16));
}

#[test]
fn cold_frame_starts_at_pc_zero_with_padded_locals() {
    let mut vm = Vm::new(async_fixture());
    let frame = super::frame::FutureFrame::new(FuncId(1), vec![Value::Int(2)], 2);
    assert_eq!(frame.resume_pc, 0);
    assert_eq!(frame.locals, vec![Value::Int(2), Value::Unit]);
    assert!(frame.operands.is_empty());

    vm.resume_frame(frame).unwrap();
    drive_frames(&mut vm).unwrap();
    assert_eq!(vm.stack.pop().unwrap(), Value::Int(8));
}

#[test]
fn nested_future_survives_an_outer_snapshot() {
    let inner = super::frame::FutureFrame::new(FuncId(1), vec![Value::Int(3)], 2);
    let mut vm = Vm::new(async_fixture());
    vm.call(FuncId(2), 0).unwrap(); // host frame, locals = [Unit]
    vm.stack[0] = Value::Future(Box::new(inner.clone()));

    let outer = vm.suspend_top_frame(0).unwrap();
    assert_eq!(outer.locals, vec![Value::Future(Box::new(inner.clone()))]);

    // Resume into a fresh VM at a different depth and read the inner future
    // back out through the host body.
    let mut vm2 = Vm::new(async_fixture());
    vm2.stack.push(Value::Int(-1)); // depth offset
    vm2.resume_frame(outer).unwrap();
    drive_frames(&mut vm2).unwrap();
    assert_eq!(
        vm2.stack.pop().unwrap(),
        Value::Future(Box::new(inner)),
        "the inner frame must be restored exactly, not reconstructed"
    );
}

#[test]
fn suspend_without_a_live_frame_is_an_error() {
    let mut vm = Vm::new(async_fixture());
    assert_eq!(
        vm.suspend_top_frame(0).unwrap_err(),
        RuntimeErrorKind::StackUnderflow
    );
}

#[test]
fn resume_validates_the_snapshot_against_the_function() {
    use super::frame::{FutureFrame, FutureState};
    let mut vm = Vm::new(async_fixture());
    let bad_locals = FutureFrame {
        func: FuncId(1),
        resume_pc: 0,
        locals: vec![Value::Unit], // worker has 2 local slots
        operands: vec![],
        state: FutureState::Resumable,
        task_id: 0,
    };
    assert_eq!(
        vm.resume_frame(bad_locals).unwrap_err(),
        RuntimeErrorKind::StackShape
    );

    let bad_func = FutureFrame {
        func: FuncId(99),
        resume_pc: 0,
        locals: vec![],
        operands: vec![],
        state: FutureState::Resumable,
        task_id: 0,
    };
    assert_eq!(
        vm.resume_frame(bad_func).unwrap_err(),
        RuntimeErrorKind::FuncOutOfRange(FuncId(99))
    );
}

#[test]
fn resume_counts_toward_the_call_depth_limit() {
    let mut vm = Vm::new(async_fixture());
    vm.frames = vec![
        super::frame::CallFrame {
            func: FuncId(0),
            ip: 0,
            stack_base: 0,
            is_future: false,
            task_id: 0,
        };
        super::vm::MAX_CALL_DEPTH
    ];
    assert_eq!(
        vm.resume_frame(super::frame::FutureFrame::new(
            FuncId(1),
            vec![Value::Int(1)],
            2
        ))
        .unwrap_err(),
        RuntimeErrorKind::CallDepthExceeded
    );
}

#[test]
fn suspend_rejects_a_frame_region_beyond_the_stack() {
    let mut vm = Vm::new(async_fixture());
    // A frame whose local area (2 slots) is not actually on the stack —
    // hand-written or corrupted bytecode only.
    vm.frames.push(super::frame::CallFrame {
        func: FuncId(1),
        ip: 0,
        stack_base: 0,
        is_future: false,
        task_id: 0,
    });
    assert_eq!(
        vm.suspend_top_frame(0).unwrap_err(),
        RuntimeErrorKind::StackShape
    );
}

#[test]
fn resume_pc_beyond_the_code_is_caught_by_the_dispatch() {
    let mut vm = Vm::new(async_fixture());
    let frame = super::frame::FutureFrame {
        func: FuncId(1),
        resume_pc: 999,
        locals: vec![Value::Unit, Value::Unit],
        operands: vec![],
        state: super::frame::FutureState::Resumable,
        task_id: 0,
    };
    // `resume_frame` does not re-validate the pc (the code length lives with
    // the function, same trust model as a hand-written jump); the existing
    // `ip >= code.len()` guard in `step` is the backstop.
    vm.resume_frame(frame).unwrap();
    assert_eq!(vm.step().unwrap_err(), RuntimeErrorKind::BadJumpTarget);
}

#[test]
fn future_value_is_opaque_and_does_not_grow_value() {
    let v = Value::Future(Box::new(super::frame::FutureFrame::new(
        FuncId(1),
        vec![Value::Int(1)],
        2,
    )));
    assert_eq!(v.to_string(), "<future>");
    // The frame lives behind a Box: the snapshot must not inflate every operand
    // slot, array element and struct field the VM touches.
    assert!(
        std::mem::size_of::<Value>() <= 24,
        "Value grew to {} bytes — FutureFrame must stay boxed",
        std::mem::size_of::<Value>()
    );
}

// ---------------------------------------------------------------------------
// 0.0.4 T05: AsyncStart / Suspend / Poll / Await opcode dispatch (bytecode v4).
//
// `run_src` compiles a `.fln` source through the full pipeline (now emitting
// v4) and executes it as the module's entry — the same path `cargo fln` uses.
// ---------------------------------------------------------------------------

fn run_src(src: &str) -> Result<Value, RuntimeError> {
    let module = fleen_compiler::compile(src).expect("compile async source");
    assert_eq!(
        module.version, MODULE_VERSION,
        "run_src executes only current-compiler output"
    );
    Vm::new(module).run()
}

#[test]
fn async_fn_call_returns_a_future_and_await_unwraps_it() {
    // `gen(1)` is an async call, so it yields `Future<int>`; `await` drives it
    // to completion and leaves the payload `2` on the stack.
    let src = "async func gen(x: int): int = x + 1\nfunc main(): int = gen(1) await\n";
    let v = run_src(src).expect("runs");
    assert_eq!(v, Value::Int(2));
}

#[test]
fn await_chains_nested_async_calls() {
    // `outer` awaits `gen` internally; the module drives `outer` to completion
    // through two resume/Return cycles.
    let src = "\
async func gen(x: int): int = x + 1
async func outer(): int { gen(2) await }
func main(): int = outer() await
";
    let v = run_src(src).expect("runs");
    assert_eq!(v, Value::Int(3));
}

#[test]
fn await_involving_locals_survives_the_drive() {
    // A local bound to the awaited value must be a slot (part of the frame's
    // local area), so it survives being resumed at a different stack depth.
    let src = "\
async func gen(x: int): int = x * 2
func main(): int {
    v = gen(21) await;
    v + 1
}
";
    let v = run_src(src).expect("runs");
    assert_eq!(v, Value::Int(43));
}

#[test]
fn await_on_an_async_fn_that_returns_unit() {
    let src = "\
async func tick(n: int) { print(n as string); }
func main(): int {
    tick(7) await;
    0
}
";
    let v = run_src(src).expect("runs");
    assert_eq!(v, Value::Int(0));
}

#[test]
fn await_emitted_by_lower_produces_v4_and_still_verifies() {
    // The compiler emits version 4 with the Await opcode; the VM must run it,
    // and the whole module must still pass fleen-verify's v4 gate.
    let src = "async func f(): int = 5\nfunc main(): int = f() await\n";
    let module = fleen_compiler::compile(src).expect("compile");
    assert_eq!(module.version, MODULE_VERSION);
    fleen_verify::verify(&module).expect("v5 async module verifies");
    assert_eq!(Vm::new(module).run().unwrap(), Value::Int(5));
}

// Hand-written v4 module exercising the raw opcodes directly.
fn async_opcode_module() -> Module {
    // constants: [0]=main, [1]=gen, [2]=Int(1), [3]=Int(40).
    // function 0 = `main` (entry): pushes the arg `40`, calls the async fn
    //   `gen` (func 1), which via its head `AsyncStart` returns a `Future`,
    //   then `Await` drives it to `41`.
    // function 1 = `gen(x)`: `AsyncStart` (packages the frame's param into a
    //   not-yet-started coroutine frame and returns the Future), then the
    //   body `LoadLocal 0, Const Int(1), IAdd → x+1`, Return — the same
    //   single-function layout the real lowerer produces.
    let main = enc(&[
        (Opcode::Const, u32b(3)), // Int(40): the arg to gen
        (Opcode::Call, u16b(1)),  // call async fn -> Future on stack
        (Opcode::Await, vec![]),  // drive -> 41 on stack
        (Opcode::Return, vec![]),
    ]);
    let gen_func = enc(&[
        (Opcode::AsyncStart, vec![]),
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(2)), // Int(1)
        (Opcode::IAdd, vec![]),
        (Opcode::Return, vec![]),
    ]);
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 4,
        constants: vec![
            Const::Str("main".into()),
            Const::Str("gen".into()),
            Const::Int(1),
            Const::Int(40),
        ],
        functions: vec![func(main, 0, 0), func(gen_func, 1, 1)],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn raw_asyncstart_delivers_a_future_and_await_drives_it() {
    // `AsyncStart` at the head of `gen` packages the frame's param into a
    // not-yet-started coroutine frame and returns the Future; `Await` in
    // `main` resumes it, `gen` runs `40 + 1` → Return delivers `41`.
    let mut vm = Vm::new(async_opcode_module());
    assert_eq!(vm.run().unwrap(), Value::Int(41));
}

#[test]
fn raw_poll_delivers_a_future_and_drives_it() {
    // 0.0.4 T05 `Poll` drives a Future to completion exactly like `Await`
    // (the Ready/Pending protocol is wired by the T06 executor), so swapping
    // the awaited opcode in `main` for `Poll` must yield the same 41. This
    // exercises the `Opcode::Poll` → resume_frame dispatch that lowering does
    // not yet emit.
    let mut module = async_opcode_module();
    module.functions[0].code = enc(&[
        (Opcode::Const, u32b(3)), // Int(40): the arg to gen
        (Opcode::Call, u16b(1)),  // call async fn -> Future on stack
        (Opcode::Poll, vec![]),   // drive -> 41 on stack
        (Opcode::Return, vec![]),
    ]);
    let mut vm = Vm::new(module);
    assert_eq!(vm.run().unwrap(), Value::Int(41));
}

#[test]
fn await_on_a_non_future_is_future_expected() {
    // typeck rejects `5 await`, but hand-written bytecode can still reach the
    // opcode with a non-Future operand; the VM reports it defensively.
    let mut module = async_opcode_module();
    module.functions[0].code = enc(&[
        (Opcode::Const, u32b(2)), // Int(1): not a Future
        (Opcode::Await, vec![]),
        (Opcode::Return, vec![]),
    ]);
    let mut vm = Vm::new(module);
    assert_eq!(vm.run().unwrap_err().kind, RuntimeErrorKind::FutureExpected);
}

#[test]
fn suspend_outside_a_future_context_is_a_defensive_error() {
    // A verified 0.0.4 program only ever reaches `Suspend` from inside an async
    // body (the binary always emits it after a suspend-source builtin there, T06);
    // hand-written bytecode that fires it from a synchronous frame is malformed
    // and reports `StackShape` (no future-marked frame to detach).
    let mut module = async_opcode_module();
    module.functions[0].code = enc(&[(Opcode::Suspend, vec![]), (Opcode::Return, vec![])]);
    let mut vm = Vm::new(module);
    assert_eq!(vm.run().unwrap_err().kind, RuntimeErrorKind::StackShape);
}

// ---------------------------------------------------------------------------
// 0.0.4 T08: D4 wiring — defensive backstops for a misused Future/Channel.
// None of these paths is reachable from compiled source: typeck/ownership
// reject every copy route (`FutureNotClonable` / `FutureNotStorable` /
// `FutureIndexRead`, `ChannelNotClonable` / `ChannelNotStorable`), so these
// hand-written modules exercise the malformed-bytecode defense only.
// ---------------------------------------------------------------------------

#[test]
fn raw_load_local_on_a_future_is_rejected() {
    // A plain load clones the `Value` — for a Future that deep-copies the
    // whole suspended frame (a fork). Ownership rejects every bare read of a
    // future local, so only malformed bytecode reaches this. (A Channel load
    // stays legal: the clone is an Rc bump, the handle-load semantics.)
    let mut module = async_opcode_module();
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(3)), // Int(40): the arg to gen
            (Opcode::Call, u16b(1)),  // call async fn -> Future on stack
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::FutureNotClonable
    );
}

#[test]
fn raw_clone_local_on_a_future_is_rejected() {
    // `clone` lowers to `CloneLocal` for locals; typeck rejects `clone f`, so
    // a Future here is malformed bytecode forking the frame.
    let mut module = async_opcode_module();
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(3)),
            (Opcode::Call, u16b(1)),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::CloneLocal, u16b(0)),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::FutureNotClonable
    );
}

#[test]
fn raw_clone_global_on_a_future_is_rejected() {
    // Globals are read as deep copies (`CloneGlobal`); typeck rejects a
    // Future-typed global (T08), so this is malformed bytecode forking the
    // frame on every read.
    let mut module = async_opcode_module();
    module.globals = vec![fleen_compiler::codegen::Global {
        name: ConstId(0),
        mutable: true,
    }];
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(3)),
            (Opcode::Call, u16b(1)),
            (Opcode::StoreGlobal, u16b(0)),
            (Opcode::CloneGlobal, u16b(0)),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::FutureNotClonable
    );
}

#[test]
fn raw_clone_global_on_a_channel_is_rejected() {
    // Same defensive rule for a channel global: the read would hand out an
    // alias without `split`, the one fork point (T07d/T08).
    let mut module = async_opcode_module();
    module.globals = vec![fleen_compiler::codegen::Global {
        name: ConstId(0),
        mutable: true,
    }];
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(2)), // Int(1): capacity
            (Opcode::ChannelNew, vec![]),
            (Opcode::StoreGlobal, u16b(0)),
            (Opcode::CloneGlobal, u16b(0)),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::ChannelNotClonable
    );
}

#[test]
fn raw_channel_send_with_a_ref_payload_is_rejected() {
    // 0.0.4 review-fix backstop: a `Value::Ref` payload stores an absolute
    // operand-stack index that cannot survive a suspension snapshot — the
    // rendezvous path used to trip the `suspend_top_frame` debug_assert and
    // the buffered path silently delivered a stale slot. Typeck rejects the
    // send (`ChannelPayloadBorrowed`), so this is malformed bytecode only.
    let mut module = async_opcode_module();
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(2)),        // Int(1): a value for slot 0
            (Opcode::StoreLocal, u16b(0)),   // slot 0 = Int
            (Opcode::Const, u32b(2)),        // Int(1): the capacity
            (Opcode::ChannelNew, vec![]),    // ch on the stack
            (Opcode::MakeRefLocal, u16b(0)), // Ref on top ([ch, ref])
            (Opcode::ChannelSend, vec![]),   // payload = the Ref
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::ChannelPayloadBorrowed
    );
}

#[test]
fn raw_load_global_on_a_future_is_rejected() {
    // 0.0.4 review-fix backstop, matching `LoadLocal`: a global load clones
    // the `Value`, which for a Future deep-copies the suspended frame.
    // Typeck rejects Future globals (`FutureNotStorable`), so this is
    // malformed bytecode only.
    let mut module = async_opcode_module();
    module.constants.push(Const::Str("g".into())); // id 4
    module.globals.push(fleen_compiler::codegen::Global {
        name: fleen_compiler::codegen::ConstId(4),
        mutable: true,
    });
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(3)), // Int(40): the arg to gen
            (Opcode::Call, u16b(1)),  // Future on the stack
            (Opcode::StoreGlobal, u16b(0)),
            (Opcode::LoadGlobal, u16b(0)), // clone of the Future
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::FutureNotClonable
    );
}

#[test]
fn raw_arr_get_builtin_on_an_ok_future_element_is_rejected() {
    // 0.0.4 review-fix backstop: `std.arr.get` copies the element out — for
    // a `Result<Future, _>` payload that deep-copies the suspended frame
    // hiding inside the `Ok`. Typeck now sees through `Result` (the bare
    // `ts` spelling is rejected, so the array is passed by `move`), making
    // this reachable only through a `move`'d array — the copy happens at the
    // element clone, which the VM backstops.
    let err = run_src(
        r#"
import std.arr;
async func gen(x: int): int {
    x + 1
}
func main(): int {
    f = gen(1);
    ts: [Result<Future<int>, string>] = [Ok(move f)];
    r = std.arr.get(move ts, 0);
    0
}
"#,
    )
    .expect_err("the Ok payload carries a suspended frame");
    assert_eq!(err.kind, RuntimeErrorKind::FutureNotClonable);
}

#[test]
fn channel_send_on_a_non_channel_is_channel_expected() {
    // `ChannelSend` with a non-channel under the payload reports
    // `ChannelExpected` (mirroring `FutureExpected`), not a bare StackShape.
    let mut module = async_opcode_module();
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(2)), // Int(1): the "channel"
            (Opcode::Const, u32b(2)), // Int(1): the payload
            (Opcode::ChannelSend, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::ChannelExpected
    );
}

#[test]
fn channel_send_payload_kind_mismatch_is_rejected() {
    // The channel records the first accepted payload's runtime kind; a later
    // send of a different kind is malformed bytecode (typeck guarantees a
    // uniform static payload type) and fails at the send instead of
    // surfacing delayed at the receiver's next typed instruction.
    let mut module = async_opcode_module();
    module.constants.push(Const::Str("s".into())); // id 4
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(2)), // Int(1): capacity
            (Opcode::ChannelNew, vec![]),
            (Opcode::Dup, vec![]),         // keep a second handle ([ch, ch])
            (Opcode::Const, u32b(2)),      // Int payload
            (Opcode::ChannelSend, vec![]), // ok: kind fixed to Int ([ch, unit])
            (Opcode::Pop, vec![]),         // drop the unit ([ch])
            (Opcode::Const, u32b(4)),      // Str payload
            (Opcode::ChannelSend, vec![]), // kind Str != Int
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(
        vm.run().unwrap_err().kind,
        RuntimeErrorKind::ChannelPayloadMismatch {
            recorded: PayloadKind::Int,
            found: PayloadKind::Str,
        }
    );
}

#[test]
fn channel_send_accepts_ok_and_err_of_one_result_channel() {
    // `Ok`/`Err` collapse to one `Result` payload kind: a
    // `channel<Result<int, string>>` legitimately carries both constructors.
    let mut module = async_opcode_module();
    module.constants.push(Const::Str("e".into())); // id 4
    module.constants.push(Const::Int(2)); // id 5: capacity
    module.functions[0] = func(
        enc(&[
            (Opcode::Const, u32b(5)), // Int(2): capacity (two payloads)
            (Opcode::ChannelNew, vec![]),
            (Opcode::Dup, vec![]),
            (Opcode::Const, u32b(2)),      // Int(1)
            (Opcode::PackOk, vec![]),      // Ok(1)
            (Opcode::ChannelSend, vec![]), // kind Result ([ch, unit])
            (Opcode::Pop, vec![]),
            (Opcode::Const, u32b(4)),      // Str("e")
            (Opcode::PackErr, vec![]),     // Err("e")
            (Opcode::ChannelSend, vec![]), // Result again — accepted
            (Opcode::Return, vec![]),      // returns the send's unit
        ]),
        0,
        0,
    );
    let mut vm = Vm::new(module);
    assert_eq!(vm.run().unwrap(), Value::Unit);
}

// ---------------------------------------------------------------------------
// 0.0.4 T06: the cooperative executor (F6). `run_src` compiles a `.fln` source
// through the full pipeline; each test drives a small async concurrency program
// and asserts on its printed output / return value. These are deterministic:
// the scheduler round-robins FIFO and `yield_now` re-enqueues, so the
// interleaving is stable across runs.
// ---------------------------------------------------------------------------

#[test]
fn async_run_joins_multiple_roots_to_completion() {
    // `std.async.run` spawns independent roots, runs each to completion (round-
    // robin over its suspension points), then returns `unit` to the caller.
    let v = run_src(
        r#"
import std.io;
import std.async;
async func task(name: string, n: int) {
    for i in range(n) { std.async.yield_now(); }
    std.io.println(name, " done");
}
func main() {
    std.async.run([task("a", 3), task("b", 2)]);
    std.io.println("main after run");
}
"#,
    )
    .expect("executor joins the spawned roots");
    assert_eq!(v, Value::Unit);
}

#[test]
fn top_level_await_block_drives_a_suspending_future() {
    // A bare `main`-level `await` on a root that suspends (here `sleep`) boots
    // a blocking drive that waits on the timer and delivers the payload.
    let v = run_src(
        r#"
import std.io;
import std.async;
async func wait_a_bit(): int { std.io.sleep(5); 42 }
func main(): int { x = wait_a_bit() await; std.io.println("waited: ", x as string); 0 }
"#,
    )
    .expect("blocking top-level await drives the root");
    assert_eq!(v, Value::Int(0));
}

#[test]
fn a_failing_task_re_raises_at_the_join() {
    // A task that panics surfaces as a RuntimeError at the join (`std.async.run`),
    // aborting the whole program — the executor does not swallow it.
    let err = run_src(
        r#"
import std.io;
import std.async;
async func boom() { std.io.println("boom"); n = 1 / 0; std.io.println(n as string); }
func main() { std.async.run([boom()]); std.io.println("unreachable"); }
"#,
    )
    .expect_err("the failing task re-raises at the join");
    assert_eq!(err.kind, RuntimeErrorKind::DivisionByZero);
}

#[test]
fn sync_sleep_and_yield_are_no_ops() {
    // Outside an async body the compiler emits no `Suspend`, so a synchronous
    // caller of `sleep`/`yield_now` simply continues (no scheduler, no park).
    let v = run_src(
        r#"
import std.io;
import std.async;
func main() {
    std.io.sleep(1);
    std.async.yield_now();
    std.io.println("sync ok");
}
"#,
    )
    .expect("sync sleep/yield are no-ops");
    assert_eq!(v, Value::Unit);
}

#[test]
fn a_sync_sleep_does_not_leak_a_deadline_into_a_later_async_suspend() {
    // A synchronous `sleep` is a no-op and must not record a deadline that a
    // later unrelated async suspension would mistake for a timer. Here a huge
    // sync `sleep` is followed by an async task that only `yield_now`s (no
    // sleep): if the stale deadline leaked, the task would be parked on a timer
    // and the program would hang on the join.
    let v = run_src(
        r#"
import std.io;
import std.async;
async func ping() { std.async.yield_now(); }
func main() {
    std.io.sleep(999999);      // sync no-op
    std.async.run([ping()]);   // would hang if deadline leaked
    std.io.println("async ok");
}
"#,
    )
    .expect("the async task is not stuck on a leaked sync sleep deadline");
    assert_eq!(v, Value::Unit);
}

#[test]
fn await_of_async_body_that_calls_run_completes() {
    // Regression (T06 executor): `std.async.run` from inside an async body
    // must not signal the join itself — the compiler emits a `Suspend` right
    // after the call, and only once that Suspend parks the caller may
    // `drive_join` run the spawned tasks. With the join signaled early the
    // tasks completed "into" the still-live caller frame (never counted by
    // the JoinWait), the caller parked forever, and main lost its awaited
    // value (a StackShape at the next store).
    let v = run_src(
        r#"
import std.async;
async func nop() { }
async func orch(): int {
    std.async.run([nop()]);
    5
}
func main(): int {
    v = orch() await;
    v
}
"#,
    )
    .expect("awaiting an async body that runs tasks completes");
    assert_eq!(v, Value::Int(5));
}

#[test]
fn nested_nested_run_releases_every_level_in_order() {
    // Regression (T06 executor): a `std.async.run` inside a task that is
    // itself the join target of an outer `std.async.run` must not overwrite
    // the outer waiter. The old single-slot `waiting_join` dropped the outer
    // waiter's parked chain when the inner run parked, so `top` never resumed
    // and its awaiting site lost its value.
    let v = run_src(
        r#"
import std.async;
async func leaf() { std.async.yield_now(); }
async func mid() { std.async.run([leaf()]); }
async func top(): int {
    std.async.run([mid()]);
    42
}
func main(): int { top() await }
"#,
    )
    .expect("two nested std.async.run levels both release");
    assert_eq!(v, Value::Int(42));
}

#[test]
fn run_with_an_empty_task_list_completes() {
    // Regression (T06 executor): `run([])` in an async body parks the caller
    // with zero tasks to wait for — no completion can ever satisfy a counter
    // of 0, so the old counter-based JoinWait parked the caller forever. An
    // empty pending set re-enqueues the caller immediately.
    let v = run_src(
        r#"
import std.async;
async func worker() { tasks: [Future<unit>] = []; std.async.run(move tasks); }
func main() { std.async.run([worker()]); }
"#,
    )
    .expect("run([]) joins trivially");
    assert_eq!(v, Value::Unit);
}

#[test]
fn sibling_completion_does_not_release_a_nested_join_early() {
    // Regression (T06 executor): the join completion is matched by spawned
    // task id, not counted. Here `a` joins one spawned task `c`, while its
    // sibling `b` completes first; `b`'s completion must not release `a`.
    // `a` resumes only after `c` finished — observable through the e2e
    // fixture `nested_run_sibling` (println ordering); this unit variant
    // asserts the join still delivers.
    let v = run_src(
        r#"
import std.async;
async func yielder() { std.async.yield_now(); }
async func idle() { }
async func joiner() {
    std.async.run([yielder()]);
}
func main(): int { std.async.run([joiner(), idle()]); 9 }
"#,
    )
    .expect("the sibling does not release a's join");
    assert_eq!(v, Value::Int(9));
}

#[test]
fn await_of_async_body_that_recvs_after_run_completes() {
    // Same regression shape with a channel in the loop: the awaited body
    // joins its spawned sender and then receives the buffered value.
    let v = run_src(
        r#"
import std.async;
import std.concurrent;
async func sender(ch: channel<int>) {
    ch.send(99);
}
async func orch(): int {
    ch = channel<int>(1);
    peer = std.concurrent.split(ch);
    std.async.run([sender(move ch)]);
    peer.recv()
}
func main(): int {
    v = orch() await;
    v
}
"#,
    )
    .expect("awaiting an async body that runs a channel task completes");
    assert_eq!(v, Value::Int(99));
}

#[test]
fn run_from_a_sync_helper_joins_in_place() {
    // Regression (0.0.4 review): a *synchronous* helper running inside a task
    // inherits `is_future` but emits no `Suspend`, so arming the async-body
    // join expectation there stranded the spawned ids until some unrelated
    // task's `Suspend` consumed them — the join contract broke (the caller
    // continued past `run(...)` before its tasks ran, and a timer-ordered
    // variant lost a continuation silently). The builtin now detects the
    // sync-helper frame (its code does not open with `AsyncStart`) and joins
    // in place. This pins the in-place join through its consequence: a
    // spawned task that can only be satisfied by the helper's *continuation*
    // is a `ChannelDeadlock` — under the old behavior the helper kept
    // running and the program completed with the value.
    let err = run_src(
        r#"
import std.async;
import std.concurrent;
async func waiter(ch: channel<int>) {
    v = ch.recv();
}
func helper(ch: channel<int>) {
    std.async.run([waiter(move ch)]);
}
async func orch(): int {
    ch = channel<int>(0);
    peer = std.concurrent.split(ch);
    helper(move peer);
    ch.send(5);
    5
}
func main(): int {
    orch() await
}
"#,
    )
    .expect_err("the in-place join cannot satisfy a task waiting on the helper's continuation");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);
}

#[test]
fn run_from_a_sync_helper_completes_spawned_tasks_before_returning() {
    // The positive twin of the in-place-join pin: the spawned task completes
    // *during* the builtin, so the buffered value is already there when the
    // helper's caller receives.
    let v = run_src(
        r#"
import std.async;
import std.concurrent;
async func sender(ch: channel<int>) {
    ch.send(99);
}
func helper(ch: channel<int>) {
    std.async.run([sender(move ch)]);
}
async func orch(): int {
    ch = channel<int>(1);
    peer = std.concurrent.split(ch);
    helper(move peer);
    ch.recv()
}
func main(): int {
    orch() await
}
"#,
    )
    .expect("the sync helper's run joins before returning");
    assert_eq!(v, Value::Int(99));
}

#[test]
fn nested_sync_helper_run_inside_a_driven_task_completes() {
    // The in-place join runs *inside* `drive_join`'s task loop (the helper's
    // task was resumed by an outer join): the driven ids complete without
    // disturbing the outer bookkeeping, and the outer task continues.
    let v = run_src(
        r#"
import std.async;
import std.concurrent;
async func leaf(ch: channel<int>) {
    ch.send(7);
}
func helper(ch: channel<int>) {
    std.async.run([leaf(move ch)]);
}
async func mid(res: channel<int>) {
    ch = channel<int>(1);
    peer = std.concurrent.split(ch);
    helper(move peer);
    got = ch.recv();
    res.send(got);
}
func main(): int {
    res = channel<int>(1);
    rpeer = std.concurrent.split(res);
    tasks = [mid(move rpeer)];
    std.async.run(move tasks);
    res.recv()
}
"#,
    )
    .expect("an in-place join nested inside a driven task completes");
    assert_eq!(v, Value::Int(7));
}

// ---------------------------------------------------------------------------
// 0.0.4 T07: channels (F9). Source-level tests through the full pipeline —
// the scheduler round-robin and the channel wake paths are deterministic:
// a task always runs to its next suspension point before yielding.
// ---------------------------------------------------------------------------

#[test]
fn channel_buffered_send_then_recv_is_fifo() {
    // Buffered channel: all sends fit, then all recvs come out in send order.
    let v = run_src(
        r#"
import std.io;
import std.async;
import std.collection.range;
import std.concurrent;
async func producer(ch: channel<int>) {
    for i in range(4) { ch.send(i); }
}
async func consumer(ch: channel<int>) {
    for _ in range(4) { std.io.println(ch.recv() as string); }
}
func main() {
    ch = channel<int>(4);
    peer = std.concurrent.split(ch);
    std.async.run([producer(move ch), consumer(move peer)]);
}
"#,
    )
    .expect("buffered channel round-trips");
    assert_eq!(v, Value::Unit);
    // FIFO order is the observable behavior; captured by the e2e fixture
    // `channel_basic` (stdout comparison) — here only the value is checked.
}

#[test]
fn channel_rendezvous_hands_off_between_parked_tasks() {
    // Rendezvous (cap 0): the receiver parks first, the sender's handoff
    // injects the payload into its resumed frame, and the sender continues.
    let v = run_src(
        r#"
import std.io;
import std.async;
import std.collection.range;
import std.concurrent;
async func sender(ch: channel<int>) {
    for i in range(3) { ch.send(i); }
}
async func receiver(ch: channel<int>) {
    for _ in range(3) { std.io.println(ch.recv() as string); }
}
func main() {
    ch = channel<int>(0);
    peer = std.concurrent.split(ch);
    std.async.run([sender(move ch), receiver(move peer)]);
}
"#,
    )
    .expect("rendezvous handoff completes all three sends");
    assert_eq!(v, Value::Unit);
}

#[test]
fn channel_park_does_not_count_as_a_nested_join_completion() {
    // A nested `std.async.run` whose spawned task parks on a channel must not
    // be counted as completed by the join (the `suspended_on_channel` signal):
    // the waiter would otherwise resume before the channel work finishes.
    let v = run_src(
        r#"
import std.io;
import std.async;
import std.collection.range;
import std.concurrent;
async func worker(ch: channel<int>, n: int) {
    ch.send(n);
}
async func feeder(ch: channel<int>) {
    for i in range(2) {
        std.io.println(ch.recv() as string);
    }
}
async func spawner(ch: channel<int>) {
    peer = std.concurrent.split(ch);
    std.async.run([worker(move ch, 7), worker(move peer, 9)]);
    std.io.println("spawner done");
}
func main() {
    ch = channel<int>(2);
    sub = std.concurrent.split(ch);
    std.async.run([spawner(move ch), feeder(move sub)]);
}
"#,
    )
    .expect("nested run with channel parks completes in order");
    assert_eq!(v, Value::Unit);
}

#[test]
fn sync_recv_on_an_empty_channel_is_channel_deadlock() {
    // T07b: in a synchronous main nothing can ever fill the channel, so the
    // blocking recv is the immediate `ChannelDeadlock` (located at the recv).
    let err = run_src(
        r#"
import std.concurrent;
func main() {
    ch = channel<int>(0);
    ch.recv();
}
"#,
    )
    .expect_err("sync recv on an empty channel deadlocks");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);
}

#[test]
fn all_tasks_blocked_on_channels_is_channel_deadlock() {
    // T07b: two tasks, each waiting for the other's channel — no ready task,
    // no timer, so the scheduler detects the deadlock instead of hanging.
    let err = run_src(
        r#"
import std.async;
import std.concurrent;
async func wait_on(ch: channel<int>) {
    ch.recv();
}
func main() {
    ch = channel<int>(0);
    std.async.run([wait_on(move ch)]);
}
"#,
    )
    .expect_err("a lone receiver with no sender deadlocks");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);
}

#[test]
fn channel_send_result_is_unit_and_recv_yields_the_payload() {
    // `send` has type `unit` (its result can be discarded by the statement
    // wrapper — the ChannelSend opcode leaves `Unit` on the stack); `recv`
    // yields the payload into an expression.
    let v = run_src(
        r#"
import std.concurrent;
func main(): int {
    ch = channel<int>(2);
    u = ch.send(41);
    ch.recv() + 1
}
"#,
    )
    .expect("send returns unit, recv returns the payload");
    assert_eq!(v, Value::Int(42));
}

#[test]
fn negative_channel_capacity_is_invalid_channel_capacity() {
    // T07e: the capacity is an arbitrary int expression; a negative one is
    // `InvalidChannelCapacity` at the ChannelNew instruction.
    let err = run_src(
        r#"
import std.concurrent;
func main() {
    ch = channel<int>(0 - 1);
}
"#,
    )
    .expect_err("a negative capacity is rejected at ChannelNew");
    assert_eq!(err.kind, RuntimeErrorKind::InvalidChannelCapacity);
}

#[test]
fn channel_waiters_registry_is_pruned_after_tasks_unpark() {
    // T07: the waiter registry roots channels that hold parked tasks. Once
    // every parked chain has been woken the roots must go — otherwise one
    // `Rc` per channel ever parked on pins its buffer for the program's
    // lifetime (a leak by construction on long runs).
    let src = r#"
import std.async;
import std.collection.range;
import std.concurrent;
async func producer(ch: channel<int>) {
    for i in range(4) { ch.send(i); }
}
async func consumer(ch: channel<int>) {
    for _ in range(4) { ch.recv(); }
}
func main() {
    ch = channel<int>(2);
    peer = std.concurrent.split(ch);
    std.async.run([producer(move ch), consumer(move peer)]);
}
"#;
    let module = fleen_compiler::compile(src).expect("compile channel source");
    let mut vm = Vm::new(module);
    let v = vm.run().expect("producer/consumer completes");
    assert_eq!(v, Value::Unit);
    assert_eq!(
        vm.channel_waiter_count(),
        0,
        "no channel keeps a waiter root after its tasks were woken"
    );
}

#[test]
fn two_parked_senders_wake_in_fifo_arrival_order() {
    // T07 (FIFO): two producers park on a rendezvous channel *before* the
    // feeder runs (round-robin runs p1, then p2, then the feeder) — they must
    // be woken in arrival order, p1's value before p2's in each round. The
    // feeder folds the stream into one number: p1 sends 10, 11 and p2 sends
    // 20, 21, so arrival order 10, 20, 11, 21 gives 10201121; a LIFO sender
    // queue would wake p2 first (20102111). All three tasks live in one
    // `run` (a join over parked senders with no receiver is a real T07b
    // deadlock); the feeder hands the total back through a second channel.
    let v = run_src(
        r#"
import std.async;
import std.collection.range;
import std.concurrent;
async func p1(ch: channel<int>) {
    ch.send(10);
    ch.send(11);
}
async func p2(ch: channel<int>) {
    ch.send(20);
    ch.send(21);
}
async func feeder(ch: channel<int>, out: channel<int>) {
    total = 0;
    for _ in range(4) {
        total = total * 100 + ch.recv();
    }
    out.send(total);
}
func main(): int {
    ch = channel<int>(0);
    a = std.concurrent.split(ch);
    b = std.concurrent.split(ch);
    // Buffered (cap 1): the feeder's result send must fit without the
    // receiver being parked — `run` joins the feeder, so a rendezvous
    // result-send would deadlock against the post-run recv (T07b correctly
    // flags that shape).
    out = channel<int>(1);
    ra = std.concurrent.split(out);
    std.async.run([p1(move ch), p2(move a), feeder(move b, move ra)]);
    out.recv()
}
"#,
    )
    .expect("parked senders wake in FIFO arrival order");
    assert_eq!(v, Value::Int(10201121));
}

// ---------------------------------------------------------------------------
// 0.0.6 T06: enum opcodes (0xCB–0xCD)
// ---------------------------------------------------------------------------

/// A v6 module with one enum (`Red`: no payloads, `Green`: one payload) whose
/// `main` runs `entry`. Hand-built so the VM dispatch can be exercised
/// directly, including forged operands verify would reject.
fn enum_vm_module(entry: Box<[u8]>) -> Module {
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
            ]),
            // A legacy v6 module: the arity field does not exist on the wire.
            type_param_count: 0,
        }],
        version: 6,
        constants: vec![Const::Str("main".into())],
        functions: vec![func(entry, 0, 0)],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn enum_new_is_and_payload_round_trip() {
    // `True` becomes the payload; `EnumNew(0, 1)` wraps it, `EnumPayload`
    // unwraps it again — the value round-trips through the runtime enum.
    let m = enum_vm_module(enc(&[
        (Opcode::True, vec![]),
        (Opcode::EnumNew, [u16b(0), u16b(1)].concat()),
        (Opcode::EnumPayload, [u16b(1), u16b(0)].concat()),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));

    // A zero-payload variant needs nothing on the stack (Δ +1) and `EnumIs`
    // compares the variant id that rides the value.
    let m = enum_vm_module(enc(&[
        (Opcode::EnumNew, [u16b(0), u16b(0)].concat()),
        (Opcode::Dup, vec![]),
        (Opcode::EnumIs, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));

    // `EnumIs` against a different variant id answers false, not an error.
    let m = enum_vm_module(enc(&[
        (Opcode::EnumNew, [u16b(0), u16b(0)].concat()),
        (Opcode::EnumIs, u16b(1)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(false));
}

#[test]
fn enum_new_forged_enum_id_is_defensively_rejected() {
    // Enum id 9 with only one enum defined: the VM backstop (verify rejects
    // it first in compiled code) reports `EnumIndexOutOfRange` for the id.
    let m = enum_vm_module(enc(&[
        (Opcode::EnumNew, [u16b(9), u16b(0)].concat()),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::EnumIndexOutOfRange(9)
    );
}

#[test]
fn enum_new_forged_variant_id_is_defensively_rejected() {
    // Variant id 2 in a two-variant enum: its own defensive kind (0.0.6 T07
    // review) so the message names the enum and the offending variant id.
    let m = enum_vm_module(enc(&[
        (Opcode::EnumNew, [u16b(0), u16b(2)].concat()),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::EnumVariantOutOfRange {
            enum_id: 0,
            variant: 2
        }
    );
}

#[test]
fn enum_payload_variant_mismatch_is_defensively_rejected() {
    // The value carries variant 1 but the instruction names variant 0:
    // `EnumPayload` must refuse to unwrap a foreign variant (forged
    // bytecode — the D4 defensive check).
    let m = enum_vm_module(enc(&[
        (Opcode::True, vec![]),
        (Opcode::EnumNew, [u16b(0), u16b(1)].concat()),
        (Opcode::EnumPayload, [u16b(0), u16b(0)].concat()),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::EnumPayloadMismatch { variant_ref: 0 }
    );
}

#[test]
fn enum_payload_index_out_of_range_is_defensively_rejected() {
    // Variant 1 carries one payload; asking for index 1 is out of range.
    let m = enum_vm_module(enc(&[
        (Opcode::True, vec![]),
        (Opcode::EnumNew, [u16b(0), u16b(1)].concat()),
        (Opcode::EnumPayload, [u16b(1), u16b(1)].concat()),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::EnumPayloadMismatch { variant_ref: 1 }
    );
}

#[test]
fn enum_is_on_non_enum_value_is_defensively_rejected() {
    // `EnumIs` on an int (forged bytecode — typeck only emits it under an
    // enum scrutinee): the defensive family, not a silent false.
    let m = enum_vm_module(enc(&[
        (Opcode::Const, u32b(0)),
        (Opcode::EnumIs, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::EnumPayloadMismatch { variant_ref: 0 }
    );
}

#[test]
fn enum_eq_is_defensively_rejected() {
    // `==` on an enum value: typeck rejects the source form; hand-written
    // bytecode hits the VM backstop (same posture as struct/array, D3).
    let m = enum_vm_module(enc(&[
        (Opcode::EnumNew, [u16b(0), u16b(0)].concat()),
        (Opcode::EnumNew, [u16b(0), u16b(0)].concat()),
        (Opcode::Eq, vec![]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ArithTypeMismatch
    );
}

#[test]
fn enum_value_moves_out_of_its_slot() {
    // An owned enum stored in a local moves with `MoveLocal` (the slot is
    // cleared to Unit) and the value survives the move intact.
    let code = enc(&[
        (Opcode::True, vec![]),
        (Opcode::EnumNew, [u16b(0), u16b(1)].concat()),
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::MoveLocal, u16b(0)),
        (Opcode::EnumPayload, [u16b(1), u16b(0)].concat()),
        (Opcode::Return, vec![]),
    ]);
    let mut m = enum_vm_module(code.clone());
    m.functions = vec![func(code, 0, 1)];
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));
}

// ---------------------------------------------------------------------------
// Scheduler unit tests (0.0.4 T06)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod scheduler_tests {
    use super::super::executor::{Scheduler, Task};
    use super::super::frame::{FutureFrame, FutureState};
    use super::super::value::Value;
    use fleen_compiler::codegen::FuncId;

    fn dummy_frame() -> FutureFrame {
        FutureFrame {
            func: FuncId(0),
            resume_pc: 0,
            locals: vec![Value::Unit],
            operands: vec![],
            state: FutureState::Resumable,
            task_id: 0,
        }
    }

    fn dummy_task() -> Task {
        Task {
            chain: vec![dummy_frame()],
            ready_at_ms: None,
        }
    }

    fn timer_task(ms: i64) -> Task {
        Task {
            chain: vec![dummy_frame()],
            ready_at_ms: Some(ms),
        }
    }

    #[test]
    fn new_scheduler_is_empty() {
        let s = Scheduler::new();
        assert!(s.is_empty());
    }

    #[test]
    fn push_ready_then_next_task_returns_it() {
        let mut s = Scheduler::new();
        s.push_ready(dummy_task());
        assert!(!s.is_empty());
        let t = s.next_task().expect("task available");
        assert!(s.is_empty());
        assert!(t.ready_at_ms.is_none());
    }

    #[test]
    fn ready_tasks_win_over_timers() {
        let mut s = Scheduler::new();
        // Enqueue a timer task far in the future
        s.enqueue(timer_task(1000));
        // Enqueue a ready task
        s.push_ready(dummy_task());
        // Ready task must come first (round-robin)
        let t = s.next_task().expect("ready task first");
        assert!(t.ready_at_ms.is_none());
        // Timer still in scheduler
        assert!(!s.is_empty());
        // Next is the timer (after waiting, but we use a fake now)
        // We can't easily test the sleep, but the ordering is correct.
    }

    #[test]
    fn timer_task_is_promoted_when_due() {
        let mut s = Scheduler::new();
        // Enqueue a timer with deadline 0 (already due)
        s.enqueue(timer_task(0));
        // next_task will promote it and return it
        let t = s.next_task().expect("timer promoted");
        assert!(t.ready_at_ms.is_none());
        assert!(s.is_empty());
    }

    #[test]
    fn ready_before_timer_even_if_timer_due_sooner() {
        let mut s = Scheduler::new();
        // Timer with very early deadline (but in future), ready task added after
        s.enqueue(timer_task(1000));
        s.push_ready(dummy_task());
        // Ready task wins (next_task promotes timers first, then pops ready)
        let t = s.next_task().expect("ready wins");
        assert!(t.ready_at_ms.is_none());
        // Timer still in scheduler
        assert!(!s.is_empty());
    }

    #[test]
    fn enqueue_routes_by_deadline() {
        let mut s = Scheduler::new();
        s.enqueue(timer_task(100));
        s.push_ready(dummy_task());
        // Both should be in scheduler
        assert!(!s.is_empty());
        // Ready first
        let t1 = s.next_task().expect("first");
        assert!(t1.ready_at_ms.is_none());
        // Timer second
        let t2 = s.next_task().expect("second");
        assert!(t2.ready_at_ms.is_none());
        assert!(s.is_empty());
    }
}

// ---------------------------------------------------------------------------
// 0.0.7 T08: VM confirmation card — bytecode v7 parameterized enums (D8).
//
// The v7 `enum_defs` arity field is descriptive (D8): `Value::Enum`,
// `EnumNew`/`EnumIs`/`EnumPayload`, and the defensive errors are unchanged,
// so there is no VM support code to add. These tests pin the confirmations
// the card asks for: a parameterized enum compiles, decodes, and executes
// through the full toolchain. (The decoder is the shared
// `fleen_compiler::codegen::flnc` reader — the VM has no reader of its own;
// the run gate `1..=7` landed with T07 in `Vm::run_inner`.)
// ---------------------------------------------------------------------------

#[test]
fn v7_parameterized_enum_runs_through_the_full_toolchain() {
    let src = "\
enum Option<T> {
    Some(T),
    None,
}
func find(x: int): Option<int> {
    if x > 0 { Option.Some(x) } else { Option.None }
}
func main(): int {
    choose find(3) {
        when Some(v) { v }
        when None { 0 - 1 }
    }
}
";
    let v = run_src(src).expect("runs");
    assert_eq!(v, Value::Int(3));
}

#[test]
fn v7_parameterized_enum_entry_value_keeps_the_enum_shape() {
    // D8: `Value::Enum` shape unchanged — the type parameter is a
    // compile-time fact, only the variant id and payload values ride.
    let src = "\
enum Option<T> {
    Some(T),
    None,
}
func main(): Option<int> = Option.Some(42)
";
    let v = run_src(src).expect("runs");
    let Value::Enum { variant, payload } = v else {
        panic!("expected an enum value, got {v:?}");
    };
    assert_eq!(variant, 0); // 0 = Some
    assert_eq!(payload.as_ref(), &[Value::Int(42)]);
}

#[test]
fn v7_flnc_round_trip_runs_an_owned_parameterized_enum() {
    // The v7 `.flnc` gains one u32 per `enum_defs` entry (D8); the shared
    // decoder consumes it and the VM executes the result unchanged. An
    // owned parameter (`Option<string>`) exercises the owned payload flow.
    let src = "\
enum Option<T> {
    Some(T),
    None,
}
func main(): string {
    s = Option.Some(\"hi\");
    choose move s {
        when Some(t) { t }
        when None { \"none\" }
    }
}
";
    let module = fleen_compiler::compile(src).expect("compile");
    assert_eq!(module.version, MODULE_VERSION, "current output is v7");
    let bytes = fleen_compiler::codegen::to_bytes(&module);
    let decoded = fleen_compiler::codegen::from_bytes(&bytes).expect("decode");
    assert_eq!(
        decoded.version, MODULE_VERSION,
        "the v7 stream decodes as v7, arity field consumed"
    );
    let v = Vm::new(decoded).run().expect("runs");
    assert_eq!(v, Value::Str("hi".into()));
}

// ------------------- 0.0.8 T07: bytecode v8 accepted by the VM -------------

#[test]
fn v8_module_without_partial_apply_runs_normally() {
    // D15: the VM is flag-blind and accepts v8 unconditionally — structurally
    // v8 differs from v7 by the `PartialApply` opcode only, so a v8 module
    // with no partial calls executes exactly like v7.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(7)],
        functions: vec![func(
            enc(&[(Opcode::Const, u32b(1)), (Opcode::Return, vec![])]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run(), Ok(Value::Int(7)));
}

/// The three-argument callee shared by the T08 partial tests: returns
/// `a + b + c` (params occupy slots 0..3).
fn add3() -> Func {
    func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(1)),
            (Opcode::IAdd, vec![]),
            (Opcode::LoadLocal, u16b(2)),
            (Opcode::IAdd, vec![]),
            (Opcode::Return, vec![]),
        ]),
        3,
        3,
    )
}

/// The box-reading callee shared by the deep-copy soundness test: returns
/// the pointee of its box parameter.
fn read_box() -> Func {
    func(
        enc(&[
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::DerefBox, vec![]),
            (Opcode::Return, vec![]),
        ]),
        1,
        1,
    )
}

/// A one-parameter callee for the forged fork-kind-capture tests: the
/// partial applies exactly one (channel) argument.
fn add1() -> Func {
    func(
        enc(&[(Opcode::LoadLocal, u16b(0)), (Opcode::Return, vec![])]),
        1,
        1,
    )
}

#[test]
fn partial_apply_then_callvalue_consumes_captures() {
    // T08/D13/D15: `PartialApply 2` folds two arguments into the function
    // value's capture list; the later `CallValue 1` consumes
    // `captures.len() + argc == 3 == params` and runs to completion.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::PartialApply, vec![2]),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::Const, u32b(3)),
            (Opcode::CallValue, vec![1]),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
        ],
        functions: vec![main, add3()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(60));
}

#[test]
fn callvalue_total_must_equal_callee_params() {
    // D15: the call consumes `captures.len() + argc` values and that total
    // must equal the callee's `params` — here 2 + 0 == 2 != 3, so the
    // shape check rejects the call even though `argc` alone would be
    // "fine" for a zero-arg-looking call site.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::Const, u32b(2)),
            (Opcode::PartialApply, vec![2]),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::CallValue, vec![0]),
            (Opcode::Return, vec![]),
        ]),
        0,
        1,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(10), Const::Int(20)],
        functions: vec![main, add3()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::StackShape
    );
}

#[test]
fn partial_apply_on_non_function_is_defensive() {
    // verify rejects PartialApply under a non-function; the VM's arm keeps
    // the same defensive posture for hand-forged bytecode. `StackShape` is
    // the kind the VM's shape-violation backstops use — the operand has the
    // wrong type for the instruction's stack contract.
    let main = func(
        enc(&[
            (Opcode::Const, u32b(1)),
            (Opcode::PartialApply, vec![0]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(5)],
        functions: vec![main],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::StackShape
    );
}

#[test]
fn chained_partial_apply_extends_captures() {
    // D13/D15 flag-blind uniformity: applying an already-captured value
    // *extends* the capture list in source order, so a chain of
    // `PartialApply 1`s reads like supplying the arguments one at a time;
    // the final call consumes all three captures.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::PartialApply, vec![1]),
            (Opcode::Const, u32b(2)),
            (Opcode::PartialApply, vec![1]),
            (Opcode::Const, u32b(3)),
            (Opcode::PartialApply, vec![1]),
            (Opcode::CallValue, vec![0]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(10),
            Const::Int(20),
            Const::Int(30),
        ],
        functions: vec![main, add3()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(60));
}

#[test]
fn partial_deep_copy_two_copies_consume_own_snapshots() {
    // D11 soundness: `Dup` of a captured function value deep-copies the
    // capture list (here an owned heap `Boxed` snapshot). Each copy is
    // called separately and consumes *its own* snapshot — a shared or
    // drained list would leave the second call with an empty capture list
    // and fail the `captures + argc == params` shape check.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::AllocBox, vec![]),
            (Opcode::PartialApply, vec![1]),
            (Opcode::Dup, vec![]),
            (Opcode::StoreLocal, u16b(0)),
            (Opcode::StoreLocal, u16b(1)),
            (Opcode::LoadLocal, u16b(0)),
            (Opcode::CallValue, vec![0]),
            (Opcode::LoadLocal, u16b(1)),
            (Opcode::CallValue, vec![0]),
            (Opcode::IAdd, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
        2,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(42)],
        functions: vec![main, read_box()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(84));
}

#[test]
fn partial_with_channel_capture_is_refused_on_copy() {
    // The capture-aware `deep_fork_kind` backstop: a channel *captured*
    // inside a partial aliases on copy exactly like one buried in an
    // array, so a plain copy load (`q = p`, Func is Copy) is refused with
    // `ChannelNotClonable` — the value still travels by move. The typeck
    // gap that admits Future/channel captured params (T05/D9 excludes
    // only ref/ptr) makes this reachable from legal source, not just
    // forged bytecode.
    let src = r#"
#feature curry
import std.concurrent;
grab: (channel<int>, int) -> int
grab(c, n) { n }
main: () -> int
main() {
    ch = channel<int>(4);
    p = grab(move ch);
    q = p;
    q(1)
}
"#;
    let module = fleen_compiler::compile(src).expect("typeck admits a channel capture (T05 gap)");
    assert_eq!(module.version, 8);
    let err = Vm::new(module).run().unwrap_err();
    assert_eq!(err.kind, RuntimeErrorKind::ChannelNotClonable);
}

#[test]
fn captured_partial_crosses_an_await_boundary_as_a_value() {
    // D12: a partial is an ordinary value — it is bound into the future's
    // frame as a parameter, sits there across a suspending `sleep`, and is
    // called after the coroutine resumes. The future is created only at
    // the final `use(p, 5)` call; no new boundary rule.
    let src = r#"
#feature curry
import std.io;
add: int -> int -> int
add(a, b) { a + b }
async apply: (int -> int, int) -> int
apply(f, x) { std.io.sleep(1); f(x) }
main: () -> int
main() {
    p = add(10);
    apply(p, 5) await
}
"#;
    let module =
        fleen_compiler::compile(src).expect("partial-typed parameter compiles under curry");
    // D13: the partial lifts the module to v8.
    assert_eq!(module.version, 8);
    assert_eq!(Vm::new(module).run().unwrap(), Value::Int(15));
}

#[test]
fn partial_apply_refuses_a_fork_kind_capture() {
    // T08 review fix: a capture list is a storage location (D9 — it joins
    // the `PtrNotStorable` ban list), and a Channel captured into it would
    // alias the shared buffer. The typeck gate admits Future/Channel
    // partials (only ref/ptr params are banned), so the VM must refuse at
    // the apply itself, not at some later copy path. Forge:
    // `ChannelNew 1; LoadFunc 1; PartialApply 1` — the apply pops the
    // channel argument and rejects it with `ChannelNotClonable`.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::ChannelNew, vec![]),
            (Opcode::PartialApply, vec![1]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![main, add1()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ChannelNotClonable
    );
}

#[test]
fn chained_partial_apply_of_a_channel_is_refused_at_the_reapply() {
    // The sharpest pre-fix hole: the *first* apply moves the channel into
    // the capture list (no copy, no alias), but the second apply *clones*
    // the existing list to extend it — an Rc alias with no refusal. The
    // fix guards the re-apply clone: this must fail at the second
    // `PartialApply`, before any copy path ever sees the value.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::ChannelNew, vec![]),
            (Opcode::PartialApply, vec![1]),
            (Opcode::PartialApply, vec![0]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![main, add1()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ChannelNotClonable
    );
}

#[test]
fn deref_box_of_a_partial_with_a_fork_kind_capture_is_refused() {
    // T08 review fix: `DerefBox` copies the pointee out (the same
    // copy-out posture as `GetField`/`EnumPayload`, which the commit
    // backstopped but this site was missed). `Func` is Copy, so `box p`
    // over a partial is source-reachable; a box holding a partial whose
    // capture is a channel must refuse the copy with `ChannelNotClonable`.
    let main = func(
        enc(&[
            (Opcode::LoadFunc, u16b(1)),
            (Opcode::Const, u32b(1)),
            (Opcode::ChannelNew, vec![]),
            (Opcode::PartialApply, vec![1]),
            (Opcode::AllocBox, vec![]),
            (Opcode::DerefBox, vec![]),
            (Opcode::Return, vec![]),
        ]),
        0,
        0,
    );
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 8,
        constants: vec![Const::Str("main".into()), Const::Int(1)],
        functions: vec![main, add1()],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::ChannelNotClonable
    );
}

// ---------------------------------------------------------------------------
// 0.0.11 (review follow-up): NewMap runtime semantics — duplicate-key
// overwrite (D8, consistent with `std.map.insert`), the Result-payload map
// lookup (`m[k][k2]`: the inner `ArrGet` peeks the Ok payload), and the
// `std.map.insert` / `std.map.remove` functional (consuming) posture (D2).
// Hand-written v9 modules; NewMap's u16 operand = the pair count.
// ---------------------------------------------------------------------------

#[test]
fn new_map_duplicate_key_overwrites_in_place() {
    // map { 1 -> "a", 1 -> "b" }: the second pair overwrites the first
    // (D8, same posture as std.map.insert). One entry, value "b".
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(1),
            Const::Str("a".into()),
            Const::Str("b".into()),
        ],
        functions: vec![func(
            enc(&[
                (Opcode::Const, u32b(1)), // key 1
                (Opcode::Const, u32b(2)), // "a"
                (Opcode::Const, u32b(1)), // key 1 again
                (Opcode::Const, u32b(3)), // "b"
                (Opcode::NewMap, u16b(2)),
                (Opcode::Return, vec![]),
            ]),
            0,
            0,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    let out = Vm::new(m).run().unwrap();
    let Value::Map(cell) = out else {
        panic!("expected a map, got {out:?}")
    };
    let borrowed = &*cell;
    assert_eq!(
        borrowed.order.len(),
        1,
        "duplicate key collapses to one entry"
    );
    assert_eq!(borrowed.data.len(), 1);
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(1))),
        Some(&Value::Str("b".into()))
    );
}

#[test]
fn arr_get_through_result_payload_reads_nested_map() {
    // m = { 1 -> { 2 -> "x" } }: the outer `m[1]` leaves Ok(map) on the
    // stack; the chained inner `m[1][2]` must peek the Ok payload (D4).
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(1), // outer key
            Const::Int(2), // inner key
            Const::Str("x".into()),
        ],
        functions: vec![func(
            enc(&[
                // locals: slot 0 = m (outer map)
                (Opcode::Const, u32b(1)),  // outer key 1
                (Opcode::Const, u32b(2)),  // inner key 2
                (Opcode::Const, u32b(3)),  // "x"
                (Opcode::NewMap, u16b(1)), // inner map { 2 -> "x" }
                (Opcode::NewMap, u16b(1)), // outer map { 1 -> inner }
                (Opcode::StoreLocal, u16b(0)),
                (Opcode::LoadLocal, u16b(0)), // m
                (Opcode::Const, u32b(1)),     // outer key 1
                (Opcode::ArrGet, vec![]),     // Ok(inner map)
                (Opcode::Const, u32b(2)),     // inner key 2
                (Opcode::ArrGet, vec![]),     // Ok("x") — peeked the Ok payload
                (Opcode::UnwrapOk, vec![]),   // "x"
                (Opcode::Return, vec![]),
            ]),
            0,
            1,
        )],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("x".into()));
}

#[test]
fn std_map_insert_then_get_roundtrip() {
    // std.map.insert({1 -> "a"}, 2, "b") consumes the input and returns a
    // fresh map (D2): len 2, get(2) = Ok("b").
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![
            Const::Str("std.map.insert".into()),
            Const::Int(1),
            Const::Str("a".into()),
            Const::Int(2),
            Const::Str("b".into()),
        ],
        functions: vec![
            func(
                enc(&[
                    (Opcode::Const, u32b(1)), // key 1
                    (Opcode::Const, u32b(2)), // "a"
                    (Opcode::NewMap, u16b(1)),
                    // args: (m, 2, "b") — push arg0 first (bottom)
                    (Opcode::Const, u32b(3)), // 2
                    (Opcode::Const, u32b(4)), // "b"
                    (Opcode::Call, u16b(1)),
                    // stack: fresh map; get(2) via ArrGet → Ok("b"), unwrap
                    (Opcode::Const, u32b(3)), // key 2
                    (Opcode::ArrGet, vec![]),
                    (Opcode::UnwrapOk, vec![]),
                    (Opcode::Return, vec![]),
                ]),
                0,
                0,
            ),
            Func {
                name: ConstId(0),
                params: 3,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Str("b".into()));
}

#[test]
fn std_map_remove_removes_key_from_fresh_map() {
    // remove({1 -> "a", 2 -> "b"}, 1) → fresh map without key 1: get(1)
    // misses (Err), get(2) hits.
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![
            Const::Str("std.map.remove".into()),
            Const::Int(1),
            Const::Str("a".into()),
            Const::Int(2),
            Const::Str("b".into()),
        ],
        functions: vec![
            func(
                enc(&[
                    (Opcode::Const, u32b(1)), // key 1
                    (Opcode::Const, u32b(2)), // "a"
                    (Opcode::Const, u32b(3)), // key 2
                    (Opcode::Const, u32b(4)), // "b"
                    (Opcode::NewMap, u16b(2)),
                    (Opcode::Const, u32b(1)), // remove key: 1
                    (Opcode::Call, u16b(1)),
                    // stack: {2 -> "b"}; get(1) → Err (propagate as-is)
                    (Opcode::Const, u32b(1)),
                    (Opcode::ArrGet, vec![]), // Err("key not found")
                    (Opcode::IsErr, vec![]),
                    (Opcode::Return, vec![]),
                ]),
                0,
                0,
            ),
            Func {
                name: ConstId(0),
                params: 2,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(Vm::new(m).run().unwrap(), Value::Bool(true));
}

#[test]
fn std_map_entries_returns_ordered_pairs_as_tuples() {
    // std.map.entries({1 -> "a", 2 -> "b"}) → [(1, "a"), (2, "b")].
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![
            Const::Str("std.map.entries".into()),
            Const::Int(1),
            Const::Str("a".into()),
            Const::Int(2),
            Const::Str("b".into()),
        ],
        functions: vec![
            func(
                enc(&[
                    (Opcode::Const, u32b(1)),
                    (Opcode::Const, u32b(2)),
                    (Opcode::Const, u32b(3)),
                    (Opcode::Const, u32b(4)),
                    (Opcode::NewMap, u16b(2)),
                    (Opcode::Call, u16b(1)),
                    (Opcode::Return, vec![]),
                ]),
                0,
                0,
            ),
            Func {
                name: ConstId(0),
                params: 1,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(
            vec![
                Value::Tuple(Box::new([Value::Int(1), Value::Str("a".into())])),
                Value::Tuple(Box::new([Value::Int(2), Value::Str("b".into())])),
            ]
            .into_boxed_slice()
        )
    );
}

#[test]
fn std_map_entries_of_empty_map_is_empty_array() {
    let m = Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: 9,
        constants: vec![Const::Str("std.map.entries".into())],
        functions: vec![
            func(
                enc(&[
                    (Opcode::NewMap, u16b(0)),
                    (Opcode::Call, u16b(1)),
                    (Opcode::Return, vec![]),
                ]),
                0,
                0,
            ),
            Func {
                name: ConstId(0),
                params: 1,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    };
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Arr(Vec::new().into_boxed_slice())
    );
}

// ---------------------------------------------------------------------------
// 0.1.0 A-T11: the tuple opcodes (0xA7–0xAA, bytecode v10). `Value::Tuple`
// is a runtime-only value (not serialized, the Map posture): `TupleNew`
// builds it from n elements in source order, `TupleGet` projects a runtime
// index (D6: Copy element → copy, owned element → deep copy),
// `TupleIs` is the identity that validates tuple-ness (§5.23), and
// `TuplePayload` projects a compile-time pattern index.
// ---------------------------------------------------------------------------

use fleen_compiler::codegen::MODULE_VERSION_V10;

fn v10_module_with_entry(entry_code: Box<[u8]>) -> Module {
    // Constants: 0 = "main" (the function name); 1/2 = the tuple elements;
    // 3/4/5 = the index probes 0/1/2; 6 = the negative-index probe.
    // The entry gets one local (the tuple slot the projection tests use).
    let mut m = module_with_entry(entry_code);
    m.version = MODULE_VERSION_V10;
    m.constants.extend([
        Const::Int(7),
        Const::Int(8),
        Const::Int(0),
        Const::Int(1),
        Const::Int(2),
        Const::Int(-1),
    ]);
    m.functions[0].locals = 1;
    m
}

#[test]
fn tuple_new_builds_a_tuple_value() {
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)), // ConstId 1 = Int(7): element 0 (deepest)
        (Opcode::Const, u32b(2)), // ConstId 2 = Int(8): element 1 (top)
        (Opcode::TupleNew, u16b(2)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Tuple(Box::new([Value::Int(7), Value::Int(8)]))
    );
}

#[test]
fn tuple_get_reads_the_runtime_index() {
    // `t = (7, 8); t.1` shape: Const 7, Const 8, TupleNew 2, store,
    // reload, Const 1 (index), TupleGet.
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)), // element 0
        (Opcode::Const, u32b(2)), // element 1
        (Opcode::TupleNew, u16b(2)),
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(4)), // index 1 (a runtime stack value)
        (Opcode::TupleGet, vec![]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(8));
}

#[test]
fn tuple_get_out_of_range_is_tuple_index_out_of_range() {
    // Index 2 on an arity-2 tuple → the runtime range check (§5.22; the
    // index is a runtime stack value, so verify cannot catch this).
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)), // element 0
        (Opcode::Const, u32b(2)), // element 1
        (Opcode::TupleNew, u16b(2)),
        (Opcode::Const, u32b(5)), // index 2 (past the end)
        (Opcode::TupleGet, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let kind = Vm::new(m).run().unwrap_err().kind;
    assert!(matches!(
        kind,
        RuntimeErrorKind::TupleIndexOutOfRange { .. }
    ));
}

#[test]
fn tuple_get_negative_index_is_tuple_index_out_of_range() {
    // A negative index (forged bytecode — source indices are non-negative)
    // must also hit the range check, not panic or wrap.
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)), // element 0
        (Opcode::Const, u32b(2)), // element 1
        (Opcode::TupleNew, u16b(2)),
        (Opcode::Const, u32b(6)), // index -1 (forged: source never emits it)
        (Opcode::TupleGet, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let kind = Vm::new(m).run().unwrap_err().kind;
    assert!(matches!(
        kind,
        RuntimeErrorKind::TupleIndexOutOfRange { .. }
    ));
}

#[test]
fn tuple_is_is_an_identity_that_validates() {
    // The attempt slot: the tuple comes back unchanged (identity, §5.23).
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::TupleNew, u16b(2)),
        (Opcode::TupleIs, vec![]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Tuple(Box::new([Value::Int(7), Value::Int(8)]))
    );
}

#[test]
fn tuple_is_on_a_non_tuple_is_stack_shape() {
    // Forged bytecode: a non-tuple under `TupleIs` — the validator's
    // malformed-input arm (mirroring `EnumIs`'s payload-mismatch backstop).
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::TupleIs, vec![]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::StackShape
    );
}

#[test]
fn tuple_payload_reads_the_pattern_index() {
    // The pattern-attempt form: a compile-time u16 index (§5.23).
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::TupleNew, u16b(2)),
        (Opcode::TuplePayload, u16b(1)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(8));
}

#[test]
fn tuple_payload_out_of_range_is_stack_shape() {
    // Forged bytecode: the pattern index is typeck-derived, so an
    // out-of-range operand is malformed — `StackShape` (the EnumPayload
    // posture), not the runtime `TupleIndexOutOfRange`.
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::TupleNew, u16b(2)),
        (Opcode::TuplePayload, u16b(5)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::StackShape
    );
}

#[test]
fn tuple_get_deep_copies_owned_elements() {
    // D6: an owned element read is a copy-out — the tuple survives every
    // projection and the slot stays usable. Witnessed by reading element 0
    // twice through the same slot and then element 1: a move-out
    // implementation would have emptied the tuple after the first read.
    let m = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(1)), // element 0
        (Opcode::Const, u32b(2)), // element 1
        (Opcode::TupleNew, u16b(2)),
        (Opcode::StoreLocal, u16b(0)),
        // First projection of element 0.
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(3)), // index 0
        (Opcode::TupleGet, vec![]),
        (Opcode::Pop, vec![]),
        // Second projection of the same element: the tuple was not
        // consumed by the first read.
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(3)),
        (Opcode::TupleGet, vec![]),
        (Opcode::Pop, vec![]),
        // Element 1 once more — the tuple is still intact.
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(4)), // index 1
        (Opcode::TupleGet, vec![]),
        (Opcode::Return, vec![]),
    ]));
    // Result is element 1's copy — the load-bearing assertion is that the
    // run *succeeds* (a move-out would have failed on the second read).
    assert_eq!(Vm::new(m).run().unwrap(), Value::Int(8));
}

#[test]
fn vm_is_version_blind_below_the_v10_ceiling() {
    // The D15 flag-blind posture carried to versions: the VM gates only the
    // module *version range* (1..=10), never individual opcodes against the
    // header version — a v9 module carrying `TupleNew` executes (and the
    // per-opcode version gate lives in verify, which the one-stop driver
    // runs). Pinning this documents why the UnsupportedVersion probes moved
    // to v11 once A-T11 widened the ceiling.
    let code = enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(2)),
        (Opcode::TupleNew, u16b(2)),
        (Opcode::Return, vec![]),
    ]);
    let mut m = v10_module_with_entry(code);
    m.version = 9;
    assert_eq!(
        Vm::new(m).run().unwrap(),
        Value::Tuple(Box::new([Value::Int(7), Value::Int(8)]))
    );
}

// 0.1.0 B-T05/B-T06: the map write opcode (0xA6, bytecode v10; §5.20).
// `m k v → m`: upsert into the map (present → overwrite in place, absent
// → append at the tail, insertion order preserved — D8/D14), push the map
// back. Hand-written v10 modules with map constants; `std.map.get` is the
// read path used to project the result (the `std.map.get` builtin pops the
// map, key and pushes `Result[V, string]`).
// ---------------------------------------------------------------------------

/// A v10 module whose entry returns the upsert result. Constants:
/// 0 = "main"; 1 = key 1; 2 = key 2; 3 = "a"; 4 = "b"; 5 = "c";
/// 6 = "std.map.get" (with a matching builtin placeholder func).
fn mapset_module(entry_code: Box<[u8]>) -> Module {
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: fleen_compiler::codegen::MODULE_VERSION_V10,
        constants: vec![
            Const::Str("main".into()),
            Const::Int(1),
            Const::Int(2),
            Const::Str("a".into()),
            Const::Str("b".into()),
            Const::Str("c".into()),
            Const::Str("std.map.get".into()),
        ],
        functions: vec![
            func(entry_code, 0, 1),
            Func {
                name: ConstId(6),
                params: 2,
                locals: 0,
                code: Box::new([]),
                span_map: Box::new([]),
                is_builtin: true,
            },
        ],
        globals: vec![],
        entry: FuncId(0),
    }
}

#[test]
fn map_set_absent_key_appends_at_tail_preserving_order() {
    // m = {1 -> "a"}; m[2] = "b" → two entries, 1 before 2, the new key
    // appended at the tail (D8/D14, the D25 consistency rule).
    let m = mapset_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(3)),
        (Opcode::NewMap, u16b(1)), // m = {1 -> "a"}
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::LoadLocal, u16b(0)),  // m
        (Opcode::Const, u32b(2)),      // key 2
        (Opcode::Const, u32b(4)),      // "b"
        (Opcode::MapSet, vec![]),      // m' = m upserted
        (Opcode::StoreLocal, u16b(0)), // m'
        (Opcode::Return, vec![]),
    ]));
    let out = Vm::new(m).run().unwrap();
    let Value::Map(cell) = out else {
        panic!("expected a map, got {out:?}");
    };
    let borrowed = &*cell;
    assert_eq!(
        borrowed.order,
        vec![Value::Int(1), Value::Int(2)],
        "insertion order: the new key appends at the tail"
    );
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(1))),
        Some(&Value::Str("a".into()))
    );
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(2))),
        Some(&Value::Str("b".into()))
    );
}

#[test]
fn map_set_present_key_overwrites_in_place_preserving_order() {
    // m = {1 -> "a"}; m[1] = "c" → one entry, value "c", position kept
    // (the overwrite in place, D14).
    let m = mapset_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(3)),
        (Opcode::NewMap, u16b(1)), // m = {1 -> "a"}
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(1)), // key 1 (present)
        (Opcode::Const, u32b(5)), // "c"
        (Opcode::MapSet, vec![]),
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    let out = Vm::new(m).run().unwrap();
    let Value::Map(cell) = out else {
        panic!("expected a map, got {out:?}");
    };
    let borrowed = &*cell;
    assert_eq!(
        borrowed.order,
        vec![Value::Int(1)],
        "overwriting a present key keeps its position (append is absent-only)"
    );
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(1))),
        Some(&Value::Str("c".into()))
    );
}

#[test]
fn map_set_result_is_usable_via_std_map_get() {
    // m = {1 -> "a"}; m[2] = "b"; std.map.get(m, 2) → Ok("b") — the upsert
    // result is a normal map value (loadable, queryable). `std.map.get`
    // returns `Result[V, string]`; unwrap the Ok payload.
    let m = mapset_module(enc(&[
        (Opcode::Const, u32b(1)),
        (Opcode::Const, u32b(3)),
        (Opcode::NewMap, u16b(1)),
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(2)),
        (Opcode::Const, u32b(4)),
        (Opcode::MapSet, vec![]),
        (Opcode::StoreLocal, u16b(0)),
        (Opcode::LoadLocal, u16b(0)),
        (Opcode::Const, u32b(6)),     // "std.map.get"
        (Opcode::LoadLocal, u16b(0)), // arg0: the map
        (Opcode::Const, u32b(2)),     // arg1: key 2
        (Opcode::Call, u16b(1)),      // get(m, 2) → Ok("b")
        (Opcode::UnwrapOk, vec![]),
        (Opcode::Return, vec![]),
    ]));
    let out = Vm::new(m).run().unwrap();
    // `std.map.get` returns `Result[V, string]`; the `UnwrapOk` leaves the
    // Ok payload — the upserted value.
    assert_eq!(out, Value::Str("b".into()));
}

/// A v10 module whose `__init__` builds `{1 -> "a"}` into global 0 and then
/// calls `main`, which runs `main_code`. Global 0 is `mutable: false` — the
/// const-global shape PLAN D14 requires `g[k] = v` to accept. Constants:
/// 0 = "__init__"; 1 = "main"; 2 = key 1; 3 = key 2; 4 = "a"; 5 = "b";
/// 6 = "c".
fn mapset_global_module(main_code: Box<[u8]>) -> Module {
    let init = enc(&[
        (Opcode::Const, u32b(2)),
        (Opcode::Const, u32b(4)),
        (Opcode::NewMap, u16b(1)), // g = {1 -> "a"}
        (Opcode::StoreGlobal, u16b(0)),
        (Opcode::Call, u16b(1)),
        // `main`'s value is `__init__`'s return value, exactly as the
        // codegen glue emits it (no `Unit` in between).
        (Opcode::Return, vec![]),
    ]);
    Module {
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
        version: MODULE_VERSION_V10,
        constants: vec![
            Const::Str("__init__".into()),
            Const::Str("main".into()),
            Const::Int(1),
            Const::Int(2),
            Const::Str("a".into()),
            Const::Str("b".into()),
            Const::Str("c".into()),
        ],
        functions: vec![
            func(init, 0, 0),
            Func {
                name: ConstId(1),
                params: 0,
                locals: 0,
                code: main_code,
                span_map: Box::new([]),
                is_builtin: false,
            },
        ],
        globals: vec![fleen_compiler::codegen::Global {
            name: ConstId(1),
            mutable: false,
        }],
        entry: FuncId(0),
    }
}

#[test]
fn map_set_global_absent_key_appends_on_a_const_global() {
    // g = {1 -> "a"}; g[2] = "b" → two entries, 1 before 2, through a
    // `mutable: false` global (a write does not rebind, so no
    // `StoreToConstGlobal`; PLAN D14).
    let m = mapset_global_module(enc(&[
        (Opcode::Const, u32b(3)), // key 2
        (Opcode::Const, u32b(5)), // "b"
        (Opcode::MapSetGlobal, u16b(0)),
        (Opcode::LoadGlobal, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    let out = Vm::new(m).run().unwrap();
    let Value::Map(cell) = out else {
        panic!("expected a map, got {out:?}");
    };
    let borrowed = &*cell;
    assert_eq!(borrowed.order, vec![Value::Int(1), Value::Int(2)]);
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(2))),
        Some(&Value::Str("b".into()))
    );
}

#[test]
fn map_set_global_present_key_overwrites_in_place() {
    // g = {1 -> "a"}; g[1] = "c" → one entry, value "c", position kept.
    let m = mapset_global_module(enc(&[
        (Opcode::Const, u32b(2)), // key 1 (present)
        (Opcode::Const, u32b(6)), // "c"
        (Opcode::MapSetGlobal, u16b(0)),
        (Opcode::LoadGlobal, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    let out = Vm::new(m).run().unwrap();
    let Value::Map(cell) = out else {
        panic!("expected a map, got {out:?}");
    };
    let borrowed = &*cell;
    assert_eq!(borrowed.order, vec![Value::Int(1)]);
    assert_eq!(
        borrowed.data.get(&MapKey(Value::Int(1))),
        Some(&Value::Str("c".into()))
    );
}

#[test]
fn map_set_global_pushes_nothing() {
    // `k v →`: with nothing after it, `Return` has no value to pop.
    let m = mapset_global_module(enc(&[
        (Opcode::Const, u32b(3)),
        (Opcode::Const, u32b(5)),
        (Opcode::MapSetGlobal, u16b(0)),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(m).run().unwrap_err().kind,
        RuntimeErrorKind::StackUnderflow
    );
}

// ---------------------------------------------------------------------------
// 0.1.0 board D, D-T08: VM execution of `ChanClose` (0xCF) and `Select` (0xD0)
// (D26–D32, D36 §1–§4, BYTECODE §5.24–§5.25). Source tests run through
// compile → verify → execute (v10 content-driven module version).
// ---------------------------------------------------------------------------

/// Returns `((run result, captured stdout), parked select waiter count after
/// run, single-channel waiter root count after run)`.
fn run_v10_full(src: &str) -> ((Result<Value, RuntimeError>, String), usize, usize) {
    let module = fleen_compiler::compile(src).expect("compile board-D source");
    assert_eq!(module.version, MODULE_VERSION_V10);
    fleen_verify::verify(&module).expect("board-D bytecode verifies");
    let mut vm = Vm::new(module).with_capture_output();
    let result = vm.run();
    let out = vm.take_output();
    (
        (result, out),
        vm.select_waiter_count(),
        vm.channel_waiter_count(),
    )
}

#[test]
fn dt08_select_opcode_reads_trailing_has_otherwise_byte() {
    // Hand-built v10 bytecode: two empty channels + `Select 2` with
    // `has_otherwise = 1` returns `-1` without parking; with `0` a sync entry
    // hits the immediate `ChannelDeadlock` guard. Pins the operand offset
    // (`u16 n` then `u8 has_otherwise`) directly in the VM decoder.
    let select_with_otherwise = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(3)), // cap 0
        (Opcode::ChannelNew, vec![]),
        (Opcode::Const, u32b(3)),
        (Opcode::ChannelNew, vec![]),
        (Opcode::Select, vec![2, 0, 1]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(select_with_otherwise).run().unwrap(),
        Value::Int(-1)
    );

    let select_without_otherwise = v10_module_with_entry(enc(&[
        (Opcode::Const, u32b(3)),
        (Opcode::ChannelNew, vec![]),
        (Opcode::Const, u32b(3)),
        (Opcode::ChannelNew, vec![]),
        (Opcode::Select, vec![2, 0, 0]),
        (Opcode::Return, vec![]),
    ]));
    assert_eq!(
        Vm::new(select_without_otherwise).run().unwrap_err().kind,
        RuntimeErrorKind::ChannelDeadlock
    );
}

#[test]
fn dt08_close_is_idempotent_shared_across_split_and_const_handle() {
    // `const` handle close works (read-only channel op), second close is a
    // no-op, and close through one `split` handle marks every handle closed.
    let src = r#"
import std.concurrent;
func main() {
    const ch = channel<int>(2);
    peer = std.concurrent.split(ch);
    u: unit = std.concurrent.close(ch);
    std.concurrent.close(ch);
    std.concurrent.close(peer);
}
"#;
    assert_eq!(run_v10_full(src).0.0.unwrap(), Value::Unit);

    let send_after_peer_close = r#"
import std.concurrent;
func main() {
    ch = channel<int>(2);
    peer = std.concurrent.split(ch);
    std.concurrent.close(peer);
    ch.send(1);
}
"#;
    let err = run_v10_full(send_after_peer_close)
        .0
        .0
        .expect_err("send after close fails");
    assert_eq!(err.kind, RuntimeErrorKind::SendOnClosedChannel);

    let send_after_second_close = r#"
import std.concurrent;
func main() {
    ch = channel<int>(2);
    std.concurrent.close(ch);
    std.concurrent.close(ch);
    ch.send(1);
}
"#;
    let err = run_v10_full(send_after_second_close)
        .0
        .0
        .expect_err("send after second close fails");
    assert_eq!(err.kind, RuntimeErrorKind::SendOnClosedChannel);
}

#[test]
fn dt08_non_unit_close_drains_buffer_then_raises_mismatch_at_recv() {
    // Residuals come out first (values pinned: a close that dropped the
    // buffer would fail on the first recv or return different numbers).
    let drain_only = r#"
import std.concurrent;
func main(): int {
    ch = channel<int>(3);
    ch.send(10);
    ch.send(20);
    std.concurrent.close(ch);
    x = ch.recv();
    y = ch.recv();
    x + y
}
"#;
    assert_eq!(run_v10_full(drain_only).0.0.unwrap(), Value::Int(30));

    let third_recv = r#"
import std.concurrent;
func main() {
    ch = channel<int>(3);
    ch.send(10);
    ch.send(20);
    std.concurrent.close(ch);
    ch.recv();
    ch.recv();
    ch.recv();
}
"#;
    let err = run_v10_full(third_recv)
        .0
        .0
        .expect_err("non-unit EOF raises mismatch");
    assert_eq!(err.kind, RuntimeErrorKind::RecvOnClosedChannelTypeMismatch);
}

#[test]
fn dt08_unit_channel_closed_eof_returns_unit_without_parking_in_sync_main() {
    // A synchronous `main` receiving EOF from an empty closed `channel<unit>`
    // must complete in place (never hit `park_on_channel`'s deadlock guard),
    // repeatedly. Receiving into a `unit`-typed slot proves `Value::Unit` was
    // pushed (a missing push or wrong type breaks the slot/stack).
    let src = r#"
import std.concurrent;
func main(): int {
    ch = channel<unit>(1);
    std.concurrent.close(ch);
    x: unit = ch.recv();
    y: unit = ch.recv();
    z: unit = ch.recv();
    7
}
"#;
    assert_eq!(run_v10_full(src).0.0.unwrap(), Value::Int(7));
}

#[test]
fn dt08_preclose_parked_sender_remains_deliverable_after_close() {
    // Sender parks on a rendezvous channel before close; close leaves that
    // in-flight handoff queued, and a later `recv` takes the 42 payload (not
    // EOF) and unblocks the sender — the program then finishes normally.
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func sender(c: channel<int>) {
    c.send(42);
    std.io.println("send-done");
}
async func closer_and_consumer(c: channel<int>) {
    std.io.sleep(10);
    std.concurrent.close(c);
    x = c.recv();
    std.io.println("got");
    std.io.println(x as string);
}
func main() {
    c = channel<int>(0);
    p = std.concurrent.split(c);
    std.async.run([sender(move c), closer_and_consumer(move p)]);
}
"#;
    let (res, out) = run_v10_full(src).0;
    res.expect("pre-close parked sender is delivered without deadlock");
    assert_eq!(
        out, "got\n42\nsend-done\n",
        "close drains pre-close parked sender"
    );
}

#[test]
fn dt08_close_wakes_all_parked_unit_receivers_and_prunes_roots() {
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func recv_unit(c: channel<unit>) {
    x: unit = c.recv();
    std.io.println("recv-ok");
}
async func closer(c: channel<unit>) {
    std.io.sleep(10);
    std.concurrent.close(c);
}
func main() {
    c = channel<unit>(0);
    p = std.concurrent.split(c);
    q = std.concurrent.split(c);
    std.async.run([recv_unit(move c), recv_unit(move p), closer(move q)]);
}
"#;
    let ((res, out), select_waiters, channel_waiters) = run_v10_full(src);
    res.expect("close wakes every parked receiver (no stranded deadlock)");
    assert_eq!(out, "recv-ok\nrecv-ok\n");
    assert_eq!(select_waiters, 0);
    assert_eq!(channel_waiters, 0, "woken receiver roots pruned");
}

#[test]
fn dt08_close_with_parked_non_unit_receiver_raises_mismatch_at_close() {
    // D36 §1: a receiver *already parked* on a non-unit channel at close time
    // raises `RecvOnClosedChannelTypeMismatch` AT the close instruction (the
    // closer's `close` line), not at the receiver's `recv` line.
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func r(c: channel<int>) {
    x = c.recv();
    std.io.println("recv-resumed");
}
async func closer(c: channel<int>) {
    std.io.sleep(10);
    std.concurrent.close(c);
    std.io.println("close-returned");
}
func main() {
    c = channel<int>(0);
    p = std.concurrent.split(c);
    std.async.run([r(move c), closer(move p)]);
}
"#;
    let (res, out) = run_v10_full(src).0;
    let err = res.expect_err("parked non-unit receiver at close fails at close");
    assert_eq!(err.kind, RuntimeErrorKind::RecvOnClosedChannelTypeMismatch);
    assert_eq!(out, "", "neither close nor recv ran to its following line");
    let expected_line = src
        .lines()
        .position(|l| l.contains("std.concurrent.close(c);"))
        .expect("close line exists")
        + 1;
    let line = err
        .span
        .map(|(s, _)| src[..s as usize].matches('\n').count() + 1)
        .expect("located error span");
    assert_eq!(
        line, expected_line,
        "error span is the close(c) call line, got {line}"
    );
}

#[test]
fn dt08_select_ready_order_otherwise_and_tag_dispatch() {
    // t1: only b ready -> 1 (arm b body drains b's value); t2: both a and b
    // freshly ready -> declaration-order tiebreak picks arm 0 (a); t3: fresh
    // empty channels c1/c2 + `otherwise` in a SYNC main -> -1 immediately.
    let src = r#"
import std.concurrent;
func main(): int {
    a = channel<int>(1);
    b = channel<int>(1);
    b.send(9);
    t1 = select { when a { } when b { x = b.recv(); } otherwise { } };
    a.send(8);
    b.send(7);
    t2 = select { when a { x = a.recv(); } when b { y = b.recv(); } };
    c1 = channel<int>(1);
    c2 = channel<int>(1);
    t3 = select { when c1 { } when c2 { } otherwise { } };
    t1 * 100 + t2 * 10 + (t3 + 1)
}
"#;
    assert_eq!(run_v10_full(src).0.0.unwrap(), Value::Int(100));
}

#[test]
fn dt08_select_closed_channel_is_ready_and_unit_arm_can_recv_eof() {
    // Closed channel is always recv-ready even with an empty buffer: arm 1
    // (closed) wins over arm 0 (open but empty). Its arm body recvs the unit
    // EOF and the select still yields the arm's tag 1.
    let src = r#"
import std.concurrent;
func main(): int {
    open_c = channel<unit>(1);
    closed_c = channel<unit>(1);
    std.concurrent.close(closed_c);
    tag = select {
        when open_c { }
        when closed_c { x: unit = closed_c.recv(); }
    };
    tag
}
"#;
    assert_eq!(run_v10_full(src).0.0.unwrap(), Value::Int(1));
}

#[test]
fn dt08_select_without_otherwise_parks_and_wakes_on_later_send() {
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func consumer(a: channel<int>, b: channel<int>) {
    tag = select {
        when a { x = a.recv(); std.io.println("arm-a"); }
        when b { y = b.recv(); std.io.println("arm-b"); std.io.println(y as string); }
    };
    std.io.println("tag");
    std.io.println(tag as string);
}
async func producer(b: channel<int>) {
    std.io.sleep(10);
    b.send(77);
}
func main() {
    a = channel<int>(1);
    b = channel<int>(1);
    pb = std.concurrent.split(b);
    std.async.run([consumer(move a, move b), producer(move pb)]);
}
"#;
    let ((res, out), select_waiters, _) = run_v10_full(src);
    res.expect("parked select wakes on send and completes");
    assert_eq!(out, "arm-b\n77\ntag\n1\n");
    assert_eq!(
        select_waiters, 0,
        "woken select waiter removed from registry"
    );
}

#[test]
fn dt08_select_wakes_on_parked_rendezvous_sender() {
    // A parked sender on a rendezvous channel is recv-ready (D36 §4) even
    // though the buffer is empty: the select must wake and its arm recv it.
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func consumer(a: channel<int>, b: channel<int>) {
    tag = select {
        when a { x = a.recv(); std.io.println("wrong-a"); }
        when b { y = b.recv(); std.io.println(y as string); }
    };
    std.io.println(tag as string);
}
async func sender(b: channel<int>) {
    b.send(55);
    std.io.println("send-done");
}
func main() {
    a = channel<int>(0);
    b = channel<int>(0);
    pb = std.concurrent.split(b);
    std.async.run([consumer(move a, move b), sender(move pb)]);
}
"#;
    let (res, out) = run_v10_full(src).0;
    res.expect("parked rendezvous sender readies select");
    assert_eq!(out, "55\n1\nsend-done\n");
}

#[test]
fn dt08_select_wakes_on_close_without_deadlock() {
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func consumer(a: channel<unit>, b: channel<unit>) {
    tag = select {
        when a { }
        when b { x: unit = b.recv(); }
    };
    std.io.println("tag");
    std.io.println(tag as string);
}
async func closer(b: channel<unit>) {
    std.io.sleep(10);
    std.concurrent.close(b);
}
func main() {
    a = channel<unit>(1);
    b = channel<unit>(1);
    pb = std.concurrent.split(b);
    std.async.run([consumer(move a, move b), closer(move pb)]);
}
"#;
    let ((res, out), select_waiters, _) = run_v10_full(src);
    res.expect("closed arm readies parked select");
    assert_eq!(out, "tag\n1\n");
    assert_eq!(select_waiters, 0);
}

#[test]
fn dt08_select_deadlock_sync_guard_and_all_tasks_parked() {
    // Sync frame without `otherwise`: immediate ChannelDeadlock at Select.
    let sync_src = r#"
import std.concurrent;
func main() {
    a = channel<int>(1);
    b = channel<int>(1);
    select { when a { } when b { } };
}
"#;
    let err = run_v10_full(sync_src)
        .0
        .0
        .expect_err("sync select cannot block");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);

    // One parked select task, no timer and no runnable task:
    // `has_blocked_channel_tasks` must see the multi-channel registry.
    let one_parked = r#"
import std.async;
import std.concurrent;
async func waiter(a: channel<int>, b: channel<int>) {
    select { when a { } when b { } };
}
func main() {
    a = channel<int>(1);
    b = channel<int>(1);
    std.async.run([waiter(move a, move b)]);
}
"#;
    let err = run_v10_full(one_parked)
        .0
        .0
        .expect_err("lone select waiter deadlocks");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);

    // Two select waiters on disjoint channel pairs — nobody can ever send.
    let two_parked = r#"
import std.async;
import std.concurrent;
async func w(c1: channel<int>, c2: channel<int>) {
    select { when c1 { } when c2 { } };
}
func main() {
    a = channel<int>(1);
    b = channel<int>(1);
    c = channel<int>(1);
    d = channel<int>(1);
    std.async.run([w(move a, move b), w(move c, move d)]);
}
"#;
    let err = run_v10_full(two_parked)
        .0
        .0
        .expect_err("all select waiters blocked deadlock");
    assert_eq!(err.kind, RuntimeErrorKind::ChannelDeadlock);
}

#[test]
fn dt08_select_contending_waiters_repoll_and_registry_prunes() {
    // Two select waiters park on the same channel; the first wake consumes
    // readiness for one value, the other re-polls, finds no-ready and parks
    // again cleanly until the second send arrives — no lost value, no stale
    // `select_waiters` entries at join completion.
    let src = r#"
import std.async;
import std.concurrent;
import std.io;
async func consumer(ch: channel<int>, name: string) {
    tag = select {
        when ch { v = ch.recv(); std.io.println(name); std.io.println(v as string); }
    };
}
async func producer(ch: channel<int>) {
    ch.send(10);
    std.io.sleep(10);
    ch.send(20);
}
func main() {
    ch = channel<int>(1);
    p1 = std.concurrent.split(ch);
    p2 = std.concurrent.split(ch);
    std.async.run([
        consumer(move ch, "c1"),
        consumer(move p1, "c2"),
        producer(move p2)
    ]);
}
"#;
    let ((res, out), select_waiters, channel_waiters) = run_v10_full(src);
    res.expect("contending select consumers both receive and complete");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.len(),
        4,
        "two consumer blocks of name/value, got {out:?}"
    );
    let mut received: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| if i % 2 == 1 { Some(*l) } else { None })
        .collect();
    received.sort_unstable();
    assert_eq!(received, vec!["10", "20"]);
    assert_eq!(select_waiters, 0);
    assert_eq!(channel_waiters, 0);
}

#[test]
fn dt08_select_as_statement_discards_tag_and_keeps_stack_balanced() {
    let src = r#"
import std.concurrent;
func main(): int {
    ch = channel<int>(2);
    ch.send(3);
    select { when ch { } };
    select { when ch { } otherwise { } };
    42
}
"#;
    assert_eq!(run_v10_full(src).0.0.unwrap(), Value::Int(42));
}
