//! 0.0.2 U05: flow-sensitive ownership (affine) checking.
//!
//! A second pass over the `TypedHir` produced by type inference:
//!
//! - **Fills in `Access` annotations** on `Ident` nodes — read-only owned
//!   uses become `Clone`, implicit transfers at value-producing tails
//!   become `Move` (PLAN §3.1.3 rule 3). The lowering stage (U06) picks
//!   `LoadLocal` / `MoveLocal` / `CloneLocal` from these.
//! - **Tracks move state** per owned local binding (`MoveState` below) and
//!   reports `UseAfterMove` / `MaybeMovedAfterBranch` / `AssignToMoved`.
//!
//! Rules correspond one-to-one with `DESIGN.md` §10.2 / PLAN §3.1.3:
//! - consumer positions (RHS, argument, scrutinee, `box` inner, `Ok`/`Err`
//!   payload) require an explicit `move` / `clone` — checked in `infer.rs`;
//! - producing positions (function/block/branch tails) transfer implicitly;
//! - branches join: all-Moved → Moved, partial → MaybeMoved, else Alive;
//! - `while`: a move inside the body makes the loop exit `MaybeMoved`,
//!   makes the guard's uses possibly-moved (back edge), and makes in-body
//!   uses after the move definite errors;
//! - state never crosses function boundaries (rule 8);
//! - owned globals are read as deep copies and are never moved (D5).

use crate::lexer::Span;
use crate::resolver::hir::BindingId;
use crate::typeck::error::{TypeckError, TypeckErrorKind};
use crate::typeck::typed_hir::{
    Access, Type, TypedBlockHir, TypedChooseArmHir, TypedDeclHir, TypedExprChooseHir, TypedExprHir,
    TypedExprIfHir, TypedExprSelectHir, TypedExprWhileHir, TypedFuncBodyHir, TypedFuncDeclHir,
    TypedHir, TypedHirItem, TypedInterpPart, TypedPatternHir, TypedStmtHir, TypedVarBindingHir,
};
use std::collections::{HashMap, HashSet};

/// Move state of one owned local binding on a single control-flow path.
#[derive(Debug, Clone)]
enum MoveState {
    /// The binding holds a live value on this path.
    Alive,
    /// The value was definitely transferred on this path.
    Moved { span: Span },
    /// The value was transferred on *some* paths, not others.
    MaybeMoved { spans: Vec<Span> },
}

impl MoveState {
    fn is_moved(&self) -> bool {
        matches!(self, MoveState::Moved { .. } | MoveState::MaybeMoved { .. })
    }

    /// All transfer spans recorded in this state (for diagnostics).
    fn moved_spans(&self) -> Vec<Span> {
        match self {
            MoveState::Moved { span } => vec![*span],
            MoveState::MaybeMoved { spans } => spans.clone(),
            MoveState::Alive => Vec::new(),
        }
    }
}

/// The position an identifier use appears in, deciding how a bare owned
/// local is annotated:
/// - `Producer`: value-producing tail — the value transfers implicitly;
/// - `Read`: read-only use — a bare owned local deep-copies (D3);
/// - `ReadBorrow`: read-only, no deep copy (call arguments, `deref` box
///   loads) — the plain load is kept for `lower` (U06).
#[derive(Clone, Copy, PartialEq, Eq)]
enum IdentUse {
    Producer,
    Read,
    ReadBorrow,
}

/// Checking context for one function body or one top-level item.
struct Cx<'a> {
    /// Top-level variable/const bindings: owned values here are read as
    /// deep copies and may never be moved (D5).
    globals: &'a HashSet<BindingId>,
    /// Fully-qualified names of top-level globals (0.0.3 V05). Imported
    /// globals arrive under an alias `BindingId` that differs from the
    /// original declaration's, so name-based lookup is needed too.
    global_names: &'a HashSet<String>,
    /// Move state of owned locals: an absent key means `Alive`.
    state: HashMap<BindingId, MoveState>,
    /// Bindings declared in the current context, so a
    /// `StmtHir::Decl(Var)` can be told apart: re-declaration = assignment
    /// (resets a live binding, errors on a moved one), first declaration =
    /// fresh binding.
    declared: HashSet<BindingId>,
    /// Bindings frozen by a closure capture on the current path (0.1.3
    /// C-T03, D2): binding ID → span of the closure that captured it.
    /// Mutating a frozen binding afterwards is `MutationOfCaptured`.
    /// Freezing is monotone on a path (it is never unfrozen), so branch
    /// joins only need to union the sets — an over-approximation is safe
    /// and matches the "may not mutate after the closure is created" rule.
    frozen: HashMap<BindingId, Span>,
    /// Frozen-capture mutation sites recorded while walking a loop body
    /// (0.1.3 C-T03 back-edge check): `(binding id, name, mutation span)`.
    /// Cleared after each loop.
    mutation_sites: Vec<(BindingId, String, Span)>,
    errors: &'a mut Vec<TypeckError>,
}

impl<'a> Cx<'a> {
    fn new(
        globals: &'a HashSet<BindingId>,
        global_names: &'a HashSet<String>,
        errors: &'a mut Vec<TypeckError>,
    ) -> Self {
        Self {
            globals,
            global_names,
            state: HashMap::new(),
            declared: HashSet::new(),
            frozen: HashMap::new(),
            mutation_sites: Vec::new(),
            errors,
        }
    }

    /// Move state of a binding on the current path (absent = `Alive`).
    fn current(&self, id: &BindingId) -> &MoveState {
        self.state.get(id).unwrap_or(&MoveState::Alive)
    }

    /// Register a definite transfer of `id` at `span`.
    fn register_moved(&mut self, id: &BindingId, span: Span) {
        self.state.insert(*id, MoveState::Moved { span });
    }

    /// Check `id` at a use site, reporting `UseAfterMove` /
    /// `MaybeMovedAfterBranch` when the value was already transferred.
    /// Returns `true` when the value is still usable.
    fn check_use(&mut self, name: &str, id: &BindingId, use_span: Span) -> bool {
        match self.current(id) {
            MoveState::Moved { span: moved_span } => {
                self.errors.push(TypeckError::new(
                    TypeckErrorKind::UseAfterMove {
                        name: name.to_string(),
                        use_span,
                        moved_span: *moved_span,
                    },
                    use_span,
                ));
                false
            }
            MoveState::MaybeMoved { spans } => {
                self.errors.push(TypeckError::new(
                    TypeckErrorKind::MaybeMovedAfterBranch {
                        name: name.to_string(),
                        use_span,
                        moved_spans: spans.clone(),
                    },
                    use_span,
                ));
                false
            }
            MoveState::Alive => true,
        }
    }

    /// Join path-exit states into the current one: a binding is `Moved`
    /// when every path moved it, `MaybeMoved` when some (but not all) did.
    /// `may_fallthrough` adds one implicit alive path (an `if` without
    /// `else`, a `choose` without `otherwise`).
    fn merge_exits(&mut self, exits: Vec<&HashMap<BindingId, MoveState>>, may_fallthrough: bool) {
        let mut ids: HashSet<BindingId> = HashSet::new();
        for exit in &exits {
            ids.extend(exit.keys());
        }
        // Replace, not update: a moved binding that no exit path moved is
        // back to alive — the pre-join state was branch-local.
        self.state.clear();
        for id in ids {
            let moved_spans: Vec<Span> = exits
                .iter()
                .filter_map(|exit| match exit.get(&id) {
                    Some(MoveState::Moved { span }) => Some(*span),
                    _ => None,
                })
                .collect();
            let all_paths_moved =
                !may_fallthrough && !exits.is_empty() && moved_spans.len() == exits.len();
            if all_paths_moved {
                self.state.insert(
                    id,
                    MoveState::Moved {
                        span: moved_spans[0],
                    },
                );
            } else {
                let mut spans: Vec<Span> = exits
                    .iter()
                    .filter_map(|exit| exit.get(&id))
                    .filter(|s| s.is_moved())
                    .flat_map(|s| s.moved_spans())
                    .collect();
                if spans.is_empty() {
                    continue; // alive on every path: nothing to remember
                }
                spans.dedup();
                self.state.insert(id, MoveState::MaybeMoved { spans });
            }
        }
    }

