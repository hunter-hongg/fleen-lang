//! MIR (Mid-level Intermediate Representation) for Fleen.
//!
//! MIR is the output of the Lower stage: TypedHir with control flow
//! (if/while/choose/and/or) flattened into basic blocks with terminators.
//! It is stack-machine shaped and maps ~1:1 to bytecode instructions.
//!
//! As of 0.0.2 (U06), each instruction carries a source span for span_map
//! generation (U07). The MirInstr kind and span are stored in a struct wrapper.

use crate::lexer::Span;
use crate::typeck::typed_hir::Type;
use std::fmt;

/// Unique ID of a function in the MIR module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FuncId(pub u32);

impl fmt::Display for FuncId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "func#{}", self.0)
    }
}

/// Unique ID of a global variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlobalId(pub u32);

impl fmt::Display for GlobalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "global#{}", self.0)
    }
}

/// Unique ID of a basic block within a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "block#{}", self.0)
    }
}

/// MIR program.
#[derive(Debug, Clone, PartialEq)]
pub struct Mir {
    pub funcs: Vec<MirFunc>,
    pub globals: Vec<MirGlobal>,
    /// Struct table in declaration order (0.0.3 V02); index = `StructId`.
    /// Codegen derives the `struct_defs` table from the field types.
    pub structs: Vec<MirStructDef>,
    /// Enum table in declaration order (0.0.6 T06); index = `EnumId`.
    /// Codegen derives the `enum_defs` table from the payload types.
    pub enums: Vec<MirEnumDef>,
}

/// One enum declaration in MIR (0.0.6 T06): the variants in declaration
/// order, with their payload type tags.
#[derive(Debug, Clone, PartialEq)]
pub struct MirEnumDef {
    pub variants: Vec<MirEnumVariantDef>,
    /// Number of declaration-local type parameters (0.0.7 T07/D8): 0 for a
    /// monomorphic enum. Carried through so codegen can serialize it into
    /// `enum_defs` — it cannot be derived from the payload types, because a
    /// parameter need not appear in any variant's payloads.
    pub type_param_count: u32,
}

/// One variant of a MIR enum (0.0.6 T06): payload types in declaration
/// order; codegen derives the `enum_defs` type tags from them.
#[derive(Debug, Clone, PartialEq)]
pub struct MirEnumVariantDef {
    /// Payload kinds in declaration order. A variant declares its own
    /// arity (0.0.6 T06); 0.0.7 T04 parameterized enums keep it — a
    /// parameterized payload is spelled `Param(i)` at the declaration site
    /// and the *count* is what the runtime shape needs.
    pub payload_types: Vec<Type>,
}

/// One struct table entry (0.0.3 V02): the field types in declaration
/// order (field-count and type tags for the bytecode `struct_defs` table).
#[derive(Debug, Clone, PartialEq)]
pub struct MirStructDef {
    pub field_types: Vec<Type>,
}

/// A lowered function.
#[derive(Debug, Clone, PartialEq)]
pub struct MirFunc {
    pub func_id: FuncId,
    pub name: String,
    /// Number of parameters (slots `0..params`).
    pub params: u16,
    /// Total local slots including parameters.
    pub locals: u16,
    /// Entry block.
    pub entry: BlockId,
    pub blocks: Vec<MirBlock>,
    /// Builtin functions (e.g. `print`) are executed host-side by the VM;
    /// their `blocks` carry a `Unit; Return` placeholder so the structure
    /// stays well-formed.
    pub is_builtin: bool,
    pub ret_type: Type,
}

/// A global variable with its initialization code.
///
/// `init` lowers the initializer expression; it leaves exactly one value
/// on the operand stack which becomes the global's initial value. Globals
/// are initialized in declaration order (BYTECODE.md §2).
#[derive(Debug, Clone, PartialEq)]
pub struct MirGlobal {
    pub global_id: GlobalId,
    pub name: String,
    pub mutable: bool,
    pub ty: Type,
    pub init: Vec<MirInstr>,
}

/// A basic block: straight-line instructions + a terminator.
#[derive(Debug, Clone, PartialEq)]
pub struct MirBlock {
    pub id: BlockId,
    pub instrs: Vec<MirInstr>,
    pub terminator: Terminator,
}

