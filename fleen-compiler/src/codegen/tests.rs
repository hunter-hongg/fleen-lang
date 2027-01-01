use super::*;
use crate::lexer::Span;
use crate::lower::mir::*;
use crate::source_map::FileId;
use crate::typeck::typed_hir::Type;

fn instr(kind: MirInstrKind) -> MirInstr {
    MirInstr::new(kind, Span::new(FileId(0), 0, 0))
}

fn main_func(blocks: Vec<MirBlock>) -> MirFunc {
    MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 0,
        locals: 1,
        entry: BlockId(0),
        blocks,
        is_builtin: false,
        ret_type: Type::Int,
    }
}

#[test]
fn consts_interned_and_deduplicated() {
    let mut pool = ConstPool::new();
    let a = pool.intern(Const::Int(42));
    let b = pool.intern(Const::Int(42));
    let c = pool.intern(Const::Float(1.5));
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(pool.items.len(), 2);
}

#[test]
fn encode_single_block_function() {
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::ConstInt(42))],
        terminator: Terminator::Return,
    }]);
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    };
    let module = codegen(mir).expect("codegen");
    assert_eq!(module.version, MODULE_VERSION);
    assert_eq!(module.entry, FuncId(0));
    let code = &module.functions[0].code;
    // Const <id0> ; Return
    assert_eq!(code[0], Opcode::Const as u8);
    // ConstId 0 is the function name "main"; 42 is ConstId 1.
    assert_eq!(&code[1..5], &1u32.to_le_bytes());
    assert_eq!(code[5], Opcode::Return as u8);
    assert!(matches!(module.constants[1], Const::Int(42)));
}

#[test]
fn jump_targets_are_absolute_offsets() {
    // Block0: ConstInt; JumpIfFalse -> block2; block1: Unit; Return; block2: ConstInt; Return
    let f = MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 0,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![
            MirBlock {
                id: BlockId(0),
                instrs: vec![instr(MirInstrKind::True)],
                terminator: Terminator::JumpIfFalse(BlockId(2)),
            },
            MirBlock {
                id: BlockId(1),
                instrs: vec![instr(MirInstrKind::ConstInt(1))],
                terminator: Terminator::Return,
            },
            MirBlock {
                id: BlockId(2),
                instrs: vec![instr(MirInstrKind::ConstInt(2))],
                terminator: Terminator::Return,
            },
        ],
        is_builtin: false,
        ret_type: Type::Int,
    };
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    };
    let module = codegen(mir).expect("codegen");
    let code = &module.functions[0].code;
    // Block0: True(1) + JumpIfFalse(3) at offset 0..4
    assert_eq!(code[0], Opcode::True as u8);
    assert_eq!(code[1], Opcode::JumpIfFalse as u8);
    let target = u16::from_le_bytes([code[2], code[3]]);
    // Block1 starts at offset 4: Const(5) + Return(1) = 6 bytes; block2 at 10.
    assert_eq!(target, 10);
    assert_eq!(code[4], Opcode::Const as u8);
    assert_eq!(code[9], Opcode::Return as u8);
    assert_eq!(code[10], Opcode::Const as u8);
}

#[test]
fn entry_is_init_when_globals_present() {
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::ConstInt(7))],
        terminator: Terminator::Return,
    }]);
    let g = MirGlobal {
        global_id: GlobalId(0),
        name: "g".to_string(),
        mutable: false,
        ty: Type::Int,
        init: vec![instr(MirInstrKind::ConstInt(7))],
    };
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main],
        globals: vec![g],
    };
    let module = codegen(mir).expect("codegen");
    assert_eq!(module.entry, FuncId(1));
    assert_eq!(module.functions.len(), 2);
    assert!(matches!(
        module.constants[module.functions[1].name.0 as usize],
        Const::Str(ref s) if &**s == "__init__"
    ));
    let init_code = &module.functions[1].code;
    // Const <7> ; StoreGlobal 0 ; Call main ; Return
    assert_eq!(init_code[0], Opcode::Const as u8);
    assert_eq!(init_code[5], Opcode::StoreGlobal as u8);
    // sanity: constant pool contains the global init value 7.
    assert!(module.constants.iter().any(|c| matches!(c, Const::Int(7))));
    assert_eq!(init_code[8], Opcode::Call as u8);
    assert_eq!(init_code[11], Opcode::Return as u8);
}

#[test]
fn missing_main_is_error() {
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![],
        globals: vec![],
    };
    assert!(codegen(mir).is_err());
}

#[test]
fn builtin_keeps_placeholder_body() {
    let print = MirFunc {
        func_id: FuncId(0),
        name: "print".to_string(),
        params: 1,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }],
        is_builtin: true,
        ret_type: Type::Unit,
    };
    let main = MirFunc {
        func_id: FuncId(1),
        name: "main".to_string(),
        params: 0,
        locals: 0,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }],
        is_builtin: false,
        ret_type: Type::Unit,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![print, main],
        globals: vec![],
    })
    .expect("codegen");
    assert!(module.functions[0].is_builtin);
    assert_eq!(
        &*module.functions[0].code,
        &[Opcode::Unit as u8, Opcode::Return as u8]
    );
}

/// Every stack-effect-free instruction maps to the expected opcode byte and
/// fixed operand width. Guards the `mir_opcode` table and `operand_len`.
#[test]
fn all_instructions_encode_with_expected_opcode_and_width() {
    let cases: Vec<(MirInstr, Opcode, usize)> = vec![
        (instr(MirInstrKind::ConstInt(1)), Opcode::Const, 4),
        (instr(MirInstrKind::ConstFloat(1.5)), Opcode::Const, 4),
        (instr(MirInstrKind::ConstStr("s".into())), Opcode::Const, 4),
        (instr(MirInstrKind::True), Opcode::True, 0),
        (instr(MirInstrKind::False), Opcode::False, 0),
        (instr(MirInstrKind::Unit), Opcode::Unit, 0),
        (instr(MirInstrKind::Pop), Opcode::Pop, 0),
        (instr(MirInstrKind::Dup), Opcode::Dup, 0),
        (instr(MirInstrKind::LoadLocal(3)), Opcode::LoadLocal, 2),
        (instr(MirInstrKind::StoreLocal(3)), Opcode::StoreLocal, 2),
        (instr(MirInstrKind::LoadGlobal(2)), Opcode::LoadGlobal, 2),
        (instr(MirInstrKind::StoreGlobal(2)), Opcode::StoreGlobal, 2),
        (instr(MirInstrKind::IAdd), Opcode::IAdd, 0),
        (instr(MirInstrKind::ISub), Opcode::ISub, 0),
        (instr(MirInstrKind::IMul), Opcode::IMul, 0),
        (instr(MirInstrKind::IDiv), Opcode::IDiv, 0),
        (instr(MirInstrKind::IMod), Opcode::IMod, 0),
        (instr(MirInstrKind::FAdd), Opcode::FAdd, 0),
        (instr(MirInstrKind::FSub), Opcode::FSub, 0),
        (instr(MirInstrKind::FMul), Opcode::FMul, 0),
        (instr(MirInstrKind::FDiv), Opcode::FDiv, 0),
        (instr(MirInstrKind::Eq), Opcode::Eq, 0),
        (instr(MirInstrKind::Ne), Opcode::Ne, 0),
        (instr(MirInstrKind::Lt), Opcode::Lt, 0),
        (instr(MirInstrKind::Gt), Opcode::Gt, 0),
        (instr(MirInstrKind::Le), Opcode::Le, 0),
        (instr(MirInstrKind::Ge), Opcode::Ge, 0),
        (instr(MirInstrKind::Not), Opcode::Not, 0),
        (instr(MirInstrKind::NegI), Opcode::NegI, 0),
        (instr(MirInstrKind::NegF), Opcode::NegF, 0),
        (instr(MirInstrKind::Call(FuncId(1))), Opcode::Call, 2),
        (
            instr(MirInstrKind::LoadFunc(FuncId(1))),
            Opcode::LoadFunc,
            2,
        ),
        (instr(MirInstrKind::CallValue(2)), Opcode::CallValue, 1),
        (instr(MirInstrKind::BindMatch(1)), Opcode::BindMatch, 2),
        (instr(MirInstrKind::ToStr), Opcode::ToStr, 0),
        // 0.0.2 U07: v2 instructions.
        (instr(MirInstrKind::AllocBox), Opcode::AllocBox, 0),
        (instr(MirInstrKind::DerefBox), Opcode::DerefBox, 0),
        (instr(MirInstrKind::StoreDerefBox), Opcode::StoreDerefBox, 0),
        (
            instr(MirInstrKind::MakeRefLocal(1)),
            Opcode::MakeRefLocal,
            2,
        ),
        (instr(MirInstrKind::DupDeep), Opcode::DupDeep, 0),
        (instr(MirInstrKind::MoveLocal(1)), Opcode::MoveLocal, 2),
        (instr(MirInstrKind::CloneLocal(1)), Opcode::CloneLocal, 2),
        (instr(MirInstrKind::CloneGlobal(1)), Opcode::CloneGlobal, 2),
        (instr(MirInstrKind::PackOk), Opcode::PackOk, 0),
        (instr(MirInstrKind::PackErr), Opcode::PackErr, 0),
        (instr(MirInstrKind::IsErr), Opcode::IsErr, 0),
        (instr(MirInstrKind::UnwrapOk), Opcode::UnwrapOk, 0),
        (instr(MirInstrKind::UnwrapErr), Opcode::UnwrapErr, 0),
        // 0.0.3 V03: arrays (bytecode v3, 0xB4–0xB8).
        (instr(MirInstrKind::ArrNew(2)), Opcode::ArrNew, 2),
        (instr(MirInstrKind::ArrLen), Opcode::ArrLen, 0),
        (instr(MirInstrKind::ArrGet), Opcode::ArrGet, 0),
        (instr(MirInstrKind::ArrSetLocal(2)), Opcode::ArrSetLocal, 2),
        (
            instr(MirInstrKind::ArrSetGlobal(2)),
            Opcode::ArrSetGlobal,
            2,
        ),
        // 0.0.6 T06: enum instructions (bytecode v6, 0xCB–0xCD).
        (instr(MirInstrKind::EnumNew(0, 1)), Opcode::EnumNew, 4),
        (instr(MirInstrKind::EnumIs(0)), Opcode::EnumIs, 2),
        (
            instr(MirInstrKind::EnumPayload(0, 1)),
            Opcode::EnumPayload,
            4,
        ),
        // 0.1.0 D-T07: channel close / select (v10, 0xCF–0xD0).
        (instr(MirInstrKind::ChanClose(false)), Opcode::ChanClose, 1),
        (instr(MirInstrKind::Select(2, true)), Opcode::Select, 3),
    ];
    for (instr, expected_op, operand_len) in cases {
        let f = main_func(vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr],
            terminator: Terminator::Return,
        }]);
        let module = codegen(Mir {
            structs: Vec::new(),
            enums: Vec::new(),
            funcs: vec![f],
            globals: vec![],
        })
        .expect("codegen");
        let code = &module.functions[0].code;
        assert_eq!(
            code[0], expected_op as u8,
            "wrong opcode for {expected_op:?}"
        );
        assert_eq!(
            code.len(),
            1 + operand_len + 1, // instr + Return
            "wrong operand width for {expected_op:?}"
        );
    }
}

