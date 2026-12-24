//! Codegen stage: MIR → Bytecode.

pub mod bytecode;
pub mod encoder;
pub mod flnc;

#[cfg(test)]
mod tests;

pub use bytecode::{
    Bytecode, Const, ConstId, EnumDefMeta, EnumVariantDefMeta, FieldTypeTag, Func, FuncId, Global,
    GlobalId, Module, Opcode, SpanEntry, StructDefMeta, V2_OPCODE_BASE, V3_OPCODE_BASE,
    V4_OPCODE_BASE, V5_OPCODE_BASE, V6_OPCODE_BASE, V8_OPCODE_BASE, V9_OPCODE_BASE,
};
pub use encoder::{CodegenError, ConstPool, EncodedFunc, encode_func};
pub use flnc::{FlncError, from_bytes, to_bytes};

use crate::lexer::Span;
use crate::lower::mir::{Mir, MirBlock, MirInstr, MirInstrKind};

/// Bytecode version emitted by this compiler for content that needs no
/// newer features (the default).
///
/// Version 1 was 0.0.1; version 2 adds the ownership / Result instructions
/// and a populated `span_map` (BYTECODE.md §10); version 3 (0.0.3 V02) adds
/// the struct instructions 0xB0–0xB3 and the appended `struct_defs` table;
/// version 4 (0.0.4) adds the async/channel instructions 0xC0–0xC7; version
/// 5 (0.0.5) adds the pointer / unsafe instructions 0xC8–0xCA; version 6
/// (0.0.6 T06) adds the enum instructions 0xCB–0xCD and the appended
/// `enum_defs` table; version 7 (0.0.7 T07) adds one `type_param_count:
/// u32` per `enum_defs` entry; version 8 (0.0.8 T07/D13) adds the
/// `PartialApply` instruction 0xCE — **content-driven**: emitted only when
/// at least one `PartialApply` was encoded, else the module stays v7 (a
/// `#feature curry` file without partial calls compiles to a v7 module).
/// Version 9 (0.0.11 T05/D7) adds the `NewMap` instruction 0xAF — likewise
/// **content-driven**: emitted only when at least one `NewMap` was encoded,
/// else the module stays at its v7/v8 baseline (a map-free module is
/// byte-identical to 0.0.10 output, D7). Version 10 (0.1.0 A-T11, PLAN §2)
/// adds the tuple instructions 0xA7–0xAA and `FieldTypeTag::Tuple = 14` —
/// likewise **content-driven**: emitted only when at least one v10-trigger
/// instruction (the full trigger set landed across A-T11, B-T05/B-T06 and
/// D-T07) was encoded, else the module stays at its v7/v8/v9 baseline
/// (a v10-trigger-free module is byte-identical to 0.0.11 output). Readers
/// accept all ten.
pub const MODULE_VERSION: u16 = 8;

/// Bytecode version emitted when at least one `PartialApply` instruction
/// was encoded (0.0.8 T07, content-driven bump, D13). The only delta from
/// v7 is that opcode — no new table, no `FieldTypeTag` change (D14).
pub const MODULE_VERSION_V8: u16 = 8;

/// Bytecode version emitted when at least one `NewMap` instruction was
/// encoded (0.0.11 T05, content-driven bump, D7). The only delta from v8
/// is that opcode — no new table, no `FieldTypeTag` layout change beyond
/// the descriptive `Map = 13` tag (D7).
pub const MODULE_VERSION_V9: u16 = 9;

/// Bytecode version emitted when at least one v10-trigger instruction was
/// encoded (0.1.0 A-T11/B-T06, content-driven bump, PLAN §2). The trigger
/// set is the whole v10 opcode set — `MapSet` / `MapSetGlobal` / `TupleNew` /
/// `TupleGet` / `TupleIs` / `TuplePayload` / `ChanClose` / `Select` — and it
/// must mirror `fleen-verify`'s `V10_OPCODES` gate exactly (A-T15).
/// The delta from v9 is the map-write pair 0xA6/0xAB, the tuple group
/// 0xA7–0xAA, the channel pair 0xCF/0xD0, and the `FieldTypeTag::Tuple = 14`
/// tag — no new table.
pub const MODULE_VERSION_V10: u16 = 10;