    /// Check one function body with a fresh state (rule 8: state never
    /// crosses the function boundary). Nested calls save/restore the
    /// enclosing context.
    fn check_function(&mut self, f: &mut TypedFuncDeclHir, nested: bool) {
        let saved_state = if nested {
            Some(self.state.clone())
        } else {
            None
        };
        let saved_declared = if nested {
            Some(std::mem::take(&mut self.declared))
        } else {
            None
        };
        let saved_frozen = if nested {
            Some(std::mem::take(&mut self.frozen))
        } else {
            None
        };
        // Mutation sites belong to the enclosing scope's back-edge checks;
        // a nested function body's sites never leak into them.
        let saved_sites = if nested {
            Some(std::mem::take(&mut self.mutation_sites))
        } else {
            None
        };

        self.state.clear();
        self.declared.clear();
        for param in &f.params {
            self.declared.insert(param.binding_id);
        }
        match &mut f.body {
            TypedFuncBodyHir::SingleExpr(e) => self.walk_expr(e, true),
            TypedFuncBodyHir::Block(b) => self.walk_block(b, true),
        }

        if let (Some(state), Some(declared)) = (saved_state, saved_declared) {
            self.state = state;
            self.declared = declared;
        }
        if let Some(frozen) = saved_frozen {
            self.frozen = frozen;
        }
        if let Some(sites) = saved_sites {
            self.mutation_sites = sites;
        }
    }

