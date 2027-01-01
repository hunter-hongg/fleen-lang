//! 0.1.1 G-T11 (D5/D8): compile-time monomorphization.
//!
//! The pass between `typeck` (inference) and `ownership` / `lower` on the
//! merged [`TypedHir`]. Typeck leaves generic *scheme* templates in the
//! program — [`TypedFuncDeclHir`] entries with non-empty `type_params` whose
//! signatures and bodies carry [`Type::Param(i)`](Type::Param) placeholders.
//! Every direct call or instantiated value names a concrete type-argument
//! tuple (`Call::type_args` / `TypedExprGenericArgsHir::type_args`); this pass
//! turns each `(scheme, concrete args)` pair into one ordinary concrete
//! `Func` with a deterministic mangled name and rewrites every reference to
//! it. The templates are then removed.
//!
//! Three invariants (PLAN D5/D8, DESIGN §9.8):
//! - **No `Param` / `Var` survives** into ownership, `lower`, `codegen`,
//!   `fleen-verify` or `fleen-vm`. `assert_no_placeholders` checks the
//!   output of this pass and is also called at the start of the ownership
//!   pass (G-T10) so no ownership verdict ever queries `is_copy` / `is_owned`
//!   on a placeholder. Declaration-site skeletons (`StructInfo.field_skeleton`,
//!   `EnumInfo.payloads`, `TypedStructDef`, `TypedEnumDef`) are *not* part of
//!   the consumed item tree and legitimately keep `Param`.
//! - **Deterministic worklist keyed by `(scheme, canonical concrete args)`**:
//!   re-instantiating a known key reuses it, so recursive generic functions
//!   terminate; unbounded growth hits [`TypeckErrorKind::MonomorphizationLimit`]
//!   at the planning caps (256 per scheme, 1024 per module).
//! - **Zero bytecode changes**: each instance is a plain `TypedFuncDeclHir`
//!   with concrete types, indistinguishable from a hand-written monomorphic
//!   function at every later stage. Imported `pub` generic schemes arrive as
//!   ordinary templates in the merged `TypedHir` and are instantiated here
//!   with no new cross-module symbol table (D10).

use crate::lexer::Span;
use crate::resolver::hir::{BindingId, HirId};
use crate::typeck::error::{MonomorphizationLimitScope, TypeckError, TypeckErrorKind};
use crate::typeck::typed_hir::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// D8 planning caps (diagnostics policy, not bytecode constants).
const PER_SCHEME_LIMIT: usize = 256;
const MODULE_LIMIT: usize = 1024;

/// Deterministic mangled name for one `(scheme, concrete args)` instance.
/// `<` / `>` are not lexer identifier characters, so a mangled name can
/// never collide with a source-level function name. `Type::name()` is
/// injective over concrete types, so distinct instances get distinct names.
/// Canonical rendering of a concrete type-argument tuple, shared by mangling
/// and worklist keys so the two cannot drift apart.
fn canonical_args(args: &[Type]) -> String {
    args.iter().map(Type::name).collect::<Vec<_>>().join(", ")
}

fn mangle(scheme: &str, args: &[Type]) -> String {
    format!("{}<{}>", scheme, canonical_args(args))
}

/// Whether any `Type::Param` or `Type::Var` occurs in a consumed type.
/// Shares `rewrite_type`'s single composite traversal instead of listing
/// every `Type` arm a second time.
pub(crate) fn contains_placeholder(ty: &Type) -> bool {
    use std::cell::Cell;
    let found = Cell::new(false);
    let _ = rewrite_type(
        ty,
        &|i| {
            found.set(true);
            Type::Param(i)
        },
        &|v| {
            found.set(true);
            Type::Var(v)
        },
    );
    found.get()
}

/// Assert the D5 hard invariant on the consumed item tree of a `TypedHir`.
/// Called by this pass on its output and by the ownership pass (G-T10) before
/// any `is_copy` / `is_owned` verdict is made.
pub(crate) fn assert_no_placeholders(program: &TypedHir) {
    let mut checker = NoPlaceholders;
    Walker::new(&mut checker).items(&program.items);
}

struct NoPlaceholders;

impl Visit for NoPlaceholders {
    fn ty(&mut self, ty: &Type, _span: Span) {
        assert!(
            !contains_placeholder(ty),
            "D5 invariant violated: `{}` reached a consumed TypedHir position; \
             generic schemes must be monomorphized before ownership / lower",
            ty.name()
        );
    }
}

