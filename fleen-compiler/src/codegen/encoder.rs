//! Encode MIR instructions into the byte stream (two-pass label resolution).

use super::bytecode::*;
use crate::lower::mir::{MirFunc, MirInstr, MirInstrKind, Terminator};

/// Output of encoding one function: the instruction bytes plus the
/// instruction-offset → source-span map (0.0.2 U07, BYTECODE.md §2).
#[derive(Debug, Clone, PartialEq)]
pub struct EncodedFunc {
    /// Encoded instruction bytes.
    pub code: Box<[u8]>,
    /// One entry per instruction that has a real (non-synthetic) span,
    /// ordered by `offset`.
    pub span_map: Box<[SpanEntry]>,
}

/// Bytecode assembly for one function.
pub struct Encoder {
    code: Vec<u8>,
    /// `(instruction offset, span)` pairs collected while emitting; the
    /// offset is final because emission is strictly sequential.
    spans: Vec<SpanEntry>,
}

/// Lowering error surfaced by codegen (invariant violations from Lower).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodegenError {
    pub message: String,
}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "codegen error: {}", self.message)
    }
}

impl std::error::Error for CodegenError {}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Encoder {
    pub fn new() -> Self {
        Encoder {
            code: Vec::new(),
            spans: Vec::new(),
        }
    }

    pub fn finish(self) -> EncodedFunc {
        EncodedFunc {
            code: self.code.into_boxed_slice(),
            span_map: self.spans.into_boxed_slice(),
        }
    }

    fn emit_opcode(&mut self, op: Opcode) {
        self.code.push(op as u8);
    }

    fn emit_u8(&mut self, v: u8) {
        self.code.push(v);
    }

    fn emit_u16(&mut self, v: u16) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    fn emit_u32(&mut self, v: u32) {
        self.code.extend_from_slice(&v.to_le_bytes());
    }

    /// Record `span` for the instruction that starts at `offset`, unless the
    /// span is synthetic (no source location).
    fn record_span(&mut self, offset: usize, span: crate::lexer::Span) {
        if span.is_synthetic() {
            return;
        }
        self.spans.push(SpanEntry {
            offset: offset as u32,
            start: span.start,
            end: span.end,
        });
    }

    /// Emit one instruction and return how many bytes it wrote.
    ///
    /// The returned length must equal [`Opcode::instr_len`]; the assertion
    /// below is what keeps the two independent size computations (operand
    /// table vs. emission code) from drifting apart — a drift would
    /// silently corrupt both jump offsets and `span_map` offsets.
    fn emit_instr(
        &mut self,
        instr: &MirInstr,
        pool: &mut ConstPool,
    ) -> Result<usize, CodegenError> {
        let op = mir_opcode(&instr.kind)?;
        let before = self.code.len();
        self.emit_opcode(op);
        match &instr.kind {
            MirInstrKind::ConstInt(v) => {
                let id = pool.intern(Const::Int(*v));
                self.emit_u32(id.0);
            }
            MirInstrKind::ConstFloat(v) => {
                let id = pool.intern(Const::Float(*v));
                self.emit_u32(id.0);
            }
            MirInstrKind::ConstStr(s) => {
                let id = pool.intern(Const::Str(s.clone().into_boxed_str()));
                self.emit_u32(id.0);
            }
            MirInstrKind::LoadLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::StoreLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::LoadGlobal(gid) => self.emit_u16(*gid),
            MirInstrKind::StoreGlobal(gid) => self.emit_u16(*gid),
            MirInstrKind::Call(fid) => self.emit_u16(fid_u16(*fid)?),
            MirInstrKind::LoadFunc(fid) => self.emit_u16(fid_u16(*fid)?),
            MirInstrKind::CallValue(argc) => self.emit_u8(*argc),
            // 0.0.8 T07: the applied-argument count rides as one u8.
            MirInstrKind::PartialApply(k) => self.emit_u8(*k),
            MirInstrKind::NewMap(n) => self.emit_u16(*n),
            // 0.1.0 A-T11: the tuple group (§5.21–§5.23). `TupleNew` carries
            // the arity; `TupleGet`/`TupleIs` are operand-less (the `TupleGet`
            // index is a runtime stack value); `TuplePayload` carries the
            // compile-time pattern element index (the A-T10 as-built).
            MirInstrKind::BindMatch(slot) => self.emit_u16(*slot),
            // 0.0.3 V02: struct instructions. `SetField*` carry two u16
            // operands (slot/gid + field offset).
            MirInstrKind::StructNew(id) => self.emit_u16(*id),
            MirInstrKind::GetField(offset) => self.emit_u16(*offset),
            MirInstrKind::EnumNew(enum_id, variant_idx) => {
                self.emit_u16(id_u16(*enum_id, "enum id")?);
                self.emit_u16(*variant_idx);
            }
            MirInstrKind::EnumIs(variant_idx) => {
                self.emit_u16(id_u16(*variant_idx, "variant index")?);
            }
            MirInstrKind::EnumPayload(variant_idx, payload_idx) => {
                self.emit_u16(id_u16(*variant_idx, "variant reference")?);
                self.emit_u16(*payload_idx);
            }
            MirInstrKind::SetFieldLocal(slot, offset) => {
                self.emit_u16(*slot);
                self.emit_u16(*offset);
            }
            MirInstrKind::SetFieldGlobal(gid, offset) => {
                self.emit_u16(*gid);
                self.emit_u16(*offset);
            }
            // 0.0.3 V03: array instructions. `ArrNew` carries the element
            // count; `ArrSet*` carries the slot/gid.
            MirInstrKind::ArrNew(n) => self.emit_u16(*n),
            MirInstrKind::ArrSetLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::ArrSetGlobal(gid) => self.emit_u16(*gid),
            // 0.0.2 U07: the four slot/global-operand instructions.
            MirInstrKind::MoveLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::CloneLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::CloneGlobal(gid) => self.emit_u16(*gid),
            MirInstrKind::MakeRefLocal(slot) => self.emit_u16(*slot),
            MirInstrKind::AddrOf(place) => self.emit_u16(*place),
            MirInstrKind::TupleNew(n) => self.emit_u16(*n),
            MirInstrKind::TuplePayload(idx) => self.emit_u16(*idx),
            MirInstrKind::MapSetGlobal(gid) => self.emit_u16(*gid),
            // 0.1.0 D-T07/D-T08 (§5.24–§5.25): `u8` 0/1 discriminants, `u16` arm count.
            MirInstrKind::ChanClose(payload_is_unit) => self.emit_u8(u8::from(*payload_is_unit)),
            MirInstrKind::Select(n, has_otherwise) => {
                self.emit_u16(*n);
                self.emit_u8(u8::from(*has_otherwise));
            }
            _ => {}
        }
        let written = self.code.len() - before;
        debug_assert_eq!(
            written,
            op.instr_len(),
            "emitted {written} bytes for {op:?}, Opcode::instr_len says {}",
            op.instr_len()
        );
        Ok(written)
    }
}