    /// Report `MutationOfCaptured` when `id` was frozen by a closure capture
    /// on this path (0.1.3 C-T03, D2). Returns `true` when the mutation was
    /// rejected so the caller can keep the move-state bookkeeping coherent.
    fn reject_frozen_mutation(&mut self, id: &BindingId, name: &str, span: Span) -> bool {
        // Record every mutation site of a binding on the current path so a
        // loop back-edge can re-check it against the post-body frozen set
        // (0.1.3 C-T03): a mutation that ran before the closure in
        // iteration 1 runs after it from iteration 2 onward.
        self.mutation_sites.push((*id, name.to_string(), span));
        if let Some(&captured_span) = self.frozen.get(id) {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::MutationOfCaptured {
                    name: name.to_string(),
                    captured_span,
                },
                span,
            ));
            return true;
        }
        false
    }

    /// Walk a block: statements read-only, the tail expression is
    /// producing when `tail_producer` (an `if` branch's tail yields the
    /// branch value; a `while` or `select`-arm body's tail is discarded, so
    /// it does not). A discarded tail is still evaluated at runtime, so it
    /// is walked in non-producer position rather than skipped — a `move`
    /// or owned read inside it still happens (0.1.0 D-T05 review).
    fn walk_block(&mut self, b: &mut TypedBlockHir, tail_producer: bool) {
        for stmt in &mut b.stmts {
            self.walk_stmt(stmt);
        }
        if let Some(tail) = &mut b.tail_expr {
            self.walk_expr(tail, tail_producer);
        }
    }

    fn walk_stmt(&mut self, stmt: &mut TypedStmtHir) {
        match stmt {
            TypedStmtHir::Decl(TypedDeclHir::Var(v)) => self.walk_var_binding(v),
            TypedStmtHir::Decl(TypedDeclHir::Const(c)) => {
                self.walk_expr(&mut c.init, false);
                self.declared.insert(c.binding_id);
            }
            TypedStmtHir::Decl(TypedDeclHir::Func(f)) => self.check_function(f, true),
            TypedStmtHir::Expr(e, _) => self.walk_expr(e, false),
            // 0.0.9 T03 (D4): `break` / `continue` move no values and bind
            // no names — nothing to track. The jump itself is a control-flow
            // concern (lower, T04); the liveness model is flow-insensitive
            // to it and stays sound, since a jump can only *shrink* the
            // set of paths that reach later statements.
            TypedStmtHir::Break(_) => {}
            TypedStmtHir::Continue(_) => {}
            // 0.1.0 board A (A-T08): a destructuring statement produces its
            // value in a non-tail (stored-into-slots) position, and each
            // fresh `Bind`-form binding becomes an `Alive` place (the read
            // the statement performs on the value is a copy per position).
            // `Assign`-form targets were declared earlier and are already
            // tracked — the Ident walk below treats them as reads, which
            // is the sound conservative posture (D33 lets the statement
            // re-assign them, so a `Moved` state here is a real use of a
            // moved value). A-T12's real lowering refines these semantics
            // if needed; the total-failure rule does not change.
            TypedStmtHir::Destructure { pattern, value, .. } => {
                self.walk_expr(value, false);
                // Each fresh `Bind`-form binding becomes an `Alive` place
                // (mirrors `walk_var_binding`'s fall-through). For
                // `Assign`-form targets the re-assignment re-arms the
                // binding too — same sound posture as a plain `x = e`
                // rebind (D33 lets the statement re-assign a previously
                // moved binding, mirroring the whole-statement classification).
                // The `TypedPatternHir::Tuple` arm of `pattern_bindings`
                // recurses into element patterns, so nested names are
                // collected in source order.
                let mut ids = Vec::new();
                pattern_bindings(pattern, &mut ids);
                for id in ids {
                    self.state.remove(&id);
                    self.declared.insert(id);
                }
            }
            TypedStmtHir::Error => {}
        }
    }

    /// Statement-position binding: a fresh binding declares `Alive`; a
    /// rebind of an existing binding resets it, or reports
    /// `AssignToMoved` when the value was transferred (distinct from
    /// "undefined" — the binding still exists, its slot is just empty).
    fn walk_var_binding(&mut self, v: &mut TypedVarBindingHir) {
        self.walk_expr(&mut v.init, false);
        // 0.1.3 C-T03 (D2): a statement-level `x = …` on an existing local
        // is represented as a re-binding (`Decl(Var)` with the same binding
        // ID), so the frozen-capture check applies here too — not only on
        // the expression-level `Assign` node.
        let frozen = self.reject_frozen_mutation(&v.binding_id, &v.name, v.span);
        if !frozen
            && self.declared.contains(&v.binding_id)
            && matches!(
                self.current(&v.binding_id),
                MoveState::Moved { .. } | MoveState::MaybeMoved { .. }
            )
        {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::AssignToMoved {
                    name: v.name.clone(),
                },
                v.span,
            ));
        }
        // Fresh binding (or error recovery): the slot is live again.
        self.state.remove(&v.binding_id);
        self.declared.insert(v.binding_id);
    }

    /// Walk an expression. `producer` marks value-producing positions where
    /// a bare owned local transfers implicitly (rule 3).
    fn walk_expr(&mut self, e: &mut TypedExprHir, producer: bool) {
        match e {
            TypedExprHir::Ident {
                name,
                binding_id,
                ty,
                access,
                span,
                ..
            } => {
                let use_kind = if producer {
                    IdentUse::Producer
                } else {
                    IdentUse::Read
                };
                self.walk_ident(name, binding_id, ty, access, *span, use_kind)
            }
            // A fresh allocation consumes its inner value.
            TypedExprHir::Box(inner, _) => self.walk_expr(inner, true),
            // A fresh struct consumes its field initializers (V02).
            TypedExprHir::StructLit { inits, .. } => {
                for (_, init) in inits.iter_mut() {
                    self.walk_expr(init, true);
                }
            }
            // A field read is read-only: the object stays in its slot and
            // the field itself is copied out (deep for owned fields, D2).
            TypedExprHir::Field { obj, .. } => self.walk_expr(obj, false),
            // Loading a box does not move it: the box binding stays in its
            // slot, so the load is a plain read even for owned boxes —
            // `deref` must not clone (deep-copy) the box itself.
            // The operand is a plain identifier in well-formed trees
            // (typeck requires one); keep the walk total regardless.
            TypedExprHir::Deref(inner, _) => {
                if let TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty,
                    access,
                    span,
                    ..
                } = inner.as_mut()
                {
                    // State check first (a moved box is unusable), then
                    // force the load form.
                    self.walk_ident(name, binding_id, ty, access, *span, IdentUse::ReadBorrow);
                    if ty.is_owned() || self.globals.contains(binding_id) {
                        *access = Access::Copy;
                    }
                } else {
                    self.walk_expr(inner, false);
                }
            }
            // The pointee is replaced and consumed; the box is untouched.
            TypedExprHir::AssignDeref {
                name,
                binding_id,
                rhs,
                span,
                ..
            } => {
                self.walk_expr(rhs, true);
                self.reject_frozen_mutation(binding_id, name, *span);
            }
            // Reading through a pointer does not move it: the pointer
            // binding stays in its slot (mirror of the `deref` arm; a ptr
            // is an owned handle, so the load must stay a plain copy).
            TypedExprHir::DerefPtr(inner, _) => {
                if let TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty,
                    access,
                    span,
                    ..
                } = inner.as_mut()
                {
                    // State check first (a moved pointer is unusable), then
                    // force the load form.
                    self.walk_ident(name, binding_id, ty, access, *span, IdentUse::ReadBorrow);
                    if ty.is_owned() || self.globals.contains(binding_id) {
                        *access = Access::Copy;
                    }
                } else {
                    self.walk_expr(inner, false);
                }
            }
            // `addr <place>` captures the slot of the place; nothing is
            // loaded, so no access upgrade happens — only the moved-state
            // check applies to the base binding (a moved value has no slot
            // to point at). The index of `addr a[i]` is an ordinary read.
            TypedExprHir::Addr { place, .. } => self.walk_addr_place(place),
            // The pointee is replaced and consumed; the pointer is untouched.
            TypedExprHir::AssignDerefPtr {
                name,
                binding_id,
                rhs,
                span,
                ..
            } => {
                self.walk_expr(rhs, true);
                self.reject_frozen_mutation(binding_id, name, *span);
            }
            TypedExprHir::Assign {
                name,
                binding_id,
                rhs,
                span,
                ..
            } => {
                self.walk_expr(rhs, false);
                let frozen = self.reject_frozen_mutation(binding_id, name, *span);
                if self.declared.contains(binding_id)
                    && !self.globals.contains(binding_id)
                    && !self.global_names.contains(name)
                {
                    if !frozen
                        && matches!(
                        self.current(binding_id),
                        MoveState::Moved { .. } | MoveState::MaybeMoved { .. }
                    ) {
                        self.errors.push(TypeckError::new(
                            TypeckErrorKind::AssignToMoved { name: name.clone() },
                            *span,
                        ));
                    }
                    self.state.remove(binding_id);
                }
            }
            TypedExprHir::If(e) => self.walk_if(e),
            TypedExprHir::While(e) => self.walk_while(e),
            TypedExprHir::For(e) => {
                // The iterable is a read (never consumed — D4), and the body
                // is walked as an ordinary block; loop-variable reads resolve
                // through `walk_ident` like any other binding.
                let entry_frozen = self.frozen.clone();
                // Sites recorded before the loop belong to the enclosing
                // scope (shared back-edge protocol, 0.1.3 C-T03).
                let outer_sites = std::mem::take(&mut self.mutation_sites);
                self.walk_expr(&mut e.iterable, false);
                self.walk_block(&mut e.body, false);
                let body_sites = std::mem::take(&mut self.mutation_sites);
                // 0.1.3 C-T03 (D2): the `for` back edge carries the body's
                // frozen set forward like the `while` back edge — a closure
                // created in the body freezes its captures from the next
                // iteration onward.
                self.check_loop_back_edge_frozen(&entry_frozen, body_sites);
                self.mutation_sites.extend(outer_sites);
            }
            TypedExprHir::Choose(e) => self.walk_choose(e),
            TypedExprHir::Select(e) => self.walk_select(e),
            // Read-only operands: Copy stays Copy, bare owned locals
            // auto-`Clone` (D3), state unchanged.
            TypedExprHir::Cast(inner, _)
            | TypedExprHir::Not(inner)
            | TypedExprHir::Neg(inner)
            | TypedExprHir::Question { operand: inner, .. }
            | TypedExprHir::ResultCtor { value: inner, .. } => {
                self.walk_expr(inner, false);
            }
            // 0.0.6 T04: enum constructor payloads are read-only positions
            // (same rule as Ok/Err payloads) — each arg is walked with
            // producer=false; T06's EnumNew packs them by value.
            TypedExprHir::EnumCtor { args, .. } => {
                for a in args {
                    self.walk_expr(a, false);
                }
            }
            // 0.0.4 F3: `e await` consumes the future (driven once), so the
            // operand is a producing position — a bare owned future is an
            // implicit move into `await`.
            TypedExprHir::Await { operand, .. } => self.walk_expr(operand, true),
            TypedExprHir::Or(l, r)
            | TypedExprHir::And(l, r)
            | TypedExprHir::Eq(l, r)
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
                self.walk_expr(l, false);
                self.walk_expr(r, false);
            }
            TypedExprHir::Call { callee, args, .. } => {
                // 0.0.11 T05 (D2): the schematic intrinsic signature is
                // type-erased by the time TypedHir reaches here (the
                // substituted `map[K, V]` lives in the argument types, not
                // the callee name), so the consuming first argument of
                // `std.map.insert` / `std.map.remove` is upgraded by shape,
                // BEFORE the generic walk: a bare `Access::Copy` map
                // argument is the D2 consuming transfer (the PLAN D2
                // canonical spelling `std.map.insert(m, "c", 3)` — the
                // reuse of `m` afterwards is the ordinary UseAfterMove);
                // `move m` and `clone m` keep the access typeck set. The
                // upgrade must precede the walk because the walk would
                // auto-clone the bare read first (Access::Clone), losing
                // the consuming rule. Arrays keep the V06 read-copies
                // posture — `std.arr.push` is NOT in this set. A `ref`
                // argument is untouched (a borrow cannot consume, and
                // `walk_ident` returns before the access match for refs).
                let is_map_consumer = matches!(
                    callee.as_ref(),
                    TypedExprHir::Ident { name, .. }
                        if name == "std.map.insert" || name == "std.map.remove"
                );
                if is_map_consumer
                    && let Some(arg0) = args.first_mut()
                    && matches!(arg0.ty(), Type::Map(_, _))
                    && let TypedExprHir::Ident {
                        name,
                        binding_id,
                        access,
                        ..
                    } = arg0
                {
                    // Owned globals are deep-copied reads, never moved out
                    // of (D5) — only a local map joins the consuming rule.
                    let is_local =
                        !self.globals.contains(binding_id) && !self.global_names.contains(name);
                    if is_local && *access == Access::Copy {
                        *access = Access::Move;
                    }
                }
                // The callee value is a plain read; each argument's own
                // access (set by typeck and the upgrade above) drives the
                // transfer rules — a `move` argument registers, a `clone`
                // one does not, a bare owned read auto-clones (print args,
                // D3).
                self.walk_expr(callee, false);
                for arg in args.iter_mut() {
                    self.walk_expr(arg, false);
                }
            }
            TypedExprHir::Index { arr, idx, .. } => {
                // An element read is read-only: the array stays in its slot
                // and the element is copied out (deep for owned elements,
                // D3) — same shape as a field read (V02).
                self.walk_expr(arr, false);
                self.walk_expr(idx, false);
            }
            TypedExprHir::GenericArgs(g) => {
                // G-T06: walk the base expression; type args are already
                // resolved types and carry no ownership obligations.
                self.walk_expr(&mut g.base, false);
            }
            // A fresh array consumes its element initializers (V03).
            TypedExprHir::ArrayLit { elems, .. } => {
                for elem in elems.iter_mut() {
                    self.walk_expr(elem, true);
                }
            }
            // 0.0.11 T03: a fresh map consumes its key and value
            // initializers — both are value positions (the key is stored, the
            // value is stored), so each walks as a consuming use.
            TypedExprHir::MapLit { pairs, .. } => {
                for (k, v) in pairs.iter_mut() {
                    self.walk_expr(k, true);
                    self.walk_expr(v, true);
                }
            }
            // 0.1.0 board A (A-T05): a fresh tuple consumes its elements —
            // each is a value position (producing). Element-level
            // move/ownership semantics are finalized in A-T07 / A-T08 (the
            // per-element destructure lowering is A-T12, construction
            // opcodes A-T10).
            TypedExprHir::TupleLit { elems, .. } => {
                for elem in elems.iter_mut() {
                    self.walk_expr(elem, true);
                }
            }
            TypedExprHir::Int(..)
            | TypedExprHir::Float(..)
            | TypedExprHir::Bool(..)
            // A literal is inert — no embedded owned use. Interp's embedded
            // exprs (0.0.10 D5) are string conversions, i.e. read positions.
            | TypedExprHir::Str(..) => {}
            TypedExprHir::Interp(parts, _) => {
                for part in parts {
                    if let TypedInterpPart::Expr(e, _) = part {
                        self.walk_expr(e, false);
                    }
                }
            }
            // 0.0.4 T07: channel operations — read-only for the channel
            // handle itself (the payload is produced/consumed separately).
            TypedExprHir::ChannelNew { capacity, .. } => {
                self.walk_expr(capacity, true);
            }
            TypedExprHir::ChannelSend { channel, value, .. } => {
                self.walk_expr(channel, false);
                self.walk_expr(value, true);
            }
            TypedExprHir::ChannelRecv { channel, .. } => {
                self.walk_expr(channel, false);
            }
            TypedExprHir::ChannelSplit { channel, .. } => {
                self.walk_expr(channel, false);
            }
            // 0.1.0 board D, D-T05: `std.concurrent.close(ch)` is read-only on
            // the handle and does not consume it (D36 §2 — a `const` channel
            // local closes and remains usable/closeable).
            TypedExprHir::ChannelClose { channel, .. } => {
                self.walk_expr(channel, false);
            }
            // 0.1.3 C-T03 (D2): closure capture. Every captured binding is
            // frozen for the rest of the *enclosing* scope (mutation after
            // creation is `MutationOfCaptured`); an owned local is moved into
            // the closure (unavailable afterwards — `UseAfterMove`), while a
            // Copy capture or an owned global (read as a deep copy) stays.
            // D2 freezes captures for the enclosing scope only: inside the
            // body, a capture is the closure's own local value (moved in or
            // a copy snapshot), so re-binding it there never touches the
            // enclosing binding and must stay legal. Nested closures
            // re-freeze a capture at their own level, when the nested
            // closure is created.
            TypedExprHir::Closure {
                params,
                captures,
                body,
                span,
                ..
            } => {
                for cap in captures.iter() {
                    // 0.1.3 C-T04: closures are `Copy` `Func` values backed by
                    // a capture list that is deep-copied on every closure
                    // copy. A channel/Future/ptr capture would fork or alias
                    // that handle on copy (`PartialApply` refuses them at
                    // runtime with `reject_deep_fork_unconditional`), so
                    // reject statically here — after monomorphization, on
                    // concrete `cap.ty` — instead of letting a typeck-accepted
                    // move capture fail at closure-creation time.
                    if cap.ty.contains_future()
                        || cap.ty.contains_channel()
                        || cap.ty.contains_ptr()
                    {
                        self.errors.push(TypeckError::new(
                            TypeckErrorKind::ForkHandleCapturedByClosure {
                                name: cap.name.clone(),
                                ty: cap.ty.clone(),
                            },
                            *span,
                        ));
                        continue;
                    }
                    let is_global = self.globals.contains(&cap.binding_id)
                        || self.global_names.contains(&cap.name);
                    // `cap.copy` already carries typeck's concrete verdict
                    // (`is_copy_capture`); ORing the global rule keeps it
                    // sound even when the capture type is opaque.
                    if cap.copy || is_global {
                        self.check_use(&cap.name, &cap.binding_id, *span);
                    } else if self.check_use(&cap.name, &cap.binding_id, *span) {
                        self.register_moved(&cap.binding_id, *span);
                    }
                    self.frozen.insert(cap.binding_id, *span);
                }

                let saved_state = std::mem::take(&mut self.state);
                let saved_declared = std::mem::take(&mut self.declared);
                let saved_frozen = std::mem::take(&mut self.frozen);
                // D2 freezes captures for the *enclosing* scope only: inside
                // the body, a capture is the closure's own local value, so
                // re-binding it there never touches the enclosing binding.
                // Drop the outer freeze for the body view; nested closures
                // re-freeze it at their own level.
                for cap in captures.iter() {
                    self.declared.insert(cap.binding_id);
                    self.frozen.remove(&cap.binding_id);
                }
                for p in params.iter() {
                    self.declared.insert(p.binding_id);
                }
                self.walk_expr(body, true);
                self.state = saved_state;
                self.declared = saved_declared;
                self.frozen = saved_frozen;
                // The body's own mutation sites belong to the body scope;
                // they never leak into the enclosing scope's back-edge checks
                // (an enclosing loop records its own sites around the call).
                let _ = std::mem::take(&mut self.mutation_sites);
            }
            TypedExprHir::Block(b) => self.walk_block(b, true),
            // Field/index assignment (and the 0.1.0 B-T03 map marker) mirror
            // plain assignment: the RHS is
            // not a producing position; the binding's own move state resets
            // (globals hold the original, never moved — D5). The index
            // expression is a plain read too.
            TypedExprHir::AssignIndex {
                name,
                binding_id,
                index,
                rhs,
                span,
                ..
            }
            | TypedExprHir::MapIndexAssign {
                name,
                binding_id,
                index,
                rhs,
                span,
                ..
            } => {
                self.walk_expr(rhs, false);
                self.walk_expr(index, false);
                let frozen = self.reject_frozen_mutation(binding_id, name, *span);
                if self.declared.contains(binding_id)
                    && !self.globals.contains(binding_id)
                    && !self.global_names.contains(name)
                {
                    if !frozen
                        && matches!(
                        self.current(binding_id),
                        MoveState::Moved { .. } | MoveState::MaybeMoved { .. }
                    ) {
                        self.errors.push(TypeckError::new(
                            TypeckErrorKind::AssignToMoved { name: name.clone() },
                            *span,
                        ));
                    }
                    self.state.remove(binding_id);
                }
            }
            TypedExprHir::AssignField {
                obj_name,
                obj_binding_id,
                rhs,
                span,
                ..
            } => {
                self.walk_expr(rhs, false);
                let frozen = self.reject_frozen_mutation(obj_binding_id, obj_name, *span);
                if self.declared.contains(obj_binding_id)
                    && !self.globals.contains(obj_binding_id)
                    && !self.global_names.contains(obj_name)
                {
                    if !frozen
                        && matches!(
                        self.current(obj_binding_id),
                        MoveState::Moved { .. } | MoveState::MaybeMoved { .. }
                    ) {
                        self.errors.push(TypeckError::new(
                            TypeckErrorKind::AssignToMoved {
                                name: obj_name.clone(),
                            },
                            *span,
                        ));
                    }
                    self.state.remove(obj_binding_id);
                }
            }
        }
    }

    /// An identifier use: pick its `Access` and update move state.
    ///
    /// - Copy values and function values: plain loads, no state.
    /// - `ref` parameters: borrowed reads (`lower` emits `MakeRefLocal` at
    ///   the call site from the callee's parameter types — no `Access`
    ///   needed, but `Copy` keeps the tree well-formed).
    /// - Owned globals: reads are deep copies (D5); never moved.
    /// - Owned locals: `move` registers the transfer, `clone` / bare reads
    ///   leave the state alone (a bare read deep-copies, D3 — except in
    ///   call arguments and box loads, where the plain load is kept),
    ///   producing tails transfer implicitly.
    fn walk_ident(
        &mut self,
        name: &str,
        id: &BindingId,
        ty: &Type,
        access: &mut Access,
        span: Span,
        use_kind: IdentUse,
    ) {
        if ty.is_copy() || matches!(ty, Type::Func(..)) {
            *access = Access::Copy;
            return;
        }
        if matches!(ty, Type::Ref(_)) {
            // A borrowed value: reads produce copies (`Access::Clone`,
            // from `clone s`) or plain loads; ownership is never
            // transferred out of a borrow, so no move state applies.
            // (`Access::Move` is unreachable — typeck reports
            // `MoveOfBorrowed` first.)
            return;
        }
        // 0.0.4 T07d: a bare *read* of a channel local is a plain handle
        // load, never the read-only auto-clone deep copy — channels are
        // non-clonable (`clone ch` is rejected in typeck) and
        // `std.concurrent.split` is the only fork point, which needs exactly
        // this plain load. A producing tail still transfers (`Move`), and the
        // moved-state check applies to every use.
        if matches!(ty, Type::Channel(_)) && *access == Access::Copy {
            if self.check_use(name, id, span) && matches!(use_kind, IdentUse::Producer) {
                *access = Access::Move;
                self.register_moved(id, span);
            }
            return;
        }
        // 0.0.5 T02 D1: a bare *read* of a pointer local is a plain handle
        // load — the pointer travels to `deref_ptr`/`move`/`addr` untouched
        // and `clone p` is rejected in typeck, so the auto-clone deep copy
        // must never fire. A producing tail still transfers (`Move`), and
        // the moved-state check applies to every use.
        if matches!(ty, Type::Ptr(_)) && *access == Access::Copy {
            if self.check_use(name, id, span) && matches!(use_kind, IdentUse::Producer) {
                *access = Access::Move;
                self.register_moved(id, span);
            }
            return;
        }
        // 0.0.4 T08: a Future has no legal bare read. Every Value-level read
        // of a future local (`LoadLocal` and `CloneLocal` both clone the
        // `Value`) deep-copies the suspended coroutine frame, forking the
        // task. The legal spellings all transfer: `f await` (producer), a
        // producing tail, or an explicit `move` — consuming positions already
        // demand one via `OwnedArgRequiresMove`. The rule sees through
        // value-carrying containers (a bare read of a `[Future]` local or a
        // `Result<Future, _>` local copies every frame inside); in practice
        // `reject_bare_owned_arg` rejects these shapes earlier — this is the
        // backstop for read positions that do not go through it. A
        // channel-*containing* local joins the rule for the same reason (the
        // copied payload aliases the shared buffer without `split`) — a bare
        // top-level channel read stays a legal handle load above.
        if (ty.contains_future() || ty.contains_channel() || ty.contains_ptr())
            && *access == Access::Copy
            && matches!(use_kind, IdentUse::Read)
        {
            if self.check_use(name, id, span) {
                self.errors.push(TypeckError::new(
                    TypeckErrorKind::OwnedArgRequiresMove {
                        name: name.to_string(),
                        ty: ty.clone(),
                    },
                    span,
                ));
            }
            return;
        }
        if self.globals.contains(id) || self.global_names.contains(name) {
            *access = Access::Clone;
            return;
        }
        match *access {
            Access::Copy => {
                if self.check_use(name, id, span) {
                    match use_kind {
                        IdentUse::Producer => {
                            *access = Access::Move;
                            self.register_moved(id, span);
                        }
                        IdentUse::Read => *access = Access::Clone,
                        IdentUse::ReadBorrow => {}
                    }
                }
            }
            Access::Move => {
                if self.check_use(name, id, span) {
                    self.register_moved(id, span);
                }
            }
            Access::Clone => {
                self.check_use(name, id, span);
            }
        }
    }

    /// Walk the place of an `addr` expression: the base binding gets the
    /// moved-state check, but no access upgrade — the address capture loads
    /// nothing (an upgrade to `Clone` on an owned global or a plain read on
    /// a local would make lowering copy the slot instead of taking it).
    fn walk_addr_place(&mut self, place: &mut TypedExprHir) {
        match place {
            TypedExprHir::Ident {
                name,
                binding_id,
                ty,
                access,
                span,
                ..
            } => {
                self.walk_ident(name, binding_id, ty, access, *span, IdentUse::ReadBorrow);
                if self.globals.contains(binding_id) || ty.is_owned() {
                    *access = Access::Copy;
                }
            }
            // `addr p.f` / `addr a[i]`: the base is captured, the index is
            // an ordinary (non-consuming) read.
            TypedExprHir::Field { obj, .. } => self.walk_addr_place(obj),
            TypedExprHir::Index { arr, idx, .. } => {
                self.walk_addr_place(arr);
                self.walk_expr(idx, false);
            }
            // `addr deref b`: the box interior is captured; the box binding
            // gets the moved-state check and stays a plain load.
            TypedExprHir::Deref(inner, _) => {
                if let TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty,
                    access,
                    span,
                    ..
                } = inner.as_mut()
                {
                    self.walk_ident(name, binding_id, ty, access, *span, IdentUse::ReadBorrow);
                    if ty.is_owned() || self.globals.contains(binding_id) {
                        *access = Access::Copy;
                    }
                } else {
                    self.walk_expr(inner, false);
                }
            }
            // Well-formed places are exactly the shapes above (the resolver
            // enforces them); keep the walk total regardless.
            other => self.walk_expr(other, false),
        }
    }

    /// An `if` expression: each branch derives from the pre-`if` snapshot;
    /// the join is per-binding (`merge_exits`). A branch tail is a
    /// producing position whether the `if` itself is a value or a
    /// statement: the tail value "flows out" the branch and is discarded
    /// at a statement boundary, so a bare owned tail transfers there too
    /// (DESIGN §10.2 rule 3).
    fn walk_if(&mut self, e: &mut TypedExprIfHir) {
        self.walk_expr(&mut e.condition, false);

        let (then_exit, then_frozen) =
            self.branch_exit(|cx| cx.walk_block(&mut e.then_branch, true));

        let mut elif_exits = Vec::new();
        let mut elif_frozen = Vec::new();
        for (cond, block) in &mut e.elif_branches {
            self.walk_expr(cond, false);
            let (exit, frozen) = self.branch_exit(move |cx| cx.walk_block(block, true));
            elif_exits.push(exit);
            elif_frozen.push(frozen);
        }

        let else_exit = e
            .else_branch
            .as_mut()
            .map(|block| self.branch_exit(move |cx| cx.walk_block(block, true)));

        let mut exits: Vec<&HashMap<BindingId, MoveState>> = vec![&then_exit];
        exits.extend(elif_exits.iter());
        if let Some((exit, _)) = &else_exit {
            exits.push(exit);
            self.merge_exits(exits, false);
        } else {
            self.merge_exits(exits, true);
        }
        // 0.1.3 C-T03: a closure created in an `if` branch freezes its
        // captures only on that path. Union the branch sets at the join —
        // never leak one sibling branch's freeze into the next branch.
        self.frozen.extend(then_frozen);
        for frozen in elif_frozen {
            self.frozen.extend(frozen);
        }
        if let Some((_, frozen)) = else_exit {
            self.frozen.extend(frozen);
        }
    }

    /// Run `f` with a fresh view of the current move state and frozen set
    /// and return the resulting `(move state, frozen set)`, restoring the
    /// pre-branch state. Branch siblings therefore never see each other's
    /// moves or freezes; `walk_if` unions the exits at the join.
    fn branch_exit(
        &mut self,
        f: impl FnOnce(&mut Cx<'_>),
    ) -> (HashMap<BindingId, MoveState>, HashMap<BindingId, Span>) {
        let saved = self.state.clone();
        let saved_frozen = self.frozen.clone();
        f(self);
        let exit = self.state.clone();
        let exit_frozen = self.frozen.clone();
        self.state = saved;
        self.frozen = saved_frozen;
        (exit, exit_frozen)
    }

    /// A `while` loop (conservative back-edge rules, PLAN §3.1.3):
    /// - the body runs under the entry state; in-body uses after a move
    ///   are definite `UseAfterMove` errors;
    /// - the guard is re-evaluated on the back edge, so an owned local the
    ///   guard reads is "possibly moved" when the body may move it;
    /// - at loop exit such a binding is `MaybeMoved` (the body may never
    ///   have run).
    fn walk_while(&mut self, e: &mut TypedExprWhileHir) {
        let entry = self.state.clone();
        let entry_frozen = self.frozen.clone();
        let guard_uses =
            collect_owned_local_uses(&e.condition, self.globals, self.global_names, &entry);

        // 0.1.3 C-T03 (D2): mutation sites recorded before this loop
        // (in the enclosing scope) belong to the enclosing scope's checks,
        // not to this loop's back edge — set them aside and restore them
        // after the body walk.
        let outer_sites = std::mem::take(&mut self.mutation_sites);

        self.walk_expr(&mut e.condition, false);
        // A while body's tail is discarded (the loop is unit): it is not a
        // producing position.
        self.walk_block(&mut e.body, false);
        let body_exit = self.state.clone();
        let body_sites = std::mem::take(&mut self.mutation_sites);

        // Back-edge check on the guard.
        for (id, name, use_span) in &guard_uses {
            if entry.get(id).is_none_or(|s| !s.is_moved())
                && body_exit.get(id).is_some_and(|s| s.is_moved())
            {
                let spans = body_exit
                    .get(id)
                    .map(|s| s.moved_spans())
                    .unwrap_or_default();
                self.errors.push(TypeckError::new(
                    TypeckErrorKind::MaybeMovedAfterBranch {
                        name: name.clone(),
                        use_span: *use_span,
                        moved_spans: spans,
                    },
                    *use_span,
                ));
            }
        }

        // Exit state: the entry state, relaxed to `MaybeMoved` for every
        // binding the body may transfer.
        self.state = entry;
        for (id, s) in &body_exit {
            if !s.is_moved() {
                continue;
            }
            match self.state.get_mut(id) {
                None => {
                    self.state.insert(
                        *id,
                        MoveState::MaybeMoved {
                            spans: s.moved_spans(),
                        },
                    );
                }
                Some(MoveState::MaybeMoved { spans: prev }) => {
                    prev.extend(s.moved_spans());
                    prev.dedup();
                }
                // Already decisive (`Moved` from before the loop): keep it.
                Some(MoveState::Moved { .. }) | Some(MoveState::Alive) => {}
            }
        }

        // 0.1.3 C-T03 (D2): frozen-capture back-edge merge. The loop's
        // frozen set is monotone, so from iteration 2 onward the body runs
        // under the union of the entry and body-exit frozen sets. A
        // mutation in the body that ran *before* the closure-creating
        // statement in iteration 1 therefore runs *after* the capture is
        // frozen on every later iteration — report it once.
        self.check_loop_back_edge_frozen(&entry_frozen, body_sites);

        // Sites recorded before the loop keep awaiting their own scope's
        // check (an enclosing loop's back edge, or the enclosing function's
        // linear walk).
        self.mutation_sites.extend(outer_sites);
    }

    /// Shared back-edge frozen check for loop bodies (0.1.3 C-T03, D2),
    /// used by both `while` and `for`: every mutation site recorded while
    /// the condition and body were walked is re-checked against the
    /// post-body frozen set (which the in-place walk has already merged
    /// monotonically into `self.frozen`). A binding frozen only *inside*
    /// the body (a closure created there) is frozen from the next
    /// iteration onward, so a mutation of it is reported once at the site
    /// — unless the first walk already reported the same site (a closure
    /// earlier in program order).
    fn check_loop_back_edge_frozen(
        &mut self,
        entry_frozen: &HashMap<BindingId, Span>,
        sites: Vec<(BindingId, String, Span)>,
    ) {
        for (id, name, span) in sites {
            if self.frozen.contains_key(&id)
                && !entry_frozen.contains_key(&id)
                && !self.errors.iter().any(|e| {
                    matches!(&e.kind, TypeckErrorKind::MutationOfCaptured { .. }) && e.span == span
                })
            {
                let captured_span = self.frozen[&id];
                self.errors.push(TypeckError::new(
                    TypeckErrorKind::MutationOfCaptured {
                        name,
                        captured_span,
                    },
                    span,
                ));
            }
        }
    }

    /// A `choose` expression: the scrutinee runs first (a `move` scrutinee
    /// registers the transfer, a bare owned one was rejected by typeck),
    /// then each arm runs from the post-scrutinee snapshot with its
    /// pattern binding declared alive (fresh per arm, D7).
    fn walk_choose(&mut self, e: &mut TypedExprChooseHir) {
        self.walk_expr(&mut e.scrutinee, false);
        let after_scrutinee = self.state.clone();

        let mut arm_exits: Vec<HashMap<BindingId, MoveState>> = Vec::new();
        let mut arm_frozen: Vec<HashMap<BindingId, Span>> = Vec::new();
        for arm in &mut e.arms {
            let mut arm_cx = Cx::new(self.globals, self.global_names, self.errors);
            arm_cx.state = after_scrutinee.clone();
            arm_cx.declared = self.declared.clone();
            arm_cx.frozen = self.frozen.clone();
            let mut bindings = Vec::new();
            pattern_bindings(&arm.pattern, &mut bindings);
            for binding in bindings {
                arm_cx.state.remove(&binding);
                arm_cx.declared.insert(binding);
            }
            if let Some(guard) = &mut arm.guard {
                arm_cx.walk_expr(guard, false);
            }
            arm_cx.walk_block(&mut arm.body, true);
            arm_exits.push(arm_cx.state);
            arm_frozen.push(arm_cx.frozen);
        }

        self.state = after_scrutinee;
        // A closure created in any arm freezes its captures for code after
        // the `choose` (the closure value may escape the arm) — union the
        // arm sets back, conservatively.
        for frozen in arm_frozen {
            self.frozen.extend(frozen);
        }
        let may_fallthrough = !has_otherwise(&e.arms);
        let refs: Vec<&HashMap<BindingId, MoveState>> = arm_exits.iter().collect();
        self.merge_exits(refs, may_fallthrough);
    }

    /// A `select` expression (0.1.0 board D, D-T05): every arm's channel
    /// condition is evaluated read-only before the choice (D36 §3 — the
    /// handle is not moved), then at most one arm body (or the `otherwise`
    /// block) runs from the post-conditions snapshot. Arm bodies are `unit`
    /// statement blocks, so their tails are discarded (`tail_producer =
    /// false`). The select either takes an arm (or `otherwise`) or deadlocks
    /// at runtime, so there is no fallthrough path: `merge_exits` with
    /// `may_fallthrough = false` (an all-arms transfer is a definite move).
    fn walk_select(&mut self, e: &mut TypedExprSelectHir) {
        for arm in &mut e.arms {
            self.walk_expr(&mut arm.channel, false);
        }
        let after_channels = self.state.clone();

        let mut branch_exits: Vec<HashMap<BindingId, MoveState>> = Vec::new();
        let mut branch_frozen: Vec<HashMap<BindingId, Span>> = Vec::new();
        for arm in &mut e.arms {
            let mut arm_cx = Cx::new(self.globals, self.global_names, self.errors);
            arm_cx.state = after_channels.clone();
            arm_cx.declared = self.declared.clone();
            arm_cx.frozen = self.frozen.clone();
            arm_cx.walk_block(&mut arm.body, false);
            branch_exits.push(arm_cx.state);
            branch_frozen.push(arm_cx.frozen);
        }
        if let Some(otherwise) = &mut e.otherwise {
            let mut arm_cx = Cx::new(self.globals, self.global_names, self.errors);
            arm_cx.state = after_channels.clone();
            arm_cx.declared = self.declared.clone();
            arm_cx.frozen = self.frozen.clone();
            arm_cx.walk_block(otherwise, false);
            branch_exits.push(arm_cx.state);
            branch_frozen.push(arm_cx.frozen);
        }

        self.state = after_channels;
        for frozen in branch_frozen {
            self.frozen.extend(frozen);
        }
        let refs: Vec<&HashMap<BindingId, MoveState>> = branch_exits.iter().collect();
        self.merge_exits(refs, false);
    }
}