#[test]
fn float_and_str_constants_load() {
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![
            instr(MirInstrKind::ConstFloat(2.5)),
            instr(MirInstrKind::ConstStr("hello".into())),
            instr(MirInstrKind::Pop),
            instr(MirInstrKind::Pop),
        ],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    assert_eq!(module.constants[0], Const::Str("main".into()));
    assert!(
        module
            .constants
            .iter()
            .any(|c| matches!(c, Const::Float(f) if *f == 2.5))
    );
    assert!(
        module
            .constants
            .iter()
            .any(|c| matches!(c, Const::Str(s) if &**s == "hello"))
    );
}

#[test]
fn float_neg_zero_and_zero_are_distinct_constants() {
    let mut pool = ConstPool::new();
    let a = pool.intern(Const::Float(0.0));
    let b = pool.intern(Const::Float(-0.0));
    assert_ne!(a, b);
    // Same bits intern to the same id.
    let c = pool.intern(Const::Float(0.0f64.to_bits() as f64));
    assert_eq!(a, c);
}

/// Regression for a nondeterministic `ConstPool::intern` dedup: the pool's
/// `Eq` used `f64::eq` (`0.0 == -0.0`) while `Hash` used `to_bits()`, so
/// `HashMap::get` returned the wrong entry whenever the two keys landed in
/// the same bucket — and bucket placement depends on the map's per-process
/// random seed, so a single `intern` pair only failed occasionally. Many
/// pools in one run sample many seeds, turning the flake into a deterministic
/// failure on the unfixed impl.
#[test]
fn intern_distinguishes_neg_zero_across_pool_seeds() {
    for _ in 0..512 {
        let mut pool = ConstPool::new();
        let zero = pool.intern(Const::Float(0.0));
        let neg_zero = pool.intern(Const::Float(-0.0));
        assert_ne!(zero, neg_zero, "-0.0 must not dedup onto 0.0");
        // …and the second interning must be idempotent for both signs.
        assert_eq!(pool.intern(Const::Float(-0.0)), neg_zero);
        assert_eq!(pool.intern(Const::Float(0.0)), zero);
    }
}

#[test]
fn jump_and_jump_if_true_targets_resolve() {
    // block0: Jump -> block2 (skips block1); block1: ConstInt; Return;
    // block2: True; JumpIfTrue -> block0-target… use separate func instead:
    // simpler: block0: True; JumpIfTrue -> block2; block1: Const; Return; block2: Const; Jump -> block1? cycles fine.
    let f = MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 0,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![
            MirBlock {
                id: BlockId(0),
                instrs: vec![instr(MirInstrKind::True)],
                terminator: Terminator::JumpIfTrue(BlockId(2)),
            },
            MirBlock {
                id: BlockId(1),
                instrs: vec![instr(MirInstrKind::ConstInt(1))],
                terminator: Terminator::Return,
            },
            MirBlock {
                id: BlockId(2),
                instrs: vec![instr(MirInstrKind::ConstInt(2))],
                terminator: Terminator::Jump(BlockId(1)),
            },
        ],
        is_builtin: false,
        ret_type: Type::Int,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    // block0: True(1) JumpIfTrue(3) = 4 bytes at [0..4); block1: Const(5)+Return(1)=6 at [4..10);
    // block2 at [10..): Const(5) at [10..15), Jump(3) at [15..18).
    let jt = u16::from_le_bytes([code[2], code[3]]);
    assert_eq!(jt, 10, "JumpIfTrue target should be block2 start");
    let j = u16::from_le_bytes([code[16], code[17]]);
    assert_eq!(j, 4, "Jump target should be block1 start");
}

#[test]
fn backward_jump_offsets_resolve() {
    // Loop shape: block0: condition; JumpIfFalse -> exit; body; block2: Jump -> block0 (back edge).
    let f = MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 0,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![
            MirBlock {
                id: BlockId(0),
                instrs: vec![instr(MirInstrKind::False)],
                terminator: Terminator::JumpIfFalse(BlockId(2)),
            },
            MirBlock {
                id: BlockId(1),
                instrs: vec![instr(MirInstrKind::ConstInt(9))],
                terminator: Terminator::Jump(BlockId(0)), // back edge
            },
            MirBlock {
                id: BlockId(2),
                instrs: vec![instr(MirInstrKind::ConstInt(0))],
                terminator: Terminator::Return,
            },
        ],
        is_builtin: false,
        ret_type: Type::Int,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    // block0: False(1)+JumpIfFalse(3)=4 @[0..4); block1: Const(5)+Jump(3)=8 @[4..12);
    // block2: Const(5)+Return(1) @[12..18).
    let jf = u16::from_le_bytes([code[2], code[3]]);
    assert_eq!(jf, 12);
    let back = u16::from_le_bytes([code[4 + 5 + 1], code[4 + 5 + 2]]);
    assert_eq!(back, 0, "back edge must target block0 offset 0");
}

#[test]
fn bad_jump_target_is_error() {
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![],
        terminator: Terminator::Jump(BlockId(7)),
    }]);
    assert!(
        codegen(Mir {
            structs: Vec::new(),
            enums: Vec::new(),
            funcs: vec![f],
            globals: vec![],
        })
        .is_err()
    );
}

#[test]
fn call_with_overflowing_func_id_is_error() {
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::Call(FuncId(u32::from(u16::MAX) + 1)))],
        terminator: Terminator::Return,
    }]);
    let r = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main],
        globals: vec![],
    });
    assert!(
        r.is_err(),
        "oversized FuncId must not be silently truncated"
    );
}

#[test]
fn constants_deduped_across_functions() {
    let a = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::ConstInt(7))],
        terminator: Terminator::Return,
    }]);
    let b = MirFunc {
        func_id: FuncId(1),
        name: "helper".to_string(),
        params: 0,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::ConstInt(7))],
            terminator: Terminator::Return,
        }],
        is_builtin: false,
        ret_type: Type::Int,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![a, b],
        globals: vec![],
    })
    .expect("codegen");
    let sevens: Vec<_> = module
        .constants
        .iter()
        .filter(|c| matches!(c, Const::Int(7)))
        .collect();
    assert_eq!(sevens.len(), 1, "Const::Int(7) should intern once");
}

#[test]
fn init_func_emits_globals_in_order_and_calls_main() {
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::ConstInt(0))],
        terminator: Terminator::Return,
    }]);
    let g1 = MirGlobal {
        global_id: GlobalId(0),
        name: "a".into(),
        mutable: true,
        ty: Type::Int,
        init: vec![instr(MirInstrKind::ConstInt(1))],
    };
    let g2 = MirGlobal {
        global_id: GlobalId(1),
        name: "b".into(),
        mutable: false,
        ty: Type::Int,
        init: vec![instr(MirInstrKind::ConstInt(2))],
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main],
        globals: vec![g1, g2],
    })
    .expect("codegen");
    assert_eq!(module.globals.len(), 2);
    assert!(module.globals[0].mutable);
    assert!(!module.globals[1].mutable);
    let init = &module.functions[1];
    assert_eq!(init.params, 0);
    assert_eq!(init.locals, 0);
    assert!(!init.is_builtin);
    let code = &init.code;
    // Const 1 ; StoreGlobal 0 ; Const 2 ; StoreGlobal 1 ; Call main ; Return
    assert_eq!(code[0], Opcode::Const as u8);
    assert_eq!(code[5], Opcode::StoreGlobal as u8);
    let sg0 = u16::from_le_bytes([code[6], code[7]]);
    assert_eq!(sg0, 0);
    assert_eq!(code[8], Opcode::Const as u8);
    assert_eq!(code[13], Opcode::StoreGlobal as u8);
    let sg1 = u16::from_le_bytes([code[14], code[15]]);
    assert_eq!(sg1, 1);
    assert_eq!(code[16], Opcode::Call as u8);
    let call_target = u16::from_le_bytes([code[17], code[18]]);
    assert_eq!(call_target, 0, "__init__ must call main");
    assert_eq!(code[19], Opcode::Return as u8);
}

#[test]
fn empty_globals_gives_empty_global_table_and_main_entry() {
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![instr(MirInstrKind::Unit)],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main],
        globals: vec![],
    })
    .expect("codegen");
    assert!(module.globals.is_empty());
    assert_eq!(module.entry, FuncId(0));
    assert_eq!(module.functions.len(), 1);
}

#[test]
fn flnc_round_trip() {
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: {
            let mut f = main_func(vec![MirBlock {
                id: BlockId(0),
                instrs: vec![
                    instr(MirInstrKind::ConstStr("hi".into())),
                    instr(MirInstrKind::ConstFloat(1.25)),
                    instr(MirInstrKind::Pop),
                    instr(MirInstrKind::Pop),
                ],
                terminator: Terminator::Return,
            }]);
            f.params = 1;
            f.locals = 3;
            vec![f]
        },
        globals: vec![MirGlobal {
            global_id: GlobalId(0),
            name: "g".into(),
            mutable: true,
            ty: Type::Int,
            init: vec![instr(MirInstrKind::ConstInt(7))],
        }],
    })
    .expect("codegen");
    let bytes = crate::codegen::to_bytes(&module);
    let back = crate::codegen::from_bytes(&bytes).expect("round trip");
    assert_eq!(module, back);
}

#[test]
fn flnc_rejects_bad_magic_and_trailing_bytes() {
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main_func(vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }])],
        globals: vec![],
    })
    .expect("codegen");
    let bytes = crate::codegen::to_bytes(&module);

    let mut bad = bytes.clone();
    bad[0] = b'X';
    assert!(crate::codegen::from_bytes(&bad).is_err());

    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(crate::codegen::from_bytes(&trailing).is_err());
}

fn sample_module() -> Bytecode {
    codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main_func(vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }])],
        globals: vec![],
    })
    .expect("codegen")
}

#[test]
fn flnc_rejects_bad_version() {
    let mut b = crate::codegen::to_bytes(&sample_module());
    b[4] = 99; // version lo byte
    assert!(crate::codegen::from_bytes(&b).is_err());
}

#[test]
fn flnc_accepts_v1_modules() {
    // A 0.0.1-shaped module (version word 1, empty span_map — the layout is
    // identical apart from the version) must still load (BYTECODE.md §9/§10).
    // U11 additionally keeps a real 0.0.1-built `.flnc` fixture.
    let mut v1 = sample_module();
    v1.version = 1;
    for f in &mut v1.functions {
        f.span_map = Box::new([]);
    }
    let back =
        crate::codegen::from_bytes(&crate::codegen::to_bytes(&v1)).expect("v1 module must load");
    assert_eq!(back, v1);
    assert_eq!(back.version, 1);
}

#[test]
fn flnc_rejects_truncated_input() {
    let b = crate::codegen::to_bytes(&sample_module());
    // Every strict prefix must fail (never panic, never Ok).
    for cut in 0..b.len() {
        assert!(
            crate::codegen::from_bytes(&b[..cut]).is_err(),
            "prefix of len {cut} must be rejected"
        );
    }
}

#[test]
fn flnc_rejects_bad_const_tag() {
    // constants_len = 1 right after the 6-byte header, followed by a bogus tag.
    let mut b = Vec::new();
    b.extend_from_slice(b"FLNC");
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    b.push(9); // invalid tag
    assert!(crate::codegen::from_bytes(&b).is_err());
}

