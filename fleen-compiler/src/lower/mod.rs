//! Lower stage: TypedHir → MIR.
//!
//! Control flow (`if`/`elif`/`else`, `while`, `choose`, `and`/`or`) is
//! flattened into basic blocks connected by conditional jumps and jumps.
//! Locals live in numbered slots (no SSA); bindings are looked up via
//! `BindingId`. Shadowing is resolved at compile time into distinct slots.

pub mod cfg;
pub mod mir;
pub mod slots;

#[cfg(test)]
mod tests;

use self::cfg::FnBuilder;
use self::mir::*;
use self::slots::{SlotAlloc, allocate_closure_slots, allocate_slots};
use crate::lexer::Span;
use crate::parser::ast::ResultCtor;
use crate::resolver::hir::{BindingId, DestructureMode};
use crate::typeck::builtins::find_builtin;
use crate::typeck::typed_hir::Access;
use crate::typeck::typed_hir::*;
use std::collections::HashMap;

/// Lower a Typed HIR program into MIR.
///
/// # Arguments
/// - `typed_hir`: Type-checked HIR (output of `typeck`).
///
/// # Returns
/// The MIR module: functions (incl. builtin placeholders) + globals.
///
/// # Errors
/// Errors with `LowerError` on defensively-checked invariant violations
/// (constructs typeck already flags never reach lowering).
pub fn lower(typed_hir: TypedHir) -> Result<Mir, LowerError> {
    let mut lcx = LowerCtx::new(&typed_hir);
    lcx.lower_globals(&typed_hir.items)?;
    lcx.lower_funcs(&typed_hir.items)?;
    Ok(Mir {
        funcs: lcx.funcs,
        globals: lcx.globals,
        structs: typed_hir
            .structs
            .into_iter()
            .map(|def| MirStructDef {
                field_types: def.field_types,
            })
            .collect(),
        enums: typed_hir
            .enums
            .into_iter()
            .map(|def| MirEnumDef {
                variants: def
                    .variants
                    .into_iter()
                    .map(|v| MirEnumVariantDef {
                        payload_types: v.payload_types,
                    })
                    .collect(),
                // 0.0.7 T07/D8: the arity rides through MIR so codegen can
                // serialize it — it is not derivable from the payloads.
                type_param_count: def.type_params.len() as u32,
            })
            .collect(),
    })
}

/// An error during lowering.
#[derive(Debug, Clone, PartialEq)]
pub struct LowerError {
    pub kind: LowerErrorKind,
    pub span: crate::lexer::Span,
}

/// Kinds of lowering errors.
#[derive(Debug, Clone, PartialEq)]
pub enum LowerErrorKind {
    /// A feature that the parser/typeck accept but the current lower stage
    /// cannot lower yet (e.g. pending U06 bytecode support).
    UnsupportedFeature { feature: &'static str },
    /// A global initializer with control flow (if/while/choose/block).
    ComplexGlobalInit,
    /// An indirect (function-value) call in a global initializer.
    IndirectCallInGlobalInit,
    /// An identifier resolved to no known slot/global/function.
    UndeclaredBinding { name: String },
    /// Negation or arithmetic on an incompatible type (typeck invariant broken).
    InvalidOperand { op: &'static str },
    /// 0.0.2 U06: a `ref` argument passed to a global initializer call.
    /// Global init has no frame to host a temp slot for global ref args.
    RefArgInGlobalInit { name: String },
    /// 0.0.2 U06: defensive: typeck rejects deref-assign of global boxes.
    /// This ensures lower stays total for malformed trees.
    GlobalBoxDerefAssign { name: String },
    /// 0.0.8 T06: a partial application with more than 255 arguments — the
    /// `PartialApply` operand is a `u8` and cannot hold the arity
    /// (defensive: typeck enforces `k < n` but sets no arity cap).
    PartialArityOverflow,
    /// 0.0.10 T06: a string interpolation lowers to `std.str.concat` calls,
    /// but the builtin is not registered in the function table.
    /// `LowerCtx::new` mirrors the whole builtin table into `func_ids`, so
    /// this is a compiler-invariant break (mirrors the `std.arr.push` idiom),
    /// not a complex global initializer.
    InterpConcatMissing,
}

impl LowerError {
    fn new(kind: LowerErrorKind, span: crate::lexer::Span) -> Self {
        LowerError { kind, span }
    }
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            LowerErrorKind::UnsupportedFeature { feature } => {
                write!(f, "unsupported feature: {feature}")
            }
            LowerErrorKind::ComplexGlobalInit => {
                write!(f, "global initializer must be a simple expression")
            }
            LowerErrorKind::IndirectCallInGlobalInit => {
                write!(f, "indirect calls are not supported in global initializers")
            }
            LowerErrorKind::UndeclaredBinding { name } => {
                write!(f, "undeclared binding: {name}")
            }
            LowerErrorKind::InvalidOperand { op } => {
                write!(f, "invalid operand for operator {op}")
            }
            LowerErrorKind::RefArgInGlobalInit { name } => {
                write!(
                    f,
                    "global initializer cannot take a `ref` argument ({name})"
                )
            }
            LowerErrorKind::GlobalBoxDerefAssign { name } => {
                write!(f, "cannot deref-assign a global box ({name})")
            }
            LowerErrorKind::PartialArityOverflow => {
                write!(
                    f,
                    "a partial application cannot take more than 255 arguments"
                )
            }
            LowerErrorKind::InterpConcatMissing => {
                write!(
                    f,
                    "string interpolation lowering failed: the `std.str.concat` builtin \
                     is not registered (a compiler invariant break, not a source error)"
                )
            }
        }
    }
}

impl std::error::Error for LowerError {}

// Builtin declarations live in `crate::typeck::builtins::BUILTINS` (single
// source of truth for names, arities and signatures); lower mirrors them
// into leading `MirFunc`s in `LowerCtx::new`.

/// Where a binding lives at runtime.
enum Location {
    Local(u16),
    Global(GlobalId),
}

struct LowerCtx {
    funcs: Vec<MirFunc>,
    globals: Vec<MirGlobal>,
    /// Function name → FuncId (function names are scope-unique in 0.0.1).
    func_ids: HashMap<String, FuncId>,
    /// BindingId → location for global variables.
    global_of_binding: HashMap<BindingId, GlobalId>,
    /// FuncId → parameter types (for `ref` argument detection in calls).
    /// Builtins have an empty vec (no Ref parameters).
    param_types: HashMap<FuncId, Vec<Type>>,
    /// Variadic builtins get one `MirFunc` per observed call arity: the
    /// `Call` instruction pops exactly `callee.params` operands, so the
    /// arity must be encoded in the callee's `params` field. Maps
    /// (name, argc) → FuncId; the base instance registered in `new` covers
    /// its own arity.
    builtin_arities: HashMap<(String, u16), FuncId>,
    /// Declaration payload skeletons per `EnumId` (`TypedEnumDef.payloads`).
    /// Pattern lowering reads these by `EnumId` rather than the `EnumInfo`
    /// embedded in a nested `Type::App`, which for recursive types can be a
    /// finite cycle back-edge placeholder with empty `payloads` (C-T06).
    enum_payloads: Vec<Vec<Vec<Type>>>,
}

impl LowerCtx {
    /// FuncId of a variadic builtin instance that takes exactly `argc`
    /// arguments, instantiating it on first use (U09 fix: the `Call`
    /// instruction pops `callee.params` operands, so a `print("a", b)` call
    /// must target an instance whose `params == 2` — the shared
    /// `params == 1` base instance left the extra argument on the stack and
    /// desynced every depth the verifier reasons about).
    fn variadic_builtin_fid(&mut self, name: &str, argc: u16) -> FuncId {
        if let Some(&fid) = self.builtin_arities.get(&(name.to_string(), argc)) {
            return fid;
        }
        let ret = find_builtin(name).map(|sig| sig.ret).unwrap_or(Type::Unit);
        let id = FuncId(self.funcs.len() as u32);
        self.funcs
            .push(stub_mir_func(id, name.to_string(), argc, true, ret));
        self.builtin_arities.insert((name.to_string(), argc), id);
        id
    }

    fn new(hir: &TypedHir) -> Self {
        let mut ctx = LowerCtx {
            funcs: Vec::new(),
            globals: Vec::new(),
            func_ids: HashMap::new(),
            global_of_binding: HashMap::new(),
            param_types: HashMap::new(),
            builtin_arities: HashMap::new(),
            enum_payloads: hir.enums.iter().map(|def| def.payloads.clone()).collect(),
        };
        // Builtin functions occupy leading FuncIds.
        for sig in crate::typeck::builtins::builtins() {
            let id = FuncId(ctx.funcs.len() as u32);
            // The base instance's `params` must equal the signature's
            // parameter count: the `Call` instruction pops `callee.params`
            // operands (U09). Variadic builtins grow extra instances lazily
            // per observed arity (see `variadic_builtin_fid`).
            let params: u16 = match &sig.param {
                crate::typeck::builtins::BuiltinParam::Fixed(p) => p.len() as u16,
                crate::typeck::builtins::BuiltinParam::Variadic(_) => 1,
                crate::typeck::builtins::BuiltinParam::Schematic { params, .. } => {
                    params.len() as u16
                }
            };
            ctx.func_ids.insert(sig.name.to_string(), id);
            ctx.param_types.insert(id, Vec::new()); // builtins have no Ref params
            ctx.funcs.push(stub_mir_func(
                id,
                sig.name.to_string(),
                params,
                true,
                sig.ret.clone(),
            ));
            // The base instance serves call sites of its own arity; other
            // arities (variadic only, in practice) instantiate lazily.
            ctx.builtin_arities
                .insert((sig.name.to_string(), params), id);
        }
        // Assign FuncIds to user functions in declaration order.
        for item in &hir.items {
            if let TypedHirItem::Decl(TypedDeclHir::Func(f)) = item {
                let id = FuncId(ctx.funcs.len() as u32);
                ctx.func_ids.insert(f.name.clone(), id);
                let param_tys: Vec<Type> = f.params.iter().map(|p| p.ty.clone()).collect();
                ctx.param_types.insert(id, param_tys);
                ctx.funcs.push(MirFunc {
                    func_id: id,
                    name: f.name.clone(),
                    params: f.params.len() as u16,
                    locals: 0, // filled after slot allocation
                    entry: BlockId(0),
                    blocks: Vec::new(),
                    is_builtin: false,
                    ret_type: f.ret_type.clone().unwrap_or(Type::Unit),
                });
            }
        }
        ctx
    }

    fn lower_globals(&mut self, items: &[TypedHirItem]) -> Result<(), LowerError> {
        for item in items {
            let (name, mutable, binding_id, init_expr) = match item {
                TypedHirItem::Decl(TypedDeclHir::Var(v)) => {
                    (v.name.clone(), true, v.binding_id, &v.init)
                }
                TypedHirItem::Decl(TypedDeclHir::Const(c)) => {
                    (c.name.clone(), false, c.binding_id, &c.init)
                }
                _ => continue,
            };
            let gid = GlobalId(self.globals.len() as u32);
            self.global_of_binding.insert(binding_id, gid);
            let mut init = Vec::new();
            lower_global_init(self, init_expr, &mut init)?;
            self.globals.push(MirGlobal {
                global_id: gid,
                name,
                mutable,
                ty: init_expr.ty(),
                init,
            });
        }
        Ok(())
    }

    /// Global slot for a global variable binding: by `BindingId` first, then
    /// by name for imported globals whose type-pass `BindingId` differs from
    /// the local pass's (0.0.3 V05 `loc` name-match rule).
    fn global_id_for(&self, binding_id: BindingId, name: &str) -> Option<GlobalId> {
        if let Some(&gid) = self.global_of_binding.get(&binding_id) {
            return Some(gid);
        }
        self.globals
            .iter()
            .find(|g| g.name == name)
            .map(|g| g.global_id)
    }

    /// Lower one function body into fresh MIR blocks and fill the already
    /// allocated `MirFunc` entry at `fid` (shared by top-level functions and
    /// synthesized closure functions). `fid` is an index that was appended
    /// to `self.funcs` before this call and `self.funcs` only ever grows
    /// (nested closures append after it), so direct indexing is invariant.
    fn lower_fn_body_into(
        &mut self,
        fid: FuncId,
        slots: SlotAlloc,
        is_async: bool,
        span: Span,
        lower_body: impl FnOnce(&mut FnBodyCx<'_>, &mut FnBuilder) -> Result<(), LowerError>,
    ) -> Result<(), LowerError> {
        let (locals, entry, blocks) = {
            let mut fb = FnBuilder::new();
            let mut bcx = FnBodyCx {
                lcx: &mut *self,
                slots,
                is_async,
                loop_edges: Vec::new(),
            };
            // 0.0.4 T05: an `async func`'s code begins with `AsyncStart`, the
            // call boundary that packages the frame's parameters into a
            // not-yet-started coroutine frame and returns the `Future` to the
            // caller. It must be the first instruction of the entry block so
            // the bytecode offset of the body entry is fixed (pc + 1); the
            // body that follows is driven by `Await` via `resume_frame`.
            if is_async {
                fb.emit(MirInstr::new(MirInstrKind::AsyncStart, span));
            }
            lower_body(&mut bcx, &mut fb)?;
            fb.end(Terminator::Return);
            let locals = bcx.slots.total();
            let (entry, blocks) = fb.finish();
            (locals, entry, blocks)
        };
        let func = &mut self.funcs[fid.0 as usize];
        func.locals = locals;
        func.entry = entry;
        func.blocks = blocks;
        Ok(())
    }

    /// Synthesize the top-level function for a closure expression (0.1.3
    /// C-T04, D1 desugar path as recorded in `PLAN.md` "D1 — As built (C-T04)").
    /// Its parameter list is the leading environment captures
    /// (`env_captures`, in capture order) followed by the closure's
    /// parameters; the closure's runtime representation is the existing
    /// `Value::Func` whose capture list carries the capture record and
    /// supplies those leading parameters at `CallValue` time, so no struct
    /// table entry or new opcode is needed.
    ///
    /// Only local and global variable captures appear in `env_captures` and
    /// are preloaded into closure slots `0..k`; function-name captures are
    /// deliberately absent so they resolve through the function table
    /// (`LoadFunc` / direct `Call`) in the body just like in any function.
    ///
    /// A placeholder `MirFunc` reserves the `FuncId` before lowering the body
    /// so nested closures push their own synthesized functions after this
    /// one without shifting indices; the body then replaces the placeholder.
    fn synthesize_closure_fn(
        &mut self,
        env_captures: &[&TypedCaptureHir],
        closure: &TypedExprHir,
    ) -> Result<FuncId, LowerError> {
        let TypedExprHir::Closure {
            params,
            body,
            ty,
            span,
            ..
        } = closure
        else {
            // Invariant: callers only pass `TypedExprHir::Closure` nodes.
            unreachable!("synthesize_closure_fn requires a Closure node");
        };
        let total_params = env_captures.len() + params.len();
        let params_u16 = u16::try_from(total_params).map_err(|_| {
            LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "closure with more than 65535 parameters (captures included)",
                },
                *span,
            )
        })?;
        // Invariant: `typeck_closure` always constructs the closure's `ty`
        // as `Type::Func(param_types, body_ty)` (`infer.rs`), so lowering
        // never substitutes a fallback type for a non-`Func` node.
        let Type::Func(_, ret) = ty else {
            unreachable!("typeck guarantees closure ty is Type::Func");
        };
        let ret_type = (**ret).clone();
        let id = FuncId(self.funcs.len() as u32);
        self.funcs.push(stub_mir_func(
            id,
            format!("__closure_{}", id.0),
            params_u16,
            false,
            ret_type,
        ));

        let slots = allocate_closure_slots(env_captures, params, body);
        // Closure bodies are synchronous function bodies; an enclosing
        // `async func` does not make the closure frame itself async.
        self.lower_fn_body_into(id, slots, false, *span, |bcx, fb| {
            bcx.lower_expr_into(fb, body)
        })?;
        Ok(id)
    }

    fn lower_funcs(&mut self, items: &[TypedHirItem]) -> Result<(), LowerError> {
        for item in items {
            let TypedHirItem::Decl(TypedDeclHir::Func(f)) = item else {
                continue;
            };
            let fid = self.func_ids[&f.name];
            let slots = allocate_slots(f);
            self.lower_fn_body_into(fid, slots, f.is_async, f.span, |bcx, fb| match &f.body {
                TypedFuncBodyHir::SingleExpr(e) => bcx.lower_expr_into(fb, e),
                TypedFuncBodyHir::Block(b) => bcx.lower_block(fb, b),
            })?;
        }
        Ok(())
    }
}

/// Build the placeholder `MirFunc` shared by builtin stubs and reserved
/// closure `FuncId` slots before their bodies are lowered. A builtin stub's
/// body is just `Unit` then return (`locals >= params` per U09); a closure
/// placeholder's body is replaced by `lower_fn_body_into` before emission.
/// Stub bodies use `Span::SYNTHETIC` so the encoder skips them in `span_map`.
fn stub_mir_func(
    id: FuncId,
    name: String,
    params: u16,
    is_builtin: bool,
    ret_type: Type,
) -> MirFunc {
    MirFunc {
        func_id: id,
        name,
        params,
        locals: params.max(1),
        entry: BlockId(0),
        blocks: vec![MirBlock {
            id: BlockId(0),
            instrs: vec![MirInstr::new(MirInstrKind::Unit, Span::SYNTHETIC)],
            terminator: Terminator::Return,
        }],
        is_builtin,
        ret_type,
    }
}

/// Variable captures stored in a closure's `Value::Func` env list, in capture
/// order: local variable captures (which hold a slot in `slots`) and global
/// variable captures. Function/builtin-name captures own neither and are
/// called directly through the function table in the synthesized body.
fn closure_env_captures<'c>(
    lcx: &LowerCtx,
    slots: &SlotAlloc,
    captures: &'c [TypedCaptureHir],
) -> Vec<&'c TypedCaptureHir> {
    captures
        .iter()
        .filter(|cap| {
            slots.get(cap.binding_id).is_some()
                || lcx.global_id_for(cap.binding_id, &cap.name).is_some()
        })
        .collect()
}

/// Emit `LoadFunc fid`, each env capture's initial value, and `PartialApply k`
/// (omitted for `k == 0` so non-capturing closures emit a bare `LoadFunc`).
/// Local Copy captures load by value and owned local captures move; global
/// captures snapshot at creation time (`LoadGlobal` for Copy, `CloneGlobal`
/// deep-copy for non-Copy). Shared by function-body and global-init closures.
fn closure_value_instrs(
    lcx: &LowerCtx,
    slots: &SlotAlloc,
    fid: FuncId,
    env_captures: &[&TypedCaptureHir],
    span: Span,
) -> Result<Vec<MirInstr>, LowerError> {
    let mut out = Vec::with_capacity(env_captures.len() + 2);
    out.push(MirInstr::new(MirInstrKind::LoadFunc(fid), span));
    for cap in env_captures {
        let kind = if let Some(slot) = slots.get(cap.binding_id) {
            if cap.copy || cap.ty.is_copy() {
                MirInstrKind::LoadLocal(slot)
            } else {
                MirInstrKind::MoveLocal(slot)
            }
        } else if let Some(gid) = lcx.global_id_for(cap.binding_id, &cap.name) {
            if cap.ty.is_copy() {
                MirInstrKind::LoadGlobal(gid.0 as u16)
            } else {
                MirInstrKind::CloneGlobal(gid.0 as u16)
            }
        } else {
            // Invariant: `closure_env_captures` only admits captures with a
            // local slot or global entry, and emitting these instructions
            // does not mutate either table.
            unreachable!("env capture must resolve to a local slot or global entry");
        };
        out.push(MirInstr::new(kind, span));
    }
    if !env_captures.is_empty() {
        out.push(partial_apply_instr(env_captures.len(), span)?);
    }
    Ok(out)
}

/// Build the `PartialApply k` instruction (0.0.8 T06, D13). The operand is
/// a `u8`; a `k` that cannot fit is a lowering error rather than a silent
/// truncation to a wrong arity (typeck enforces `k < n` but sets no arity
/// cap). Shared by the function-body path (`lower_partial_call`) and the
/// flat global-init path.
fn partial_apply_instr(k: usize, span: Span) -> Result<MirInstr, LowerError> {
    let k =
        u8::try_from(k).map_err(|_| LowerError::new(LowerErrorKind::PartialArityOverflow, span))?;
    Ok(MirInstr::new(MirInstrKind::PartialApply(k), span))
}

/// Emit the `k` captured arguments plus the terminating `PartialApply k`
/// instruction (0.0.8 T06). Shared by the function-body path
/// (`lower_partial_call`, which lowers each argument through
/// `lower_expr_into`) and the flat global-init path (which lowers each
/// argument through `lower_global_init`): the callee value must already be
/// on the stack, and each site supplies its own argument emitter.
fn emit_partial_capture_args(
    args: &[TypedExprHir],
    span: Span,
    mut emit_arg: impl FnMut(&TypedExprHir) -> Result<(), LowerError>,
) -> Result<MirInstr, LowerError> {
    for arg in args {
        emit_arg(arg)?;
    }
    partial_apply_instr(args.len(), span)
}