/// Bindings introduced by a pattern (0.0.7 T02 minimal: recurse for legacy single-binding).
fn pattern_bindings(pat: &TypedPatternHir, out: &mut Vec<BindingId>) {
    match pat {
        TypedPatternHir::Ident { binding_id, .. } => out.push(*binding_id),
        TypedPatternHir::ResultCtor { payload, .. } => pattern_bindings(payload, out),
        TypedPatternHir::Enum { payloads, .. } => {
            for p in payloads {
                pattern_bindings(p, out);
            }
        }
        TypedPatternHir::Or(alts, _) => {
            if let Some(first) = alts.first() {
                pattern_bindings(first, out);
            }
        }
        // 0.1.0 board A (A-T05): a tuple pattern binds the union of its
        // elements' names; the ownership of each is tracked in A-T08 when the
        // destructuring semantics land (the per-element destructure lowering
        // is A-T12, construction opcodes A-T10). Recurse into every element.
        TypedPatternHir::Tuple(elems, _) => {
            for e in elems {
                pattern_bindings(e, out);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => pattern_bindings(pattern, out),
        TypedPatternHir::EnumVariant { .. }
        | TypedPatternHir::Literal(_)
        | TypedPatternHir::Error => {}
    }
}

/// A pattern acts as an `otherwise` fallback when it is the wildcard form
/// (`_` or `otherwise`, parsed as an identifier pattern — see
/// `infer::check_exhaustiveness`).
fn has_otherwise(arms: &[TypedChooseArmHir]) -> bool {
    arms.iter().any(|arm| arm.pattern.is_wildcard())
}

/// Read-only scan: owned-local identifier uses in a condition expression,
/// for the `while` guard's back-edge check (PLAN §3.1.3).
fn collect_owned_local_uses(
    e: &TypedExprHir,
    globals: &HashSet<BindingId>,
    global_names: &HashSet<String>,
    entry: &HashMap<BindingId, MoveState>,
) -> Vec<(BindingId, String, Span)> {
    let mut out: Vec<(BindingId, String, Span)> = Vec::new();
    scan_owned_local_uses(e, &mut out, globals, global_names, entry);
    out
}

fn scan_owned_local_uses(
    e: &TypedExprHir,
    out: &mut Vec<(BindingId, String, Span)>,
    globals: &HashSet<BindingId>,
    global_names: &HashSet<String>,
    entry: &HashMap<BindingId, MoveState>,
) {
    match e {
        TypedExprHir::Ident {
            name,
            binding_id,
            ty,
            access,
            span,
            ..
        } => {
            if ty.is_owned()
                && !globals.contains(binding_id)
                && !global_names.contains(name)
                && *access == Access::Copy
                && entry.get(binding_id).is_none_or(|s| !s.is_moved())
            {
                out.push((*binding_id, name.clone(), *span));
            }
        }
        TypedExprHir::Or(l, r)
        | TypedExprHir::And(l, r)
        | TypedExprHir::Eq(l, r)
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
            scan_owned_local_uses(l, out, globals, global_names, entry);
            scan_owned_local_uses(r, out, globals, global_names, entry);
        }
        TypedExprHir::Cast(inner, _)
        | TypedExprHir::Not(inner)
        | TypedExprHir::Neg(inner)
        | TypedExprHir::Question { operand: inner, .. }
        | TypedExprHir::ResultCtor { value: inner, .. }
        | TypedExprHir::Box(inner, _)
        | TypedExprHir::Deref(inner, _)
        | TypedExprHir::DerefPtr(inner, _)
        | TypedExprHir::Addr { place: inner, .. }
        | TypedExprHir::Await { operand: inner, .. }
        | TypedExprHir::Assign { rhs: inner, .. }
        | TypedExprHir::AssignDeref { rhs: inner, .. }
        | TypedExprHir::AssignDerefPtr { rhs: inner, .. } => {
            scan_owned_local_uses(inner, out, globals, global_names, entry);
        }
        TypedExprHir::Call { callee, args, .. } => {
            scan_owned_local_uses(callee, out, globals, global_names, entry);
            for arg in args {
                scan_owned_local_uses(arg, out, globals, global_names, entry);
            }
        }
        TypedExprHir::Index { arr, idx, .. } => {
            scan_owned_local_uses(arr, out, globals, global_names, entry);
            scan_owned_local_uses(idx, out, globals, global_names, entry);
        }
        // 0.0.6 T04: constructor payloads are plain reads for this scan.
        TypedExprHir::EnumCtor { args, .. } => {
            for a in args {
                scan_owned_local_uses(a, out, globals, global_names, entry);
            }
        }
        TypedExprHir::ArrayLit { elems, .. } => {
            for elem in elems {
                scan_owned_local_uses(elem, out, globals, global_names, entry);
            }
        }
        // 0.1.0 board A (A-T05): scan each tuple element for owned local uses.
        TypedExprHir::TupleLit { elems, .. } => {
            for elem in elems {
                scan_owned_local_uses(elem, out, globals, global_names, entry);
            }
        }
        // 0.0.11 T03: each map pair's key and value are consumed by the
        // literal (the key whitelist makes keys Copy, but the scan is
        // uniform with the array-element shape).
        TypedExprHir::MapLit { pairs, .. } => {
            for (k, v) in pairs {
                scan_owned_local_uses(k, out, globals, global_names, entry);
                scan_owned_local_uses(v, out, globals, global_names, entry);
            }
        }
        TypedExprHir::Field { obj, .. } => {
            scan_owned_local_uses(obj, out, globals, global_names, entry)
        }
        TypedExprHir::StructLit { inits, .. } => {
            for (_, init) in inits {
                scan_owned_local_uses(init, out, globals, global_names, entry);
            }
        }
        TypedExprHir::AssignIndex { index, rhs, .. }
        | TypedExprHir::MapIndexAssign { index, rhs, .. } => {
            scan_owned_local_uses(rhs, out, globals, global_names, entry);
            scan_owned_local_uses(index, out, globals, global_names, entry);
        }
        TypedExprHir::AssignField { rhs, .. } => {
            scan_owned_local_uses(rhs, out, globals, global_names, entry)
        }
        TypedExprHir::GenericArgs(g) => {
            scan_owned_local_uses(&g.base, out, globals, global_names, entry)
        }
        TypedExprHir::Block(b) => scan_block_owned_local_uses(b, out, globals, global_names, entry),
        TypedExprHir::If(i) => {
            scan_owned_local_uses(&i.condition, out, globals, global_names, entry);
            scan_block_owned_local_uses(&i.then_branch, out, globals, global_names, entry);
            for (cond, block) in &i.elif_branches {
                scan_owned_local_uses(cond, out, globals, global_names, entry);
                scan_block_owned_local_uses(block, out, globals, global_names, entry);
            }
            if let Some(else_block) = &i.else_branch {
                scan_block_owned_local_uses(else_block, out, globals, global_names, entry);
            }
        }
        TypedExprHir::While(w) => {
            scan_owned_local_uses(&w.condition, out, globals, global_names, entry);
            scan_block_owned_local_uses(&w.body, out, globals, global_names, entry);
        }
        TypedExprHir::For(f) => {
            scan_owned_local_uses(&f.iterable, out, globals, global_names, entry);
            scan_block_owned_local_uses(&f.body, out, globals, global_names, entry);
        }
        TypedExprHir::Choose(c) => {
            scan_owned_local_uses(&c.scrutinee, out, globals, global_names, entry);
            for arm in &c.arms {
                if let Some(guard) = &arm.guard {
                    scan_owned_local_uses(guard, out, globals, global_names, entry);
                }
                scan_block_owned_local_uses(&arm.body, out, globals, global_names, entry);
            }
        }
        // 0.0.4 T07: channel operations — walk sub-expressions so a moved
        // handle used again is still caught by the back-edge check.
        TypedExprHir::ChannelNew { capacity, .. } => {
            scan_owned_local_uses(capacity, out, globals, global_names, entry);
        }
        TypedExprHir::ChannelSend { channel, value, .. } => {
            scan_owned_local_uses(channel, out, globals, global_names, entry);
            scan_owned_local_uses(value, out, globals, global_names, entry);
        }
        TypedExprHir::ChannelRecv { channel, .. }
        | TypedExprHir::ChannelSplit { channel, .. }
        | TypedExprHir::ChannelClose { channel, .. } => {
            scan_owned_local_uses(channel, out, globals, global_names, entry);
        }
        // 0.1.0 board D, D-T05: select channels and every arm/otherwise block
        // are scanned so a moved handle or local used inside is caught.
        TypedExprHir::Select(sel) => {
            for arm in &sel.arms {
                scan_owned_local_uses(&arm.channel, out, globals, global_names, entry);
                scan_block_owned_local_uses(&arm.body, out, globals, global_names, entry);
            }
            if let Some(otherwise) = &sel.otherwise {
                scan_block_owned_local_uses(otherwise, out, globals, global_names, entry);
            }
        }
        // 0.0.10 T05 (D5): embedded expressions are read positions — recurse
        // so a moved owned local inside `${...}` is still caught.
        TypedExprHir::Interp(parts, _) => {
            for part in parts {
                if let TypedInterpPart::Expr(e, _) = part {
                    scan_owned_local_uses(e, out, globals, global_names, entry);
                }
            }
        }
        // 0.1.3 C-T03: creating a closure moves each non-Copy capture out of
        // the enclosing scope, so a closure in a `while` guard is a use of
        // those owned locals for the back-edge check. The body is not
        // evaluated at guard time and is deliberately not scanned here.
        TypedExprHir::Closure { captures, span, .. } => {
            for cap in captures {
                if !cap.copy
                    && !globals.contains(&cap.binding_id)
                    && !global_names.contains(&cap.name)
                    && entry.get(&cap.binding_id).is_none_or(|s| !s.is_moved())
                {
                    out.push((cap.binding_id, cap.name.clone(), *span));
                }
            }
        }
        TypedExprHir::Int(..)
        | TypedExprHir::Float(..)
        | TypedExprHir::Bool(..)
        | TypedExprHir::Str(..) => {}
    }
}

fn scan_block_owned_local_uses(
    b: &TypedBlockHir,
    out: &mut Vec<(BindingId, String, Span)>,
    globals: &HashSet<BindingId>,
    global_names: &HashSet<String>,
    entry: &HashMap<BindingId, MoveState>,
) {
    for stmt in &b.stmts {
        if let TypedStmtHir::Expr(e, _) = stmt {
            scan_owned_local_uses(e, out, globals, global_names, entry);
        }
    }
    if let Some(tail) = &b.tail_expr {
        scan_owned_local_uses(tail, out, globals, global_names, entry);
    }
}

/// 0.1.1 G-T10 (D6): re-evaluate consuming-position ownership verdicts on
/// monomorphized instances.
///
/// Inside a generic scheme body a bare `T` is opaque — typeck skips
/// `is_copy` / `is_owned` queries on types still containing `Param`, so
/// `y = x` in `func f<T>(x: T)` is neither accepted nor rejected there. Once
/// G-T11 substitutes `T` with a concrete type, this pass applies the same
/// `reject_bare_owned_arg` predicate to every instantiated body: `id(42)`
/// needs no `move`, while `T = string` requires `move x` / `clone x`.
/// It also reports `OwnedChannelArgRequiresMove` for channel sends,
/// `MoveOfCopyType` for `move x` on a Copy instantiation, and the D9
/// `MapValueNotOwned` tuple-Copy conjunction on concrete map value types.
pub(crate) fn check_instantiated_owned_args(program: &TypedHir) -> Vec<TypeckError> {
    let (global_ids, global_names) = collect_global_ids(program);
    let user_param_types: HashMap<String, Vec<Type>> = program
        .items
        .iter()
        .filter_map(|item| match item {
            TypedHirItem::Decl(TypedDeclHir::Func(f)) => Some((
                f.name.clone(),
                f.params.iter().map(|p| p.ty.clone()).collect(),
            )),
            _ => None,
        })
        .collect();
    let mut checker = InstantiatedArgChecker {
        globals: &global_ids,
        global_names: &global_names,
        user_param_types,
        errors: Vec::new(),
    };
    crate::typeck::mono::Walker::new(&mut checker).items(&program.items);
    checker.errors
}

struct InstantiatedArgChecker<'a> {
    globals: &'a HashSet<BindingId>,
    global_names: &'a HashSet<String>,
    user_param_types: HashMap<String, Vec<Type>>,
    errors: Vec<TypeckError>,
}