#[test]
fn flnc_rejects_out_of_range_indices() {
    let good = crate::codegen::to_bytes(&sample_module());

    // entry index out of range: entry is the last 4 bytes.
    let mut b = good.clone();
    let n = b.len();
    b[n - 4..].copy_from_slice(&99u32.to_le_bytes());
    assert!(crate::codegen::from_bytes(&b).is_err());

    // func name ConstId out of range: skip header, constants_len, one Int const…
    // Simpler: rebuild a hand-rolled module where constants table is empty but
    // the function's name points at ConstId 5.
    let mut b2 = Vec::new();
    b2.extend_from_slice(b"FLNC");
    b2.extend_from_slice(&1u16.to_le_bytes());
    b2.extend_from_slice(&0u32.to_le_bytes()); // constants_len = 0
    b2.extend_from_slice(&1u32.to_le_bytes()); // functions_len = 1
    b2.extend_from_slice(&5u32.to_le_bytes()); // name ConstId = 5 (invalid)
    b2.extend_from_slice(&0u16.to_le_bytes());
    b2.extend_from_slice(&0u16.to_le_bytes());
    b2.push(0);
    b2.extend_from_slice(&0u32.to_le_bytes());
    b2.extend_from_slice(&0u32.to_le_bytes());
    b2.extend_from_slice(&0u32.to_le_bytes()); // globals_len = 0
    b2.extend_from_slice(&0u32.to_le_bytes()); // entry = 0
    assert!(crate::codegen::from_bytes(&b2).is_err());
}

#[test]
fn flnc_rejects_non_bool_flags() {
    // Build a module with is_builtin = 2 in the func table.
    let mut b = Vec::new();
    b.extend_from_slice(b"FLNC");
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u32.to_le_bytes()); // constants_len = 1
    b.push(2);
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(b"main");
    b.extend_from_slice(&1u32.to_le_bytes()); // functions_len = 1
    b.extend_from_slice(&0u32.to_le_bytes()); // name ConstId = 0
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.push(2); // is_builtin = 2 → must be rejected
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    assert!(crate::codegen::from_bytes(&b).is_err());
}

#[test]
fn flnc_round_trip_builtin_and_empty_module() {
    let print = MirFunc {
        func_id: FuncId(0),
        name: "print".to_string(),
        params: 1,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }],
        is_builtin: true,
        ret_type: Type::Unit,
    };
    let main = MirFunc {
        func_id: FuncId(1),
        name: "main".to_string(),
        params: 0,
        locals: 0,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }],
        is_builtin: false,
        ret_type: Type::Unit,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![print, main],
        globals: vec![],
    })
    .expect("codegen");
    let back = crate::codegen::from_bytes(&crate::codegen::to_bytes(&module)).expect("rt");
    assert_eq!(module, back);
    assert!(back.functions[0].is_builtin);
}

#[test]
fn func_params_and_locals_propagate() {
    let f = MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 2,
        locals: 5,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(MirInstrKind::Unit)],
            terminator: Terminator::Return,
        }],
        is_builtin: false,
        ret_type: Type::Unit,
    };
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    assert_eq!(module.functions[0].params, 2);
    assert_eq!(module.functions[0].locals, 5);
    // The single `Unit` instruction carries the test helper's span, so the
    // span map has exactly that one entry (synthetic spans are skipped).
    assert_eq!(module.functions[0].span_map.len(), 1);
}

// ---------------------------------------------------------------------------
// 0.0.2 U07: v2 instruction encoding and span_map generation
// ---------------------------------------------------------------------------

/// A `main` with an explicit `locals` count for slot-operand instructions.
fn main_func_locals(locals: u16, blocks: Vec<MirBlock>) -> MirFunc {
    MirFunc {
        locals,
        ..main_func(blocks)
    }
}

#[test]
fn v2_opcode_bytes_match_the_numbering_plan() {
    // The 0x80–0x83 / 0x90–0x93 / 0xA0–0xA5 ranges from BYTECODE.md §4.2.
    assert_eq!(Opcode::AllocBox as u8, 0x80);
    assert_eq!(Opcode::DerefBox as u8, 0x81);
    assert_eq!(Opcode::StoreDerefBox as u8, 0x82);
    assert_eq!(Opcode::MakeRefLocal as u8, 0x83);
    assert_eq!(Opcode::DupDeep as u8, 0x90);
    assert_eq!(Opcode::MoveLocal as u8, 0x91);
    assert_eq!(Opcode::CloneLocal as u8, 0x92);
    assert_eq!(Opcode::CloneGlobal as u8, 0x93);
    assert_eq!(Opcode::PackOk as u8, 0xA0);
    assert_eq!(Opcode::PackErr as u8, 0xA1);
    assert_eq!(Opcode::IsErr as u8, 0xA2);
    assert_eq!(Opcode::UnwrapOk as u8, 0xA3);
    assert_eq!(Opcode::UnwrapErr as u8, 0xA4);
    assert_eq!(Opcode::ToStr as u8, 0xA5);

    // Round trip through `from_byte` keeps every v2 opcode decodable.
    for op in [
        Opcode::AllocBox,
        Opcode::DerefBox,
        Opcode::StoreDerefBox,
        Opcode::MakeRefLocal,
        Opcode::DupDeep,
        Opcode::MoveLocal,
        Opcode::CloneLocal,
        Opcode::CloneGlobal,
        Opcode::PackOk,
        Opcode::PackErr,
        Opcode::IsErr,
        Opcode::UnwrapOk,
        Opcode::UnwrapErr,
        Opcode::ToStr,
    ] {
        assert_eq!(Opcode::from_byte(op as u8), Some(op));
    }

    // Reserved slots stay unknown. `MapSet` (0xA6, board B) now resolves.
    assert_eq!(Opcode::from_byte(0x84), None);
    assert_eq!(Opcode::from_byte(0xA6), Some(Opcode::MapSet));
}

#[test]
fn v2_slot_operands_round_trip_le_u16() {
    let f = main_func_locals(
        3,
        vec![MirBlock {
            id: BlockId(0),
            instrs: vec![
                MirInstr::new(MirInstrKind::CloneGlobal(2), Span::new(FileId(0), 0, 1)),
                MirInstr::new(MirInstrKind::MoveLocal(1), Span::new(FileId(0), 0, 1)),
                MirInstr::new(MirInstrKind::CloneLocal(0), Span::new(FileId(0), 0, 1)),
                MirInstr::new(MirInstrKind::MakeRefLocal(1), Span::new(FileId(0), 0, 1)),
            ],
            terminator: Terminator::Return,
        }],
    );
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    assert_eq!(code[0], Opcode::CloneGlobal as u8);
    assert_eq!(&code[1..3], &2u16.to_le_bytes());
    assert_eq!(code[3], Opcode::MoveLocal as u8);
    assert_eq!(&code[4..6], &1u16.to_le_bytes());
    assert_eq!(code[6], Opcode::CloneLocal as u8);
    assert_eq!(&code[7..9], &0u16.to_le_bytes());
    assert_eq!(code[9], Opcode::MakeRefLocal as u8);
    assert_eq!(&code[10..12], &1u16.to_le_bytes());
    assert_eq!(code.len(), 13, "4 x 3-byte instructions + Return");
}

#[test]
fn jump_offsets_account_for_v2_instruction_widths() {
    // block0: MoveLocal 0 (3 B); JumpIfFalse -> block1 (3 B)
    // block1: Return (1 B) → the target must be byte 6, not 5.
    let f = main_func_locals(
        1,
        vec![
            MirBlock {
                id: BlockId(0),
                instrs: vec![MirInstr::new(
                    MirInstrKind::MoveLocal(0),
                    Span::new(FileId(0), 0, 1),
                )],
                terminator: Terminator::JumpIfFalse(BlockId(1)),
            },
            MirBlock {
                id: BlockId(1),
                instrs: vec![],
                terminator: Terminator::Return,
            },
        ],
    );
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    assert_eq!(code[0], Opcode::MoveLocal as u8);
    assert_eq!(code[3], Opcode::JumpIfFalse as u8);
    assert_eq!(u16::from_le_bytes([code[4], code[5]]), 6);
    assert_eq!(code[6], Opcode::Return as u8);
}

#[test]
fn span_map_records_instruction_offsets_and_real_spans() {
    // Const 7 (5 B, span [0,7)); MoveLocal 0 (3 B, span [10,20)); Return
    // (terminators carry no span → no entry).
    let f = main_func_locals(
        1,
        vec![MirBlock {
            id: BlockId(0),
            instrs: vec![
                MirInstr::new(MirInstrKind::ConstInt(7), Span::new(FileId(0), 0, 7)),
                MirInstr::new(MirInstrKind::MoveLocal(0), Span::new(FileId(0), 10, 20)),
            ],
            terminator: Terminator::Return,
        }],
    );
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let func = &module.functions[0];
    let entries: Vec<(u32, u32, u32)> = func
        .span_map
        .iter()
        .map(|e| (e.offset, e.start, e.end))
        .collect();
    assert_eq!(entries, vec![(0, 0, 7), (5, 10, 20)]);
    // Each offset really is the instruction's opcode byte.
    assert_eq!(func.code[0], Opcode::Const as u8);
    assert_eq!(func.code[5], Opcode::MoveLocal as u8);
    assert_eq!(&func.code[6..8], &0u16.to_le_bytes());
}

#[test]
fn span_map_skips_synthetic_spans() {
    // Only the instruction with a real span is mapped.
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![
            MirInstr::new(MirInstrKind::Unit, Span::SYNTHETIC),
            MirInstr::new(MirInstrKind::ConstInt(1), Span::new(FileId(0), 3, 9)),
            MirInstr::new(MirInstrKind::Pop, Span::SYNTHETIC),
        ],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let func = &module.functions[0];
    let entries: Vec<(u32, u32, u32)> = func
        .span_map
        .iter()
        .map(|e| (e.offset, e.start, e.end))
        .collect();
    // Unit (1 B) occupies offset 0, so the mapped instruction starts at 1.
    assert_eq!(entries, vec![(1, 3, 9)]);
}

#[test]
fn builtin_span_map_stays_empty() {
    // Builtins run host-side; their placeholder body has no source location.
    let print = MirFunc {
        func_id: FuncId(0),
        name: "print".to_string(),
        params: 1,
        locals: 1,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![],
            terminator: Terminator::Return,
        }],
        is_builtin: true,
        ret_type: Type::Unit,
    };
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![MirInstr::new(
            MirInstrKind::Unit,
            Span::new(FileId(0), 0, 1),
        )],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main, print],
        globals: vec![],
    })
    .expect("codegen");
    let print_fn = module
        .functions
        .iter()
        .find(|f| f.is_builtin)
        .expect("builtin function");
    assert!(print_fn.span_map.is_empty());
}

#[test]
fn init_func_span_map_keeps_initializer_spans_only() {
    // A global initialized with `2 + 3` keeps the initializer's spans; the
    // synthesized `StoreGlobal` / `Call main` glue is synthetic and absent.
    let init = vec![
        MirInstr::new(MirInstrKind::ConstInt(2), Span::new(FileId(0), 0, 1)),
        MirInstr::new(MirInstrKind::ConstInt(3), Span::new(FileId(0), 4, 5)),
        MirInstr::new(MirInstrKind::IAdd, Span::new(FileId(0), 0, 5)),
    ];
    let g = MirGlobal {
        global_id: GlobalId(0),
        name: "g".to_string(),
        mutable: true,
        ty: Type::Int,
        init,
    };
    let main = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![MirInstr::new(
            MirInstrKind::Unit,
            Span::new(FileId(0), 20, 25),
        )],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![main],
        globals: vec![g],
    })
    .expect("codegen");

    let init_fn = &module.functions[module.entry.0 as usize];
    let name = &module.constants[init_fn.name.0 as usize];
    assert!(matches!(name, Const::Str(s) if &**s == "__init__"));
    let entries: Vec<(u32, u32, u32)> = init_fn
        .span_map
        .iter()
        .map(|e| (e.offset, e.start, e.end))
        .collect();
    // Three initializer instructions (5 + 5 + 1 bytes); the StoreGlobal and
    // Call glue are synthetic, and `Return` is a terminator.
    assert_eq!(entries, vec![(0, 0, 1), (5, 4, 5), (10, 0, 5)]);
}