/// The scheme a direct generic call callee or `GenericArgs` base names.
fn scheme_name(expr: &TypedExprHir) -> Option<&str> {
    match expr {
        TypedExprHir::Ident { name, .. } => Some(name),
        TypedExprHir::GenericArgs(g) => match &g.base {
            TypedExprHir::Ident { name, .. } => Some(name.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// The `BindingId` / `HirId` to carry onto the rewritten `Ident` for a
/// mangled function name. When the original base was a function `Ident` its
/// ids are preserved; a synthetic `u32::MAX` pair cannot collide with any
/// real binding or slot, so `lower::is_function_binding` sees a function.
fn callee_ids(expr: &TypedExprHir) -> (BindingId, HirId) {
    match expr {
        TypedExprHir::Ident {
            binding_id, hir_id, ..
        } => (*binding_id, *hir_id),
        TypedExprHir::GenericArgs(g) => callee_ids(&g.base),
        _ => (BindingId(u32::MAX), HirId(u32::MAX)),
    }
}

/// One generic-scheme reference discovered at a call or value site.
pub(crate) struct GenericRef<'a> {
    pub(crate) scheme: &'a str,
    pub(crate) args: &'a [Type],
    pub(crate) span: Span,
}

/// Visitor callbacks for the single immutable TypedHir traversal.
pub(crate) trait Visit {
    fn ty(&mut self, _ty: &Type, _span: Span) {}
    fn generic_ref(&mut self, _reference: GenericRef<'_>) {}
    /// Called on every expression in a value-consuming position (the sites
    /// where `typeck`'s `reject_bare_owned_arg` applies). G-T10's
    /// post-monomorphization ownership check uses this to re-evaluate
    /// ownership on concrete instantiated bodies.
    fn consumed_expr(&mut self, _expr: &TypedExprHir) {}
    /// Called on the payload of a `ChannelSend` (whose diagnostic differs
    /// from `OwnedArgRequiresMove`).
    fn channel_send_value(&mut self, _expr: &TypedExprHir) {}
    /// Called on a call's argument list so visitors can distinguish builtin
    /// calls (where only `Future`-carrying arguments are consuming) from user
    /// calls (whose owned parameters are consuming).
    fn call_args(&mut self, _callee: &TypedExprHir, _args: &[TypedExprHir]) {}
    /// Called on every `Ident` expression (for G-T10's `MoveOfCopyType`
    /// check on instantiated body types).
    fn ident(&mut self, _expr: &TypedExprHir) {}
}

/// One shared immutable walk over every consumed `Type` and every generic
/// reference in a `TypedHir` item list. Used by [`assert_no_placeholders`],
/// the worklist discovery phase, and G-T10's instantiated ownership check.
pub(crate) struct Walker<'a, V: Visit> {
    v: &'a mut V,
    /// Span of the innermost typed node, passed to [`Visit::ty`] so a
    /// post-monomorphization check can report a concrete span.
    span: Span,
}

impl<'a, V: Visit> Walker<'a, V> {
    pub(crate) fn new(v: &'a mut V) -> Self {
        Self {
            v,
            span: Span::SYNTHETIC,
        }
    }

    fn ty(&mut self, ty: &Type) {
        let span = self.span;
        self.v.ty(ty, span);
    }

    pub(crate) fn items(&mut self, items: &[TypedHirItem]) {
        for item in items {
            match item {
                TypedHirItem::Decl(decl) => self.decl(decl),
                TypedHirItem::Expr(e) => self.expr(e),
                TypedHirItem::Import(_) | TypedHirItem::Break(_) | TypedHirItem::Continue(_) => {}
            }
        }
    }

    fn decl(&mut self, decl: &TypedDeclHir) {
        self.span = match decl {
            TypedDeclHir::Func(f) => f.span,
            TypedDeclHir::Var(v) => v.span,
            TypedDeclHir::Const(c) => c.span,
        };
        match decl {
            TypedDeclHir::Func(f) => {
                for p in &f.params {
                    self.ty(&p.ty);
                }
                if let Some(ret) = &f.ret_type {
                    self.ty(ret);
                }
                self.func_body(&f.body);
            }
            TypedDeclHir::Var(v) => {
                if let Some(ty) = &v.ty {
                    self.ty(ty);
                }
                self.v.consumed_expr(&v.init);
                self.expr(&v.init);
            }
            TypedDeclHir::Const(c) => {
                if let Some(ty) = &c.ty {
                    self.ty(ty);
                }
                self.expr(&c.init);
            }
        }
    }

    fn func_body(&mut self, body: &TypedFuncBodyHir) {
        match body {
            TypedFuncBodyHir::SingleExpr(e) => self.expr(e),
            TypedFuncBodyHir::Block(b) => self.block(b),
        }
    }

    fn block(&mut self, b: &TypedBlockHir) {
        self.span = b.span;
        for stmt in &b.stmts {
            self.stmt(stmt);
        }
        if let Some(tail) = &b.tail_expr {
            self.expr(tail);
        }
        self.ty(&b.ty);
    }

    fn stmt(&mut self, stmt: &TypedStmtHir) {
        match stmt {
            TypedStmtHir::Decl(d) => self.decl(d),
            TypedStmtHir::Expr(e, _) => self.expr(e),
            TypedStmtHir::Destructure { pattern, value, .. } => {
                self.pattern(pattern);
                self.expr(value);
            }
            TypedStmtHir::Break(_) | TypedStmtHir::Continue(_) | TypedStmtHir::Error => {}
        }
    }

    fn pattern(&mut self, p: &TypedPatternHir) {
        self.span = p.span();
        match p {
            TypedPatternHir::Literal(e) => self.expr(e),
            TypedPatternHir::Ident { ty, .. } | TypedPatternHir::TypeGuard { ty, .. } => {
                self.ty(ty);
                if let TypedPatternHir::TypeGuard { pattern, .. } = p {
                    self.pattern(pattern);
                }
            }
            TypedPatternHir::ResultCtor { payload, .. } => self.pattern(payload),
            TypedPatternHir::Enum { payloads, .. } => {
                for p in payloads {
                    self.pattern(p);
                }
            }
            TypedPatternHir::EnumVariant { .. } | TypedPatternHir::Error => {}
            TypedPatternHir::Or(alts, _) | TypedPatternHir::Tuple(alts, _) => {
                for p in alts {
                    self.pattern(p);
                }
            }
        }
    }

    fn expr(&mut self, e: &TypedExprHir) {
        self.span = e.span();
        match e {
            TypedExprHir::Assign { rhs, ty, .. } => {
                self.v.consumed_expr(rhs);
                self.expr(rhs);
                self.ty(ty);
            }
            TypedExprHir::If(i) => {
                self.expr(&i.condition);
                self.block(&i.then_branch);
                for (cond, b) in &i.elif_branches {
                    self.expr(cond);
                    self.block(b);
                }
                if let Some(e) = &i.else_branch {
                    self.block(e);
                }
                self.ty(&i.ty);
            }
            TypedExprHir::While(w) => {
                self.expr(&w.condition);
                self.block(&w.body);
                self.ty(&w.ty);
            }
            TypedExprHir::For(f) => {
                self.pattern(&f.binding);
                self.expr(&f.iterable);
                self.ty(&f.elem_ty);
                self.block(&f.body);
                self.ty(&f.ty);
            }
            TypedExprHir::Choose(c) => {
                self.v.consumed_expr(&c.scrutinee);
                self.expr(&c.scrutinee);
                for arm in &c.arms {
                    self.pattern(&arm.pattern);
                    if let Some(g) = &arm.guard {
                        self.expr(g);
                    }
                    self.block(&arm.body);
                }
                self.ty(&c.ty);
            }
            TypedExprHir::Select(s) => {
                for arm in &s.arms {
                    self.expr(&arm.channel);
                    self.block(&arm.body);
                }
                if let Some(b) = &s.otherwise {
                    self.block(b);
                }
                self.ty(&s.ty);
            }
            TypedExprHir::Or(a, b)
            | TypedExprHir::And(a, b)
            | TypedExprHir::Eq(a, b)
            | TypedExprHir::Ne(a, b)
            | TypedExprHir::Lt(a, b)
            | TypedExprHir::Gt(a, b)
            | TypedExprHir::Le(a, b)
            | TypedExprHir::Ge(a, b)
            | TypedExprHir::Add(a, b)
            | TypedExprHir::Sub(a, b)
            | TypedExprHir::Mul(a, b)
            | TypedExprHir::Div(a, b)
            | TypedExprHir::Mod(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            TypedExprHir::Not(a) | TypedExprHir::Neg(a) | TypedExprHir::Cast(a, _) => {
                self.expr(a);
            }
            TypedExprHir::Question { operand, ty, .. }
            | TypedExprHir::Await { operand, ty, .. } => {
                self.expr(operand);
                self.ty(ty);
            }
            TypedExprHir::ResultCtor { value, ty, .. } => {
                self.v.consumed_expr(value);
                self.expr(value);
                self.ty(ty);
            }
            TypedExprHir::EnumCtor {
                payload_tys,
                args,
                ty,
                ..
            } => {
                for t in payload_tys {
                    self.ty(t);
                }
                for a in args {
                    self.v.consumed_expr(a);
                    self.expr(a);
                }
                self.ty(ty);
            }
            TypedExprHir::Box(a, _) => {
                self.v.consumed_expr(a);
                self.expr(a);
            }
            TypedExprHir::Deref(a, _) | TypedExprHir::DerefPtr(a, _) => {
                self.expr(a);
            }
            TypedExprHir::Addr { place, ty, .. } => {
                self.expr(place);
                self.ty(ty);
            }
            TypedExprHir::AssignDerefPtr { rhs, ty, .. }
            | TypedExprHir::AssignDeref { rhs, ty, .. }
            | TypedExprHir::AssignField { rhs, ty, .. } => {
                self.v.consumed_expr(rhs);
                self.expr(rhs);
                self.ty(ty);
            }
            TypedExprHir::AssignIndex { index, rhs, ty, .. }
            | TypedExprHir::MapIndexAssign { index, rhs, ty, .. } => {
                self.v.consumed_expr(rhs);
                self.expr(rhs);
                self.ty(ty);
                self.expr(index);
            }
            TypedExprHir::ArrayLit { elems, ty, .. } => {
                for elem in elems {
                    self.v.consumed_expr(elem);
                    self.expr(elem);
                }
                self.ty(ty);
            }
            TypedExprHir::TupleLit { elems, ty, .. } => {
                for elem in elems {
                    self.expr(elem);
                }
                self.ty(ty);
            }
            TypedExprHir::MapLit { pairs, ty, .. } => {
                for (k, v) in pairs {
                    self.expr(k);
                    self.expr(v);
                }
                self.ty(ty);
            }
            TypedExprHir::StructLit { inits, ty, .. } => {
                for (_, init) in inits {
                    self.v.consumed_expr(init);
                    self.expr(init);
                }
                self.ty(ty);
            }
            TypedExprHir::Call {
                callee,
                args,
                ty,
                partial,
                type_args,
            } => {
                self.expr(callee);
                self.v.call_args(callee, args);
                for a in args {
                    self.expr(a);
                }
                self.ty(ty);
                if let Some(ps) = partial {
                    for t in ps {
                        self.ty(t);
                    }
                }
                if let Some(tas) = type_args {
                    for t in tas {
                        self.ty(t);
                    }
                    if let Some(name) = scheme_name(callee) {
                        self.v.generic_ref(GenericRef {
                            scheme: name,
                            args: tas,
                            span: callee.span(),
                        });
                    }
                }
            }
            TypedExprHir::Index { arr, idx, ty, .. } => {
                self.expr(arr);
                self.expr(idx);
                self.ty(ty);
            }
            TypedExprHir::GenericArgs(g) => {
                for t in &g.type_args {
                    self.ty(t);
                }
                self.ty(&g.ty);
                self.expr(&g.base);
                if let Some(name) = scheme_name(&g.base) {
                    self.v.generic_ref(GenericRef {
                        scheme: name,
                        args: &g.type_args,
                        span: g.span,
                    });
                }
            }
            TypedExprHir::Field { obj, ty, .. } => {
                self.expr(obj);
                self.ty(ty);
            }
            TypedExprHir::Int(_, _)
            | TypedExprHir::Float(_, _)
            | TypedExprHir::Bool(_, _)
            | TypedExprHir::Str(_, _) => {}
            TypedExprHir::Interp(parts, _) => {
                for part in parts {
                    if let TypedInterpPart::Expr(e, _) = part {
                        self.expr(e);
                    }
                }
            }
            TypedExprHir::Ident { ty, .. } => {
                self.v.ident(e);
                self.ty(ty);
            }
            TypedExprHir::Block(b) => self.block(b),
            TypedExprHir::ChannelNew {
                capacity,
                payload_ty,
                ..
            } => {
                self.expr(capacity);
                self.ty(payload_ty);
            }
            TypedExprHir::ChannelSend {
                channel,
                value,
                payload_ty,
                ..
            } => {
                self.expr(channel);
                self.v.channel_send_value(value);
                self.expr(value);
                self.ty(payload_ty);
            }
            TypedExprHir::ChannelRecv {
                channel,
                payload_ty,
                ..
            } => {
                self.expr(channel);
                self.ty(payload_ty);
            }
            TypedExprHir::ChannelSplit { channel, .. }
            | TypedExprHir::ChannelClose { channel, .. } => self.expr(channel),
            TypedExprHir::Closure {
                params,
                captures,
                body,
                ty,
                ..
            } => {
                for p in params {
                    self.ty(&p.ty);
                }
                for cap in captures {
                    self.ty(&cap.ty);
                }
                self.expr(body);
                self.ty(ty);
            }
        }
    }
}

/// Discovery visitor: enqueue every concrete `(scheme, args)` reference.
struct Collector<'a> {
    worklist: &'a mut Monomorphizer,
}

impl Visit for Collector<'_> {
    fn generic_ref(&mut self, reference: GenericRef<'_>) {
        // Only references to declared schemes are instantiated. Arguments
        // still carrying `Param` come from a template body and are skipped:
        // their concrete counterparts are discovered from the instantiated
        // bodies themselves.
        if self.worklist.templates.contains_key(reference.scheme)
            && !reference.args.iter().any(contains_placeholder)
        {
            self.worklist
                .enqueue(reference.scheme, reference.args.to_vec(), reference.span);
        }
    }
}

struct InstanceKey {
    scheme: String,
    args: Vec<Type>,
}

/// State of the D8 worklist: templates, deduplicated concrete instances and
/// the two instance caps.
struct Monomorphizer {
    templates: HashMap<String, TypedFuncDeclHir>,
    queue: VecDeque<InstanceKey>,
    seen: HashSet<(String, String)>,
    instances_per_scheme: HashMap<String, usize>,
    total_instances: usize,
    errors: Vec<TypeckError>,
}

impl Monomorphizer {
    /// Emit a cap diagnostic at most once per scope, so a program with many
    /// remaining call sites does not flood the diagnostics.
    fn report_limit(
        &mut self,
        scope: MonomorphizationLimitScope,
        name: &str,
        cap: usize,
        span: Span,
    ) {
        if !self.errors.iter().any(|e| {
            matches!(
                &e.kind,
                TypeckErrorKind::MonomorphizationLimit { scope: s, .. } if *s == scope
            )
        }) {
            self.errors.push(TypeckError::new(
                TypeckErrorKind::MonomorphizationLimit {
                    name: name.to_string(),
                    cap,
                    scope,
                },
                span,
            ));
        }
    }

    fn enqueue(&mut self, scheme: &str, args: Vec<Type>, span: Span) -> String {
        let name = mangle(scheme, &args);
        let key = (scheme.to_string(), canonical_args(&args));
        if self.seen.insert(key) {
            let per = self
                .instances_per_scheme
                .entry(scheme.to_string())
                .or_insert(0);
            if *per >= PER_SCHEME_LIMIT {
                self.report_limit(
                    MonomorphizationLimitScope::PerScheme,
                    scheme,
                    PER_SCHEME_LIMIT,
                    span,
                );
                return name;
            }
            // D8's per-module cap counts *all* distinct instances generated,
            // not just the pending worklist depth (which can stay small when
            // instances are consumed as fast as they are enqueued).
            if self.total_instances >= MODULE_LIMIT {
                self.report_limit(
                    MonomorphizationLimitScope::PerModule,
                    scheme,
                    MODULE_LIMIT,
                    span,
                );
                return name;
            }
            *per += 1;
            self.total_instances += 1;
            self.queue.push_back(InstanceKey {
                scheme: scheme.to_string(),
                args,
            });
        }
        name
    }
}

/// Mutating rewrite for one concrete substitution (or `None` for
/// non-template items). Substitutes `Type::Param(i)` in every consumed type
/// and replaces every generic reference with its mangled instance name.
struct RewriteCtx<'a> {
    mono: &'a mut Monomorphizer,
    subst: Option<&'a [Type]>,
}

impl RewriteCtx<'_> {
    fn ty(&self, ty: &Type) -> Type {
        match self.subst {
            Some(args) => substitute_params(ty, args),
            None => ty.clone(),
        }
    }

    fn enqueue(&mut self, scheme: &str, args: &[Type], span: Span) -> String {
        let concrete: Vec<Type> = args.iter().map(|t| self.ty(t)).collect();
        self.mono.enqueue(scheme, concrete, span)
    }

    fn items(&mut self, items: &mut [TypedHirItem]) {
        for item in items {
            // Templates are dropped after rewriting; leave them untouched.
            if matches!(
                item,
                TypedHirItem::Decl(TypedDeclHir::Func(f)) if !f.type_params.is_empty()
            ) {
                continue;
            }
            match item {
                TypedHirItem::Decl(decl) => self.decl(decl),
                TypedHirItem::Expr(e) => self.expr(e),
                TypedHirItem::Import(_) | TypedHirItem::Break(_) | TypedHirItem::Continue(_) => {}
            }
        }
    }

    fn decl(&mut self, decl: &mut TypedDeclHir) {
        match decl {
            TypedDeclHir::Func(f) => {
                for p in &mut f.params {
                    p.ty = self.ty(&p.ty);
                }
                if let Some(ret) = &mut f.ret_type {
                    *ret = self.ty(ret);
                }
                self.func_body(&mut f.body);
            }
            TypedDeclHir::Var(v) => {
                if let Some(ty) = &mut v.ty {
                    *ty = self.ty(ty);
                }
                self.expr(&mut v.init);
            }
            TypedDeclHir::Const(c) => {
                if let Some(ty) = &mut c.ty {
                    *ty = self.ty(ty);
                }
                self.expr(&mut c.init);
            }
        }
    }

    fn func_body(&mut self, body: &mut TypedFuncBodyHir) {
        match body {
            TypedFuncBodyHir::SingleExpr(e) => self.expr(e),
            TypedFuncBodyHir::Block(b) => self.block(b),
        }
    }

    fn block(&mut self, b: &mut TypedBlockHir) {
        for stmt in &mut b.stmts {
            self.stmt(stmt);
        }
        if let Some(tail) = &mut b.tail_expr {
            self.expr(tail);
        }
        b.ty = self.ty(&b.ty);
    }

    fn stmt(&mut self, stmt: &mut TypedStmtHir) {
        match stmt {
            TypedStmtHir::Decl(d) => self.decl(d),
            TypedStmtHir::Expr(e, _) => self.expr(e),
            TypedStmtHir::Destructure { pattern, value, .. } => {
                self.pattern(pattern);
                self.expr(value);
            }
            TypedStmtHir::Break(_) | TypedStmtHir::Continue(_) | TypedStmtHir::Error => {}
        }
    }

    fn pattern(&mut self, p: &mut TypedPatternHir) {
        match p {
            TypedPatternHir::Literal(e) => self.expr(e),
            TypedPatternHir::Ident { ty, .. } => *ty = self.ty(ty),
            TypedPatternHir::TypeGuard { pattern, ty, .. } => {
                *ty = self.ty(ty);
                self.pattern(pattern);
            }
            TypedPatternHir::ResultCtor { payload, .. } => self.pattern(payload),
            TypedPatternHir::Enum { payloads, .. } => {
                for p in payloads {
                    self.pattern(p);
                }
            }
            TypedPatternHir::EnumVariant { .. } | TypedPatternHir::Error => {}
            TypedPatternHir::Or(alts, _) | TypedPatternHir::Tuple(alts, _) => {
                for p in alts {
                    self.pattern(p);
                }
            }
        }
    }

    fn expr(&mut self, e: &mut TypedExprHir) {
        match e {
            TypedExprHir::Assign { rhs, ty, .. } => {
                self.expr(rhs);
                *ty = self.ty(ty);
            }
            TypedExprHir::If(i) => {
                self.expr(&mut i.condition);
                self.block(&mut i.then_branch);
                for (cond, b) in &mut i.elif_branches {
                    self.expr(cond);
                    self.block(b);
                }
                if let Some(b) = &mut i.else_branch {
                    self.block(b);
                }
                i.ty = self.ty(&i.ty);
            }
            TypedExprHir::While(w) => {
                self.expr(&mut w.condition);
                self.block(&mut w.body);
                w.ty = self.ty(&w.ty);
            }
            TypedExprHir::For(f) => {
                self.pattern(&mut f.binding);
                self.expr(&mut f.iterable);
                f.elem_ty = self.ty(&f.elem_ty);
                self.block(&mut f.body);
                f.ty = self.ty(&f.ty);
            }
            TypedExprHir::Choose(c) => {
                self.expr(&mut c.scrutinee);
                for arm in &mut c.arms {
                    self.pattern(&mut arm.pattern);
                    if let Some(g) = &mut arm.guard {
                        self.expr(g);
                    }
                    self.block(&mut arm.body);
                }
                c.ty = self.ty(&c.ty);
            }
            TypedExprHir::Select(s) => {
                for arm in &mut s.arms {
                    self.expr(&mut arm.channel);
                    self.block(&mut arm.body);
                }
                if let Some(b) = &mut s.otherwise {
                    self.block(b);
                }
                s.ty = self.ty(&s.ty);
            }
            TypedExprHir::Or(a, b)
            | TypedExprHir::And(a, b)
            | TypedExprHir::Eq(a, b)
            | TypedExprHir::Ne(a, b)
            | TypedExprHir::Lt(a, b)
            | TypedExprHir::Gt(a, b)
            | TypedExprHir::Le(a, b)
            | TypedExprHir::Ge(a, b)
            | TypedExprHir::Add(a, b)
            | TypedExprHir::Sub(a, b)
            | TypedExprHir::Mul(a, b)
            | TypedExprHir::Div(a, b)
            | TypedExprHir::Mod(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            TypedExprHir::Not(a) | TypedExprHir::Neg(a) | TypedExprHir::Cast(a, _) => {
                self.expr(a);
            }
            TypedExprHir::Question { operand, ty, .. }
            | TypedExprHir::Await { operand, ty, .. } => {
                self.expr(operand);
                *ty = self.ty(ty);
            }
            TypedExprHir::ResultCtor { value, ty, .. } => {
                self.expr(value);
                *ty = self.ty(ty);
            }
            TypedExprHir::EnumCtor {
                payload_tys,
                args,
                ty,
                ..
            } => {
                for t in payload_tys {
                    *t = self.ty(t);
                }
                for a in args {
                    self.expr(a);
                }
                *ty = self.ty(ty);
            }
            TypedExprHir::Box(a, _) | TypedExprHir::Deref(a, _) | TypedExprHir::DerefPtr(a, _) => {
                self.expr(a);
            }
            TypedExprHir::Addr { place, ty, .. } => {
                self.expr(place);
                *ty = self.ty(ty);
            }
            TypedExprHir::AssignDerefPtr { rhs, ty, .. }
            | TypedExprHir::AssignDeref { rhs, ty, .. }
            | TypedExprHir::AssignField { rhs, ty, .. } => {
                self.expr(rhs);
                *ty = self.ty(ty);
            }
            TypedExprHir::AssignIndex { index, rhs, ty, .. }
            | TypedExprHir::MapIndexAssign { index, rhs, ty, .. } => {
                self.expr(rhs);
                *ty = self.ty(ty);
                self.expr(index);
            }
            TypedExprHir::ArrayLit { elems, ty, .. } | TypedExprHir::TupleLit { elems, ty, .. } => {
                for elem in elems {
                    self.expr(elem);
                }
                *ty = self.ty(ty);
            }
            TypedExprHir::MapLit { pairs, ty, .. } => {
                for (k, v) in pairs {
                    self.expr(k);
                    self.expr(v);
                }
                *ty = self.ty(ty);
            }
            TypedExprHir::StructLit { inits, ty, .. } => {
                for (_, init) in inits {
                    self.expr(init);
                }
                *ty = self.ty(ty);
            }
            TypedExprHir::Call {
                callee,
                args,
                ty,
                partial,
                type_args,
            } => {
                for a in args {
                    self.expr(a);
                }
                *ty = self.ty(ty);
                if let Some(ps) = partial {
                    for t in ps {
                        *t = self.ty(t);
                    }
                }
                if let Some(tas) = type_args.take()
                    && let Some(scheme) = scheme_name(callee)
                {
                    // 0.1.2 S-T03: shape-method dispatch. The type arg is the
                    // receiver/target type; resolve to the conform impl name.
                    if let Some(rest) = scheme.strip_prefix("__shape_dispatch__") {
                        let concrete_target = self.ty(&tas[0]);
                        let mangled = format!("{}#{}", rest, concrete_target.name());
                        let (binding_id, hir_id) = callee_ids(callee);
                        let callee_ty = self.ty(&callee.ty());
                        let callee_span = callee.span();
                        **callee = TypedExprHir::Ident {
                            name: mangled,
                            binding_id,
                            ty: callee_ty,
                            access: Access::Copy,
                            hir_id,
                            span: callee_span,
                        };
                    } else {
                        let mangled = self.enqueue(scheme, &tas, callee.span());
                        let (binding_id, hir_id) = callee_ids(callee);
                        let callee_ty = self.ty(&callee.ty());
                        let callee_span = callee.span();
                        **callee = TypedExprHir::Ident {
                            name: mangled,
                            binding_id,
                            ty: callee_ty,
                            access: Access::Copy,
                            hir_id,
                            span: callee_span,
                        };
                    }
                } else {
                    self.expr(callee);
                }
            }
            TypedExprHir::Index { arr, idx, ty, .. } => {
                self.expr(arr);
                self.expr(idx);
                *ty = self.ty(ty);
            }
            TypedExprHir::GenericArgs(g) => {
                if let Some(scheme) = scheme_name(&g.base) {
                    if let Some(rest) = scheme.strip_prefix("__shape_dispatch__") {
                        let concrete_target = self.ty(&g.type_args[0]);
                        let mangled = format!("{}#{}", rest, concrete_target.name());
                        let ty = self.ty(&g.ty);
                        let (binding_id, hir_id) = callee_ids(&g.base);
                        let span = g.span;
                        *e = TypedExprHir::Ident {
                            name: mangled,
                            binding_id,
                            ty,
                            access: Access::Copy,
                            hir_id,
                            span,
                        };
                    } else {
                        let mangled = self.enqueue(scheme, &g.type_args, g.span);
                        let ty = self.ty(&g.ty);
                        let (binding_id, hir_id) = callee_ids(&g.base);
                        let span = g.span;
                        *e = TypedExprHir::Ident {
                            name: mangled,
                            binding_id,
                            ty,
                            access: Access::Copy,
                            hir_id,
                            span,
                        };
                    }
                } else {
                    // Total fallback for a malformed tree: substitute the
                    // types and keep the node rather than panicking.
                    self.expr(&mut g.base);
                    for t in &mut g.type_args {
                        *t = self.ty(t);
                    }
                    g.ty = self.ty(&g.ty);
                }
            }
            TypedExprHir::Field { obj, ty, .. } => {
                self.expr(obj);
                *ty = self.ty(ty);
            }
            TypedExprHir::Int(_, _)
            | TypedExprHir::Float(_, _)
            | TypedExprHir::Bool(_, _)
            | TypedExprHir::Str(_, _) => {}
            TypedExprHir::Interp(parts, _) => {
                for part in parts {
                    if let TypedInterpPart::Expr(expr, _) = part {
                        self.expr(expr);
                    }
                }
            }
            TypedExprHir::Ident { ty, .. } => *ty = self.ty(ty),
            TypedExprHir::Block(b) => self.block(b),
            TypedExprHir::ChannelNew {
                capacity,
                payload_ty,
                ..
            } => {
                self.expr(capacity);
                *payload_ty = self.ty(payload_ty);
            }
            TypedExprHir::ChannelSend {
                channel,
                value,
                payload_ty,
                ..
            } => {
                self.expr(channel);
                self.expr(value);
                *payload_ty = self.ty(payload_ty);
            }
            TypedExprHir::ChannelRecv {
                channel,
                payload_ty,
                ..
            } => {
                self.expr(channel);
                *payload_ty = self.ty(payload_ty);
            }
            TypedExprHir::ChannelSplit { channel, .. }
            | TypedExprHir::ChannelClose { channel, .. } => self.expr(channel),
            TypedExprHir::Closure {
                params,
                captures,
                body,
                ty,
                ..
            } => {
                for p in params {
                    p.ty = self.ty(&p.ty);
                }
                for cap in captures {
                    cap.ty = self.ty(&cap.ty);
                    // 0.1.3 C-T03: the copy/move verdict is type-dependent and
                    // is re-decided on the concrete instantiated type through
                    // the shared `TypedCaptureHir::is_copy_capture` rule: a
                    // capture already marked Copy stays Copy, and a concrete
                    // Copy argument type makes it a snapshot.
                    cap.copy = cap.copy || cap.is_copy_capture(false);
                }
                self.expr(body);
                *ty = self.ty(ty);
            }
        }
    }
}

/// Monomorphize a typed program: replace every generic scheme template with
/// one concrete `Func` per `(scheme, concrete type-args)` pair and rewrite
/// every reference to its mangled name.
///
/// Returns `Err` with [`TypeckErrorKind::MonomorphizationLimit`] if the D8
/// per-scheme or per-module cap is exceeded. Otherwise asserts the D5
/// invariant on the returned `TypedHir`.
pub(super) fn monomorphize(mut typed: TypedHir) -> Result<TypedHir, Vec<TypeckError>> {
    let mut templates = HashMap::new();
    for item in &typed.items {
        if let TypedHirItem::Decl(TypedDeclHir::Func(f)) = item
            && !f.type_params.is_empty()
        {
            templates.insert(f.name.clone(), f.clone());
        }
    }
    if templates.is_empty() {
        assert_no_placeholders(&typed);
        return Ok(typed);
    }

    let mut mono = Monomorphizer {
        templates,
        queue: VecDeque::new(),
        seen: HashSet::new(),
        instances_per_scheme: HashMap::new(),
        total_instances: 0,
        errors: Vec::new(),
    };
    Walker::new(&mut Collector {
        worklist: &mut mono,
    })
    .items(&typed.items);
    if !mono.errors.is_empty() {
        return Err(mono.errors);
    }

    RewriteCtx {
        mono: &mut mono,
        subst: None,
    }
    .items(&mut typed.items);

    typed.items.retain(|item| {
        !matches!(
            item,
            TypedHirItem::Decl(TypedDeclHir::Func(f)) if !f.type_params.is_empty()
        )
    });

    while let Some(key) = mono.queue.pop_front() {
        let mut instance = mono.templates[&key.scheme].clone();
        instance.name = mangle(&key.scheme, &key.args);
        instance.type_params.clear();
        RewriteCtx {
            mono: &mut mono,
            subst: Some(&key.args),
        }
        .func_body(&mut instance.body);
        // A cap hit while rewriting an instance leaves dangling mangled
        // references, so stop before emitting anything into the output.
        if !mono.errors.is_empty() {
            return Err(mono.errors);
        }
        for p in &mut instance.params {
            p.ty = substitute_params(&p.ty, &key.args);
        }
        if let Some(ret) = &mut instance.ret_type {
            *ret = substitute_params(ret, &key.args);
        }
        typed
            .items
            .push(TypedHirItem::Decl(TypedDeclHir::Func(instance)));
    }

    assert_no_placeholders(&typed);
    Ok(typed)
}