impl crate::typeck::mono::Visit for InstantiatedArgChecker<'_> {
    fn ty(&mut self, ty: &Type, span: crate::lexer::Span) {
        // G-T10 (D6) / 0.1.0 D9: the map-value tuple-Copy conjunction is
        // deferred from typeck for `Param`-carrying types and re-checked here
        // on each concrete instance.
        if let Type::Map(_, value) = ty
            && let Type::Tuple(elems) = value.as_ref()
            && !elems.iter().all(Type::is_copy)
        {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::MapValueNotOwned {
                    found: (**value).clone(),
                },
                span,
            ));
        }
    }

    fn channel_send_value(&mut self, expr: &TypedExprHir) {
        // PLAN §5.4 / 0.0.4 D6: a bare owned local in a channel send needs
        // `move` / `clone`, decided on the instantiated payload type.
        if let TypedExprHir::Ident {
            name,
            binding_id,
            ty,
            access,
            span,
            ..
        } = expr
            && *access == Access::Copy
            && ty.is_owned()
            && !self.globals.contains(binding_id)
            && !self.global_names.contains(name)
        {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::OwnedChannelArgRequiresMove { name: name.clone() },
                *span,
            ));
        }
    }

    fn call_args(&mut self, callee: &TypedExprHir, args: &[TypedExprHir]) {
        // Mirror `typeck_call`'s builtin dispatch and owned-parameter check:
        // a builtin's arguments are read-only except for Future-carrying
        // values, and a user call's owned parameters are consuming positions
        // (`ref` parameters borrow their argument instead).
        let TypedExprHir::Ident { name, .. } = callee else {
            return;
        };
        let is_builtin = !self.user_param_types.contains_key(name)
            && crate::typeck::builtins::find_builtin(name).is_some();
        for (i, arg) in args.iter().enumerate() {
            let consuming = if is_builtin {
                arg.ty().contains_future()
            } else {
                self.user_param_types
                    .get(name)
                    .and_then(|ps| ps.get(i))
                    .is_some_and(|p| !crate::typeck::mono::contains_placeholder(p) && p.is_owned())
            };
            if consuming {
                self.consumed_expr(arg);
            }
        }
    }

    fn consumed_expr(&mut self, expr: &TypedExprHir) {
        if let TypedExprHir::Ident {
            name,
            binding_id,
            ty,
            access,
            span,
            ..
        } = expr
            && *access == Access::Copy
            && (ty.is_owned() || matches!(ty, Type::Ref(_)))
            && !self.globals.contains(binding_id)
            && !self.global_names.contains(name)
        {
            let reported = match ty {
                Type::Ref(inner) => (**inner).clone(),
                other => other.clone(),
            };
            self.errors.push(TypeckError::new(
                TypeckErrorKind::OwnedArgRequiresMove {
                    name: name.clone(),
                    ty: reported,
                },
                *span,
            ));
        }
    }

    fn ident(&mut self, expr: &TypedExprHir) {
        if let TypedExprHir::Ident {
            name,
            ty,
            access,
            span,
            ..
        } = expr
            && *access == Access::Move
            && ty.is_copy()
        {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::MoveOfCopyType {
                    name: name.clone(),
                    ty: ty.clone(),
                },
                *span,
            ));
        }
    }
}