#[test]
fn span_map_survives_flnc_round_trip() {
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![MirInstr::new(
            MirInstrKind::ConstInt(7),
            Span::new(FileId(0), 2, 6),
        )],
        terminator: Terminator::Return,
    }]);
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    assert!(!module.functions[0].span_map.is_empty());
    let back = crate::codegen::from_bytes(&crate::codegen::to_bytes(&module)).expect("rt");
    assert_eq!(module, back);
    assert_eq!(back.functions[0].span_map.len(), 1);
}

#[test]
fn flnc_rejects_oversized_table_lengths() {
    // Table lengths come straight out of an untrusted file. They must be
    // clamped against the remaining input: `Vec::with_capacity(n)` with a
    // hostile `n` aborts the process on allocation failure instead of
    // returning `Err` (SPEC §4 / §11 — malformed input is never a panic).
    //
    // Every length field of every table is exercised, each with
    // `u32::MAX` and nothing after it.
    let header = |extra: &[u8]| {
        let mut b = Vec::new();
        b.extend_from_slice(b"FLNC");
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(extra);
        b
    };
    let big = u32::MAX.to_le_bytes();

    // constants_len: every constant is at least 1 byte (its tag).
    assert!(crate::codegen::from_bytes(&header(&big)).is_err());

    // functions_len: 0 constants, then a hostile function count.
    let mut b = header(&0u32.to_le_bytes());
    b.extend_from_slice(&big);
    assert!(crate::codegen::from_bytes(&b).is_err());

    // span_map_len: one well-formed empty function body, hostile map count.
    let mut b = header(&1u32.to_le_bytes());
    b.extend_from_slice(b"\x02"); // const tag = Str
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(b"main");
    b.extend_from_slice(&1u32.to_le_bytes()); // functions_len = 1
    b.extend_from_slice(&0u32.to_le_bytes()); // name = ConstId 0
    b.extend_from_slice(&0u16.to_le_bytes()); // params
    b.extend_from_slice(&0u16.to_le_bytes()); // locals
    b.push(0); // is_builtin
    b.extend_from_slice(&0u32.to_le_bytes()); // code_len
    b.extend_from_slice(&big); // span_map_len
    assert!(crate::codegen::from_bytes(&b).is_err());

    // globals_len: same prefix with an empty span map, then entry is
    // missing entirely after the hostile count.
    let mut b = header(&1u32.to_le_bytes());
    b.extend_from_slice(b"\x02");
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(b"main");
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.push(0);
    b.extend_from_slice(&0u32.to_le_bytes()); // code_len
    b.extend_from_slice(&0u32.to_le_bytes()); // span_map_len
    b.extend_from_slice(&big); // globals_len
    assert!(crate::codegen::from_bytes(&b).is_err());
}

// ------------------- 0.0.3 V02: structs (bytecode v3) -------------------

#[test]
fn struct_opcodes_and_version() {
    let src = r#"
struct Point { x: int, y: int }
func main(): int {
    p = Point { x: 1, y: 2 };
    p.x = 9;
    p.x
}
"#;
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION);
    // struct_defs: one entry, two Int fields.
    assert_eq!(module.struct_defs.len(), 1);
    assert_eq!(
        module.struct_defs[0].field_types.as_ref(),
        [FieldTypeTag::Int, FieldTypeTag::Int]
    );
    // The new opcodes appear in main's code stream.
    let main = module
        .functions
        .iter()
        .find(|f| matches!(&module.constants[f.name.0 as usize], Const::Str(s) if s.as_ref() == "main"))
        .unwrap();
    assert!(main.code.contains(&(Opcode::StructNew as u8)));
    assert!(main.code.contains(&(Opcode::GetField as u8)));
    assert!(main.code.contains(&(Opcode::SetFieldLocal as u8)));
}

#[test]
fn struct_defs_flnc_round_trip() {
    let src = r#"
struct Point { x: int, y: int }
struct Owner { name: string, pos: Point }
func main(): int = 0
"#;
    let module = compile_full(src);
    assert_eq!(module.struct_defs.len(), 2);
    let bytes = to_bytes(&module);
    let parsed = from_bytes(&bytes).expect("round trip");
    assert_eq!(parsed.version, MODULE_VERSION);
    assert_eq!(parsed.struct_defs, module.struct_defs);
}

#[test]
fn v1_v2_modules_read_without_struct_defs() {
    // A v2 byte stream carries no struct_defs table; the reader must not
    // demand one, and the parsed module's table stays empty.
    let m = v2_module_fixture();
    let bytes = to_bytes(&m);
    let parsed = from_bytes(&bytes).expect("v2 round trip");
    assert_eq!(parsed.version, 2);
    assert!(parsed.struct_defs.is_empty());
}

fn v2_module_fixture() -> Module {
    Module {
        version: 2,
        constants: vec![Const::Str("main".into())],
        functions: vec![Func {
            name: ConstId(0),
            params: 0,
            locals: 0,
            code: Box::new([Opcode::Unit as u8, Opcode::Return as u8]),
            span_map: Box::new([]),
            is_builtin: false,
        }],
        globals: vec![],
        entry: FuncId(0),
        struct_defs: Vec::new(),
        enum_defs: Vec::new(),
    }
}

/// Full-pipeline helper for the V02 struct tests: source → bytecode.
fn compile_full(source: &str) -> Module {
    let tokens = crate::lexer::tokenize(source).expect("lex");
    let ast = crate::parser::parse(tokens).expect("parse");
    let hir = crate::resolver::resolve(ast).expect("resolve");
    let typed = crate::typeck::typeck(hir).expect("typeck");
    let mir = crate::lower::lower(typed).expect("lower");
    codegen(mir).expect("codegen")
}

// ------------------- 0.0.3 V03: arrays (bytecode v3, 0xB4–0xB8) -----------

#[test]
fn array_opcodes_encode_with_expected_opcode_and_width() {
    // Lock the numbering and the operand width of the whole array group so a
    // codegen regression is caught (mirrors `v2_opcode_bytes_match_the_numbering_plan`).
    assert_eq!(Opcode::ArrNew as u8, 0xB4);
    assert_eq!(Opcode::ArrLen as u8, 0xB5);
    assert_eq!(Opcode::ArrGet as u8, 0xB6);
    assert_eq!(Opcode::ArrSetLocal as u8, 0xB7);
    assert_eq!(Opcode::ArrSetGlobal as u8, 0xB8);

    // 0xB9–0xBB belong to the V04 range group; the next free byte stays
    // unknown.
    assert_eq!(Opcode::from_byte(0xBC), None);

    // Round trip through `from_byte` keeps every array opcode decodable.
    for op in [
        Opcode::ArrNew,
        Opcode::ArrLen,
        Opcode::ArrGet,
        Opcode::ArrSetLocal,
        Opcode::ArrSetGlobal,
    ] {
        assert_eq!(Opcode::from_byte(op as u8), Some(op));
    }
}

// ------------------- 0.0.3 V04: range (bytecode v3, 0xB9–0xBB) -----------

#[test]
fn range_opcodes_encode_with_expected_opcode_and_width() {
    // Lock the numbering and the (zero) operand width of the range group, so
    // a codegen regression is caught (mirrors the array group's test).
    assert_eq!(Opcode::MakeRange as u8, 0xB9);
    assert_eq!(Opcode::RangeStart as u8, 0xBA);
    assert_eq!(Opcode::RangeEnd as u8, 0xBB);
    for op in [Opcode::MakeRange, Opcode::RangeStart, Opcode::RangeEnd] {
        assert_eq!(op.operand_len(), 0);
        assert_eq!(Opcode::from_byte(op as u8), Some(op));
    }
}

#[test]
fn range_instrs_encode_as_single_byte_opcodes() {
    // `Const 2` / `Const 5` / `MakeRange` / `RangeStart` / `RangeEnd`: the
    // range instructions carry no operands, so each is exactly one byte.
    let f = main_func_locals(
        0,
        vec![MirBlock {
            id: BlockId(0),
            instrs: vec![
                MirInstr::new(MirInstrKind::ConstInt(2), Span::new(FileId(0), 0, 1)),
                MirInstr::new(MirInstrKind::ConstInt(5), Span::new(FileId(0), 1, 2)),
                MirInstr::new(MirInstrKind::MakeRange, Span::new(FileId(0), 2, 3)),
                MirInstr::new(MirInstrKind::RangeStart, Span::new(FileId(0), 3, 4)),
                MirInstr::new(MirInstrKind::RangeEnd, Span::new(FileId(0), 4, 5)),
            ],
            terminator: Terminator::Return,
        }],
    );
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    assert_eq!(
        code.len(),
        14,
        "2 x 5-byte Const + 3 x 1-byte range + Return"
    );
    // `Const 2` / `Const 5` are interned after the function name, so they
    // land on pool slots 1 and 2.
    assert_eq!(&code[0..5], &[Opcode::Const as u8, 1, 0, 0, 0]);
    assert_eq!(&code[5..10], &[Opcode::Const as u8, 2, 0, 0, 0]);
    assert_eq!(
        &code[10..13],
        &[
            Opcode::MakeRange as u8,
            Opcode::RangeStart as u8,
            Opcode::RangeEnd as u8
        ]
    );
}

#[test]
fn array_u16_operand_round_trips_le() {
    // ArrNew(0x0102) / ArrSetLocal(0x0304) / ArrSetGlobal(0x0506): the u16
    // operand must survive both codegen emit and the .flnc byte layout in
    // little-endian.
    let f = main_func_locals(
        4,
        vec![MirBlock {
            id: BlockId(0),
            instrs: vec![
                MirInstr::new(MirInstrKind::ArrNew(0x0102), Span::new(FileId(0), 0, 1)),
                MirInstr::new(
                    MirInstrKind::ArrSetLocal(0x0304),
                    Span::new(FileId(0), 0, 1),
                ),
                MirInstr::new(
                    MirInstrKind::ArrSetGlobal(0x0506),
                    Span::new(FileId(0), 0, 1),
                ),
            ],
            terminator: Terminator::Return,
        }],
    );
    let module = codegen(Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    })
    .expect("codegen");
    let code = &module.functions[0].code;
    assert_eq!(code[0], Opcode::ArrNew as u8);
    assert_eq!(&code[1..3], &0x0102u16.to_le_bytes());
    assert_eq!(code[3], Opcode::ArrSetLocal as u8);
    assert_eq!(&code[4..6], &0x0304u16.to_le_bytes());
    assert_eq!(code[6], Opcode::ArrSetGlobal as u8);
    assert_eq!(&code[7..9], &0x0506u16.to_le_bytes());
    assert_eq!(code.len(), 10, "3 x 3-byte instructions + Return");

    // Survives the .flnc round trip byte-for-byte.
    let bytes = to_bytes(&module);
    let back = from_bytes(&bytes).expect("round trip");
    assert_eq!(back, module);
}

#[test]
fn array_program_flnc_round_trip() {
    // Full chain: a program exercising literals, index read, and index write
    // compiles to bytecode v3 and survives the .flnc round trip.
    let src = r#"
func main(): int {
    a = [10, 20, 30];
    a[1] = 99;
    a[1]
}
"#;
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION);
    let main = module
        .functions
        .iter()
        .find(|f| {
            matches!(&module.constants[f.name.0 as usize], Const::Str(s) if s.as_ref() == "main")
        })
        .unwrap();
    assert!(main.code.contains(&(Opcode::ArrNew as u8)));
    assert!(main.code.contains(&(Opcode::ArrGet as u8)));
    assert!(main.code.contains(&(Opcode::ArrSetLocal as u8)));

    let bytes = to_bytes(&module);
    let back = from_bytes(&bytes).expect("round trip");
    assert_eq!(back, module);
}