/// Lower a global initializer to a flat instruction list.
///
/// Control-flow-bearing initializers are rejected: 0.0.1 requires global
/// initializers to be "simple" (literals, arithmetic, calls, identifiers).
fn lower_global_init(
    lcx: &mut LowerCtx,
    expr: &TypedExprHir,
    out: &mut Vec<MirInstr>,
) -> Result<(), LowerError> {
    match expr {
        TypedExprHir::Int(v, _) => out.push(MirInstr::new(MirInstrKind::ConstInt(*v), expr.span())),
        TypedExprHir::Float(v, _) => {
            out.push(MirInstr::new(MirInstrKind::ConstFloat(*v), expr.span()))
        }
        TypedExprHir::Str(v, _) => out.push(MirInstr::new(
            MirInstrKind::ConstStr(v.clone()),
            expr.span(),
        )),
        TypedExprHir::Bool(true, _) => out.push(MirInstr::new(MirInstrKind::True, expr.span())),
        TypedExprHir::Bool(false, _) => out.push(MirInstr::new(MirInstrKind::False, expr.span())),
        TypedExprHir::Ident {
            name, binding_id, ..
        } => {
            if let Some(&gid) = lcx.global_of_binding.get(binding_id) {
                out.push(MirInstr::new(
                    MirInstrKind::LoadGlobal(gid.0 as u16),
                    expr.span(),
                ));
            } else if let Some(&fid) = lcx.func_ids.get(name) {
                out.push(MirInstr::new(MirInstrKind::LoadFunc(fid), expr.span()));
            } else {
                return Err(LowerError::new(
                    LowerErrorKind::UndeclaredBinding { name: name.clone() },
                    expr.span(),
                ));
            }
        }
        TypedExprHir::Neg(e) => {
            lower_global_init(lcx, e, out)?;
            match e.ty() {
                Type::Int => out.push(MirInstr::new(MirInstrKind::NegI, expr.span())),
                Type::Float => out.push(MirInstr::new(MirInstrKind::NegF, expr.span())),
                _ => {
                    return Err(LowerError::new(
                        LowerErrorKind::InvalidOperand { op: "neg" },
                        e.span(),
                    ));
                }
            }
        }
        TypedExprHir::Not(e) => {
            lower_global_init(lcx, e, out)?;
            out.push(MirInstr::new(MirInstrKind::Not, expr.span()));
        }
        TypedExprHir::Add(l, r)
        | TypedExprHir::Sub(l, r)
        | TypedExprHir::Mul(l, r)
        | TypedExprHir::Div(l, r)
        | TypedExprHir::Mod(l, r) => {
            lower_global_init(lcx, l, out)?;
            lower_global_init(lcx, r, out)?;
            let is_int = matches!(l.ty(), Type::Int);
            let op = match expr {
                TypedExprHir::Add(..) => {
                    if is_int {
                        MirInstrKind::IAdd
                    } else {
                        MirInstrKind::FAdd
                    }
                }
                TypedExprHir::Sub(..) => {
                    if is_int {
                        MirInstrKind::ISub
                    } else {
                        MirInstrKind::FSub
                    }
                }
                TypedExprHir::Mul(..) => {
                    if is_int {
                        MirInstrKind::IMul
                    } else {
                        MirInstrKind::FMul
                    }
                }
                TypedExprHir::Div(..) => {
                    if is_int {
                        MirInstrKind::IDiv
                    } else {
                        MirInstrKind::FDiv
                    }
                }
                _ => {
                    if matches!(l.ty(), Type::Int) && matches!(r.ty(), Type::Int) {
                        MirInstrKind::IMod
                    } else {
                        return Err(LowerError::new(
                            LowerErrorKind::InvalidOperand { op: "mod" },
                            expr.span(),
                        ));
                    }
                }
            };
            out.push(MirInstr::new(op, expr.span()));
        }
        TypedExprHir::Eq(l, r)
        | TypedExprHir::Ne(l, r)
        | TypedExprHir::Lt(l, r)
        | TypedExprHir::Gt(l, r)
        | TypedExprHir::Le(l, r)
        | TypedExprHir::Ge(l, r) => {
            lower_global_init(lcx, l, out)?;
            lower_global_init(lcx, r, out)?;
            out.push(MirInstr::new(
                match expr {
                    TypedExprHir::Eq(..) => MirInstrKind::Eq,
                    TypedExprHir::Ne(..) => MirInstrKind::Ne,
                    TypedExprHir::Lt(..) => MirInstrKind::Lt,
                    TypedExprHir::Gt(..) => MirInstrKind::Gt,
                    TypedExprHir::Le(..) => MirInstrKind::Le,
                    _ => MirInstrKind::Ge,
                },
                expr.span(),
            ));
        }
        // 0.0.8 T06: a partial application in a global initializer — the
        // same generic captured-function sequence as in function bodies
        // (D13, see `lower_partial_call` for the D8/D9 rationale), on the
        // flat global-init path. Direct callees only (the flat path has
        // no frame to evaluate a callee expression in); the builtin
        // lowering table is not consulted (D8).
        TypedExprHir::Call {
            partial: Some(_),
            callee,
            args,
            ..
        } => match callee.as_ref() {
            TypedExprHir::Ident { name, .. } if let Some(&fid) = lcx.func_ids.get(name) => {
                out.push(MirInstr::new(MirInstrKind::LoadFunc(fid), expr.span()));
                let instr = emit_partial_capture_args(args, expr.span(), |a| {
                    lower_global_init(lcx, a, out)
                })?;
                out.push(instr);
            }
            _ => {
                return Err(LowerError::new(
                    LowerErrorKind::IndirectCallInGlobalInit,
                    expr.span(),
                ));
            }
        },
        TypedExprHir::Call { callee, args, .. } => match callee.as_ref() {
            TypedExprHir::Ident { name, .. } if lcx.func_ids.contains_key(name) => {
                // 0.0.2 U06: check for Ref arguments in global init calls.
                let fid = lcx.func_ids[name];
                if let Some(param_tys) = lcx.param_types.get(&fid) {
                    for (i, arg) in args.iter().enumerate() {
                        if param_tys.get(i).is_some_and(|t| matches!(t, Type::Ref(_))) {
                            return Err(LowerError::new(
                                LowerErrorKind::RefArgInGlobalInit { name: name.clone() },
                                arg.span(),
                            ));
                        }
                    }
                }
                for a in args {
                    lower_global_init(lcx, a, out)?;
                }
                out.push(MirInstr::new(MirInstrKind::Call(fid), expr.span()));
            }
            _ => {
                return Err(LowerError::new(
                    LowerErrorKind::IndirectCallInGlobalInit,
                    expr.span(),
                ));
            }
        },
        // 0.0.2 U13: scalar → string in a global initializer.
        TypedExprHir::Cast(inner, _) => {
            lower_global_init(lcx, inner, out)?;
            out.push(MirInstr::new(MirInstrKind::ToStr, expr.span()));
        }
        // 0.0.2 U06: `box e` in a global initializer.
        TypedExprHir::Box(inner, span) => {
            lower_global_init(lcx, inner, out)?;
            out.push(MirInstr::new(MirInstrKind::AllocBox, *span));
        }
        // 0.0.3 V02: struct literal in a global initializer. Global init
        // has no frame, so there are no temp slots for the reorder — only
        // declaration-ordered initializers can be lowered here; anything
        // else stays a `ComplexGlobalInit`.
        TypedExprHir::StructLit {
            struct_id,
            inits,
            span,
            ..
        } => {
            let in_decl_order = inits_in_decl_order(inits);
            if !in_decl_order {
                return Err(LowerError::new(LowerErrorKind::ComplexGlobalInit, *span));
            }
            for (_, init) in inits {
                lower_global_init(lcx, init, out)?;
            }
            out.push(MirInstr::new(
                MirInstrKind::StructNew(struct_id.0 as u16),
                *span,
            ));
        }
        // 0.0.3 V03: array literal in a global initializer. Elements
        // evaluate in source order (always the declaration order for
        // arrays), so no reorder is needed — unlike struct literals, any
        // element shapes that `lower_global_init` accepts compose here.
        TypedExprHir::ArrayLit { elems, span, .. } => {
            let n = arr_len_u16(elems.len(), *span)?;
            for e in elems {
                lower_global_init(lcx, e, out)?;
            }
            out.push(MirInstr::new(MirInstrKind::ArrNew(n), *span));
        }
        TypedExprHir::MapLit { pairs, span, .. } => {
            let n = arr_len_u16(pairs.len(), *span)?;
            for (k, v) in pairs {
                lower_global_init(lcx, k, out)?;
                lower_global_init(lcx, v, out)?;
            }
            out.push(MirInstr::new(MirInstrKind::NewMap(n), *span));
        }
        // 0.1.0 board A (A-T10): a tuple literal is flat (elements in
        // source order), so it lowers on the global-init path exactly as it
        // does in a function body.
        TypedExprHir::TupleLit { elems, span, .. } => {
            let n = tuple_len_u16(elems.len(), *span)?;
            for e in elems {
                lower_global_init(lcx, e, out)?;
            }
            out.push(MirInstr::new(MirInstrKind::TupleNew(n), *span));
        }
        // 0.1.3 C-T04: a global-initializer closure has no enclosing local
        // frame, so its variable captures can only be globals; snapshot them
        // into env at init just like local-frame global captures. Bare
        // function captures emit a plain `LoadFunc` with no env.
        TypedExprHir::Closure { captures, .. } => {
            let empty_slots = SlotAlloc::default();
            let env_captures = closure_env_captures(lcx, &empty_slots, captures);
            let fid = lcx.synthesize_closure_fn(&env_captures, expr)?;
            out.extend(closure_value_instrs(
                lcx,
                &empty_slots,
                fid,
                &env_captures,
                expr.span(),
            )?);
        }
        _ => {
            return Err(LowerError::new(
                LowerErrorKind::ComplexGlobalInit,
                expr.span(),
            ));
        }
    }
    Ok(())
}

/// Whether a struct literal's initializers are already in declaration
/// order: typeck pairs each initializer with its declaration index, so
/// declaration order means the indices are `0..n` in sequence.
fn inits_in_decl_order(inits: &[(u16, TypedExprHir)]) -> bool {
    inits
        .iter()
        .enumerate()
        .all(|(i, (idx, _))| *idx == i as u16)
}

/// Fit an array literal's element count into the `ArrNew` u16 operand.
fn arr_len_u16(n: usize, span: Span) -> Result<u16, LowerError> {
    u16::try_from(n).map_err(|_| {
        LowerError::new(
            LowerErrorKind::UnsupportedFeature {
                feature: "array literal with more than 65535 elements",
            },
            span,
        )
    })
}

/// Fit a tuple literal's element count into the `TupleNew` u16 operand. Kept
/// separate from `arr_len_u16` so the overflow message names the construct it
/// rejected — the same wording `tuple_index_u16` below uses.
fn tuple_len_u16(n: usize, span: Span) -> Result<u16, LowerError> {
    u16::try_from(n).map_err(|_| {
        LowerError::new(
            LowerErrorKind::UnsupportedFeature {
                feature: "tuple literal with more than 65535 elements",
            },
            span,
        )
    })
}

/// Fit a tuple element index into the `TuplePayload` u16 operand. `TupleNew`
/// already caps a *literal's* arity, but a tuple type can also arrive from a
/// parameter annotation, so the pattern-attempt index is checked here too.
fn tuple_index_u16(i: usize, span: Span) -> Result<u16, LowerError> {
    u16::try_from(i).map_err(|_| {
        LowerError::new(
            LowerErrorKind::UnsupportedFeature {
                feature: "tuple arity with more than 65535 elements",
            },
            span,
        )
    })
}

/// Source span of a `choose` arm: the pattern's span when it has one,
/// otherwise the arm body's (only `TypedPatternHir::Error` carries none,
/// and that only appears in error-recovery trees).
fn choose_arm_span(arm: &TypedChooseArmHir) -> Span {
    match &arm.pattern {
        TypedPatternHir::Error => arm.body.span,
        p => p.span(),
    }
}

/// Return the `Dup` or `DupDeep` instruction kind for a value of type `ty`.
fn dup_kind(ty: &Type) -> MirInstrKind {
    if ty.is_owned() {
        MirInstrKind::DupDeep
    } else {
        MirInstrKind::Dup
    }
}

/// Concrete payload type of enum `variant_index`, payload `payload_index`,
/// for a scrutinee of type `scrutinee_ty` (substituting type parameters for
/// `Type::App`).
///
/// # Panics
/// Panics when `scrutinee_ty` is not the enum type the pattern was checked
/// against, or the indices are out of range — typeck guarantees a
/// well-formed, arity-checked pattern tree, so either is a compiler bug and
/// must not be papered over with a wrong-type lowering.
fn enum_payload_ty(
    enum_payloads: &[Vec<Vec<Type>>],
    scrutinee_ty: &Type,
    variant_index: u32,
    payload_index: usize,
) -> Type {
    let (enum_id, args): (EnumId, &[Type]) = match scrutinee_ty {
        Type::Enum(info) => (info.id, &[]),
        Type::App(info, args) => (info.id, args.as_slice()),
        _ => unreachable!("enum pattern lowering only runs on a typeck-approved enum scrutinee"),
    };
    let skel = enum_payloads
        .get(enum_id.0 as usize)
        .and_then(|v| v.get(variant_index as usize))
        .and_then(|v| v.get(payload_index))
        .unwrap_or_else(|| unreachable!("pattern payload indices are arity-checked by typeck"));
    crate::typeck::typed_hir::substitute_params(skel, args)
}

/// Concrete element type of a tuple subject at `index`.
///
/// # Panics
/// Panics when `ty` is not a tuple or the index is out of range — typeck
/// arity-checks every tuple pattern before lower sees it, so either is a
/// compiler bug and must not be papered over with a wrong-type lowering.
fn tuple_element_ty(ty: &Type, index: usize) -> Type {
    match ty {
        Type::Tuple(elems) => elems
            .get(index)
            .cloned()
            .unwrap_or_else(|| unreachable!("tuple pattern indices are arity-checked by typeck")),
        _ => unreachable!("tuple pattern lowering only runs on a typeck-approved tuple subject"),
    }
}

/// Concrete Ok/Err payload type of a `Result<T, E>` scrutinee.
///
/// # Panics
/// Panics when `scrutinee_ty` is not a `Result` — the choose dispatch sends
/// only `Result` scrutinees to the `Ok`/`Err` lowering paths, so anything
/// else is a compiler bug.
fn result_payload_ty(scrutinee_ty: &Type, ctor: ResultCtor) -> Type {
    match scrutinee_ty {
        Type::Result(t, e) => match ctor {
            ResultCtor::Ok => (**t).clone(),
            ResultCtor::Err => (**e).clone(),
        },
        _ => {
            unreachable!("Ok/Err pattern lowering only runs on a typeck-approved Result scrutinee")
        }
    }
}

/// Strip type guards (D7: compile-time only) to reach the underlying pattern.
fn strip_type_guard(pat: &TypedPatternHir) -> &TypedPatternHir {
    let mut cur = pat;
    while let TypedPatternHir::TypeGuard { pattern, .. } = cur {
        cur = pattern;
    }
    cur
}

/// Validate that every name of a destructuring *assignment* pattern (D33)
/// already owns a local slot (0.1.0 board A, A-T12).
///
/// The resolver classified the whole pattern with `find_assign_target`, so
/// each `BindingId` here is an existing local (variable or parameter) that a
/// plain `x = e` first declared — never a global and never a function. The
/// check exists because the shared store path
/// (`lower_subpattern_match`'s `Ident` arm) calls the idempotent
/// `SlotAlloc::slot_for`: a violated invariant would allocate a fresh slot
/// and silently swallow the write instead of failing.
fn check_destructure_targets(slots: &SlotAlloc, pat: &TypedPatternHir) -> Result<(), LowerError> {
    match strip_type_guard(pat) {
        TypedPatternHir::Ident {
            name,
            binding_id,
            span,
            ..
        } => {
            if slots.get(*binding_id).is_some() {
                Ok(())
            } else {
                Err(LowerError::new(
                    LowerErrorKind::UndeclaredBinding { name: name.clone() },
                    *span,
                ))
            }
        }
        // The only shapes an assignment pattern can nest through (typeck's
        // refutability gate admits ident / tuple / or-pattern leaves).
        TypedPatternHir::Tuple(elems, _) => {
            for e in elems {
                check_destructure_targets(slots, e)?;
            }
            Ok(())
        }
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                check_destructure_targets(slots, alt)?;
            }
            Ok(())
        }
        // Refutable shapes never reach a destructuring statement
        // (`NonExhaustiveDestructure`), so there is no target to check.
        _ => Ok(()),
    }
}

/// A flattened choose alternative (0.0.7 T06): one match path, possibly
/// expanded from an or-pattern arm. `arm_index` is the alternative's owning
/// arm's position in `arms` (body blocks are shared per arm).
struct Alt<'a> {
    pat: &'a TypedPatternHir,
    guard: Option<&'a TypedExprHir>,
    arm_index: usize,
}

/// Scrutinee context for the enum `choose` lowering helpers: the parked
/// value's type, its source span, and the copy instruction its type needs.
struct EnumScr<'a> {
    ty: &'a Type,
    span: Span,
    dup: MirInstrKind,
}

/// Failure edge threaded through recursive sub-pattern matching (0.0.7 T06):
/// where control goes on a mismatch and how many re-parked values sit above
/// the caller's base and must be cleaned before jumping there.
struct FailEdge {
    on_fail: BlockId,
    extra_below: u32,
}

/// One attempt of a Result `choose` chain (0.0.9 T02): an arm's pattern,
/// guard and body. Top-level or-pattern arms expand into one attempt per
/// alternative sharing the arm's guard and body — typeck has already unified
/// the alternatives' binding ids onto the first alternative's (D6), so every
/// attempt stores the same slot.
struct ResultAttempt<'a> {
    pattern: &'a TypedPatternHir,
    guard: Option<&'a TypedExprHir>,
    body: &'a TypedBlockHir,
}

/// Route one attempt into its constructor's chain: `Ok` arms join the ok
/// chain, `Err` arms the err chain — shared by plain ctor arms and by each
/// alternative of an or-arm (0.0.9 T02).
fn push_attempt_by_ctor<'a>(
    ctor: ResultCtor,
    attempt: ResultAttempt<'a>,
    ok_arms: &mut Vec<ResultAttempt<'a>>,
    err_arms: &mut Vec<ResultAttempt<'a>>,
) {
    if matches!(ctor, ResultCtor::Ok) {
        ok_arms.push(attempt);
    } else {
        err_arms.push(attempt);
    }
}

/// Where a Result chain's tail goes: `merge` is the choose's result block;
/// `fallback` is the shared `otherwise` body block (0.0.9 T02/D2) when the
/// choose has one — the tail pops the parked payload and jumps there instead
/// of yielding a defensive unit.
struct ResultChainTail {
    merge: BlockId,
    fallback: Option<BlockId>,
}

/// Emit the failure-cleanup block a mismatched subject copy jumps to: pop
/// the subject copy, pop the caller's `extra_below` re-parked values, then
/// jump to `fail.on_fail`. Returns the block id (the caller resolves its
/// conditional jump to it, or fallthrough lands on it directly).
fn fail_cleanup_block(fb: &mut FnBuilder, span: Span, fail: &FailEdge) -> BlockId {
    let fblk = fb.new_block();
    fb.start(fblk);
    fb.emit(MirInstr::new(MirInstrKind::Pop, span));
    pop_parked(fb, fail.extra_below, span);
    fb.jump(fail.on_fail);
    fblk
}

/// Pop `n` re-parked values (failure cleanup — see [`FailEdge`]).
fn pop_parked(fb: &mut FnBuilder, n: u32, span: Span) {
    for _ in 0..n {
        fb.emit(MirInstr::new(MirInstrKind::Pop, span));
    }
}

/// Shared shape of a leaf sub-pattern test (literal equality, enum variant
/// discriminant): `test` emits the subject copy plus the comparison and
/// returns its pending conditional jump; the helper then lays out the
/// matched continuation and the failure-cleanup block so the conditional's
/// untaken edge falls through into the matched block and the taken edge
/// lands on cleanup. On return, the current block is the continuation.
fn emit_leaf_test(
    fb: &mut FnBuilder,
    span: Span,
    fail: &FailEdge,
    test: impl FnOnce(&mut FnBuilder) -> Result<BlockId, LowerError>,
) -> Result<(), LowerError> {
    fb.spill_for_fallthrough();
    let fail_jmp = test(fb)?;
    // match falls through: the jump pops the bool, the Pop consumes the subject
    let matched = fb.new_block();
    fb.start(matched);
    fb.emit(MirInstr::new(MirInstrKind::Pop, span));
    let cont = fb.new_block();
    fb.jump(cont);
    let fblk = fail_cleanup_block(fb, span, fail);
    fb.resolve(fail_jmp, fblk);
    fb.start(cont);
    Ok(())
}

