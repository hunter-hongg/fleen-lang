//! Local slot allocation (no SSA).
//!
//! Every binding inside a function gets a distinct slot. Parameters occupy
//! slots `0..params`; everything else is appended in first-appearance
//! order. Shadowing produces a new slot (the new `BindingId` is distinct
//! from the outer one, so this falls out naturally); the old slot is
//! simply no longer referenced.

use crate::resolver::hir::BindingId;
use crate::typeck::typed_hir::*;
use std::collections::HashMap;

/// Maps binding IDs to slots for one function.
#[derive(Debug, Default)]
pub struct SlotAlloc {
    /// BindingId → slot for *local* bindings (params, vars, consts, patterns).
    pub slot_of: HashMap<BindingId, u16>,
    /// Next slot to assign.
    next: u16,
}

impl SlotAlloc {
    /// Create an allocator preloaded with the parameter slots `0..params`.
    pub fn new(func: &TypedFuncDeclHir) -> Self {
        let mut alloc = SlotAlloc {
            slot_of: HashMap::new(),
            next: 0,
        };
        for param in &func.params {
            alloc.slot_of.insert(param.binding_id, alloc.next);
            alloc.next += 1;
        }
        alloc
    }

    /// Allocate a slot for `binding_id` (idempotent).
    pub fn slot_for(&mut self, binding_id: BindingId) -> u16 {
        if let Some(&slot) = self.slot_of.get(&binding_id) {
            return slot;
        }
        let slot = self.next;
        self.next += 1;
        self.slot_of.insert(binding_id, slot);
        slot
    }

    /// Look up the slot of an existing local binding.
    pub fn get(&self, binding_id: BindingId) -> Option<u16> {
        self.slot_of.get(&binding_id).copied()
    }

    /// Total number of slots (locals count for `MirFunc::locals`).
    pub fn total(&self) -> u16 {
        self.next
    }

    /// Allocate a fresh temporary slot (for global ref arguments, 0.0.2 U06).
    pub fn fresh(&mut self) -> u16 {
        let slot = self.next;
        self.next += 1;
        slot
    }
}

/// Build the slot table for a synthesized closure function (0.1.3 C-T04).
/// Slots `0..env_captures.len()` belong to the leading capture parameters
/// and the next `params.len()` to the closure's own parameters; local
/// bindings in the closure body take slots after those. The body is walked
/// with the same collector as ordinary functions so block/pattern bindings
/// inside it get stable slots, while nested closures reserve nothing here
/// because their locals live in their own synthesized frame.
pub fn allocate_closure_slots(
    env_captures: &[&TypedCaptureHir],
    params: &[TypedClosureParamHir],
    body: &TypedExprHir,
) -> SlotAlloc {
    let mut alloc = SlotAlloc::default();
    for id in env_captures
        .iter()
        .map(|cap| cap.binding_id)
        .chain(params.iter().map(|p| p.binding_id))
    {
        if !alloc.slot_of.contains_key(&id) {
            alloc.slot_of.insert(id, alloc.next);
            alloc.next += 1;
        }
    }
    collect_expr(&mut alloc, body);
    alloc
}

/// Walk a function body collecting every local binding (declarations and
/// pattern identifiers) in first-appearance order, assigning each a slot.
///
/// Callers must lower from the same pass: slot assignment is order
/// dependent only for reproducibility, not correctness (each distinct
/// `BindingId` gets a distinct slot either way).
pub fn allocate_slots(func: &TypedFuncDeclHir) -> SlotAlloc {
    let mut alloc = SlotAlloc::new(func);
    match &func.body {
        TypedFuncBodyHir::SingleExpr(e) => collect_expr(&mut alloc, e),
        TypedFuncBodyHir::Block(b) => collect_block(&mut alloc, b),
    }
    alloc
}

fn collect_block(alloc: &mut SlotAlloc, block: &TypedBlockHir) {
    for stmt in &block.stmts {
        match stmt {
            TypedStmtHir::Decl(decl) => match decl {
                TypedDeclHir::Var(v) => {
                    collect_expr(alloc, &v.init);
                    alloc.slot_for(v.binding_id);
                }
                TypedDeclHir::Const(c) => {
                    collect_expr(alloc, &c.init);
                    alloc.slot_for(c.binding_id);
                }
                TypedDeclHir::Func(f) => {
                    // Nested function declarations create their own frames;
                    // but Fleen 0.0.1 functions are top-level, so nothing to do.
                    let _ = f;
                }
            },
            TypedStmtHir::Expr(e, _) => collect_expr(alloc, e),
            // 0.0.9 T03 (D4): `break` / `continue` reference no bindings.
            TypedStmtHir::Break(_) => {}
            TypedStmtHir::Continue(_) => {}
            // 0.1.0 board A (A-T08): a destructuring statement needs the
            // value's temporary (for A-T12's lowering), plus one slot per
            // fresh pattern binding. `Assign`-form targets already have
            // slots from their earlier declaration; `slot_for` is
            // idempotent, so the same call is safe on both forms.
            TypedStmtHir::Destructure { pattern, value, .. } => {
                collect_expr(alloc, value);
                collect_pattern_slots(alloc, pattern);
            }
            TypedStmtHir::Error => {}
        }
    }
    if let Some(tail) = &block.tail_expr {
        collect_expr(alloc, tail);
    }
}