// ---------------- 0.0.6 T06: bytecode v6 (enum + enum_defs) ---------------

#[test]
fn enum_opcode_numbers_lock_the_v6_range() {
    // The three enum instructions own 0xCB–0xCD and nothing else; the v8
    // group starts at 0xCE (0.0.8 T07) and 0xCF belongs to D-T07's v10 pair
    // (BYTECODE §10 append-only rule).
    assert_eq!(Opcode::EnumNew as u8, 0xCB);
    assert_eq!(Opcode::EnumIs as u8, 0xCC);
    assert_eq!(Opcode::EnumPayload as u8, 0xCD);
    assert_eq!(V6_OPCODE_BASE, 0xCB);
    assert_eq!(Opcode::from_byte(0xCE), Some(Opcode::PartialApply));
    assert_eq!(Opcode::from_byte(0xCF), Some(Opcode::ChanClose));
    for op in [Opcode::EnumNew, Opcode::EnumIs, Opcode::EnumPayload] {
        assert_eq!(Opcode::from_byte(op as u8), Some(op));
    }
    // Operand widths (PLAN D4): EnumNew = id + variant, EnumIs = variant,
    // EnumPayload = variant + payload index.
    assert_eq!(Opcode::EnumNew.operand_len(), 4);
    assert_eq!(Opcode::EnumIs.operand_len(), 2);
    assert_eq!(Opcode::EnumPayload.operand_len(), 4);
}

// ------------------- 0.0.8 T07: PartialApply (bytecode v8, 0xCE) ----------

#[test]
fn partial_apply_opcode_numbers_lock_the_v8_range() {
    // `PartialApply` owns the first slot of the reserved 0xCE–0xDF group
    // (BYTECODE §4.2); 0xCF–0xD0 are D-T07's v10 pair, and 0xD1–0xDF stay
    // unallocated.
    assert_eq!(Opcode::PartialApply as u8, 0xCE);
    assert_eq!(V8_OPCODE_BASE, 0xCE);
    assert_eq!(Opcode::from_byte(0xCE), Some(Opcode::PartialApply));
    assert_eq!(Opcode::from_byte(0xCF), Some(Opcode::ChanClose));
    assert_eq!(Opcode::from_byte(0xD0), Some(Opcode::Select));
    assert_eq!(Opcode::from_byte(0xD1), None);
    // Operand width (PLAN D13): one `u8 k` — the applied-argument count.
    assert_eq!(Opcode::PartialApply.operand_len(), 1);
}

#[test]
fn enum_defs_flnc_round_trip() {
    let src = r#"
enum Color { Red, Green }
enum Shape { Dot, Pair(int, string), Tint(Color) }
func main(): int = 0
"#;
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION);
    assert_eq!(module.enum_defs.len(), 2);
    // Color: two zero-payload variants.
    assert_eq!(module.enum_defs[0].variants.len(), 2);
    assert!(
        module.enum_defs[0]
            .variants
            .iter()
            .all(|v| v.payload_types.is_empty())
    );
    // Shape: Dot / Pair(int, string) / Tint(Color) — the nested-enum payload
    // must survive as `FieldTypeTag::Enum = 12` through the byte round trip.
    let shape = &module.enum_defs[1];
    assert_eq!(shape.variants.len(), 3);
    assert!(shape.variants[0].payload_types.is_empty());
    assert_eq!(
        &*shape.variants[1].payload_types,
        &[FieldTypeTag::Int, FieldTypeTag::Str]
    );
    assert_eq!(&*shape.variants[2].payload_types, &[FieldTypeTag::Enum]);

    let bytes = to_bytes(&module);
    let parsed = from_bytes(&bytes).expect("v6 round trip");
    assert_eq!(parsed.version, MODULE_VERSION);
    assert_eq!(parsed.enum_defs, module.enum_defs);
    assert_eq!(parsed, module);
}

#[test]
fn enum_defs_append_only_keeps_v5_bytes_identical() {
    // BYTECODE §10: the `enum_defs` table is appended after `struct_defs`, so
    // the pre-`enum_defs` byte stream must be byte-for-byte the v5 layout.
    // The only differences allowed are the version field (7 vs 5) and the
    // tail.
    let src = r#"
enum Color { Red, Green }
enum Shape { Dot, Pair(int, string) }
struct Point { x: int, y: int }
func main(): int = 0
"#;
    let cur = compile_full(src);
    assert_eq!(cur.version, MODULE_VERSION);
    let mut v5 = cur.clone();
    v5.version = 5;
    let bytes_cur = to_bytes(&cur);
    let bytes5 = to_bytes(&v5);

    // The v5 stream is a strict prefix of the v7 stream once the version
    // field is masked back to 5: nothing before the appended table moved.
    assert!(
        bytes_cur.len() > bytes5.len(),
        "enum_defs tail must be appended"
    );
    let mut masked = bytes_cur[..bytes5.len()].to_vec();
    masked[4] = 5;
    masked[5] = 0;
    assert_eq!(masked, bytes5, "v1–v5 layout must stay byte-identical");

    // A module stamped v5 must not serialize its enum_defs at all: the write
    // side is version-gated too, so an old reader's layout never changes.
    assert_eq!(to_bytes(&v5), bytes5, "v5 write must skip enum_defs");
    // And a v7 read of the full stream reproduces the module exactly.
    assert_eq!(from_bytes(&bytes_cur).expect("v7 read"), cur);
}

#[test]
fn truncated_enum_defs_is_rejected() {
    // The appended `enum_defs` table is the tail of the stream. Cutting
    // anywhere inside it (or cutting the whole table off) must produce a
    // decode error, never a partial/padded table.
    let src = "enum Color { Red, Green }\nfunc main(): int = 0\n";
    let cur = compile_full(src);
    let mut v5 = cur.clone();
    v5.version = 5;
    let bytes_cur = to_bytes(&cur);
    let bytes5 = to_bytes(&v5);
    let tail_start = bytes5.len();
    assert!(
        bytes_cur.len() > tail_start,
        "expected a non-empty enum_defs tail"
    );
    for cut in tail_start..bytes_cur.len() {
        assert!(
            from_bytes(&bytes_cur[..cut]).is_err(),
            "truncation at byte {cut} (inside enum_defs) must be rejected"
        );
    }
    // Sanity: the untruncated stream still decodes.
    assert_eq!(from_bytes(&bytes_cur).expect("full stream"), cur);
}

// ---------------- 0.0.7 T07: bytecode v7 (enum_defs arity) ----------------

#[test]
fn enum_defs_v7_round_trips_type_param_count() {
    // D8: `enum_defs` gains one `type_param_count: u32` per enum, written
    // after `variant_count`; a monomorphic enum keeps 0. The arity survives
    // the byte round trip; the parameter *names* are not serialized.
    let src = r#"
enum Opt<T> { Some(T), None2 }
enum Pair2<A, B> { P(A, B) }
enum Color { Red, Green }
func main(): int = 0
"#;
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION);
    assert_eq!(module.enum_defs.len(), 3);
    assert_eq!(module.enum_defs[0].type_param_count, 1, "Opt<T>");
    assert_eq!(module.enum_defs[1].type_param_count, 2, "Pair2<A, B>");
    assert_eq!(module.enum_defs[2].type_param_count, 0, "monomorphic Color");

    let parsed = from_bytes(&to_bytes(&module)).expect("v7 round trip");
    assert_eq!(parsed, module);
}

#[test]
fn v6_stream_encodes_without_arity_and_decodes_as_zero() {
    // The arity field exists only on the v7 wire: a module stamped v6 must
    // serialize exactly one u32 less per enum, and a v6 read must produce
    // `type_param_count = 0` (the legacy layout has no such column).
    let src = "enum Opt<T> { Some(T), None2 }\nenum Color { Red, Green }\nfunc main(): int = 0\n";
    let cur = compile_full(src);
    assert_eq!(cur.version, MODULE_VERSION);
    assert_eq!(cur.enum_defs.len(), 2);

    let mut v6 = cur.clone();
    v6.version = 6;
    let bytes7 = to_bytes(&cur);
    let bytes6 = to_bytes(&v6);
    // Exactly one u32 per enum separates the two encodings.
    assert_eq!(
        bytes7.len(),
        bytes6.len() + 4 * cur.enum_defs.len(),
        "v7 adds exactly one u32 per enum_defs entry"
    );

    let back6 = from_bytes(&bytes6).expect("v6 stream must decode");
    assert_eq!(back6.version, 6);
    assert!(
        back6.enum_defs.iter().all(|e| e.type_param_count == 0),
        "a v6 read has no arity column"
    );
    // Reading the v7 stream back reproduces the declared arities.
    let back7 = from_bytes(&bytes7).expect("v7 stream must decode");
    assert_eq!(back7.enum_defs, cur.enum_defs);
}

#[test]
fn enum_payload_tag_encodes_and_decodes_as_12() {
    // `FieldTypeTag::Enum = 12` is the wire tag for an enum-typed payload;
    // it must survive the byte round trip (1-byte tag per payload).
    assert_eq!(FieldTypeTag::Enum as u8, 12);
    let src =
        "enum Color { Red, Green }\nenum Shape { Tint(Color), Plain }\nfunc main(): int = 0\n";
    let module = compile_full(src);
    assert_eq!(
        &*module.enum_defs[1].variants[0].payload_types,
        &[FieldTypeTag::Enum]
    );
    let parsed = from_bytes(&to_bytes(&module)).expect("round trip");
    assert_eq!(parsed.enum_defs[1], module.enum_defs[1]);
}

// ---- 0.0.8 T07: content-driven version (D13/D14) --------------------------

/// Compile `source` with its own `#feature` table (the `Session::compile`
/// wiring; a single file is the whole table) and run full codegen — the
/// flag-on counterpart of `compile_full`.
fn compile_full_flagged(source: &str) -> Module {
    let tokens = crate::lexer::tokenize(source).expect("lex");
    let ast = crate::parser::parse(tokens).expect("parse");
    let features = crate::FeatureTable::from_asts(std::slice::from_ref(&ast));
    let hir = crate::resolver::resolve(ast).expect("resolve");
    let typed = crate::typeck::typeck_with_features(hir, &features).expect("typeck");
    let mir = crate::lower::lower(typed).expect("lower");
    codegen(mir).expect("codegen")
}

/// The flag-on declarations shared by the T07 codegen tests (the T06
/// spelling: two-part `add`, then a partial binding).
const T07_ADD_DECL: &str = "add: int -> int -> int\nadd(a, b) { a + b }\n";

#[test]
fn partial_call_lifts_the_module_to_v8() {
    // Content-driven (D13): one partial call anywhere in the module —
    // here in `main` — lifts the version to 8, flag or no flag beyond
    // the source needing it to typecheck.
    let src = format!(
        "#feature curry\n{T07_ADD_DECL}\
main: () -> int\n\
main() {{\n\
    f: int -> int = add(1);\n\
    f(2)\n\
}}\n"
    );
    let module = compile_full_flagged(&src);
    assert_eq!(module.version, MODULE_VERSION_V8);
    assert_eq!(module.version, 8);

    // The encoded stream round-trips with the v8 version preserved
    // (READ_VERSIONS accepts it, BYTECODE §9).
    let bytes = to_bytes(&module);
    let parsed = from_bytes(&bytes).expect("v8 round trip");
    assert_eq!(parsed.version, MODULE_VERSION_V8);
}