/// Lower MIR into a bytecode module.
///
/// The emitted module is bytecode version 8 by default (BYTECODE.md §10):
/// it carries the struct / async / pointer / enum / map instructions and the
/// appended `struct_defs` and `enum_defs` tables (the latter with the
/// per-enum `type_param_count` field, 0.0.7 T07/D8). When at least one
/// `PartialApply` instruction was encoded, the module lifts to version 8
/// (content-driven, 0.0.8 T07/D13); when at least one `NewMap` instruction
/// was encoded, it lifts to version 9 (content-driven, 0.0.11 T05/D7) — a
/// module with neither a partial call nor a map literal still produces a
/// v8 module.
///
/// # Errors
/// `CodegenError` on missing `main` or malformed MIR (e.g. bad block index).
pub fn codegen(mir: Mir) -> Result<Bytecode, CodegenError> {
    let Mir {
        funcs,
        globals,
        structs,
        enums,
    } = mir;

    // Content-driven version (0.0.8 T07/D13): scan the MIR structurally —
    // function bodies *and* global initializers (the latter are spliced
    // into the synthesized `__init__` below, so a partial there must lift
    // the version too). A byte scan of the encoded stream would not do:
    // 0xCE can appear as an operand byte of another instruction, and a
    // false positive would break the flag-off byte-identity posture (D16).
    let has_partial_apply = funcs.iter().any(|f| blocks_have_partial(&f.blocks))
        || globals.iter().any(|g| instrs_have_partial(&g.init));
    let has_new_map = funcs.iter().any(|f| blocks_have_newmap(&f.blocks))
        || globals.iter().any(|g| instrs_have_newmap(&g.init));
    // 0.1.0 A-T11 / D-T07 (PLAN §2): the v10 content-driven trigger set is
    // `MapSet` / `MapSetGlobal` / `TupleNew` / `TupleGet` / `TupleIs` /
    // `TuplePayload` / `ChanClose` / `Select`, decided structurally over the
    // MIR — **not** by a byte scan of the encoded stream (0.0.11 D7 concern).
    // The set must mirror `fleen-verify`'s `V10_OPCODES` gate exactly (A-T15: a tuple
    // pattern emits `TupleIs` / `TuplePayload` and no `TupleNew`, so a
    // `TupleNew`-only set left such a module unverifiable; the B-T05 review
    // found the same gap for `MapSetGlobal`). D-T07 adds `ChanClose` /
    // `Select` to the trigger set alongside their bytecode encoding — the
    // trigger set, not the version constant, is what grows.
    let has_v10_trigger = funcs.iter().any(|f| blocks_have_v10_trigger(&f.blocks))
        || globals.iter().any(|g| instrs_have_v10_trigger(&g.init));

    let mut pool = ConstPool::new();

    // Function table (order preserved from MIR).
    let main_id = funcs
        .iter()
        .find(|f| f.name == "main")
        .map(|f| f.func_id)
        .ok_or_else(|| CodegenError {
            message: "no `main` function found".to_string(),
        })?;

    let mut functions = Vec::with_capacity(funcs.len() + usize::from(!globals.is_empty()));
    for f in &funcs {
        let name = pool.intern(Const::Str(f.name.clone().into_boxed_str()));
        let encoded: EncodedFunc = if f.is_builtin {
            // Placeholder body keeps the structure well-formed (BYTECODE.md §2).
            // Builtins run host-side, so their placeholder has no source span.
            EncodedFunc {
                code: vec![Opcode::Unit as u8, Opcode::Return as u8].into_boxed_slice(),
                span_map: Box::new([]),
            }
        } else {
            encode_func(f, &mut pool)?
        };
        functions.push(Func {
            name,
            params: f.params,
            locals: f.locals,
            code: encoded.code,
            span_map: encoded.span_map,
            is_builtin: f.is_builtin,
        });
    }

    // Globals table.
    let mut gmodule = Vec::with_capacity(globals.len());
    for g in &globals {
        let name = pool.intern(Const::Str(g.name.clone().into_boxed_str()));
        gmodule.push(Global {
            name,
            mutable: g.mutable,
        });
    }

    // Entry point.
    let entry = if globals.is_empty() {
        main_id
    } else {
        let init_id = FuncId(functions.len() as u32);
        let init_name = pool.intern(Const::Str("__init__".into()));
        // Glue instructions synthesized here (the `StoreGlobal` and the call
        // into `main`) have no source location, so they get the synthetic span
        // and are skipped in `span_map`; the globals' own initializer
        // instructions keep their real spans.
        let glue_span = Span::SYNTHETIC;
        let mut instrs: Vec<MirInstr> = Vec::new();
        for g in &globals {
            instrs.extend(g.init.iter().cloned());
            instrs.push(MirInstr::new(
                MirInstrKind::StoreGlobal(g.global_id.0 as u16),
                glue_span,
            ));
        }
        instrs.push(MirInstr::new(MirInstrKind::Call(main_id), glue_span));
        let init_func = crate::lower::mir::MirFunc {
            func_id: init_id,
            name: "__init__".to_string(),
            params: 0,
            locals: 0,
            entry: crate::lower::mir::BlockId(0),
            blocks: vec![crate::lower::mir::MirBlock {
                id: crate::lower::mir::BlockId(0),
                instrs,
                terminator: crate::lower::mir::Terminator::Return,
            }],
            is_builtin: false,
            ret_type: crate::typeck::typed_hir::Type::Unit,
        };
        let code = encode_func(&init_func, &mut pool)?;
        functions.push(Func {
            name: init_name,
            params: 0,
            locals: 0,
            code: code.code,
            span_map: code.span_map,
            is_builtin: false,
        });
        init_id
    };

    // Struct table (0.0.3 V02): shape-level field tags per declaration.
    let struct_defs = structs
        .iter()
        .map(|def| StructDefMeta {
            field_types: def.field_types.iter().map(FieldTypeTag::of).collect(),
        })
        .collect();

    // Enum table (0.0.6 T06): shape-level payload tags per declaration.
    // 0.0.7 T07/D8: each entry also carries the declared type-parameter
    // arity (rides through MIR; not derivable from the payloads).
    let enum_defs = enums
        .iter()
        .map(|def| EnumDefMeta {
            variants: def
                .variants
                .iter()
                .map(|v| EnumVariantDefMeta {
                    payload_types: v.payload_types.iter().map(FieldTypeTag::of).collect(),
                })
                .collect(),
            type_param_count: def.type_param_count,
        })
        .collect();

    Ok(Module {
        version: if has_v10_trigger {
            MODULE_VERSION_V10
        } else if has_new_map {
            MODULE_VERSION_V9
        } else if has_partial_apply {
            MODULE_VERSION_V8
        } else {
            MODULE_VERSION
        },
        constants: pool.items,
        functions,
        globals: gmodule,
        entry,
        struct_defs,
        enum_defs,
    })
}