/// Start the block every pending failure jump of the generic choose chain
/// resolves to (the next alternative's test point). A no-op when `pending`
/// is empty: the previous block already ended in an explicit jump, so the
/// current block stays the continuation point.
fn start_pending_block(fb: &mut FnBuilder, pending: &mut Vec<BlockId>) {
    if pending.is_empty() {
        return;
    }
    let next = fb.new_block();
    fb.start(next);
    for cond_block in pending.drain(..) {
        fb.resolve(cond_block, next);
    }
}

/// Shape of a `for` iterable, decided once before the desugar.
///
/// The closed set `{ [T], Range }` is a typeck invariant (DESIGN.md D4);
/// any other type reaching lowering is a defensive `UnsupportedFeature`.
enum IterKind {
    /// `[T]`: index-driven iteration, element `i` read as a copy.
    Array,
    /// `Range`: plain integer loop from start to end.
    Range,
}

impl IterKind {
    /// Classify the iterable expression's type.
    fn of(iterable: &TypedExprHir) -> Option<IterKind> {
        match iterable.ty() {
            Type::Array(_) => Some(IterKind::Array),
            Type::Range => Some(IterKind::Range),
            _ => None,
        }
    }
}

/// Which `std.collection.iter` helper an inline call lowers to (0.0.3 V07).
///
/// Each maps to a compiler-generated loop; the schema (which argument is
/// the function, whether an array accumulator is produced) differs per
/// helper, so the lowering is not one template but four small ones sharing
/// the loop skeleton.
///
/// `zip` is deliberately absent: 0.0.3 has no tuples, so an eager pair has
/// no representation (the V07 ticket's review note, PLAN D8/§6.5).
enum InlineIterKind {
    /// `map(xs, f)`: `[U]` built by pushing `f(elem)` for each elem.
    Map,
    /// `filter(xs, pred)`: `[T]` built by pushing elems where `pred` is true.
    Filter,
    /// `foldl(xs, init, f)`: a single accumulator (`f(acc, elem)` each
    /// step). 0.0.6 T07: renamed from `fold` (D5/D6 — direction-explicit,
    /// no alias).
    Fold,
    /// `foldr(xs, init, f)`: a single accumulator walking the array
    /// **backward** by index (`f(elem, acc)` each step — the T/A argument
    /// order is reversed relative to `foldl`, D5). No reverse copy: the
    /// loop index counts down.
    FoldR,
    /// `take(xs, n)`: the first `min(n, len(xs))` elems, unchanged.
    Take,
}

impl InlineIterKind {
    /// Classify an inline-lowered helper by its qualified builtin name.
    fn of(name: &str) -> Option<InlineIterKind> {
        match name {
            // 0.1.3 C-T07 (D7): std.arr higher-order helpers share the
            // std.collection.iter inline loop templates.
            "std.arr.map" | "std.collection.iter.map" => Some(Self::Map),
            "std.arr.filter" | "std.collection.iter.filter" => Some(Self::Filter),
            // 0.0.6 T07 (D5/D6): `fold` is now `foldl`, and `foldr` joins.
            "std.arr.foldl" | "std.collection.iter.foldl" => Some(Self::Fold),
            "std.arr.foldr" | "std.collection.iter.foldr" => Some(Self::FoldR),
            "std.collection.iter.take" => Some(Self::Take),
            _ => None,
        }
    }

    /// Is the function-valued argument the last (index `args.len() - 1`)?
    ///
    /// `map`/`filter` take it second, `foldl`/`foldr` take it third
    /// (`init` second); `take` has no function argument.
    fn fn_arg_index(&self) -> Option<usize> {
        match self {
            Self::Map | Self::Filter => Some(1),
            Self::Fold | Self::FoldR => Some(2),
            Self::Take => None,
        }
    }

    /// 0.0.6 T07: is this a fold (single accumulator, no output array)?
    fn is_fold(&self) -> bool {
        matches!(self, Self::Fold | Self::FoldR)
    }

    /// 0.0.6 T07 review: the backward-fold predicate, sibling of `is_fold`.
    fn is_foldr(&self) -> bool {
        matches!(self, Self::FoldR)
    }
}

/// Active jump edges of the innermost enclosing loop (0.0.9 T04, D6).
///
/// `break` exits the loop, `continue` jumps to its next-iteration edge.
/// Both target blocks are created **after** the body is lowered — the head's
/// conditional fallthrough must land on the physically-next block (the body,
/// cfg.rs §6.3), so nothing may be created between head and body. The jumps
/// are therefore deferred: `lower_block` records each jumping block via
/// `jump_later`, and the loop lowering `resolve`s them once the target
/// blocks exist (the `lower_if` `branch_jumps` mechanism).
#[derive(Default)]
struct LoopEdges {
    /// Blocks terminated with a pending `Jump` on `break`, resolved to the
    /// loop's exit block.
    breaks: Vec<BlockId>,
    /// Blocks terminated with a pending `Jump` on `continue`, resolved to
    /// the next-iteration edge (a `while`'s condition head; a `for`'s
    /// index-advance block).
    continues: Vec<BlockId>,
}

impl LoopEdges {
    /// Resolve the deferred edge jumps once the loop's target blocks exist
    /// (0.0.9 T04): every recorded `break` lands on `exit`; every `continue`
    /// on `next_iter` (a `while`'s condition head; a `for`'s index-advance
    /// block). `next_iter` is `None` only when no `continue` was recorded —
    /// a `for` without one keeps the inline increment, so no advance block
    /// exists to resolve to.
    fn resolve(self, fb: &mut FnBuilder, exit: BlockId, next_iter: Option<BlockId>) {
        for b in self.breaks {
            fb.resolve(b, exit);
        }
        debug_assert!(
            next_iter.is_some() || self.continues.is_empty(),
            "a recorded `continue` implies an advance block to resolve to"
        );
        if let Some(target) = next_iter {
            for c in self.continues {
                fb.resolve(c, target);
            }
        }
    }
}

/// Per-function lowering context.
struct FnBodyCx<'a> {
    lcx: &'a mut LowerCtx,
    slots: SlotAlloc,
    /// Whether the enclosing function is `async` (0.0.4 T06): suspend-source
    /// builtins (`std.io.sleep` / `std.async.yield_now`) lower to a trailing
    /// `Suspend` only inside an async body; in a sync body they are no-ops.
    is_async: bool,
    /// Stack of active loop edges (0.0.9 T04): each `while`/`for` pushes its
    /// edges before lowering its body and pops them after, so `break`/
    /// `continue` bind to the innermost loop. Typeck clears its loop depth at
    /// `choose` arms and nested function declarations (D4's lexical
    /// containment rule), so no boundary crossing ever reaches lower — a
    /// failed body lowering aborts the whole compile (`?`), so the popped
    /// state cannot leak into a later function.
    loop_edges: Vec<LoopEdges>,
}

impl<'a> FnBodyCx<'a> {
    /// Resolve where a binding lives. Function bindings are never dereferenced
    /// directly — they are treated specially (LoadFunc / direct Call).
    fn loc(
        &self,
        binding_id: BindingId,
        name: &str,
        span: crate::lexer::Span,
    ) -> Result<Location, LowerError> {
        if let Some(slot) = self.slots.get(binding_id) {
            Ok(Location::Local(slot))
        } else if let Some(gid) = self.lcx.global_id_for(binding_id, name) {
            Ok(Location::Global(gid))
        } else {
            Err(LowerError::new(
                LowerErrorKind::UndeclaredBinding {
                    name: name.to_string(),
                },
                span,
            ))
        }
    }

    /// A binding is a *function* binding iff it owns neither a local slot
    /// nor a global entry (params/vars/consts/patterns have slots; only
    /// top-level functions live elsewhere).
    fn is_function_binding(&self, binding_id: BindingId, name: &str) -> bool {
        self.slots.get(binding_id).is_none() && self.lcx.global_id_for(binding_id, name).is_none()
    }

    /// Allocate a fresh temporary slot for global ref arguments.
    fn fresh_temp(&mut self) -> u16 {
        self.slots.fresh()
    }