#[test]
fn partial_in_a_global_initializer_lifts_the_module_to_v8() {
    // The merged-module reality (PLAN D13): a partial inside a global
    // initializer is spliced into the synthesized `__init__`, so it lifts
    // the whole module. A function-body-only scan would miss it.
    let src = format!(
        "#feature curry\n{T07_ADD_DECL}\
inc: int -> int = add(1);\n\
main: () -> int\n\
main() {{ inc(41) }}\n"
    );
    let module = compile_full_flagged(&src);
    assert_eq!(module.version, MODULE_VERSION_V8);
}

#[test]
fn flag_on_without_partials_stays_v7() {
    // D13/D16: the flag alone does NOT lift the version — a `#feature
    // curry` file whose calls are all complete still compiles to a v7
    // module (content-driven: the version follows emitted content, not
    // the flag), so old 0.0.7 readers accept it. The two-part spelling
    // is mandatory here (`func` is forbidden in a curry file, T01), and
    // the flag-off path's encoded stream is pinned byte-for-byte by
    // `flag_off_v7_output_is_pinned` below.
    let src = format!(
        "#feature curry\n{T07_ADD_DECL}\
main: () -> int\n\
main() {{ add(1, 2) }}\n"
    );
    let module = compile_full_flagged(&src);
    assert_eq!(module.version, MODULE_VERSION);
    // Round-trips as v7 (READ_VERSIONS keeps accepting it).
    let parsed = from_bytes(&to_bytes(&module)).expect("v7 round trip");
    assert_eq!(parsed.version, MODULE_VERSION);
}

/// The full encoded stream (2350 bytes, std prelude constant pool
/// included — this program goes through `crate::compile`, the
/// `Session::compile` wiring) that the plain flag-off program below
/// produces under HEAD's compiler with the 0.1.3 builtin table.
///
/// History: the pin originally asserted identity with the released 0.0.7
/// compiler (0.0.8 D16). That premise ended when 0.0.9 T05 (PLAN D3) added
/// eight std.str intrinsics: every builtin occupies a leading `FuncId` +
/// name constant in EVERY module (`lower/mod.rs`), so the stream
/// legitimately grew (1385 → 1708 bytes; the decoded-dumps delta account
/// is recorded once in the T05 as-built note, `docs/0.0.9/TICKETS.md`).
/// The 0.0.11 T05 growth (1708 → 2005 bytes) adds the eight `std.map.*`
/// intrinsics to the constant pool; the delta account is recorded here.
/// B-T07's ninth intrinsic `std.map.entries` grew it again (2005 → 2044
/// bytes): a 20-byte name constant (`02` tag + 4-byte length + 15-byte
/// name) and a 19-byte builtin function record.
/// C-T03 adds the three `std.str` slice intrinsics (`substring` / `slice` /
/// `chars`) (2044 → 2159 bytes): three name constants of 17/13/13 bytes
/// (`02` tag + 4-byte length + name = 22 + 18 + 18 = 58) plus three 19-byte
/// builtin function records (57).
/// D-T05 adds the `std.concurrent.close` intrinsic (2159 → 2203 bytes): one
/// 26-byte name constant (`std.concurrent.close`, 20 chars + `02` tag +
/// 4-byte length) plus one 18-byte builtin function record.
/// C-T07 adds the four `std.arr` higher-order helpers (`map` / `filter` /
/// `foldl` / `foldr`) (2203 → 2350 bytes): four name constants of 16/19/18/18
/// bytes (71 total, `02` tag + 4-byte length + name) plus four 19-byte
/// builtin function records (76).
/// The snapshot now guards HEAD's own flag-off encoding — any future
/// change to the encoder (opcode numbering, const-pool layout, span map,
/// version field) still breaks this test loudly instead of silently
/// desyncing.
const FLAG_OFF_V7_EXPECTED_HEX: &str = concat!(
    "464c4e4308003b00000002050000007072696e74020e0000007374642e696f2e7072696e746c6e02100000007374642e696f2e726561645f6c696e65020c0000007374642e696f2e736c656570020d00",
    "00007374642e6173796e632e72756e02130000007374642e6173796e632e7969656c645f6e6f7702140000007374642e636f6e63757272656e742e73706c697402140000007374642e636f6e63757272",
    "656e742e636c6f7365020b0000007374642e7374722e6c656e020e0000007374642e7374722e636f6e636174020d0000007374642e7374722e73706c697402110000007374642e7374722e7061727365",
    "5f696e7402130000007374642e7374722e70617273655f666c6f6174020c0000007374642e7374722e7472696d02100000007374642e7374722e636f6e7461696e7302130000007374642e7374722e73",
    "74617274735f7769746802110000007374642e7374722e656e64735f7769746802100000007374642e7374722e696e6465785f6f66020f0000007374642e7374722e7265706c61636502110000007374",
    "642e7374722e737562737472696e67020d0000007374642e7374722e736c696365020d0000007374642e7374722e6368617273020c0000007374642e6e756d2e73717274020d0000007374642e6e756d",
    "2e666c6f6f72020b0000007374642e6f732e61726773020b0000007374642e6f732e6578697402130000007374642e74696d652e6e6f775f6d696c6c6973020b0000007374642e6172722e6c656e020b",
    "0000007374642e6172722e676574020b0000007374642e6172722e736574020c0000007374642e6172722e70757368020e0000007374642e6172722e636f6e636174020f0000007374642e6172722e66",
    "6c617474656e020b0000007374642e6172722e6d6170020e0000007374642e6172722e66696c746572020d0000007374642e6172722e666f6c646c020d0000007374642e6172722e666f6c6472021700",
    "00007374642e636f6c6c656374696f6e2e697465722e6d6170021a0000007374642e636f6c6c656374696f6e2e697465722e66696c74657202190000007374642e636f6c6c656374696f6e2e69746572",
    "2e666f6c646c02190000007374642e636f6c6c656374696f6e2e697465722e666f6c647202180000007374642e636f6c6c656374696f6e2e697465722e74616b65020500000072616e6765020a000000",
    "72616e67655f66726f6d021a0000007374642e636f6c6c656374696f6e2e72616e67652e72616e6765021f0000007374642e636f6c6c656374696f6e2e72616e67652e72616e67655f66726f6d020b00",
    "00007374642e6d61702e676574020e0000007374642e6d61702e696e73657274020e0000007374642e6d61702e72656d6f766502100000007374642e6d61702e636f6e7461696e73020c000000737464",
    "2e6d61702e6b657973020e0000007374642e6d61702e76616c756573020b0000007374642e6d61702e6c656e020d0000007374642e6d61702e636c6f6e65020f0000007374642e6d61702e656e747269",
    "6573020300000061646402040000006d61696e00010000000000000000020000000000000039000000000000000100010001020000000363000000000100000001000100010200000003630000000002",
    "0000000000010001020000000363000000000300000001000100010200000003630000000004000000010001000102000000036300000000050000000000010001020000000363000000000600000001",
    "00010001020000000363000000000700000001000100010200000003630000000008000000010001000102000000036300000000090000000200020001020000000363000000000a0000000200020001",
    "020000000363000000000b0000000100010001020000000363000000000c0000000100010001020000000363000000000d0000000100010001020000000363000000000e000000020002000102000000",
    "0363000000000f00000002000200010200000003630000000010000000020002000102000000036300000000110000000200020001020000000363000000001200000003000300010200000003630000",
    "0000130000000300030001020000000363000000001400000003000300010200000003630000000015000000010001000102000000036300000000160000000100010001020000000363000000001700",
    "000001000100010200000003630000000018000000000001000102000000036300000000190000000100010001020000000363000000001a0000000000010001020000000363000000001b0000000100",
    "010001020000000363000000001c0000000200020001020000000363000000001d0000000300030001020000000363000000001e0000000200020001020000000363000000001f000000020002000102",
    "0000000363000000002000000001000100010200000003630000000021000000020002000102000000036300000000220000000200020001020000000363000000002300000003000300010200000003",
    "6300000000240000000300030001020000000363000000002500000002000200010200000003630000000026000000020002000102000000036300000000270000000300030001020000000363000000",
    "0028000000030003000102000000036300000000290000000200020001020000000363000000002a0000000100010001020000000363000000002b0000000200020001020000000363000000002c0000",
    "000100010001020000000363000000002d0000000200020001020000000363000000002e0000000200020001020000000363000000002f00000003000300010200000003630000000030000000020002",
    "0001020000000363000000003100000002000200010200000003630000000032000000010001000102000000036300000000330000000100010001020000000363000000003400000001000100010200",
    "0000036300000000350000000100010001020000000363000000003600000001000100010200000003630000000037000000020002000008000000100000100100206303000000000000002000000021",
    "0000000300000024000000250000000600000020000000210000003800000000000000000e0000000039000000003a0000006037006303000000000000003d0000003e00000005000000400000004100",
    "00000a000000390000003c00000000000000380000000000000000000000"
);

#[test]
fn flag_off_v7_output_is_pinned() {
    // Ticket bullet (0.0.8): "flag-on-without-partials → v7 (byte-for-byte
    // vs 0.0.7 output)". The flag-off program `add` + `main` compiles to a
    // fully determined stream — pinned here as a hex snapshot so any
    // future change to the flag-off encoder (opcode numbering, const-pool
    // layout, span map, version field) breaks this test loudly. The
    // v0.0.7-identity premise ended with 0.0.9 T05's builtin-table growth
    // (see the constant's doc). Regen instructions: compile
    // `probe_flagoff.fln` content via `crate::compile` + `to_bytes`,
    // hex-encode, verify the delta against the pinned dump first.
    let src = "func add(a: int, b: int): int = a + b\nfunc main(): int = add(1, 2)\n";
    let module = crate::compile(src).expect("compile flag-off program");
    assert_eq!(module.version, MODULE_VERSION);
    let bytes = to_bytes(&module);
    let expected: Vec<u8> = (0..FLAG_OFF_V7_EXPECTED_HEX.len() / 2)
        .map(|i| {
            u8::from_str_radix(&FLAG_OFF_V7_EXPECTED_HEX[i * 2..i * 2 + 2], 16)
                .expect("valid hex byte")
        })
        .collect();
    assert_eq!(bytes.len(), expected.len(), "stream length changed");
    assert_eq!(bytes.as_slice(), expected.as_slice(), "byte stream changed");
}

#[test]
fn reader_accepts_every_version_one_through_nine() {
    // T05 widens READ_VERSIONS to {1..9}; the writer emits `version`
    // verbatim and gates tables on it, so sweeping the version over a
    // plain module pins the reader to accept all nine without a
    // layout change (BYTECODE §9).
    // plain module — no flag needed (classic `func` spelling).
    let module =
        compile_full("func add(a: int, b: int): int { a + b }\nfunc main(): int { add(1, 2) }\n");
    for version in 1u16..=9 {
        let mut m = module.clone();
        m.version = version;
        let parsed = from_bytes(&to_bytes(&m))
            .unwrap_or_else(|e| panic!("version {version} should decode: {e}"));
        assert_eq!(parsed.version, version);
    }
}

// ------------------- 0.1.0 A-T11: tuples (bytecode v10, 0xA7–0xAA) --------