/// Run the ownership check over a typed program, filling in every
/// `Ident`'s `Access` in place.
///
/// # Arguments
/// - `program`: the `TypedHir` from type inference.
///
/// # Returns
/// Ownership errors (empty on success). Access annotations are filled in
/// regardless.
pub fn check_ownership(program: &mut TypedHir) -> Vec<TypeckError> {
    // 0.1.1 G-T10 (D6): the ownership pass runs only on monomorphized
    // instances, so no `is_copy` / `is_owned` verdict is ever made from a
    // `Type` still carrying `Param` / `Var`. Assert the D5 invariant before
    // any type is queried (PLAN §5 rule 2).
    crate::typeck::mono::assert_no_placeholders(program);
    let (global_ids, global_names) = collect_global_ids(program);
    let mut errors: Vec<TypeckError> = Vec::new();
    for item in program.items.iter_mut() {
        let mut cx = Cx::new(&global_ids, &global_names, &mut errors);
        match item {
            TypedHirItem::Decl(TypedDeclHir::Func(f)) => cx.check_function(f, false),
            // Top-level decl: the global itself is not moveable; its
            // initializer may still contain blocks with owned locals.
            TypedHirItem::Decl(TypedDeclHir::Var(v)) => cx.walk_expr(&mut v.init, false),
            TypedHirItem::Decl(TypedDeclHir::Const(c)) => cx.walk_expr(&mut c.init, false),
            TypedHirItem::Expr(e) => cx.walk_expr(e, false),
            // 0.0.9 T03 (D4): unreachable in a well-typed program (typeck
            // rejects a top-level `break` / `continue`); nothing to walk.
            TypedHirItem::Break(_) => {}
            TypedHirItem::Continue(_) => {}
            TypedHirItem::Import(_) => {}
        }
    }
    errors
}

/// 0.0.2 U05: collect the binding IDs of top-level variables and consts.
/// Returns (binding IDs, fully-qualified names). The name set covers
/// imported globals whose alias `BindingId` differs from the original.
fn collect_global_ids(program: &TypedHir) -> (HashSet<BindingId>, HashSet<String>) {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for item in &program.items {
        match item {
            TypedHirItem::Decl(TypedDeclHir::Var(v)) => {
                ids.insert(v.binding_id);
                names.insert(v.name.clone());
            }
            TypedHirItem::Decl(TypedDeclHir::Const(c)) => {
                ids.insert(c.binding_id);
                names.insert(c.name.clone());
            }
            _ => {}
        }
    }
    (ids, names)
}