/// Block terminator.
///
/// Conditional jumps pop the condition bool; the **untaken** path falls
/// through to the next block in `MirFunc::blocks` (mirroring bytecode's
/// linear fallthrough, BYTECODE.md §6.3). Taken paths jump to the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminator {
    /// Return from the function; stack top is the return value.
    Return,
    /// Unconditional jump.
    Jump(BlockId),
    /// Pop a bool; jump on `false`, else fall through to the next block.
    JumpIfFalse(BlockId),
    /// Pop a bool; jump on `true`, else fall through to the next block.
    JumpIfTrue(BlockId),
    // No Switch / Call terminators in 0.0.1 (Call is a normal instruction).
}

/// A MIR instruction (stack machine, maps ~1:1 to bytecode).
///
/// As of 0.0.2 (U06), this is a struct wrapper containing the instruction kind
/// and its source span. The span is used by the codegen stage (U07) to build
/// the span_map for runtime diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct MirInstr {
    /// The instruction kind (opcode and operands).
    pub kind: MirInstrKind,
    /// Source span of the expression/statement that generated this instruction.
    pub span: Span,
}

impl MirInstr {
    /// Construct an instruction with a source span.
    pub fn new(kind: MirInstrKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Instruction kind (opcode and operands) for a MIR instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum MirInstrKind {
    // Constants
    ConstInt(i64),
    ConstFloat(f64),
    ConstStr(String),
    True,
    False,
    Unit,
    // Stack manipulation
    Pop,
    Dup,
    DupDeep, // 0.0.2 U06: deep copy (clone's stack form)
    // Locals (slots)
    LoadLocal(u16),
    StoreLocal(u16),
    MoveLocal(u16),  // 0.0.2 U06: consume slot, slot cleared to Unit
    CloneLocal(u16), // 0.0.2 U06: deep copy from slot
    // Globals
    LoadGlobal(u16),
    StoreGlobal(u16),
    CloneGlobal(u16), // 0.0.2 U06: deep copy from global
    // Int arithmetic
    IAdd,
    ISub,
    IMul,
    IDiv,
    IMod,
    // Float arithmetic
    FAdd,
    FSub,
    FMul,
    FDiv,
    // Comparisons / logic
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Not,
    NegI,
    NegF,
    // Calls
    Call(FuncId),
    LoadFunc(FuncId),
    CallValue(u8),
    // choose helper: copy stack top into the binding slot (v → v).
    BindMatch(u16),
    // 0.0.2 U13: type cast (scalar → string); pops a scalar, pushes a fresh
    // owned string. Stack effect: Δ0, min 1 (v → s).
    ToStr,
    // 0.0.2 U06: box / ref instructions
    AllocBox,          // v → b (heap allocation)
    DerefBox,          // b → b v (read pointee copy)
    StoreDerefBox,     // b v → (write pointee, old value released)
    MakeRefLocal(u16), // → ref (borrow handle to local slot)
    // 0.0.2 U06: Result / error handling instructions
    PackOk,    // v → ok(v)
    PackErr,   // v → err(v)
    IsErr,     // result → bool
    UnwrapOk,  // result → v (payload T)
    UnwrapErr, // result → e (payload E)
    // 0.0.3 V02: struct instructions (bytecode v3, 0xB0–0xB3)
    /// Pop n field values (declaration order; n = struct table entry) and
    /// build the struct of `struct_id`. Stack effect: f₁…fₙ → s.
    StructNew(u16),
    /// Pop the struct on top and push a **copy** of field `offset` (D2 read
    /// semantics; deep for owned fields). Stack effect: s → v.
    GetField(u16),
    /// Overwrite field `offset` of the struct in local `slot`; the old
    /// field value is released. Stack effect: v →.
    SetFieldLocal(u16, u16),
    /// Same, for the struct held by global `gid`. Stack effect: v →.
    SetFieldGlobal(u16, u16),
    // 0.0.3 V03: array instructions (bytecode v3, 0xB4–0xB8)
    /// Pop n element values (source order) and build a fresh array.
    /// Stack effect: e₁…eₙ → a.
    ArrNew(u16),
    /// Push a copy of the array's length; the array stays on the stack.
    /// Stack effect: a → a int.
    ArrLen,
    /// Pop the index, then the array; push a bounds-checked **copy** of the
    /// element (deep for owned elements, D3). Out of bounds →
    /// `IndexOutOfRange`. Stack effect: a i → a v.
    ArrGet,
    /// Overwrite element `index` (popped second) of the array in local
    /// `slot`; bounds-checked, the old element is released.
    /// Stack effect: v i →.
    ArrSetLocal(u16),
    /// Same, for the array held by global `gid`. Stack effect: v i →.
    ArrSetGlobal(u16),
    // 0.0.3 V04: Range instructions (bytecode v3, 0xB9–0xBB)
    /// Build a `Range` value from two ints (start, end). Stack effect:
    /// start end → r.
    MakeRange,
    /// Push a copy of a Range's start bound. Stack effect: r → r int.
    RangeStart,
    /// Push a copy of a Range's end bound. Stack effect: r → r int.
    RangeEnd,
    // 0.0.4 T05: async / await instructions (bytecode v4, 0xC0–0xC3).
    /// Async call boundary: at the head of an `async func` body it packages
    /// the frame's parameter slots into a not-yet-started coroutine frame and
    /// returns the `Future` value to the caller (stack effect Δ0).
    AsyncStart,
    /// Suspension point: snapshot the current coroutine frame and yield
    /// `Pending` to the driver. Unreachable from T05 lowering (no suspension
    /// source yet); wired by the T06 executor and T07 channels.
    Suspend,
    /// Drive a `Future` to its next state, pushing a Ready/Pending tag.
    /// (0.0.4 T05: drives to completion and delivers `T`.)
    Poll,
    /// `Poll` + expect Ready + unwrap the payload: `F → T` (Δ0, min 1).
    Await,
    // 0.0.4 T07: channel instructions (bytecode v4, 0xC4–0xC7).
    /// Create a new channel with the given payload type.
    /// Stack effect: cap → ch (Δ0, min 1).
    ChannelNew(Type),
    /// Send a value through a channel; may suspend if full.
    /// Stack effect: ch v → unit (Δ-1, min 2) — the `Unit` result stays on
    /// the stack so the statement wrapper's `Pop` stays balanced, including
    /// across a park (pushed *before* the chain detaches). Non-idempotent:
    /// the suspend parks *after* the op (ip already past the instruction,
    /// operands popped), so the resumed frame never re-executes the send.
    ChannelSend(Type),
    /// Receive a value from a channel; may suspend if empty.
    /// Stack effect: ch → v (Δ0, min 1). Non-idempotent: the suspend parks
    /// *after* the instruction (channel popped); the waking side injects
    /// the payload into the resumed frame's operands.
    ChannelRecv(Type),
    /// Split a channel handle, producing a second handle to the same buffer.
    /// Stack effect: ch → ch2 (Δ0, min 1).
    ChannelSplit,
    // 0.0.5 T05: pointer / unsafe instructions (bytecode v5, 0xC8–0xCA).
    /// Take the address of a place: -> `ptr<T>` (delta +1, min 0). The u16
    /// operand identifies the place: bit 15 clear means local slot (bits 0-14);
    /// bit 15 set means global id (bits 0-14).
    /// Stack effect: -> ptr (delta +1, min 0).
    AddrOf(u16),
    /// Read through a pointer: ptr -> v (delta 0, min 1). Operand-less.
    LoadPtr,
    /// Write through a pointer: v ptr -> (delta -1, min 2). Operand-less.
    StorePtr,
    // 0.0.6 T06: enum instructions (MIR-level mirrors of bytecode
    // 0xCB–0xCD). `EnumNew` constructs an enum value; `EnumIs` tests a
    // discriminant; `EnumPayload` moves one payload out.
    /// Construct an enum value from `n` payload values popped off the stack:
    /// `p1 … pn -> e` (delta 1 - n, min n). u32 = enum id, u16 = variant
    /// id within the declaration.
    EnumNew(u32, u16),
    /// Test an enum on top of the stack against a variant by index,
    /// pushing whether it matches: e -> bool (delta 0, min 1). The enum is
    /// **consumed** — lower `Dup`/`DupDeep`s the scrutinee first (same
    /// shape as `IsErr`). u32 = variant index within the enum declaration.
    EnumIs(u32),
    /// Move the variant's payload (index) out of the enum: e -> p (delta
    /// 0, min 1). Consumes the enum, like `UnwrapOk`. u32 = variant
    /// reference, u16 = payload index within the variant.
    EnumPayload(u32, u16),
    // 0.0.8 T06: partial application (D13). Its bytecode encoding (u8
    // operand, first slot of the reserved 0xCE–0xDF group per
    // BYTECODE.md §4.2 — slot value to be assigned and synced with the
    // doc in T07) lands with T07 — codegen rejects the instruction
    // loudly until then.
    /// Capture the function value on top of the stack together with the
    /// `k` argument values beneath it into a captured function value.
    /// Stack effect: f a₁…aₖ → f' (delta −k, min k + 1). u8 = number of
    /// arguments applied at this site.
    PartialApply(u8),
    // 0.0.11 T05: map literal construction (bytecode 0xAF, v9).
    /// Pop 2n values (k₁ v₁ … kₙ vₙ) and build a fresh map. u16 = pair count.
    /// Stack effect: k₁ v₁ … kₙ vₙ → m (delta 1 - 2n, min 2n).
    NewMap(u16),
    // 0.1.0 B-T05/B-T06: map write `m[k] = v` (bytecode 0xA6, v10; §5.20).
    /// Pop `v` (top), then `k`, then `m`; upsert into `m` (present →
    /// overwrite in place, absent → append at the tail, insertion order
    /// preserved) and push the map back. Operand-less; stack effect
    /// `m k v → m` (delta -2, min 3). One of the four v10 content-driven
    /// triggers (PLAN §2).
    MapSet,
    // 0.1.0 B-T05 review: the global form of `MapSet`. A global map write
    // must not go through `LoadGlobal` (a deep copy of an owned map) or
    // `StoreGlobal` (rejected on a `const` global by verify), so the upsert
    // happens in place, like `ArrSetGlobal`.
    /// Upsert into the map held by global `gid` (in place, no rebind — the
    /// `mutable` gate does not apply, the `ArrSetGlobal` posture). The key
    /// and value are popped. Stack effect: k v →.
    MapSetGlobal(u16),
    // 0.1.0 board A (A-T10): tuple construction / projection / pattern
    // attempt. The bytecode opcodes (0xA7–0xAA, v10) are A-T11.
    /// Pop `n` element values (source order, element 0 deepest) and build a
    /// fresh tuple. `n ≥ 2` (D1). Stack effect: e₁…eₙ → t (delta 1 - n).
    TupleNew(u16),
    /// Pop the index then the tuple and push the indexed element. Copy
    /// tuple: the element is copied; owned tuple: it is deep-copied (D6).
    /// Stack effect: t i → v (delta -1).
    TupleGet,
    /// Validate that the top is a tuple and leave it unchanged — the tuple
    /// pattern's always-true attempt slot (D10), mirroring `EnumIs` but
    /// without a discriminant. Stack effect: t → t (delta 0).
    TupleIs,
    /// Pop a tuple and push element `index` (the pattern-attempt form of
    /// `TupleGet`, mirroring `EnumPayload`). u16 = element index. Stack
    /// effect: t → v (delta 0).
    TuplePayload(u16),
    // 0.1.0 board D (D-T06): channel close and select. The bytecode opcodes
    // (0xCF / 0xD0, v10) and their encoding are D-T07 (BYTECODE §5.24–§5.25).
    /// Close the channel handle on top and push `unit`. `bool` is the static
    /// `payload_is_unit` verdict (D36 §1), encoded by D-T07 as the `u8`
    /// `payload_is_unit` operand (`1` = unit, `0` = non-unit). Stack effect:
    /// ch → unit (delta 0, min 1).
    ChanClose(bool),
    /// Pop `n` channel handles (declaration order, arm 0 deepest) and push
    /// the ready arm's `int` tag (0-based), `-1` for `otherwise`, or suspend
    /// in the VM when no arm is ready and there is no `otherwise` (D36 §4 —
    /// suspension lives inside the opcode, not in MIR `Suspend`). u16 = arm
    /// count `n` (`n ≥ 1` by parser/typeck); `bool` = `has_otherwise`, encoded
    /// as the `u8 has_otherwise` operand so the VM can tell push-`-1` from
    /// suspend on a no-ready poll (D-T08). Stack effect: ch₁…chₙ → tag
    /// (delta 1 - n, min n).
    Select(u16, bool),
}