#[test]
fn tuple_opcodes_encode_with_expected_opcode_and_width() {
    // Lock the numbering and the operand widths of the whole tuple group
    // so a codegen regression is caught (the array-group shape, and the
    // as-built A-T10 corrections: `TupleGet` has no operand — the index is
    // a runtime stack value — and `TuplePayload` carries a `u16` element
    // index, BYTECODE §5.21–§5.23).
    assert_eq!(Opcode::TupleNew as u8, 0xA7);
    assert_eq!(Opcode::TupleGet as u8, 0xA8);
    assert_eq!(Opcode::TupleIs as u8, 0xA9);
    assert_eq!(Opcode::TuplePayload as u8, 0xAA);

    // The 0xA6 / 0xAB slots are board B's `MapSet` / `MapSetGlobal`
    // (0.1.0 B-T06); the next free byte after 0xAB is 0xAC.
    assert_eq!(Opcode::from_byte(0xA6), Some(Opcode::MapSet));
    assert_eq!(Opcode::from_byte(0xAB), Some(Opcode::MapSetGlobal));
    assert_eq!(Opcode::from_byte(0xAC), None);

    // Round trip through `from_byte` keeps every tuple opcode decodable.
    for op in [
        Opcode::TupleNew,
        Opcode::TupleGet,
        Opcode::TupleIs,
        Opcode::TuplePayload,
    ] {
        assert_eq!(Opcode::from_byte(op as u8), Some(op));
    }

    // Operand widths: `TupleNew` carries one u16 (`n`); `TupleGet`/`TupleIs`
    // are operand-less; `TuplePayload` carries one u16 (the pattern index).
    assert_eq!(Opcode::TupleNew.instr_len(), 3);
    assert_eq!(Opcode::TupleGet.instr_len(), 1);
    assert_eq!(Opcode::TupleIs.instr_len(), 1);
    assert_eq!(Opcode::TuplePayload.instr_len(), 3);
    assert_eq!(Opcode::MapSet.instr_len(), 1);
    assert_eq!(Opcode::MapSetGlobal.instr_len(), 3);
}

#[test]
fn tuple_mir_instructions_encode_their_operands() {
    // A hand-built MIR function encodes the four tuple instructions with
    // the operand bytes BYTECODE §5.21–§5.23 document.
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![
            instr(MirInstrKind::ConstInt(7)),
            instr(MirInstrKind::ConstInt(8)),
            instr(MirInstrKind::TupleNew(2)),
            instr(MirInstrKind::StoreLocal(0)),
            instr(MirInstrKind::LoadLocal(0)),
            instr(MirInstrKind::ConstInt(1)),
            instr(MirInstrKind::TupleGet),
            instr(MirInstrKind::Pop),
            instr(MirInstrKind::LoadLocal(0)),
            instr(MirInstrKind::TupleIs),
            instr(MirInstrKind::Pop),
            instr(MirInstrKind::LoadLocal(0)),
            instr(MirInstrKind::TuplePayload(0)),
        ],
        terminator: Terminator::Return,
    }]);
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    };
    let module = codegen(mir).expect("codegen");
    let code = &module.functions[0].code;
    // Walk the encoded stream: after the two `Const`s and the name
    // constants, the tuple instructions appear with the exact byte shapes.
    let find = |needle: &[u8]| {
        code.windows(needle.len())
            .position(|w| w == needle)
            .unwrap_or_else(|| panic!("encoded stream lacks {needle:?}: {code:?}"))
    };
    // TupleNew 2: opcode + u16 little-endian 2.
    assert!(find(&[Opcode::TupleNew as u8, 2, 0]) > 0);
    // TupleGet / TupleIs: single byte, followed by the next instruction's
    // opcode (Pop), so the two-byte window [op, Pop] pins operand-lessness.
    let pop = Opcode::Pop as u8;
    assert!(find(&[Opcode::TupleGet as u8, pop]) > 0);
    assert!(find(&[Opcode::TupleIs as u8, pop]) > 0);
    // TuplePayload 0: opcode + u16 little-endian 0, directly before Return.
    assert!(find(&[Opcode::TuplePayload as u8, 0, 0, Opcode::Return as u8]) > 0);
}

#[test]
fn tuple_projection_opcodes_alone_lift_the_module_to_v10() {
    // A-T15: the trigger set mirrors the verifier's v10 gate, which covers
    // all four tuple opcodes (`V10_OPCODES`). The former reading —
    // `TupleNew` only, on the premise that a projection opcode "cannot
    // arise from source" — was wrong: a tuple *pattern* emits `TupleIs` /
    // `TuplePayload` and no `TupleNew`, so such a module stayed v9 and
    // verify rejected its own bytecode (`requires bytecode v10`). Pinned
    // here at the MIR seam, the shape source can produce.
    let f = main_func(vec![MirBlock {
        id: BlockId(0),
        instrs: vec![
            instr(MirInstrKind::ConstInt(7)),
            instr(MirInstrKind::ConstInt(1)),
            instr(MirInstrKind::TupleGet),
            instr(MirInstrKind::Pop),
            instr(MirInstrKind::ConstInt(7)),
            instr(MirInstrKind::TupleIs),
            instr(MirInstrKind::Pop),
            instr(MirInstrKind::ConstInt(7)),
            instr(MirInstrKind::TuplePayload(0)),
        ],
        terminator: Terminator::Return,
    }]);
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    };
    let module = codegen(mir).expect("codegen");
    assert_eq!(module.version, MODULE_VERSION_V10);
}

#[test]
fn map_write_opcodes_alone_lift_the_module_to_v10() {
    // B-T05 review: `is_v10_trigger` must mirror the verifier's
    // `V10_OPCODES` gate. A map write lowers to `LoadLocal` / key / value /
    // `MapSet` / `StoreLocal` (local) or key / value / `MapSetGlobal`
    // (global), so each opcode alone must lift a module that encodes it —
    // otherwise verify rejects the module as `v1–v9` (the A-T15 shape).
    for kind in [MirInstrKind::MapSet, MirInstrKind::MapSetGlobal(0)] {
        let f = main_func(vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(kind.clone())],
            terminator: Terminator::Return,
        }]);
        let mir = Mir {
            structs: Vec::new(),
            enums: Vec::new(),
            funcs: vec![f],
            globals: vec![],
        };
        let module = codegen(mir).expect("codegen");
        assert_eq!(
            module.version, MODULE_VERSION_V10,
            "{kind:?} alone must lift the module to v10"
        );
    }
}

#[test]
fn tuple_literal_lifts_the_module_to_v10() {
    // Content-driven (PLAN §2): one `TupleNew` anywhere in the module —
    // here in `main` — lifts the version to 10, so old readers reject it.
    let src = "func main(): int {\n    t = (7, 8);\n    t.1\n}\n";
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION_V10);
    assert_eq!(module.version, 10);

    // The encoded stream round-trips with the v10 version preserved
    // (READ_VERSIONS accepts it, BYTECODE §9).
    let bytes = to_bytes(&module);
    let parsed = from_bytes(&bytes).expect("v10 round trip");
    assert_eq!(parsed.version, MODULE_VERSION_V10);
}

#[test]
fn tuple_read_in_main_lifts_the_module_to_v10() {
    // The positive end-to-end shape: `t = (7, 8); t.0` lowers to
    // `TupleNew` + `Const i; TupleGet`, so the module lifts to v10 (the
    // literal is the trigger; the read rides along).
    let src = "func main(): int {\n    t = (7, 8);\n    t.0\n}\n";
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION_V10);
}

#[test]
fn tuple_in_global_initializer_lifts_the_module_to_v10() {
    // The merged-module reality (the partial-init precedent): a tuple
    // literal inside a global initializer is spliced into the synthesized
    // `__init__`, so it lifts the whole module. A function-body-only scan
    // would miss it.
    let src = "t: (int, int) = (3, 4);\nfunc main(): int { t.1 }\n";
    let module = compile_full(src);
    assert_eq!(module.version, MODULE_VERSION_V10);
}

#[test]
fn struct_tuple_field_encodes_tag_14() {
    // A-T10 handoff: the A-T05 staging `debug_assert!(false)` arm is
    // replaced by the real `FieldTypeTag::Tuple = 14` (BYTECODE §5.21 —
    // a tuple struct field is legal, its elements obey the storable
    // discipline), so a struct with a tuple field encodes cleanly.
    let src = "struct P {\n    a: (int, int),\n}\nfunc main(): int {\n    p = P { a: (1, 2) };\n    p.a.0\n}\n";
    let module = compile_full(src);
    let s = &module.struct_defs[0];
    assert_eq!(s.field_types[0] as u8, 14);
    assert!(matches!(s.field_types[0], FieldTypeTag::Tuple));
    // The p.a.0 read also encodes TupleGet/TuplePayload shapes; the version
    // lifted (the literal TupleNew).
    assert_eq!(module.version, MODULE_VERSION_V10);
}

#[test]
fn reader_accepts_every_version_one_through_ten() {
    // A-T11 widens READ_VERSIONS to {1..10}; the writer emits `version`
    // verbatim and gates tables on it, so sweeping the version over a
    // plain module pins the reader to accept all ten without a layout
    // change (BYTECODE §9) — the v1..9 sweep's extension.
    let module =
        compile_full("func add(a: int, b: int): int { a + b }\nfunc main(): int { add(1, 2) }\n");
    for version in 1u16..=10 {
        let mut m = module.clone();
        m.version = version;
        let parsed = from_bytes(&to_bytes(&m))
            .unwrap_or_else(|e| panic!("version {version} should decode: {e}"));
        assert_eq!(parsed.version, version);
    }
}

// ---------------- 0.1.0 D-T07: 0xCF / 0xD0 are allocated ----------------

#[test]
fn chan_close_and_select_slots_are_allocated_to_0xcf_and_0xd0() {
    // D-T02 reserved 0xCF / 0xD0 for board D and D-T07 claims them:
    // BYTECODE §4.2's `0xCF–0xD0  channel close / select` row, §5.24–§5.25.
    // `from_byte` is the authority the reader and the VM call, and
    // `operand_len` is what `decode`/`stack_effect` rely on.
    assert_eq!(Opcode::ChanClose as u8, 0xCF);
    assert_eq!(Opcode::Select as u8, 0xD0);
    assert_eq!(Opcode::from_byte(0xCF), Some(Opcode::ChanClose));
    assert_eq!(Opcode::from_byte(0xD0), Some(Opcode::Select));
    assert_eq!(Opcode::ChanClose.operand_len(), 1); // u8 payload_is_unit
    assert_eq!(Opcode::Select.operand_len(), 3); // u16 n + u8 has_otherwise
    // 0xCE — the v8 byte — is untouched, and 0xD1–0xDF remain reserved.
    assert_eq!(Opcode::from_byte(0xCE), Some(Opcode::PartialApply));
    assert_eq!(Opcode::PartialApply as u8, V8_OPCODE_BASE);
    assert_eq!(Opcode::from_byte(0xD1), None);
}

#[test]
fn chan_close_and_select_encode_operands_and_lift_to_v10() {
    // D-T07/D-T08: `ChanClose(bool)` → `0xCF u8(0|1)` and
    // `Select(u16 n, bool has_otherwise)` → `0xD0 u16 n u8(0|1)`, and either
    // one alone lifts the module to v10 (content-driven, A-T15 symmetry with
    // `fleen-verify::V10_OPCODES`).
    let enc = |kind| {
        let f = main_func(vec![MirBlock {
            id: BlockId(0),
            instrs: vec![instr(kind), instr(MirInstrKind::Pop)],
            terminator: Terminator::Return,
        }]);
        codegen(Mir {
            structs: Vec::new(),
            enums: Vec::new(),
            funcs: vec![f],
            globals: vec![],
        })
        .expect("codegen")
    };
    let unit_close = enc(MirInstrKind::ChanClose(true));
    assert_eq!(unit_close.version, MODULE_VERSION_V10);
    assert_eq!(&unit_close.functions[0].code[..3], &[0xCF, 0x01, 0x04]);
    assert_eq!(from_bytes(&to_bytes(&unit_close)), Ok(unit_close.clone()));

    let non_unit_close = enc(MirInstrKind::ChanClose(false));
    assert_eq!(non_unit_close.version, MODULE_VERSION_V10);
    assert_eq!(&non_unit_close.functions[0].code[..3], &[0xCF, 0x00, 0x04]);

    let select = enc(MirInstrKind::Select(0x0103, false));
    assert_eq!(select.version, MODULE_VERSION_V10);
    assert_eq!(
        &select.functions[0].code[..5],
        &[0xD0, 0x03, 0x01, 0x00, 0x04]
    );
    assert_eq!(from_bytes(&to_bytes(&select)), Ok(select.clone()));

    let select_otherwise = enc(MirInstrKind::Select(0x0103, true));
    assert_eq!(
        &select_otherwise.functions[0].code[..5],
        &[0xD0, 0x03, 0x01, 0x01, 0x04]
    );
}