    /// Lower a block (statements then tail expression).
    ///
    /// On exit the block's value (tail expr, or `Unit`) is on the stack.
    fn lower_block(&mut self, fb: &mut FnBuilder, block: &TypedBlockHir) -> Result<(), LowerError> {
        let n = block.stmts.len();
        for (i, stmt) in block.stmts.iter().enumerate() {
            match stmt {
                TypedStmtHir::Decl(TypedDeclHir::Var(v)) => {
                    self.slots.slot_for(v.binding_id);
                    self.lower_expr_into(fb, &v.init)?;
                    // Invariant: slot_for above just allocated it.
                    let slot = self.slots.get(v.binding_id).expect("slot just allocated");
                    fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), v.span));
                }
                TypedStmtHir::Decl(TypedDeclHir::Const(c)) => {
                    self.slots.slot_for(c.binding_id);
                    self.lower_expr_into(fb, &c.init)?;
                    // Invariant: slot_for above just allocated it.
                    let slot = self.slots.get(c.binding_id).expect("slot just allocated");
                    fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), c.span));
                }
                TypedStmtHir::Decl(TypedDeclHir::Func(_)) => {
                    // Functions are hoisted; nothing emitted inline.
                }
                TypedStmtHir::Expr(e, has_semi) => {
                    self.lower_expr_into(fb, e)?;
                    // A statement's value is discarded, except when it is the
                    // block's tail (the last statement with no tail
                    // expression) — that value is the block's result.
                    // `MapIndexAssign` is statement-only (D15 rule 2) and its
                    // lowering leaves the stack at its pre-write depth, so it
                    // is an ordinary expression here.
                    if *has_semi || !(i + 1 == n && block.tail_expr.is_none()) {
                        fb.emit(MirInstr::new(MirInstrKind::Pop, e.span()));
                    }
                }
                // 0.0.9 T04 (D4/D6): both keyword statements defer a jump on
                // the innermost loop's edges and open the dead continuation
                // block (see `lower_loop_jump`).
                TypedStmtHir::Break(_) => self.lower_loop_jump(fb, false),
                TypedStmtHir::Continue(_) => self.lower_loop_jump(fb, true),
                // 0.1.0 board A (A-T12, D6/D11/D33): a destructuring
                // statement evaluates the value once into a temp slot (so
                // `(a, b) = (b, a);` reads the outer names before anything is
                // written), then reads one top-level position per `TupleGet`
                // (`LoadLocal tmp; Const i; TupleGet`) and hands the element
                // to the shared sub-pattern machinery
                // (`lower_subpattern_match`): a nested tuple recurses through
                // the same attempt discipline, a nested or-pattern tries its
                // alternatives in order, and an identifier stores the element
                // with one `StoreLocal`. D6's Copy-vs-owned split is
                // `TupleGet`'s runtime copy-out, per position. (Typeck's
                // `NonExhaustiveDestructure` gate admits only irrefutable
                // positions — an identifier, a nested tuple of them, or an
                // or-pattern of irrefutable alternatives — so the recursion's
                // enum / `Result` / literal attempt arms are not reachable
                // from a destructuring statement.)
                //
                // Both forms share that shape and differ only in *which slot*
                // the store names: a `Bind`-form pattern carries fresh
                // `BindingId`s, an `Assign`-form one (D33) the pre-bound
                // targets, and `SlotAlloc::slot_for` is idempotent — so the
                // two forms need no branch (the assign targets are checked up
                // front instead: a fresh slot there would be a silently wrong
                // write, not a runtime error).
                TypedStmtHir::Destructure {
                    pattern,
                    value,
                    mode,
                    span,
                } => self.lower_destructure_stmt(fb, pattern, value, *mode, *span)?,
                TypedStmtHir::Error => {}
            }
        }
        match &block.tail_expr {
            Some(tail) => self.lower_expr_into(fb, tail)?,
            None => fb.emit(MirInstr::new(MirInstrKind::Unit, block.span)),
        }
        Ok(())
    }

    /// Lower a destructuring statement (0.1.0 board A, A-T12 — D6/D11/D33).
    ///
    /// The shape and the two-form story are documented at the call site
    /// (`TypedStmtHir::Destructure` in [`Self::lower_block`]); this helper
    /// owns the emission.
    fn lower_destructure_stmt(
        &mut self,
        fb: &mut FnBuilder,
        pattern: &TypedPatternHir,
        value: &TypedExprHir,
        mode: DestructureMode,
        span: Span,
    ) -> Result<(), LowerError> {
        let TypedPatternHir::Tuple(elems, _) = strip_type_guard(pattern) else {
            // Defensive total match, not a reachable user error: the
            // statement's value must be a tuple (typeck's
            // `PatternTypeMismatch` / arity gate), and a non-tuple pattern
            // has arity 1, so no total tuple type has a matching non-tuple
            // pattern.
            return Err(LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "non-tuple destructuring pattern",
                },
                span,
            ));
        };
        // D33: every `Assign`-form name is pre-bound by the resolver's
        // whole-pattern classification, so its slot already exists — check
        // that before emitting anything, because the shared store path below
        // uses the idempotent `slot_for` and would otherwise allocate a fresh
        // slot and silently discard the write.
        if matches!(mode, DestructureMode::Assign) {
            check_destructure_targets(&self.slots, pattern)?;
        }
        self.lower_expr_into(fb, value)?;
        let tmp = self.fresh_temp();
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(tmp), span));
        // The value's type fixes every position's type (typeck bound the
        // pattern against it), so the sub-pattern recursion gets the exact
        // element type it needs for its `Dup` / `DupDeep` choice.
        let value_ty = value.ty();
        // The pattern is irrefutable by typeck (`NonExhaustiveDestructure`
        // otherwise), so this failure edge is never taken: the attempt chain's
        // cleanup pops the failed subject and the parked values, restoring the
        // statement's entry depth — exactly the depth `cont` is emitted at — so
        // the edge can name the continuation instead of a dedicated dead block
        // (A-T12 review, S3).
        let cont = fb.new_block();
        let fail = FailEdge {
            on_fail: cont,
            extra_below: 0,
        };
        for (i, elem) in elems.iter().enumerate() {
            let idx = tuple_index_u16(i, span)?;
            let elem_ty = tuple_element_ty(&value_ty, i);
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(tmp), span));
            fb.emit(MirInstr::new(MirInstrKind::ConstInt(i64::from(idx)), span));
            fb.emit(MirInstr::new(MirInstrKind::TupleGet, span));
            self.lower_subpattern_match(fb, elem, &elem_ty, &fail, elem.span())?;
        }
        fb.jump(cont);
        fb.start(cont);
        Ok(())
    }

    /// Lower a `break` / `continue` statement (0.0.9 T04, D4/D6): record a
    /// deferred jump on the innermost loop's exit / next-iteration edge, then
    /// open a fresh block for whatever the emission still produces.
    ///
    /// Typeck guarantees the keyword reaches lower only inside a loop body
    /// (`BreakOutsideLoop` / `ContinueOutsideLoop` otherwise), so the
    /// innermost loop's edges are on the stack. `break`/`continue` are
    /// statements: the current depth equals the body-entry depth, which is
    /// exactly the entry depth of the edge target (its other predecessors —
    /// the condition's resolved jump, the body's normal fall-out — sit at
    /// the same depth), so both edges are verify-clean by construction. The
    /// target blocks are created after the body (fallthrough discipline, see
    /// `LoopEdges`), so the jump is deferred and resolved there.
    ///
    /// The jump terminates the current block; lowering continues into a
    /// fresh block, which is unreachable (nothing jumps to it). Everything
    /// this block still emits (a trailing unit, the caller's continuation —
    /// body-value `Pop`, back edge, merge resolution) lands in that dead
    /// subgraph instead of after a live terminator, where codegen would run
    /// it on the reachable path — and instead of overwriting the just-
    /// emitted jump (a caller like `lower_if` ends each branch with its own
    /// jump to the merge).
    fn lower_loop_jump(&mut self, fb: &mut FnBuilder, is_continue: bool) {
        let jump = fb.jump_later();
        let edges = match self.loop_edges.last_mut() {
            Some(edges) => edges,
            // Typeck rejects the keyword outside a loop body, and every
            // `while`/`for` pushes its edges before lowering its body.
            None => unreachable!("loop-edge statement outside a loop body"),
        };
        if is_continue {
            edges.continues.push(jump);
        } else {
            edges.breaks.push(jump);
        }
        let dead = fb.new_block();
        fb.start(dead);
    }

    /// Pop the edges of the loop whose body just finished lowering (0.0.9
    /// T04). Each `while`/`for` pushes immediately before `lower_block` and
    /// pops right after; a body error aborts the whole compile (`?`) before
    /// this point, so the stack top is always this loop's edges.
    fn pop_loop_edges(&mut self) -> LoopEdges {
        match self.loop_edges.pop() {
            Some(edges) => edges,
            None => unreachable!("loop edges pushed before the body lowering"),
        }
    }

    /// Lower an expression; its value is left on the stack.
    fn lower_expr_into(
        &mut self,
        fb: &mut FnBuilder,
        expr: &TypedExprHir,
    ) -> Result<(), LowerError> {
        match expr {
            // 0.1.0 B-T05: `m[k] = v` lowers to: load the map place, evaluate
            // the key, evaluate the value (ordinary ownership transfer rules,
            // D16), then upsert. The node is statement-only (D15) and lowers
            // to a stack-neutral shape — no value is left for the statement
            // wrapper to `Pop`.
            TypedExprHir::MapIndexAssign {
                name,
                binding_id,
                index,
                rhs,
                span,
                ..
            } => match self.loc(*binding_id, name, *span)? {
                // Local: `LoadLocal` reads a copy of the map, `MapSet` upserts
                // it in place (`m k v → m`), and `StoreLocal` writes the
                // upserted map back. `StoreLocal` has no `mutable` gate, so a
                // `const m` local accepts the write (D14: only place-ness
                // matters, a write does not rebind).
                Location::Local(slot) => {
                    fb.emit(MirInstr::new(MirInstrKind::LoadLocal(slot), *span));
                    self.lower_expr_into(fb, index)?;
                    self.lower_expr_into(fb, rhs)?;
                    fb.emit(MirInstr::new(MirInstrKind::MapSet, *span));
                    fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), *span));
                }
                // Global: `LoadGlobal` would deep-copy the owned map and
                // `StoreGlobal` is rejected on a `const` global (verify's
                // `StoreToConstGlobal`), so the upsert is done in place by
                // `MapSetGlobal` — the `ArrSetGlobal` posture, no rebind.
                Location::Global(gid) => {
                    self.lower_expr_into(fb, index)?;
                    self.lower_expr_into(fb, rhs)?;
                    fb.emit(MirInstr::new(
                        MirInstrKind::MapSetGlobal(gid.0 as u16),
                        *span,
                    ));
                }
            },
            // 0.0.6 T06: lower the payload arguments left-to-right, then
            // emit EnumNew with the enum/variant ids from the typed HIR.
            TypedExprHir::EnumCtor {
                enum_id,
                variant_idx,
                args,
                span,
                ..
            } => {
                for a in args {
                    self.lower_expr_into(fb, a)?;
                }
                fb.emit(MirInstr::new(
                    MirInstrKind::EnumNew(enum_id.0, *variant_idx),
                    *span,
                ));
            }
            TypedExprHir::Int(v, _) => {
                fb.emit(MirInstr::new(MirInstrKind::ConstInt(*v), expr.span()))
            }
            TypedExprHir::Float(v, _) => {
                fb.emit(MirInstr::new(MirInstrKind::ConstFloat(*v), expr.span()))
            }
            TypedExprHir::Str(v, _) => fb.emit(MirInstr::new(
                MirInstrKind::ConstStr(v.clone()),
                expr.span(),
            )),
            // 0.0.10 T06 (D6): an interpolation lowers to a `std.str.concat`
            // chain over its parts, evaluated left-to-right, each part exactly
            // once. Adjacent literal chunks are merged. Scalar embeds were
            // wrapped in `Cast` by typeck (they lower to `ToStr`); `string`
            // embeds are read positions, so a user binding auto-clones
            // (`CloneLocal`) and is never moved. The result is one value.
            //
            // `std.str.concat` is a binary 2-arg builtin; for N merged parts
            // we chain N-1 binary calls. All parts are pushed onto the stack
            // first; each subsequent `Call` pops the top two (LIFO order keeps
            // left-to-right string order because `concat(a, b)` = `a + b`).
            TypedExprHir::Interp(parts, span) => {
                let merged: Vec<TypedInterpPart> = merge_interp_parts(parts);
                if merged.is_empty() {
                    fb.emit(MirInstr::new(MirInstrKind::ConstStr(String::new()), *span));
                    return Ok(());
                }
                // A single merged literal needs no concat call (keeps a
                // `${}`-free-adjacent string compact).
                if let [TypedInterpPart::Lit(s)] = &merged[..] {
                    fb.emit(MirInstr::new(MirInstrKind::ConstStr(s.clone()), *span));
                    return Ok(());
                }
                let concat_fid = self
                    .lcx
                    .func_ids
                    .get("std.str.concat")
                    .copied()
                    .ok_or_else(|| LowerError::new(LowerErrorKind::InterpConcatMissing, *span))?;
                for part in &merged {
                    match part {
                        TypedInterpPart::Lit(s) => {
                            fb.emit(MirInstr::new(MirInstrKind::ConstStr(s.clone()), *span));
                        }
                        TypedInterpPart::Expr(e, _) => {
                            self.lower_expr_into(fb, e.as_ref())?;
                        }
                    }
                }
                for _ in 0..(merged.len() - 1) {
                    fb.emit(MirInstr::new(MirInstrKind::Call(concat_fid), *span));
                }
            }
            TypedExprHir::Bool(true, _) => fb.emit(MirInstr::new(MirInstrKind::True, expr.span())),
            TypedExprHir::Bool(false, _) => {
                fb.emit(MirInstr::new(MirInstrKind::False, expr.span()))
            }
            TypedExprHir::Ident {
                binding_id,
                name,
                access,
                span,
                ..
            } => {
                if self.is_function_binding(*binding_id, name) {
                    match self.lcx.func_ids.get(name) {
                        Some(&fid) => fb.emit(MirInstr::new(MirInstrKind::LoadFunc(fid), *span)),
                        None => {
                            return Err(LowerError::new(
                                LowerErrorKind::UndeclaredBinding { name: name.clone() },
                                *span,
                            ));
                        }
                    }
                } else {
                    match self.loc(*binding_id, name, *span)? {
                        Location::Local(slot) => match access {
                            Access::Copy => {
                                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(slot), *span));
                            }
                            Access::Move => {
                                fb.emit(MirInstr::new(MirInstrKind::MoveLocal(slot), *span));
                            }
                            Access::Clone => {
                                fb.emit(MirInstr::new(MirInstrKind::CloneLocal(slot), *span));
                            }
                        },
                        Location::Global(gid) => {
                            match access {
                                Access::Copy => {
                                    fb.emit(MirInstr::new(
                                        MirInstrKind::LoadGlobal(gid.0 as u16),
                                        *span,
                                    ));
                                }
                                Access::Clone => {
                                    fb.emit(MirInstr::new(
                                        MirInstrKind::CloneGlobal(gid.0 as u16),
                                        *span,
                                    ));
                                }
                                Access::Move => {
                                    // Defensive: typeck rejects moving owned globals.
                                    return Err(LowerError::new(
                                        LowerErrorKind::UnsupportedFeature {
                                            feature: "move out of owned global",
                                        },
                                        *span,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            TypedExprHir::Assign {
                name,
                binding_id,
                rhs,
                span,
                ..
            } => {
                self.lower_expr_into(fb, rhs)?;
                // Dup/DupDeep for owned types (B2 decision).
                let dup_kind = if rhs.ty().is_owned() {
                    MirInstrKind::DupDeep
                } else {
                    MirInstrKind::Dup
                };
                fb.emit(MirInstr::new(dup_kind, *span));
                match self.loc(*binding_id, name, *span)? {
                    Location::Local(slot) => {
                        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), *span))
                    }
                    Location::Global(gid) => fb.emit(MirInstr::new(
                        MirInstrKind::StoreGlobal(gid.0 as u16),
                        *span,
                    )),
                }
            }
            TypedExprHir::Not(e) => {
                self.lower_expr_into(fb, e)?;
                fb.emit(MirInstr::new(MirInstrKind::Not, expr.span()));
            }
            TypedExprHir::Neg(e) => {
                self.lower_expr_into(fb, e)?;
                match e.ty() {
                    Type::Int => fb.emit(MirInstr::new(MirInstrKind::NegI, expr.span())),
                    Type::Float => fb.emit(MirInstr::new(MirInstrKind::NegF, expr.span())),
                    _ => {
                        return Err(LowerError::new(
                            LowerErrorKind::InvalidOperand { op: "neg" },
                            e.span(),
                        ));
                    }
                }
            }
            TypedExprHir::Add(l, r) => self.binop(fb, l, r, |int| {
                if int {
                    MirInstrKind::IAdd
                } else {
                    MirInstrKind::FAdd
                }
            })?,
            TypedExprHir::Sub(l, r) => self.binop(fb, l, r, |int| {
                if int {
                    MirInstrKind::ISub
                } else {
                    MirInstrKind::FSub
                }
            })?,
            TypedExprHir::Mul(l, r) => self.binop(fb, l, r, |int| {
                if int {
                    MirInstrKind::IMul
                } else {
                    MirInstrKind::FMul
                }
            })?,
            TypedExprHir::Div(l, r) => self.binop(fb, l, r, |int| {
                if int {
                    MirInstrKind::IDiv
                } else {
                    MirInstrKind::FDiv
                }
            })?,
            TypedExprHir::Mod(l, r) => {
                self.lower_expr_into(fb, l)?;
                self.lower_expr_into(fb, r)?;
                if matches!(l.ty(), Type::Int) && matches!(r.ty(), Type::Int) {
                    fb.emit(MirInstr::new(MirInstrKind::IMod, expr.span()));
                } else {
                    return Err(LowerError::new(
                        LowerErrorKind::InvalidOperand { op: "mod" },
                        expr.span(),
                    ));
                }
            }
            TypedExprHir::Eq(l, r)
            | TypedExprHir::Ne(l, r)
            | TypedExprHir::Lt(l, r)
            | TypedExprHir::Gt(l, r)
            | TypedExprHir::Le(l, r)
            | TypedExprHir::Ge(l, r) => {
                self.lower_expr_into(fb, l)?;
                self.lower_expr_into(fb, r)?;
                fb.emit(MirInstr::new(
                    match expr {
                        TypedExprHir::Eq(..) => MirInstrKind::Eq,
                        TypedExprHir::Ne(..) => MirInstrKind::Ne,
                        TypedExprHir::Lt(..) => MirInstrKind::Lt,
                        TypedExprHir::Gt(..) => MirInstrKind::Gt,
                        TypedExprHir::Le(..) => MirInstrKind::Le,
                        _ => MirInstrKind::Ge,
                    },
                    expr.span(),
                ));
            }
            TypedExprHir::And(l, r) => {
                // c0: l; JumpIfFalse F   c1: r; JumpIfFalse F   t: True   F: False
                // Layout: c0, c1, t, F, M
                // Same §6.3 hazard as `if`: the block that ends in the first
                // `JumpIfFalse` must be physically followed by its fallthrough
                // (`c1_b`), which is not the case inside a pre-created block.
                fb.spill_for_fallthrough();
                self.lower_expr_into(fb, l)?;
                let c0 = fb.jump_if_false_later();
                let c1_b = fb.new_block();
                fb.start(c1_b);
                fb.spill_for_fallthrough();
                self.lower_expr_into(fb, r)?;
                let c1 = fb.jump_if_false_later();
                let t = fb.new_block();
                fb.start(t);
                fb.emit(MirInstr::new(MirInstrKind::True, expr.span()));
                let jt = fb.jump_later();
                let f_b = fb.new_block();
                fb.start(f_b);
                fb.emit(MirInstr::new(MirInstrKind::False, expr.span()));
                let jf = fb.jump_later();
                let m = fb.new_block();
                fb.start(m);
                fb.resolve(c0, f_b);
                fb.resolve(c1, f_b);
                fb.resolve(jt, m);
                fb.resolve(jf, m);
            }
            TypedExprHir::Or(l, r) => {
                // c0: l; JumpIfTrue T   c1: r; JumpIfTrue T   F: False   T: True
                // Layout: c0, c1, F, T, M
                fb.spill_for_fallthrough();
                self.lower_expr_into(fb, l)?;
                let c0 = fb.jump_if_true_later();
                let c1_b = fb.new_block();
                fb.start(c1_b);
                fb.spill_for_fallthrough();
                self.lower_expr_into(fb, r)?;
                let c1 = fb.jump_if_true_later();
                let f_b = fb.new_block();
                fb.start(f_b);
                fb.emit(MirInstr::new(MirInstrKind::False, expr.span()));
                let jf = fb.jump_later();
                let t = fb.new_block();
                fb.start(t);
                fb.emit(MirInstr::new(MirInstrKind::True, expr.span()));
                let jt = fb.jump_later();
                let m = fb.new_block();
                fb.start(m);
                fb.resolve(c0, t);
                fb.resolve(c1, t);
                fb.resolve(jf, m);
                fb.resolve(jt, m);
            }
            TypedExprHir::If(e) => self.lower_if(fb, e)?,
            TypedExprHir::While(e) => {
                // Dedicated head block: the back edge must re-enter only
                // "re-evaluate the condition", not the current merge block.
                // Otherwise the first entry (carrying the merge value of the
                // surrounding context on the stack) and a back-edge entry
                // (carrying the loop-carried depth) would disagree on stack
                // depth, and the verifier would (rightly) report
                // StackDepthMismatch.
                let head = fb.new_block();
                fb.jump(head);
                fb.start(head);
                self.lower_expr_into(fb, &e.condition)?;
                let c = fb.jump_if_false_later();
                let body = fb.new_block();
                fb.start(body);
                // 0.0.9 T04: while the body lowers, `break`/`continue` jump
                // to this loop's edges (`continue` re-enters the condition
                // head). Every edge is entered at the head depth — the body
                // value's push/pop stays inside the body-tail flow below, so
                // it never contributes to an edge entry.
                self.loop_edges.push(LoopEdges::default());
                self.lower_block(fb, &e.body)?;
                let edges = self.pop_loop_edges();
                fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
                fb.jump(head);
                let end = fb.new_block();
                fb.start(end);
                fb.emit(MirInstr::new(MirInstrKind::Unit, e.span));
                fb.resolve(c, end);
                // The exit block exists only now (created after the body so
                // the head's conditional fallthrough lands on it) — patch the
                // deferred edge jumps into it.
                edges.resolve(fb, end, Some(head));
            }
            // 0.0.3 V04: `for` — desugared here (never in the parser: parse
            // emits a real `ExprFor` node, so no phase is skipped).
            TypedExprHir::For(e) => self.lower_for(fb, e)?,
            TypedExprHir::Choose(e) => self.lower_choose(fb, e)?,
            // 0.0.8 T06: a partial application node lowers to the generic
            // captured-function sequence (D13) — the callee value plus the
            // `k` applied arguments, then `PartialApply k`. Full-arity calls
            // fall through to `lower_call` below, unchanged (D16).
            TypedExprHir::Call {
                partial: Some(_),
                callee,
                args,
                ..
            } => {
                self.lower_partial_call(fb, callee, args, expr.span())?;
            }
            TypedExprHir::Call { callee, args, .. } => {
                self.lower_call(fb, callee, args, expr.span())?;
            }
            TypedExprHir::Block(b) => self.lower_block(fb, b)?,
            TypedExprHir::Cast(inner, _) => {
                self.lower_expr_into(fb, inner)?;
                fb.emit(MirInstr::new(MirInstrKind::ToStr, expr.span()));
            }
            // 0.0.2 U06: `?` operator (Result propagation).
            // 0.0.11 (review note): `m[k]?` — including a chained base
            // (`m[k][k2]?`, whose operand is an Index over a Result) — goes
            // through the generic path below: the operand lowering already
            // runs the ArrGet chain once, the Dup copies the resulting
            // Result, and UnwrapOk consumes the original, so there is no
            // double lookup and the Err propagates.
            TypedExprHir::Question { operand, span, .. } => {
                self.lower_question(fb, operand, *span)?;
            }
            // 0.0.4 T05: `e await`. Lower the operand (a `Future<T>` value) then
            // drive it to completion: `Await` pops the Future, resumes the
            // coroutine frame, and leaves the body's resulting `T` on the
            // stack (Δ0). `Future` is owned and non-Copy, so a single
            // drive is the only way to consume it (PLAN §3.3).
            TypedExprHir::Await { operand, span, .. } => {
                self.lower_expr_into(fb, operand)?;
                fb.emit(MirInstr::new(MirInstrKind::Await, *span));
            }
            // 0.0.4 T07: channel operations.
            TypedExprHir::ChannelNew {
                capacity,
                payload_ty,
                span,
            } => {
                self.lower_expr_into(fb, capacity)?;
                fb.emit(MirInstr::new(
                    MirInstrKind::ChannelNew(payload_ty.clone()),
                    *span,
                ));
            }
            TypedExprHir::ChannelSend {
                channel,
                value,
                payload_ty,
                span,
            } => {
                self.lower_expr_into(fb, channel)?;
                self.lower_expr_into(fb, value)?;
                fb.emit(MirInstr::new(
                    MirInstrKind::ChannelSend(payload_ty.clone()),
                    *span,
                ));
            }
            TypedExprHir::ChannelRecv {
                channel,
                payload_ty,
                span,
            } => {
                self.lower_expr_into(fb, channel)?;
                fb.emit(MirInstr::new(
                    MirInstrKind::ChannelRecv(payload_ty.clone()),
                    *span,
                ));
            }
            TypedExprHir::ChannelSplit { channel, span } => {
                self.lower_expr_into(fb, channel)?;
                fb.emit(MirInstr::new(MirInstrKind::ChannelSplit, *span));
            }
            // 0.1.0 board D, D-T06 (D36 §1/§2): `std.concurrent.close(ch)`
            // loads the handle read-only (`ch` is a bare channel Ident with
            // `Access::Copy` — `LoadLocal` Rc-clones the handle, never moves)
            // and emits `ChanClose` with the static `payload_is_unit` flag.
            // `ChanClose` is `ch → unit` (Δ0), so the statement wrapper's
            // ordinary `Pop` balances a discarded close.
            TypedExprHir::ChannelClose {
                channel,
                payload_is_unit,
                span,
            } => {
                self.lower_expr_into(fb, channel)?;
                fb.emit(MirInstr::new(
                    MirInstrKind::ChanClose(*payload_is_unit),
                    *span,
                ));
            }
            // 0.1.0 board D, D-T06 (D36 §3/§4): `select` pushes its arm
            // handles and dispatches on the tag `Select` pushes.
            TypedExprHir::Select(e) => self.lower_select(fb, e)?,
            // 0.0.2 U06: Result constructors.
            TypedExprHir::ResultCtor {
                ctor, value, span, ..
            } => {
                self.lower_expr_into(fb, value)?;
                let kind = match ctor {
                    ResultCtor::Ok => MirInstrKind::PackOk,
                    ResultCtor::Err => MirInstrKind::PackErr,
                };
                fb.emit(MirInstr::new(kind, *span));
            }
            // 0.0.2 U06: box expression.
            TypedExprHir::Box(inner, span) => {
                self.lower_expr_into(fb, inner)?;
                fb.emit(MirInstr::new(MirInstrKind::AllocBox, *span));
            }
            // 0.0.2 U06: deref expression (read).
            TypedExprHir::Deref(inner, span) => {
                self.lower_expr_into(fb, inner)?;
                fb.emit(MirInstr::new(MirInstrKind::DerefBox, *span));
                // `DerefBox` is `b → b v` (BYTECODE.md §5.9): the box stays on
                // the stack and the pointee copy is pushed on top, so a bare
                // read leaves TWO values where an expression must leave one.
                // Park the copy in a temp slot, drop the box, then reload the
                // copy. This keeps `DerefBox`'s frozen stack effect (Δ+1) and
                // still yields exactly one value.
                let tmp = self.fresh_temp();
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(tmp), *span));
                fb.emit(MirInstr::new(MirInstrKind::Pop, *span));
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(tmp), *span));
            }
            // 0.0.5 T02: the pointer surface is fully typed by typeck, but
            // its bytecode encoding (`AddrOf` 0xC8 / `LoadPtr` 0xC9 /
            // `StorePtr` 0xCA, `.flnc` version 5) lands with T05 — a
            // ptr program is rejected here at the correct phase, never
            // mis-lowered.
            // 0.0.5 T05: `addr <place>` — take the address of a place.
            // Only `Ident` places (local/global bindings) are encodable now;
            // struct fields, array elements and box interiors need the VM's
            // pointer table representation, which lands with T06 — reject
            // them here so no mis-lowered ptr program escapes this phase.
            TypedExprHir::Addr { place, span, .. } => match &**place {
                TypedExprHir::Ident {
                    name, binding_id, ..
                } => {
                    let place_id = match self.loc(*binding_id, name, *span)? {
                        Location::Local(slot) => slot,
                        Location::Global(gid) => gid.0 as u16 | 0x8000,
                    };
                    fb.emit(MirInstr::new(MirInstrKind::AddrOf(place_id), *span));
                }
                _other => {
                    return Err(LowerError::new(
                        LowerErrorKind::UnsupportedFeature {
                            feature: "unsupported addr place kind",
                        },
                        *span,
                    ));
                }
            },
            // `deref_ptr <p>`: push the pointer, then read through it.
            // `LoadPtr` is `ptr → v` (Δ0, min 1): pops the pointer and pushes
            // a copy of the pointee; the pointer itself is untouched.
            TypedExprHir::DerefPtr(inner, span) => {
                self.lower_expr_into(fb, inner)?;
                fb.emit(MirInstr::new(MirInstrKind::LoadPtr, *span));
            }
            // `deref_ptr <p> = <rhs>`: push the value, then the pointer,
            // then overwrite the pointee. `StorePtr` is `v ptr →` (Δ−2, min 2);
            // the assignment expression yields `unit`.
            TypedExprHir::AssignDerefPtr {
                name,
                binding_id,
                rhs,
                span,
                ..
            } => {
                self.lower_expr_into(fb, rhs)?;
                // Defensive only: typeck's `PtrNotStorable` seals global ptr
                // declarations (`typeck_assign_deref_ptr`), so the pointer
                // binding is always a local — the guard exists so a future
                // typeck change cannot let a mis-lowered store escape here.
                let Location::Local(slot) = self.loc(*binding_id, name, *span)? else {
                    return Err(LowerError::new(
                        LowerErrorKind::UnsupportedFeature {
                            feature: "write through a pointer bound in a global (not storable)",
                        },
                        *span,
                    ));
                };
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(slot), *span));
                fb.emit(MirInstr::new(MirInstrKind::StorePtr, *span));
                fb.emit(MirInstr::new(MirInstrKind::Unit, *span));
            }
            // 0.0.2 U06: deref assignment.
            TypedExprHir::AssignDeref {
                binding_id,
                rhs,
                span,
                ..
            } => {
                let box_loc = self.loc(*binding_id, "?", *span)?;
                match box_loc {
                    Location::Local(slot) => {
                        // 0.0.2 U09 fix: `StoreDerefBox`'s contract pops the
                        // box and discards it, and `LoadLocal` yields a deep
                        // copy — a write through the loaded copy could never
                        // reach the box in the slot (the same copy-through
                        // limitation that makes global deref-assign a
                        // typeck error). Under unique ownership (§10.3: no
                        // handle may be stored) replacing the pointee is
                        // observationally identical to replacing the box:
                        // evaluate rhs first (the old box is still in the
                        // slot, so a self-referential rhs reads the old
                        // value), box it, and let `StoreLocal` overwrite the
                        // slot — the old box, and with it the old pointee,
                        // is released exactly there.
                        self.lower_expr_into(fb, rhs)?;
                        fb.emit(MirInstr::new(MirInstrKind::AllocBox, *span));
                        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), *span));
                        fb.emit(MirInstr::new(MirInstrKind::Unit, *span));
                    }
                    Location::Global(gid) => {
                        return Err(LowerError::new(
                            LowerErrorKind::GlobalBoxDerefAssign {
                                name: format!("global#{}", gid.0),
                            },
                            *span,
                        ));
                    }
                }
            }
            // 0.0.3 V02: struct literal. StructNew takes the fields in
            // *declaration* order; the initializers keep *source* order
            // (typeck pairs each with its declaration index), so when the
            // two differ the values are parked in temp slots and reloaded
            // in declaration order — source-order side effects, correct
            // field order.
            TypedExprHir::StructLit {
                struct_id,
                inits,
                span,
                ..
            } => {
                let in_decl_order = inits_in_decl_order(inits);
                if in_decl_order {
                    for (_, init) in inits {
                        self.lower_expr_into(fb, init)?;
                    }
                } else {
                    let mut order: Vec<usize> = (0..inits.len()).collect();
                    order.sort_by_key(|&i| inits[i].0);
                    let mut temps = Vec::with_capacity(inits.len());
                    for (_, init) in inits {
                        self.lower_expr_into(fb, init)?;
                        let tmp = self.fresh_temp();
                        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(tmp), *span));
                        temps.push(tmp);
                    }
                    for i in order {
                        let tmp = temps[i];
                        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(tmp), *span));
                    }
                }
                fb.emit(MirInstr::new(
                    MirInstrKind::StructNew(struct_id.0 as u16),
                    *span,
                ));
            }
            // 0.0.3 V02: field read — `GetField` pops the object (a fresh
            // copy: the load above cloned the binding, and a borrow handle
            // is dereferenced by the VM) and pushes the field copy.
            //
            // 0.1.0 board A (A-T10, D4): a *tuple* field read is positional
            // — `t.i` lowers to `Const i; TupleGet` (the index is a runtime
            // stack value, BYTECODE.md §5.22). The copy / deep-copy of the
            // element is `TupleGet`'s runtime job (D6).
            TypedExprHir::Field {
                obj,
                field_idx,
                span,
                ..
            } => {
                self.lower_expr_into(fb, obj)?;
                if matches!(obj.ty(), Type::Tuple(_)) {
                    fb.emit(MirInstr::new(
                        MirInstrKind::ConstInt(*field_idx as i64),
                        *span,
                    ));
                    fb.emit(MirInstr::new(MirInstrKind::TupleGet, *span));
                } else {
                    fb.emit(MirInstr::new(MirInstrKind::GetField(*field_idx), *span));
                }
            }
            // 0.0.3 V02: one-level field write. Mirrors `Assign`: evaluate
            // the RHS, duplicate it (the assignment expression's value),
            // then store into the field — the old field value is released
            // by the overwrite.
            TypedExprHir::AssignField {
                obj_binding_id,
                field_idx,
                rhs,
                span,
                ..
            } => {
                self.lower_expr_into(fb, rhs)?;
                let dup_kind = if rhs.ty().is_owned() {
                    MirInstrKind::DupDeep
                } else {
                    MirInstrKind::Dup
                };
                fb.emit(MirInstr::new(dup_kind, *span));
                match self.loc(*obj_binding_id, "?", *span)? {
                    Location::Local(slot) => fb.emit(MirInstr::new(
                        MirInstrKind::SetFieldLocal(slot, *field_idx),
                        *span,
                    )),
                    Location::Global(gid) => fb.emit(MirInstr::new(
                        MirInstrKind::SetFieldGlobal(gid.0 as u16, *field_idx),
                        *span,
                    )),
                }
            }
            // 0.0.11 T05: map literal. Keys and values evaluate in source
            // order (k₁ v₁ … kₙ vₙ), then `NewMap(n)` pops them and builds
            // a fresh map. Empty literals need the annotation to fix K/V;
            // typeck already verified the types.
            TypedExprHir::MapLit { pairs, span, .. } => {
                let n = arr_len_u16(pairs.len(), *span)?;
                for (k, v) in pairs {
                    self.lower_expr_into(fb, k)?;
                    self.lower_expr_into(fb, v)?;
                }
                fb.emit(MirInstr::new(MirInstrKind::NewMap(n), *span));
            }
            // 0.0.3 V03: array literal. Elements evaluate in source order
            // (which is the declaration order for arrays — no temp-slot
            // reorder, unlike struct literals).
            TypedExprHir::ArrayLit { elems, span, .. } => {
                let n = arr_len_u16(elems.len(), *span)?;
                for e in elems {
                    self.lower_expr_into(fb, e)?;
                }
                fb.emit(MirInstr::new(MirInstrKind::ArrNew(n), *span));
            }
            // 0.0.3 V03: element read — bounds-checked copy (D3). The array
            // operand is a fresh copy (the load above cloned the binding,
            // and a borrow handle is dereferenced by the VM), so the read
            // never disturbs the original.
            TypedExprHir::Index { arr, idx, span, .. } => {
                self.lower_expr_into(fb, arr)?;
                self.lower_expr_into(fb, idx)?;
                fb.emit(MirInstr::new(MirInstrKind::ArrGet, *span));
            }
            // Defensive arm: G-T11's monomorphization rewrites every
            // `GenericArgs` into a concrete `Ident` before lowering; if one
            // survives, lower its base only (type arguments carry no MIR).
            TypedExprHir::GenericArgs(g) => {
                self.lower_expr_into(fb, &g.base)?;
            }
            // 0.1.3 C-T04 (D1 desugar path, PLAN "D1 — As built (C-T04)"):
            // a closure lowers to a synthesized top-level function whose
            // leading parameters are the variable captures, plus a
            // `LoadFunc` / capture-values / `PartialApply k` sequence
            // producing an ordinary first-class `Value::Func`.
            TypedExprHir::Closure { .. } => self.lower_closure(fb, expr)?,
            // 0.0.3 V03: one-level element write. Mirrors `AssignField`:
            // evaluate the RHS, duplicate it (the assignment expression's
            // value), then evaluate the index and store — the old element
            // is released by the overwrite. Stack shape `v i →` leaves the
            // duplicated value as the expression's value.
            TypedExprHir::AssignIndex {
                binding_id,
                index,
                rhs,
                span,
                ..
            } => {
                self.lower_expr_into(fb, rhs)?;
                let dup_kind = if rhs.ty().is_owned() {
                    MirInstrKind::DupDeep
                } else {
                    MirInstrKind::Dup
                };
                fb.emit(MirInstr::new(dup_kind, *span));
                self.lower_expr_into(fb, index)?;
                match self.loc(*binding_id, "?", *span)? {
                    Location::Local(slot) => {
                        fb.emit(MirInstr::new(MirInstrKind::ArrSetLocal(slot), *span))
                    }
                    Location::Global(gid) => fb.emit(MirInstr::new(
                        MirInstrKind::ArrSetGlobal(gid.0 as u16),
                        *span,
                    )),
                }
            }
            TypedExprHir::TupleLit { elems, span, .. } => {
                // 0.1.0 board A (A-T10): elements evaluate in source order
                // (element 0 deepest), then `TupleNew(n)` pops them and
                // builds a fresh tuple. The parser enforces `n ≥ 2` (D1);
                // `tuple_len_u16` only guards the u16 operand width.
                let n = tuple_len_u16(elems.len(), *span)?;
                for e in elems {
                    self.lower_expr_into(fb, e)?;
                }
                fb.emit(MirInstr::new(MirInstrKind::TupleNew(n), *span));
            }
        }
        Ok(())
    }

    /// Lower `l op r`; `pick(is_int)` selects the instruction.
    fn binop(
        &mut self,
        fb: &mut FnBuilder,
        l: &TypedExprHir,
        r: &TypedExprHir,
        pick: impl Fn(bool) -> MirInstrKind,
    ) -> Result<(), LowerError> {
        self.lower_expr_into(fb, l)?;
        self.lower_expr_into(fb, r)?;
        fb.emit(MirInstr::new(pick(matches!(l.ty(), Type::Int)), l.span()));
        Ok(())
    }

    /// Lower a function call with ref argument handling.
    fn lower_call(
        &mut self,
        fb: &mut FnBuilder,
        callee: &TypedExprHir,
        args: &[TypedExprHir],
        span: Span,
    ) -> Result<(), LowerError> {
        match callee {
            TypedExprHir::Ident {
                name, binding_id, ..
            } if self.is_function_binding(*binding_id, name) => {
                let mut fid = self.lcx.func_ids[name];
                // Builtins may collapse to something other than a runtime
                // call. The `is_builtin` guard keeps a user function that
                // shadows the name a plain call.
                if self.lcx.funcs[fid.0 as usize].is_builtin
                    && let Some(sig) = find_builtin(name)
                {
                    match sig.lowering {
                        crate::typeck::builtins::BuiltinLowering::InlineIter => {
                            // 0.0.3 V07: `std.collection.iter.map/filter/
                            // fold/take` expand inline into their loop (F4:
                            // eager library functions, no runtime calls).
                            return self.lower_inline_iter(fb, &sig, args, span);
                        }
                        crate::typeck::builtins::BuiltinLowering::MakeRange => {
                            // `range`/`range_from` (D5) are table-recognized
                            // Range constructors: the call collapses to
                            // `MakeRange` instead of a runtime call — the
                            // `Ok`/`Err` mechanism (a recognized name
                            // lowering to a dedicated instruction) extended
                            // to the builtin table (0.0.3 V06).
                            // Typeck guarantees exactly the signature's
                            // arity of `int` arguments. `MakeRange` pops
                            // `start end`; a bare `range(n)` is `0..n` (D5),
                            // so its start is pushed first —
                            // `range_from(a, b)` supplies both bounds.
                            if let crate::typeck::builtins::BuiltinParam::Fixed(p) = &sig.param
                                && p.len() == 1
                            {
                                fb.emit(MirInstr::new(MirInstrKind::ConstInt(0), span));
                            }
                            for arg in args {
                                self.lower_expr_into(fb, arg)?;
                            }
                            fb.emit(MirInstr::new(MirInstrKind::MakeRange, span));
                            return Ok(());
                        }
                        crate::typeck::builtins::BuiltinLowering::Intrinsic => {}
                    }
                }
                // Variadic builtins: resolve to (or instantiate) the
                // instance whose `params` matches this call's argc.
                if self.lcx.funcs[fid.0 as usize].is_builtin
                    && self.lcx.funcs[fid.0 as usize].params != args.len() as u16
                {
                    fid = self.lcx.variadic_builtin_fid(name, args.len() as u16);
                }
                let param_tys = self.lcx.param_types.get(&fid).cloned().unwrap_or_default();
                self.prepare_args(fb, args, &param_tys)?;
                fb.emit(MirInstr::new(MirInstrKind::Call(fid), span));
                // 0.0.4 T06: suspend-source builtins lower to a trailing
                // `Suspend` so the task parks in the cooperative scheduler.
                // `std.io.sleep` (deadline recorded by the VM's builtin) and
                // `std.async.yield_now` (no deadline ⇒ immediately re-runnable)
                // detect, in an async body, park here. `std.async.run` also
                // suspends when called from inside an async body so it can wait
                // for the spawned tasks to complete before continuing. A sync
                // caller never emits the `Suspend`, so these are no-ops there.
                if self.is_async
                    && matches!(
                        name.as_str(),
                        "std.io.sleep" | "std.async.yield_now" | "std.async.run"
                    )
                {
                    fb.emit(MirInstr::new(MirInstrKind::Suspend, span));
                }
            }
            _ => {
                // Indirect call: get param types from callee's function type.
                self.lower_expr_into(fb, callee)?;
                let param_tys = match callee.ty() {
                    Type::Func(params, _) => params,
                    _ => vec![],
                };
                self.prepare_args(fb, args, &param_tys)?;
                fb.emit(MirInstr::new(
                    MirInstrKind::CallValue(args.len() as u8),
                    span,
                ));
            }
        }
        Ok(())
    }

    /// Lower a partial application (0.0.8 T06, D5/D13): the callee value
    /// plus the `k` applied arguments, then `PartialApply k` —
    /// `f a₁…aₖ → f'`. `k < n` is a typeck guarantee (T05); the result's
    /// type `Func(remaining, ret)` lives in the typed HIR, not here.
    ///
    /// The builtin lowering table is deliberately **not** consulted (D8):
    /// `range` / `range_from` and the `std.collection.iter` helpers take
    /// their inline paths (`MakeRange` / `InlineIter`) only on full-arity
    /// calls — a partial call must emit the generic captured-function
    /// sequence, or e.g. `range_from(0)` would fold with one argument still
    /// missing. Variadic builtins never reach a partial (typeck rejects,
    /// T05) and `ref`/`ptr` parameters are exempt (D9), so plain argument
    /// lowering suffices — `prepare_args`'s ref-place handling is
    /// unreachable here.
    fn lower_partial_call(
        &mut self,
        fb: &mut FnBuilder,
        callee: &TypedExprHir,
        args: &[TypedExprHir],
        span: Span,
    ) -> Result<(), LowerError> {
        match callee {
            TypedExprHir::Ident {
                name, binding_id, ..
            } if self.is_function_binding(*binding_id, name) => {
                // Direct callee: push the function value itself — unlike a
                // full call's `Call(fid)`, the callee stays on the stack as
                // the capture target. Builtins included (D8): a builtin's
                // fid is an ordinary function-table entry for `LoadFunc`;
                // the VM decides how to execute it (T08).
                let fid = self.lcx.func_ids[name];
                fb.emit(MirInstr::new(MirInstrKind::LoadFunc(fid), span));
            }
            _ => {
                // Indirect callee: lower the callee expression to the
                // function value on the stack (the `CallValue` shape).
                self.lower_expr_into(fb, callee)?;
            }
        }
        let instr = emit_partial_capture_args(args, span, |a| self.lower_expr_into(fb, a))?;
        fb.emit(instr);
        Ok(())
    }

    /// Lower a closure expression (0.1.3 C-T04, D2, D1 C-T04 addendum).
    ///
    /// The environment stores local and global variable captures. Local
    /// Copy captures load by value (`LoadLocal`) and owned local captures
    /// move (`MoveLocal`, matching the ownership pass's `register_moved`
    /// verdict); global captures snapshot at creation (`LoadGlobal` for
    /// Copy, `CloneGlobal` deep-copy for non-Copy). The leading captures plus
    /// the closure's own parameters form the synthesized function's
    /// parameter list; `PartialApply k` binds exactly those `k` leading
    /// parameters into `Value::Func::captures`, leaving a function value of
    /// the closure's `Func` type that existing `CallValue` dispatches
    /// through. A non-capturing closure needs no `PartialApply` — a bare
    /// `LoadFunc` already produces a `Value::Func` with an empty capture
    /// list and avoids lifting the bytecode version for a capture-free
    /// closure. Captures containing a channel/Future/ptr are rejected earlier
    /// by typeck (`ForkHandleCapturedByClosure`, D2 C-T04 decision addendum
    /// in `PLAN.md`), so `PartialApply`'s fork-handle backstop never fires.
    fn lower_closure(
        &mut self,
        fb: &mut FnBuilder,
        closure: &TypedExprHir,
    ) -> Result<(), LowerError> {
        let TypedExprHir::Closure { captures, span, .. } = closure else {
            // Invariant: `lower_closure` is only called from the `Closure`
            // arm of `lower_expr_into` with the original `expr` node.
            unreachable!("lower_closure requires a Closure node");
        };
        let env_captures = closure_env_captures(self.lcx, &self.slots, captures);
        let fid = self.lcx.synthesize_closure_fn(&env_captures, closure)?;
        let instrs = closure_value_instrs(self.lcx, &self.slots, fid, &env_captures, *span)?;
        for instr in instrs {
            fb.emit(instr);
        }
        Ok(())
    }

    /// Prepare call arguments, handling ref parameter places.
    fn prepare_args(
        &mut self,
        fb: &mut FnBuilder,
        args: &[TypedExprHir],
        param_tys: &[Type],
    ) -> Result<(), LowerError> {
        for (i, arg) in args.iter().enumerate() {
            let param_ty = param_tys.get(i);
            if param_ty.is_some_and(|t| matches!(t, Type::Ref(_))) {
                // Ref parameter: argument must be a bare Ident place (typeck guarantee).
                match arg {
                    TypedExprHir::Ident {
                        binding_id,
                        name,
                        span,
                        ..
                    } => {
                        match self.loc(*binding_id, name, *span)? {
                            Location::Local(slot) => {
                                fb.emit(MirInstr::new(MirInstrKind::MakeRefLocal(slot), *span));
                            }
                            Location::Global(gid) => {
                                // Global ref arg: copy to temp slot, then borrow the temp.
                                let tmp = self.fresh_temp();
                                fb.emit(MirInstr::new(
                                    MirInstrKind::CloneGlobal(gid.0 as u16),
                                    *span,
                                ));
                                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(tmp), *span));
                                fb.emit(MirInstr::new(MirInstrKind::MakeRefLocal(tmp), *span));
                            }
                        }
                    }
                    _ => {
                        // Defensive: typeck should reject non-place ref args.
                        return Err(LowerError::new(
                            LowerErrorKind::UnsupportedFeature {
                                feature: "ref argument must be a variable (typeck should reject)",
                            },
                            arg.span(),
                        ));
                    }
                }
            } else {
                // Normal argument: lower and push.
                self.lower_expr_into(fb, arg)?;
            }
        }
        Ok(())
    }

    /// Lower `?` operator (Result propagation).
    ///
    /// Layout (BYTECODE.md §6.7):
    /// ```text
    /// <eval operand> Dup/DupDeep  IsErr  JumpIfTrue L_err
    /// L_ok: UnwrapOk  Jump L_cont
    /// L_err: UnwrapErr  PackErr  Return
    /// L_cont: ...
    /// ```
    /// The ok-path is a distinct block from the operand block so the
    /// unconditional `Jump L_cont` does not overwrite the conditional
    /// `JumpIfTrue` terminator.
    fn lower_question(
        &mut self,
        fb: &mut FnBuilder,
        operand: &TypedExprHir,
        span: Span,
    ) -> Result<(), LowerError> {
        self.lower_expr_into(fb, operand)?;
        // Dup/DupDeep based on operand type (owned → DupDeep).
        let dup_kind = if operand.ty().is_owned() {
            MirInstrKind::DupDeep
        } else {
            MirInstrKind::Dup
        };
        fb.emit(MirInstr::new(dup_kind, span));
        fb.emit(MirInstr::new(MirInstrKind::IsErr, span));
        let c = fb.jump_if_true_later();
        // Ok path: unwrap and fall through to the continuation.
        let ok = fb.new_block();
        fb.start(ok);
        fb.emit(MirInstr::new(MirInstrKind::UnwrapOk, span));
        let j_cont = fb.jump_later();
        // Err path: re-pack the error (must nest it, not return it bare) and
        // return from the enclosing function.
        let l_err = fb.new_block();
        fb.start(l_err);
        fb.emit(MirInstr::new(MirInstrKind::UnwrapErr, span));
        fb.emit(MirInstr::new(MirInstrKind::PackErr, span));
        fb.end(Terminator::Return);
        let l_cont = fb.new_block();
        fb.start(l_cont);
        fb.resolve(c, l_err);
        fb.resolve(j_cont, l_cont);
        Ok(())
    }

    /// Lower `for x in <iterable> { body }` (0.0.3 V04, PLAN §5.4).
    ///
    /// ```text
    /// <eval iterable>; StoreLocal __it      ; evaluated once (DESIGN.md §6)
    /// __i = <start>; __count = <bound>      ; hoisted out of the loop
    /// L_head: LoadLocal __i; LoadLocal __count; Lt; JumpIfFalse L_end
    /// L_body: x = <element copy>; <body>; Pop; <advance>; Jump L_head
    /// L_end:  Unit
    /// ```
    ///
    /// `<advance>` is `LoadLocal __i; Const 1; IAdd; StoreLocal __i`. It
    /// stays inline in the body's tail flow — the 0.0.8 layout, so a
    /// `continue`-free loop's bytes are unchanged — unless the body contains
    /// a `continue`, in which case it becomes its own block: `Jump L_incr`
    /// ends the tail flow and `L_incr: <advance>; Jump L_head` (0.0.9 T04).
    ///
    /// The head block is dedicated (exactly like `while`) so that the back
    /// edge re-enters only the bound check — otherwise the first entry
    /// (carrying the merge value of the surrounding context) and a back-edge
    /// entry would disagree on stack depth and the verifier would rightly
    /// report `StackDepthMismatch`.
    ///
    /// 0.0.9 T04: `L_incr` (when present) is also the `continue` edge and
    /// `L_end` the `break` edge (`LoopEdges`); both are entered at the head
    /// depth.
    fn lower_for(&mut self, fb: &mut FnBuilder, e: &TypedExprForHir) -> Result<(), LowerError> {
        // Synthetic slots are allocated by *number* (`fresh`), never by name,
        // so a user binding can never collide with them — the `__`-prefixed
        // names in the comments below are documentation only.
        let it = self.fresh_temp();
        let idx = self.fresh_temp();
        let count = self.fresh_temp();

        let kind = IterKind::of(&e.iterable).ok_or_else(|| {
            LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "for over a type that is neither array nor Range \
                              (typeck should reject)",
                },
                e.span,
            )
        })?;

        // The iterable is evaluated once, before the loop (DESIGN.md §6).
        self.lower_expr_into(fb, &e.iterable)?;
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(it), e.span));

        // `__i` starts at the first element and `__count` holds the exclusive
        // end. `ArrLen` / `RangeStart` / `RangeEnd` are peek-shaped
        // (`a → a int`): the operands they read stay on the stack, so the
        // parked copy of the iterable is dropped with a `Pop` after each
        // bound is stored.
        match kind {
            IterKind::Array => {
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(it), e.span));
                fb.emit(MirInstr::new(MirInstrKind::ArrLen, e.span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(count), e.span));
                fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
                fb.emit(MirInstr::new(MirInstrKind::ConstInt(0), e.span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(idx), e.span));
            }
            IterKind::Range => {
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(it), e.span));
                fb.emit(MirInstr::new(MirInstrKind::RangeStart, e.span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(idx), e.span));
                fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(it), e.span));
                fb.emit(MirInstr::new(MirInstrKind::RangeEnd, e.span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(count), e.span));
                fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
            }
        }

        let head = fb.new_block();
        fb.jump(head);
        fb.start(head);
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(idx), e.span));
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(count), e.span));
        fb.emit(MirInstr::new(MirInstrKind::Lt, e.span));
        let cond = fb.jump_if_false_later();

        let body = fb.new_block();
        fb.start(body);
        // Element copy: `ArrGet` copies (deep for owned elements, D3), so the
        // iteration never consumes the iterable.
        match kind {
            IterKind::Array => {
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(it), e.span));
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(idx), e.span));
                fb.emit(MirInstr::new(MirInstrKind::ArrGet, e.span));
            }
            IterKind::Range => {
                fb.emit(MirInstr::new(MirInstrKind::LoadLocal(idx), e.span));
            }
        }
        // 0.1.0 board A (A-T16, D17): the loop variable is an irrefutable
        // pattern, so each element is destructured into the slots `resolve`
        // gave its names — the same walk the destructuring statement uses
        // (A-T12's `lower_destructure_stmt`), in the plain binding-store
        // discipline. The ident form (`for x in xs`) is the one-position case
        // and lowers to the single `StoreLocal` it always did, so its bytes
        // are unchanged. Typeck has already rejected a refutable pattern, so
        // no test is emitted and the chain cannot fail: `on_fail` is the
        // continuation block and `extra_below` is 0 (the subject sits on top).
        // A bare ident is the straight-line case — one `StoreLocal`, no
        // branch — and keeps the 0.0.3 layout (no extra block, so the ident
        // form's instruction stream is unchanged).
        match e.binding.as_ref() {
            TypedPatternHir::Ident { binding_id, .. } => {
                let slot = self.slots.slot_for(*binding_id);
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), e.span));
            }
            binding => {
                let cont = fb.new_block();
                let fail = FailEdge {
                    on_fail: cont,
                    extra_below: 0,
                };
                self.lower_subpattern_match(fb, binding, &e.elem_ty, &fail, e.span)?;
                fb.jump(cont);
                fb.start(cont);
            }
        }
        // 0.0.9 T04: while the body lowers, `break`/`continue` jump to this
        // loop's edges. `continue` re-enters the index advance — its own
        // block below, shared with the body's normal fall-out (jumping
        // straight to the head would skip the increment and loop forever).
        // Both entries sit at the head depth: the body value's push/pop
        // stays inside the body-tail flow, so any statement boundary in the
        // body is at the body-entry depth.
        self.loop_edges.push(LoopEdges::default());
        self.lower_block(fb, &e.body)?;
        let edges = self.pop_loop_edges();
        // The body's value (its tail expression) is discarded: `for` is a
        // statement whose value is `unit`.
        fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
        // Content-driven layout (0.0.9 T04): the index advance gets its own
        // block only when the body recorded a `continue` — that edge must
        // land on the increment (jumping straight to the head would skip it
        // and loop forever), which means splitting it out of the body's tail
        // flow. A `continue`-free body keeps the 0.0.8 layout: the advance
        // stays in the tail flow and the module's bytes are unchanged.
        let incr = if edges.continues.is_empty() {
            None
        } else {
            let incr = fb.new_block();
            fb.jump(incr);
            fb.start(incr);
            Some(incr)
        };
        // The advance itself: entered at the head depth from the body's
        // normal fall-out and from every `continue`.
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(idx), e.span));
        fb.emit(MirInstr::new(MirInstrKind::ConstInt(1), e.span));
        fb.emit(MirInstr::new(MirInstrKind::IAdd, e.span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(idx), e.span));
        fb.jump(head);

        let end = fb.new_block();
        fb.start(end);
        fb.emit(MirInstr::new(MirInstrKind::Unit, e.span));
        fb.resolve(cond, end);
        // The exit / advance blocks exist only now (created after the body
        // so the head's conditional fallthrough lands on it) — patch the
        // deferred `break` / `continue` jumps into them.
        edges.resolve(fb, end, incr);
        Ok(())
    }

    /// Expand a `std.collection.iter` / `std.arr` higher-order inline call
    /// (0.0.3 V07, F4; 0.1.3 C-T07, D7).
    ///
    /// The four schematic helpers lower (in the compiler, with no runtime
    /// iterator objects — PLAN §3.5.2) to the loop their eager semantics
    /// imply: accumulate into a fresh array via the always-registered
    /// `std.arr.push` builtin (`map`/`filter`/`take`) or a single
    /// accumulator (`fold`). Arguments are evaluated once, left to right,
    /// into fresh temp slots (D4 discipline), so a `map(xs, f)` call does
    /// not re-evaluate `xs` or `f` per iteration.
    ///
    /// Typechecking is schematic (two type variables for `map`/`fold`); the
    /// MIR emitted here is untyped, exactly like `lower_for`.
    ///
    /// The loop shape mirrors `lower_for`: a head block re-entered only by
    /// the increment back-edge so entry and back-edge agree on stack depth
    /// (the V04 standing fix). The result (`[U]`/`[T]`/`A`) is left on the
    /// stack at the `end` block.
    fn lower_inline_iter(
        &mut self,
        fb: &mut FnBuilder,
        sig: &crate::typeck::builtins::BuiltinSig,
        args: &[TypedExprHir],
        span: Span,
    ) -> Result<(), LowerError> {
        let kind = InlineIterKind::of(sig.name).ok_or_else(|| {
            LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "unknown std.arr / std.collection.iter inline helper",
                },
                span,
            )
        })?;

        // `std.arr.push` is a builtin, always mirrored into `func_ids` by
        // `LowerCtx::new` (the whole table), so the accumulator can call it
        // without the user importing `std.arr`. A missing entry is a
        // compiler-invariant break, reported rather than panicked.
        let push_fid = *self.lcx.func_ids.get("std.arr.push").ok_or_else(|| {
            LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "std.arr.push builtin not registered",
                },
                span,
            )
        })?;

        // Evaluate every argument once, left to right, into fresh slots.
        let mut slots = Vec::with_capacity(args.len());
        for arg in args {
            self.lower_expr_into(fb, arg)?;
            let slot = self.fresh_temp();
            fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), span));
            slots.push(slot);
        }
        let xs = slots[0];
        // The function value's slot: `map`/`filter` second arg, `fold`
        // third; `take` has none (its second arg is the count `n`).
        let f = kind.fn_arg_index().map(|i| slots[i]);
        let n = matches!(kind, InlineIterKind::Take).then(|| slots[1]);

        // `__count = len(xs)` — `ArrLen` is peek-shaped (`a → a int`), so
        // the parked array copy is dropped with a `Pop` (the `lower_for`
        // pattern).
        let count = self.fresh_temp();
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(xs), span));
        fb.emit(MirInstr::new(MirInstrKind::ArrLen, span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(count), span));
        fb.emit(MirInstr::new(MirInstrKind::Pop, span));

        // `take`: cap the count at `n` (`__count = min(__count, __n)`).
        // Shape: `n < count ? (__count = n) : ()`, with a shared merge.
        if let Some(n) = n {
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(n), span));
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(count), span));
            fb.emit(MirInstr::new(MirInstrKind::Lt, span));
            let cap_true = fb.jump_if_true_later();
            // `n < count` is false: skip the cap, fall through.
            let skip = fb.new_block();
            fb.start(skip);
            let skip_jump = fb.jump_later();
            // `n < count` is true: cap, then merge.
            let cap = fb.new_block();
            fb.start(cap);
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(n), span));
            fb.emit(MirInstr::new(MirInstrKind::StoreLocal(count), span));
            let cap_jump = fb.jump_later();
            let merge = fb.new_block();
            fb.start(merge);
            fb.resolve(cap_true, cap);
            fb.resolve(skip_jump, merge);
            fb.resolve(cap_jump, merge);
            // Continue emitting into the merge block below.
        }

        // `__out = []` for the array-building helpers; a fold uses the
        // pre-stored `init` slot as its accumulator.
        let out = if kind.is_fold() {
            slots[1]
        } else {
            let o = self.fresh_temp();
            fb.emit(MirInstr::new(MirInstrKind::ArrNew(0), span));
            fb.emit(MirInstr::new(MirInstrKind::StoreLocal(o), span));
            o
        };

        // `__i` — 0 counting up for the forward helpers; `count - 1`
        // counting down for `foldr` (0.0.6 T07). An empty array yields
        // `__i = -1`, which fails the head check immediately — no special
        // case needed (int slots are signed i64).
        let i = self.fresh_temp();
        if kind.is_foldr() {
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(count), span));
            fb.emit(MirInstr::new(MirInstrKind::ConstInt(1), span));
            fb.emit(MirInstr::new(MirInstrKind::ISub, span));
        } else {
            fb.emit(MirInstr::new(MirInstrKind::ConstInt(0), span));
        }
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(i), span));

        // Loop: head checks `__i < __count` (forward) or `0 <= __i`
        // (backward — the `Le` operand order is `a <= b`, so the constant
        // goes first).
        let head = fb.new_block();
        fb.jump(head);
        fb.start(head);
        if kind.is_foldr() {
            fb.emit(MirInstr::new(MirInstrKind::ConstInt(0), span));
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(i), span));
            fb.emit(MirInstr::new(MirInstrKind::Le, span));
        } else {
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(i), span));
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(count), span));
            fb.emit(MirInstr::new(MirInstrKind::Lt, span));
        }
        let cond_false = fb.jump_if_false_later();

        let body = fb.new_block();
        fb.start(body);

        // Element read is a bounds-checked copy (`ArrGet`, D3/D4), so the
        // source array is never consumed — and owned elements are deep-copied
        // before crossing a call boundary.
        let elem = self.fresh_temp();
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(xs), span));
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(i), span));
        fb.emit(MirInstr::new(MirInstrKind::ArrGet, span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(elem), span));

        match kind {
            InlineIterKind::Map => {
                // `mapped = f(elem)`; push it to `__out`.
                let fs = f.ok_or_else(|| self.iter_missing_fn(span))?;
                let mapped = self.fresh_temp();
                self.emit_indirect_call(fb, fs, &[elem], span);
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(mapped), span));
                self.emit_push_fold(fb, out, mapped, push_fid, span);
                self.emit_loop_increment(fb, i, head, span);
            }
            InlineIterKind::Filter => {
                // `keep = f(elem)`; push `elem` to `__out` only when true.
                let fs = f.ok_or_else(|| self.iter_missing_fn(span))?;
                self.emit_indirect_call(fb, fs, &[elem], span);
                let keep_false = fb.jump_if_false_later();
                // kept arm (fall-through of `keep`): `__out = push(__out, elem)`.
                let kept = fb.new_block();
                fb.start(kept);
                self.emit_push_fold(fb, out, elem, push_fid, span);
                let kept_jump = fb.jump_later();
                // dropped arm (empty), then both arms converge on the increment.
                let dropped = fb.new_block();
                fb.start(dropped);
                let dropped_jump = fb.jump_later();
                let inc = fb.new_block();
                fb.start(inc);
                fb.resolve(keep_false, dropped);
                fb.resolve(kept_jump, inc);
                fb.resolve(dropped_jump, inc);
                self.emit_loop_increment(fb, i, head, span);
            }
            InlineIterKind::Fold => {
                // `acc = f(acc, elem)`.
                let fs = f.ok_or_else(|| self.iter_missing_fn(span))?;
                let acc = out;
                self.emit_indirect_call(fb, fs, &[acc, elem], span);
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(acc), span));
                self.emit_loop_increment(fb, i, head, span);
            }
            InlineIterKind::FoldR => {
                // `acc = f(elem, acc)` — the T/A argument order reversed
                // (D5); the loop index is decremented toward -1.
                let fs = f.ok_or_else(|| self.iter_missing_fn(span))?;
                let acc = out;
                self.emit_indirect_call(fb, fs, &[elem, acc], span);
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(acc), span));
                self.emit_loop_decrement(fb, i, head, span);
            }
            InlineIterKind::Take => {
                // pass the element through unchanged.
                self.emit_push_fold(fb, out, elem, push_fid, span);
                self.emit_loop_increment(fb, i, head, span);
            }
        }

        let end = fb.new_block();
        fb.start(end);
        fb.resolve(cond_false, end);
        // The loop's result: `__out` for array builders, `__acc` for fold.
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(out), span));
        Ok(())
    }

    /// Emit `<f(a1, …, an)>` leaving the result on the stack
    /// (`LoadFunc`-independent: `f` is a pre-stored function value).
    fn emit_indirect_call(
        &mut self,
        fb: &mut FnBuilder,
        f_slot: u16,
        arg_slots: &[u16],
        span: Span,
    ) {
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(f_slot), span));
        for a in arg_slots {
            fb.emit(MirInstr::new(MirInstrKind::LoadLocal(*a), span));
        }
        fb.emit(MirInstr::new(
            MirInstrKind::CallValue(arg_slots.len() as u8),
            span,
        ));
    }

    /// Emit `__acc = push(__acc, value_slot)`, rebinding the accumulator.
    fn emit_push_fold(
        &mut self,
        fb: &mut FnBuilder,
        acc: u16,
        value_slot: u16,
        push_fid: FuncId,
        span: Span,
    ) {
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(acc), span));
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(value_slot), span));
        fb.emit(MirInstr::new(MirInstrKind::Call(push_fid), span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(acc), span));
    }

    /// Emit `__i = __i + 1` and jump back to the head.
    fn emit_loop_increment(&mut self, fb: &mut FnBuilder, i: u16, head: BlockId, span: Span) {
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(i), span));
        fb.emit(MirInstr::new(MirInstrKind::ConstInt(1), span));
        fb.emit(MirInstr::new(MirInstrKind::IAdd, span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(i), span));
        fb.jump(head);
    }

    /// `foldr`'s backward step: `__i -= 1`, then re-enter the head block
    /// (0.0.6 T07). The head checks `0 <= __i`, so the loop ends after the
    /// index passes the array start.
    fn emit_loop_decrement(&mut self, fb: &mut FnBuilder, i: u16, head: BlockId, span: Span) {
        fb.emit(MirInstr::new(MirInstrKind::LoadLocal(i), span));
        fb.emit(MirInstr::new(MirInstrKind::ConstInt(1), span));
        fb.emit(MirInstr::new(MirInstrKind::ISub, span));
        fb.emit(MirInstr::new(MirInstrKind::StoreLocal(i), span));
        fb.jump(head);
    }

    /// Defensive: an inline helper that needs a function argument was called
    /// without one (a typeck-invariant break; typeck fixes the arity).
    fn iter_missing_fn(&self, span: Span) -> LowerError {
        LowerError::new(
            LowerErrorKind::UnsupportedFeature {
                feature: "std.collection.iter helper missing its function argument",
            },
            span,
        )
    }

    fn lower_if(&mut self, fb: &mut FnBuilder, e: &TypedExprIfHir) -> Result<(), LowerError> {
        // Layout: c0; then0; c1; then1; …; else-or-unit; M
        let mut cond_blocks: Vec<BlockId> = Vec::new();
        let mut branch_jumps: Vec<BlockId> = Vec::new();

        // cfg.rs §6.3 — a conditional's untaken edge falls through to the
        // *physically next* block, so the block ending in it must be last.
        // Spilling here is a no-op in the ordinary case and is what keeps the
        // layout correct when this `if` is emitted into a pre-created block
        // (`choose` arms create their bodies and the merge up front), where
        // the next physical block is some other arm's entry.
        fb.spill_for_fallthrough();

        self.lower_expr_into(fb, &e.condition)?;
        cond_blocks.push(fb.jump_if_false_later());

        let t0 = fb.new_block();
        fb.start(t0);
        self.lower_block(fb, &e.then_branch)?;
        branch_jumps.push(fb.jump_later());

        for (cond, body) in &e.elif_branches {
            let ci = fb.new_block();
            fb.start(ci);
            self.lower_expr_into(fb, cond)?;
            cond_blocks.push(fb.jump_if_false_later());
            let ti = fb.new_block();
            fb.start(ti);
            self.lower_block(fb, body)?;
            branch_jumps.push(fb.jump_later());
        }

        let eb = fb.new_block();
        fb.start(eb);
        match &e.else_branch {
            Some(b) => self.lower_block(fb, b)?,
            None => fb.emit(MirInstr::new(MirInstrKind::Unit, e.span)),
        }
        branch_jumps.push(fb.jump_later());

        let m = fb.new_block();
        fb.start(m);

        // Patch cond false-targets: c_i → next cond, last → else block.
        let mut targets: Vec<BlockId> = cond_blocks.iter().skip(1).copied().collect();
        targets.push(eb);
        for (c, t) in cond_blocks.iter().zip(targets) {
            fb.resolve(*c, t);
        }
        for j in branch_jumps {
            fb.resolve(j, m);
        }
        Ok(())
    }

    /// Lower `select { when ch … { body } … [otherwise { … }] }` (0.1.0 D-T06,
    /// D36 §3/§4, BYTECODE §5.25).
    ///
    /// The `Select(n, has_otherwise)` opcode itself polls the `n` handles,
    /// suspends inside the VM when no arm is ready and `otherwise` is absent (D-T08's
    /// multi-channel waiter registry), and pushes the winning `int` tag
    /// (`-1` when `otherwise` applies). Lowering therefore emits **no**
    /// `Suspend` instruction and keeps the tag on the stack as the select's
    /// value:
    ///
    /// - each test block runs `Dup; ConstInt(i); Eq; JumpIfFalse next_test`,
    ///   which consumes only the comparison bool so every path through the
    ///   test leaves `[..., tag]` on the stack;
    /// - a match's untaken (`JumpIfFalse`) edge falls through to the
    ///   physically adjacent arm block, which runs its `unit` body and
    ///   `Pop`s that `unit` before jumping to `merge` (still `[..., tag]`);
    /// - the last test block's default edge (`Jump`) targets the `otherwise`
    ///   block (`body` + `Pop` + `Jump(merge)`); without `otherwise` it jumps
    ///   to `merge` only as a defensive fallback — on a real no-ready poll
    ///   the VM's `Select` suspends and never returns `-1` (BYTECODE §5.25).
    fn lower_select(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprSelectHir,
    ) -> Result<(), LowerError> {
        let n = u16::try_from(e.arms.len()).map_err(|_| {
            LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "select with more than 65535 arms",
                },
                e.span,
            )
        })?;
        if n == 0 {
            // Parser (`SelectNeedsArm`) and typeck both require n ≥ 1.
            unreachable!("parser (SelectNeedsArm) and typeck enforce select n >= 1");
        }

        // `JumpIfFalse` below must fall through to its own arm block, never
        // to whatever follows a pre-created block (`if` / `choose` callers).
        fb.spill_for_fallthrough();
        for arm in &e.arms {
            // Declaration order: arm 0 deepest. Read-only handle load.
            self.lower_expr_into(fb, &arm.channel)?;
        }
        fb.emit(MirInstr::new(
            MirInstrKind::Select(n, e.otherwise.is_some()),
            e.span,
        ));

        let mut body_jumps: Vec<BlockId> = Vec::with_capacity(e.arms.len());
        for (i, arm) in e.arms.iter().enumerate() {
            fb.spill_for_fallthrough();
            fb.emit(MirInstr::new(MirInstrKind::Dup, e.span));
            fb.emit(MirInstr::new(MirInstrKind::ConstInt(i as i64), e.span));
            fb.emit(MirInstr::new(MirInstrKind::Eq, e.span));
            let cond = fb.jump_if_false_later();

            let arm_entry = fb.new_block();
            fb.start(arm_entry);
            self.lower_block(fb, &arm.body)?;
            fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
            body_jumps.push(fb.jump_later());

            let next_test = fb.new_block();
            fb.start(next_test);
            fb.resolve(cond, next_test);
        }

        let last_test = fb.current();
        let otherwise_part = match &e.otherwise {
            Some(otherwise) => {
                let ob = fb.new_block();
                fb.start(ob);
                self.lower_block(fb, otherwise)?;
                fb.emit(MirInstr::new(MirInstrKind::Pop, e.span));
                Some((ob, fb.jump_later()))
            }
            None => None,
        };
        // Allocate `merge` last so it is physically after `otherwise` and any
        // blocks its body created. Callers like `lower_if` emit a conditional
        // in the block `lower_select` leaves current without spilling again,
        // so `merge` itself must be the physically last block on return.
        let merge = fb.new_block();
        let default_target = match otherwise_part {
            Some((ob, j)) => {
                fb.resolve(j, merge);
                ob
            }
            None => merge,
        };
        fb.start(last_test);
        fb.jump(default_target);
        for j in body_jumps {
            fb.resolve(j, merge);
        }
        fb.start(merge);
        Ok(())
    }

    fn lower_choose(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprChooseHir,
    ) -> Result<(), LowerError> {
        if matches!(e.scrutinee.ty(), Type::Result(_, _)) {
            return self.lower_choose_result(fb, e);
        }
        if matches!(e.scrutinee.ty(), Type::Enum(_) | Type::App(_, _)) {
            return self.lower_choose_enum(fb, e);
        }

        // Generic choose (literals/idents, 0.0.7: or-patterns/type guards).
        self.lower_expr_into(fb, &e.scrutinee)?;
        let scr_span = e.scrutinee.span();
        let scr_ty = e.scrutinee.ty();

        let mut body_jumps: Vec<BlockId> = Vec::new();
        let mut pending: Vec<BlockId> = Vec::new();
        let mut chain_done = false;

        for arm in &e.arms {
            if chain_done {
                break;
            }
            // Expand arm pattern into alternatives (D6/D7).
            let pat = strip_type_guard(&arm.pattern);
            let alts: Vec<&TypedPatternHir> = match pat {
                TypedPatternHir::Or(parts, _) => parts.iter().map(strip_type_guard).collect(),
                other => vec![strip_type_guard(other)],
            };
            for alt_pat in &alts {
                match alt_pat {
                    TypedPatternHir::Literal(lit) => {
                        fb.emit(MirInstr::new(MirInstrKind::Dup, scr_span));
                        self.lower_expr_into(fb, lit)?;
                        fb.emit(MirInstr::new(MirInstrKind::Eq, scr_span));
                        pending.push(fb.jump_if_false_later());
                        if let Some(guard) = &arm.guard {
                            let g = fb.new_block();
                            fb.start(g);
                            self.lower_expr_into(fb, guard)?;
                            pending.push(fb.jump_if_false_later());
                        }
                        let ok = fb.new_block();
                        fb.start(ok);
                        fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                        self.lower_block(fb, &arm.body)?;
                        body_jumps.push(fb.jump_later());
                        // The equality and guard failures both retry at the
                        // next alternative's test point.
                        start_pending_block(fb, &mut pending);
                        // Next alternative of same or different arm starts at
                        // a new test point fed by pending failures.
                    }
                    TypedPatternHir::Ident { binding_id, .. } => {
                        let slot = self.slots.slot_for(*binding_id);
                        fb.emit(MirInstr::new(MirInstrKind::BindMatch(slot), scr_span));
                        match &arm.guard {
                            None => {
                                fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                                self.lower_block(fb, &arm.body)?;
                                body_jumps.push(fb.jump_later());
                                chain_done = true;
                            }
                            Some(guard) => {
                                self.lower_expr_into(fb, guard)?;
                                pending.push(fb.jump_if_false_later());
                                let ok = fb.new_block();
                                fb.start(ok);
                                fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                                self.lower_block(fb, &arm.body)?;
                                body_jumps.push(fb.jump_later());
                                // The guard failure retries at the next
                                // alternative's test point.
                                start_pending_block(fb, &mut pending);
                            }
                        }
                        if chain_done {
                            break;
                        }
                    }
                    TypedPatternHir::ResultCtor { span, .. } => {
                        // Defensive: typeck rejects an Ok/Err pattern against
                        // a non-Result scrutinee before lower sees it.
                        // (`ChooseResultNeedsOkErrArms` was retired in
                        // 0.0.9 T02 — exhaustive-choose errors for Result
                        // scrutinees come from typeck alone.)
                        return Err(LowerError::new(
                            LowerErrorKind::UnsupportedFeature {
                                feature: "`Ok`/`Err` pattern on a non-Result `choose`",
                            },
                            *span,
                        ));
                    }
                    TypedPatternHir::Enum { span, .. }
                    | TypedPatternHir::EnumVariant { span, .. } => {
                        return Err(LowerError::new(
                            LowerErrorKind::UnsupportedFeature {
                                feature: "enum variant pattern on a non-enum choose",
                            },
                            *span,
                        ));
                    }
                    TypedPatternHir::Or(..) | TypedPatternHir::TypeGuard { .. } => {
                        // Top-level or-patterns are flattened above and type
                        // guards stripped, so an `Or`/`TypeGuard` here is one
                        // nested directly inside a literal/ident alternative.
                        // The enum/Result payload paths lower that (the
                        // sub-pattern machinery is recursive); the generic
                        // chain does not, so it stays a defensive error.
                        return Err(LowerError::new(
                            LowerErrorKind::UnsupportedFeature {
                                feature: "nested or/type-guard in generic choose (0.0.7 T06)",
                            },
                            scr_span,
                        ));
                    }
                    // 0.1.0 board A (A-T10 D10, A-T12 convergence): the
                    // whole tuple pattern goes through the shared sub-pattern
                    // recursion — `TupleIs`, one `Dup; TuplePayload(i)` per
                    // position, the subject consumed on success — so a nested
                    // element pattern (`when (1, b)`, `when ((a, b), c)`)
                    // lowers exactly as it does in a destructuring statement.
                    // A tuple has no discriminant, so the element patterns
                    // carry the only failure edge; the recursion matches a
                    // *copy* so the parked scrutinee survives for the retry
                    // point, which is also where a guard failure retries —
                    // both drain into `next_test`.
                    TypedPatternHir::Tuple(elems, pspan) => {
                        // An all-irrefutable guard-free tuple matches every
                        // value, so it ends the chain exactly like the `Ident`
                        // arm (`is_irrefutable` mirrors typeck's rule).
                        let ends_chain = arm.guard.is_none()
                            && elems.iter().all(TypedPatternHir::is_irrefutable);
                        let next_test = fb.new_block();
                        let fail = FailEdge {
                            on_fail: next_test,
                            extra_below: 0,
                        };
                        fb.emit(MirInstr::new(dup_kind(&scr_ty), scr_span));
                        self.lower_subpattern_match(fb, alt_pat, &scr_ty, &fail, *pspan)?;
                        match &arm.guard {
                            None => {
                                fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                                self.lower_block(fb, &arm.body)?;
                                body_jumps.push(fb.jump_later());
                            }
                            Some(guard) => {
                                self.lower_expr_into(fb, guard)?;
                                // The guard's untaken (matching) edge has to
                                // land on `ok`, so the condition block must be
                                // physically last — `next_test` was created
                                // ahead of the pattern's emission.
                                fb.spill_for_fallthrough();
                                pending.push(fb.jump_if_false_later());
                                let ok = fb.new_block();
                                fb.start(ok);
                                fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                                self.lower_block(fb, &arm.body)?;
                                body_jumps.push(fb.jump_later());
                                // A guard failure retries at the next test
                                // point with the parked scrutinee intact.
                            }
                        }
                        fb.start(next_test);
                        for j in pending.drain(..) {
                            fb.resolve(j, next_test);
                        }
                        if ends_chain {
                            // Nothing can jump to the retry point, so it
                            // carries the chain's all-alternatives-failed
                            // tail and the chain ends in this arm.
                            fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                            fb.emit(MirInstr::new(MirInstrKind::Unit, scr_span));
                            body_jumps.push(fb.jump_later());
                            chain_done = true;
                            break;
                        }
                    }
                    TypedPatternHir::Error => {
                        return Err(LowerError::new(
                            LowerErrorKind::UnsupportedFeature {
                                feature: "error-recovery pattern in choose",
                            },
                            arm.body.span,
                        ));
                    }
                }
            }
        }

        // Every alternative resolved its own failure jumps into the next
        // test point, so nothing is pending here — a taken ident arm ends
        // the chain without failure edges.
        debug_assert!(
            pending.is_empty(),
            "each alternative resolves the failure jumps it creates"
        );
        if !chain_done {
            // All alternatives failed: pop the scrutinee, yield unit.
            fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
            fb.emit(MirInstr::new(MirInstrKind::Unit, scr_span));
            body_jumps.push(fb.jump_later());
        }

        let m = fb.new_block();
        fb.start(m);
        for j in body_jumps {
            fb.resolve(j, m);
        }
        Ok(())
    }

    /// Lower a `choose` on a Result scrutinee (0.0.2 U06, generalized in
    /// 0.0.7 T06; 0.0.9 T02/D2 accepts `otherwise` and general arms).
    ///
    /// Arms are partitioned into `Ok`-ctor attempts, `Err`-ctor attempts and
    /// the always-matching `otherwise` fallback (a guard-free wildcard
    /// ident — the same predicate typeck's exhaustiveness check uses). A
    /// top-level or-pattern arm expands into one attempt per alternative.
    /// When several always-matching arms are present the first one wins (the
    /// scalar path's sequential first-match semantics); later duplicates are
    /// dead arms. Exhaustiveness is typeck's verdict, so an empty chain is
    /// legal: its single attempt block is the defensive tail.
    fn lower_choose_result(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprChooseHir,
    ) -> Result<(), LowerError> {
        let mut ok_arms: Vec<ResultAttempt> = Vec::new();
        let mut err_arms: Vec<ResultAttempt> = Vec::new();
        let mut fallback: Option<&TypedChooseArmHir> = None;
        for arm in &e.arms {
            match &arm.pattern {
                TypedPatternHir::ResultCtor { ctor, .. } => {
                    let attempt = ResultAttempt {
                        pattern: &arm.pattern,
                        guard: arm.guard.as_deref(),
                        body: &arm.body,
                    };
                    push_attempt_by_ctor(*ctor, attempt, &mut ok_arms, &mut err_arms);
                }
                TypedPatternHir::Or(alts, _) => {
                    for alt in alts {
                        let attempt = ResultAttempt {
                            pattern: alt,
                            guard: arm.guard.as_deref(),
                            body: &arm.body,
                        };
                        match alt {
                            TypedPatternHir::ResultCtor { ctor, .. } => {
                                push_attempt_by_ctor(*ctor, attempt, &mut ok_arms, &mut err_arms);
                            }
                            // A non-ctor alternative cannot match a Result
                            // value; typeck rejects the pattern before lower.
                            _ => {
                                return Err(LowerError::new(
                                    LowerErrorKind::UnsupportedFeature {
                                        feature: "non-`Ok`/`Err` alternative in a Result `choose` or-arm",
                                    },
                                    alt.span(),
                                ));
                            }
                        }
                    }
                }
                TypedPatternHir::Ident { .. }
                    if arm.guard.is_none() && arm.pattern.is_wildcard() =>
                {
                    // First always-matching arm wins — the scalar path's
                    // sequential first-match semantics; a later duplicate is
                    // a dead arm whose body is never emitted.
                    if fallback.is_none() {
                        fallback = Some(arm);
                    }
                }
                _ => {
                    return Err(LowerError::new(
                        LowerErrorKind::UnsupportedFeature {
                            feature: "unsupported arm shape in a Result `choose`: only `Ok`/`Err` constructor arms, or-patterns of them, and a guard-free `_`/`otherwise` are supported",
                        },
                        choose_arm_span(arm),
                    ));
                }
            }
        }

        // Simple fast path: no fallback, both chains non-empty, every
        // attempt an unguarded ctor with a plain Ident payload. (0.0.6/U06
        // structure is preserved for exactly the shape it was built for.)
        let flat_ident_payload = |a: &ResultAttempt| {
            a.guard.is_none()
                && matches!(
                    a.pattern,
                    TypedPatternHir::ResultCtor { payload, .. }
                        if matches!(payload.as_ref(), TypedPatternHir::Ident { .. })
                )
        };
        let simple = fallback.is_none()
            && !ok_arms.is_empty()
            && !err_arms.is_empty()
            && ok_arms
                .iter()
                .chain(err_arms.iter())
                .all(flat_ident_payload);

        self.lower_expr_into(fb, &e.scrutinee)?;
        // The `IsErr` conditional's untaken (Ok) edge falls through to a
        // block created below (the simple path's first arm block; the general
        // path's pre-created `ok_entry`). When the prologue lands in a
        // pre-existing block — a second `choose` in the same body emits into
        // the first one's merge, and a nested `choose` scrutinee ends in its
        // own merge — earlier constructs' not-yet-started blocks can sit
        // physically between, so spill into a fresh physically-last tail
        // first (a plain `Jump`, depth-preserving). A no-op when the current
        // block is already last (the common single-choose shape).
        fb.spill_for_fallthrough();
        let dk = dup_kind(&e.scrutinee.ty());
        fb.emit(MirInstr::new(dk.clone(), e.scrutinee.span()));
        fb.emit(MirInstr::new(MirInstrKind::IsErr, e.scrutinee.span()));
        let jump_err = fb.jump_if_true_later();

        if simple {
            // Preserve 0.0.6/U06 structure for compatibility. Both chains
            // are non-empty and every attempt is an unguarded ctor with a
            // plain Ident payload (gated above), so `first_err` is set.
            let mut ok_jumps: Vec<BlockId> = Vec::new();
            for attempt in &ok_arms {
                let TypedPatternHir::ResultCtor { payload, span, .. } = attempt.pattern else {
                    unreachable!("simple attempts are ResultCtor");
                };
                let TypedPatternHir::Ident { binding_id, .. } = payload.as_ref() else {
                    unreachable!("simple payloads are Ident");
                };
                let slot = self.slots.slot_for(*binding_id);
                let arm_ok = fb.new_block();
                fb.start(arm_ok);
                fb.emit(MirInstr::new(MirInstrKind::UnwrapOk, *span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), *span));
                self.lower_block(fb, attempt.body)?;
                ok_jumps.push(fb.jump_later());
            }

            let mut err_jumps: Vec<BlockId> = Vec::new();
            let mut first_err: Option<BlockId> = None;
            for attempt in &err_arms {
                let TypedPatternHir::ResultCtor { payload, span, .. } = attempt.pattern else {
                    unreachable!("simple attempts are ResultCtor");
                };
                let TypedPatternHir::Ident { binding_id, .. } = payload.as_ref() else {
                    unreachable!("simple payloads are Ident");
                };
                let slot = self.slots.slot_for(*binding_id);
                let arm_err = fb.new_block();
                if first_err.is_none() {
                    first_err = Some(arm_err);
                }
                fb.start(arm_err);
                fb.emit(MirInstr::new(MirInstrKind::UnwrapErr, *span));
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), *span));
                self.lower_block(fb, attempt.body)?;
                err_jumps.push(fb.jump_later());
            }

            let merge = fb.new_block();
            fb.start(merge);
            for j in ok_jumps {
                fb.resolve(j, merge);
            }
            for j in err_jumps {
                fb.resolve(j, merge);
            }
            let Some(first_err) = first_err else {
                // The `simple` gate above guarantees a non-empty err chain.
                unreachable!("err chain is non-empty, so first_err is set");
            };
            fb.resolve(jump_err, first_err);
            return Ok(());
        }

        // General path: nested payloads / guards / multiple arms per ctor /
        // or-arms / `otherwise`. Fallthrough (IsErr false) goes to ok_entry
        // (must be physically next).
        let scr_ty = e.scrutinee.ty();

        // ok_entry must be physically next after the IsErr conditional: its
        // untaken (Ok) edge falls through. The attempt chains and merge are
        // pre-created afterwards (entered only via explicit edges).
        let ok_entry = fb.new_block();

        // Pre-create the attempt chains and merge so failure edges have targets.
        // Each chain is `arms.len()` attempt blocks plus the defensive tail.
        // 0.0.9 T02 (D2): with `otherwise`, the tails route into one shared
        // fallback block (created here so the tail edges have a target); the
        // body is emitted after both chains are lowered.
        let ok_attempts: Vec<BlockId> = (0..=ok_arms.len()).map(|_| fb.new_block()).collect();
        let err_attempts: Vec<BlockId> = (0..=err_arms.len()).map(|_| fb.new_block()).collect();
        let merge = fb.new_block();
        let fallback_block = fallback.map(|_| fb.new_block());
        let tail = ResultChainTail {
            merge,
            fallback: fallback_block,
        };

        fb.start(ok_entry);
        let ok_inner_ty = result_payload_ty(&scr_ty, ResultCtor::Ok);
        fb.emit(MirInstr::new(MirInstrKind::UnwrapOk, e.scrutinee.span()));
        fb.jump(ok_attempts[0]);
        self.lower_result_ctor_arms(
            fb,
            &ok_arms,
            &ok_inner_ty,
            &ok_attempts,
            &tail,
            e.scrutinee.span(),
        )?;

        // Err side
        let err_entry = fb.new_block();
        fb.resolve(jump_err, err_entry);
        fb.start(err_entry);
        let err_inner_ty = result_payload_ty(&scr_ty, ResultCtor::Err);
        fb.emit(MirInstr::new(MirInstrKind::UnwrapErr, e.scrutinee.span()));
        fb.jump(err_attempts[0]);
        self.lower_result_ctor_arms(
            fb,
            &err_arms,
            &err_inner_ty,
            &err_attempts,
            &tail,
            e.scrutinee.span(),
        )?;

        // The shared `otherwise` body (0.0.9 T02, D2): each chain's tail
        // popped its parked payload before jumping here, so the body runs at
        // the function's base stack depth from either side.
        if let (Some(arm), Some(fblk)) = (fallback, fallback_block) {
            fb.start(fblk);
            self.lower_block(fb, &arm.body)?;
            fb.jump(merge);
        }

        fb.start(merge);
        Ok(())
    }

    /// Try arms for one Result constructor in order against the unwrapped
    /// payload parked on the stack. Each attempt works on a `Dup`/`DupDeep`
    /// copy so a pattern or guard failure leaves the payload parked for the
    /// next arm; the parked payload is popped only when an arm is taken.
    /// `attempts` holds one block per arm plus the tail (index `arms.len()`).
    /// With `otherwise` (`fallback_block`, 0.0.9 T02/D2) the tail is the
    /// fallback's entry edge — the parked payload is popped first, then the
    /// shared fallback block runs the body. Without it, typeck guarantees
    /// exhaustiveness, so the tail is defensive-only: pop the payload and
    /// yield unit.
    fn lower_result_ctor_arms(
        &mut self,
        fb: &mut FnBuilder,
        arms: &[ResultAttempt],
        payload_ty: &Type,
        attempts: &[BlockId],
        tail: &ResultChainTail,
        span: Span,
    ) -> Result<(), LowerError> {
        for (i, arm) in arms.iter().enumerate() {
            let on_fail = attempts[i + 1];
            fb.start(attempts[i]);
            self.lower_result_single_arm(fb, arm, payload_ty, tail.merge, on_fail)?;
        }
        fb.start(attempts[arms.len()]);
        fb.emit(MirInstr::new(MirInstrKind::Pop, span));
        if let Some(fblk) = tail.fallback {
            fb.jump(fblk);
        } else {
            fb.emit(MirInstr::new(MirInstrKind::Unit, span));
            fb.jump(tail.merge);
        }
        Ok(())
    }

    /// One attempt of a Result ctor arm. Entry: the payload parked on the
    /// stack. A taken arm pops it before the body; a failed attempt leaves it
    /// parked and jumps to `on_fail` (the next attempt).
    fn lower_result_single_arm(
        &mut self,
        fb: &mut FnBuilder,
        arm: &ResultAttempt,
        payload_ty: &Type,
        merge: BlockId,
        on_fail: BlockId,
    ) -> Result<(), LowerError> {
        let (payload_pat, span) = match arm.pattern {
            TypedPatternHir::ResultCtor { payload, span, .. } => (payload.as_ref(), *span),
            // Or-arm alternatives are pre-filtered to ResultCtor shapes by
            // the partition in `lower_choose_result`.
            _ => unreachable!("result ctor attempts are pre-filtered"),
        };
        let pat = strip_type_guard(payload_pat);
        if arm.guard.is_none()
            && let TypedPatternHir::Ident { binding_id, .. } = pat
        {
            // Fast path: an unguarded ident always matches — bind the
            // parked payload (consumed) and run the body.
            let slot = self.slots.slot_for(*binding_id);
            fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), span));
            self.lower_block(fb, arm.body)?;
            fb.jump(merge);
            return Ok(());
        }

        // General attempt: match a copy of the payload; `lower_subpattern_match`
        // consumes the copy on both of its exits, leaving the payload parked.
        fb.emit(MirInstr::new(dup_kind(payload_ty), span));
        let pattern_fail = fb.new_block();
        let fail = FailEdge {
            on_fail: pattern_fail,
            extra_below: 0,
        };
        self.lower_subpattern_match(fb, payload_pat, payload_ty, &fail, span)?;
        if let Some(guard) = arm.guard {
            fb.spill_for_fallthrough();
            self.lower_expr_into(fb, guard)?;
            let guard_fail = fb.jump_if_false_later();
            fb.resolve(guard_fail, on_fail);
            let guard_pass = fb.new_block();
            fb.start(guard_pass);
            fb.emit(MirInstr::new(MirInstrKind::Pop, span));
        } else {
            fb.emit(MirInstr::new(MirInstrKind::Pop, span));
        }
        self.lower_block(fb, arm.body)?;
        fb.jump(merge);
        // Pattern mismatch: the copy is cleaned up, the payload is still parked.
        fb.start(pattern_fail);
        fb.jump(on_fail);
        Ok(())
    }

    /// Lower a `choose` on an enum scrutinee (0.0.6 T05, generalized in 0.0.7 T06).
    fn lower_choose_enum(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprChooseHir,
    ) -> Result<(), LowerError> {
        let scr_ty = e.scrutinee.ty();
        let scr = EnumScr {
            ty: &scr_ty,
            span: e.scrutinee.span(),
            dup: dup_kind(&scr_ty),
        };

        let mut alts: Vec<Alt<'_>> = Vec::new();
        let mut fallback: Option<&TypedChooseArmHir> = None;
        for (arm_index, arm) in e.arms.iter().enumerate() {
            let p = strip_type_guard(&arm.pattern);
            match p {
                TypedPatternHir::Enum { .. } | TypedPatternHir::EnumVariant { .. } => {
                    alts.push(Alt {
                        pat: &arm.pattern,
                        guard: arm.guard.as_deref(),
                        arm_index,
                    });
                }
                TypedPatternHir::Or(parts, _) => {
                    for part in parts {
                        alts.push(Alt {
                            pat: part,
                            guard: arm.guard.as_deref(),
                            arm_index,
                        });
                    }
                }
                _ => fallback = Some(arm),
            }
        }

        if alts.is_empty() {
            return Err(LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "enum choose with no variant arms",
                },
                e.span,
            ));
        }

        // Simple 0.0.6-compatible mode preserves the existing test block
        // layout: it applies when every non-fallback arm is a single variant
        // alternative (no or-expansion) with flat ident payloads.
        let simple_mode = {
            let variant_arm_count = e
                .arms
                .iter()
                .filter(|a| {
                    matches!(
                        strip_type_guard(&a.pattern),
                        TypedPatternHir::Enum { .. } | TypedPatternHir::EnumVariant { .. }
                    )
                })
                .count();
            let mut simple = alts.len() == variant_arm_count;
            if simple {
                for alt in &alts {
                    let p = strip_type_guard(alt.pat);
                    match p {
                        TypedPatternHir::EnumVariant { .. } => {}
                        TypedPatternHir::Enum { payloads, .. } => {
                            if !payloads.iter().all(|sp| {
                                matches!(strip_type_guard(sp), TypedPatternHir::Ident { .. })
                            }) {
                                simple = false;
                                break;
                            }
                        }
                        _ => {
                            simple = false;
                            break;
                        }
                    }
                }
            }
            simple
        };

        if simple_mode {
            return self.lower_choose_enum_simple(fb, e, scr.span, scr.dup);
        }
        self.lower_choose_enum_general(fb, e, &alts, fallback, &scr)
    }

    /// 0.0.6-compatible simple enum choose lowering (flat ident payloads, no
    /// or-patterns). Preserves the block layout expected by existing tests.
    fn lower_choose_enum_simple(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprChooseHir,
        scr_span: Span,
        dk: MirInstrKind,
    ) -> Result<(), LowerError> {
        let mut variant_arms: Vec<&TypedChooseArmHir> = Vec::new();
        let mut fallback: Option<&TypedChooseArmHir> = None;
        for arm in &e.arms {
            let p = strip_type_guard(&arm.pattern);
            match p {
                TypedPatternHir::Enum { .. } | TypedPatternHir::EnumVariant { .. } => {
                    variant_arms.push(arm)
                }
                _ => fallback = Some(arm),
            }
        }
        let n = variant_arms.len();
        let dup = || dk.clone();

        let test_blocks: Vec<BlockId> = (0..n).map(|_| fb.new_block()).collect();
        let fallback_blk = fb.new_block();
        let mut body_blocks: Vec<BlockId> = Vec::with_capacity(n);
        let mut guard_ok: Vec<Option<BlockId>> = Vec::with_capacity(n);
        for arm in &variant_arms {
            body_blocks.push(fb.new_block());
            guard_ok.push(if arm.guard.is_some() {
                Some(fb.new_block())
            } else {
                None
            });
        }
        let merge = fb.new_block();

        self.lower_expr_into(fb, &e.scrutinee)?;
        fb.jump(test_blocks[0]);

        for i in 0..n {
            let pat = strip_type_guard(&variant_arms[i].pattern);
            let v = match pat {
                TypedPatternHir::Enum { variant_index, .. }
                | TypedPatternHir::EnumVariant { variant_index, .. } => *variant_index,
                // `variant_arms` holds only Enum/EnumVariant patterns (the
                // pre-filter above pushed exactly those).
                _ => unreachable!("variant arm patterns are pre-filtered to Enum/EnumVariant"),
            };
            fb.start(test_blocks[i]);
            fb.emit(MirInstr::new(dup(), scr_span));
            fb.emit(MirInstr::new(MirInstrKind::EnumIs(v), scr_span));
            let j = fb.jump_if_true_later();
            fb.resolve(j, body_blocks[i]);
        }

        fb.start(fallback_blk);
        fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
        match fallback {
            Some(arm) => self.lower_block(fb, &arm.body)?,
            None => fb.emit(MirInstr::new(MirInstrKind::Unit, scr_span)),
        }
        fb.jump(merge);

        for i in 0..n {
            let arm = variant_arms[i];
            fb.start(body_blocks[i]);
            let next_test = if i + 1 < n {
                test_blocks[i + 1]
            } else {
                fallback_blk
            };
            let pat = strip_type_guard(&arm.pattern);
            match (pat, &arm.guard) {
                (
                    TypedPatternHir::Enum {
                        payloads,
                        variant_index,
                        span,
                        ..
                    },
                    Some(guard),
                ) => {
                    self.emit_enum_payload_stores(
                        fb,
                        *variant_index,
                        payloads,
                        *span,
                        dk.clone(),
                        true,
                    );
                    self.lower_expr_into(fb, guard)?;
                    let j = fb.jump_if_false_later();
                    fb.resolve(j, next_test);
                }
                (
                    TypedPatternHir::Enum {
                        payloads,
                        variant_index,
                        span,
                        ..
                    },
                    None,
                ) => {
                    self.emit_enum_payload_stores(
                        fb,
                        *variant_index,
                        payloads,
                        *span,
                        dk.clone(),
                        false,
                    );
                    self.lower_block(fb, &arm.body)?;
                    fb.jump(merge);
                }
                (TypedPatternHir::EnumVariant { .. }, Some(guard)) => {
                    self.lower_expr_into(fb, guard)?;
                    let j = fb.jump_if_false_later();
                    fb.resolve(j, next_test);
                }
                (TypedPatternHir::EnumVariant { .. }, None) => {
                    fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                    self.lower_block(fb, &arm.body)?;
                    fb.jump(merge);
                }
                // `variant_arms` holds only Enum/EnumVariant patterns (the
                // pre-filter at the top of this function pushed exactly
                // those), so the (pattern, guard) matrix is exhaustive.
                _ => unreachable!("variant arm patterns are pre-filtered to Enum/EnumVariant"),
            }
        }

        for i in 0..n {
            if let Some(gb) = guard_ok[i] {
                fb.start(gb);
                fb.emit(MirInstr::new(MirInstrKind::Pop, scr_span));
                self.lower_block(fb, &variant_arms[i].body)?;
                fb.jump(merge);
            }
        }

        fb.start(merge);
        Ok(())
    }

    fn emit_enum_payload_stores(
        &mut self,
        fb: &mut FnBuilder,
        variant_index: u32,
        payloads: &[TypedPatternHir],
        span: Span,
        dk: MirInstrKind,
        staged: bool,
    ) {
        let n = payloads.len();
        for (i, p) in payloads.iter().enumerate() {
            let p = strip_type_guard(p);
            let binding_id = match p {
                TypedPatternHir::Ident { binding_id, .. } => *binding_id,
                _ => unreachable!("simple mode requires ident payloads"),
            };
            let slot = self.slots.slot_for(binding_id);
            let last = i + 1 == n;
            if staged || !last {
                fb.emit(MirInstr::new(dk.clone(), span));
            }
            fb.emit(MirInstr::new(
                MirInstrKind::EnumPayload(variant_index, i as u16),
                span,
            ));
            fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), span));
        }
    }

    fn lower_choose_enum_general<'b>(
        &mut self,
        fb: &mut FnBuilder,
        e: &TypedExprChooseHir,
        alts: &[Alt<'b>],
        fallback: Option<&TypedChooseArmHir>,
        scr: &EnumScr,
    ) -> Result<(), LowerError> {
        use std::collections::HashMap;
        // Body blocks are shared by all alternatives of one arm (or-pattern).
        let mut arm_body_blk: HashMap<usize, BlockId> = HashMap::new();
        let mut seen_arms: Vec<usize> = Vec::new();
        for alt in alts {
            let idx = alt.arm_index;
            if !seen_arms.contains(&idx) {
                seen_arms.push(idx);
                arm_body_blk.insert(idx, fb.new_block());
            }
        }
        let fallback_blk = fb.new_block();
        let merge = fb.new_block();

        self.lower_expr_into(fb, &e.scrutinee)?;
        let alt_test_blks: Vec<BlockId> = alts.iter().map(|_| fb.new_block()).collect();
        fb.jump(alt_test_blks[0]);

        for (i, alt) in alts.iter().enumerate() {
            fb.start(alt_test_blks[i]);
            let next_fail = if i + 1 < alts.len() {
                alt_test_blks[i + 1]
            } else {
                fallback_blk
            };
            let pat = strip_type_guard(alt.pat);
            self.lower_enum_alt_match(fb, pat, alt, scr, &arm_body_blk, next_fail)?;
        }

        fb.start(fallback_blk);
        fb.emit(MirInstr::new(MirInstrKind::Pop, scr.span));
        match fallback {
            Some(arm) => self.lower_block(fb, &arm.body)?,
            None => fb.emit(MirInstr::new(MirInstrKind::Unit, scr.span)),
        }
        fb.jump(merge);

        for &idx in &seen_arms {
            let bblk = arm_body_blk[&idx];
            fb.start(bblk);
            self.lower_block(fb, &e.arms[idx].body)?;
            fb.jump(merge);
        }

        fb.start(merge);
        Ok(())
    }

    /// One flattened enum alternative: test the variant on a copy of the parked
    /// scrutinee (`Dup; EnumIs`, both edges pop the bool), extract payloads on
    /// match, evaluate the arm guard (if any) with the scrutinee still parked,
    /// and only pop the scrutinee once the arm is definitely taken. Every
    /// failure edge (variant mismatch, payload sub-pattern mismatch, guard
    /// failure) lands on `next_fail` with the parked scrutinee intact.
    fn lower_enum_alt_match<'b>(
        &mut self,
        fb: &mut FnBuilder,
        pat: &TypedPatternHir,
        alt: &Alt<'b>,
        scr: &EnumScr,
        arm_body_blk: &std::collections::HashMap<usize, BlockId>,
        next_fail: BlockId,
    ) -> Result<(), LowerError> {
        let aidx = alt.arm_index;
        let (variant_index, payloads_opt, pspan) = match pat {
            TypedPatternHir::Enum {
                variant_index,
                payloads,
                span,
                ..
            } => (*variant_index, Some(payloads.as_slice()), *span),
            TypedPatternHir::EnumVariant {
                variant_index,
                span,
                ..
            } => (*variant_index, None, *span),
            _ => unreachable!("enum alt must be Enum/EnumVariant"),
        };

        fb.spill_for_fallthrough();
        fb.emit(MirInstr::new(scr.dup.clone(), scr.span));
        fb.emit(MirInstr::new(MirInstrKind::EnumIs(variant_index), pspan));
        let fail_jmp = fb.jump_if_false_later();

        let matched_blk = fb.new_block();
        fb.start(matched_blk);

        if let Some(payloads) = payloads_opt {
            // The parked scrutinee is shared by every alternative: a payload
            // sub-pattern mismatch cleans up only the extracted payload, and
            // the scrutinee stays parked for `next_fail` (hence `extra_below:
            // 0` — the scrutinee is not part of the cleanup).
            let fail = FailEdge {
                on_fail: next_fail,
                extra_below: 0,
            };
            self.lower_enum_payloads(fb, scr, pspan, variant_index, payloads, &fail)?;
        }

        // The pre-pass created one shared body block per arm with variant
        // alternatives, and every alternative carries a valid `arm_index`.
        let Some(&bblk) = arm_body_blk.get(&aidx) else {
            unreachable!("arm body block is pre-created for every alternative's arm index");
        };
        if let Some(guard) = alt.guard {
            // Guard failure retries the next alternative with the scrutinee
            // parked; guard success pops it and runs the shared arm body.
            fb.spill_for_fallthrough();
            self.lower_expr_into(fb, guard)?;
            let gf = fb.jump_if_false_later();
            fb.resolve(gf, next_fail);
            let guard_pass = fb.new_block();
            fb.start(guard_pass);
            fb.emit(MirInstr::new(MirInstrKind::Pop, scr.span));
            fb.jump(bblk);
        } else {
            fb.emit(MirInstr::new(MirInstrKind::Pop, scr.span));
            fb.jump(bblk);
        }

        fb.resolve(fail_jmp, next_fail);
        Ok(())
    }

    /// Extract and match every payload of a matched enum variant against the
    /// value on top of the stack (the parked
    /// `scr`). Each extraction is `dup; EnumPayload(v, i)`, and the
    /// sub-pattern recursion runs with `fail` as given: `fail.extra_below`
    /// must already account for whether the parked subject is consumed by
    /// this match (popped on success — then a payload mismatch has to clean
    /// it up on the way to `fail.on_fail`) or *shared* — the `choose`-level
    /// scrutinee every alternative tests against, which must survive a
    /// payload mismatch. The two call sites below wrap `fail` accordingly.
    fn lower_enum_payloads(
        &mut self,
        fb: &mut FnBuilder,
        scr: &EnumScr,
        span: Span,
        variant_index: u32,
        payloads: &[TypedPatternHir],
        fail: &FailEdge,
    ) -> Result<(), LowerError> {
        for (i, subpat) in payloads.iter().enumerate() {
            fb.emit(MirInstr::new(scr.dup.clone(), span));
            let pty = enum_payload_ty(&self.lcx.enum_payloads, scr.ty, variant_index, i);
            fb.emit(MirInstr::new(
                MirInstrKind::EnumPayload(variant_index, i as u16),
                span,
            ));
            self.lower_subpattern_match(fb, subpat, &pty, fail, span)?;
        }
        Ok(())
    }

    /// Match `pat` against the value on top of the stack (the subject).
    ///
    /// Contract (0.0.7 T06): on **success** the subject is consumed (bindings
    /// stored into their slots) and emission continues in the current block;
    /// on **failure** control jumps to `fail.on_fail` with the subject and its
    /// temporary copies popped, plus `fail.extra_below` re-parked values
    /// (nested extraction subjects) above the caller's base cleaned up — so
    /// the failure target always sees exactly the stack it expects.
    ///
    /// Every conditional here is preceded by [`FnBuilder::spill_for_fallthrough`]
    /// so its untaken edge lands on the continuation block created right after
    /// it, regardless of blocks the caller pre-created.
    fn lower_subpattern_match(
        &mut self,
        fb: &mut FnBuilder,
        pat: &TypedPatternHir,
        subject_ty: &Type,
        fail: &FailEdge,
        span: Span,
    ) -> Result<(), LowerError> {
        let on_fail = fail.on_fail;
        let pat = strip_type_guard(pat);
        match pat {
            TypedPatternHir::Ident { binding_id, .. } => {
                let slot = self.slots.slot_for(*binding_id);
                fb.emit(MirInstr::new(MirInstrKind::StoreLocal(slot), span));
                Ok(())
            }
            TypedPatternHir::Literal(lit) => emit_leaf_test(fb, span, fail, |fb| {
                fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                self.lower_expr_into(fb, lit)?;
                fb.emit(MirInstr::new(MirInstrKind::Eq, span));
                Ok(fb.jump_if_false_later())
            }),
            TypedPatternHir::EnumVariant {
                variant_index,
                span: pspan,
                ..
            } => emit_leaf_test(fb, span, fail, |fb| {
                fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                fb.emit(MirInstr::new(MirInstrKind::EnumIs(*variant_index), *pspan));
                Ok(fb.jump_if_false_later())
            }),
            TypedPatternHir::Enum {
                variant_index,
                payloads,
                span: pspan,
                ..
            } => {
                fb.spill_for_fallthrough();
                fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                fb.emit(MirInstr::new(MirInstrKind::EnumIs(*variant_index), *pspan));
                let fail_jmp = fb.jump_if_false_later();
                // match falls through: extract each payload from the parked
                // subject and match it. Failure of a payload sub-pattern pops
                // the payload, the parked subject, and everything below it
                // (`extra_below + 1`), landing on `on_fail` directly.
                let mblk = fb.new_block();
                fb.start(mblk);
                let inner_scr = EnumScr {
                    ty: subject_ty,
                    span: *pspan,
                    dup: dup_kind(subject_ty),
                };
                // The parked subject is this match's own value (popped on
                // success below), so a payload sub-pattern mismatch must
                // clean it up too — hence `extra_below + 1`. (The choose-level
                // call site passes its `fail` unwrapped: its scrutinee is
                // shared and survives.)
                let owned_fail = FailEdge {
                    on_fail: fail.on_fail,
                    extra_below: fail.extra_below + 1,
                };
                self.lower_enum_payloads(
                    fb,
                    &inner_scr,
                    *pspan,
                    *variant_index,
                    payloads,
                    &owned_fail,
                )?;
                fb.emit(MirInstr::new(MirInstrKind::Pop, *pspan));
                let cont = fb.new_block();
                fb.jump(cont);
                // fail
                let fblk = fail_cleanup_block(fb, *pspan, fail);
                fb.resolve(fail_jmp, fblk);
                fb.start(cont);
                Ok(())
            }
            TypedPatternHir::ResultCtor {
                ctor,
                payload,
                span: pspan,
                ..
            } => {
                // Test Ok/Err on a copy of the subject and unwrap it; the
                // unwrap consumes the copy, so the payload's failure edge
                // keeps the same cleanup count. `IsErr`-true jumps: to the
                // matched block for `Err`, to the failure block for `Ok` —
                // so the conditional's untaken edge (fallthrough) lands on
                // the failure block for `Err` and on the matched block for
                // `Ok`, which fixes the physical block order.
                let is_err = matches!(ctor, ResultCtor::Err);
                let inner_ty = result_payload_ty(subject_ty, *ctor);
                let cont = fb.new_block();
                fb.spill_for_fallthrough();
                fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                fb.emit(MirInstr::new(MirInstrKind::IsErr, span));
                let is_err_jmp = fb.jump_if_true_later();
                let (mblk, fblk) = if is_err {
                    let fblk = fail_cleanup_block(fb, span, fail);
                    let mblk = fb.new_block();
                    fb.start(mblk);
                    fb.emit(MirInstr::new(MirInstrKind::UnwrapErr, *pspan));
                    self.lower_subpattern_match(fb, payload, &inner_ty, fail, *pspan)?;
                    (mblk, fblk)
                } else {
                    let mblk = fb.new_block();
                    fb.start(mblk);
                    fb.emit(MirInstr::new(MirInstrKind::UnwrapOk, *pspan));
                    self.lower_subpattern_match(fb, payload, &inner_ty, fail, *pspan)?;
                    let fblk = fail_cleanup_block(fb, span, fail);
                    (mblk, fblk)
                };
                fb.jump(cont);
                if is_err {
                    fb.resolve(is_err_jmp, mblk);
                } else {
                    fb.resolve(is_err_jmp, fblk);
                }
                fb.start(cont);
                Ok(())
            }
            TypedPatternHir::Or(alts, _) => {
                // Each alternative is tested against its own copy of the subject;
                // a non-last alternative's failure retries with the subject intact,
                // the last one's failure propagates to `on_fail` (subject + parked
                // values cleaned). Success of any alternative converges on `cont`
                // with the subject still on top, popped there (consumed).
                let cont = fb.new_block();
                let n = alts.len();
                for (i, alt) in alts.iter().enumerate() {
                    let last = i + 1 == n;
                    let next_alt = if last { on_fail } else { fb.new_block() };
                    fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                    let alt_fail = FailEdge {
                        on_fail: next_alt,
                        extra_below: if last { fail.extra_below + 1 } else { 0 },
                    };
                    self.lower_subpattern_match(fb, alt, subject_ty, &alt_fail, span)?;
                    fb.jump(cont);
                    if !last {
                        fb.start(next_alt);
                    }
                }
                fb.start(cont);
                fb.emit(MirInstr::new(MirInstrKind::Pop, span));
                Ok(())
            }
            // 0.1.0 board A (A-T10, D10): a tuple pattern is exhaustive for
            // its arity, so `TupleIs` is the always-true attempt slot — an
            // identity that validates the subject is a tuple. Each position
            // is projected with `Dup; TuplePayload(i)` and matched
            // recursively; the subject is consumed on success (the contract
            // above). A sub-pattern failure must clean up the extracted
            // payload, this tuple's subject, and the caller's parked values
            // (`fail.extra_below + 1`).
            TypedPatternHir::Tuple(elems, pspan) => {
                fb.emit(MirInstr::new(MirInstrKind::TupleIs, *pspan));
                let inner_fail = FailEdge {
                    on_fail: fail.on_fail,
                    extra_below: fail.extra_below + 1,
                };
                for (i, sub) in elems.iter().enumerate() {
                    let idx = tuple_index_u16(i, *pspan)?;
                    fb.emit(MirInstr::new(dup_kind(subject_ty), span));
                    fb.emit(MirInstr::new(MirInstrKind::TuplePayload(idx), *pspan));
                    let pty = tuple_element_ty(subject_ty, i);
                    self.lower_subpattern_match(fb, sub, &pty, &inner_fail, *pspan)?;
                }
                fb.emit(MirInstr::new(MirInstrKind::Pop, *pspan));
                Ok(())
            }
            TypedPatternHir::Error => Err(LowerError::new(
                LowerErrorKind::UnsupportedFeature {
                    feature: "error-recovery pattern in choose",
                },
                span,
            )),
            // The function entry strips every type guard before this match
            // (D7: the ascription is compile-time only).
            TypedPatternHir::TypeGuard { .. } => unreachable!("type guards are stripped at entry"),
        }
    }
}

/// Merge adjacent literal chunks of an interpolation (0.0.10 T06, D6): two
/// neighboring `Lit` parts collapse into one so a `"a${x}b${y}c"` never
/// emits a redundant `concat` over back-to-back string constants. Order is
/// preserved; embedded expressions are left untouched.
fn merge_interp_parts(parts: &[TypedInterpPart]) -> Vec<TypedInterpPart> {
    let mut merged: Vec<TypedInterpPart> = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            TypedInterpPart::Lit(s) => match merged.last_mut() {
                Some(TypedInterpPart::Lit(prev)) => prev.push_str(s),
                _ => merged.push(TypedInterpPart::Lit(s.clone())),
            },
            TypedInterpPart::Expr(_, _) => merged.push(part.clone()),
        }
    }
    merged
}