fn collect_pattern_slots(alloc: &mut SlotAlloc, pat: &TypedPatternHir) {
    match pat {
        TypedPatternHir::Literal(lit) => collect_expr(alloc, lit),
        TypedPatternHir::Ident { binding_id, .. } => {
            alloc.slot_for(*binding_id);
        }
        TypedPatternHir::ResultCtor { payload, .. } => collect_pattern_slots(alloc, payload),
        TypedPatternHir::Enum { payloads, .. } => {
            for p in payloads {
                collect_pattern_slots(alloc, p);
            }
        }
        TypedPatternHir::EnumVariant { .. } => {}
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                collect_pattern_slots(alloc, alt);
            }
        }
        // 0.1.0 board A (A-T05): a tuple pattern allocates one slot per
        // element binding; the recursion covers the union of element names.
        // (The slot-shape walk is A-T05's; the real per-element typing that
        // would populate it for a valid source is A-T07/A-T08, with the
        // construction opcodes in A-T10 and the destructure lowering in
        // A-T12.)
        TypedPatternHir::Tuple(elems, _) => {
            for e in elems {
                collect_pattern_slots(alloc, e);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => collect_pattern_slots(alloc, pattern),
        TypedPatternHir::Error => {}
    }
}

fn collect_expr(alloc: &mut SlotAlloc, expr: &TypedExprHir) {
    match expr {
        TypedExprHir::Assign { rhs, .. } => collect_expr(alloc, rhs),
        // 0.0.6 T04: constructor payload arguments allocate like any
        // sub-expression (the opcodes land in T06).
        TypedExprHir::EnumCtor { args, .. } => {
            for a in args {
                collect_expr(alloc, a);
            }
        }
        TypedExprHir::If(e) => {
            collect_expr(alloc, &e.condition);
            collect_block(alloc, &e.then_branch);
            for (cond, branch) in &e.elif_branches {
                collect_expr(alloc, cond);
                collect_block(alloc, branch);
            }
            if let Some(else_branch) = &e.else_branch {
                collect_block(alloc, else_branch);
            }
        }
        TypedExprHir::While(e) => {
            collect_expr(alloc, &e.condition);
            collect_block(alloc, &e.body);
        }
        TypedExprHir::For(e) => {
            collect_expr(alloc, &e.iterable);
            // 0.1.0 A-T16 (D17): the loop variable is a pattern, so every
            // name it binds gets a slot (the `choose` arm's walk).
            collect_pattern_slots(alloc, &e.binding);
            collect_block(alloc, &e.body);
        }
        TypedExprHir::Choose(e) => {
            collect_expr(alloc, &e.scrutinee);
            for arm in &e.arms {
                collect_pattern_slots(alloc, &arm.pattern);
                if let Some(guard) = &arm.guard {
                    collect_expr(alloc, guard);
                }
                collect_block(alloc, &arm.body);
            }
        }
        TypedExprHir::Or(l, r) | TypedExprHir::And(l, r) => {
            collect_expr(alloc, l);
            collect_expr(alloc, r);
        }
        TypedExprHir::Eq(l, r)
        | TypedExprHir::Ne(l, r)
        | TypedExprHir::Lt(l, r)
        | TypedExprHir::Gt(l, r)
        | TypedExprHir::Le(l, r)
        | TypedExprHir::Ge(l, r)
        | TypedExprHir::Add(l, r)
        | TypedExprHir::Sub(l, r)
        | TypedExprHir::Mul(l, r)
        | TypedExprHir::Div(l, r)
        | TypedExprHir::Mod(l, r) => {
            collect_expr(alloc, l);
            collect_expr(alloc, r);
        }
        TypedExprHir::Not(e) | TypedExprHir::Neg(e) => collect_expr(alloc, e),
        TypedExprHir::Cast(e, _) => collect_expr(alloc, e),
        // 0.0.10 T05/T06 (D6): an interpolation lowers to a concat chain over
        // its parts; each embedded expression lands on the stack, so reserve
        // slots for any locals it introduces (like any other sub-expression).
        TypedExprHir::Interp(parts, _) => {
            for part in parts {
                if let TypedInterpPart::Expr(e, _) = part {
                    collect_expr(alloc, e);
                }
            }
        }
        TypedExprHir::Question { operand, .. } => collect_expr(alloc, operand),
        TypedExprHir::Await { operand, .. } => collect_expr(alloc, operand),
        TypedExprHir::ResultCtor { value, .. } => collect_expr(alloc, value),
        TypedExprHir::Box(inner, _) => collect_expr(alloc, inner),
        TypedExprHir::Deref(inner, _) => collect_expr(alloc, inner),
        // 0.0.5 T02: pointer nodes never lower yet (T05 stubs reject them),
        // but the slot collector must stay total; collect the operands so
        // error-recovery trees do not miss reservations.
        TypedExprHir::DerefPtr(inner, _) => collect_expr(alloc, inner),
        TypedExprHir::Addr { place, .. } => collect_expr(alloc, place),
        TypedExprHir::AssignDerefPtr {
            rhs, binding_id, ..
        } => {
            collect_expr(alloc, rhs);
            alloc.slot_for(*binding_id);
        }
        TypedExprHir::AssignDeref {
            rhs, binding_id, ..
        } => {
            collect_expr(alloc, rhs);
            alloc.slot_for(*binding_id);
        }
        TypedExprHir::Call { callee, args, .. } => {
            collect_expr(alloc, callee);
            for arg in args {
                collect_expr(alloc, arg);
            }
        }
        TypedExprHir::Index { arr, idx, .. } => {
            collect_expr(alloc, arr);
            collect_expr(alloc, idx);
        }
        // Defensive arm: G-T11 rewrites `GenericArgs` into concrete `Ident`
        // references before lowering; a survivor lowers its base only.
        TypedExprHir::GenericArgs(g) => {
            collect_expr(alloc, &g.base);
        }
        TypedExprHir::ArrayLit { elems, .. } => {
            for elem in elems {
                collect_expr(alloc, elem);
            }
        }
        // 0.1.0 board A (A-T05): every tuple element allocates like any
        // sub-expression; construction opcodes land in A-T10 (the A-T07
        // typing card is what actually makes a valid tuple source reach
        // this arm — until then this is a total-match slot walk only).
        TypedExprHir::TupleLit { elems, .. } => {
            for elem in elems {
                collect_expr(alloc, elem);
            }
        }
        // 0.0.11 T03: each map pair's key and value allocate like any
        // sub-expression (the `NewMap` opcode lands in T05).
        TypedExprHir::MapLit { pairs, .. } => {
            for (k, v) in pairs {
                collect_expr(alloc, k);
                collect_expr(alloc, v);
            }
        }
        TypedExprHir::Field { obj, .. } => collect_expr(alloc, obj),
        TypedExprHir::StructLit { inits, .. } => {
            for (_, init) in inits {
                collect_expr(alloc, init);
            }
        }
        TypedExprHir::AssignIndex { index, rhs, .. }
        | TypedExprHir::MapIndexAssign { index, rhs, .. } => {
            collect_expr(alloc, rhs);
            collect_expr(alloc, index);
        }
        TypedExprHir::AssignField { rhs, .. } => collect_expr(alloc, rhs),
        TypedExprHir::ChannelNew { capacity, .. } => collect_expr(alloc, capacity),
        TypedExprHir::ChannelSend { channel, value, .. } => {
            collect_expr(alloc, channel);
            collect_expr(alloc, value);
        }
        TypedExprHir::ChannelRecv { channel, .. } => collect_expr(alloc, channel),
        TypedExprHir::ChannelSplit { channel, .. } => collect_expr(alloc, channel),
        TypedExprHir::ChannelClose { channel, .. } => collect_expr(alloc, channel),
        // 0.1.3 C-T04: a closure lowers to its own synthesized top-level
        // function with its own frame, so its parameters and body locals
        // reserve nothing in the enclosing function's frame. Local captures
        // are ordinary enclosing locals and already hold their slots.
        TypedExprHir::Closure { .. } => {}
        // 0.1.0 board D, D-T05/D-T06: select arm channels and bodies (plus
        // the optional otherwise block) reserve their locals like any other
        // sub-expression.
        TypedExprHir::Select(e) => {
            for arm in &e.arms {
                collect_expr(alloc, &arm.channel);
                collect_block(alloc, &arm.body);
            }
            if let Some(otherwise) = &e.otherwise {
                collect_block(alloc, otherwise);
            }
        }
        TypedExprHir::Block(b) => collect_block(alloc, b),
        TypedExprHir::Int(..)
        | TypedExprHir::Float(..)
        | TypedExprHir::Bool(..)
        | TypedExprHir::Str(..)
        | TypedExprHir::Ident { .. } => {}
    }
}