#[test]
fn operand_bytes_equal_to_0xcf_or_0xd0_do_not_lift_the_version() {
    // D-T02 bullet 2 (writer side): the v10 trigger is decided structurally
    // over the MIR, so a 0xCF / 0xD0 byte appearing as an *operand* of an
    // ordinary instruction must not lift the module. `LoadLocal(0xCF)` and
    // `LoadLocal(0xD0)` encode as `0x10 CF 00` / `0x10 D0 00`, putting both
    // bytes in the stream while the MIR holds no v10 opcode at all.
    // D-T07 put `ChanClose` / `Select` into the trigger set, so this pin now
    // discriminates: a byte scan of the encoded stream would misread the
    // operand bytes as v10 triggers and lift the version.
    let f = MirFunc {
        func_id: FuncId(0),
        name: "main".to_string(),
        params: 0,
        // locals must exceed 0xD0 so both LoadLocal operand slots
        // (0x00CF / 0x00D0) are in range and verify stays quiet.
        locals: 0x00D1,
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![
                instr(MirInstrKind::LoadLocal(0x00CF)),
                instr(MirInstrKind::LoadLocal(0x00D0)),
                instr(MirInstrKind::Pop),
                instr(MirInstrKind::Pop),
                instr(MirInstrKind::ConstInt(0)),
            ],
            terminator: Terminator::Return,
        }],
        is_builtin: false,
        ret_type: Type::Int,
    };
    let mir = Mir {
        structs: Vec::new(),
        enums: Vec::new(),
        funcs: vec![f],
        globals: vec![],
    };
    let module = codegen(mir).expect("codegen");
    let code = &module.functions[0].code;
    // Both bytes really are in the encoded stream, as operands.
    let has_window = |needle: &[u8]| code.windows(needle.len()).any(|w| w == needle);
    assert!(
        has_window(&[Opcode::LoadLocal as u8, 0xCF, 0x00]),
        "the 0xCF operand byte must reach the stream: {code:?}"
    );
    assert!(
        has_window(&[Opcode::LoadLocal as u8, 0xD0, 0x00]),
        "the 0xD0 operand byte must reach the stream: {code:?}"
    );
    // ...and the structural scan ignored them: the module keeps the
    // `MODULE_VERSION` default (v8 — 0.0.11's baseline only because this
    // MIR encodes no `NewMap`) instead of becoming v10.
    assert_eq!(
        module.version, MODULE_VERSION,
        "an operand byte equal to a v10 opcode must not lift the version"
    );
    assert_ne!(module.version, MODULE_VERSION_V10);
}

// ------------------- 0.1.1 G-T13: zero-change bytecode/verify/VM gate -----

#[test]
fn gt13_version_constants_opcodes_tags_and_v10_triggers_are_unchanged() {
    // 0.1.1 adds no opcode, no FieldTypeTag, no table and no version bump.
    // These constants and the content-driven v10 trigger set must mirror
    // `fleen-verify`'s `V10_OPCODES` exactly.
    assert_eq!(MODULE_VERSION, 8);
    assert_eq!(MODULE_VERSION_V8, 8);
    assert_eq!(MODULE_VERSION_V9, 9);
    assert_eq!(MODULE_VERSION_V10, 10);
    assert_eq!(V2_OPCODE_BASE, 0x80);
    assert_eq!(V3_OPCODE_BASE, 0xB0);
    assert_eq!(V4_OPCODE_BASE, 0xC0);
    assert_eq!(V5_OPCODE_BASE, 0xC8);
    assert_eq!(V6_OPCODE_BASE, 0xCB);
    assert_eq!(V8_OPCODE_BASE, 0xCE);
    assert_eq!(V9_OPCODE_BASE, 0xAF);

    assert_eq!(Opcode::MapSet as u8, 0xA6);
    assert_eq!(Opcode::TupleNew as u8, 0xA7);
    assert_eq!(Opcode::TupleGet as u8, 0xA8);
    assert_eq!(Opcode::TupleIs as u8, 0xA9);
    assert_eq!(Opcode::TuplePayload as u8, 0xAA);
    assert_eq!(Opcode::MapSetGlobal as u8, 0xAB);
    assert_eq!(Opcode::NewMap as u8, 0xAF);
    assert_eq!(Opcode::PartialApply as u8, 0xCE);
    assert_eq!(Opcode::ChanClose as u8, 0xCF);
    assert_eq!(Opcode::Select as u8, 0xD0);

    assert_eq!(FieldTypeTag::Struct as u8, 10);
    assert_eq!(FieldTypeTag::Map as u8, 13);
    assert_eq!(FieldTypeTag::Tuple as u8, 14);
    assert_eq!(
        FieldTypeTag::of(&Type::StructApp(
            Box::new(crate::typeck::typed_hir::StructInfo {
                id: crate::typeck::typed_hir::StructId(0),
                name: "Pair".into(),
                copy: true,
                type_param_count: 2,
                field_skeleton: vec![Type::Param(0), Type::Param(1)],
                back_edge: false,
            }),
            vec![Type::Int, Type::String],
        )),
        FieldTypeTag::Struct
    );

    // The exact 8 MIR kinds that must lift a module to v10 (mirroring
    // `fleen-verify`'s `V10_OPCODES`); all other kinds stay at baseline.
    let triggers = [
        MirInstrKind::MapSet,
        MirInstrKind::MapSetGlobal(0),
        MirInstrKind::TupleNew(1),
        MirInstrKind::TupleGet,
        MirInstrKind::TupleIs,
        MirInstrKind::TuplePayload(0),
        MirInstrKind::ChanClose(true),
        MirInstrKind::Select(0, true),
    ];
    for kind in &triggers {
        assert!(is_v10_trigger(kind), "{kind:?} must lift to v10");
    }
    assert!(!is_v10_trigger(&MirInstrKind::NewMap(0)));
    assert!(!is_v10_trigger(&MirInstrKind::PartialApply(1)));
    assert!(!is_v10_trigger(&MirInstrKind::ChannelNew(Type::Int)));
}

#[test]
fn gt13_no_placeholders_reach_field_type_tag_of_on_monomorphized_module() {
    // 0.1.1 G-T13 / D5: `FieldTypeTag::of` maps `Param` to `Unit` as a
    // declaration-site placeholder, so a leaked `Param` would silently emit
    // the wrong shape tag. Verify the invariant on every consumed MIR type
    // of a monomorphized module, then check the actual `struct_defs` tags
    // emitted by `codegen`: concrete fields must carry concrete tags, and
    // `Pair`'s declaration-site skeleton keeps the 0.0.7 `[Unit, Unit]`
    // placeholder (G-T11's `assert_no_placeholders` exempts skeletons).
    // `Type::Var` reaching `FieldTypeTag::of` panics via `debug_assert!`.
    let source = r#"
struct Holder { a: int, b: string }
struct Pair<A, B> { first: A, second: B }
func id<T>(x: T): T = x
func make<T>(x: T): Holder = Holder { a: 1, b: "ok" }
func main() {
    p = Pair[int, string] { first: id(42), second: "hi" };
    p2 = Pair[int, string] { first: id(7), second: "ok" };
    h = make(move p2);
    print(h.a as string);
    print(h.b);
    print(p.first as string);
    print(p.second);
}
"#;
    let tokens = crate::lexer::tokenize(source).expect("lex");
    let ast = crate::parser::parse(tokens).expect("parse");
    let hir = crate::resolver::resolve(ast).expect("resolve");
    let typed = crate::typeck::typeck(hir).expect("typeck");
    crate::typeck::mono::assert_no_placeholders(&typed);
    let mir = crate::lower::lower(typed).expect("lower");

    let mut checked = 0usize;
    let mut check = |ty: &Type| {
        assert!(
            !crate::typeck::builtins::contains_unbound_placeholder(ty),
            "placeholder leaked into consumed MIR type: {ty:?}"
        );
        let tag = FieldTypeTag::of(ty);
        if *ty != Type::Unit {
            assert_ne!(tag, FieldTypeTag::Unit, "non-unit type {ty:?} tagged Unit");
        }
        checked += 1;
    };

    for func in &mir.funcs {
        // D11: schematic std builtin stubs keep `Var(n)` in their signatures;
        // they are never passed to `FieldTypeTag::of` (only struct/enum
        // skeletons and global types are).
        if func.is_builtin {
            continue;
        }
        check(&func.ret_type);
        for block in &func.blocks {
            for instr in &block.instrs {
                match &instr.kind {
                    MirInstrKind::ChannelNew(ty)
                    | MirInstrKind::ChannelSend(ty)
                    | MirInstrKind::ChannelRecv(ty) => check(ty),
                    _ => {}
                }
            }
        }
    }
    for global in &mir.globals {
        check(&global.ty);
    }
    for def in &mir.structs {
        // A parameterized declaration legitimately keeps `Param` only in its
        // declaration-site skeleton; concrete `Holder` fields must be clean.
        if !def
            .field_types
            .iter()
            .any(|ty| matches!(ty, Type::Param(_)))
        {
            for ty in &def.field_types {
                check(ty);
            }
        }
    }
    for def in &mir.enums {
        if def.type_param_count == 0 {
            for variant in &def.variants {
                for ty in &variant.payload_types {
                    check(ty);
                }
            }
        }
    }
    assert!(checked > 0, "expected consumed types to check");

    let module = codegen(mir).expect("codegen");
    assert_eq!(module.version, MODULE_VERSION);
    assert_eq!(module.struct_defs.len(), 2, "Holder and Pair skeletons");
    assert!(
        module
            .struct_defs
            .iter()
            .any(|def| *def.field_types == [FieldTypeTag::Int, FieldTypeTag::Str]),
        "concrete Holder field tags must be unchanged: {:?}",
        module.struct_defs
    );
    assert!(
        module
            .struct_defs
            .iter()
            .any(|def| *def.field_types == [FieldTypeTag::Unit, FieldTypeTag::Unit]),
        "Pair<A, B>'s declaration-site Param skeleton must keep the 0.0.7 Unit placeholder: {:?}",
        module.struct_defs
    );
    // Byte-identical generics-free output is pinned by
    // `fleen-vm/tests/std_byte_identity.rs` (unchanged since 0.1.0).
}

#[test]
fn gt15_generics_only_module_stays_at_content_driven_version() {
    // 0.1.1 PLAN §4 / G-T15: monomorphization emits ordinary concrete
    // `Func`s, so a generics-only module encodes no new opcode and its
    // version stays at the content-driven `MODULE_VERSION` (v8).
    let source = std::fs::read_to_string("../tests/e2e/valid/generic_content_version.fln")
        .expect("read generic_content_version.fln");
    let module = compile_full(&source);
    assert_eq!(module.version, MODULE_VERSION);
}