/// Whether any instruction in these blocks is a `PartialApply` (the
/// content-driven version scan, 0.0.8 T07/D13). Shared by the function-body
/// scan and the global-initializer scan.
fn blocks_have_partial(blocks: &[MirBlock]) -> bool {
    blocks.iter().any(|b| {
        b.instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
    })
}

fn blocks_have_newmap(blocks: &[MirBlock]) -> bool {
    blocks.iter().any(|b| {
        b.instrs
            .iter()
            .any(|i| matches!(i.kind, MirInstrKind::NewMap(_)))
    })
}

fn instrs_have_newmap(instrs: &[MirInstr]) -> bool {
    instrs
        .iter()
        .any(|i| matches!(i.kind, MirInstrKind::NewMap(_)))
}

/// Whether any instruction in these blocks is a v10 content-driven
/// trigger (0.1.0 A-T11/D-T07, PLAN §2): the full set is `MapSet` /
/// `MapSetGlobal` / `TupleNew` / `TupleGet` / `TupleIs` / `TuplePayload` /
/// `ChanClose` / `Select` (`ChanClose` / `Select` join with their bytecode
/// encoding in D-T07; D-T06 added only the MIR variants). The set mirrors
/// `fleen-verify`'s `V10_OPCODES` gate
/// (A-T15 review). Shared by the
/// function-body scan and the global-initializer scan; structural over
/// the MIR, never a byte scan of the stream.
fn is_v10_trigger(kind: &MirInstrKind) -> bool {
    // Every opcode the verifier gates at v10 must trigger v10, or a module
    // that encodes only the gated opcode is rejected as `v1–v9` by verify
    // (A-T15: a tuple *pattern* emits `TupleIs` / `TuplePayload` with no
    // `TupleNew` anywhere, so `TupleNew` alone made such a module
    // unverifiable). BYTECODE §5.23's "neither opcode is a v10 trigger on
    // its own" is corrected by this card: `V10_OPCODES` in `fleen-verify`
    // is the authority, and this set mirrors it.
    matches!(
        kind,
        MirInstrKind::MapSet
            | MirInstrKind::MapSetGlobal(_)
            | MirInstrKind::TupleNew(_)
            | MirInstrKind::TupleGet
            | MirInstrKind::TupleIs
            | MirInstrKind::TuplePayload(_)
            | MirInstrKind::ChanClose(_)
            | MirInstrKind::Select(_, _)
    )
}

fn blocks_have_v10_trigger(blocks: &[MirBlock]) -> bool {
    blocks
        .iter()
        .any(|b| b.instrs.iter().any(|i| is_v10_trigger(&i.kind)))
}

fn instrs_have_v10_trigger(instrs: &[MirInstr]) -> bool {
    instrs.iter().any(|i| is_v10_trigger(&i.kind))
}

/// The instruction-level scan backing `blocks_have_partial`; used directly
/// for global initializers, which are bare instruction lists.
fn instrs_have_partial(instrs: &[MirInstr]) -> bool {
    instrs
        .iter()
        .any(|i| matches!(i.kind, MirInstrKind::PartialApply(_)))
}