/// Fit a function id into the u16 operand slot.
fn fid_u16(fid: crate::lower::mir::FuncId) -> Result<u16, CodegenError> {
    u16::try_from(fid.0).map_err(|_| CodegenError {
        message: format!("function id {} exceeds u16", fid.0),
    })
}

/// Fit a MIR enum/variant id (u32) into a bytecode u16 operand slot.
/// MIR ids are wider than the serialized operand, so a silent `as u16`
/// truncation would alias a different enum/variant in forged bytecode.
fn id_u16(id: u32, what: &str) -> Result<u16, CodegenError> {
    u16::try_from(id).map_err(|_| CodegenError {
        message: format!("{what} {id} exceeds u16"),
    })
}

/// Constant pool with dedup (intern returns existing id for equal constants).
#[derive(Default)]
pub struct ConstPool {
    map: std::collections::HashMap<Const, ConstId>,
    pub items: Vec<Const>,
}

impl ConstPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, c: Const) -> ConstId {
        if let Some(&id) = self.map.get(&c) {
            return id;
        }
        let id = ConstId(self.items.len() as u32);
        self.map.insert(c.clone(), id);
        self.items.push(c);
        id
    }
}

/// Single source of truth: MIR instruction → its bytecode opcode.
fn mir_opcode(kind: &MirInstrKind) -> Result<Opcode, CodegenError> {
    let op = match kind {
        MirInstrKind::ConstInt(..) | MirInstrKind::ConstFloat(..) | MirInstrKind::ConstStr(..) => {
            Opcode::Const
        }
        MirInstrKind::True => Opcode::True,
        MirInstrKind::False => Opcode::False,
        MirInstrKind::Unit => Opcode::Unit,
        MirInstrKind::Pop => Opcode::Pop,
        MirInstrKind::Dup => Opcode::Dup,
        MirInstrKind::DupDeep => Opcode::DupDeep,
        MirInstrKind::LoadLocal(..) => Opcode::LoadLocal,
        MirInstrKind::StoreLocal(..) => Opcode::StoreLocal,
        MirInstrKind::LoadGlobal(..) => Opcode::LoadGlobal,
        MirInstrKind::StoreGlobal(..) => Opcode::StoreGlobal,
        MirInstrKind::MoveLocal(..) => Opcode::MoveLocal,
        MirInstrKind::CloneLocal(..) => Opcode::CloneLocal,
        MirInstrKind::CloneGlobal(..) => Opcode::CloneGlobal,
        MirInstrKind::IAdd => Opcode::IAdd,
        MirInstrKind::ISub => Opcode::ISub,
        MirInstrKind::IMul => Opcode::IMul,
        MirInstrKind::IDiv => Opcode::IDiv,
        MirInstrKind::IMod => Opcode::IMod,
        MirInstrKind::FAdd => Opcode::FAdd,
        MirInstrKind::FSub => Opcode::FSub,
        MirInstrKind::FMul => Opcode::FMul,
        MirInstrKind::FDiv => Opcode::FDiv,
        MirInstrKind::Eq => Opcode::Eq,
        MirInstrKind::Ne => Opcode::Ne,
        MirInstrKind::Lt => Opcode::Lt,
        MirInstrKind::Gt => Opcode::Gt,
        MirInstrKind::Le => Opcode::Le,
        MirInstrKind::Ge => Opcode::Ge,
        MirInstrKind::Not => Opcode::Not,
        MirInstrKind::NegI => Opcode::NegI,
        MirInstrKind::NegF => Opcode::NegF,
        MirInstrKind::Call(..) => Opcode::Call,
        MirInstrKind::LoadFunc(..) => Opcode::LoadFunc,
        MirInstrKind::CallValue(..) => Opcode::CallValue,
        MirInstrKind::BindMatch(..) => Opcode::BindMatch,
        MirInstrKind::ToStr => Opcode::ToStr,
        // 0.0.2 U06/U07: ownership & Result instructions (bytecode v2).
        MirInstrKind::AllocBox => Opcode::AllocBox,
        MirInstrKind::DerefBox => Opcode::DerefBox,
        MirInstrKind::StoreDerefBox => Opcode::StoreDerefBox,
        MirInstrKind::MakeRefLocal(..) => Opcode::MakeRefLocal,
        MirInstrKind::PackOk => Opcode::PackOk,
        MirInstrKind::PackErr => Opcode::PackErr,
        MirInstrKind::IsErr => Opcode::IsErr,
        MirInstrKind::UnwrapOk => Opcode::UnwrapOk,
        MirInstrKind::UnwrapErr => Opcode::UnwrapErr,
        // 0.0.3 V02: structs (bytecode v3).
        MirInstrKind::StructNew(..) => Opcode::StructNew,
        MirInstrKind::GetField(..) => Opcode::GetField,
        MirInstrKind::SetFieldLocal(..) => Opcode::SetFieldLocal,
        MirInstrKind::SetFieldGlobal(..) => Opcode::SetFieldGlobal,
        // 0.0.3 V03: arrays (bytecode v3).
        MirInstrKind::ArrNew(..) => Opcode::ArrNew,
        MirInstrKind::ArrLen => Opcode::ArrLen,
        MirInstrKind::ArrGet => Opcode::ArrGet,
        MirInstrKind::ArrSetLocal(..) => Opcode::ArrSetLocal,
        MirInstrKind::ArrSetGlobal(..) => Opcode::ArrSetGlobal,
        // 0.0.3 V04: range (bytecode v3, 0xB9–0xBB).
        MirInstrKind::MakeRange => Opcode::MakeRange,
        MirInstrKind::RangeStart => Opcode::RangeStart,
        MirInstrKind::RangeEnd => Opcode::RangeEnd,
        // 0.0.4 T05: async / await (bytecode v4, 0xC0–0xC3).
        MirInstrKind::AsyncStart => Opcode::AsyncStart,
        MirInstrKind::Suspend => Opcode::Suspend,
        MirInstrKind::Poll => Opcode::Poll,
        MirInstrKind::Await => Opcode::Await,
        // 0.0.4 T07: channel (bytecode v4, 0xC4–0xC7).
        MirInstrKind::ChannelNew(_) => Opcode::ChannelNew,
        MirInstrKind::ChannelSend(_) => Opcode::ChannelSend,
        MirInstrKind::ChannelRecv(_) => Opcode::ChannelRecv,
        MirInstrKind::ChannelSplit => Opcode::ChannelSplit,
        // 0.0.5 T05: pointer / unsafe (bytecode v5, 0xC8–0xCA).
        MirInstrKind::AddrOf(_) => Opcode::AddrOf,
        MirInstrKind::LoadPtr => Opcode::LoadPtr,
        MirInstrKind::StorePtr => Opcode::StorePtr,
        // 0.0.6 T06: enum instructions (0xCB–0xCD).
        MirInstrKind::EnumNew(..) => Opcode::EnumNew,
        MirInstrKind::EnumIs(_) => Opcode::EnumIs,
        MirInstrKind::EnumPayload(..) => Opcode::EnumPayload,
        // 0.0.8 T07: partial application encodes as `PartialApply` (0xCE,
        // u8 operand, first slot of the reserved 0xCE–0xDF group per
        // BYTECODE.md §4.2/§5.18). Its presence in the encoded module lifts
        // the version to 8 (content-driven, D13).
        MirInstrKind::PartialApply(_) => Opcode::PartialApply,
        // 0.0.11 T05: the map literal encodes as `NewMap` (0xAF, u16 pair
        // count; the 0.0.11 D7 content-driven version bump's sole trigger).
        MirInstrKind::NewMap(_) => Opcode::NewMap,
        // 0.1.0 B-T05/B-T06: map write (0xA6, operand-less; §5.20).
        MirInstrKind::MapSet => Opcode::MapSet,
        // 0.1.0 board B review: the global in-place upsert (0xAB, u16 gid).
        MirInstrKind::MapSetGlobal(..) => Opcode::MapSetGlobal,
        // 0.1.0 board A (A-T11): the four tuple instructions encode as the
        // v10 opcode group 0xA7–0xAA (BYTECODE §5.21–§5.23). `TupleNew`
        // lifts the module version to 10 (content-driven, PLAN §2).
        MirInstrKind::TupleNew(_) => Opcode::TupleNew,
        MirInstrKind::TupleGet => Opcode::TupleGet,
        MirInstrKind::TupleIs => Opcode::TupleIs,
        MirInstrKind::TuplePayload(_) => Opcode::TuplePayload,
        // 0.1.0 D-T07: channel close / select encode as 0xCF / 0xD0
        // (content-driven v10 triggers, BYTECODE.md §5.24–§5.25).
        MirInstrKind::ChanClose(_) => Opcode::ChanClose,
        MirInstrKind::Select(_, _) => Opcode::Select,
    };
    Ok(op)
}

/// Opcode size of a MIR instruction (for offset pre-computation).
fn instr_size(instr: &MirInstr) -> Result<usize, CodegenError> {
    Ok(mir_opcode(&instr.kind)?.instr_len())
}

fn terminator_size(t: Terminator) -> usize {
    match t {
        Terminator::Return => Opcode::Return.instr_len(),
        Terminator::Jump(..) => Opcode::Jump.instr_len(),
        Terminator::JumpIfFalse(..) => Opcode::JumpIfFalse.instr_len(),
        Terminator::JumpIfTrue(..) => Opcode::JumpIfTrue.instr_len(),
    }
}

/// Encode a function body. Blocks are emitted in `func.blocks` order so the
/// untaken edge of a conditional jump falls through to the next block
/// (BYTECODE.md §6.3). Jump targets become absolute byte offsets.
///
/// The second pass records one `SpanEntry` per instruction with a real span;
/// block terminators (`Return` / jumps) carry none and are skipped.
pub fn encode_func(func: &MirFunc, pool: &mut ConstPool) -> Result<EncodedFunc, CodegenError> {
    // Pass 1: byte offset at which each block starts.
    let mut offsets = Vec::with_capacity(func.blocks.len());
    let mut pos = 0usize;
    for b in &func.blocks {
        offsets.push(pos);
        for instr in &b.instrs {
            pos += instr_size(instr)?;
        }
        pos += terminator_size(b.terminator);
    }
    let block_offset = |id: crate::lower::mir::BlockId| -> Result<u16, CodegenError> {
        offsets
            .get(id.0 as usize)
            .and_then(|&o| u16::try_from(o).ok())
            .ok_or_else(|| CodegenError {
                message: format!(
                    "bad jump target {id} (function body may exceed the u16 jump range)"
                ),
            })
    };

    // Pass 2: emit.
    let mut enc = Encoder::new();
    for b in &func.blocks {
        for instr in &b.instrs {
            let at = enc.code.len();
            enc.emit_instr(instr, pool)?;
            enc.record_span(at, instr.span);
        }
        match b.terminator {
            Terminator::Return => enc.emit_opcode(Opcode::Return),
            Terminator::Jump(target) => {
                enc.emit_opcode(Opcode::Jump);
                enc.emit_u16(block_offset(target)?);
            }
            Terminator::JumpIfFalse(target) => {
                enc.emit_opcode(Opcode::JumpIfFalse);
                enc.emit_u16(block_offset(target)?);
            }
            Terminator::JumpIfTrue(target) => {
                enc.emit_opcode(Opcode::JumpIfTrue);
                enc.emit_u16(block_offset(target)?);
            }
        }
    }
    Ok(enc.finish())
}
