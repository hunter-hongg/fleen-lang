//! Type inference for the type checker.
//!
//! This module contains the core type inference logic, transforming
//! HIR expressions into Typed HIR expressions with type information.

use crate::lexer::Span;
use crate::parser::ast::{self, *};
use crate::resolver::hir::*;
use crate::resolver::scope::{Binding, BindingKind, ScopeStack};
use crate::typeck::builtins::{
    BuiltinParam, VarConflict, collect_bindings, contains_unbound_var, find_builtin,
};
use crate::typeck::error::{TypeckError, TypeckErrorKind};
use crate::typeck::typed_hir::{
    Access, EnumId, EnumInfo, StructId, StructInfo, Type, TypedBlockHir, TypedCaptureHir,
    TypedChooseArmHir, TypedClosureParamHir, TypedConstDeclHir, TypedDeclHir, TypedEnumDef,
    TypedEnumVariantDef, TypedExprChooseHir, TypedExprForHir, TypedExprGenericArgsHir,
    TypedExprHir, TypedExprIfHir, TypedExprSelectHir, TypedExprWhileHir, TypedFuncBodyHir,
    TypedFuncDeclHir, TypedHir, TypedHirItem, TypedInterpPart, TypedParamHir, TypedPatternHir,
    TypedSelectArmHir, TypedStmtHir, TypedStructDef, TypedVarBindingHir, substitute_params,
    visit_params,
};
use crate::typeck::unify::{as_func_type, as_result_type, unify, unify_arg, unify_assign};
use std::collections::{HashMap, HashSet, VecDeque};

/// One struct-table entry (0.0.3 V02). Built in three phases by
/// [`TypeChecker::collect_structs`]: names registered, copy-ness computed
/// in dependency order (against the raw AST field types), then converted
/// field types filled in.
#[derive(Debug, Clone)]
struct StructEntry {
    name: String,
    /// Declared fields in declaration order, with converted types.
    fields: Vec<(String, Type, Span)>,
    /// D2 cached verdict: a struct is Copy iff every field is Copy.
    copy: bool,
    decl_span: Span,
    /// Declaration-local type parameters in declaration order (0.1.1
    /// G-T06, D1); empty for a monomorphic struct. Drives the
    /// `Param(i)` conversion of field types, mirroring the 0.0.7 enum
    /// mechanism (`EnumEntry::type_params` + `convert_enum_payloads`).
    type_params: Vec<String>,
    /// `true` once phase-3 field conversion has completed for this struct.
    converted: bool,
}

impl StructEntry {
    /// Declaration-order index of a field, if declared.
    fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|(n, _, _)| n == name)
    }
}

/// 0.1.1 G-T07/G-T08 (D5): a generic function's signature scheme —
/// declaration-order type-parameter names plus parameter/return types with
/// `Type::Param(i)` placeholders. The instantiation pass substitutes the
/// resolved type-argument tuple into `params` / `ret` and gets a concrete
/// `Type::Func` (never a bare return type).
/// 0.1.2 S-T03: converted shape bound for a generic scheme.
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct SchemeBound {
    shape: String,
    args: Vec<Type>,
    span: Span,
}

#[derive(Debug, Clone)]
struct FuncScheme {
    type_param_names: Vec<String>,
    /// Per-type-parameter shape bounds (parallel to names). 0.1.2 S-T03.
    type_param_bounds: Vec<Vec<SchemeBound>>,
    params: Vec<Type>,
    ret: Type,
}

/// 0.1.2 S-T03: a shape declaration's typeck view.
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct ShapeDeclInfo {
    type_params: Vec<String>,
    /// Method name -> (non-self param types, return type), with shape type
    /// params converted to `Type::Param(i)`.
    methods: HashMap<String, (Vec<Type>, Type)>,
}

/// 0.1.2 S-T03: a resolved conform implementation.
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct ConformInfo {
    target: Type,
    shape: String,
    shape_args: Vec<Type>,
    /// shape method name -> emitted concrete function name.
    method_impls: HashMap<String, String>,
}

impl FuncScheme {
    /// Substitute `type_args` into the scheme's function signature.
    fn instantiate(&self, type_args: &[Type]) -> (Vec<Type>, Type) {
        (
            self.params
                .iter()
                .map(|p| substitute_params(p, type_args))
                .collect(),
            substitute_params(&self.ret, type_args),
        )
    }
}

/// One registered enum declaration (0.0.6 T04), indexed by [`EnumId`].
/// Mirrors [`StructEntry`]: raw payload types are kept until every verdict
/// is final so the enum↔struct copy dependency can reach a fixed point.
struct EnumEntry {
    name: String,
    /// Declared variants in declaration order: (name, raw payload types,
    /// span). Raw (`ast::Type`) payloads are retained for the copy fixed
    /// point; `convert_type` turns them into `Type` on demand.
    variants: Vec<EnumVariantEntry>,
    /// Declaration-local type parameters in declaration order (0.0.7
    /// T04/D1); empty for a monomorphic enum. Drives the payload-skeleton
    /// conversion (`T` → `Type::Param(i)`) and every use-site arity check.
    type_params: Vec<String>,
    /// D2 cached verdict: an enum is Copy iff every variant's payload is
    /// Copy. Final after the fixed-point pass. For a parameterized enum this
    /// stays `false` (a `Param` payload is not statically Copy); the real
    /// verdict is computed per use site from the substituted payloads (D2).
    copy: bool,
    decl_span: Span,
    /// Payload-skeleton conversion state (0.0.7 T04): `false` until
    /// `convert_enum_payloads` has produced the final `variants`.
    converted: bool,
    /// Canonical `EnumInfo` built once at the end of payload conversion
    /// (0.0.7 T04, §9): every bare-enum mention clones this instead of
    /// re-running the name/BoxedStr/payload map. `None` until converted.
    info: Option<EnumInfo>,
}

/// A single variant within an [`EnumEntry`].
struct EnumVariantEntry {
    name: String,
    /// Converted payload types (final after `collect_enums` phase 3).
    payload_types: Vec<Type>,
}

/// Kind of reference edge in the cycle-detection graph (0.1.3 C-T06 D3,
/// refined in review round 2). Keeping bare-parameter applications as
/// *labelled edges* instead of dropping them prevents a mixed graph such as
/// `A<T> { b: B<T> }` + `B<T> { a: A<int> }` from hiding the cycle behind the
/// dropped `A → B` edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CycleEdgeKind {
    /// Unindirected edge: a bare `N` or a concrete/composite application
    /// `N<int>` / `Foo<List<T>>`. A cycle containing at least one `Inline`
    /// edge is not D3-permitted and reports `RecursiveType`.
    Inline,
    /// Type-parameter application `N<T, U>` with non-empty arguments all of
    /// which are bare type parameters of the enclosing declaration. Cycles
    /// consisting solely of `ParamIndirection` edges are permitted by D3.
    ParamIndirection,
}

/// Collect the named declaration references in a field or payload type for
/// cycle detection (0.1.3 C-T06, D3; labelled-edge form in review round 2).
/// `type_params` are the enclosing declaration's type-parameter names so
/// `T` itself never names an unrelated declaration of the same name.
///
/// - `box<T>` (and pointer position `ptr<T>`, which storage rules seal
///   separately) is an indirection barrier: the walk stops and emits no edge.
/// - A type application `N<...>` whose arguments are ALL bare type
///   parameters of the enclosing declaration (`List<T>`, `Pair<T, U>`) emits
///   a `ParamIndirection` edge to `N` and does not walk its arguments.
/// - Any other application with arguments (`B<int>`, `Foo<List<T>>`) emits an
///   `Inline` edge to `N` and does not emit separate edges for nested
///   arguments (wrapper-`Param` substitution shapes such as `W<S<T>>` are
///   finite `Type` trees via back-edge placeholders; see PLAN D3 As built).
/// - Bare monomorphic `N` emits an `Inline` edge.
/// - Containers (`[T]`, `Result`, tuple, `map`, `ref`, `Func`, …) recurse into
///   their element types; they do not themselves create edges, so `[E]`
///   (bare `E`) still yields an `Inline` edge while `[E<T>]` yields the same
///   `ParamIndirection` edge as `E<T>` (matching `Forest<T>`'s
///   `children: [Forest<T>]` in `tests/e2e/valid/recursive_struct.fln`).
fn collect_cycle_refs(
    ty: &ast::Type,
    type_params: &[String],
    f: &mut impl FnMut(&str, CycleEdgeKind),
) {
    match ty {
        ast::Type::Named { name, args, .. } => {
            if type_params.iter().any(|p| p == name) {
                return;
            }
            if args.is_empty() {
                f(name, CycleEdgeKind::Inline);
            } else {
                let type_param_app = args.iter().all(|a| {
                    matches!(
                        a,
                        ast::Type::Named { name, args, .. }
                            if args.is_empty() && type_params.iter().any(|p| p == name)
                    )
                });
                if type_param_app {
                    f(name, CycleEdgeKind::ParamIndirection);
                } else {
                    f(name, CycleEdgeKind::Inline);
                }
            }
        }
        ast::Type::Box(_) | ast::Type::Ptr(_) => {}
        ast::Type::Array(el)
        | ast::Type::Ref(el)
        | ast::Type::Future(el)
        | ast::Type::Channel(el) => collect_cycle_refs(el, type_params, f),
        ast::Type::Tuple(elems) => {
            for e in elems {
                collect_cycle_refs(e, type_params, f);
            }
        }
        ast::Type::Result(ok, err) => {
            collect_cycle_refs(ok, type_params, f);
            collect_cycle_refs(err, type_params, f);
        }
        ast::Type::Func(params, ret) => {
            for p in params {
                collect_cycle_refs(p, type_params, f);
            }
            collect_cycle_refs(ret, type_params, f);
        }
        ast::Type::Map { key, value } => {
            collect_cycle_refs(key, type_params, f);
            collect_cycle_refs(value, type_params, f);
        }
        ast::Type::Base(_) | ast::Type::Range => {}
    }
}

/// Find cycles containing at least one `Inline` edge in the declaration
/// reference graph (0.1.3 C-T06 review round 2, D3). A cycle whose edges are
/// all `ParamIndirection` is D3's permitted type-parameter path and is not
/// returned. For each `Inline` edge `u → v` we check by BFS whether `v`
/// reaches `u` over *all* edges (inline and param-indirection); a reachable
/// `u` yields the closed index sequence `[u, v, ..., u]` (last element equals
/// `u`), so the cycle is guaranteed to contain the `Inline` edge `u → v`.
/// Overlapping cycles over the same participant set are reported once;
/// disjoint bad cycles each report. Deterministic for deterministic `adj`.
fn find_unindirected_cycles(adj: &[Vec<(usize, CycleEdgeKind)>]) -> Vec<Vec<usize>> {
    let n = adj.len();
    let mut cycles = Vec::new();
    let mut reported_sets: HashSet<Vec<usize>> = HashSet::new();
    for u in 0..n {
        for &(v, kind) in &adj[u] {
            if kind != CycleEdgeKind::Inline {
                continue;
            }
            let mut prev: Vec<Option<usize>> = vec![None; n];
            let mut visited = vec![false; n];
            let mut queue = VecDeque::new();
            visited[v] = true;
            queue.push_back(v);
            while let Some(cur) = queue.pop_front() {
                if cur == u {
                    break;
                }
                for &(next, _) in &adj[cur] {
                    if !visited[next] {
                        visited[next] = true;
                        prev[next] = Some(cur);
                        queue.push_back(next);
                    }
                }
            }
            if !visited[u] {
                continue;
            }
            // Follow `prev` from `u` back to `v`: that sequence is already
            // forward cycle order starting at `u` and ending at `v`.
            let mut cycle = vec![u];
            let mut cur = u;
            while cur != v {
                match prev[cur] {
                    Some(p) => {
                        cur = p;
                        cycle.push(cur);
                    }
                    None => break,
                }
            }
            let mut key = cycle.clone();
            key.sort_unstable();
            key.dedup();
            if !reported_sets.insert(key) {
                continue;
            }
            cycle.push(u);
            cycles.push(cycle);
        }
    }
    cycles
}

/// Deduplicated adjacency push for cycle graphs (keeps BFS queues small).
fn push_cycle_edge(
    adj: &mut [Vec<(usize, CycleEdgeKind)>],
    from: usize,
    to: usize,
    kind: CycleEdgeKind,
) {
    if !adj[from].contains(&(to, kind)) {
        adj[from].push((to, kind));
    }
}

/// Raw per-variant payload data during `collect_enums` (0.0.6 T04):
/// (variant name, [(payload AST type, payload span)]).
/// Indexed by `EnumId` until every copy verdict is final.
type RawEnumVariants = Vec<(String, Vec<(ast::Type, Span)>)>;

/// The enum side of the type checker's tables (0.0.7 T04): everything the
/// enum passes need, in one place instead of five parallel fields on
/// `TypeChecker`.
///
/// The grouping is what makes the two invariants checkable — the raw shapes
/// and the converted skeletons are two views of one table (raw is drained as
/// conversion completes), and the conversion-state fields (param scope,
/// in-flight set) are only meaningful inside
/// [`TypeChecker::convert_enum_payloads`], whose doc comment states the
/// single-setter rule they serve.
#[derive(Default)]
struct EnumTable {
    /// Per-declaration entry, indexed by [`EnumId`].
    entries: Vec<EnumEntry>,
    /// Enum name → id (declaration order; duplicates are rejected).
    by_name: HashMap<String, EnumId>,
    /// 0.0.7 T04/D1: declaration-local type-parameter scope for the enum
    /// payload conversion currently running. Mirrors the resolver's
    /// `type_param_scope` pattern: installed around exactly one enum's
    /// payload conversion in `collect_enums` phase 3 and cleared before the
    /// next — a bare `Named` name matching a parameter becomes
    /// `Type::Param(i)`; outside the scope it never does.
    param_scope: Vec<String>,
    /// Enums whose payload conversion is in flight (`convert_enum_payloads`
    /// re-entry guard; a re-entry is a cycle back-edge — either D3-permitted
    /// type-param indirection or a cycle phase 2a reported — and produces a
    /// `back_edge: true` placeholder snapshot).
    converting: HashSet<usize>,
    /// Raw payload shapes kept from `collect_enums` phase 1 for the
    /// on-demand conversion (`convert_enum_payloads`); drained once every
    /// enum is converted.
    raw: Vec<RawEnumVariants>,
}

/// Bind undetermined type parameters from an argument's concrete type
/// (0.0.7 T04/D1): a `Param(i)` slot in the payload skeleton takes the
/// argument's type at the matching position; composite types recurse so
/// `Option.Some(1)` against an `Option<?P0>` skeleton binds `?P0 = int`
/// through the `App` layer. The first binder wins; a conflicting later
/// binder is a `TypeMismatch` at the second occurrence. Non-composite
/// disagreements are left to the final per-argument unification.
fn bind_ctor_params(
    skeleton: &Type,
    found: &Type,
    params: &mut [Option<Type>],
    span: Span,
) -> Result<(), TypeckError> {
    match (skeleton, found) {
        (Type::Param(i), found) => {
            let Some(slot) = params.get_mut(*i) else {
                // Malformed skeleton (index beyond the declaration's arity);
                // the use-site arity check already ran, so ignore.
                return Ok(());
            };
            match slot {
                slot @ None => *slot = Some(found.clone()),
                Some(prev) if *prev == *found => {}
                Some(prev) => {
                    return Err(TypeckError::new(
                        TypeckErrorKind::TypeMismatch {
                            expected: prev.clone(),
                            found: found.clone(),
                        },
                        span,
                    ));
                }
            }
            Ok(())
        }
        (Type::Func(a, r), Type::Func(b, fr)) => {
            for (x, y) in a.iter().zip(b.iter()) {
                bind_ctor_params(x, y, params, span)?;
            }
            bind_ctor_params(r, fr, params, span)
        }
        (Type::Result(a1, b1), Type::Result(a2, b2)) => {
            bind_ctor_params(a1, a2, params, span)?;
            bind_ctor_params(b1, b2, params, span)
        }
        (Type::Array(a), Type::Array(b))
        | (Type::Box(a), Type::Box(b))
        | (Type::Ref(a), Type::Ref(b))
        | (Type::Future(a), Type::Future(b))
        | (Type::Channel(a), Type::Channel(b))
        | (Type::Ptr(a), Type::Ptr(b)) => bind_ctor_params(a, b, params, span),
        (Type::App(_, a), Type::App(_, b)) => {
            for (x, y) in a.iter().zip(b.iter()) {
                bind_ctor_params(x, y, params, span)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The argument expectation for a payload skeleton (0.0.7 T04/D1):
/// `Some(concrete)` when every parameter the skeleton mentions is already
/// determined (substituted in), `None` while a parameter is still open —
/// the argument then determines the parameter from its own type instead,
/// and the final per-argument unification re-checks it.
fn skeleton_expected(skeleton: &Type, params: &[Option<Type>]) -> Option<Type> {
    let mut complete = true;
    visit_params(skeleton, &mut |i| {
        if params.get(i).is_none_or(|p| p.is_none()) {
            complete = false;
        }
    });
    if !complete {
        return None;
    }
    // Every slot is bound here, so the `Unit` fallback never fires.
    let bound: Vec<Type> = params
        .iter()
        .map(|p| p.clone().unwrap_or(Type::Unit))
        .collect();
    Some(substitute_params(skeleton, &bound))
}

/// The assignment target of a field assignment `p.f = expr` (0.0.3 V02, D2):
/// the object binding, plus the field being written.
struct FieldPlace {
    obj_name: String,
    binding_id: BindingId,
    field: String,
}

/// Every binding a typed pattern produces, in source order: `(name, type)`.
/// Recurses through all nesting levels (0.0.7 D5) and through
/// or-alternatives (D6 — by the time this runs on an `Or`, the alternatives
/// already passed the same-bindings check, so their bindings agree).
fn collect_pattern_bindings(p: &TypedPatternHir) -> Vec<(String, Type)> {
    let mut out = Vec::new();
    collect_pattern_bindings_into(p, &mut out);
    out
}

/// Accumulate a typed pattern's bindings (see [`collect_pattern_bindings`]).
fn collect_pattern_bindings_into(p: &TypedPatternHir, out: &mut Vec<(String, Type)>) {
    match p {
        TypedPatternHir::Ident { name, ty, .. } => out.push((name.clone(), ty.clone())),
        TypedPatternHir::ResultCtor { payload, .. } => collect_pattern_bindings_into(payload, out),
        TypedPatternHir::Enum { payloads, .. } => {
            for sub in payloads {
                collect_pattern_bindings_into(sub, out);
            }
        }
        // Zero-payload bare variant: no bindings.
        TypedPatternHir::EnumVariant { .. } => {}
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                collect_pattern_bindings_into(alt, out);
            }
        }
        TypedPatternHir::Tuple(elems, _) => {
            // A-T08: tuple patterns are expanded element-wise by the
            // typeck-pattern / coverage paths before the scan runs, so a
            // `TypedPatternHir::Tuple` reaching this arm unexpanded is a
            // typeck bug — a hidden wildcard would silently mark the pattern
            // total. (Recursion keeps the walk total in the meantime; the
            // element pattern either already expanded or is a bare binding.)
            for e in elems {
                collect_pattern_bindings_into(e, out);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => collect_pattern_bindings_into(pattern, out),
        TypedPatternHir::Literal(_) | TypedPatternHir::Error => {}
    }
}

/// Visit every binding of a typed pattern in source order, handing the
/// caller its name and `BindingId` (the id by mutable reference).
///
/// One walker serves both or-pattern needs (D6): collecting the first
/// alternative's `(name, id)` pairs and re-pointing the later alternatives'
/// same-named bindings at the first alternative's `BindingId` — the
/// resolver gives each or-alternative its own child-scope binding, but the
/// alternatives bind the same names, so lowering must write one slot per
/// name and the shared arm body reads exactly that binding. Types were
/// already checked equal (`OrPatternBindingMismatch`).
fn for_each_binding_mut(p: &mut TypedPatternHir, f: &mut impl FnMut(&str, &mut BindingId)) {
    match p {
        TypedPatternHir::Ident {
            name, binding_id, ..
        } => f(name, binding_id),
        TypedPatternHir::ResultCtor { payload, .. } => for_each_binding_mut(payload, f),
        TypedPatternHir::Enum { payloads, .. } => {
            for sub in payloads {
                for_each_binding_mut(sub, f);
            }
        }
        TypedPatternHir::EnumVariant { .. } => {}
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                for_each_binding_mut(alt, f);
            }
        }
        TypedPatternHir::Tuple(elems, _) => {
            // A-T08: tuple patterns are fully expanded by the time this walk
            // runs; recursing keeps every element binding's slot id.
            for e in elems {
                for_each_binding_mut(e, f);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => for_each_binding_mut(pattern, f),
        TypedPatternHir::Literal(_) | TypedPatternHir::Error => {}
    }
}

/// Whether a group of typed patterns jointly matches *every* value of `ty`
/// (0.0.7 T06, payload-aware exhaustiveness): a binding covers its whole
/// type (whatever the type), a literal never does (ints/floats/strings
/// cannot be enumerated), and a constructor pattern covers a composite type
/// only if it covers every declared variant with total payloads.
/// Conservative: anything not provably total counts as not total.
/// All enum lookups below read the declaration table by `EnumId` rather than
/// the embedded `EnumInfo` (which may be a back-edge placeholder with empty
/// `payloads`, 0.1.3 C-T06). A missing `EnumId` or out-of-range `idx` is a
/// compiler invariant breach — `enum_id` and `idx` always come from the same
/// table — so it is reported with `unreachable!` (SPEC §4), never degraded
/// to `0` variants (which would vacuously cover everything).
fn patterns_are_total(enum_entries: &[EnumEntry], ps: &[&TypedPatternHir], ty: &Type) -> bool {
    match ty {
        Type::Enum(info) => enum_group_covers(enum_entries, ps, info.id, &[]),
        Type::App(info, args) => enum_group_covers(enum_entries, ps, info.id, args),
        Type::Result(t, e) => {
            let mut ok_payloads: Vec<&TypedPatternHir> = Vec::new();
            let mut err_payloads: Vec<&TypedPatternHir> = Vec::new();
            for p in ps {
                collect_result_side_payloads(p, true, &mut ok_payloads);
                collect_result_side_payloads(p, false, &mut err_payloads);
            }
            patterns_are_total(enum_entries, &ok_payloads, t)
                && patterns_are_total(enum_entries, &err_payloads, e)
        }
        // 0.1.0 board A (A-T08): a tuple pattern is total over the tuple
        // type iff every element pattern is total over the matching element
        // type — the same structural rule as a payload product, applied to
        // the tuple's own element types. `(a, b)` covers `(int, string)`,
        // `(1, b)` does not (the literal covers one int, not every int);
        // `(x: int, b)` counts only when the inner pattern is itself total
        // (same posture as 0.0.7's guarded arms).
        Type::Tuple(elem_tys) => ps.iter().any(|p| match p {
            // A tuple pattern is total iff its element patterns are total,
            // position by position.
            TypedPatternHir::Tuple(elems, _) => {
                if elems.len() != elem_tys.len() {
                    return false;
                }
                elems
                    .iter()
                    .zip(elem_tys)
                    .all(|(e, t)| patterns_are_total(enum_entries, &[e], t))
            }
            _ => non_tuple_pattern_is_total(enum_entries, p, ty),
        }),
        _ => ps
            .iter()
            .any(|p| non_tuple_pattern_is_total(enum_entries, p, ty)),
    }
}

/// Look up an enum table entry for exhaustiveness (invariant lookup shared
/// by the coverage functions so the table index and diagnostic text live
/// once — C-T06 review round 2).
fn exhaustiveness_enum_entry(enum_entries: &[EnumEntry], enum_id: EnumId) -> &EnumEntry {
    match enum_entries.get(enum_id.0 as usize) {
        Some(entry) => entry,
        None => unreachable!("enum id in exhaustiveness indexes the enum table"),
    }
}

/// Payload skeleton slice of variant `idx` of enum `enum_id`, or `None` when
/// either index is out of range.
fn enum_variant_skeleton(
    enum_entries: &[EnumEntry],
    enum_id: EnumId,
    idx: usize,
) -> Option<&[Type]> {
    enum_entries
        .get(enum_id.0 as usize)
        .and_then(|e| e.variants.get(idx))
        .map(|v| v.payload_types.as_slice())
}

/// Whether a group of patterns jointly covers every declared variant of an
/// enum type. A binding (via or/type-guard) covers the whole type — e.g.
/// `Some(inner)` binds the entire `Pair<int, string>` payload — otherwise
/// each variant must be matched by some pattern with total payloads.
fn enum_group_covers(
    enum_entries: &[EnumEntry],
    ps: &[&TypedPatternHir],
    enum_id: EnumId,
    args: &[Type],
) -> bool {
    if ps.iter().any(|p| is_binding_pattern(p)) {
        return true;
    }
    let entry = exhaustiveness_enum_entry(enum_entries, enum_id);
    let count = entry.variants.len();
    (0..count).all(|idx| {
        ps.iter()
            .any(|p| pattern_covers_variant(enum_entries, p, enum_id, args, idx))
    })
}

/// Whether `p` is (or contains, via or/type-guard) a binding pattern — the
/// only shape that matches every value of a type outright.
fn is_binding_pattern(p: &TypedPatternHir) -> bool {
    match p {
        TypedPatternHir::Ident { .. } => true,
        TypedPatternHir::Or(alts, _) => alts.iter().any(is_binding_pattern),
        TypedPatternHir::TypeGuard { pattern, .. } => is_binding_pattern(pattern),
        _ => false,
    }
}

/// Guard-free contribution to the `Ok` (`ok = true`) or `Err` (`ok = false`)
/// side of a `Result` scrutinee: the ctor's payload pattern joins that
/// side's coverage group; or-patterns contribute each alternative, type
/// guards their inner pattern (the ascription is compile-time only, D7).
/// Whether the group covers the side is [`patterns_are_total`]'s verdict —
/// `Ok(1) | Ok(2)` alone does not cover `Ok` (`Ok(3)` would fall through).
fn collect_result_side_payloads<'a>(
    p: &'a TypedPatternHir,
    ok: bool,
    out: &mut Vec<&'a TypedPatternHir>,
) {
    match p {
        TypedPatternHir::ResultCtor { ctor, payload, .. } => {
            if matches!(
                (ctor, ok),
                (ast::ResultCtor::Ok, true) | (ast::ResultCtor::Err, false)
            ) {
                out.push(payload);
            }
        }
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                collect_result_side_payloads(alt, ok, out);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => {
            collect_result_side_payloads(pattern, ok, out)
        }
        _ => {}
    }
}

/// Whether a typed pattern covers enum variant `idx` for exhaustiveness
/// (0.0.7 T05 / F7, payload-aware since T06): an or-pattern contributes the
/// union of its alternatives' coverage; a type guard contributes its inner
/// pattern's coverage (D7). A variant arm covers only when every payload
/// sub-pattern is itself total over its payload type — `when Pair(1, x)`
/// does not cover `Pair`, because a `Pair(2, _)` value would fall through
/// to lower's defensive tail at runtime.
fn pattern_covers_variant(
    enum_entries: &[EnumEntry],
    p: &TypedPatternHir,
    enum_id: EnumId,
    args: &[Type],
    idx: usize,
) -> bool {
    match p {
        TypedPatternHir::Enum {
            variant_index,
            payloads,
            ..
        } => {
            *variant_index as usize == idx
                && payloads.iter().enumerate().all(|(i, sub)| {
                    match enum_variant_skeleton(enum_entries, enum_id, idx)
                        .and_then(|skel| skel.get(i))
                    {
                        Some(skel) => {
                            patterns_are_total(enum_entries, &[sub], &substitute_params(skel, args))
                        }
                        // Arity is checked before exhaustiveness; a missing
                        // skeleton entry is a malformed tree.
                        None => false,
                    }
                })
        }
        TypedPatternHir::EnumVariant { variant_index, .. } => *variant_index as usize == idx,
        TypedPatternHir::Or(alts, _) => alts
            .iter()
            .any(|a| pattern_covers_variant(enum_entries, a, enum_id, args, idx)),
        TypedPatternHir::TypeGuard { pattern, .. } => {
            pattern_covers_variant(enum_entries, pattern, enum_id, args, idx)
        }
        _ => false,
    }
}

/// One row of the coverage matrix for a variant's payload product space:
/// `None` is a wildcard slot (matches every value of the position — a
/// binding pattern, or a slot synthesized when a wildcard-headed row
/// specializes into a constructor's payloads), `Some(p)` a concrete
/// sub-pattern.
type CoverageRow<'a> = Vec<Option<&'a TypedPatternHir>>;

/// Whether the guard-free arms matching enum variant `idx` jointly cover it
/// (0.0.9 T01): constructor splitting over the arms' coverage matrix (the
/// [`pattern_rows_cover`] engine). This is what lets the BUG-2 repro drop
/// its `otherwise` — the four complementary `P(Some/None, …)` arms cover
/// `Pair<Option<int>, Option<int>>` although no single arm is individually
/// total. The 0.0.7 per-arm rule stays first at the call site, so this
/// disjunct only ever adds coverage.
fn variant_arms_jointly_total(
    enum_entries: &[EnumEntry],
    arms: &[TypedChooseArmHir],
    enum_id: EnumId,
    args: &[Type],
    idx: usize,
) -> bool {
    let Some(skel) = enum_variant_skeleton(enum_entries, enum_id, idx) else {
        unreachable!("variant index comes from iterating the enum table");
    };
    let mut rows: Vec<CoverageRow<'_>> = Vec::new();
    for arm in arms.iter().filter(|arm| arm.guard.is_none()) {
        collect_variant_rows(&arm.pattern, idx, &mut rows);
    }
    // Payload arity is checked before exhaustiveness, so every row matches
    // the declared arity; a shorter row would desync the matrix (SPEC §4).
    debug_assert!(
        rows.iter().all(|row| row.len() == skel.len()),
        "variant pattern rows must match the declared payload arity"
    );
    let types: Vec<Type> = skel.iter().map(|ty| substitute_params(ty, args)).collect();
    pattern_rows_cover(enum_entries, &rows, &types)
}

/// Whether `rows` jointly match every value of the tuple space `types` —
/// the engine behind [`variant_arms_jointly_total`]. `row[i]` describes
/// position `i`; a `None` slot matches any value there. Constructor
/// splitting: specialize every row on position 0's constructors, keep only
/// the rows that can match each constructor, recurse on the remaining
/// positions.
///
/// Soundness: a surviving row matches *all* values whose position-0 top
/// constructor is the split target, so each recursion stays correlated with
/// the values the rows matched. Per-position totality alone — which ignores
/// that correlation — is never used, and would be unsound:
/// `P(Some, None)` + `P(None, Some)` pools total per position while
/// `P(Some, Some)` falls through. Termination (C-T06, updated for recursive
/// types): an empty surviving row set returns `false` immediately (an
/// unmatched variant has no rows and covers nothing), and an all-wildcard
/// column is dropped without splitting. A split into payload columns with
/// surviving non-wildcard rows therefore only recurses on strictly smaller
/// `TypedPatternHir` sub-patterns from the finite source patterns.
fn pattern_rows_cover(
    enum_entries: &[EnumEntry],
    rows: &[CoverageRow<'_>],
    types: &[Type],
) -> bool {
    if rows.is_empty() {
        return false;
    }
    let Some((t0, rest)) = types.split_first() else {
        // Every position consumed: the rows that survived all splits match
        // the whole tuple path — coverage iff one did.
        return true;
    };
    let mut expanded: Vec<CoverageRow<'_>> = Vec::with_capacity(rows.len());
    for row in rows {
        expand_row(row, &mut expanded);
    }
    // Wildcard column short-circuit (C-T06): no row discriminates on position
    // 0, so skip its constructors and advance to `rest` without recursing
    // into payload types. This keeps recursive enum/struct cycles finite.
    if expanded
        .iter()
        .all(|row| row.first().copied().flatten().is_none())
    {
        let tail_rows: Vec<CoverageRow<'_>> = expanded
            .iter()
            .map(|row| row.iter().skip(1).copied().collect())
            .collect();
        return pattern_rows_cover(enum_entries, &tail_rows, rest);
    }
    match t0 {
        Type::Enum(info) | Type::App(info, _) => {
            let args: &[Type] = match t0 {
                Type::App(_, args) => args,
                _ => &[],
            };
            let entry = exhaustiveness_enum_entry(enum_entries, info.id);
            entry.variants.iter().enumerate().all(|(v, variant)| {
                // The matched constructor's payloads become the next columns.
                let ptys: Vec<Type> = variant
                    .payload_types
                    .iter()
                    .map(|ty| substitute_params(ty, args))
                    .collect();
                let mut spec: Vec<CoverageRow<'_>> = Vec::new();
                for row in &expanded {
                    match row.first().copied().flatten() {
                        // A wildcard-headed row matches every value of the
                        // split position: its slots for the constructor's
                        // payloads stay wildcards.
                        None => spec.push(wildcard_head_row(row, ptys.len())),
                        Some(TypedPatternHir::Enum {
                            variant_index,
                            payloads,
                            ..
                        }) if *variant_index as usize == v => spec.push(
                            payloads
                                .iter()
                                .map(Some)
                                .chain(row[1..].iter().copied())
                                .collect(),
                        ),
                        // Zero-payload bare variant reference: matches
                        // variant `v`, contributes no payload slots.
                        Some(TypedPatternHir::EnumVariant { variant_index, .. })
                            if *variant_index as usize == v =>
                        {
                            spec.push(row[1..].to_vec())
                        }
                        // Any other head cannot match variant `v` — dropped.
                        _ => {}
                    }
                }
                pattern_rows_cover(enum_entries, &spec, &prepend_types(ptys, rest))
            })
        }
        Type::Result(t, e) => {
            // Result's two constructors split the space the same way; each
            // side keeps only the rows that can match it.
            let mut ok_rows: Vec<CoverageRow<'_>> = Vec::new();
            let mut err_rows: Vec<CoverageRow<'_>> = Vec::new();
            for row in &expanded {
                match row.first().copied().flatten() {
                    None => {
                        ok_rows.push(wildcard_head_row(row, 1));
                        err_rows.push(wildcard_head_row(row, 1));
                    }
                    Some(TypedPatternHir::ResultCtor { ctor, payload, .. }) => {
                        let side = match ctor {
                            ast::ResultCtor::Ok => &mut ok_rows,
                            ast::ResultCtor::Err => &mut err_rows,
                        };
                        side.push(
                            std::iter::once(Some(&**payload))
                                .chain(row[1..].iter().copied())
                                .collect(),
                        );
                    }
                    _ => {}
                }
            }
            pattern_rows_cover(
                enum_entries,
                &ok_rows,
                &prepend_types(vec![t.as_ref().clone()], rest),
            ) && pattern_rows_cover(
                enum_entries,
                &err_rows,
                &prepend_types(vec![e.as_ref().clone()], rest),
            )
        }
        // 0.1.0 board A (A-T15): a tuple is a product, so a tuple-typed
        // position splits exactly like a payload product — the row's tuple
        // pattern contributes one column per element, and the position's
        // element types become the next columns. Without this arm the
        // matrix stopped at a tuple payload position, so a tuple made the
        // 0.0.9 joint-coverage rule *stricter* than before the feature:
        // `V((Some(x), None))` + `V((None, Some(y)))` + the two
        // complementary arms cover `V((Option<int>, Option<int>))` only
        // once the tuple is split. Termination: a split replaces one
        // position with that tuple's element types; termination is the
        // wildcard-column short-circuit above (C-T06).
        Type::Tuple(elem_tys) => {
            let mut spec: Vec<CoverageRow<'_>> = Vec::new();
            for row in &expanded {
                match row.first().copied().flatten() {
                    // A wildcard-headed row matches every tuple value: its
                    // slots for the elements stay wildcards.
                    None => spec.push(wildcard_head_row(row, elem_tys.len())),
                    // A tuple pattern contributes its elements positionally.
                    // Arity is part of the type and is rejected before
                    // exhaustiveness runs (`ArityMismatch`: `expected 2
                    // arguments, found 3`), so this length guard is a
                    // defensive total match rather than a reachable branch —
                    // a mismatched row could never match, so dropping it is
                    // conservative either way.
                    Some(TypedPatternHir::Tuple(elems, _)) if elems.len() == elem_tys.len() => {
                        spec.push(
                            elems
                                .iter()
                                .map(Some)
                                .chain(row[1..].iter().copied())
                                .collect(),
                        );
                    }
                    // Any other head cannot match a tuple value — dropped.
                    _ => {}
                }
            }
            pattern_rows_cover(enum_entries, &spec, &prepend_types(elem_tys.clone(), rest))
        }
        // Non-enumerable position (scalars, arrays, ...): only a wildcard
        // slot — a binding — matches every value; literal- or
        // constructor-headed rows match a strict subset and are dropped,
        // which can only shrink coverage (conservative, like
        // `patterns_are_total` everywhere else in this file).
        _ => {
            let surviving: Vec<CoverageRow<'_>> = expanded
                .iter()
                .filter(|row| row.first().copied().flatten().is_none())
                .map(|row| row[1..].to_vec())
                .collect();
            !surviving.is_empty() && pattern_rows_cover(enum_entries, &surviving, rest)
        }
    }
}

/// A row whose head is a wildcard slot, widened by `slots` positions: the
/// split position expands into `slots` wildcards (a constructor's payloads, a
/// tuple's elements) and the row's remaining columns follow. Shared by the
/// enum, `Result` and tuple splits — every split of a product position does
/// the same thing to a wildcard-headed row.
fn wildcard_head_row<'a>(row: &CoverageRow<'a>, slots: usize) -> CoverageRow<'a> {
    std::iter::repeat_n(None, slots)
        .chain(row[1..].iter().copied())
        .collect()
}

/// The type columns after a split: the split position's payload / element
/// types, then the columns that were already there.
fn prepend_types(head: Vec<Type>, rest: &[Type]) -> Vec<Type> {
    head.into_iter().chain(rest.iter().cloned()).collect()
}

/// Normalize one row's head before splitting: or-patterns fan out into one
/// row per alternative (D6 — an or contributes the union of its
/// alternatives' coverage), type guards unwrap to their inner pattern (D7
/// — the ascription is compile-time only), bindings become wildcard slots.
fn expand_row<'a>(row: &CoverageRow<'a>, out: &mut Vec<CoverageRow<'a>>) {
    match row.first().copied().flatten() {
        // Exhausted row or an already-wildcard head: keep as is.
        None => out.push(row.clone()),
        Some(TypedPatternHir::Or(alts, _)) => {
            for alt in alts {
                let mut r: CoverageRow<'_> = Vec::with_capacity(row.len());
                r.push(Some(alt));
                r.extend(row[1..].iter().copied());
                expand_row(&r, out);
            }
        }
        Some(TypedPatternHir::TypeGuard { pattern, .. }) => {
            let mut r: CoverageRow<'_> = Vec::with_capacity(row.len());
            r.push(Some(&**pattern));
            r.extend(row[1..].iter().copied());
            expand_row(&r, out);
        }
        Some(TypedPatternHir::Ident { .. }) => {
            let mut r: CoverageRow<'_> = Vec::with_capacity(row.len());
            r.push(None);
            r.extend(row[1..].iter().copied());
            expand_row(&r, out);
        }
        // Literal, constructor patterns, `Error`: keep the head; the split
        // decides whether the row can match.
        Some(_) => out.push(row.clone()),
    }
}

/// The coverage rows an arm contributes for variant `idx`: an `Enum` arm of
/// the variant contributes its payloads positionally; a zero-payload bare
/// variant reference (`EnumVariant`) contributes an empty row; or-patterns
/// contribute each alternative's rows (D6); type guards their inner
/// pattern's rows (D7). Other shapes contribute nothing — bindings cover
/// the variant outright through the per-arm rule, and literals cannot
/// match a variant.
fn collect_variant_rows<'a>(p: &'a TypedPatternHir, idx: usize, rows: &mut Vec<CoverageRow<'a>>) {
    match p {
        TypedPatternHir::Enum {
            variant_index,
            payloads,
            ..
        } => {
            if *variant_index as usize == idx {
                rows.push(payloads.iter().map(Some).collect());
            }
        }
        TypedPatternHir::EnumVariant { variant_index, .. } => {
            if *variant_index as usize == idx {
                rows.push(Vec::new());
            }
        }
        TypedPatternHir::Or(alts, _) => {
            for alt in alts {
                collect_variant_rows(alt, idx, rows);
            }
        }
        TypedPatternHir::TypeGuard { pattern, .. } => collect_variant_rows(pattern, idx, rows),
        _ => {}
    }
}

/// Type inference context.
pub struct TypeChecker {
    /// Scope stack for type lookup.
    scopes: ScopeStack,
    /// Collected errors.
    errors: Vec<TypeckError>,
    /// Counter for generating unique HIR node IDs.
    /// Counter for generating unique binding IDs.
    /// Function signatures collected in forward pass.
    func_signatures: HashMap<String, (Vec<Type>, Type)>,
    /// 0.1.1 G-T07/G-T08: scheme signatures of generic functions — name →
    /// [`FuncScheme`]. Non-generic functions keep only the concrete table
    /// above and never appear here, so the one-name-to-one-entity shape of
    /// `func_signatures` is unchanged for the monomorphic path (D5).
    func_schemes: HashMap<String, FuncScheme>,
    /// Names of user-declared functions, used to distinguish shadowed
    /// builtins (`print`, `Ok`, `Err`) from the real builtins.
    user_func_names: HashSet<String>,
    /// Declared return type of each function currently being checked
    /// (innermost last); `None` = function has no return annotation.
    /// Needed by `?`, whose legality depends on the enclosing function's
    /// return type — information that the `expected` thread cannot carry.
    fn_ret_stack: Vec<Option<Type>>,
    /// Whether each enclosing function is `async` (innermost last). 0.0.4
    /// T03 (D2): a borrow may not appear anywhere lexically inside an
    /// `async` fn, nested sync declarations included.
    fn_async_stack: Vec<bool>,
    /// Whether each enclosing function is `unsafe` (innermost last). 0.0.5
    /// T03 (D3): unsafe ops and unsafe calls require an unsafe/trusted context.
    fn_unsafe_stack: Vec<bool>,
    /// Whether each enclosing function is `trusted` (innermost last). 0.0.5
    /// T03 (D3): trusted functions may contain unsafe ops and are callable
    /// from anywhere.
    fn_trusted_stack: Vec<bool>,
    /// Number of loop bodies lexically enclosing the statement currently
    /// being checked, *within the current function* (0.0.9 T03, D4).
    /// `break` / `continue` are legal only when this is non-zero: a `choose`
    /// arm body and a nested function declaration each reset it to 0 for
    /// their extent (the arm / function boundary blocks the enclosing loop,
    /// while a loop inside them re-establishes the depth). Every entry and
    /// exit restores the saved depth *before* propagating an error with `?`
    /// — errors are collected, so a leaked depth would misclassify every
    /// later function (the same discipline as the `fn_*_stack` pops).
    loop_depth: usize,
    /// Ref bindings already diagnosed by `RefInAsync`; a ref parameter is
    /// reported once at its declaration, so later uses do not repeat it.
    reported_ref_ids: HashSet<BindingId>,
    /// Pointer bindings already diagnosed by `PtrAcrossBoundary` (0.0.5 T04,
    /// D4): a pointer parameter is reported once at its declaration, so later
    /// uses do not repeat it. Mirrors `reported_ref_ids`.
    reported_ptr_ids: HashSet<BindingId>,
    /// Binding ID to type mapping.
    binding_types: HashMap<BindingId, Type>,
    /// Fully qualified name → type for top-level var/const declarations,
    /// used by imported bindings whose local `BindingId` differs from the
    /// declaration site (0.0.3 V05).
    global_types: HashMap<String, Type>,
    /// Binding IDs of top-level (global) variables/consts. 0.0.2 U05: owned
    /// globals are read as deep copies and may never be moved — ownership
    /// checks key off this set.
    global_ids: HashSet<BindingId>,
    /// Struct table, indexed by [`StructId`] (0.0.3 V02).
    structs: Vec<StructEntry>,
    /// Struct name → id (declaration order; duplicates are rejected).
    struct_by_name: HashMap<String, StructId>,
    /// Active phase-3 field conversions (cycle back-edge guard) and raw
    /// field types retained until conversion (0.1.3 C-T06).
    struct_converting: HashSet<usize>,
    structs_raw: Vec<Vec<(String, ast::Type, Span)>>,
    /// Enum table: entries, name index, and the two conversion-state
    /// fields the on-demand payload pass uses (0.0.6 T04, 0.0.7 T04).
    enums: EnumTable,
    /// Back-edge `Type::App` / `Type::StructApp` use sites built while the
    /// target declaration was still mid-conversion (empty placeholder
    /// skeletons). Drained against final converted skeletons by
    /// `check_deferred_app_storable` after phase 3 so a recursive
    /// `box<E<ptr<int>>>` cannot bypass `PtrNotStorable` / channel / Future
    /// seals on the placeholder's empty `payloads` (0.1.3 C-T06 review 2).
    pending_enum_app_storable: Vec<(EnumId, Vec<Type>, Span)>,
    pending_struct_app_storable: Vec<(StructId, Vec<Type>, Span)>,
    /// Function name → (is_unsafe, is_trusted) mapping. Built during typeck.
    func_flags: HashMap<String, (bool, bool)>,
    /// The program's per-file `#feature` sets (0.0.8 T05, D1). Typeck runs
    /// on the merged HIR, so the flag is consulted per call site through
    /// the checked node's `Span.file` — a flag-off file keeps today's arity
    /// error next to a flag-on file's partial application. An empty table
    /// (the default) means every file is flag-off.
    features: crate::FeatureTable,
    /// 0.1.2 S-T03: shape declarations keyed by mangled name.
    shape_decls: HashMap<String, ShapeDeclInfo>,
    /// 0.1.2 S-T03: conform implementations keyed by
    /// (shape_mangled, canonical target type name).
    conforms: HashMap<(String, String), ConformInfo>,
    /// 0.1.2 S-T03: (shape_mangled, method_name) -> canonical target type names.
    shape_method_index: HashMap<(String, String), Vec<String>>,
    /// 0.1.2 S-T03: active generic function's type-param names (declaration order).
    current_type_param_names: Vec<String>,
    /// 0.1.2 S-T03: active generic function's bounds, parallel to names.
    current_type_param_bounds: Vec<Vec<crate::resolver::hir::TypeParamBoundHir>>,
}

/// 0.1.0 board A (A-T08, D11): whether a destructuring pattern can fail at
/// runtime — the *syntactic* layer of the refutability check. Destructuring
/// accepts only irrefutable patterns (a pattern that always matches its
/// scrutinee); `NonExhaustiveDestructure` is reported before any element
/// unification so a refutable shape is one diagnostic, not a cascade.
///
/// A literal (`(1, a)`), a payload-bearing constructor pattern
/// (`(Some(a), b)`), an or-pattern without an irrefutable alternative, or a
/// type guard (`(x: int, y)`) can all fail, so each is refutable here. A bare
/// binding (`(a, b)`), a wildcard (`(_, b)`), and a nested tuple of
/// irrefutable patterns always match, so each is irrefutable.
///
/// **Bare zero-payload variants are invisible to this layer.** The resolver
/// keeps a bare `None` a `PatternHir::Ident` (0.0.9 D1: the HIR shape is
/// unchanged; only typeck reclassifies it against the scrutinee's type), so
/// no syntactic rule can tell it from a binding here — and this decision
/// runs before the value's type is known. A position that reclassifies into
/// a variant pattern (`TypedPatternHir::EnumVariant`) is rejected by the
/// second layer after typing (`typed_pattern_has_variant_position`, wired
/// into the `StmtHir::Destructure` arm): it is a variant test, not a
/// binding, and the statement form cannot know the scrutinee is that
/// variant. A *shadowed* bare name stays an `Ident` and still binds — the
/// same precedence the value side applies. Review finding on A-T10
/// (2026-12-12): the original form classified zero-payload variants as
/// irrefutable — asserting "`(None, b)` always matches" — while lower
/// stage-gated the very same statement for A-T12; both layers now reject it.
///
/// A parse-recovered error pattern is treated as refutable: it is one whose
/// shape is unknown, so it must not be accepted into the statement.
fn pattern_is_refutable(pat: &PatternHir) -> bool {
    match pat {
        PatternHir::Ident { .. } => false,
        PatternHir::Tuple(elems, _) => elems.iter().any(pattern_is_refutable),
        PatternHir::Or(alts, _) => alts.iter().all(pattern_is_refutable),
        PatternHir::ResultCtor { payload, .. } => pattern_is_refutable(payload),
        // A constructor pattern with payloads (`Some(a)`, `Circle(r)`) — or
        // the empty-payload `Name()` spelling, a resolve error anyway — can
        // fail. A *bare* zero-payload variant never reaches this arm (see
        // the bare-variant note above).
        PatternHir::Enum { .. } => true,
        PatternHir::Literal(_) | PatternHir::TypeGuard { .. } => true,
        // An error pattern is one whose shape parse-recovery could not
        // establish — accept nothing through it (SPEC §4: user errors stay
        // total, but they are not a green light for the statement).
        PatternHir::Error => true,
    }
}

/// The second refutability layer for destructuring (A-T10 review,
/// 2026-12-12): whether any position of an already-typed pattern
/// reclassified into a variant pattern. A bare zero-payload variant (`None`)
/// reaches typeck as a `PatternHir::Ident` (0.0.9 D1) and becomes a
/// `TypedPatternHir::EnumVariant` in the `Ident` arm of
/// `typeck_pattern_inner` — a variant test, not a binding — so the statement
/// form rejects it. A shadowed bare name stays an `Ident` and still binds
/// (irrefutable), the same precedence the value side applies. Only the
/// shapes the syntactic layer (`pattern_is_refutable`) lets through can
/// appear here: bindings, wildcards, tuple nests, and all-irrefutable
/// or-patterns — so the walk descends into `Tuple` and `Or` only.
fn typed_pattern_has_variant_position(p: &TypedPatternHir) -> bool {
    match p {
        TypedPatternHir::EnumVariant { .. } => true,
        TypedPatternHir::Tuple(elems, _) => elems.iter().any(typed_pattern_has_variant_position),
        TypedPatternHir::Or(alts, _) => alts.iter().any(typed_pattern_has_variant_position),
        _ => false,
    }
}

/// Whether a single non-tuple pattern is total over a non-tuple scrutinee
/// type — the shared fallthrough of `patterns_are_total` (one pattern covers
/// the type when it binds the whole value: a bare binding, or an or-pattern
/// / type-guard whose alternatives do; a literal or a constructor pattern on
/// a non-constructor type covers nothing). 0.1.0 board A (A-T08) factored
/// this out so the `Type::Tuple` arm of `patterns_are_total` can reuse it
/// instead of duplicating the fallthrough.
fn non_tuple_pattern_is_total(enum_entries: &[EnumEntry], p: &TypedPatternHir, ty: &Type) -> bool {
    match p {
        TypedPatternHir::Ident { .. } => true,
        TypedPatternHir::Or(alts, _) => alts
            .iter()
            .any(|a| patterns_are_total(enum_entries, &[a], ty)),
        TypedPatternHir::TypeGuard { pattern, .. } => {
            patterns_are_total(enum_entries, &[pattern], ty)
        }
        _ => false,
    }
}

/// 0.1.0 board A (A-T08, D11): the arity of a destructuring pattern — a
/// syntactic fact (how many positions the pattern spells out), needed to
/// diagnose a `(a, b, c) = (1, 2);` arity mismatch before the element walk.
fn pattern_arity(pat: &PatternHir) -> usize {
    match pat {
        PatternHir::Tuple(elems, _) => elems.len(),
        // A non-tuple pattern is arity 1 by definition; unreachable in the
        // arity check because the refutability gate runs first (any pattern
        // that would produce a misleading arity here is refutable).
        _ => 1,
    }
}

impl TypeChecker {
    /// Create a new type checker.
    pub fn new() -> Self {
        Self {
            scopes: ScopeStack::new(),
            errors: Vec::new(),
            func_signatures: HashMap::new(),
            func_schemes: HashMap::new(),
            user_func_names: HashSet::new(),
            fn_ret_stack: Vec::new(),
            fn_async_stack: Vec::new(),
            fn_unsafe_stack: Vec::new(),
            fn_trusted_stack: Vec::new(),
            loop_depth: 0,
            reported_ref_ids: HashSet::new(),
            reported_ptr_ids: HashSet::new(),
            binding_types: HashMap::new(),
            global_types: HashMap::new(),
            global_ids: HashSet::new(),
            structs: Vec::new(),
            struct_by_name: HashMap::new(),
            struct_converting: HashSet::new(),
            structs_raw: Vec::new(),
            enums: EnumTable::default(),
            pending_enum_app_storable: Vec::new(),
            pending_struct_app_storable: Vec::new(),
            func_flags: HashMap::new(),
            features: crate::FeatureTable::empty(),
            shape_decls: HashMap::new(),
            conforms: HashMap::new(),
            shape_method_index: HashMap::new(),
            current_type_param_names: Vec::new(),
            current_type_param_bounds: Vec::new(),
        }
    }

    /// Create a type checker with the program's per-file feature table
    /// (0.0.8 T05, D1/D5). The table is consulted per call site through the
    /// checked node's `Span.file`.
    pub fn with_features(features: &crate::FeatureTable) -> Self {
        Self {
            features: features.clone(),
            ..Self::new()
        }
    }

    /// Whether a callee may be partially applied (0.0.8 T05, D5/D7/D9):
    /// fixed-arity and free of `ref`/`ptr` parameters; a *direct* user
    /// function additionally must not be `unsafe`/`trusted`. Variadic
    /// builtins never reach the call paths that consult this (their
    /// `k < n` is always a complete call, D7).
    fn call_participates(&self, direct_name: Option<&str>, param_types: &[Type]) -> bool {
        // D9: a partially-applied borrow would have to outlive arbitrary
        // control flow between the partial site and the final call; a
        // captured pointer would make the capture list a new pointer
        // storage location (`PtrNotStorable`'s ban list).
        if param_types
            .iter()
            .any(|t| matches!(t, Type::Ref(_) | Type::Ptr(_)))
        {
            return false;
        }
        // D9: partial application must not become the routine path around
        // the static `UnsafeCallOutsideUnsafe` check. Only a direct
        // identifier callee is known here — a function value's
        // participation is type-level only (the same documented hole as
        // the static unsafe-call check).
        if let Some(name) = direct_name
            && let Some(&(is_unsafe, is_trusted)) = self.func_flags.get(name)
            && (is_unsafe || is_trusted)
        {
            return false;
        }
        true
    }

    /// Add an error to the collection. The error records the checked file's
    /// `#feature` flag (0.0.8 T05) so `Display` renders its types in the
    /// file's spelling — flag-off files reproduce the pre-0.0.8 text.
    fn add_error(&mut self, kind: TypeckErrorKind, span: Span) {
        let curry = self.features.curry(span.file);
        self.errors.push(TypeckError::with_curry(kind, span, curry));
    }

    /// Report a schematic type-variable conflict against the offending
    /// argument. A function-typed argument (`std.arr.map([1, 2], shout)`)
    /// reports `ArgTypeMismatch` naming the substituted function parameter
    /// type — the element-type wording (`ArrayTypeMismatch`) would be
    /// misleading there. Every other argument keeps `ArrayTypeMismatch`
    /// (`std.arr.push(["a"], 1)` is an element-type mismatch).
    fn add_schematic_conflict(
        &mut self,
        conflict: &VarConflict,
        expected_param: &Type,
        typed_arg: &TypedExprHir,
    ) {
        let span = typed_arg.span();
        let found = typed_arg.ty();
        let kind = if matches!(found, Type::Func(..)) {
            TypeckErrorKind::ArgTypeMismatch {
                index: conflict.arg_index,
                expected: expected_param.clone(),
                found,
            }
        } else {
            TypeckErrorKind::ArrayTypeMismatch {
                expected: conflict.expected.clone(),
                found: conflict.found.clone(),
            }
        };
        self.add_error(kind, span);
    }

    /// Report `NonExhaustiveDestructure` against `ty` and bail — the shared
    /// rejection for a refutable pattern at an irrefutable-only site
    /// (destructuring statement A-T08, `for` loop head A-T16).
    fn reject_refutable_destructure(&mut self, ty: &Type, span: Span) -> Result<(), ()> {
        self.add_error(
            TypeckErrorKind::NonExhaustiveDestructure { ty: ty.clone() },
            span,
        );
        Err(())
    }

    /// Record an `ArityMismatch` and fail the current construct: the shared
    /// failure shape of the call paths (0.0.8 T05) — the callee's declared
    /// arity against the applied one, at the callee's span.
    fn arity_mismatch<T>(&mut self, expected: usize, found: usize, span: Span) -> Result<T, ()> {
        self.add_error(TypeckErrorKind::ArityMismatch { expected, found }, span);
        Err(())
    }

    /// The result of a call node (0.0.8 T05, D5): a full call takes the
    /// callee's return type; a partial application (`remaining` present)
    /// takes the remaining-parameter function `Func(remaining, ret)` and
    /// records the applied arguments' types in the marker.
    fn finish_call(
        full_ret: Type,
        remaining: Option<Vec<Type>>,
        typed_args: &[TypedExprHir],
    ) -> (Type, Option<Vec<Type>>) {
        match remaining {
            None => (full_ret, None),
            Some(remaining) => {
                let captured = typed_args.iter().map(|a| a.ty().clone()).collect();
                (Type::Func(remaining, Box::new(full_ret)), Some(captured))
            }
        }
    }

    /// Whether any lexically enclosing function is `async` (0.0.4 T03/D2).
    fn in_async_context(&self) -> bool {
        self.fn_async_stack.iter().any(|&is_async| is_async)
    }

    /// Whether the innermost enclosing function is `unsafe` (0.0.5 T03/D3).
    ///
    /// Nested `func` declarations carry their own flags, not the parent's, so
    /// only the innermost stack entry decides the context (contrast with
    /// `in_async_context`, where the async rule *does* extend to nested sync
    /// declarations).
    fn in_unsafe_context(&self) -> bool {
        self.fn_unsafe_stack.last().copied().unwrap_or(false)
    }

    /// Whether the innermost enclosing function is `trusted` (0.0.5 T03/D3).
    fn in_trusted_context(&self) -> bool {
        self.fn_trusted_stack.last().copied().unwrap_or(false)
    }

    /// Whether the current context permits unsafe operations (unsafe or trusted).
    fn can_use_unsafe(&self) -> bool {
        self.in_unsafe_context() || self.in_trusted_context()
    }

    /// Report a `ref` use inside async code (0.0.4 T03/D2). A binding is
    /// reported at most once: an async fn's own ref parameter is already
    /// diagnosed at its declaration.
    fn check_ref_in_async(&mut self, ty: &Type, binding_id: BindingId, span: Span) {
        if self.in_async_context()
            && matches!(ty, Type::Ref(_))
            && self.reported_ref_ids.insert(binding_id)
        {
            self.add_error(TypeckErrorKind::RefInAsync, span);
        }
    }

    /// Report a `ptr<T>` use that crosses an async / task / channel boundary
    /// (0.0.5 T04, D4). A pointer's referent lives in (or is promoted from) a
    /// coroutine frame that the scheduler may relocate, so no pointer may be
    /// captured inside the async world — mirroring `check_ref_in_async`'s
    /// lexical rule shape. `binding_id` is `None` for shapes with no
    /// binding (an async function's return type), which are reported as-is.
    fn check_ptr_in_async(&mut self, ty: &Type, binding_id: Option<BindingId>, span: Span) {
        if self.in_async_context() && ty.contains_ptr() {
            if let Some(id) = binding_id
                && !self.reported_ptr_ids.insert(id)
            {
                // Already reported for this binding.
                return;
            }
            self.add_error(TypeckErrorKind::PtrAcrossBoundary, span);
        }
    }

    /// Convert `ast::Type` to `typed_hir::Type` (0.0.3 V02: struct-aware).
    ///
    /// A named type resolves through the struct table; an unknown name
    /// records `UnknownType` and degrades to `Type::Unsupported` — the
    /// overall compilation fails with the collected errors anyway, and the
    /// `Unsupported` placeholder keeps the caller total.
    fn convert_type(&mut self, ty: &ast::Type, span: Span) -> Type {
        match ty {
            ast::Type::Base(BaseType::Int) => Type::Int,
            ast::Type::Base(BaseType::Float) => Type::Float,
            ast::Type::Base(BaseType::Bool) => Type::Bool,
            ast::Type::Base(BaseType::String) => Type::String,
            ast::Type::Base(BaseType::Unit) => Type::Unit,
            ast::Type::Func(params, ret) => {
                let param_types: Vec<Type> =
                    params.iter().map(|p| self.convert_type(p, span)).collect();
                Type::Func(param_types, Box::new(self.convert_type(ret, span)))
            }
            ast::Type::Result(ok, err) => Type::Result(
                Box::new(self.convert_type(ok, span)),
                Box::new(self.convert_type(err, span)),
            ),
            ast::Type::Array(elem) => Type::Array(Box::new(self.convert_type(elem, span))),
            // 0.1.0 board A (A-T05): a tuple type converts element-wise. The
            // element storable seal (no `Future` / `channel` / `ptr` in any
            // slot) is `check_payload_storable` (A-T07), the declaration-level
            // `is_copy` verdict is the D5 conjunction in `ast_type_is_copy` /
            // `ast_type_is_copy_with_enums` (A-T07, aligned by A-T11), and
            // this walk only converts the elements.
            ast::Type::Tuple(elems) => {
                Type::Tuple(elems.iter().map(|e| self.convert_type(e, span)).collect())
            }
            ast::Type::Box(inner) => Type::Box(Box::new(self.convert_type(inner, span))),
            ast::Type::Ref(inner) => Type::Ref(Box::new(self.convert_type(inner, span))),
            ast::Type::Range => Type::Range,
            ast::Type::Future(inner) => Type::Future(Box::new(self.convert_type(inner, span))),
            ast::Type::Channel(inner) => Type::Channel(Box::new(self.convert_type(inner, span))),
            // 0.0.5 T02 D1: a raw pointer type, non-Copy and move-only.
            ast::Type::Ptr(inner) => Type::Ptr(Box::new(self.convert_type(inner, span))),
            // 0.0.11 T03 (D1/D5/D6): `map[K, V]` is a real type. The key
            // whitelist (D5) and the value storable discipline (D6) are
            // enforced here, at every type use — the same seal shape the
            // enum payload table applies per substituted payload
            // (`check_payload_storable`). The element types convert first so
            // an unknown name in either slot still reports `UnknownType`.
            ast::Type::Map { key, value } => {
                let key_ty = self.convert_type(key, span);
                let value_ty = self.convert_type(value, span);
                // The D6 value seal (D5's key whitelist is `check_map_key`).
                // `convert_type` returns `Type`, not `Result`, so both seals
                // record their error and continue — typeck still fails on
                // any recorded error; both run so one bad annotation yields
                // both diagnostics rather than the first alone.
                let _ = self.check_map_key(&key_ty, span);
                let _ = self.check_map_value_storable(&value_ty, span);
                Type::Map(Box::new(key_ty), Box::new(value_ty))
            }
            ast::Type::Named { name, args, .. } => {
                // 0.1.1 G-T06/G-T07 (D1/D4): a name equal to the active
                // declaration's type parameters (the `T` of `enum Option<T>`,
                // of a struct's fields, or of a generic function's signature)
                // becomes `Param(i)` by declaration order. The scope is active
                // only around one declaration's conversion; a parameter applied
                // to type arguments is an arity error (parameters are not
                // themselves parameterizable).
                if let Some(i) = self.enums.param_scope.iter().position(|p| p == name) {
                    if !args.is_empty() {
                        self.add_error(
                            TypeckErrorKind::TypeParameterTakesNoArgs {
                                name: name.clone(),
                                found: args.len(),
                            },
                            span,
                        );
                        return Type::Unsupported(name.clone());
                    }
                    return Type::Param(i);
                }
                // 0.0.7 T04/D1 (enums) and 0.1.1 G-T07/D4 (structs): a fully
                // applied parameterized type — `Option<int>` / `Pair<int,
                // string>`. Arity is checked against the declaration (too few
                // → `TypeConstructorNeedsArgs`, too many → `ArityMismatch`).
                if !args.is_empty() {
                    if let Some(&id) = self.enums.by_name.get(name) {
                        return self.build_enum_app(id, name, args, span);
                    }
                    if let Some(&id) = self.struct_by_name.get(name) {
                        return self.build_struct_app(id, name, args, span);
                    }
                    self.add_error(TypeckErrorKind::UnknownType { name: name.clone() }, span);
                    return Type::Unsupported(name.clone());
                }
                if let Some(&id) = self.struct_by_name.get(name) {
                    self.convert_struct_fields(id.0 as usize);
                    let entry = &self.structs[id.0 as usize];
                    // 0.1.1 G-T07 (D4): a bare name is a type only when the
                    // struct is monomorphic. A parameterized struct's bare
                    // mention needs its arguments (`Pair<int, string>` — the
                    // applied type below); a bare `Pair` is not a type.
                    if entry.type_params.is_empty() {
                        Type::Struct(Box::new(StructInfo {
                            id,
                            name: entry.name.clone().into_boxed_str(),
                            copy: entry.copy,
                            type_param_count: 0,
                            field_skeleton: entry
                                .fields
                                .iter()
                                .map(|(_, ty, _)| ty.clone())
                                .collect(),
                            back_edge: !entry.converted,
                        }))
                    } else {
                        self.add_error(
                            TypeckErrorKind::TypeConstructorNeedsArgs {
                                name: name.clone(),
                                expected: entry.type_params.len(),
                                found: 0,
                            },
                            span,
                        );
                        Type::Unsupported(name.clone())
                    }
                } else if let Some(&id) = self.enums.by_name.get(name) {
                    // 0.0.7 D1: a bare parameterized enum is not a type — a
                    // monomorphic one keeps `Type::Enum`.
                    if self.enums.entries[id.0 as usize].type_params.is_empty() {
                        self.convert_enum_payloads(id.0 as usize);
                        Type::Enum(Box::new(self.enum_info_for(id)))
                    } else {
                        let expected = self.enums.entries[id.0 as usize].type_params.len();
                        self.add_error(
                            TypeckErrorKind::TypeConstructorNeedsArgs {
                                name: name.clone(),
                                expected,
                                found: 0,
                            },
                            span,
                        );
                        Type::Unsupported(name.clone())
                    }
                } else {
                    self.add_error(TypeckErrorKind::UnknownType { name: name.clone() }, span);
                    Type::Unsupported(name.clone())
                }
            }
        }
    }

    /// The `EnumInfo` for a fully converted enum entry (0.0.7 T04): the
    /// 0.0.6 identity fields plus the arity and the `Param(i)`-marked
    /// payload skeletons that `Type::is_copy` / `substitute_params` need.
    /// Callers must have run `convert_enum_payloads` for `id` first.
    fn enum_info_for(&self, id: EnumId) -> EnumInfo {
        let entry = &self.enums.entries[id.0 as usize];
        if let Some(info) = &entry.info {
            return info.clone();
        }
        // Cycle back-edge fallback (C-T06): reached only while `id` is still
        // mid-conversion on the current conversion stack. `payloads` is left
        // empty and `back_edge` marks this snapshot as non-Copy back-edge;
        // skeleton consumers look up `entry.variants` by `EnumId`.
        EnumInfo {
            id,
            name: entry.name.clone().into_boxed_str(),
            copy: entry.copy,
            type_param_count: entry.type_params.len(),
            payloads: Vec::new(),
            back_edge: true,
        }
    }

    /// Build `Type::App` for a fully applied parameterized enum use site
    /// (0.0.7 T04/D1). Checks the use-site arity against the declaration
    /// (too few → `TypeConstructorNeedsArgs`, too many → `ArityMismatch`),
    /// converts the arguments, substitutes them into the declaration's
    /// payload skeletons and re-runs the storable rules on the substituted
    /// payloads — `Option<ptr<int>>` is rejected exactly like a bare `ptr`
    /// payload, because the payload copy-out would hand a pointer to safe
    /// code (the declaration-level walk cannot see it: the skeleton only
    /// carries a `Param` placeholder).
    fn build_enum_app(&mut self, id: EnumId, name: &str, args: &[ast::Type], span: Span) -> Type {
        let expected = self.enums.entries[id.0 as usize].type_params.len();
        if !self.check_type_app_arity(name, expected, args.len(), span) {
            return Type::Unsupported(name.to_string());
        }
        let conv_args: Vec<Type> = args.iter().map(|a| self.convert_type(a, span)).collect();
        self.convert_enum_payloads(id.0 as usize);
        let info = self.enum_info_for(id);
        if info.back_edge {
            // Placeholder `payloads` is empty; defer until the declaration's
            // real skeletons are final (C-T06 review round 2).
            self.pending_enum_app_storable
                .push((id, conv_args.clone(), span));
        } else {
            for payloads in &info.payloads {
                for p in payloads {
                    let sub = substitute_params(p, &conv_args);
                    self.check_payload_storable(&sub, span);
                }
            }
        }
        Type::App(Box::new(info), conv_args)
    }

    /// Build `Type::StructApp` for a fully applied parameterized struct use
    /// site (0.1.1 G-T07/D4): `Pair<int, string>`. The same arity discipline
    /// as `build_enum_app` (too few → `TypeConstructorNeedsArgs`, too many →
    /// `ArityMismatch`), plus the D6 storable seal re-run on the substituted
    /// field skeletons — a `Pair[Future<int>, string]` field is rejected
    /// exactly like a bare `Future` field, because the declaration-level
    /// walk sees only `Param` placeholders and cannot decide what an
    /// argument lands in them.
    fn build_struct_app(
        &mut self,
        id: StructId,
        name: &str,
        args: &[ast::Type],
        span: Span,
    ) -> Type {
        // Snapshot the entry up front: the arity / argument / D6 phases below
        // all need the immutable view, and the phases that add errors hold
        // `&mut self` for their duration, so one local copy is cleaner than
        // re-borrowing `self.structs` after each one.
        let expected = self.structs[id.0 as usize].type_params.len();
        if !self.check_type_app_arity(name, expected, args.len(), span) {
            return Type::Unsupported(name.to_string());
        }
        let conv_args: Vec<Type> = args.iter().map(|a| self.convert_type(a, span)).collect();
        self.convert_struct_fields(id.0 as usize);
        // D6: the substituted fields are the concrete slots; re-run the same
        // storable seal the declaration-level field walk applies. The snapshot
        // is taken after the argument-conversion phase (which needs `&mut
        // self`) and before the error-reporting phase (which does too), so
        // the two `&self`-free phases are separated by one `&self` borrow.
        let entry_snapshot = self.structs[id.0 as usize].clone();
        if !entry_snapshot.converted {
            // Back-edge placeholder: `field_skeleton`/`fields` are still
            // empty, so defer the seal to final fields (C-T06 review 2).
            self.pending_struct_app_storable
                .push((id, conv_args.clone(), span));
        } else {
            for f in &entry_snapshot.fields {
                let sub = substitute_params(&f.1, &conv_args);
                self.check_payload_storable(&sub, span);
            }
        }
        let info = StructInfo {
            id,
            name: entry_snapshot.name.into_boxed_str(),
            copy: entry_snapshot.copy,
            type_param_count: expected,
            field_skeleton: if entry_snapshot.converted {
                entry_snapshot
                    .fields
                    .iter()
                    .map(|(_, ty, _)| ty.clone())
                    .collect()
            } else {
                Vec::new()
            },
            back_edge: !entry_snapshot.converted,
        };
        Type::StructApp(Box::new(info), conv_args)
    }

    /// Shared arity check for `Type::App` / `Type::StructApp` construction
    /// (0.0.7 T04/D1, 0.1.1 G-T07/D4): too few → `TypeConstructorNeedsArgs`,
    /// too many → `ArityMismatch`. Returns `true` when the application is
    /// fully applied.
    fn check_type_app_arity(
        &mut self,
        name: &str,
        expected: usize,
        found: usize,
        span: Span,
    ) -> bool {
        if found < expected {
            self.add_error(
                TypeckErrorKind::TypeConstructorNeedsArgs {
                    name: name.to_string(),
                    expected,
                    found,
                },
                span,
            );
            return false;
        }
        if found > expected {
            self.add_error(TypeckErrorKind::ArityMismatch { expected, found }, span);
            return false;
        }
        true
    }

    /// Re-run the storable rules on one substituted payload (0.0.7 T04).
    ///
    /// The declaration-level walk in `convert_enum_payloads` sees only the
    /// skeleton, where a type parameter is an opaque [`Type::Param`]; the
    /// use-site arguments decide what actually lands in the payload, so
    /// `Option<ptr<int>>` must be rejected here exactly like a bare `ptr`.
    /// `span` is the use site (the type-argument list) rather than the
    /// declaration, which is where the offending argument was written.
    fn check_payload_storable(&mut self, ty: &Type, span: Span) {
        if ty.contains_channel() {
            self.add_error(TypeckErrorKind::ChannelNotStorable, span);
        } else if ty.contains_future() {
            self.add_error(TypeckErrorKind::FutureNotStorable, span);
        } else if ty.contains_ptr() {
            self.add_error(TypeckErrorKind::PtrNotStorable, span);
        }
    }

    /// Re-run the storable seals for back-edge applications recorded while
    /// their target declaration was mid-conversion (0.1.3 C-T06 review 2).
    /// Called once after struct phase 3 and enum phase 3 complete, when every
    /// converted entry carries its full skeletons. Substitution uses the
    /// use-site `conv_args` just like the non-back-edge loops in
    /// `build_enum_app` / `build_struct_app`.
    fn check_deferred_app_storable(&mut self) {
        for (id, conv_args, span) in std::mem::take(&mut self.pending_enum_app_storable) {
            let subs: Vec<Type> = self.enums.entries[id.0 as usize]
                .variants
                .iter()
                .flat_map(|v| v.payload_types.iter())
                .map(|p| substitute_params(p, &conv_args))
                .collect();
            for sub in subs {
                self.check_payload_storable(&sub, span);
            }
        }
        for (id, conv_args, span) in std::mem::take(&mut self.pending_struct_app_storable) {
            let subs: Vec<Type> = self.structs[id.0 as usize]
                .fields
                .iter()
                .map(|(_, ty, _)| substitute_params(ty, &conv_args))
                .collect();
            for sub in subs {
                self.check_payload_storable(&sub, span);
            }
        }
    }

    /// Enforce the D5 key whitelist at a `map[K, V]` type use or a map
    /// literal (0.0.11 T03): a key must be `int`, `bool`, or `string`.
    ///
    /// The whitelist is `==`-comparable minus `float` / `unit` / `Range`
    /// (D5): a key drives lookup, so it must compare stably — `float`'s
    /// `NaN != NaN` / `0.0 == -0.0` would store a key no lookup can find, and
    /// a single-value `unit` key is already expressed by a one-entry map.
    /// Everything else (struct / enum / array / Result / box / Future /
    /// channel / ptr / function) needs deep `==`, which is the 0.1.0 traits
    /// work. Widening the set needs a new PLAN decision; the error names the
    /// whitelist so the fix is actionable.
    fn check_map_key(&mut self, ty: &Type, span: Span) -> Result<(), ()> {
        if !matches!(ty, Type::Int | Type::Bool | Type::String) {
            self.add_error(
                TypeckErrorKind::MapKeyNotComparable { found: ty.clone() },
                span,
            );
            return Err(());
        }
        Ok(())
    }

    /// Enforce the D6 value discipline at a `map[K, V]` type use or a map
    /// literal (0.0.11 T03): a value may not carry a `Future`, a `channel`,
    /// or a `ptr` — the same `contains_*` seal a struct field, array
    /// element, and box cell apply (`check_payload_storable`). A map read
    /// (`m[k]`) deep-copies the value, so a Future value would fork a
    /// suspended frame, a channel value would alias the shared buffer, and a
    /// pointer value would hand out aliasing access in safe code.
    ///
    /// 0.1.0 board A (A-T09/D9): a tuple in the `V` slot is accepted iff
    /// every element is Copy (the D5 conjunction), reported as
    /// `MapValueNotOwned` otherwise. The rule is **deliberately
    /// conservative**, not an unsoundness proof: a bare `string` / `[T]` /
    /// `box<T>` value is legal in `V` today and deep-copies fine on a read,
    /// yet a tuple wrapping one is rejected. The card's rule is the Copy
    /// conjunction and the map follows it, so the diagnostic states the rule
    /// rather than a (false) copy-safety causation.
    fn check_map_value_storable(&mut self, ty: &Type, span: Span) -> Result<(), ()> {
        // D9 (0.1.0 board A) is judged **before** the D6 `contains_*` seal,
        // so a tuple `V` reports `MapValueNotOwned` in every case — a
        // `Future` / `channel` / `ptr` element included, never
        // `FutureNotStorable` / `ChannelNotStorable` / `PtrNotStorable`. The
        // ordering is what makes the D9 diagnostic independent of which
        // containers `contains_in_value_position` descends into (an
        // all-Copy tuple can hold no handle anyway, so the seal below cannot
        // be skipped for a tuple that would need it).
        // 0.1.1 G-T10 (D6): a `Param`-carrying map value type is opaque at
        // definition time; `ownership::check_instantiated_owned_args`
        // re-runs this D9 rule on each concrete instance.
        if let Type::Tuple(elems) = ty
            && !crate::typeck::mono::contains_placeholder(ty)
            && !elems.iter().all(Type::is_copy)
        {
            self.add_error(
                TypeckErrorKind::MapValueNotOwned { found: ty.clone() },
                span,
            );
            return Err(());
        }
        // A map value is a full value position: the same contains_* seal a
        // struct field / array element / box cell applies (D6). The
        // diagnostics are the existing storable set (`ChannelNotStorable` /
        // `FutureNotStorable` / `PtrNotStorable`); there is no separate
        // `MapValueInvalid` kind.
        if ty.contains_channel() {
            self.add_error(TypeckErrorKind::ChannelNotStorable, span);
            return Err(());
        }
        if ty.contains_future() {
            self.add_error(TypeckErrorKind::FutureNotStorable, span);
            return Err(());
        }
        if ty.contains_ptr() {
            self.add_error(TypeckErrorKind::PtrNotStorable, span);
            return Err(());
        }
        Ok(())
    }

    /// Convert one enum's raw payload types into the final skeleton stored
    /// on its [`EnumEntry`] (0.0.6 T04 phase 3, made re-entrant for 0.0.7
    /// T04): a parameterized payload naming an enum declared *later* must
    /// find converted skeletons to substitute into, so `build_enum_app`
    /// enters here on demand and the declaration-order loop below just
    /// forces every enum. The enclosing `param_scope` is saved and restored
    /// around this enum's conversion (0.1.3 C-T06). Re-entry on an enum
    /// already mid-conversion on the current stack returns immediately via
    /// the `converting` guard; callers then read `enum_info_for`, which
    /// yields a `back_edge: true` snapshot with empty `payloads` and keeps
    /// `Type` trees finite.
    fn convert_enum_payloads(&mut self, id: usize) {
        if self.enums.entries[id].converted {
            return;
        }
        if !self.enums.converting.insert(id) {
            return;
        }
        // C-T06: nested/on-demand conversions save and restore the enclosing
        // parameter scope rather than requiring an empty one.
        let saved_scope = std::mem::take(&mut self.enums.param_scope);
        self.enums.param_scope = self.enums.entries[id].type_params.clone();
        // Take the raw shapes out (`self` is borrowed while converting);
        // every unconverted enum is put back so later conversions still
        // find their raw payloads.
        let mut raw_all = std::mem::take(&mut self.enums.raw);
        let raw = std::mem::take(&mut raw_all[id]);
        self.enums.raw = raw_all;
        let converted: Vec<EnumVariantEntry> = raw
            .into_iter()
            .map(|(name, payloads)| EnumVariantEntry {
                name,
                payload_types: payloads
                    .into_iter()
                    .map(|(ty, sp)| {
                        let conv = self.convert_type(&ty, sp);
                        self.check_payload_storable(&conv, sp);
                        conv
                    })
                    .collect(),
            })
            .collect();
        self.enums.param_scope = saved_scope;
        // Build the canonical `EnumInfo` once (§9): every later bare-enum
        // mention clones it instead of re-running the per-mention rebuild.
        let info = EnumInfo {
            id: EnumId(id as u32),
            name: self.enums.entries[id].name.clone().into_boxed_str(),
            copy: self.enums.entries[id].copy,
            type_param_count: self.enums.entries[id].type_params.len(),
            payloads: converted.iter().map(|v| v.payload_types.clone()).collect(),
            back_edge: false,
        };
        self.enums.entries[id].variants = converted;
        self.enums.entries[id].info = Some(info);
        self.enums.entries[id].converted = true;
        self.enums.converting.remove(&id);
    }

    /// Build the struct table from the HIR's struct declarations (0.0.3 V02).
    ///
    /// Three phases, in this order:
    /// 1. register every declaration's name (duplicates reported);
    /// 2. cycle detection over the struct-reference graph, then copy-ness
    ///    (`is_copy`) in dependency order — a struct is Copy iff every
    ///    field is Copy (D2); acyclicity (phase 2) is what makes the
    ///    recursion terminate;
    /// 3. field-type conversion, so every `Type::Struct` value carries the
    ///    final name/copy verdict.
    fn collect_structs(&mut self, hir: &Hir) {
        // Phase 1: names. Raw field types are kept in a parallel vec (index
        // = StructId) until every verdict is final.
        let mut raw: Vec<Vec<(String, ast::Type, Span)>> = Vec::new();
        for decl in &hir.structs {
            if self.struct_by_name.contains_key(&decl.name) {
                self.add_error(
                    TypeckErrorKind::DuplicateStructName {
                        name: decl.name.clone(),
                    },
                    decl.span,
                );
                continue;
            }
            let id = StructId(self.structs.len() as u32);
            self.structs.push(StructEntry {
                name: decl.name.clone(),
                fields: Vec::new(),
                copy: false,
                decl_span: decl.span,
                type_params: decl.type_params.clone(),
                converted: false,
            });
            raw.push(
                decl.fields
                    .iter()
                    .map(|f| (f.name.clone(), f.ty.clone(), f.span))
                    .collect(),
            );
            self.struct_by_name.insert(decl.name.clone(), id);
        }

        // Phase 2a: unindirected cycle detection (C-T06, D3; review round 2):
        // `box`/`ptr` emit no edge, bare-param applications emit
        // `ParamIndirection`, and any cycle with an `Inline` edge is rejected.
        let mut adj: Vec<Vec<(usize, CycleEdgeKind)>> = vec![Vec::new(); self.structs.len()];
        for (i, fields) in raw.iter().enumerate() {
            let type_params = &self.structs[i].type_params;
            for (_, ty, _) in fields {
                collect_cycle_refs(ty, type_params, &mut |name, kind| {
                    if let Some(&target) = self.struct_by_name.get(name) {
                        push_cycle_edge(&mut adj, i, target.0 as usize, kind);
                    }
                });
            }
        }
        for cycle in find_unindirected_cycles(&adj) {
            let path = cycle
                .iter()
                .map(|&i| self.structs[i].name.as_str())
                .collect::<Vec<_>>()
                .join(" → ");
            self.add_error(
                TypeckErrorKind::RecursiveType { path },
                self.structs[cycle[0]].decl_span,
            );
        }

        // Phase 2b: copy-ness in dependency order (memoized DFS).
        let ids: Vec<StructId> = (0..self.structs.len() as u32).map(StructId).collect();
        for id in ids {
            let copy = self.compute_struct_copy(id, &raw, &mut HashSet::new());
            self.structs[id.0 as usize].copy = copy;
        }

        // Phase 3: convert field types now that every copy verdict is final
        // (on-demand conversion from nested references re-enters safely).
        self.structs_raw = raw;
        for i in 0..self.structs.len() {
            self.convert_struct_fields(i);
        }
        self.structs_raw = Vec::new();
    }

    /// Convert one struct's field types into `Type` (0.1.3 C-T06: extracted
    /// from `collect_structs` phase 3 for on-demand, re-entrant conversion).
    /// The enclosing `param_scope` is saved and restored around nested
    /// conversions; re-entry on an in-flight struct is a cycle back-edge and
    /// leaves `converted == false` so the caller emits a back-edge placeholder.
    fn convert_struct_fields(&mut self, i: usize) {
        if self.structs[i].converted {
            return;
        }
        if !self.struct_converting.insert(i) {
            return;
        }
        let saved_scope = std::mem::take(&mut self.enums.param_scope);
        self.enums.param_scope = self.structs[i].type_params.clone();
        let fields = std::mem::take(&mut self.structs_raw[i]);
        let converted: Vec<(String, Type, Span)> = fields
            .into_iter()
            .map(|(name, ty, span)| {
                let conv = self.convert_type(&ty, span);
                self.check_payload_storable(&conv, span);
                (name, conv, span)
            })
            .collect();
        self.enums.param_scope = saved_scope;
        self.structs[i].fields = converted;
        self.structs[i].converted = true;
        self.struct_converting.remove(&i);
    }

    /// Build the enum table from the HIR's enum declarations (0.0.6 T04).
    ///
    /// Three phases, mirroring [`Self::collect_structs`]:
    /// 1. register every declaration's name (duplicates reported);
    /// 2. unindirected cycle detection (`RecursiveType` since C-T06, D3:
    ///    `box`/`ptr` emit no edge and cycles made only of bare type-param
    ///    applications `N<T>` are permitted; any cycle containing an `Inline`
    ///    edge is rejected)
    ///    — then copy-ness (`is_copy(E)` = every variant payload is Copy,
    ///    D1). Enum verdicts may depend on struct verdicts (an enum payload
    ///    may name a struct), so this pass runs **after**
    ///    [`Self::collect_structs`]; struct fields cannot name enums, so no
    ///    reverse dependency exists.
    /// 3. payload-type conversion with the struct-field storage checks
    ///    (`ChannelNotStorable` / `FutureNotStorable` / `PtrNotStorable`).
    fn collect_enums(&mut self, hir: &Hir) {
        // Phase 1: register names; keep raw payload types until verdicts
        // are final (index = EnumId).
        let mut raw: Vec<RawEnumVariants> = Vec::new();
        for decl in &hir.enums {
            if self.enums.by_name.contains_key(&decl.name) {
                self.add_error(
                    TypeckErrorKind::DuplicateEnumName {
                        name: decl.name.clone(),
                    },
                    decl.span,
                );
                continue;
            }
            let id = EnumId(self.enums.entries.len() as u32);
            self.enums.entries.push(EnumEntry {
                name: decl.name.clone(),
                variants: Vec::new(),
                type_params: decl.type_params.clone(),
                copy: false,
                decl_span: decl.span,
                converted: false,
                info: None,
            });
            raw.push(
                decl.variants
                    .iter()
                    .map(|v| {
                        (
                            v.name.clone(),
                            v.payload_types
                                .iter()
                                .map(|ty| (ty.clone(), v.span))
                                .collect(),
                        )
                    })
                    .collect(),
            );
            self.enums.by_name.insert(decl.name.clone(), id);
        }
        // Keep the raw shapes for the on-demand conversion (0.0.7 T04):
        // `convert_enum_payloads` reads them from `self.enums.raw` so a
        // payload conversion can re-enter for a later-declared enum.
        self.enums.raw = raw.clone();

        // Phase 2a: unindirected cycle detection (C-T06, D3; review round 2).
        // Only enum-to-enum edges close an enum cycle; struct references
        // terminate there (struct fields cannot name enums, and a struct
        // field naming an enum is an `unknown type` resolve/typeck error).
        let mut adj: Vec<Vec<(usize, CycleEdgeKind)>> = vec![Vec::new(); self.enums.entries.len()];
        for (i, variants) in raw.iter().enumerate() {
            let type_params = &self.enums.entries[i].type_params;
            for (_, payloads) in variants {
                for (ty, _) in payloads {
                    collect_cycle_refs(ty, type_params, &mut |name, kind| {
                        if let Some(&target) = self.enums.by_name.get(name) {
                            push_cycle_edge(&mut adj, i, target.0 as usize, kind);
                        }
                    });
                }
            }
        }
        for cycle in find_unindirected_cycles(&adj) {
            let path = cycle
                .iter()
                .map(|&i| self.enums.entries[i].name.as_str())
                .collect::<Vec<_>>()
                .join(" → ");
            self.add_error(
                TypeckErrorKind::RecursiveType { path },
                self.enums.entries[cycle[0]].decl_span,
            );
        }

        // Phase 2b: copy-ness in dependency order (memoized DFS over enum
        // payloads; struct verdicts are already final).
        let ids: Vec<EnumId> = (0..self.enums.entries.len() as u32).map(EnumId).collect();
        for id in ids {
            let copy = self.compute_enum_copy(id, &raw);
            self.enums.entries[id.0 as usize].copy = copy;
        }

        // Phase 3: convert payload types now that every verdict is final,
        // with the struct-field storage checks (D1: payloads obey struct
        // field rules). Conversion lives in `convert_enum_payloads` (one
        // enum per call, parameters resolved to `Type::Param(i)` inside the
        // declaration-local scope); the loop forces every enum in
        // declaration order and on-demand re-entry covers forward
        // parameterized references. Drained raw shapes are dropped after.
        for i in 0..self.enums.entries.len() {
            self.convert_enum_payloads(i);
        }
        // Drained by the conversions (each took its slot); ensure clean.
        self.enums.raw = Vec::new();
    }

    /// D1 copy verdict for enum `id`: Copy iff every variant payload type is
    /// Copy. Enum references recurse into the table verdict; struct
    /// references consult the struct table's final verdict (structs cannot
    /// name enums in 0.0.6, so no reverse edge exists).
    fn compute_enum_copy(&mut self, id: EnumId, raw: &[RawEnumVariants]) -> bool {
        let idx = id.0 as usize;
        let mut all_copy = true;
        for (_, payloads) in &raw[idx] {
            for (ty, _) in payloads {
                if !self.ast_type_is_copy_with_enums(ty) {
                    all_copy = false;
                    break;
                }
            }
            if !all_copy {
                break;
            }
        }
        all_copy
    }

    /// Copy-ness of a raw payload type: base types as usual, struct
    /// references through the struct table verdict, enum references through
    /// the enum table verdict (in-progress enums read `false`, matching the
    /// struct side's cycle degradation).
    fn ast_type_is_copy_with_enums(&mut self, ty: &ast::Type) -> bool {
        match ty {
            ast::Type::Base(BaseType::Int)
            | ast::Type::Base(BaseType::Float)
            | ast::Type::Base(BaseType::Bool)
            | ast::Type::Base(BaseType::Unit) => true,
            ast::Type::Base(BaseType::String) => false,
            ast::Type::Named { name, args, .. } => {
                // Parameterized named types: T04 will compute argument-dependent
                // is_copy (D2). Until then, conservatively non-Copy when args
                // present to avoid unsound Copy assumptions.
                if !args.is_empty() {
                    return false;
                }
                if let Some(&id) = self.enums.by_name.get(name) {
                    return self.enums.entries[id.0 as usize].copy;
                }
                if let Some(&id) = self.struct_by_name.get(name) {
                    return self.structs[id.0 as usize].copy;
                }
                false
            }
            ast::Type::Array(_) | ast::Type::Box(_) | ast::Type::Ref(_) => false,
            ast::Type::Range => true, // Range is Copy: two ints (D5)
            // F3: a Future owns its suspend state — never Copy.
            ast::Type::Future(_) => false,
            ast::Type::Result(ok, err) => {
                self.ast_type_is_copy_with_enums(ok) && self.ast_type_is_copy_with_enums(err)
            }
            ast::Type::Func(_, _) => true,
            // F9: a channel owns its buffer — never Copy (move-only).
            ast::Type::Channel(_) => false,
            // 0.0.5 T02 D1: a ptr is a move-only handle — never Copy.
            ast::Type::Ptr(_) => false,
            // 0.0.11 T02 (D1/D2): a map is always owned — never Copy.
            ast::Type::Map { .. } => false,
            // 0.1.0 board A (A-T11): the declaration-level tuple verdict is
            // the D5 conjunction — Copy iff every element is (the same rule
            // as `Type::is_copy`'s `Type::Tuple` arm). This replaces A-T07's
            // conservative non-Copy staging verdict; an all-Copy tuple field
            // now keeps its struct Copy.
            ast::Type::Tuple(elems) => elems.iter().all(|e| self.ast_type_is_copy_with_enums(e)),
        }
    }

    /// D2 copy verdict for struct `id`: Copy iff every field type is Copy.
    /// `in_progress` guards the recursion (cycles are reported separately;
    /// a cycle participant degrades to not-Copy so this stays total).
    fn compute_struct_copy(
        &mut self,
        id: StructId,
        raw: &[Vec<(String, ast::Type, Span)>],
        in_progress: &mut HashSet<usize>,
    ) -> bool {
        let idx = id.0 as usize;
        if !in_progress.insert(idx) {
            return false; // cycle (already reported): treat as owned
        }
        let mut all_copy = true;
        for (_, ty, _) in &raw[idx] {
            if !self.ast_type_is_copy(ty, raw, in_progress) {
                all_copy = false;
                break;
            }
        }
        in_progress.remove(&idx);
        all_copy
    }

    /// Copy-ness of a raw (AST) field type. Struct references recurse into
    /// the table verdict; `box`/array/`ref` are never Copy.
    fn ast_type_is_copy(
        &mut self,
        ty: &ast::Type,
        raw: &[Vec<(String, ast::Type, Span)>],
        in_progress: &mut HashSet<usize>,
    ) -> bool {
        match ty {
            ast::Type::Base(BaseType::Int)
            | ast::Type::Base(BaseType::Float)
            | ast::Type::Base(BaseType::Bool)
            | ast::Type::Base(BaseType::Unit) => true,
            ast::Type::Base(BaseType::String) => false,
            ast::Type::Named { name, args, .. } => {
                if !args.is_empty() {
                    return false; // parameterized: D2/T04
                }
                match self.struct_by_name.get(name) {
                    Some(&id) => {
                        if self.structs[id.0 as usize].copy {
                            true
                        } else {
                            self.compute_struct_copy(id, raw, in_progress)
                        }
                    }
                    None => false,
                }
            }
            ast::Type::Array(_) | ast::Type::Box(_) | ast::Type::Ref(_) => false,
            ast::Type::Range => true, // Range is Copy: two ints (D5)
            // F3: a Future owns its suspend state — never a Copy struct field
            // (and cannot be a struct field at all; see codegen tags).
            ast::Type::Future(_) => false,
            ast::Type::Result(ok, err) => {
                self.ast_type_is_copy(ok, raw, in_progress)
                    && self.ast_type_is_copy(err, raw, in_progress)
            }
            ast::Type::Func(_, _) => true,
            // F9: a channel owns its buffer — never Copy (move-only).
            ast::Type::Channel(_) => false,
            // 0.0.5 T02 D1: a ptr is a move-only handle — never Copy (and
            // cannot be a struct field at all; `PtrNotStorable`).
            ast::Type::Ptr(_) => false,
            // 0.0.11 T02 (D1/D2): a map is always owned — never Copy (and
            // cannot be a struct field in the async world; T03 enforces the
            // boundary).
            ast::Type::Map { .. } => false,
            // 0.1.0 board A (A-T11): the declaration-level tuple verdict is
            // the D5 conjunction — Copy iff every element is (the same rule
            // as `Type::is_copy`'s `Type::Tuple` arm). This replaces A-T07's
            // conservative non-Copy staging verdict; an all-Copy tuple field
            // now keeps its struct Copy.
            ast::Type::Tuple(elems) => elems
                .iter()
                .all(|e| self.ast_type_is_copy(e, raw, in_progress)),
        }
    }

    /// Register builtin functions.
    ///
    /// Seeds `func_signatures` so that a bare builtin identifier (e.g. `print`
    /// passed as a value) has a function type. `Ok`/`Err` are not registered
    /// here: their type depends on context, so calls are recognized by name in
    /// `typeck_call` (unless shadowed by a user function, §4.3).
    /// 0.0.3 V06: `range`/`range_from` register with concrete signatures.
    ///
    /// Schematic builtins (`std.arr.*`) are deliberately **not** registered:
    /// their signatures contain table-only type variables, and `Type::Var`
    /// must never reach TypedHir (PLAN §10). They are call-only — a value
    /// use (`f = std.arr.len`) reports `UndefinedVariable` instead.
    fn register_builtins(&mut self) {
        for sig in crate::typeck::builtins::builtins() {
            // Variadic builtins get their element type as the single
            // parameter for value-position lookup; call checking uses the
            // table's real (variadic) shape.
            let params: Vec<Type> = match &sig.param {
                BuiltinParam::Fixed(params) => params.clone(),
                BuiltinParam::Variadic(elem) => elem.clone(),
                BuiltinParam::Schematic { .. } => continue,
            };
            self.func_signatures
                .insert(sig.name.to_string(), (params, sig.ret.clone()));
        }
    }

    /// 0.1.2 S-T03: collect shape declarations.
    fn collect_shapes(&mut self, hir: &Hir) {
        for s in &hir.shapes {
            let mut methods = HashMap::new();
            debug_assert!(self.enums.param_scope.is_empty());
            self.enums.param_scope = s.type_params.clone();
            for m in &s.methods {
                let params: Vec<Type> = m
                    .params
                    .iter()
                    .filter_map(|p| p.ty.as_ref().map(|t| self.convert_type(t, m.span)))
                    .collect();
                let ret = m
                    .ret_type
                    .as_ref()
                    .map(|t| self.convert_type(t, m.span))
                    .unwrap_or(Type::Unit);
                methods.insert(m.name.clone(), (params, ret));
            }
            self.enums.param_scope.clear();
            self.shape_decls.insert(
                s.name.clone(),
                ShapeDeclInfo {
                    type_params: s.type_params.clone(),
                    methods,
                },
            );
        }
    }

    /// 0.1.2 S-T03: collect conform implementations, renaming conform methods
    /// to unique emitted names and returning their decls + signatures.
    #[allow(clippy::type_complexity)]
    fn collect_conforms(
        &mut self,
        hir: &Hir,
    ) -> (Vec<FuncDeclHir>, Vec<(String, (Vec<Type>, Type))>) {
        let mut decls = Vec::new();
        let mut sigs = Vec::new();
        for c in &hir.conforms {
            let target_ty = self.convert_type(&c.target, c.span);
            let shape_args: Vec<Type> = c
                .shape_args
                .iter()
                .map(|a| self.convert_type(a, c.span))
                .collect();
            let target_key = target_ty.name();
            let mut method_impls = HashMap::new();
            for m in &c.methods {
                let method_name = m.name.rsplit('.').next().unwrap_or(&m.name).to_string();
                let emitted = format!("{}.{}#{}", c.shape, method_name, target_key);
                method_impls.insert(method_name.clone(), emitted.clone());

                let param_types: Vec<Type> = m
                    .params
                    .iter()
                    .map(|p| self.convert_type(&p.ty, p.span))
                    .collect();
                let ret_type = m
                    .ret_type
                    .as_ref()
                    .map(|t| self.convert_type(t, m.span))
                    .unwrap_or(Type::Unit);
                sigs.push((emitted.clone(), (param_types, ret_type)));

                let mut decl = m.clone();
                decl.name = emitted;
                decls.push(decl);
            }
            for method_name in method_impls.keys() {
                self.shape_method_index
                    .entry((c.shape.clone(), method_name.clone()))
                    .or_default()
                    .push(target_key.clone());
            }
            self.conforms.insert(
                (c.shape.clone(), target_key),
                ConformInfo {
                    target: target_ty,
                    shape: c.shape.clone(),
                    shape_args,
                    method_impls,
                },
            );
        }
        (decls, sigs)
    }

    /// 0.1.2 S-T03: check generic call type arguments against shape bounds.
    fn check_shape_bounds(
        &mut self,
        scheme: &FuncScheme,
        type_args: &[Type],
        span: Span,
    ) -> Result<(), ()> {
        for (i, bounds) in scheme.type_param_bounds.iter().enumerate() {
            let Some(actual) = type_args.get(i) else {
                continue;
            };
            let param_name = scheme
                .type_param_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("T{i}"));
            for b in bounds {
                let bound_args: Vec<Type> = b
                    .args
                    .iter()
                    .map(|a| crate::typeck::typed_hir::substitute_params(a, type_args))
                    .collect();
                let target_key = actual.name();
                let ok = self
                    .conforms
                    .get(&(b.shape.clone(), target_key))
                    .is_some_and(|conf| conf.shape_args == bound_args);
                if !ok {
                    self.add_error(
                        TypeckErrorKind::ShapeBoundNotSatisfied {
                            type_param: param_name.clone(),
                            shape: b.shape.clone(),
                            actual: actual.clone(),
                        },
                        span,
                    );
                    return Err(());
                }
            }
        }
        Ok(())
    }

    /// Collect function signatures in a forward pass.
    fn collect_func_signatures(&mut self, hir: &Hir) {
        for item in &hir.items {
            if let HirItem::Decl(DeclHir::Func(func)) = item {
                // 0.1.1 G-T07 (D5): a generic function's signature is a
                // *scheme* — the parameter/return types carry the declaration's
                // own `Param(i)` placeholders, and the arity (the type-param
                // count) is recorded alongside it. The concrete `Vec<Type>`
                // signature table keeps the same shape for every caller: the
                // monomorphic entries are unchanged, and a generic entry's
                // scheme types are the substitution source the call site (and
                // later the G-T11 monomorphization pass) consumes.
                let has_scheme = !func.type_params.is_empty();
                if has_scheme {
                    debug_assert!(self.enums.param_scope.is_empty());
                    self.enums.param_scope = func.type_params.clone();
                }
                let param_types: Vec<Type> = func
                    .params
                    .iter()
                    .map(|p| self.convert_type(&p.ty, p.span))
                    .collect();
                let ret_type = func
                    .ret_type
                    .as_ref()
                    .map(|t| self.convert_type(t, func.span))
                    .unwrap_or(Type::Unit);
                if has_scheme {
                    // An async caller sees `Future<T>` — the same wrap the
                    // concrete signature applies below.
                    let scheme_ret = if func.is_async {
                        Type::Future(Box::new(ret_type.clone()))
                    } else {
                        ret_type.clone()
                    };
                    let type_param_bounds = func
                        .type_param_bounds
                        .iter()
                        .map(|bounds| {
                            bounds
                                .iter()
                                .map(|b| SchemeBound {
                                    shape: b.shape.clone(),
                                    args: b
                                        .args
                                        .iter()
                                        .map(|a| self.convert_type(a, b.span))
                                        .collect(),
                                    span: b.span,
                                })
                                .collect()
                        })
                        .collect();
                    self.enums.param_scope.clear();
                    self.func_schemes.insert(
                        func.name.clone(),
                        FuncScheme {
                            type_param_names: func.type_params.clone(),
                            type_param_bounds,
                            params: param_types.clone(),
                            ret: scheme_ret,
                        },
                    );
                }
                // F1: an async fn's *caller* sees `Future<T>` (the body still
                // returns `T`), so its call-site signature is wrapped here.
                let ret_type = if func.is_async {
                    Type::Future(Box::new(ret_type))
                } else {
                    ret_type
                };
                self.func_signatures
                    .insert(func.name.clone(), (param_types, ret_type));
                self.user_func_names.insert(func.name.clone());
                // 0.0.5 T03: collect unsafe/trusted flags in the same forward
                // pass so a call to a later-defined unsafe func is still gated.
                self.func_flags
                    .insert(func.name.clone(), (func.is_unsafe, func.is_trusted));
            }
        }
    }

    /// Type check the entire program.
    pub fn typeck(mut self, hir: Hir) -> Result<TypedHir, Vec<TypeckError>> {
        self.register_builtins();
        self.collect_structs(&hir);
        // 0.0.6 T04: enums after structs — an enum payload may name a struct,
        // so struct copy verdicts must be final first (D1).
        self.collect_enums(&hir);
        // C-T06 review 2: all phase-3 skeletons are now final, so back-edge
        // applications recorded during conversion can run their storage seals.
        self.check_deferred_app_storable();
        // 0.1.2 S-T03: shapes/conforms before signatures so conform method
        // sigs and shape bounds are available during body checking.
        self.collect_shapes(&hir);
        let (conform_decls, conform_sigs) = self.collect_conforms(&hir);
        self.collect_func_signatures(&hir);
        for (name, sig) in conform_sigs {
            self.func_signatures.insert(name.clone(), sig);
            self.user_func_names.insert(name);
        }
        self.collect_global_ids(&hir);

        let typed_globals = self.typeck_globals_first(&hir);
        let mut typed_items = Vec::new();
        // 0.1.2 S-T03: typecheck conform method bodies and emit them as
        // ordinary function items so codegen/lower can call them.
        for method in conform_decls {
            if let Ok(typed) = self.typeck_func_decl(method) {
                typed_items.push(TypedHirItem::Decl(TypedDeclHir::Func(typed)));
            }
        }
        for (idx, item) in hir.items.into_iter().enumerate() {
            if let Some(typed_global) = typed_globals.get(&idx) {
                typed_items.push(typed_global.clone());
                continue;
            }
            if let Ok(typed_item) = self.typeck_item(item) {
                typed_items.push(typed_item);
            }
        }

        if !self.errors.is_empty() {
            return Err(self.errors);
        }

        let structs = self
            .structs
            .iter()
            .map(|entry| TypedStructDef {
                field_types: entry.fields.iter().map(|(_, ty, _)| ty.clone()).collect(),
            })
            .collect();

        let enums = self
            .enums
            .entries
            .iter()
            .map(|entry| TypedEnumDef {
                type_params: entry.type_params.clone(),
                // 0.0.7 T04: the payload skeleton per variant — the
                // `Param(i)` placeholders survive to the use site, where
                // `substitute_params` resolves them.
                payloads: entry
                    .variants
                    .iter()
                    .map(|v| v.payload_types.clone())
                    .collect(),
                // The emitted shape: the declared payload kinds in order.
                // A `Param(i)` skeleton stays here verbatim — the *count*
                // is the runtime fact; codegen maps the kind column.
                variants: entry
                    .variants
                    .iter()
                    .map(|v| TypedEnumVariantDef {
                        payload_types: v.payload_types.clone(),
                    })
                    .collect(),
            })
            .collect();

        Ok(TypedHir {
            items: typed_items,
            structs,
            enums,
            span: hir.span,
        })
    }

    /// Typecheck top-level var/const declarations first so imported globals
    /// (`net.answer`, `net.g`) have a type by the time any module's items
    /// reference them (0.0.3 V05). Returns a map from HIR index to the typed
    /// item so the main loop preserves original declaration order.
    fn typeck_globals_first(&mut self, hir: &Hir) -> HashMap<usize, TypedHirItem> {
        let mut typed = HashMap::new();
        for (idx, item) in hir.items.iter().enumerate() {
            let typed_decl = match item {
                HirItem::Decl(DeclHir::Var(v)) => {
                    if let Ok(typed) = self.typeck_var_binding(v.clone()) {
                        let ty = typed.ty.clone().unwrap_or_else(|| typed.init.ty());
                        // 0.0.4 T08: globals are module-wide readable storage,
                        // and every read is a deep copy (`CloneGlobal`) — a
                        // channel global would hand every reader an alias
                        // without `split` (T07's accepted-for-0.0.4 alias is
                        // withdrawn here), and a Future global would fork the
                        // suspended frame on every read.
                        if self.reject_async_global_type(&ty, v.span) {
                            None
                        } else {
                            self.global_types.insert(v.name.clone(), ty);
                            Some(TypedHirItem::Decl(TypedDeclHir::Var(typed)))
                        }
                    } else {
                        None
                    }
                }
                HirItem::Decl(DeclHir::Const(c)) => {
                    if let Ok(typed) = self.typeck_const_decl(c.clone()) {
                        let ty = typed.ty.clone().unwrap_or_else(|| typed.init.ty());
                        if self.reject_async_global_type(&ty, c.span) {
                            None
                        } else {
                            self.global_types.insert(c.name.clone(), ty);
                            Some(TypedHirItem::Decl(TypedDeclHir::Const(typed)))
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(typed_item) = typed_decl {
                typed.insert(idx, typed_item);
            }
        }
        typed
    }

    /// 0.0.4 T08 (D4 wiring): a global may not hold a `channel<T>`, a
    /// `Future<T>`, or a value-carrying container of either (`[T]`,
    /// `Result<T, E>`) — every global read is a deep copy, which would alias
    /// the shared buffer without `split` or duplicate the suspended frames.
    /// Reports the error and returns `true` when rejected.
    fn reject_async_global_type(&mut self, ty: &Type, span: Span) -> bool {
        if ty.contains_channel() {
            self.add_error(TypeckErrorKind::ChannelNotStorable, span);
            true
        } else if ty.contains_future() {
            self.add_error(TypeckErrorKind::FutureNotStorable, span);
            true
        } else if ty.contains_ptr() {
            // 0.0.5 T02 D1/D2: every global read is a deep copy, which would
            // hand out a pointer in safe code — pointers are non-storable.
            self.add_error(TypeckErrorKind::PtrNotStorable, span);
            true
        } else {
            false
        }
    }

    /// 0.0.2 U05: record the binding IDs of top-level variables and consts.
    /// Owned globals are read as deep copies and may never be moved; the
    /// ownership checks key off this set.
    fn collect_global_ids(&mut self, hir: &Hir) {
        for item in &hir.items {
            match item {
                HirItem::Decl(DeclHir::Var(v)) => {
                    self.global_ids.insert(v.binding_id);
                }
                HirItem::Decl(DeclHir::Const(c)) => {
                    self.global_ids.insert(c.binding_id);
                }
                _ => {}
            }
        }
    }

    /// Type check a top-level item.
    fn typeck_item(&mut self, item: HirItem) -> Result<TypedHirItem, ()> {
        match item {
            HirItem::Import(import) => Ok(TypedHirItem::Import(import)),
            HirItem::Decl(decl) => Ok(TypedHirItem::Decl(self.typeck_decl(decl)?)),
            HirItem::Expr(expr) => {
                // A top-level expression is a statement position too, so it
                // skips the D15 rule-1 guard (see `typeck_stmt_expr`).
                let typed = self.typeck_stmt_expr(expr, None)?;
                // A top-level expression is never a block tail, so a map
                // write here is always unobserved (0.1.0 B-T04, D15 rule 2).
                self.check_map_write_discarded(&typed, true)?;
                // D10 (0.0.8 T05) applies at the top level too — a
                // discarded partial is the same typo there.
                self.check_discarded_partial(&typed)?;
                Ok(TypedHirItem::Expr(typed))
            }
            // 0.0.9 T03 (D4): a top-level `break` / `continue` is always an
            // error — no loop can enclose a top-level item, so the same
            // `loop_depth` test rejects it (the depth is 0 at item level).
            // The `Ok` arm of the map is unreachable for a well-typed tree;
            // the node rides through unchanged for lower's skip path.
            HirItem::Break(span) => self.typeck_break(span).map(|_| TypedHirItem::Break(span)),
            HirItem::Continue(span) => self
                .typeck_continue(span)
                .map(|_| TypedHirItem::Continue(span)),
        }
    }

    /// 0.0.8 T05 (D10): the anti-typo guard. An expression statement whose
    /// top-level typed expression is a partial application is a compile
    /// error — a partial is pure, so discarding it is always meaningless
    /// (the classic currying typo `add(a)` for `add(a, b)`). Only the
    /// marker decides: a genuine function value as a statement stays as
    /// legal as it was before 0.0.8, and no flag check is needed here
    /// because only a `#feature curry` file can produce the marker.
    fn check_discarded_partial(&mut self, typed: &TypedExprHir) -> Result<(), ()> {
        if let TypedExprHir::Call {
            ty,
            partial: Some(_),
            ..
        } = typed
        {
            self.add_error(
                TypeckErrorKind::PartialApplicationDiscarded {
                    ty: Box::new(ty.clone()),
                },
                typed.span(),
            );
            return Err(());
        }
        Ok(())
    }

    /// Type check a declaration.
    fn typeck_decl(&mut self, decl: DeclHir) -> Result<TypedDeclHir, ()> {
        match decl {
            DeclHir::Func(func) => Ok(TypedDeclHir::Func(self.typeck_func_decl(func)?)),
            DeclHir::Var(var) => Ok(TypedDeclHir::Var(self.typeck_var_binding(var)?)),
            DeclHir::Const(c) => Ok(TypedDeclHir::Const(self.typeck_const_decl(c)?)),
        }
    }

    /// Type check a function declaration.
    fn typeck_func_decl(&mut self, func: FuncDeclHir) -> Result<TypedFuncDeclHir, ()> {
        // Enter function scope
        self.scopes.enter_function_scope();
        self.fn_async_stack.push(func.is_async);
        self.fn_unsafe_stack.push(func.is_unsafe);
        self.fn_trusted_stack.push(func.is_trusted);

        // Add parameters to scope
        let mut typed_params = Vec::new();
        // 0.1.1 G-T07 (D5): a generic function's parameter types and return
        // type are converted under the declaration's own type-parameter
        // scope — a bare `T` becomes `Param(i)` by declaration order (the
        // same single-setter discipline as a struct's fields, G-T06).
        let has_scheme = !func.type_params.is_empty();
        let scheme_scope: Vec<String> = if has_scheme {
            debug_assert!(self.enums.param_scope.is_empty());
            let scope = func.type_params.clone();
            self.enums.param_scope = scope.clone();
            scope
        } else {
            Vec::new()
        };
        // 0.1.2 S-T03: make the current function's type-param bounds visible
        // for dot-call resolution and bound checking.
        let prev_tp_names = std::mem::take(&mut self.current_type_param_names);
        let prev_tp_bounds = std::mem::take(&mut self.current_type_param_bounds);
        if has_scheme {
            self.current_type_param_names = func.type_params.clone();
            self.current_type_param_bounds = func.type_param_bounds.clone();
        }
        for param in &func.params {
            // Keep the resolver's binding_id so that TypedParamHir, body
            // identifier uses, and slot allocation in `lower` all refer to
            // the same binding.
            let binding_id = param.binding_id;
            let hir_id = param.hir_id;
            let param_type = self.convert_type(&param.ty, param.span);
            let _ = self.scopes.declare(
                param.name.clone(),
                Binding {
                    id: binding_id,
                    kind: BindingKind::Parameter,
                    mutable: false,
                    builtin: false,
                    ref_param: matches!(param_type, Type::Ref(_)),
                    span: param.span,
                    hir_id,
                    global_name: None,
                    ty: None,
                },
            );
            // Store the parameter type
            self.binding_types.insert(binding_id, param_type.clone());
            // 0.0.4 T03 (D2): no borrow may exist inside async code,
            // including an async fn's own `ref` parameters. The resolver
            // rejects nested/embedded refs before typeck, so a parameter
            // can only carry a top-level `ref T`.
            if self.in_async_context() && matches!(&param.ty, ast::Type::Ref(_)) {
                self.reported_ref_ids.insert(binding_id);
                self.add_error(TypeckErrorKind::RefInAsync, param.span);
            }
            // 0.0.5 T04 (D4): a pointer parameter of an async fn would be
            // captured into the task's frame; the referent may not survive
            // the scheduler's frame relocation.
            self.check_ptr_in_async(&param_type, Some(binding_id), param.span);
            // 0.0.4 T07: a channel handle cannot sit behind a `ref` — its
            // `send`/`recv` park the running task and resume it later, which
            // would carry the borrowed handle across a suspension. Without
            // this check the handle would flow into the T07a member rewrite
            // only to fail there with a misleading `ChannelMemberNotFound`.
            if let ast::Type::Ref(inner) = &param.ty
                && matches!(inner.as_ref(), ast::Type::Channel(_))
            {
                self.add_error(TypeckErrorKind::ChannelNotBorrowable, param.span);
            }
            typed_params.push(TypedParamHir {
                name: param.name.clone(),
                ty: param_type,
                binding_id,
                hir_id,
                span: param.span,
            });
        }

        // Return type: `None` means the function has no annotation (unit).
        let ret_ty: Option<Type> = func
            .ret_type
            .as_ref()
            .map(|t| self.convert_type(t, func.span));
        if has_scheme {
            self.enums.param_scope.clear();
        }

        // The declared return type drives both the `expected` thread into the
        // body (Ok/Err constructors) and the `?` legality check, which needs
        // it even in positions `expected` cannot reach.
        // 0.0.5 T04 (D4): an async fn whose result carries a pointer crosses
        // the await boundary — the caller receives a ptr whose referent lived
        // in (or was promoted from) the coroutine frame.
        if let Some(ret) = &ret_ty {
            self.check_ptr_in_async(ret, None, func.span);
        }
        self.fn_ret_stack.push(ret_ty.clone());
        // 0.0.9 T03 (D4): a function boundary (nested `func` / `async func`
        // declaration included) blocks the enclosing loop context — the
        // body starts with no loop open, so a `break` binds only to loops
        // of the function it lexically belongs to.
        let body_result = self.with_loop_depth(0, |s| {
            // The scheme scope stays installed around the body: every
            // `Param(i)` the body's type positions produce is a
            // substitution source for G-T11's monomorphization pass, and a
            // bare `T` in a body annotation resolves against the same
            // declaration order (D5).
            if !scheme_scope.is_empty() {
                s.enums.param_scope = scheme_scope.clone();
            }
            let r = s.typeck_func_body(&func.body, ret_ty.as_ref());
            // Single-setter discipline: the scope is cleared before the
            // result propagates, so a later declaration's conversion never
            // sees a stale scope.
            s.enums.param_scope.clear();
            r
        });
        self.fn_ret_stack.pop();
        // Pop before `?`: errors are collected, so a leaked flag would
        // misclassify every later function.
        self.fn_async_stack.pop();
        self.fn_unsafe_stack.pop();
        self.fn_trusted_stack.pop();
        let typed_body = body_result?;

        // Exit function scope
        self.scopes.exit_scope();
        // Restore the enclosing function's type-param context.
        self.current_type_param_names = prev_tp_names;
        self.current_type_param_bounds = prev_tp_bounds;

        Ok(TypedFuncDeclHir {
            name: func.name,
            type_params: scheme_scope,
            params: typed_params,
            ret_type: ret_ty,
            body: typed_body,
            hir_id: func.hir_id,
            span: func.span,
            is_async: func.is_async,
        })
    }

    /// Type check a function body against the declared return type.
    fn typeck_func_body(
        &mut self,
        body: &FuncBodyHir,
        ret_ty: Option<&Type>,
    ) -> Result<TypedFuncBodyHir, ()> {
        match body {
            FuncBodyHir::SingleExpr(expr) => {
                let typed_expr = self.typeck_expr((**expr).clone(), ret_ty)?;
                // Check return type: an omitted annotation means `unit`.
                let expected_ret = ret_ty.cloned().unwrap_or(Type::Unit);
                // `ref T` is a distinct type (PLAN §3.3.3): a borrow does not
                // flow out as `T` — the value must be `clone`d explicitly.
                if let Err(e) = unify(&expected_ret, &typed_expr.ty(), typed_expr.span()) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
                Ok(TypedFuncBodyHir::SingleExpr(Box::new(typed_expr)))
            }
            FuncBodyHir::Block(block) => {
                let typed_block = self.typeck_block(block, ret_ty)?;
                // Check return type: an omitted annotation means `unit`.
                let expected_ret = ret_ty.cloned().unwrap_or(Type::Unit);
                if let Err(e) = unify(&expected_ret, &typed_block.ty, typed_block.span) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
                Ok(TypedFuncBodyHir::Block(typed_block))
            }
        }
    }

    /// Type check a variable binding.
    fn typeck_var_binding(&mut self, var: VarBindingHir) -> Result<TypedVarBindingHir, ()> {
        let typed_ty = var.ty.as_ref().map(|t| self.convert_type(t, var.span));
        // Annotated bindings pass their type down so `Ok`/`Err` in the
        // initializer can infer (D6, path 2 of the expected thread).
        let typed_init = self.typeck_expr(*var.init, typed_ty.as_ref())?;
        if let Some(ref annotated_ty) = typed_ty
            && let Err(e) = unify(annotated_ty, &typed_init.ty(), typed_init.span())
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        // Check if this is an assignment (binding_id already in binding_types)
        if let Some(existing_type) = self.binding_types.get(&var.binding_id) {
            // This is an assignment, not a new binding. `ref T` is a
            // distinct type (PLAN §3.3.3): a borrow does not assign to a
            // value binding — write `x = clone s` instead.
            if let Err(e) = unify_assign(existing_type, &typed_init.ty(), typed_init.span()) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            // Keep the existing type
            return Ok(TypedVarBindingHir {
                name: var.name,
                ty: Some(existing_type.clone()),
                init: Box::new(typed_init),
                binding_id: var.binding_id,
                hir_id: var.hir_id,
                span: var.span,
            });
        }

        // New binding: add to scope
        let binding_id = var.binding_id;
        let hir_id = var.hir_id;
        let _ = self.scopes.declare(
            var.name.clone(),
            Binding {
                id: binding_id,
                kind: BindingKind::Variable,
                mutable: true,
                builtin: false,
                ref_param: false,
                span: var.span,
                hir_id,
                global_name: None,
                ty: None,
            },
        );

        // Store the type in our binding_types map
        let var_type = typed_ty.clone().unwrap_or_else(|| typed_init.ty());
        self.binding_types.insert(binding_id, var_type);

        // 0.0.2 U05: a bare owned local on a new binding's RHS must
        // transfer explicitly — `y = move x` / `y = clone x` (PLAN §3.1.3
        // rule 2). Fresh values (literals, call results, ...) are fine.
        self.reject_bare_owned_arg(&typed_init, typed_init.span())?;

        Ok(TypedVarBindingHir {
            name: var.name,
            ty: typed_ty,
            init: Box::new(typed_init),
            binding_id,
            hir_id,
            span: var.span,
        })
    }

    /// Type check a const declaration.
    fn typeck_const_decl(&mut self, c: ConstDeclHir) -> Result<TypedConstDeclHir, ()> {
        let typed_ty = c.ty.as_ref().map(|t| self.convert_type(t, c.span));
        // Same expected thread as `typeck_var_binding` (D6, path 2).
        let typed_init = self.typeck_expr(*c.init, typed_ty.as_ref())?;
        if let Some(ref annotated_ty) = typed_ty
            && let Err(e) = unify(annotated_ty, &typed_init.ty(), typed_init.span())
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        // Add binding to scope. Keep the resolver's binding_id so
        // `TypedConstDeclHir`, body uses, and `lower` slot allocation
        // agree on the same binding.
        let binding_id = c.binding_id;
        let hir_id = c.hir_id;
        let _ = self.scopes.declare(
            c.name.clone(),
            Binding {
                id: binding_id,
                kind: BindingKind::Const,
                mutable: false,
                builtin: false,
                ref_param: false,
                span: c.span,
                hir_id,
                global_name: None,
                ty: None,
            },
        );

        // Store the type in our binding_types map
        let const_type = typed_ty.clone().unwrap_or_else(|| typed_init.ty());
        self.binding_types.insert(binding_id, const_type);

        Ok(TypedConstDeclHir {
            name: c.name,
            ty: typed_ty,
            init: Box::new(typed_init),
            binding_id,
            hir_id,
            span: c.span,
        })
    }

    /// Type check a block.
    ///
    /// `expected` is the context type for the block's tail expression only
    /// (function return type or binding annotation); statements never
    /// inherit it.
    fn typeck_block(
        &mut self,
        block: &BlockHir,
        expected: Option<&Type>,
    ) -> Result<TypedBlockHir, ()> {
        self.scopes.enter_block_scope();

        let mut typed_stmts = Vec::new();
        for stmt in &block.stmts {
            match self.typeck_stmt(stmt) {
                Ok(s) => typed_stmts.push(s),
                Err(()) => typed_stmts.push(TypedStmtHir::Error),
            }
        }

        let typed_tail = match &block.tail_expr {
            Some(expr) => Some(Box::new(self.typeck_expr((**expr).clone(), expected)?)),
            None => None,
        };

        self.scopes.exit_scope();

        // Block type is the type of the tail expression, or Unit if no tail
        let block_ty = typed_tail
            .as_ref()
            .map(|e| e.ty().clone())
            .unwrap_or(Type::Unit);

        Ok(TypedBlockHir {
            stmts: typed_stmts,
            tail_expr: typed_tail,
            ty: block_ty,
            hir_id: block.hir_id,
            span: block.span,
        })
    }

    /// Type check a statement.
    fn typeck_stmt(&mut self, stmt: &StmtHir) -> Result<TypedStmtHir, ()> {
        match stmt {
            StmtHir::Decl(decl) => Ok(TypedStmtHir::Decl(self.typeck_decl(decl.clone())?)),
            StmtHir::Expr(expr, has_semi) => {
                let typed_expr = self.typeck_stmt_expr((**expr).clone(), None)?;
                // A statement's value is discarded; a `Result` may not be
                // silently dropped (0.0.2's only must-handle rule).
                if let Type::Result(_, _) = typed_expr.ty() {
                    self.add_error(
                        TypeckErrorKind::UnhandledResult {
                            ty: typed_expr.ty(),
                        },
                        typed_expr.span(),
                    );
                    return Err(());
                }
                // 0.0.8 T05 (D10): the anti-typo guard — a discarded
                // partial application is always a bug by construction.
                self.check_discarded_partial(&typed_expr)?;
                // 0.1.0 B-T04 (D15 rule 2): an unobserved map write is an
                // error. `has_semi == false` is the demoted block tail —
                // the one legal map-write statement position.
                self.check_map_write_discarded(&typed_expr, *has_semi)?;
                Ok(TypedStmtHir::Expr(Box::new(typed_expr), *has_semi))
            }
            // 0.0.9 T03 (D4): `break` / `continue` — legal only inside a
            // loop body of the lexically enclosing function.
            StmtHir::Break(span) => self.typeck_break(*span),
            StmtHir::Continue(span) => self.typeck_continue(*span),
            // 0.1.0 board A (A-T08, D11/D33): the destructuring statement's
            // typing. The value is typecked first (its own errors surface
            // before any pattern diagnostic; the compile stays a normal total
            // failure), then each pattern position is unified against the
            // matching tuple element's type. `mode` rides through from the
            // resolver's whole-pattern classification (D11 `Bind` / D33
            // `Assign`) so lower (A-T12) picks fresh slots vs. writes into
            // pre-bound targets without re-deriving it.
            StmtHir::Destructure {
                pattern,
                value,
                mode,
                span,
            } => {
                let typed_value = self.typeck_expr((**value).clone(), None)?;
                // The value's type fixes every element type; on a failed
                // value typeck `typeck_expr` returned `Err` above, so the
                // type here is either a real `Tuple` or a non-tuple the
                // pattern must be diagnosed against.
                let value_ty = typed_value.ty();

                // D11 (the check A-T06's record attributes here):
                // destructuring accepts only irrefutable patterns. A
                // refutable pattern at the statement position is one
                // diagnostic, reported before any element unification so a
                // bad `(Some(a), b) = t;` does not cascade. The decision is
                // purely syntactic, so it runs on the resolver's
                // `PatternHir`.
                if pattern_is_refutable(pattern) {
                    self.reject_refutable_destructure(&value_ty, *span)?;
                }

                // Element unification. A non-tuple value is diagnosed with
                // the shared `PatternTypeMismatch` (the 0.0.6 T05 posture:
                // the pattern name names the shape, the value's type names
                // the mismatch).
                let typed_pattern = if let Type::Tuple(elem_tys) = value_ty.clone() {
                    if elem_tys.len() != pattern_arity(pattern) {
                        self.add_error(
                            TypeckErrorKind::ArityMismatch {
                                expected: elem_tys.len(),
                                found: pattern_arity(pattern),
                            },
                            pattern.span(),
                        );
                        return Err(());
                    }
                    self.typeck_pattern_inner(pattern, &value_ty)?
                } else {
                    self.add_error(
                        TypeckErrorKind::PatternTypeMismatch {
                            pattern: "tuple",
                            found: value_ty.clone(),
                        },
                        pattern.span(),
                    );
                    return Err(());
                };

                // The second refutability layer (A-T10 review): a bare
                // zero-payload variant position reclassified against the
                // scrutinee (`None` on a `Maybe` value) is a variant test,
                // not a binding — see `pattern_is_refutable`'s bare-variant
                // note. One diagnostic, the same kind as the syntactic
                // layer.
                if typed_pattern_has_variant_position(&typed_pattern) {
                    self.reject_refutable_destructure(&value_ty, *span)?;
                }

                Ok(TypedStmtHir::Destructure {
                    pattern: Box::new(typed_pattern),
                    value: Box::new(typed_value),
                    mode: *mode,
                    span: *span,
                })
            }
            StmtHir::Error => Ok(TypedStmtHir::Error),
        }
    }

    /// The position rule shared by `typeck_break` / `typeck_continue`
    /// (0.0.9 T03, D4): both are unit-valued control-flow statements with
    /// no type of their own, legal only while a loop body of the *lexically
    /// enclosing function* is open (`loop_depth > 0`). A `choose` arm and a
    /// nested function declaration reset the depth for their extent, so the
    /// same non-zero test rejects every boundary crossing (top level, plain
    /// function body, `choose` arm, nested function inside a loop) — one
    /// rule, all four positions.
    fn check_loop_jump_position(
        &mut self,
        outside_error: TypeckErrorKind,
        span: Span,
    ) -> Result<(), ()> {
        if self.loop_depth == 0 {
            self.add_error(outside_error, span);
            return Err(());
        }
        Ok(())
    }

    fn typeck_break(&mut self, span: Span) -> Result<TypedStmtHir, ()> {
        self.check_loop_jump_position(TypeckErrorKind::BreakOutsideLoop, span)?;
        Ok(TypedStmtHir::Break(span))
    }

    fn typeck_continue(&mut self, span: Span) -> Result<TypedStmtHir, ()> {
        self.check_loop_jump_position(TypeckErrorKind::ContinueOutsideLoop, span)?;
        Ok(TypedStmtHir::Continue(span))
    }

    /// Run `f` with the loop depth set to `depth`, restoring the previous
    /// depth before the returned `Result` escapes: errors are collected,
    /// so a leaked depth (incremented or cleared) would misclassify every
    /// later site — the same restore-before-`?` discipline as the
    /// `fn_*_stack` pops.
    fn with_loop_depth<T>(
        &mut self,
        depth: usize,
        f: impl FnOnce(&mut Self) -> Result<T, ()>,
    ) -> Result<T, ()> {
        let saved = self.loop_depth;
        self.loop_depth = depth;
        let result = f(self);
        self.loop_depth = saved;
        result
    }

    /// Type check an expression in a **value position**.
    ///
    /// `expected` is a *hint*, not a constraint: it flows only into value
    /// positions where a `Result` constructor can infer from it (function
    /// bodies / branch tails / block tails, annotated binding initializers).
    /// It never replaces the "branches must agree" and operand checks.
    ///
    /// Every value position routes through here, so this is where the
    /// statement-only rule is enforced (0.1.0 B-T03, D15 rule 1): a map
    /// write has no value to consume, so a `MapIndexAssign` returned from
    /// any value position is `MapWriteConsumed`. The two *statement*
    /// positions (a block statement and a top-level item) call
    /// [`Self::typeck_stmt_expr`] instead, which skips the guard; D15 rule
    /// 2 (B-T04) then rejects the non-tail statement shape.
    fn typeck_expr(&mut self, expr: ExprHir, expected: Option<&Type>) -> Result<TypedExprHir, ()> {
        let typed = self.typeck_expr_inner(expr, expected)?;
        self.check_map_write_consumed(&typed)?;
        Ok(typed)
    }

    /// Type check an expression in a **statement position** — the value is
    /// discarded rather than consumed, so the D15 rule-1 guard does not
    /// apply (0.1.0 B-T03). Only [`Self::typeck_stmt`] and
    /// [`Self::typeck_item`] may call this.
    fn typeck_stmt_expr(
        &mut self,
        expr: ExprHir,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        self.typeck_expr_inner(expr, expected)
    }

    /// 0.1.0 B-T03 (D15 rule 1): a map write is statement-only, so its
    /// `unit` value cannot be consumed. The array form is an ordinary
    /// `unit` expression and stays consumable — the divergence is
    /// deliberate (PLAN.md D15).
    fn check_map_write_consumed(&mut self, typed: &TypedExprHir) -> Result<(), ()> {
        if matches!(typed, TypedExprHir::MapIndexAssign { .. }) {
            self.add_error(TypeckErrorKind::MapWriteConsumed, typed.span());
            return Err(());
        }
        Ok(())
    }

    /// 0.1.0 B-T04 (D15 rule 2): an unobserved map write — `m[k] = v;` as
    /// a non-tail statement — is an error. `has_semi == false` is the
    /// demoted block tail (the one legal map-write statement position left
    /// by rules 1 and 2 together); `has_semi == true` is a discarded write.
    fn check_map_write_discarded(
        &mut self,
        typed: &TypedExprHir,
        has_semi: bool,
    ) -> Result<(), ()> {
        if !has_semi {
            return Ok(());
        }
        if matches!(typed, TypedExprHir::MapIndexAssign { .. }) {
            self.add_error(TypeckErrorKind::MapWriteDiscarded, typed.span());
            return Err(());
        }
        Ok(())
    }

    fn typeck_expr_inner(
        &mut self,
        expr: ExprHir,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        match expr {
            ExprHir::Int(n, span) => Ok(TypedExprHir::Int(n, span)),
            ExprHir::Float(f, span) => Ok(TypedExprHir::Float(f, span)),
            ExprHir::Bool(b, span) => Ok(TypedExprHir::Bool(b, span)),
            ExprHir::Str(s, span) => Ok(TypedExprHir::Str(s, span)),
            ExprHir::TupleLit(elems, span) => {
                // 0.1.0 board A (A-T07): the tuple literal's type is the
                // `Type::Tuple` of its element types (D1). Each element is
                // checked in source order and its type recorded; a tuple is
                // a value-carrying container, so each element type is sealed
                // with the `contains_*` storable discipline (the same walk a
                // struct field / array element / box cell apply) — a
                // `channel` / `Future` / `ptr` element makes the tuple a
                // carrier of a non-storable handle. Ownership for the
                // *bindings* a tuple feeds (`t = (…)`; the destructuring
                // `(a, b) = …`) is A-T08; the construction lowering is
                // A-T10 (this arm's real typing is what makes `TupleNew`
                // reachable there).
                let mut telems = Vec::with_capacity(elems.len());
                let mut tys = Vec::with_capacity(elems.len());
                for e in elems {
                    let te = self.typeck_expr(e, None)?;
                    let ty = te.ty();
                    // A tuple is a value-carrying container, so each element
                    // obeys the same `contains_*` storable discipline a struct
                    // field / array element / box cell apply (D6 governs
                    // *deep-copy* at a field read, not the storable seal). A
                    // `channel` / `Future` / `ptr` element would make the
                    // tuple a carrier of a non-storable handle. Errors are
                    // recorded, not returned, so one literal with several bad
                    // elements reports each (the map-literal posture).
                    self.check_payload_storable(&ty, span);
                    tys.push(ty);
                    telems.push(te);
                }
                Ok(TypedExprHir::TupleLit {
                    elems: telems,
                    ty: Type::Tuple(tys),
                    span,
                })
            }
            // 0.0.10 T05 (D5, the stringly-typed conversion rule): each
            // embedded expression must be embeddable as a string. `string`
            // embeds verbatim; `int`/`float`/`bool` are wrapped in the same
            // `as string` `Cast` node (lowered to `ToStr` by codegen). Any
            // other type is `InterpUnsupportedType` with the `${...}` span.
            ExprHir::Interp(parts, span) => {
                let mut typed_parts: Vec<TypedInterpPart> = Vec::with_capacity(parts.len());
                for part in parts {
                    match part {
                        InterpPartHir::Lit(s) => typed_parts.push(TypedInterpPart::Lit(s)),
                        InterpPartHir::Expr(e, part_span) => {
                            let typed = self.typeck_expr(*e, None)?;
                            match typed.ty() {
                                Type::String => {
                                    typed_parts
                                        .push(TypedInterpPart::Expr(Box::new(typed), part_span));
                                }
                                Type::Int | Type::Float | Type::Bool => {
                                    // Wrap in the standard `as string` cast so
                                    // lower emits `ToStr` (0xA5).
                                    typed_parts.push(TypedInterpPart::Expr(
                                        Box::new(TypedExprHir::Cast(Box::new(typed), part_span)),
                                        part_span,
                                    ));
                                }
                                found => {
                                    self.add_error(
                                        TypeckErrorKind::InterpUnsupportedType { found },
                                        part_span,
                                    );
                                    return Err(());
                                }
                            }
                        }
                    }
                }
                Ok(TypedExprHir::Interp(typed_parts, span))
            }

            ExprHir::Ident {
                name,
                binding_id,
                hir_id,
                span,
            } => {
                let ty = self.lookup_type(&name, span)?;
                self.check_ref_in_async(&ty, binding_id, span);
                self.check_ptr_in_async(&ty, Some(binding_id), span);
                // `Access::Copy` is the default; the ownership pass (U05)
                // upgrades bare owned reads to `Clone` and implicit
                // tail-position transfers to `Move`.
                Ok(TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty,
                    access: Access::Copy,
                    hir_id,
                    span,
                })
            }

            ExprHir::Assign {
                name,
                binding_id,
                rhs,
                hir_id,
                span,
            } => {
                // 0.0.4 T03 (D5): async code may read globals but not write
                // them. Inside a function, a bare `g = v` is a local binding
                // (never this node); the reachable global write here is the
                // module-qualified form `m.g = v`, whose name is the mangled
                // dotted path.
                if self.in_async_context()
                    && (self.global_ids.contains(&binding_id)
                        || (name.contains('.') && self.global_types.contains_key(&name)))
                {
                    self.add_error(
                        TypeckErrorKind::AsyncGlobalWrite { name: name.clone() },
                        span,
                    );
                    return Err(());
                }
                let typed_rhs = self.typeck_expr(*rhs, None)?;
                let var_type = match self.lookup_type(&name, span) {
                    Ok(ty) => ty,
                    Err(()) => match self.global_types.get(&name) {
                        Some(ty) => ty.clone(),
                        None => return Err(()),
                    },
                };

                if let Err(e) = unify_assign(&var_type, &typed_rhs.ty(), typed_rhs.span()) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }

                // 0.0.2 U05: a bare owned local value in binding/assignment
                // RHS position must transfer ownership explicitly.
                self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;

                Ok(TypedExprHir::Assign {
                    name,
                    binding_id,
                    rhs: Box::new(typed_rhs),
                    ty: Type::Unit,
                    hir_id,
                    span,
                })
            }

            ExprHir::If(if_expr) => self.typeck_if_expr(if_expr, expected),
            ExprHir::While(while_expr) => self.typeck_while_expr(while_expr),
            ExprHir::For(for_expr) => self.typeck_for_expr(for_expr),
            ExprHir::Choose(choose_expr) => self.typeck_choose_expr(choose_expr, expected),

            ExprHir::Or(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "or", Type::Bool),
            ExprHir::And(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "and", Type::Bool),
            ExprHir::Eq(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "==", Type::Bool),
            ExprHir::Ne(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "!=", Type::Bool),
            ExprHir::Lt(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "<", Type::Bool),
            ExprHir::Gt(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, ">", Type::Bool),
            ExprHir::Le(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, "<=", Type::Bool),
            ExprHir::Ge(lhs, rhs) => self.typeck_binary_op(*lhs, *rhs, ">=", Type::Bool),
            ExprHir::Add(lhs, rhs) => self.typeck_arith_op(*lhs, *rhs, "+"),
            ExprHir::Sub(lhs, rhs) => self.typeck_arith_op(*lhs, *rhs, "-"),
            ExprHir::Mul(lhs, rhs) => self.typeck_arith_op(*lhs, *rhs, "*"),
            ExprHir::Div(lhs, rhs) => self.typeck_arith_op(*lhs, *rhs, "/"),
            ExprHir::Mod(lhs, rhs) => self.typeck_arith_op(*lhs, *rhs, "%"),

            ExprHir::Not(expr) => {
                let typed_expr = self.typeck_expr(*expr, None)?;
                if !matches!(typed_expr.ty(), Type::Bool) {
                    self.add_error(
                        TypeckErrorKind::InvalidOperand {
                            op: "!".to_string(),
                            ty: typed_expr.ty().clone(),
                        },
                        typed_expr.span(),
                    );
                    return Err(());
                }
                Ok(TypedExprHir::Not(Box::new(typed_expr)))
            }

            ExprHir::Neg(expr) => {
                let typed_expr = self.typeck_expr(*expr, None)?;
                match typed_expr.ty() {
                    Type::Int | Type::Float => Ok(TypedExprHir::Neg(Box::new(typed_expr))),
                    _ => {
                        self.add_error(
                            TypeckErrorKind::InvalidOperand {
                                op: "-".to_string(),
                                ty: typed_expr.ty().clone(),
                            },
                            typed_expr.span(),
                        );
                        Err(())
                    }
                }
            }

            ExprHir::Call(func, args) => self.typeck_call(*func, args, expected),
            // 0.0.6 T03: the resolver now produces enum constructor
            // references; constructor *typing* (T04) maps them to the
            // registered enum table. Until T04 lands, report the missing
            // feature clearly instead of silently mis-typing.
            // 0.0.6 T04 (D3): a zero-payload variant in value position
            // (`Point`, `Shape.Point`). A payload variant reaching this arm
            // without call parentheses is an arity error — the payload form
            // must be constructed through `typeck_call`.
            ExprHir::EnumCtor {
                enum_name,
                variant_name,
                span,
                ..
            } => self.typeck_enum_ctor_value(enum_name, variant_name, span, expected),
            ExprHir::Index(arr, idx, span) => self.typeck_index(*arr, *idx, span),
            // 0.1.1 G-T06: GenericArgs is opaque to typeck until G-T07
            // monomorphization lands; for now it is treated as a value
            // whose type is the base expression's type.
            ExprHir::GenericArgs(g) => self.typeck_generic_args(g.clone()),
            ExprHir::ArrayLit(elems, span) => self.typeck_array_lit(elems, expected, span),
            // 0.0.11 T03 (D1/D5/D6): the `map { k -> v, … }` literal type-checks
            // like an array literal — the first key/value fix the map's key
            // and value types, later entries must match, an empty literal
            // needs an annotation (the array-empty rule), and the D5 key
            // whitelist plus the D6 value discipline apply at construction.
            ExprHir::MapLit(pairs, span) => self.typeck_map_lit(pairs, expected, span),
            // 0.1.0 board D, D-T05: `select { when ch { … } [otherwise { … }] }`
            // — each arm condition must be a bare channel identifier, each
            // arm body (including `otherwise`) is a `unit` statement block,
            // and the select expression yields the `int` tag (D29/D36 §3).
            ExprHir::Select(select_expr) => self.typeck_select_expr(select_expr),
            // 0.0.2 U05: ownership expressions — validated here; the
            // flow-sensitive move analysis runs afterwards in
            // `ownership.rs` over the produced TypedHir.
            ExprHir::Move(inner, span) => self.typeck_move(*inner, span),
            ExprHir::Clone(inner, span) => self.typeck_clone(*inner, span),
            ExprHir::Box(inner, span) => self.typeck_box(*inner, span),
            ExprHir::Deref(inner, span) => self.typeck_deref(*inner, span),
            // 0.0.5 T02 (D2): `addr <place>` — unsafe op; the place shape
            // and the referent's mutability were validated by the resolver.
            ExprHir::Addr {
                place,
                hir_id,
                span,
            } => self.typeck_addr(*place, hir_id, span),
            // 0.0.5 T02: `deref_ptr p` — read through a `ptr<T>`.
            ExprHir::DerefPtr(inner, span) => self.typeck_deref_ptr(*inner, span),
            // 0.0.2 U13: `as` cast — whitelist: only scalar (int/float/bool) → string.
            ExprHir::Cast(inner, ty, span) => self.typeck_cast(*inner, ty, span),
            // 0.0.2 U04: `?` Result propagation.
            ExprHir::Question(operand, span) => self.typeck_question(*operand, span),
            // 0.0.4 F2/F3: `e await` — drive a `Future<T>` to completion.
            ExprHir::Await(operand, span) => self.typeck_await(*operand, span),
            ExprHir::AssignDeref {
                name,
                binding_id,
                rhs,
                hir_id,
                span,
            } => self.typeck_assign_deref(name, binding_id, *rhs, hir_id, span),
            // 0.0.5 T02: `deref_ptr p = v` — write through a `ptr<T>`.
            ExprHir::AssignDerefPtr {
                name,
                binding_id,
                rhs,
                hir_id,
                span,
            } => self.typeck_assign_deref_ptr(name, binding_id, *rhs, hir_id, span),
            ExprHir::AssignField {
                obj_name,
                obj_binding_id,
                field,
                rhs,
                hir_id,
                span,
            } => self.typeck_assign_field(
                FieldPlace {
                    obj_name,
                    binding_id: obj_binding_id,
                    field,
                },
                *rhs,
                hir_id,
                span,
            ),
            ExprHir::AssignIndex {
                name,
                binding_id,
                index,
                rhs,
                hir_id,
                span,
            } => self.typeck_assign_index(name, binding_id, *index, *rhs, hir_id, span),
            ExprHir::AssignIndexNonPlace { receiver, .. } => {
                self.typeck_assign_index_non_place(*receiver)
            }
            ExprHir::StructLit {
                name,
                type_args,
                inits,
                hir_id,
                span,
            } => self.typeck_struct_lit(name, type_args, inits, hir_id, span),
            ExprHir::ChannelNew {
                ty,
                capacity,
                hir_id,
                span,
            } => {
                let ty_hir = self.convert_type(&ty, span);
                self.typeck_channel_new(ty_hir, *capacity, hir_id, span)
            }
            ExprHir::Field(obj, field) => self.typeck_field(*obj, field),
            ExprHir::Block(block) => {
                let typed_block = self.typeck_block(&block, expected)?;
                Ok(TypedExprHir::Block(typed_block))
            }
            ExprHir::Closure {
                params,
                captures,
                body,
                span,
            } => self.typeck_closure(params, captures, *body, span, expected),
        }
    }

    /// 0.1.3 C-T03: a callee's expected parameter type is a closure-typing
    /// hint only when it names a function type; any other expected type
    /// keeps the pre-existing argument-typing behavior.
    fn closure_param_hint(ty: &Type) -> Option<&Type> {
        matches!(ty, Type::Func(..)).then_some(ty)
    }

    /// Assemble the closure-typing hint for the argument at call position
    /// `i` (0.1.3 C-T03). A schematic parameter still carrying a
    /// placeholder cannot name concrete parameter types yet (instantiation
    /// happens after argument typing), so only placeholder-free `Func`
    /// parameters flow in.
    fn call_argument_closure_hint<'a>(
        scheme: Option<&'a FuncScheme>,
        param: Option<&'a Type>,
        i: usize,
    ) -> Option<&'a Type> {
        let candidate = match scheme {
            Some(s) => s
                .params
                .get(i)
                .filter(|p| !crate::typeck::mono::contains_placeholder(p)),
            None => param,
        };
        candidate.and_then(Self::closure_param_hint)
    }

    /// Type check a closure expression `|params| body` (0.1.3 C-T03, D2).
    ///
    /// *Parameter types* come from the annotation when present, otherwise
    /// from an expected `Func` type (the enclosing binding annotation, a
    /// function return type, a struct field, or a function-call argument).
    /// An unannotated parameter with no expected function type is
    /// [`TypeckErrorKind::ClosureParamTypeUnknown`].
    ///
    /// *Capture verdicts* are recomputed against the concrete binding type
    /// (`Type::is_copy`): a Copy free variable is snapshotted, an owned one
    /// is captured by move. The resolver's tentative classification is not
    /// consulted — it only saw annotations, while typeck knows the inferred
    /// types. The frozen/move-capture ownership checks run in the ownership
    /// pass (`ownership.rs`) on the typed node.
    ///
    /// *The body* is typed with the expected return type as a hint; the
    /// closure's type is `Func(param_tys, body_ty)` and the caller's
    /// unification checks the expected return type.
    fn typeck_closure(
        &mut self,
        params: Vec<ClosureParamHir>,
        captures: Vec<Capture>,
        body: ExprHir,
        span: Span,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let expected_func: Option<(Vec<Type>, Type)> = match expected {
            Some(Type::Func(ps, ret)) => Some((ps.clone(), (**ret).clone())),
            _ => None,
        };

        // Parameter types: annotation first, then the expected signature
        // (only when the arity matches — otherwise the closure's own arity
        // is what is wrong, and the ordinary call/binding unification
        // reports the mismatch once every parameter is typed).
        let mut param_types: Vec<Type> = Vec::with_capacity(params.len());
        for (i, p) in params.iter().enumerate() {
            let ty = match &p.ty {
                Some(ann) => self.convert_type(ann, p.span),
                None if expected_func
                    .as_ref()
                    .is_some_and(|(ps, _)| ps.len() == params.len()) =>
                {
                    match expected_func.as_ref().and_then(|(ps, _)| ps.get(i)) {
                        Some(ty) => ty.clone(),
                        // The arity check above makes this unreachable; keep
                        // the diagnostic total instead of panicking.
                        None => {
                            self.add_error(
                                TypeckErrorKind::ClosureParamTypeUnknown {
                                    param: p.name.clone(),
                                },
                                p.span,
                            );
                            return Err(());
                        }
                    }
                }
                None => {
                    // 0.1.3 C-T03 (spec (c)): when an expected function type
                    // exists but its arity differs from the closure's, the
                    // real problem is the arity mismatch, not an unknown
                    // parameter type. Report that instead of a misleading
                    // `ClosureParamTypeUnknown`.
                    if let Some((ps, _)) = expected_func.as_ref()
                        && ps.len() != params.len()
                    {
                        self.add_error(
                            TypeckErrorKind::ArityMismatch {
                                expected: ps.len(),
                                found: params.len(),
                            },
                            p.span,
                        );
                        return Err(());
                    }
                    self.add_error(
                        TypeckErrorKind::ClosureParamTypeUnknown {
                            param: p.name.clone(),
                        },
                        p.span,
                    );
                    return Err(());
                }
            };
            param_types.push(ty);
        }

        // Capture types and concrete copy/move verdicts.
        let mut typed_captures: Vec<TypedCaptureHir> = Vec::with_capacity(captures.len());
        for cap in captures {
            let ty = match self.binding_types.get(&cap.binding_id) {
                Some(ty) => ty.clone(),
                None => self.lookup_type(&cap.name, span)?,
            };
            // A closure body can call a generic function by name (e.g.
            // `fold(xs, f, acc)`). The resolver lists that name as a
            // function-name capture, but `lookup_type` returns the generic
            // scheme with `Param` placeholders. Such names are resolved by
            // name at each call site and never stored in the closure env, so
            // skip them rather than leaking scheme placeholders into consumed
            // TypedHir (D5 invariant). Local/global bindings whose type
            // mentions a type parameter are real captures and must be kept
            // for monomorphization to substitute their type.
            if !self.binding_types.contains_key(&cap.binding_id)
                && self.func_schemes.contains_key(&cap.name)
            {
                continue;
            }
            // Owned globals are read as deep copies and can never be moved
            // out (the 0.0.2 D5 posture), so a captured global is a snapshot
            // even when its type is not `Copy`. The resolver's tentative
            // annotation-based flag is not consulted: typeck re-decides the
            // verdict against the concrete inferred type via the shared
            // `TypedCaptureHir::is_copy_capture` rule.
            let is_global = self.global_ids.contains(&cap.binding_id)
                || self.global_types.contains_key(&cap.name);
            let mut cap = TypedCaptureHir {
                name: cap.name,
                binding_id: cap.binding_id,
                ty,
                copy: cap.copy,
            };
            cap.copy = cap.is_copy_capture(is_global);
            typed_captures.push(cap);
        }

        // Enter the closure's parameter scope and bind each resolved
        // parameter to its type under the resolver's binding ID.
        self.scopes.enter_block_scope();
        let mut typed_params: Vec<TypedClosureParamHir> = Vec::with_capacity(params.len());
        for (p, ty) in params.into_iter().zip(param_types.iter()) {
            let _ = self.scopes.declare(
                p.name.clone(),
                Binding {
                    id: p.binding_id,
                    kind: BindingKind::Parameter,
                    mutable: false,
                    builtin: false,
                    ref_param: matches!(ty, Type::Ref(_)),
                    span: p.span,
                    hir_id: p.hir_id,
                    global_name: None,
                    ty: None,
                },
            );
            self.binding_types.insert(p.binding_id, ty.clone());
            typed_params.push(TypedClosureParamHir {
                name: p.name,
                ty: ty.clone(),
                binding_id: p.binding_id,
                hir_id: p.hir_id,
                span: p.span,
            });
        }

        let expected_ret = expected_func.as_ref().map(|(_, r)| r);
        // 0.1.3 C-T04: a closure body is its own function frame (lowered into
        // a synthesized top-level function with empty `loop_edges`), so the
        // enclosing loop context stops at the closure boundary — the same
        // D4 lexical containment rule as a nested `func` declaration. Without
        // this reset a `break` inside a loop-contained closure would pass
        // typeck and reach lower with no enclosing loop to jump to.
        //
        // C-T04 review fix: `?` and unsafe/trusted flags are per-frame too.
        // `lower_question` emits `Terminator::Return` in the synthesized
        // closure, so `?` must check the closure's expected return type
        // (`None` when no `Func` context supplies one, matching an unannotated
        // `func` whose return type is undeclared per D6) rather than borrowing
        // the outer function's return type. Closures likewise do not inherit
        // an enclosing `unsafe`/`trusted` declaration's flags (nested `func`
        // rule, SPEC §14). Pop all three before any early return so an error
        // never leaks a stale frame flag into a later function.
        self.fn_ret_stack.push(expected_ret.cloned());
        self.fn_unsafe_stack.push(false);
        self.fn_trusted_stack.push(false);
        let body_result = self.with_loop_depth(0, |s| s.typeck_expr(body, expected_ret));
        self.fn_ret_stack.pop();
        self.fn_unsafe_stack.pop();
        self.fn_trusted_stack.pop();
        let typed_body = match body_result {
            Ok(b) => b,
            Err(e) => {
                self.scopes.exit_scope();
                return Err(e);
            }
        };
        self.scopes.exit_scope();

        // 0.1.3 C-T03 (spec (a)): when the expected context names a
        // function type, the closure's own return type must match it —
        // unify the body type against the expected return here, so a
        // mismatch is reported at the closure rather than surfacing as a
        // possibly confusing outer diagnostic.
        if let Some((_, expected_ret)) = expected_func.as_ref()
            && let Err(e) =
                Self::unify_arg_ref_aware(expected_ret, &typed_body.ty(), 0, typed_body.span())
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        let func_ty = Type::Func(param_types, Box::new(typed_body.ty()));
        Ok(TypedExprHir::Closure {
            params: typed_params,
            captures: typed_captures,
            body: Box::new(typed_body),
            ty: func_ty,
            span,
        })
    }

    /// Type check an if expression.
    ///
    /// `expected` flows into every branch's tail so `Ok`/`Err` constructors
    /// can infer there (function body context); the condition never sees it.
    fn typeck_if_expr(
        &mut self,
        if_expr: ExprIfHir,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let typed_cond = self.typeck_expr(*if_expr.condition, None)?;

        // Condition must be Bool
        if !matches!(typed_cond.ty(), Type::Bool) {
            self.add_error(
                TypeckErrorKind::ConditionNotBool {
                    found: typed_cond.ty().clone(),
                },
                typed_cond.span(),
            );
            return Err(());
        }

        let typed_then = self.typeck_block(&if_expr.then_branch, expected)?;

        let mut typed_elifs = Vec::new();
        for (cond, block) in &if_expr.elif_branches {
            let typed_cond = self.typeck_expr((**cond).clone(), None)?;
            if !matches!(typed_cond.ty(), Type::Bool) {
                self.add_error(
                    TypeckErrorKind::ConditionNotBool {
                        found: typed_cond.ty().clone(),
                    },
                    typed_cond.span(),
                );
                return Err(());
            }
            let typed_block = self.typeck_block(block, expected)?;
            typed_elifs.push((Box::new(typed_cond), typed_block));
        }

        let typed_else = match &if_expr.else_branch {
            Some(block) => Some(self.typeck_block(block, expected)?),
            None => None,
        };

        // All branches must have the same type
        let branch_type = typed_then.ty.clone();
        for (_, block) in &typed_elifs {
            if let Err(e) = unify(&branch_type, &block.ty, block.span) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
        }
        if let Some(ref else_block) = typed_else
            && let Err(e) = unify(&branch_type, &else_block.ty, else_block.span)
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        Ok(TypedExprHir::If(TypedExprIfHir {
            condition: Box::new(typed_cond),
            then_branch: typed_then,
            elif_branches: typed_elifs,
            else_branch: typed_else,
            ty: branch_type,
            hir_id: if_expr.hir_id,
            span: if_expr.span,
        }))
    }

    /// Type check a while expression.
    fn typeck_while_expr(&mut self, while_expr: ExprWhileHir) -> Result<TypedExprHir, ()> {
        let typed_cond = self.typeck_expr(*while_expr.condition, None)?;

        // Condition must be Bool
        if !matches!(typed_cond.ty(), Type::Bool) {
            self.add_error(
                TypeckErrorKind::ConditionNotBool {
                    found: typed_cond.ty().clone(),
                },
                typed_cond.span(),
            );
            return Err(());
        }

        // The body's value is discarded (while evaluates to unit), so the
        // body never inherits the outer expected type. The body is a loop
        // body (0.0.9 T03, D4): `break` / `continue` are legal within it.
        let typed_body = self.with_loop_depth(self.loop_depth + 1, |s| {
            s.typeck_block(&while_expr.body, None)
        })?;

        Ok(TypedExprHir::While(TypedExprWhileHir {
            condition: Box::new(typed_cond),
            body: typed_body,
            ty: Type::Unit,
            hir_id: while_expr.hir_id,
            span: while_expr.span,
        }))
    }

    /// Type check a `for` expression (0.0.3 V04): `for var in iterable { body }`.
    ///
    /// The iterable is type-checked once in the *enclosing* scope (it must not
    /// see the loop variable). The loop variable is then bound immutable with
    /// the element type (the array's element type, or `int` for a `Range`) in a
    /// fresh loop scope, and the body is type-checked within that scope. The
    /// closed iterable set is `{[T], Range}` (D4); anything else is
    /// `NotIterable`.
    fn typeck_for_expr(&mut self, for_expr: ExprForHir) -> Result<TypedExprHir, ()> {
        let typed_iterable = self.typeck_expr(*for_expr.iterable, None)?;
        let iterable_ty = typed_iterable.ty().clone();

        // Determine the loop-variable (element) type and validate the iterable
        // is in the closed set.
        let elem_ty = match &iterable_ty {
            Type::Array(elem) => {
                // 0.0.4 T08: the desugar's element read is a deep copy, which
                // would fork a suspended Future frame — same rule as `ts[i]`.
                // The check sees through nesting: iterating `[[Future]]`
                // copies whole arrays of frames.
                if elem.contains_future() {
                    self.add_error(TypeckErrorKind::FutureIndexRead, for_expr.span);
                    return Err(());
                }
                (**elem).clone()
            }
            Type::Range => Type::Int,
            other => {
                self.add_error(
                    TypeckErrorKind::NotIterable { got: other.clone() },
                    for_expr.span,
                );
                return Err(());
            }
        };

        // 0.1.0 board A (A-T16, D17): the loop variable is an irrefutable
        // pattern, typed against the iterable's element type — the ident form
        // is the one-position case of the same walk. The two gates are the
        // destructuring statement's (A-T08), applied to the loop head:
        // a refutable pattern is `NonExhaustiveDestructure` (there is no
        // attempt chain to fall out of). `for _ in xs` stays legal: the
        // wildcard is the 0.0.3 "repeat without an element" idiom
        // (`for _ in range(4) { … }`).
        if pattern_is_refutable(&for_expr.binding) {
            self.reject_refutable_destructure(&iterable_ty, for_expr.binding.span())?;
        }

        // Enter a loop scope and bind the pattern's names with their element
        // types. `typeck_block` opens its own nested block scope for the body,
        // so the loop bindings (declared here) are visible to body references
        // through the scope chain. Every loop binding is immutable (0.0.3 D4,
        // the resolver's `PatternSite::LoopBinding`); the per-iteration write
        // is performed by the lowering desugar.
        self.scopes.enter_block_scope();
        let typed_binding = self.typeck_pattern_inner(&for_expr.binding, &elem_ty)?;
        // The second refutability layer (the A-T10 review, reused here): a
        // bare zero-payload variant position reclassified against the element
        // type is a variant test, not a binding.
        if typed_pattern_has_variant_position(&typed_binding) {
            self.reject_refutable_destructure(&iterable_ty, for_expr.binding.span())?;
        }

        // The body is a loop body (0.0.9 T03, D4): `break` / `continue` are
        // legal within it, for both iterable shapes (the array / Range split
        // is a lowering concern, not a typeck one).
        let typed_body = self.with_loop_depth(self.loop_depth + 1, |s| {
            s.typeck_block(&for_expr.body, None)
        })?;
        self.scopes.exit_scope();

        Ok(TypedExprHir::For(TypedExprForHir {
            binding: Box::new(typed_binding),
            iterable: Box::new(typed_iterable),
            elem_ty,
            body: typed_body,
            ty: Type::Unit,
            hir_id: for_expr.hir_id,
            span: for_expr.span,
        }))
    }

    /// Type check a choose expression.
    ///
    /// `expected` flows into each arm body's tail (function body context);
    /// the scrutinee never sees it.
    /// Type-check a `select` expression (0.1.0 board D, D-T05).
    ///
    /// **Arm conditions** must be channel *places* (D36 §3): a bare `Ident`
    /// binding of `channel<T>` type — a local or parameter; channel globals
    /// cannot exist (`ChannelNotStorable`), `const` channel locals work, and
    /// mutability is irrelevant because the handle is read-only. Any other
    /// expression or a non-channel identifier is `SelectNonChannelPlace`.
    ///
    /// **Arm bodies** (including `otherwise`) are statement blocks whose own
    /// value is discarded: each must type as `unit`, otherwise
    /// `SelectArmTypeMismatch` (the select, not the body, produces the tag).
    /// Each arm body is a control-flow boundary like a `choose` arm — loop
    /// depth is cleared so `break`/`continue` cannot cross it. The select
    /// expression itself yields the `int` tag (`0`-based declaration order,
    /// `-1` for `otherwise`, D29/D36 §3).
    fn typeck_select_expr(&mut self, select_expr: ExprSelectHir) -> Result<TypedExprHir, ()> {
        let mut typed_arms = Vec::with_capacity(select_expr.arms.len());
        for arm in select_expr.arms {
            let channel_span = arm.channel.span();
            let is_bare_ident = matches!(arm.channel, ExprHir::Ident { .. });
            let typed_channel = self.typeck_expr(arm.channel, None)?;
            let channel_ty = typed_channel.ty();
            if !is_bare_ident || !matches!(channel_ty, Type::Channel(_)) {
                self.add_error(
                    TypeckErrorKind::SelectNonChannelPlace { found: channel_ty },
                    channel_span,
                );
                return Err(());
            }
            let typed_body = self.typeck_select_block(&arm.body)?;
            typed_arms.push(TypedSelectArmHir {
                channel: typed_channel,
                body: typed_body,
            });
        }
        let typed_otherwise = match &select_expr.otherwise {
            Some(block) => Some(self.typeck_select_block(block)?),
            None => None,
        };
        Ok(TypedExprHir::Select(TypedExprSelectHir {
            arms: typed_arms,
            otherwise: typed_otherwise,
            ty: Type::Int,
            hir_id: select_expr.hir_id,
            span: select_expr.span,
        }))
    }

    /// Type-check one `select` arm body (or the `otherwise` block): a
    /// statement block with no expected type, its own value discarded and
    /// required to be `unit` (D36 §3). The loop depth is cleared for the
    /// block's extent, the `choose` arm-boundary rule (0.0.9 D4); the
    /// restore-before-`?` lives in `with_loop_depth`.
    fn typeck_select_block(&mut self, block: &BlockHir) -> Result<TypedBlockHir, ()> {
        let typed = self.with_loop_depth(0, |s| s.typeck_block(block, None))?;
        if !matches!(typed.ty, Type::Unit) {
            self.add_error(
                TypeckErrorKind::SelectArmTypeMismatch {
                    found: typed.ty.clone(),
                },
                typed.span,
            );
            return Err(());
        }
        Ok(typed)
    }

    fn typeck_choose_expr(
        &mut self,
        choose_expr: ExprChooseHir,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let typed_scrutinee = self.typeck_expr(*choose_expr.scrutinee, None)?;
        let scrutinee_type = typed_scrutinee.ty().clone();
        // 0.0.2 U05 (D7): a `choose` scrutinee is a consuming position —
        // a bare owned local must be written `move x` / `clone x` (the
        // `Err(e)` / `Ok(v)` pattern bindings then receive the value).
        self.reject_bare_owned_arg(&typed_scrutinee, typed_scrutinee.span())?;

        let mut typed_arms = Vec::new();
        for arm in &choose_expr.arms {
            self.scopes.enter_block_scope();

            let typed_pattern = self.typeck_pattern_inner(&arm.pattern, &scrutinee_type)?;

            let typed_guard = match &arm.guard {
                Some(guard) => {
                    let typed_guard = self.typeck_expr((**guard).clone(), None)?;
                    if !matches!(typed_guard.ty(), Type::Bool) {
                        self.add_error(
                            TypeckErrorKind::ConditionNotBool {
                                found: typed_guard.ty().clone(),
                            },
                            typed_guard.span(),
                        );
                        return Err(());
                    }
                    Some(Box::new(typed_guard))
                }
                None => None,
            };

            // The arm body is a `choose`-arm boundary (0.0.9 T03, D4):
            // `break` / `continue` may not cross it to reach a loop outside
            // the `choose`, so the loop depth is cleared for the arm's
            // extent; a loop inside the arm re-establishes its own depth.
            let typed_body = self.with_loop_depth(0, |s| s.typeck_block(&arm.body, expected))?;

            self.scopes.exit_scope();

            typed_arms.push(TypedChooseArmHir {
                pattern: typed_pattern,
                guard: typed_guard,
                body: typed_body,
            });
        }

        // Check exhaustiveness
        self.check_exhaustiveness(&scrutinee_type, &typed_arms, choose_expr.span)?;

        // All arms must have the same type
        if let Some(first_arm) = typed_arms.first() {
            let arm_type = first_arm.body.ty.clone();
            for arm in &typed_arms[1..] {
                if let Err(e) = unify(&arm_type, &arm.body.ty, arm.body.span) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
            }

            Ok(TypedExprHir::Choose(TypedExprChooseHir {
                scrutinee: Box::new(typed_scrutinee),
                arms: typed_arms,
                ty: arm_type,
                hir_id: choose_expr.hir_id,
                span: choose_expr.span,
            }))
        } else {
            // Empty `choose` always fails the exhaustiveness check above,
            // so this branch is unreachable in the current flow.
            unreachable!("exhaustiveness check rejects an empty choose")
        }
    }

    /// Type check a pattern (arm-level entry).
    fn typeck_pattern_inner(
        &mut self,
        pattern: &PatternHir,
        scrutinee_type: &Type,
    ) -> Result<TypedPatternHir, ()> {
        match pattern {
            PatternHir::Literal(expr) => {
                let typed_expr = self.typeck_expr((**expr).clone(), None)?;
                if let Err(e) = unify(scrutinee_type, &typed_expr.ty(), typed_expr.span()) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
                Ok(TypedPatternHir::Literal(Box::new(typed_expr)))
            }
            PatternHir::Ident {
                name,
                binding_id: pat_binding_id,
                hir_id: pat_hir_id,
                span,
            } => {
                // 0.0.6 T05 (D3): a bare identifier on an enum scrutinee is
                // a zero-payload variant pattern — *unless* a local binding
                // of the same name is in scope, which shadows the variant
                // (the same precedence `resolve_ident` applies on the value
                // side). Shadowing wins over the variant match.
                let shadowed = self.scopes.get(name).is_some();
                // Both enum forms take the same rule (0.0.6 T05 / 0.0.7 T04):
                // a fully applied scrutinee behaves like the bare one here,
                // because a zero-payload variant has no payload to bind and
                // the declaration is what identifies the variant.
                if !shadowed
                    && let Some(info) = scrutinee_type.as_enum()
                    && let Some(idx) = self.enum_variant_index(info.id, name)
                {
                    return Ok(TypedPatternHir::EnumVariant {
                        enum_id: info.id,
                        variant_index: idx as u32,
                        name: name.clone(),
                        span: *span,
                    });
                }
                // Pattern binding: new variable with scrutinee type.
                // Keep the resolver's binding_id for consistency with
                // guard/body identifier uses and `lower`.
                let new_binding_id = *pat_binding_id;
                let new_hir_id = *pat_hir_id;
                let _ = self.scopes.declare(
                    name.clone(),
                    Binding {
                        id: new_binding_id,
                        kind: BindingKind::Variable,
                        mutable: true,
                        builtin: false,
                        ref_param: false,
                        span: *span,
                        hir_id: new_hir_id,
                        global_name: None,
                        ty: None,
                    },
                );
                // Record the pattern binding's type so `lookup_type` finds it.
                self.binding_types
                    .insert(new_binding_id, scrutinee_type.clone());
                Ok(TypedPatternHir::Ident {
                    name: name.clone(),
                    binding_id: new_binding_id,
                    ty: scrutinee_type.clone(),
                    hir_id: new_hir_id,
                    span: *span,
                })
            }
            PatternHir::ResultCtor {
                ctor,
                payload,
                hir_id: pat_hir_id,
                span,
            } => {
                let ctor_name = match ctor {
                    ast::ResultCtor::Ok => "Ok",
                    ast::ResultCtor::Err => "Err",
                };
                let payload_ty = match (ctor, as_result_type(scrutinee_type)) {
                    (ast::ResultCtor::Ok, Some((t, _))) => t.clone(),
                    (ast::ResultCtor::Err, Some((_, e))) => e.clone(),
                    (_, None) => {
                        self.add_error(
                            TypeckErrorKind::PatternTypeMismatch {
                                pattern: ctor_name,
                                found: scrutinee_type.clone(),
                            },
                            *span,
                        );
                        return Err(());
                    }
                };
                // T02/T05: recurse into payload pattern. T02 keeps legacy
                // single-binding semantics for `Ident` payloads.
                let typed_payload = self.typeck_pattern_inner(payload, &payload_ty)?;
                Ok(TypedPatternHir::ResultCtor {
                    ctor: *ctor,
                    payload: Box::new(typed_payload),
                    hir_id: *pat_hir_id,
                    span: *span,
                })
            }
            PatternHir::Enum {
                name,
                payloads,
                hir_id: pat_hir_id,
                span,
            } => {
                let mismatch = |tc: &mut Self| {
                    tc.add_error(
                        TypeckErrorKind::EnumPatternMismatch {
                            variant: name.clone(),
                            found: scrutinee_type.clone(),
                        },
                        *span,
                    );
                };
                // 0.0.7 T04: either enum form carries the same `EnumId`; the
                // declaration-level info is what the arm needs. Whether the
                // scrutinee is applied is a separate question, answered by
                // `scrutinee_args` below (an applied scrutinee substitutes
                // its use-site arguments into the payload skeleton first —
                // `Some(x)` on an `Option<int>` binds `x: int`, not the
                // `Param(0)` placeholder).
                let Some(info) = scrutinee_type.as_enum().cloned() else {
                    mismatch(self);
                    return Err(());
                };
                let Some(variant_index) = self.enum_variant_index(info.id, name) else {
                    mismatch(self);
                    return Err(());
                };
                // Borrow, don't clone (§9): the args slice only feeds
                // `substitute_params`, which takes `&[Type]`.
                let scrutinee_args: &[Type] = match scrutinee_type {
                    Type::App(_, args) => args,
                    _ => &[],
                };
                let decl_payloads: Vec<Type> = self.enums.entries[info.id.0 as usize].variants
                    [variant_index]
                    .payload_types
                    .iter()
                    .map(|p| substitute_params(p, scrutinee_args))
                    .collect();
                // 0.0.7 T05 (D4): the pattern must name exactly as many
                // sub-patterns as the variant declares payloads — the 0.0.6
                // "first payload only" leniency is lifted. Zero-payload
                // variants match bare (`Point`, no parentheses).
                if payloads.len() != decl_payloads.len() {
                    self.add_error(
                        TypeckErrorKind::ArityMismatchInPattern {
                            variant: name.clone(),
                            expected: decl_payloads.len(),
                            found: payloads.len(),
                        },
                        *span,
                    );
                    return Err(());
                }
                let mut typed_payloads = Vec::with_capacity(payloads.len());
                for (i, p) in payloads.iter().enumerate() {
                    let pty = decl_payloads[i].clone();
                    typed_payloads.push(self.typeck_pattern_inner(p, &pty)?);
                }
                Ok(TypedPatternHir::Enum {
                    enum_id: info.id,
                    variant_index: variant_index as u32,
                    name: name.clone(),
                    payloads: typed_payloads,
                    hir_id: *pat_hir_id,
                    span: *span,
                })
            }
            PatternHir::Or(alts, span) => {
                // 0.0.7 T05 (D6): every alternative is typechecked so its
                // inner bindings land in the arm scope, then the
                // alternatives must bind the same set of names with the
                // same types (`OrPatternBindingMismatch` otherwise). Types
                // are fully concrete here (each alternative was checked
                // against the scrutinee), so equality suffices.
                let mut typed_alts = Vec::with_capacity(alts.len());
                for alt in alts {
                    typed_alts.push(self.typeck_pattern_inner(alt, scrutinee_type)?);
                }
                if !typed_alts.is_empty() {
                    let first = collect_pattern_bindings(&typed_alts[0]);
                    for alt in typed_alts.iter() {
                        let other = collect_pattern_bindings(alt);
                        for (name, ty) in &first {
                            match other.iter().find(|(n, _)| n == name) {
                                Some((_, other_ty)) if other_ty == ty => {}
                                Some((_, other_ty)) => {
                                    self.add_error(
                                        TypeckErrorKind::OrPatternBindingMismatch {
                                            name: name.clone(),
                                            first_type: Box::new(ty.clone()),
                                            second_type: Box::new(other_ty.clone()),
                                            span: alt.span(),
                                        },
                                        alt.span(),
                                    );
                                }
                                // Bound by the first alternative but not this
                                // one: report with `unit` as the missing
                                // side's type (D6 rule is "same names").
                                None => {
                                    self.add_error(
                                        TypeckErrorKind::OrPatternBindingMismatch {
                                            name: name.clone(),
                                            first_type: Box::new(ty.clone()),
                                            second_type: Box::new(Type::Unit),
                                            span: alt.span(),
                                        },
                                        alt.span(),
                                    );
                                }
                            }
                        }
                        for (name, other_ty) in &other {
                            if !first.iter().any(|(n, _)| n == name) {
                                self.add_error(
                                    TypeckErrorKind::OrPatternBindingMismatch {
                                        name: name.clone(),
                                        first_type: Box::new(Type::Unit),
                                        second_type: Box::new(other_ty.clone()),
                                        span: alt.span(),
                                    },
                                    alt.span(),
                                );
                            }
                        }
                    }
                }
                // D6 (as-built): the first alternative to bind a name wins the
                // `BindingId` (resolver comment above) — unify the later
                // alternatives onto it so lowering stores one slot per name.
                if !typed_alts.is_empty() {
                    let mut first_ids: Vec<(String, BindingId)> = Vec::new();
                    for_each_binding_mut(&mut typed_alts[0], &mut |name, id| {
                        first_ids.push((name.to_string(), *id));
                    });
                    for alt in typed_alts.iter_mut().skip(1) {
                        for_each_binding_mut(alt, &mut |name, id| {
                            if let Some((_, first_id)) = first_ids.iter().find(|(n, _)| n == name) {
                                *id = *first_id;
                            }
                        });
                    }
                }
                Ok(TypedPatternHir::Or(typed_alts, *span))
            }
            PatternHir::TypeGuard {
                pattern,
                ty: ascribed,
                ..
            } => {
                // 0.0.7 T05 (D7): the ascription must name the scrutinee's
                // type exactly (no supertypes exist in 0.0.7); bindings
                // inside the pattern keep the types they already carry —
                // the guard ascribes to the overall match, and is a
                // compile-time fact with no runtime test.
                let typed_inner = self.typeck_pattern_inner(pattern.as_ref(), scrutinee_type)?;
                let guard_span = pattern.as_ref().span();
                let ty = self.convert_type(ascribed, guard_span);
                if let Err(e) = unify(scrutinee_type, &ty, guard_span) {
                    self.add_error(
                        TypeckErrorKind::PatternTypeMismatch {
                            pattern: "type-guard",
                            found: ty,
                        },
                        e.span,
                    );
                    return Err(());
                }
                Ok(TypedPatternHir::TypeGuard {
                    pattern: Box::new(typed_inner),
                    ty,
                    span: guard_span,
                })
            }
            PatternHir::Tuple(elems, span) => {
                // 0.1.0 board A (A-T08): the tuple pattern's element patterns
                // typecheck against the tuple's element types. Tuple
                // arity is part of the type, so an arity mismatch is the
                // `ArityMismatch` diagnostic (D11 — the tuple pattern spells
                // out one position per element). A non-tuple scrutinee is
                // diagnosed with the shared `PatternTypeMismatch` (the
                // 0.0.6 T05 posture). The construction opcodes are A-T10,
                // per-position lowering A-T12.
                let Type::Tuple(elem_tys) = scrutinee_type else {
                    self.add_error(
                        TypeckErrorKind::PatternTypeMismatch {
                            pattern: "tuple",
                            found: scrutinee_type.clone(),
                        },
                        *span,
                    );
                    return Err(());
                };
                if elems.len() != elem_tys.len() {
                    self.add_error(
                        TypeckErrorKind::ArityMismatch {
                            expected: elem_tys.len(),
                            found: elems.len(),
                        },
                        *span,
                    );
                    return Err(());
                }
                let mut typed_elems = Vec::with_capacity(elems.len());
                for (i, e) in elems.iter().enumerate() {
                    typed_elems.push(self.typeck_pattern_inner(e, &elem_tys[i])?);
                }
                Ok(TypedPatternHir::Tuple(typed_elems, *span))
            }
            PatternHir::Error => Ok(TypedPatternHir::Error),
        }
    }

    /// The index of variant `name` within enum `id`, or `None` if the enum
    /// does not declare it (0.0.6 T05).
    fn enum_variant_index(&self, id: EnumId, name: &str) -> Option<usize> {
        self.enums.entries[id.0 as usize]
            .variants
            .iter()
            .position(|v| v.name == name)
    }

    /// Check choose exhaustiveness.
    fn check_exhaustiveness(
        &mut self,
        scrutinee_type: &Type,
        arms: &[TypedChooseArmHir],
        span: Span,
    ) -> Result<(), ()> {
        // Only guard-free arms count toward exhaustiveness: an arm with a
        // guard may not actually fire, so it cannot cover its pattern.
        let count = |pred: &dyn Fn(&TypedChooseArmHir) -> bool| {
            arms.iter().any(|arm| arm.guard.is_none() && pred(arm))
        };

        // Check for otherwise (parsed as wildcard pattern `_`)
        let has_otherwise = arms
            .iter()
            .any(|arm| arm.guard.is_none() && arm.pattern.is_wildcard());

        if has_otherwise {
            return Ok(());
        }

        // Bool is the only scrutinee type whose values we can enumerate,
        // so it needs explicit `true` and `false` arms.
        if matches!(scrutinee_type, Type::Bool) {
            let has_true = count(
                &|arm| matches!(&arm.pattern, TypedPatternHir::Literal(expr) if matches!(**expr, TypedExprHir::Bool(true, _))),
            );
            let has_false = count(
                &|arm| matches!(&arm.pattern, TypedPatternHir::Literal(expr) if matches!(**expr, TypedExprHir::Bool(false, _))),
            );

            if !has_true || !has_false {
                let mut missing = Vec::new();
                if !has_true {
                    missing.push("true".to_string());
                }
                if !has_false {
                    missing.push("false".to_string());
                }
                self.add_error(
                    TypeckErrorKind::ChooseNotExhaustive {
                        scrutinee_type: scrutinee_type.clone(),
                        missing_patterns: missing,
                    },
                    span,
                );
                return Err(());
            }
            return Ok(());
        }

        // 0.0.6 T05 (D3) / 0.0.7 T06 (F7, payload-aware): an enum scrutinee
        // is exhaustive when every declared variant is covered by a
        // guard-free arm whose payload sub-patterns are themselves total —
        // `when Pair(1, x)` alone does not cover `Pair`, because a
        // `Pair(2, _)` value would otherwise fall through to lower's
        // defensive tail at runtime. Zero-payload variants arrive as
        // `EnumVariant`, payload variants as `Enum`; a variant is covered
        // by either form. An or-pattern covers the union of its
        // alternatives (D6).
        if let Some(info) = scrutinee_type.as_enum() {
            let args: &[Type] = match scrutinee_type {
                Type::App(_, args) => args,
                _ => &[],
            };
            let variants = &self.enums.entries[info.id.0 as usize].variants;
            let mut missing: Vec<String> = Vec::new();
            for (idx, variant) in variants.iter().enumerate() {
                // 0.0.7 rule stays: one guard-free arm whose pattern covers
                // the variant (total payloads, or a bare variant reference)
                // suffices. 0.0.9 T01 adds composition: complementary arms of
                // the *same* variant jointly cover it when every payload
                // value tuple is matched by some arm — checked by
                // constructor splitting across the positions
                // (`variant_arms_jointly_total`), never by per-position
                // totality, which would accept `P(Some, None)` +
                // `P(None, Some)` while `P(Some, Some)` falls through. The
                // BUG-2 repro's four `P(Some/None, …)` arms cover
                // `Pair<Option<int>, Option<int>>` although no single arm is
                // individually total. Strictly additive: any program
                // exhaustive under the 0.0.7 rule still is.
                let is_covered =
                    arms.iter().any(|arm| {
                        arm.guard.is_none()
                            && pattern_covers_variant(
                                &self.enums.entries,
                                &arm.pattern,
                                info.id,
                                args,
                                idx,
                            )
                    }) || variant_arms_jointly_total(&self.enums.entries, arms, info.id, args, idx);
                if !is_covered {
                    missing.push(variant.name.clone());
                }
            }
            if !missing.is_empty() {
                self.add_error(
                    TypeckErrorKind::ChooseNotExhaustive {
                        scrutinee_type: scrutinee_type.clone(),
                        missing_patterns: missing,
                    },
                    span,
                );
                return Err(());
            }
            return Ok(());
        }

        // `Result<T, E>`: exhaustive when the guard-free `Ok`-arm payloads
        // jointly cover `T` and the guard-free `Err`-arm payloads jointly
        // cover `E` (0.0.7 T06, payload-aware): `Ok(Some(x))` + `Ok(None2)`
        // still cover `Ok` together, but `Ok(1) | Ok(2)` alone does not —
        // `Ok(3)` would fall through to lower's defensive tail. Guarded
        // arms never count, per the Bool case above.
        if let Type::Result(t, e) = scrutinee_type {
            let mut ok_payloads: Vec<&TypedPatternHir> = Vec::new();
            let mut err_payloads: Vec<&TypedPatternHir> = Vec::new();
            for arm in arms.iter().filter(|arm| arm.guard.is_none()) {
                collect_result_side_payloads(&arm.pattern, true, &mut ok_payloads);
                collect_result_side_payloads(&arm.pattern, false, &mut err_payloads);
            }
            let ok_covered = patterns_are_total(&self.enums.entries, &ok_payloads, t);
            let err_covered = patterns_are_total(&self.enums.entries, &err_payloads, e);
            if !ok_covered || !err_covered {
                let mut missing = Vec::new();
                if !ok_covered {
                    missing.push("Ok".to_string());
                }
                if !err_covered {
                    missing.push("Err".to_string());
                }
                self.add_error(
                    TypeckErrorKind::ChooseNotExhaustive {
                        scrutinee_type: scrutinee_type.clone(),
                        missing_patterns: missing,
                    },
                    span,
                );
                return Err(());
            }
            return Ok(());
        }

        // 0.1.0 board A (A-T08): a tuple scrutinee is enumerable
        // structurally — one guard-free arm whose tuple pattern has a total
        // element pattern at every position covers the whole type, exactly
        // the result of running `patterns_are_total` on the tuple type.
        if matches!(scrutinee_type, Type::Tuple(_))
            && patterns_are_total(
                &self.enums.entries,
                &arms
                    .iter()
                    .filter(|a| a.guard.is_none())
                    .map(|a| &a.pattern)
                    .collect::<Vec<_>>(),
                scrutinee_type,
            )
        {
            return Ok(());
        }

        // All other scrutinee types (Int, Float, String, ...) are
        // not enumerable, so `otherwise` is required.
        self.add_error(
            TypeckErrorKind::ChooseNotExhaustive {
                scrutinee_type: scrutinee_type.clone(),
                missing_patterns: vec!["otherwise".to_string()],
            },
            span,
        );
        Err(())
    }

    /// Type check a binary operator.
    fn typeck_binary_op(
        &mut self,
        lhs: ExprHir,
        rhs: ExprHir,
        op: &str,
        _result_type: Type,
    ) -> Result<TypedExprHir, ()> {
        let typed_lhs = self.typeck_expr(lhs, None)?;
        let typed_rhs = self.typeck_expr(rhs, None)?;

        // Both operands must have the same type
        if let Err(e) = unify(&typed_lhs.ty(), &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        // 0.0.3 (§1.4): struct/array values have no `==` — element-wise
        // equality needs a recursion rule and traits; the VM's defensive
        // TypeMismatch stays a backstop only. 0.0.4 (T07d): channels have no
        // `==` either — the derived `PartialEq` would compare *buffer
        // contents*, so two distinct channels that happen to hold equal
        // values would compare equal, which silently aliases what the
        // handle discipline (split-only forking) keeps distinct. 0.0.4 (T08):
        // a Future has no `==` — the derived comparison would inspect two
        // suspended frames, and either operand's frame read is a fork.
        // 0.0.6 T04 (D3): enums have no `==` either — matching via `choose`
        // is the comparison story (same posture as structs/arrays).
        if matches!(op, "==" | "!=") {
            // 0.1.0 board A (D7): a tuple has no `==` either — element
            // comparison needs the 0.1.1 deep-equality / traits work, the
            // same posture as the struct / array / enum / map rejections
            // below. (`unify` has already forced both operands to the same
            // type, so a left-side check covers the comparison.) Routed to
            // the dedicated `EqNotComparable` kind, which names the 0.1.1
            // fix, rather than the generic `InvalidOperand`.
            if matches!(typed_lhs.ty(), Type::Tuple(_)) {
                self.add_error(
                    TypeckErrorKind::EqNotComparable { ty: typed_lhs.ty() },
                    typed_lhs.span(),
                );
                return Err(());
            }
            if typed_lhs.ty().as_enum().is_some()
                || matches!(typed_lhs.ty(), Type::Struct(_) | Type::Array(_))
                // 0.0.11 T03 (D5): a map has no `==` either — deep map
                // equality needs the 0.1.0 traits work, the same posture
                // as the 0.0.6 enums. (`unify` has already forced both
                // operands to the same type, so a left-side check covers the
                // comparison.)
                || matches!(typed_lhs.ty(), Type::Map(_, _))
                || typed_lhs.ty().contains_channel()
                || typed_lhs.ty().contains_future()
                || typed_rhs.ty().contains_channel()
                || typed_rhs.ty().contains_future()
            {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: op.to_string(),
                        ty: typed_lhs.ty(),
                    },
                    typed_lhs.span(),
                );
                return Err(());
            }
        }

        // For logical operators, operands must be Bool
        if matches!(op, "or" | "and")
            && let Err(e) = unify(&Type::Bool, &typed_lhs.ty(), typed_lhs.span())
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        Ok(match op {
            "or" => TypedExprHir::Or(Box::new(typed_lhs), Box::new(typed_rhs)),
            "and" => TypedExprHir::And(Box::new(typed_lhs), Box::new(typed_rhs)),
            "==" => TypedExprHir::Eq(Box::new(typed_lhs), Box::new(typed_rhs)),
            "!=" => TypedExprHir::Ne(Box::new(typed_lhs), Box::new(typed_rhs)),
            "<" => TypedExprHir::Lt(Box::new(typed_lhs), Box::new(typed_rhs)),
            ">" => TypedExprHir::Gt(Box::new(typed_lhs), Box::new(typed_rhs)),
            "<=" => TypedExprHir::Le(Box::new(typed_lhs), Box::new(typed_rhs)),
            ">=" => TypedExprHir::Ge(Box::new(typed_lhs), Box::new(typed_rhs)),
            _ => unreachable!(),
        })
    }

    /// Type check an arithmetic operator.
    fn typeck_arith_op(
        &mut self,
        lhs: ExprHir,
        rhs: ExprHir,
        op: &str,
    ) -> Result<TypedExprHir, ()> {
        let typed_lhs = self.typeck_expr(lhs, None)?;
        let typed_rhs = self.typeck_expr(rhs, None)?;

        // Both operands must have the same type
        if let Err(e) = unify(&typed_lhs.ty(), &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }

        // Operands must be numeric
        if !typed_lhs.ty().is_numeric() {
            self.add_error(
                TypeckErrorKind::InvalidOperand {
                    op: op.to_string(),
                    ty: typed_lhs.ty().clone(),
                },
                typed_lhs.span(),
            );
            return Err(());
        }

        // `%` is only defined for Int in 0.0.2 (BYTECODE.md defines IMod,
        // no FMod). Reject float operands here instead of failing later
        // in `lower`.
        if op == "%" && matches!(typed_lhs.ty(), Type::Float) {
            self.add_error(
                TypeckErrorKind::InvalidOperand {
                    op: op.to_string(),
                    ty: typed_lhs.ty().clone(),
                },
                typed_lhs.span(),
            );
            return Err(());
        }

        Ok(match op {
            "+" => TypedExprHir::Add(Box::new(typed_lhs), Box::new(typed_rhs)),
            "-" => TypedExprHir::Sub(Box::new(typed_lhs), Box::new(typed_rhs)),
            "*" => TypedExprHir::Mul(Box::new(typed_lhs), Box::new(typed_rhs)),
            "/" => TypedExprHir::Div(Box::new(typed_lhs), Box::new(typed_rhs)),
            "%" => TypedExprHir::Mod(Box::new(typed_lhs), Box::new(typed_rhs)),
            _ => unreachable!(),
        })
    }

    /// Type check a function call.
    ///
    /// `expected` applies only when the call is a `Result` constructor
    /// (`Ok(...)` / `Err(...)` inferring from context, D6); ordinary calls
    /// take their type from the callee's signature.
    /// 0.1.2 S-T03: resolve a shape-method dot-call `receiver.method(args...)`.
    /// Returns Some(result) if this is handled as a shape method call (or a
    /// shape-method error), None to fall through to normal call handling.
    fn try_typeck_shape_dot_call_typed(
        &mut self,
        typed_obj: TypedExprHir,
        method: &str,
        args: &[ExprHir],
        span: Span,
    ) -> Option<Result<TypedExprHir, ()>> {
        let recv_ty = typed_obj.ty();

        // Case 1: receiver is a type parameter — resolve through bounds.
        if let Type::Param(i) = recv_ty.clone() {
            let bounds = self
                .current_type_param_bounds
                .get(i)
                .cloned()
                .unwrap_or_default();
            let mut found: Option<(String, Vec<Type>, Type)> = None; // (shape, param_tys_after_self, ret)
            for b in &bounds {
                let method_sig = self
                    .shape_decls
                    .get(&b.shape)
                    .and_then(|s| s.methods.get(method))
                    .cloned();
                if let Some((mparams, mret)) = method_sig {
                    let subst: Vec<Type> = b
                        .args
                        .iter()
                        .map(|a| self.convert_type(a, b.span))
                        .collect();
                    let params: Vec<Type> = mparams
                        .iter()
                        .map(|t| crate::typeck::typed_hir::substitute_params(t, &subst))
                        .collect();
                    let ret = crate::typeck::typed_hir::substitute_params(&mret, &subst);
                    found = Some((b.shape.clone(), params, ret));
                    break;
                }
            }
            if let Some((shape_name, mparams, ret_ty)) = found {
                let expected_params: Vec<Type> =
                    std::iter::once(recv_ty.clone()).chain(mparams).collect();
                if args.len() != expected_params.len() - 1 {
                    self.add_error(
                        TypeckErrorKind::ArityMismatch {
                            expected: expected_params.len() - 1,
                            found: args.len(),
                        },
                        span,
                    );
                    return Some(Err(()));
                }
                let mut typed_args = vec![typed_obj];
                for (idx, (arg, expected_ty)) in
                    args.iter().zip(expected_params.iter().skip(1)).enumerate()
                {
                    let typed = match self.typeck_expr(arg.clone(), Some(expected_ty)) {
                        Ok(t) => t,
                        Err(()) => return Some(Err(())),
                    };
                    if let Err(e) =
                        crate::typeck::unify::unify_assign(expected_ty, &typed.ty(), typed.span())
                    {
                        self.add_error(
                            TypeckErrorKind::ArgTypeMismatch {
                                index: idx,
                                expected: expected_ty.clone(),
                                found: typed.ty(),
                            },
                            e.span,
                        );
                        return Some(Err(()));
                    }
                    typed_args.push(typed);
                }
                let callee_name = format!("__shape_dispatch__{}.{}", shape_name, method);
                let callee = TypedExprHir::Ident {
                    name: callee_name,
                    binding_id: BindingId(u32::MAX),
                    ty: Type::Func(expected_params, Box::new(ret_ty.clone())),
                    access: Access::Copy,
                    hir_id: HirId(u32::MAX),
                    span,
                };
                return Some(Ok(TypedExprHir::Call {
                    callee: Box::new(callee),
                    args: typed_args,
                    ty: ret_ty,
                    partial: None,
                    type_args: Some(vec![recv_ty]),
                }));
            }
            // No bound provided this method.
            self.add_error(
                TypeckErrorKind::ShapeMethodNotFound {
                    method: method.to_string(),
                    ty: recv_ty,
                },
                span,
            );
            return Some(Err(()));
        }

        // Case 2: concrete receiver type.
        let target_key = recv_ty.name();
        let mut found_impl: Option<(String, Vec<Type>, Type)> = None;
        for ((_, tkey), conf) in &self.conforms {
            if tkey != &target_key {
                continue;
            }
            if let Some(emitted) = conf.method_impls.get(method)
                && let Some(sig) = self.func_signatures.get(emitted).cloned()
            {
                found_impl = Some((emitted.clone(), sig.0, sig.1));
                break;
            }
        }
        if let Some((emitted, param_tys, ret_ty)) = found_impl {
            if args.len() + 1 != param_tys.len() {
                self.add_error(
                    TypeckErrorKind::ArityMismatch {
                        expected: param_tys.len().saturating_sub(1),
                        found: args.len(),
                    },
                    span,
                );
                return Some(Err(()));
            }
            let mut typed_args = vec![typed_obj];
            for (idx, (arg, expected_ty)) in args.iter().zip(param_tys.iter().skip(1)).enumerate() {
                let typed = match self.typeck_expr(arg.clone(), Some(expected_ty)) {
                    Ok(t) => t,
                    Err(()) => return Some(Err(())),
                };
                if let Err(e) =
                    crate::typeck::unify::unify_assign(expected_ty, &typed.ty(), typed.span())
                {
                    self.add_error(
                        TypeckErrorKind::ArgTypeMismatch {
                            index: idx,
                            expected: expected_ty.clone(),
                            found: typed.ty(),
                        },
                        e.span,
                    );
                    return Some(Err(()));
                }
                typed_args.push(typed);
            }
            let callee = TypedExprHir::Ident {
                name: emitted,
                binding_id: BindingId(u32::MAX),
                ty: Type::Func(param_tys, Box::new(ret_ty.clone())),
                access: Access::Copy,
                hir_id: HirId(u32::MAX),
                span,
            };
            return Some(Ok(TypedExprHir::Call {
                callee: Box::new(callee),
                args: typed_args,
                ty: ret_ty,
                partial: None,
                type_args: None,
            }));
        }

        // No conform method found.
        match &recv_ty {
            Type::Struct(_) | Type::Tuple(_) => None,
            _ => {
                self.add_error(
                    TypeckErrorKind::ShapeMethodNotFound {
                        method: method.to_string(),
                        ty: recv_ty,
                    },
                    span,
                );
                Some(Err(()))
            }
        }
    }

    fn typeck_call(
        &mut self,
        func: ExprHir,
        mut args: Vec<ExprHir>,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        // 0.1.2 S-T03: shape method dot-call `receiver.method(args...)`.
        if let ExprHir::Field(obj_expr, member) = &func
            && member != "send"
            && member != "recv"
        {
            let typed_obj = self.typeck_expr(*obj_expr.clone(), None)?;
            let call_span = typed_obj.span();
            if let Some(result) =
                self.try_typeck_shape_dot_call_typed(typed_obj, member, &args, call_span)
            {
                return result;
            }
        }

        // 0.0.4 T07a: `c.send(v)` / `c.recv()` — recognized in typeck, not grammar.
        // Parser produces Call(Field(c, "send"), [v]). If receiver type is channel<T>
        // and member is send/recv, rewrite to ChannelSend/ChannelRecv.
        if let ExprHir::Field(obj_expr, member) = &func
            && (member == "send" || member == "recv")
        {
            let typed_obj = self.typeck_expr(*obj_expr.clone(), None)?;
            let obj_span = typed_obj.span();
            if let Type::Channel(payload_ty) = typed_obj.ty() {
                // Rewrite to dedicated channel op.
                return match member.as_str() {
                    "send" => {
                        if args.len() != 1 {
                            self.add_error(
                                TypeckErrorKind::ArityMismatch {
                                    expected: 1,
                                    found: args.len(),
                                },
                                obj_span,
                            );
                            return Err(());
                        }
                        // The arity check above leaves exactly one argument;
                        // the empty arm is impossible (SPEC §4 unreachable).
                        let Some(val) = args.into_iter().next() else {
                            unreachable!("send arity checked to be exactly 1 above")
                        };
                        let typed_val = self.typeck_expr(val, None)?;
                        // D4 (0.0.4 review fix): a borrow handle never crosses
                        // a channel — the payload travels into another task's
                        // frame, and a `Value::Ref` stores an absolute
                        // operand-stack index that cannot survive a suspension
                        // snapshot. Note the borrow coercion below
                        // (`unify_arg_ref_aware`) deliberately does *not*
                        // apply here: a `ref string` payload is a D4 error,
                        // not a `string` (send `clone s` for a copy).
                        if matches!(typed_val.ty(), Type::Ref(_)) {
                            self.add_error(
                                TypeckErrorKind::ChannelPayloadBorrowed,
                                typed_val.span(),
                            );
                            return Err(());
                        }
                        // 0.0.5 T04 (D4): a pointer payload never crosses a
                        // channel — the referent lives in (or is promoted from)
                        // a frame that the receiving task may relocate. Mirrors
                        // the borrow rule above and sees through value-carrying
                        // containers (`Result<ptr, _>`).
                        if typed_val.ty().contains_ptr() {
                            self.add_error(TypeckErrorKind::PtrAcrossBoundary, typed_val.span());
                            return Err(());
                        }
                        // D6: the payload is consumed by the send — a bare
                        // owned local read would silently deep-copy the
                        // value; the transfer must be explicit (`move`/`clone`
                        // — Copy payloads and owned *globals* (deep-copy
                        // reads, D5) pass, same predicate as
                        // `reject_bare_owned_arg`).
                        if let TypedExprHir::Ident {
                            name,
                            binding_id,
                            ty,
                            access,
                            ..
                        } = &typed_val
                            // G-T10 (D6): defer `is_owned` on `Param`-carrying
                            // payloads to the instantiated-body check.
                            && !crate::typeck::mono::contains_placeholder(ty)
                            && *access == Access::Copy
                            && ty.is_owned()
                            && !self.global_ids.contains(binding_id)
                            && !self.global_types.contains_key(name)
                        {
                            self.add_error(
                                TypeckErrorKind::OwnedChannelArgRequiresMove { name: name.clone() },
                                typed_val.span(),
                            );
                            return Err(());
                        }
                        // The payload_ty must match.
                        if !Self::unify_arg_ref_aware(
                            &payload_ty,
                            &typed_val.ty(),
                            0,
                            typed_val.span(),
                        )
                        .is_ok()
                        {
                            self.add_error(
                                TypeckErrorKind::TypeMismatch {
                                    expected: payload_ty.as_ref().clone(),
                                    found: typed_val.ty().clone(),
                                },
                                typed_val.span(),
                            );
                            return Err(());
                        }
                        Ok(TypedExprHir::ChannelSend {
                            channel: Box::new(typed_obj),
                            value: Box::new(typed_val),
                            payload_ty: payload_ty.as_ref().clone(),
                            span: obj_span,
                        })
                    }
                    "recv" => {
                        if !args.is_empty() {
                            self.add_error(
                                TypeckErrorKind::ArityMismatch {
                                    expected: 0,
                                    found: args.len(),
                                },
                                obj_span,
                            );
                            return Err(());
                        }
                        Ok(TypedExprHir::ChannelRecv {
                            channel: Box::new(typed_obj),
                            payload_ty: payload_ty.as_ref().clone(),
                            span: obj_span,
                        })
                    }
                    _ => unreachable!(),
                };
            }
            // A `send`/`recv` on a non-channel receiver (T07a): a struct may
            // legitimately have a field of that name — fall through to the
            // ordinary call path — but no other type has such a member.
            let obj_ty = match typed_obj.ty() {
                Type::Ref(inner) => *inner,
                ty => ty,
            };
            if !matches!(obj_ty, Type::Struct(_)) {
                self.add_error(
                    TypeckErrorKind::ChannelMemberNotFound {
                        member: member.clone(),
                        found: obj_ty.clone(),
                    },
                    obj_span,
                );
                return Err(());
            }
        }

        // 0.0.6 T04 (D3): an enum-variant constructor call — `Circle(1.5)`
        // (bare) and `Shape.Circle(1.5)` (dotted) both arrive as a call whose
        // callee already resolved to `ExprHir::EnumCtor`. Payload typing is
        // typeck's job; interception must happen before the callee is
        // typechecked as an ordinary expression.
        if let ExprHir::EnumCtor {
            enum_name,
            variant_name,
            ..
        } = &func
        {
            let span = func.span();
            return self.typeck_enum_ctor_call(
                span,
                enum_name.clone(),
                variant_name.clone(),
                args,
                expected,
            );
        }

        // `Ok(...)` / `Err(...)`: builtin Result constructors (PLAN §3.4.1),
        // recognized by name unless the user shadowed them with their own
        // function or binding (§4.3 — same mechanism as `print`).
        if let ExprHir::Ident { ref name, .. } = func
            && (name == "Ok" || name == "Err")
            && !self.user_func_names.contains(name)
            && self.scopes.get(name).is_none()
        {
            let ctor = if name == "Ok" {
                ast::ResultCtor::Ok
            } else {
                ast::ResultCtor::Err
            };
            return self.typeck_result_ctor(ctor, args, func.span(), expected);
        }

        // Builtin functions, checked against the signature table (PLAN §6).
        // Skipped when a user declaration shadows the builtin name.
        if let ExprHir::Ident { ref name, .. } = func
            && !self.user_func_names.contains(name)
            && self.scopes.get(name).is_none()
            && let Some(sig) = find_builtin(name)
        {
            return self.typeck_builtin_call(&sig, func, args);
        }

        // 0.0.5 T03: Check for unsafe function call (direct identifier).
        // This is lexical: if the callee is `unsafe func`, it must be called from an unsafe/trusted context.
        // First-class functions (function values) are not covered by this static check — documented limitation.
        if let ExprHir::Ident { name, .. } = &func
            && let Some(&(is_unsafe, _)) = self.func_flags.get(name)
            && is_unsafe
            && !self.can_use_unsafe()
        {
            self.add_error(
                TypeckErrorKind::UnsafeCallOutsideUnsafe {
                    func_name: name.clone(),
                },
                func.span(),
            );
            return Err(());
        }

        // A direct user-function callee is recognized by name before the
        // callee is typed (`typeck_expr` consumes the ExprHir); the D9
        // participation check needs it for the unsafe/trusted exemption.
        let direct_user_fn = match &func {
            ExprHir::Ident { name, .. } => Some(name.clone()),
            _ => None,
        };

        // 0.1.1 G-T08 (D3): a direct generic callee — bare `id` for
        // argument-driven inference, or `id[...]` for explicit type args —
        // carries `Param(i)` placeholders in its scheme. Resolve the concrete
        // type-argument tuple before unification and rewrite the typed callee
        // so no placeholder reaches TypedHir. A local parameter/variable
        // shadowing the function name (no typeck scope binding) must keep its
        // own type instead of being treated as the scheme.
        let generic_name: Option<String> = match &func {
            ExprHir::Ident { name, .. }
                if self.scopes.get(name).is_none() && self.func_schemes.contains_key(name) =>
            {
                Some(name.clone())
            }
            ExprHir::GenericArgs(g) => match g.base.as_ref() {
                ExprHir::Ident { name, .. }
                    if self.scopes.get(name).is_none() && self.func_schemes.contains_key(name) =>
                {
                    Some(name.clone())
                }
                _ => None,
            },
            _ => None,
        };

        let mut typed_func = self.typeck_expr(func, None)?;
        let func_type = typed_func.ty().clone();

        // Check if it's a function type
        let (mut param_types, mut ret_type) = match as_func_type(&func_type) {
            Some((params, ret)) => (params.clone(), ret.clone()),
            None => {
                self.add_error(
                    TypeckErrorKind::NotCallable { ty: func_type },
                    typed_func.span(),
                );
                return Err(());
            }
        };

        // Check argument count. 0.0.8 T05 (D5): in a `#feature curry` file a
        // call with *fewer* arguments than the callee declares to a
        // participating callee is an implicit partial application — the
        // result is the remaining-parameter function. `k > n` and every
        // non-participating `k < n` keep today's `ArityMismatch`; flag-off
        // files keep it unconditionally (the rule lives at the call site).
        // A direct user-function callee participates per D9 (no
        // `unsafe`/`trusted`); an indirect (function-value) callee's
        // participation is type-level only — the same documented hole as the
        // static unsafe-call check above.
        let callee_span = typed_func.span();
        let partial = if args.len() == param_types.len() {
            None
        } else if args.len() < param_types.len()
            && self.features.curry(callee_span.file)
            && self.call_participates(direct_user_fn.as_deref(), &param_types)
        {
            // The remaining parameters are sliced after the argument loop
            // below (it consumes `args`); the marker only records that this
            // call is a partial.
            Some(Vec::<Type>::new())
        } else {
            return self.arity_mismatch(param_types.len(), args.len(), typed_func.span());
        };

        let applied = args.len();

        // 0.1.1 G-T08 (D3): resolve the scheme's type parameters to a
        // concrete tuple before unification. Explicit `[...]` supplies the
        // whole tuple (G-T07 checked its arity); the bare inferred form
        // binds each `Param(i)` from the argument types via the shared
        // structural `collect_bindings`. A conflict is a `TypeMismatch`
        // naming both bindings; an unbound parameter is
        // `GenericArgInferenceFailed`. The rewritten callee and call carry
        // only concrete types — no `Param` / `Var` enters TypedHir.
        let mut pre_typed_args: Option<Vec<TypedExprHir>> = None;
        let mut call_type_args: Option<Vec<Type>> = None;
        if let Some(scheme_name) = generic_name {
            let scheme = self.func_schemes[&scheme_name].clone();
            let mut typed_args = Vec::with_capacity(args.len());
            for (i, arg) in args.drain(..).enumerate() {
                // 0.1.3 C-T03: a closure argument infers its parameter types
                // from a concrete expected function type (shared helper:
                // placeholder-free `Func` parameters only).
                let hint = Self::call_argument_closure_hint(Some(&scheme), None, i);
                typed_args.push(self.typeck_expr(arg, hint)?);
            }
            // The resolver only permits a bare generic name in a direct call
            // callee or a `GenericArgs` base, and `generic_name` above only
            // matches when no local scope binding shadows it. Hence `typeck_expr`
            // on `func` produced an `Ident` or `GenericArgs` — never anything
            // else (SPEC §4 invariant).
            let type_args = match &typed_func {
                TypedExprHir::GenericArgs(g) => g.type_args.clone(),
                TypedExprHir::Ident { .. } => {
                    let mut subst: Vec<(u32, Type)> = Vec::new();
                    let mut conflict = None;
                    for (i, (sp, ta)) in scheme.params.iter().zip(typed_args.iter()).enumerate() {
                        // `unify_arg_ref_aware` strips `Ref` from the argument
                        // side, so inference must bind against the same value
                        // type: `func f<T>(x: ref T)` called with `v: int`
                        // binds `T = int`.
                        let arg_ty = ta.ty();
                        let found = Self::effective_value(&arg_ty);
                        let sp = match sp {
                            Type::Ref(inner) => inner.as_ref(),
                            other => other,
                        };
                        collect_bindings(sp, found, i, &mut subst, &mut conflict);
                    }
                    if let Some(conflict) = conflict {
                        self.add_error(
                            TypeckErrorKind::TypeMismatch {
                                expected: conflict.expected,
                                found: conflict.found,
                            },
                            typed_args[conflict.arg_index].span(),
                        );
                        return Err(());
                    }
                    let mut type_args = Vec::with_capacity(scheme.type_param_names.len());
                    let mut unbound = Vec::new();
                    for (i, name) in scheme.type_param_names.iter().enumerate() {
                        match subst.iter().find(|(id, _)| *id == i as u32) {
                            Some((_, ty)) => type_args.push(ty.clone()),
                            None => unbound.push(name.clone()),
                        }
                    }
                    if !unbound.is_empty() {
                        self.add_error(
                            TypeckErrorKind::GenericArgInferenceFailed {
                                name: scheme_name.clone(),
                                params: unbound,
                            },
                            typed_func.span(),
                        );
                        return Err(());
                    }
                    type_args
                }
                _ => unreachable!("a generic scheme callee is Ident or GenericArgs"),
            };
            // D3 all-or-nothing: reject a wrong-length explicit argument list
            // before substituting, so `substitute_params` never hits its
            // malformed-tree `Unsupported` fallback (G-T07).
            if type_args.len() != scheme.type_param_names.len() {
                self.add_error(
                    TypeckErrorKind::GenericArgArityMismatch {
                        name: scheme_name.clone(),
                        expected: scheme.type_param_names.len(),
                        found: type_args.len(),
                    },
                    typed_func.span(),
                );
                return Err(());
            }
            // 0.1.2 S-T03: shape-bound checking at instantiation.
            self.check_shape_bounds(&scheme, &type_args, typed_func.span())?;
            let (concrete_params, concrete_ret) = scheme.instantiate(&type_args);
            // 0.1.1 G-T10/G-T11 (D5/D6): a `Param` in the instantiated
            // signature is the *enclosing* scheme's parameter, legal inside a
            // generic body and substituted when that scheme is monomorphized
            // (e.g. `func f<T>(x: T): int = f([x])`). Only an unresolved
            // schematic `Var` is an error at typeck time.
            if concrete_params.iter().any(contains_unbound_var)
                || contains_unbound_var(&concrete_ret)
            {
                self.add_error(
                    TypeckErrorKind::GenericArgInferenceFailed {
                        name: scheme_name.clone(),
                        params: scheme.type_param_names,
                    },
                    typed_func.span(),
                );
                return Err(());
            }
            let concrete_func = Type::Func(concrete_params.clone(), Box::new(concrete_ret.clone()));
            match &mut typed_func {
                TypedExprHir::Ident { ty, .. } => *ty = concrete_func,
                TypedExprHir::GenericArgs(g) => g.ty = concrete_func,
                // Same resolver invariant as the match above.
                _ => unreachable!("a generic scheme callee is Ident or GenericArgs"),
            }
            param_types = concrete_params;
            ret_type = concrete_ret;
            call_type_args = Some(type_args);
            pre_typed_args = Some(typed_args);
        }

        // Check argument types
        let arg_nodes = match pre_typed_args {
            Some(typed) => typed,
            None => {
                let mut typed = Vec::with_capacity(args.len());
                for (i, arg) in args.into_iter().enumerate() {
                    // 0.1.3 C-T03: flow the callee's expected parameter type
                    // into a closure argument (shared helper: only a `Func`
                    // parameter is a type-inference hint here; other expected
                    // types keep the pre-existing argument-typing behavior).
                    let hint = Self::call_argument_closure_hint(None, param_types.get(i), i);
                    typed.push(self.typeck_expr(arg, hint)?);
                }
                typed
            }
        };
        let mut typed_args = Vec::with_capacity(arg_nodes.len());
        // The loop consumes `arg_nodes`; a partial needs the applied count
        // after it to slice the remaining parameters.
        for (i, typed_arg) in arg_nodes.into_iter().enumerate() {
            if let Err(e) =
                Self::unify_arg_ref_aware(&param_types[i], &typed_arg.ty(), i, typed_arg.span())
            {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            // 0.0.2 U05: a `ref` parameter borrows the argument — it must not
            // receive a `move` (DESIGN §10.4). A borrow handle points at a
            // slot, so the argument must be a *variable* (local, global, or
            // another `ref` parameter): no box pointee, no temporary.
            match &param_types[i] {
                Type::Ref(_) => {
                    match &typed_arg {
                        TypedExprHir::Deref(..) => {
                            self.add_error(TypeckErrorKind::BorrowOfBoxInterior, typed_arg.span());
                            return Err(());
                        }
                        TypedExprHir::Ident { name, access, .. } => {
                            if *access == Access::Move {
                                self.add_error(
                                    TypeckErrorKind::BorrowArgWithMove { name: name.clone() },
                                    typed_arg.span(),
                                );
                                return Err(());
                            }
                            // `clone s` yields a fresh value, not a place: a
                            // borrow has no slot to point at.
                            if *access == Access::Clone {
                                self.add_error(
                                    TypeckErrorKind::RefArgNotAVariable,
                                    typed_arg.span(),
                                );
                                return Err(());
                            }
                        }
                        _ => {
                            self.add_error(TypeckErrorKind::RefArgNotAVariable, typed_arg.span());
                            return Err(());
                        }
                    }
                }
                // G-T10 (D6): do not query `is_owned` on a `Param`-carrying
                // parameter type; the instantiated-body check covers all
                // consuming call arguments with concrete types.
                param if !crate::typeck::mono::contains_placeholder(param) && param.is_owned() => {
                    self.reject_bare_owned_arg(&typed_arg, typed_arg.span())?;
                }
                _ => {}
            }
            typed_args.push(typed_arg);
        }

        // 0.0.8 T05 (D5): a partial application's type is the
        // remaining-parameter function — the rest of the callee's signature
        // (`add(1)` over `add: int -> int -> int` is `int -> int`). The
        // arguments were checked against the first `k` parameters above, so
        // the full-call rule set (unify, `ref` rules, `reject_bare_owned_arg`)
        // applies unchanged; the marker records what the partial captured.
        let remaining = partial.map(|_| param_types[applied..].to_vec());
        let (call_ty, partial) = Self::finish_call(ret_type, remaining, &typed_args);

        Ok(TypedExprHir::Call {
            callee: Box::new(typed_func),
            args: typed_args,
            ty: call_ty,
            partial,
            type_args: call_type_args,
        })
    }

    /// Check a builtin call against its table signature (`builtins.rs`).
    fn typeck_builtin_call(
        &mut self,
        sig: &crate::typeck::builtins::BuiltinSig,
        func: ExprHir,
        args: Vec<ExprHir>,
    ) -> Result<TypedExprHir, ()> {
        // Schematic builtins bind their table type variable from the
        // arguments; they take their own path (see below).
        if matches!(sig.param, BuiltinParam::Schematic { .. }) {
            return self.typeck_schematic_builtin_call(sig, func, args);
        }

        let typed_func = self.typeck_expr(func, None)?;
        let callee_span = typed_func.span();

        // 0.0.8 T05 (D5/D7/D8): a Fixed builtin participates under the
        // flag — `range_from(0)` must produce the remaining function (T06
        // reroutes its lowering to the generic partial sequence).
        // Variadic builtins never do: fewer arguments is always a complete
        // call for them (D7). The table's Fixed signatures carry no
        // `ref`/`ptr` parameters today; the check keeps the D9 rule total.
        let partial_remaining: Option<Vec<Type>> = match &sig.param {
            BuiltinParam::Fixed(params) if args.len() < params.len() => {
                if self.features.curry(callee_span.file)
                    && params
                        .iter()
                        .all(|t| !matches!(t, Type::Ref(_) | Type::Ptr(_)))
                {
                    Some(params[args.len()..].to_vec())
                } else {
                    return self.arity_mismatch(params.len(), args.len(), callee_span);
                }
            }
            _ => None,
        };

        let allowed: &[Type] = match &sig.param {
            BuiltinParam::Fixed(params) => {
                if args.len() != params.len() && partial_remaining.is_none() {
                    return self.arity_mismatch(params.len(), args.len(), callee_span);
                }
                params
            }
            BuiltinParam::Variadic(elem) => elem,
            // Handled above.
            BuiltinParam::Schematic { .. } => return Err(()),
        };

        let mut typed_args = Vec::new();
        for (i, arg) in args.into_iter().enumerate() {
            let typed_arg = self.typeck_expr(arg, None)?;
            // Fixed: the expected type is the i-th parameter. Variadic: any
            // of the element types — report the mismatch against the first
            // (single-element sets cover the only builtin today).
            let expected_ty = match &sig.param {
                BuiltinParam::Fixed(params) => params[i].clone(),
                BuiltinParam::Variadic(elem) => elem.first().cloned().unwrap_or(Type::Unit),
                // Handled above.
                BuiltinParam::Schematic { .. } => return Err(()),
            };
            // A `ref T` parameter value reads as `T` (PLAN §3.3).
            let found_ty = typed_arg.ty();
            let found_val = Self::effective_value(&found_ty);
            if !allowed.contains(found_val) {
                self.add_error(
                    TypeckErrorKind::ArgTypeMismatch {
                        index: i,
                        expected: expected_ty,
                        found: found_val.clone(),
                    },
                    typed_arg.span(),
                );
                return Err(());
            }
            // 0.0.4 T08: a builtin that consumes a Future-typed argument
            // (`std.async.run`) must not receive a bare read — the read would
            // clone the array and its suspended frames, leaving the original
            // binding alive to hand the same task out again (`run(ts);
            // run(ts)` would drive the task twice). `move` is required,
            // exactly as for a user-function owned parameter. Scalar/string
            // arguments are unaffected (D3 auto-copy), and channel handles
            // read as plain loads by design (T07d).
            if typed_arg.ty().contains_future() {
                self.reject_bare_owned_arg(&typed_arg, typed_arg.span())?;
            }
            typed_args.push(typed_arg);
        }

        // 0.0.8 T05 (D5): a partial Fixed builtin's type is the
        // remaining-parameter function over the table signature.
        let (call_ty, partial) = Self::finish_call(sig.ret.clone(), partial_remaining, &typed_args);
        Ok(TypedExprHir::Call {
            callee: Box::new(typed_func),
            args: typed_args,
            ty: call_ty,
            partial,
            type_args: None,
        })
    }

    /// Check a schematic builtin call (`std.arr.*`, 0.0.3 V06).
    ///
    /// The table signature carries the type variable `T0`; it is bound from
    /// the argument types at this call site (one-call unification — the
    /// 0.0.2 `Ok`/`Err` context-inference mechanism extended to the table;
    /// anything beyond it is 0.1.0 generics) and substituted into the
    /// parameter and return types. `T0` never reaches TypedHir (PLAN §10).
    fn typeck_schematic_builtin_call(
        &mut self,
        sig: &crate::typeck::builtins::BuiltinSig,
        func: ExprHir,
        args: Vec<ExprHir>,
    ) -> Result<TypedExprHir, ()> {
        // `typeck_call` only reaches here for the bare builtin identifier
        // (a schematic builtin is recognized by name, unshadowed).
        let (name, binding_id, hir_id, func_span) = match func {
            ExprHir::Ident {
                name,
                binding_id,
                hir_id,
                span,
            } => (name, binding_id, hir_id, span),
            other => {
                // Not reachable through `typeck_call`: the schematic path
                // requires a name-recognized callee.
                self.add_error(
                    TypeckErrorKind::InternalError {
                        message: "schematic builtin callee is not an identifier".to_string(),
                    },
                    other.span(),
                );
                return Err(());
            }
        };

        let mut typed_args = Vec::with_capacity(args.len());
        let mut arg_types = Vec::with_capacity(args.len());
        for arg in args {
            let typed_arg = self.typeck_expr(arg, None)?;
            arg_types.push(typed_arg.ty().clone());
            typed_args.push(typed_arg);
        }

        // 0.0.11 T05 (D2): the D2 ownership contract for `insert` /
        // `remove` (the input map is consumed) is enforced by the ownership
        // pass, not here — a bare owned map argument is legal (the PLAN D2
        // canonical spelling `std.map.insert(m, "c", 3)`) but CONSUMES `m`;
        // reuse afterwards is the ordinary UseAfterMove. Read-only helpers
        // keep the bare-read auto-clone. See `ownership.rs`, the `Call` arm.

        // 0.0.4 T08: same bare-read rule as the fixed builtin path — a
        // schematic call over an array of futures (`std.arr.get(ts, 0)`)
        // would copy frames through the element read. No schematic builtin
        // legitimately takes a future-typed argument today: element access
        // is `FutureIndexRead`'s job to reject, and the whole-array consumer
        // is `std.async.run`.
        for typed_arg in &typed_args {
            if typed_arg.ty().contains_future() {
                self.reject_bare_owned_arg(typed_arg, typed_arg.span())?;
            }
        }

        // 0.0.4 T07d `std.concurrent.split(ch)` and 0.1.0 board D D-T05
        // `std.concurrent.close(ch)` — single-argument channel intrinsics
        // rewritten to their dedicated node (D36 §1/§2 for close). Close
        // carries the static `payload_is_unit` verdict the lowering stage
        // encodes into `ChanClose`'s `u8` operand (D-T05 review: shared
        // arity/non-channel diagnostic shape for both).
        if name == "std.concurrent.split" || name == "std.concurrent.close" {
            let expected_arity = 1;
            if arg_types.len() != expected_arity {
                self.add_error(
                    TypeckErrorKind::ArityMismatch {
                        expected: expected_arity,
                        found: arg_types.len(),
                    },
                    func_span,
                );
                return Err(());
            }
            let arg_ty = &arg_types[0];
            let Type::Channel(payload_ty) = arg_ty else {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: name.to_string(),
                        ty: arg_ty.clone(),
                    },
                    typed_args[0].span(),
                );
                return Err(());
            };
            // The arity check above leaves exactly one argument; the empty
            // arm is impossible (SPEC §4 unreachable).
            let Some(channel) = typed_args.into_iter().next() else {
                unreachable!("channel builtin arity checked to be exactly 1 above")
            };
            if name == "std.concurrent.close" {
                return Ok(TypedExprHir::ChannelClose {
                    channel: Box::new(channel),
                    payload_is_unit: matches!(payload_ty.as_ref(), Type::Unit),
                    span: func_span,
                });
            }
            return Ok(TypedExprHir::ChannelSplit {
                channel: Box::new(channel),
                span: func_span,
            });
        }

        // 0.0.8 T05 (D5/D8): a short-arity schematic call is an implicit
        // partial application when the file opted in and the applied
        // arguments bind every type variable the remaining parameters and
        // the return type mention (`std.arr.get(arr)`; `map` with only the
        // array leaves `T1` ambiguous and keeps today's error). Otherwise —
        // including every flag-off file — today's `ArityMismatch` stands.
        let expected_arity = match &sig.param {
            BuiltinParam::Schematic { params, .. } => params.len(),
            _ => 0,
        };
        if arg_types.len() < expected_arity {
            // Flag-off files keep today's error unconditionally; under the
            // flag, an ambiguous partial (a type variable the remaining
            // parameters or the return type mention that the applied
            // arguments did not bind) keeps it too.
            let partial = if self.features.curry(func_span.file) {
                crate::typeck::builtins::resolve_schematic_partial(sig, &arg_types)
            } else {
                None
            };
            let Some(partial) = partial else {
                return self.arity_mismatch(expected_arity, arg_types.len(), func_span);
            };
            if let Some(conflict) = &partial.conflict {
                let expected = partial.applied_params[conflict.arg_index].clone();
                self.add_schematic_conflict(conflict, &expected, &typed_args[conflict.arg_index]);
                return Err(());
            }
            for (i, (typed_arg, expected_ty)) in typed_args
                .iter()
                .zip(partial.applied_params.iter())
                .enumerate()
            {
                if let Err(e) =
                    Self::unify_arg_ref_aware(expected_ty, &typed_arg.ty(), i, typed_arg.span())
                {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
            }
            // The partial's type is the remaining-parameter function; the
            // callee keeps its full substituted signature, exactly as a
            // user-function partial's callee keeps the callee's own type.
            let ret_type = partial.ret_type.clone();
            let typed_func = TypedExprHir::Ident {
                name,
                binding_id,
                ty: Type::Func(
                    partial
                        .applied_params
                        .iter()
                        .chain(partial.remaining.iter())
                        .cloned()
                        .collect(),
                    Box::new(ret_type.clone()),
                ),
                access: Access::Copy,
                hir_id,
                span: func_span,
            };
            let (call_ty, partial) =
                Self::finish_call(ret_type, Some(partial.remaining), &typed_args);
            return Ok(TypedExprHir::Call {
                callee: Box::new(typed_func),
                args: typed_args,
                ty: call_ty,
                partial,
                type_args: None,
            });
        }

        // Bind `T0` from the argument types and substitute it into the
        // parameter and return types.
        let Some(resolved) = crate::typeck::builtins::resolve_schematic_call(sig, &arg_types)
        else {
            self.add_error(
                TypeckErrorKind::ArityMismatch {
                    expected: expected_arity,
                    found: arg_types.len(),
                },
                func_span,
            );
            return Err(());
        };

        // A type variable bound to two different types by two arguments
        // (`std.arr.push(["a"], 1)` binds `T0` to `string` and then to
        // `int`) is a conflict against the offending argument.
        if let Some(conflict) = &resolved.conflict {
            let expected = resolved.param_types[conflict.arg_index].clone();
            self.add_schematic_conflict(conflict, &expected, &typed_args[conflict.arg_index]);
            return Err(());
        }

        // Every argument must satisfy its *substituted* parameter type.
        for (i, (typed_arg, expected_ty)) in typed_args
            .iter()
            .zip(resolved.param_types.iter())
            .enumerate()
        {
            if let Err(e) =
                Self::unify_arg_ref_aware(expected_ty, &typed_arg.ty(), i, typed_arg.span())
            {
                self.add_error(e.kind, e.span);
                return Err(());
            }
        }

        // The callee node carries the *substituted* function type: a
        // `Type::Var` here would leak into TypedHir.
        let ret_type = resolved.ret_type;
        let typed_func = TypedExprHir::Ident {
            name,
            binding_id,
            ty: Type::Func(resolved.param_types, Box::new(ret_type.clone())),
            access: Access::Copy,
            hir_id,
            span: func_span,
        };

        Ok(TypedExprHir::Call {
            callee: Box::new(typed_func),
            args: typed_args,
            ty: ret_type,
            partial: None,
            type_args: None,
        })
    }

    /// Type a zero-payload variant in value position (0.0.6 T04, D3):
    /// `Point` or `Shape.Point` produces the enum value itself. A payload
    /// variant here is an arity error — the payload form is constructed
    /// through [`Self::typeck_enum_ctor_call`].
    fn typeck_enum_ctor_value(
        &mut self,
        enum_name: String,
        variant_name: String,
        span: Span,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let Some(&id) = self.enums.by_name.get(&enum_name) else {
            // The resolver only emits `EnumCtor` for declared enums; reaching
            // here is a resolver/typeck contract break, reported as unknown
            // type to stay total.
            self.add_error(
                TypeckErrorKind::UnknownType {
                    name: enum_name.clone(),
                },
                span,
            );
            return Err(());
        };
        self.convert_enum_payloads(id.0 as usize);
        let variant_idx = self.enums.entries[id.0 as usize]
            .variants
            .iter()
            .position(|v| v.name == variant_name)
            .unwrap_or_else(|| unreachable!("resolver guarantees the variant name is declared"));
        let param_count = self.enums.entries[id.0 as usize].type_params.len();
        if param_count == 0 {
            // Monomorphic enum (0.0.6 shape): the declaration's payload
            // types are already concrete.
            let (payload_tys, enum_ty) = {
                let entry = &self.enums.entries[id.0 as usize];
                (
                    entry.variants[variant_idx].payload_types.clone(),
                    Type::Enum(Box::new(self.enum_info_for(id))),
                )
            };
            if !payload_tys.is_empty() {
                self.add_error(
                    TypeckErrorKind::ArityMismatch {
                        expected: payload_tys.len(),
                        found: 0,
                    },
                    span,
                );
                return Err(());
            }
            return Ok(TypedExprHir::EnumCtor {
                enum_id: id,
                variant_idx: variant_idx as u16,
                payload_tys,
                args: Vec::new(),
                ty: enum_ty,
                span,
            });
        }
        // Parameterized enum (0.0.7 D1). A payload variant in value position
        // needs its payload arguments (same arity rule as 0.0.6); a
        // zero-payload variant of a parameterized enum cannot determine the
        // parameters from its (empty) payloads — the surrounding annotation
        // must fix them, else the parameters are ambiguous.
        let skeleton = self.enums.entries[id.0 as usize].variants[variant_idx]
            .payload_types
            .clone();
        if !skeleton.is_empty() {
            self.add_error(
                TypeckErrorKind::ArityMismatch {
                    expected: skeleton.len(),
                    found: 0,
                },
                span,
            );
            return Err(());
        }
        let ambiguous = || TypeckErrorKind::TypeParameterAmbiguous {
            names: self.enums.entries[id.0 as usize].type_params.clone(),
        };
        let Some(Type::App(info, args)) = expected else {
            self.add_error(ambiguous(), span);
            return Err(());
        };
        if info.id != id {
            // The annotation names a different fully applied enum: its
            // arguments cannot fix this constructor's parameters.
            self.add_error(ambiguous(), span);
            return Err(());
        }
        // `App` invariants guarantee `args.len() == type_param_count`.
        // Reuse the annotation's own `EnumInfo` (§9): same id (checked
        // above), so it IS the canonical info — no `enum_info_for` rebuild.
        let enum_ty = Type::App(info.clone(), args.clone());
        Ok(TypedExprHir::EnumCtor {
            enum_id: id,
            variant_idx: variant_idx as u16,
            payload_tys: Vec::new(),
            args: Vec::new(),
            ty: enum_ty,
            span,
        })
    }

    /// Type an enum-variant constructor call (0.0.6 T04, D3): arity and
    /// payload types are checked against the enum's own declaration (the
    /// resolver deliberately does not carry payloads across a module
    /// boundary), and each argument is a consuming position exactly like a
    /// struct-literal initializer. The result type is the enum.
    fn typeck_enum_ctor_call(
        &mut self,
        span: Span,
        enum_name: String,
        variant_name: String,
        args: Vec<ExprHir>,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let Some(&id) = self.enums.by_name.get(&enum_name) else {
            self.add_error(
                TypeckErrorKind::UnknownType {
                    name: enum_name.clone(),
                },
                span,
            );
            return Err(());
        };
        let variant_idx = self.enums.entries[id.0 as usize]
            .variants
            .iter()
            .position(|v| v.name == variant_name)
            .unwrap_or_else(|| unreachable!("resolver guarantees the variant name is declared"));
        let param_count = self.enums.entries[id.0 as usize].type_params.len();
        if param_count == 0 {
            // Monomorphic enum (0.0.6 shape): the declaration's payload
            // types are already concrete.
            let (payload_tys, enum_ty) = {
                let entry = &self.enums.entries[id.0 as usize];
                (
                    entry.variants[variant_idx].payload_types.clone(),
                    Type::Enum(Box::new(self.enum_info_for(id))),
                )
            };
            if args.len() != payload_tys.len() {
                self.add_error(
                    TypeckErrorKind::ArityMismatch {
                        expected: payload_tys.len(),
                        found: args.len(),
                    },
                    span,
                );
                return Err(());
            }
            let mut typed_args = Vec::with_capacity(args.len());
            for (arg, payload_ty) in args.into_iter().zip(payload_tys.iter()) {
                let typed = self.typeck_expr(arg, Some(payload_ty))?;
                if let Err(e) = unify(payload_ty, &typed.ty(), typed.span()) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
                // A constructor argument is a consuming position: a bare owned
                // local needs `move` / `clone` (struct-literal rule).
                self.reject_bare_owned_arg(&typed, typed.span())?;
                typed_args.push(typed);
            }
            if let Some(expected_ty) = expected
                && let Err(e) = unify(expected_ty, &enum_ty, span)
            {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            return Ok(TypedExprHir::EnumCtor {
                enum_id: id,
                variant_idx: variant_idx as u16,
                payload_tys,
                args: typed_args,
                ty: enum_ty,
                span,
            });
        }
        // 0.0.7 D1: parameterized constructor — the parameters are
        // determined from the surrounding annotation first, then from the
        // argument types; the first binder wins and a conflicting later
        // binder is a `TypeMismatch` at that argument. A parameter that
        // neither fixes (and the variant's payloads do not mention) is
        // ambiguous.
        let skeleton = self.enums.entries[id.0 as usize].variants[variant_idx]
            .payload_types
            .clone();
        if args.len() != skeleton.len() {
            self.add_error(
                TypeckErrorKind::ArityMismatch {
                    expected: skeleton.len(),
                    found: args.len(),
                },
                span,
            );
            return Err(());
        }
        let param_names = self.enums.entries[id.0 as usize].type_params.clone();
        let mut params: Vec<Option<Type>> = vec![None; param_count];
        if let Some(Type::App(info, expected_args)) = expected
            && info.id == id
        {
            for (slot, ty) in params.iter_mut().zip(expected_args.iter()) {
                *slot = Some(ty.clone());
            }
        }
        let mut typed_args = Vec::with_capacity(args.len());
        for (arg, sk) in args.into_iter().zip(skeleton.iter()) {
            // The argument's expectation: the payload skeleton with every
            // already-determined parameter substituted in; while a parameter
            // is still open the argument is typed without an expectation so
            // its own type determines the parameter (pass A). A final
            // unification against the fully substituted payload below
            // re-checks every argument.
            let arg_expected = skeleton_expected(sk, &params);
            let typed = self.typeck_expr(arg, arg_expected.as_ref())?;
            if let Err(e) = bind_ctor_params(sk, &typed.ty(), &mut params, typed.span()) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            typed_args.push(typed);
        }
        // Every parameter must be determined by now; fill the final
        // arguments and report every still-open one in declaration order
        // (a multi-parameter enum can leave several undetermined at once,
        // and naming only the first would send the reader to the wrong
        // annotation).
        let mut final_args = Vec::with_capacity(param_count);
        let mut open: Vec<String> = Vec::new();
        for (i, slot) in params.into_iter().enumerate() {
            match slot {
                Some(ty) => final_args.push(ty),
                None => {
                    open.push(param_names[i].clone());
                    final_args.push(Type::Unsupported(param_names[i].clone()));
                }
            }
        }
        if !open.is_empty() {
            self.add_error(
                TypeckErrorKind::TypeParameterAmbiguous { names: open },
                span,
            );
            return Err(());
        }
        // Substitute the parameters: concrete payload types for lowering,
        // then re-check each argument against them and apply the consuming
        // position rule (a bare owned local needs `move` / `clone`).
        let payload_tys: Vec<Type> = skeleton
            .iter()
            .map(|sk| substitute_params(sk, &final_args))
            .collect();
        for (typed, payload_ty) in typed_args.iter_mut().zip(payload_tys.iter()) {
            if let Err(e) = unify(payload_ty, &typed.ty(), typed.span()) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            self.reject_bare_owned_arg(typed, typed.span())?;
        }
        let enum_ty = Type::App(Box::new(self.enum_info_for(id)), final_args);
        if let Some(expected_ty) = expected
            && let Err(e) = unify(expected_ty, &enum_ty, span)
        {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        Ok(TypedExprHir::EnumCtor {
            enum_id: id,
            variant_idx: variant_idx as u16,
            payload_tys,
            args: typed_args,
            ty: enum_ty,
            span,
        })
    }

    /// Check a `Ok(...)` / `Err(...)` constructor call (PLAN §3.4.1, D6).
    ///
    /// The constructor's type comes from context: the expected `Result<T, E>`
    /// determines which payload slot (`T` for `Ok`, `E` for `Err`) the
    /// argument must satisfy. Without a `Result` context the constructor
    /// cannot be typed at all.
    fn typeck_result_ctor(
        &mut self,
        ctor: ast::ResultCtor,
        args: Vec<ExprHir>,
        span: Span,
        expected: Option<&Type>,
    ) -> Result<TypedExprHir, ()> {
        let ctor_name = if ctor == ast::ResultCtor::Ok {
            "Ok"
        } else {
            "Err"
        };

        // Exactly one payload argument.
        if args.len() != 1 {
            self.add_error(
                TypeckErrorKind::ArityMismatch {
                    expected: 1,
                    found: args.len(),
                },
                span,
            );
            return Err(());
        }

        // Payload slot is selected by the constructor and the context type.
        let Some(ctx) = expected.and_then(|ty| as_result_type(ty)) else {
            // No context (or a non-Result context): the constructor cannot
            // be typed — require an annotation (D6).
            self.add_error(
                TypeckErrorKind::CannotInferResultType { ctor: ctor_name },
                span,
            );
            return Err(());
        };
        let payload_ty = if ctor == ast::ResultCtor::Ok {
            ctx.0.clone()
        } else {
            ctx.1.clone()
        };

        let mut args = args;
        let arg = args.swap_remove(0);
        let arg_span = arg.span();
        let typed_value = self.typeck_expr(arg, Some(&payload_ty))?;
        if let Err(e) = unify_arg(&payload_ty, &typed_value.ty(), 0, arg_span) {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        // The payload is *moved into* the Result value (D7).
        self.reject_bare_owned_arg(&typed_value, arg_span)?;

        let full_ty = Type::Result(Box::new(ctx.0.clone()), Box::new(ctx.1.clone()));
        Ok(TypedExprHir::ResultCtor {
            ctor,
            value: Box::new(typed_value),
            ty: full_ty,
            span,
        })
    }

    /// Check a `expr?` Result propagation expression (PLAN §3.4.3, D6).
    fn typeck_question(&mut self, operand: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let typed_operand = self.typeck_expr(operand, None)?;

        // The operand itself must be a Result.
        let operand_ty = typed_operand.ty();
        let Some((t, e)) = as_result_type(&operand_ty) else {
            self.add_error(
                TypeckErrorKind::QuestionOnNonResult {
                    found: typed_operand.ty(),
                },
                span,
            );
            return Err(());
        };

        // `?` may only appear where the enclosing function's declared return
        // type is `Result<T2, E>` with the *same* error type (D6; 0.0.2 has
        // no error-type conversion). Outside any function the check fails
        // the same way — there is no return type to propagate to.
        match self.fn_ret_stack.last().and_then(|rt| rt.as_ref()) {
            Some(Type::Result(_, fn_e)) => {
                if **fn_e != *e {
                    self.add_error(
                        TypeckErrorKind::QuestionTypeMismatch {
                            expected: (**fn_e).clone(),
                            found: e.clone(),
                        },
                        span,
                    );
                    return Err(());
                }
            }
            _ => {
                self.add_error(TypeckErrorKind::QuestionOutsideResultFn, span);
                return Err(());
            }
        }

        Ok(TypedExprHir::Question {
            operand: Box::new(typed_operand),
            ty: t.clone(),
            span,
        })
    }

    /// Check an `e await` expression (0.0.4 F2/F3): a `Future<T>` is driven
    /// to completion and yields `T`. `await` on a non-Future is
    /// `AwaitNonFuture`. Unlike `?`, `await` has no enclosing-return-type
    /// legality condition — a synchronous caller may drive a future too
    /// (PLAN §3.2).
    fn typeck_await(&mut self, operand: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let typed_operand = self.typeck_expr(operand, None)?;
        match typed_operand.ty() {
            Type::Future(inner) => Ok(TypedExprHir::Await {
                operand: Box::new(typed_operand),
                ty: *inner,
                span,
            }),
            other => {
                self.add_error(TypeckErrorKind::AwaitNonFuture { found: other }, span);
                Err(())
            }
        }
    }

    /// 0.0.2 U05 (PLAN §3.1.3 rule 2): a *bare* owned local value in a
    /// consuming position (binding/assignment RHS, argument, `choose`
    /// scrutinee, `box` inner, `Ok`/`Err` payload) must transfer ownership
    /// explicitly via `move` / `clone`. Reports `OwnedArgRequiresMove`.
    ///
    /// A bare `ref T` parameter value is caught too: it borrows, so a
    /// consuming position must copy it out (`clone s`).
    ///
    /// Passes silently for: Copy values, `move`/`clone` wrappers, owned
    /// *globals* (reads are deep copies, D5), fresh values (literals, call
    /// results, ...).
    fn reject_bare_owned_arg(&mut self, expr: &TypedExprHir, span: Span) -> Result<(), ()> {
        if let TypedExprHir::Ident {
            name,
            binding_id,
            ty,
            access,
            ..
        } = expr
            // 0.1.1 G-T10 (D6): a `Type` still containing `Param` is opaque
            // at definition time; defer the ownership verdict to
            // `ownership::check_instantiated_owned_args` on each concrete
            // instance produced by G-T11.
            && !crate::typeck::mono::contains_placeholder(ty)
            && *access == Access::Copy
            && (ty.is_owned() || matches!(ty, Type::Ref(_)))
            && !self.global_ids.contains(binding_id)
            && !self.global_types.contains_key(name)
        {
            self.add_error(
                TypeckErrorKind::OwnedArgRequiresMove {
                    name: name.clone(),
                    ty: Self::effective_value(ty).clone(),
                },
                span,
            );
            return Err(());
        }
        Ok(())
    }

    /// 0.0.2 U05: type check `move <place>` (PLAN §3.1.2).
    ///
    /// The operand must be a local variable (or a `deref` place, which is
    /// rejected by name): Copy types make `move` meaningless, owned globals
    /// and `ref` parameters cannot be moved. `move x` folds into
    /// `Ident { access: Move }` — the transfer itself is registered by the
    /// flow-sensitive ownership pass.
    fn typeck_move(&mut self, inner: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let move_path = hir_field_path(&inner);
        match inner {
            ExprHir::Ident {
                name,
                binding_id,
                hir_id,
                span: ident_span,
            } => {
                let ty = self.lookup_type(&name, ident_span)?;
                // G-T10 (D6): a `Param`-carrying `ty` is opaque here; the
                // instantiated-body check reports `MoveOfCopyType` if a
                // concrete instance makes `move x` a move of a Copy type.
                if !crate::typeck::mono::contains_placeholder(&ty) && ty.is_copy() {
                    self.add_error(
                        TypeckErrorKind::MoveOfCopyType {
                            name: name.clone(),
                            ty: ty.clone(),
                        },
                        ident_span,
                    );
                    return Err(());
                }
                if self.global_ids.contains(&binding_id) || self.global_types.contains_key(&name) {
                    self.add_error(TypeckErrorKind::MoveOutOfGlobal { name }, ident_span);
                    return Err(());
                }
                if matches!(ty, Type::Ref(_)) {
                    self.add_error(TypeckErrorKind::MoveOfBorrowed { name }, ident_span);
                    return Err(());
                }
                Ok(TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty,
                    access: Access::Move,
                    hir_id,
                    span: ident_span,
                })
            }
            ExprHir::Deref(_, _) => {
                // The box keeps its unique ownership; the pointee can only
                // be copied out (`clone deref b`).
                self.add_error(TypeckErrorKind::MoveOutOfBox, span);
                Err(())
            }
            ExprHir::Field(_, _) => {
                // D2: structs own their fields exclusively — no partial
                // moves out of a field, not even one level deep.
                self.add_error(TypeckErrorKind::MoveOutOfStruct { path: move_path }, span);
                Err(())
            }
            ExprHir::Index(_, _, _) => {
                // D3: arrays own their elements exclusively — no moves out
                // of an element, not even one level deep.
                self.add_error(TypeckErrorKind::MoveOutOfArray { path: move_path }, span);
                Err(())
            }
            _ => {
                self.add_error(TypeckErrorKind::InvalidClonePlace, span);
                Err(())
            }
        }
    }

    /// 0.0.2 U05: type check `clone <place>` (PLAN §3.1.2, §3.3.1).
    ///
    /// The operand is a local variable or a box pointee (`clone deref b`).
    /// A `clone` never empties a slot: for owned values and `ref`
    /// parameters the result carries `Access::Clone`. `clone s` of a
    /// `ref T` parameter yields the *value type* `T` — an owned copy that
    /// leaves the borrow (PLAN §3.3.1). Copy values are plain reads.
    fn typeck_clone(&mut self, inner: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        match inner {
            ExprHir::Ident {
                name,
                binding_id,
                hir_id,
                span: ident_span,
            } => {
                let ty = self.lookup_type(&name, ident_span)?;
                self.check_ref_in_async(&ty, binding_id, ident_span);
                self.check_ptr_in_async(&ty, Some(binding_id), ident_span);
                // `ref T` clones to an owned `T` (the value leaves the
                // borrow); every other type keeps its declared type.
                let value_ty = match ty {
                    Type::Ref(inner_ty) => *inner_ty,
                    other => other,
                };
                // 0.0.4 T07d: channels are move-only — `clone ch` is rejected.
                // A deep copy of a shared buffer is meaningless, and a shallow
                // one would alias while typeck believed it copied;
                // `std.concurrent.split(ch)` is the one explicit fork point.
                // The check sees through value-carrying containers: `clone r`
                // on a `Result<channel<_>, _>` would unwrap two handles to
                // one buffer.
                if value_ty.contains_channel() {
                    self.add_error(TypeckErrorKind::ChannelNotClonable, ident_span);
                    return Err(());
                }
                // 0.0.4 T08: a Future is move-only too — a Value-level copy
                // deep-copies the whole suspended coroutine frame, forking the
                // task (`clone f` would run it twice). There is no fork point
                // for futures: `await` drives it, `std.async.run` takes it.
                // The rule sees through nesting: `clone ts` on a `[Future]`
                // copies every frame in the array, and `clone r` on a
                // `Result<Future, _>` (or `Result<[Future], _>`) copies the
                // frames inside the payload the derived `Clone` deep-copies.
                if value_ty.contains_future() {
                    self.add_error(TypeckErrorKind::FutureNotClonable, ident_span);
                    return Err(());
                }
                // 0.0.5 T02 D1/D2: a pointer is move-only — any Value-level
                // copy of a pointer hands out aliasing access in safe code,
                // which would break D2's "the pointer-exists state sits
                // behind `unsafe`". The rule sees through value-carrying
                // containers: `clone r` on a `Result<ptr<_>, _>` would copy
                // the pointer inside the payload the derived `Clone`
                // deep-copies.
                if value_ty.contains_ptr() {
                    self.add_error(TypeckErrorKind::CloneOfPointer, ident_span);
                    return Err(());
                }
                // G-T10 (D6): a `Param`-carrying `value_ty` is opaque here;
                // keep `Access::Clone` and let `check_ownership` normalize it
                // to `Access::Copy` on Copy instantiations.
                let access = if value_ty.is_copy()
                    && !crate::typeck::mono::contains_placeholder(&value_ty)
                {
                    Access::Copy
                } else {
                    Access::Clone
                };
                Ok(TypedExprHir::Ident {
                    name,
                    binding_id,
                    ty: value_ty,
                    access,
                    hir_id,
                    span: ident_span,
                })
            }
            ExprHir::Deref(box_expr, _) => self.typeck_deref(*box_expr, span),
            // 0.0.3 V02 (D2): `clone p.f` copies the field out — and a field
            // *read* is already a copy (GetField deep-copies), so the clone
            // form lowers to the plain field read.
            ExprHir::Field(obj, field) => self.typeck_field(*obj, field),
            // 0.0.3 V03 (D3): `clone a[i]` copies the element out — and an
            // element *read* is already a copy (ArrGet deep-copies), so the
            // clone form lowers to the plain element read.
            ExprHir::Index(arr, idx, span) => self.typeck_index(*arr, *idx, span),
            _ => {
                self.add_error(TypeckErrorKind::InvalidClonePlace, span);
                Err(())
            }
        }
    }

    /// 0.0.2 U05: type check `box <expr>` (PLAN §3.2.1).
    ///
    /// The inner value is *consumed* into the fresh allocation, so a bare
    /// owned local must be written `move` / `clone` there as well.
    fn typeck_box(&mut self, inner: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let typed_inner = self.typeck_expr(inner, None)?;
        self.reject_bare_owned_arg(&typed_inner, typed_inner.span())?;
        // 0.0.4 T08: a box cell is a storage position read by deep copy
        // (`deref`), which would fork a suspended Future frame or alias a
        // channel buffer without `split` — the same rule as struct fields.
        // The check sees through value-carrying containers: `deref` on a
        // `box<[Future]>` copies every frame in the array, and on a
        // `box<Result<Future, _>>` the frames inside the payload.
        if typed_inner.ty().contains_channel() {
            self.add_error(TypeckErrorKind::ChannelNotStorable, typed_inner.span());
            return Err(());
        }
        if typed_inner.ty().contains_future() {
            self.add_error(TypeckErrorKind::FutureNotStorable, typed_inner.span());
            return Err(());
        }
        // 0.0.5 T02 D1/D2: a box cell is read by deep copy (`deref`), which
        // would hand out the pointer in safe code — pointers are
        // non-storable (same rule as struct fields).
        if typed_inner.ty().contains_ptr() {
            self.add_error(TypeckErrorKind::PtrNotStorable, typed_inner.span());
            return Err(());
        }
        Ok(TypedExprHir::Box(Box::new(typed_inner), span))
    }

    /// 0.0.2 U05: type check `deref <box>` (PLAN §3.2.1).
    ///
    /// Reads the pointee as a copy; the box itself is untouched. The operand
    /// must be a `box<T>` *expression*: a bare binding (the box stays in its
    /// slot, so the load is a plain read) or any box-typed chain such as
    /// `w.payload` (0.0.3 V02), whose value is already a fresh copy.
    fn typeck_deref(&mut self, inner: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let typed_inner = self.typeck_expr(inner, None)?;
        if !matches!(typed_inner.ty(), Type::Box(_)) {
            self.add_error(
                TypeckErrorKind::InvalidOperand {
                    op: "deref".to_string(),
                    ty: typed_inner.ty().clone(),
                },
                typed_inner.span(),
            );
            return Err(());
        }
        Ok(TypedExprHir::Deref(Box::new(typed_inner), span))
    }

    /// 0.0.2 U05: type check `deref <b> = <expr>` (PLAN §3.2.1).
    ///
    /// The target must be a *local* `box<T>` binding: through a global the
    /// write would only reach a deep copy of the global, so it is rejected
    /// as `DerefAssignOfGlobalBox` (0.0.2 limit, DESIGN §10.3 / U12).
    /// The pointee is replaced — a bare owned RHS must transfer explicitly.
    fn typeck_assign_deref(
        &mut self,
        name: String,
        binding_id: BindingId,
        rhs: ExprHir,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let target_ty = self.lookup_type(&name, span)?;
        let pointee_ty = match target_ty {
            Type::Box(pointee) => *pointee,
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "deref =".to_string(),
                        ty: other,
                    },
                    span,
                );
                return Err(());
            }
        };

        if self.global_ids.contains(&binding_id) || self.global_types.contains_key(&name) {
            // 0.0.4 T03: this subsumes `AsyncGlobalWrite` — the write is
            // illegal in every context, so one specific error is enough.
            self.add_error(TypeckErrorKind::DerefAssignOfGlobalBox, span);
            return Err(());
        }

        let typed_rhs = self.typeck_expr(rhs, None)?;
        if let Err(e) = unify_assign(&pointee_ty, &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;

        Ok(TypedExprHir::AssignDeref {
            name,
            binding_id,
            rhs: Box::new(typed_rhs),
            ty: Type::Unit,
            hir_id,
            span,
        })
    }

    /// 0.0.5 T02 (D2): type check `addr <place>`.
    ///
    /// The place shape (one-level binding/field/element/box interior) and
    /// the referent's mutability/borrowedness were validated by the
    /// resolver; here the place is typed and wrapped in `ptr<T>`. The
    /// unsafe-context gating (D3, "only unsafe/trusted bodies may run this")
    /// is T03's job — this pass only establishes the type rules.
    ///
    /// `addr` is a non-consuming read: the referent's slot is untouched and
    /// stays usable afterwards (the ownership pass records a plain read).
    fn typeck_addr(
        &mut self,
        place: ExprHir,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        // 0.0.5 T03: unsafe-context check; addr is an unsafe operation.
        if !self.can_use_unsafe() {
            self.add_error(TypeckErrorKind::UnsafeOpOutsideUnsafe, span);
            return Err(());
        }
        let typed_place = self.typeck_expr(place, None)?;
        // A global place would be read by deep copy everywhere else, but
        // `addr` captures the slot itself, so globals are legal (PLAN §3.3).
        let pointee = typed_place.ty();
        Ok(TypedExprHir::Addr {
            place: Box::new(typed_place),
            ty: Type::Ptr(Box::new(pointee)),
            hir_id,
            span,
        })
    }

    /// 0.0.5 T02: type check `deref_ptr <p>` — read through a `ptr<T>`.
    ///
    /// Reads the pointee as a copy; the pointer itself is untouched (the
    /// operand access is non-consuming, like `deref` on a box). The operand
    /// must be a `ptr<T>` expression. The unsafe-context gating is T03's.
    fn typeck_deref_ptr(&mut self, inner: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        // 0.0.5 T03: unsafe-context check; deref_ptr read is an unsafe operation.
        if !self.can_use_unsafe() {
            self.add_error(TypeckErrorKind::UnsafeOpOutsideUnsafe, span);
            return Err(());
        }
        let typed_inner = self.typeck_expr(inner, None)?;
        if !matches!(typed_inner.ty(), Type::Ptr(_)) {
            self.add_error(
                TypeckErrorKind::InvalidOperand {
                    op: "deref_ptr".to_string(),
                    ty: typed_inner.ty().clone(),
                },
                typed_inner.span(),
            );
            return Err(());
        }
        Ok(TypedExprHir::DerefPtr(Box::new(typed_inner), span))
    }

    /// 0.0.5 T02: type check `deref_ptr <p> = <expr>` — write through a
    /// `ptr<T>`.
    ///
    /// Writing through the pointer does not rebind `p`, so immutability of
    /// `p` is not required (same rule as `deref b = v`). A global pointer
    /// binding cannot exist (`PtrNotStorable` seals the declaration), so no
    /// global-write guard is reachable here — unlike the box form, whose
    /// `DerefAssignOfGlobalBox` covers storable global boxes. The
    /// unsafe-context gating is T03's.
    fn typeck_assign_deref_ptr(
        &mut self,
        name: String,
        binding_id: BindingId,
        rhs: ExprHir,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        // 0.0.5 T03: unsafe-context check; deref_ptr write is an unsafe operation.
        if !self.can_use_unsafe() {
            self.add_error(TypeckErrorKind::UnsafeOpOutsideUnsafe, span);
            return Err(());
        }
        let target_ty = self.lookup_type(&name, span)?;
        let pointee_ty = match target_ty {
            Type::Ptr(pointee) => *pointee,
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "deref_ptr =".to_string(),
                        ty: other,
                    },
                    span,
                );
                return Err(());
            }
        };

        let typed_rhs = self.typeck_expr(rhs, None)?;
        if let Err(e) = unify_assign(&pointee_ty, &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;

        Ok(TypedExprHir::AssignDerefPtr {
            name,
            binding_id,
            rhs: Box::new(typed_rhs),
            ty: Type::Unit,
            hir_id,
            span,
        })
    }

    /// 0.0.2 U05: argument unification that understands `ref` parameters —
    /// a `ref T` parameter accepts a value of type `T` (a local variable
    /// passed by borrow; lowering emits `MakeRefLocal`, U06).
    fn unify_arg_ref_aware(
        expected: &Type,
        found: &Type,
        index: usize,
        span: Span,
    ) -> Result<(), TypeckError> {
        let found_value = Self::effective_value(found);
        match expected {
            Type::Ref(inner) if inner.as_ref() == found_value => Ok(()),
            _ => unify_arg(expected, found_value, index, span),
        }
    }

    /// 0.0.2 U05 (PLAN §3.3.1): the value type of a `ref T` place. A
    /// borrow forwards as a `ref T` argument (handle flow, zero copy), and
    /// read-only builtin arguments accept the borrowed value — but the
    /// coercion is *not* applied to assignments, returns, or owned
    /// parameters: `ref T ≠ T` is strict there (write `clone s`).
    fn effective_value(ty: &Type) -> &Type {
        match ty {
            Type::Ref(inner) => inner,
            other => other,
        }
    }

    /// Type check an index expression `a[i]` (0.0.3 V03) or `m[k]` on a map
    /// (0.0.11 T04, D4).
    ///
    /// For an array base the subscript must be `int` (`IndexNotInt`); the
    /// indexed value must be an array (a `ref [T]` parameter reads as
    /// `[T]`; a `box<[T]>` must be read with `deref` first). The result is
    /// a bounds-checked **copy** of the element — deep for owned element
    /// types (D3) — so the read never disturbs the array.
    ///
    /// For a map base (`Type::Map(K, V)`, 0.0.11 T03) the subscript is typed
    /// against the key type (the D5 whitelist: `int` / `bool` / `string`);
    /// the result is `Result<V, string>` (D3) — a missing key is
    /// `Err("key not found")`. Wrong-key-type subscripts are a
    /// `TypeMismatch` against the key (the ticket's `ArgTypeMismatch` slot —
    /// `unify` reports a `TypeMismatch` with the key type, the index
    /// expression's span). `?` composes on the `Result<V, string>` result
    /// without any extra wiring (the 0.0.2 `typeck_question` rule, D4):
    /// `v = m[k]?;` propagates the missing-key error when the enclosing
    /// function returns `Result<_, string>`.
    ///
    /// Type check a `base[type_args]` generic call or value (0.1.1 G-T07/D2/D3/D7).
    /// - arity: the explicit `[...]` list must match the scheme's type-param
    ///   count (`GenericArgArityMismatch`, D3); a bare value's type is the
    ///   instantiated function type (G-T11 produces the concrete instance, so
    ///   G-T12's `LoadFunc` / `PartialApply` resolve through it).
    /// - the concrete argument tuple is recorded on the typed node so the
    ///   monomorphization pass can instantiate it; no `Param` / `Var` leaks
    ///   into TypedHir (the hard invariant).
    fn typeck_generic_args(&mut self, g: ExprGenericArgsHir) -> Result<TypedExprHir, ()> {
        let base_typed = self.typeck_expr(*g.base, None)?;
        let base_name = match &base_typed {
            TypedExprHir::Ident { name, .. } => name.clone(),
            _ => String::new(),
        };
        // 0.1.1 G-T07 (D3): arity check against the scheme. A non-generic
        // base (no scheme entry) keeps the G-T06 behavior — the type args
        // are recorded but not checked here, because the resolver has
        // already rejected a bare generic name in value position (D7).
        // An arity error returns `Err` immediately: returning `Ok` with the
        // scheme's `base_typed.ty()` would let `Param` leak into TypedHir
        // (D5) and could trigger a cascading inference error at the call site.
        let scheme = self
            .func_schemes
            .get(&base_name)
            .filter(|_| self.scopes.get(&base_name).is_none())
            .cloned();
        if let Some(scheme) = &scheme
            && g.type_args.len() != scheme.type_param_names.len()
        {
            self.add_error(
                TypeckErrorKind::GenericArgArityMismatch {
                    name: base_name.clone(),
                    expected: scheme.type_param_names.len(),
                    found: g.type_args.len(),
                },
                g.span,
            );
            return Err(());
        }
        let type_args: Vec<Type> = g
            .type_args
            .iter()
            .map(|ty| self.convert_type(ty, g.span))
            .collect();
        // The instantiated value's type is the scheme's *function* type with
        // the concrete arguments substituted (`id[int]` is `int -> int`, not
        // `int`), so `typeck_call` can call it and `let g = id[int]` keeps a
        // callable type. For a non-generic base, fall back to the base's own
        // type (the G-T06 behavior).
        let ty = match scheme {
            Some(scheme) => {
                let (params, ret) = scheme.instantiate(&type_args);
                Type::Func(params, Box::new(ret))
            }
            None => base_typed.ty(),
        };
        Ok(TypedExprHir::GenericArgs(Box::new(
            TypedExprGenericArgsHir {
                base: base_typed,
                type_args,
                ty,
                span: g.span,
            },
        )))
    }

    fn typeck_index(&mut self, arr: ExprHir, idx: ExprHir, span: Span) -> Result<TypedExprHir, ()> {
        let typed_arr = self.typeck_expr(arr, None)?;
        let typed_idx = self.typeck_expr(idx, None)?;

        let arr_ty = typed_arr.ty();

        // 0.0.11 T04 D4: a map base is typed by its key type, not `int` —
        // the D5 whitelist is `int` / `bool` / `string`, so the subscript
        // gate below only applies to arrays. A map subscript that is the
        // *right type but the wrong one* (e.g. `m[1]` on a
        // `map[string, V]`) is caught by the `unify` below as a
        // `TypeMismatch` against the key type, with the index expression's
        // span. `unify` sees through `ref K` (the `ref [T]` parameter
        // posture), so a `ref`-wrapped key is accepted exactly as the
        // array path accepts `ref [T]`.
        // 0.0.11 D4 (review fix): `m[k][k2]` — the outer base is the
        // `Result[map[K2, V2], string]` that an inner `m[k]` produced. The
        // chain indexes through the Ok payload: the subscript unifies
        // against the inner map's key type and the result is again
        // `Result[V2, string]` (D3); an Err from the inner read bubbles out
        // unchanged ("key not found"). The base node keeps its Result type
        // for lowering — the VM's map arm unwraps the Ok / propagates the
        // Err — only the static type below is unwrapped. A Result base
        // whose payload is not a map keeps the `InvalidOperand` error
        // (chaining is a map-access rule, D4).
        let chain_base = match &arr_ty {
            Type::Result(ok, err)
                if matches!(**ok, Type::Map(_, _)) && matches!(**err, Type::String) =>
            {
                Some(&**ok)
            }
            _ => None,
        };
        let is_map_base = chain_base.is_some()
            || matches!(arr_ty, Type::Map(_, _))
            || matches!(arr_ty, Type::Ref(ref inner) if matches!(**inner, Type::Map(_, _)));
        if !is_map_base && !matches!(typed_idx.ty(), Type::Int) {
            self.add_error(
                TypeckErrorKind::IndexNotInt {
                    found: typed_idx.ty(),
                },
                typed_idx.span(),
            );
            return Err(());
        }

        let target: &Type = match chain_base {
            Some(ok) => ok,
            None => match &arr_ty {
                Type::Ref(inner) => inner,
                ty => ty,
            },
        };
        let elem_ty = match target {
            Type::Array(el) => (**el).clone(),
            // 0.0.11 T04 D3/D4: `m[k]` on a `map[K, V]` is the same
            // `index_suffix` (zero parser change); the result is
            // `Result[V, string]` — the missing key is `Err("key not
            // found")`, the D3 rule. The subscript must unify with the
            // key type; the value is read out as a deep copy, exactly as
            // an array element read (D2's read-copies rule). A `ref`
            // parameter of map type is indexed through `target` the same
            // way a `ref [T]` parameter is — the D2 rule keeps the map
            // itself owned, and the subscript unifies against the key.
            Type::Map(k, v) => {
                let key_ty = (**k).clone();
                if let Err(e) = unify(&key_ty, &typed_idx.ty(), typed_idx.span()) {
                    self.add_error(e.kind, e.span);
                    return Err(());
                }
                // D6 value seal on the read route: a map value slot may not
                // carry a `Future` / `channel` / `ptr` — the same `contains_*`
                // rule `check_map_value_storable` enforces at declaration /
                // literal. A `m[k]` read deep-copies the value, so a `Future`
                // value would fork a suspended frame through the index path.
                let value_ty = (**v).clone();
                let _ = self.check_map_value_storable(&value_ty, span);
                Type::Result(Box::new(value_ty), Box::new(Type::String))
            }
            Type::Box(_) => {
                self.add_error(TypeckErrorKind::IndexOnBox, typed_arr.span());
                return Err(());
            }
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "index".to_string(),
                        ty: other.clone(),
                    },
                    typed_arr.span(),
                );
                return Err(());
            }
        };

        // 0.0.4 T08: an element read is a deep copy, which would fork a
        // suspended Future frame. Arrays of futures exist for one consumer —
        // `std.async.run` moves the frames out; elements are never read.
        // (`clone a[i]` delegates here, so the clone spelling is covered too.)
        // The check sees through nesting: `tss[0]` on `[[Future]]` copies a
        // whole array of frames. The walk is array-only: a map's value slot is
        // sealed by the D6 check above (`check_map_value_storable`, the same
        // seal applied at declaration / literal), so a `Future` / `channel`
        // / `ptr` value can never reach an index read through a map base.
        if elem_ty.contains_future() {
            self.add_error(TypeckErrorKind::FutureIndexRead, span);
            return Err(());
        }

        // Span covers the whole `a[i]` chain — it is what the runtime
        // `IndexOutOfRange` error points at. The span is threaded from the
        // AST (`arr[idx]`, including the closing `]`) rather than derived
        // here, so it stays accurate even when the index expression has
        // surrounding whitespace.
        Ok(TypedExprHir::Index {
            arr: Box::new(typed_arr),
            idx: Box::new(typed_idx),
            ty: elem_ty,
            span,
        })
    }

    /// Type check an array literal `[e1, e2, ...]` (0.0.3 V03).
    ///
    /// Element types are uniform (0.0.1 equality rule): the element type is
    /// the annotation's element type when one flows in (so `x: [int] = [];`
    /// types the empty literal, and `[Ok(1), Err("e")]` infers payloads from
    /// a `Result` element annotation), otherwise the first element's type.
    /// Later elements must match it exactly → `ArrayTypeMismatch`. Each
    /// element is a consuming position.
    fn typeck_array_lit(
        &mut self,
        elems: Vec<ExprHir>,
        expected: Option<&Type>,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let hint_elem: Option<Type> = match expected {
            Some(Type::Array(el)) => Some((**el).clone()),
            _ => None,
        };

        if elems.is_empty() {
            let Some(elem) = hint_elem else {
                self.add_error(TypeckErrorKind::CannotInferArrayType, span);
                return Err(());
            };
            // 0.0.4 T07d: channels are non-storable — a channel (or a
            // value-carrying container of one, whose copied payload would
            // alias the shared buffer) has no wholesale array consumer, so
            // the element type is rejected here; this is the construction
            // seal that makes the element-read routes unreachable.
            if elem.contains_channel() {
                self.add_error(TypeckErrorKind::ChannelNotStorable, span);
                return Err(());
            }
            // 0.0.5 T02 D1/D2: pointers are non-storable — an element read
            // deep-copies, which would hand out the pointer in safe code.
            if elem.contains_ptr() {
                self.add_error(TypeckErrorKind::PtrNotStorable, span);
                return Err(());
            }
            return Ok(TypedExprHir::ArrayLit {
                elems: Vec::new(),
                ty: Type::Array(Box::new(elem)),
                span,
            });
        }

        let mut elem_ty = hint_elem;
        let mut typed_elems = Vec::with_capacity(elems.len());
        for e in elems {
            let typed_e = self.typeck_expr(e, elem_ty.as_ref())?;
            match &elem_ty {
                Some(exp) => {
                    if *exp != typed_e.ty() {
                        self.add_error(
                            TypeckErrorKind::ArrayTypeMismatch {
                                expected: exp.clone(),
                                found: typed_e.ty(),
                            },
                            typed_e.span(),
                        );
                        return Err(());
                    }
                }
                None => elem_ty = Some(typed_e.ty()),
            }
            self.reject_bare_owned_arg(&typed_e, typed_e.span())?;
            typed_elems.push(typed_e);
        }

        // SAFETY: non-empty elems either took the hint or set `elem_ty`
        // from the first element above, so it cannot be `None` here.
        let elem = elem_ty.expect("element type was established");
        // 0.0.4 T07d: channels are non-storable — an element read deep-copies,
        // which would fork the shared buffer silently. The same holds for a
        // container of channels (the copied payload aliases the buffer), so
        // the element type is rejected here — the construction seal that
        // makes the element-read routes unreachable.
        if elem.contains_channel() {
            self.add_error(TypeckErrorKind::ChannelNotStorable, span);
            return Err(());
        }
        // 0.0.5 T02 D1/D2: pointers are non-storable — an element read
        // deep-copies, which would hand out the pointer in safe code.
        if elem.contains_ptr() {
            self.add_error(TypeckErrorKind::PtrNotStorable, span);
            return Err(());
        }
        let ty = Type::Array(Box::new(elem));
        Ok(TypedExprHir::ArrayLit {
            elems: typed_elems,
            ty,
            span,
        })
    }

    /// Type check a `map { k -> v, … }` literal (0.0.11 T03).
    ///
    /// The first key and value fix the map's key and value types; later
    /// entries must match both; an empty literal needs a `map[K, V]`
    /// annotation (the array-empty rule). The D5 key whitelist and the D6
    /// value discipline apply at construction. The result is a fresh owned
    /// `map[K, V]` (D2), mirroring an array literal's owned result.
    fn typeck_map_lit(
        &mut self,
        pairs: Vec<(ExprHir, ExprHir)>,
        expected: Option<&Type>,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let (hint_key, hint_value): (Option<Type>, Option<Type>) = match expected {
            Some(Type::Map(k, v)) => (Some((**k).clone()), Some((**v).clone())),
            _ => (None, None),
        };

        // An empty map literal must get its types from the annotation.
        if pairs.is_empty() {
            let Some(key_ty) = hint_key else {
                self.add_error(TypeckErrorKind::CannotInferMapType, span);
                return Err(());
            };
            let Some(value_ty) = hint_value else {
                self.add_error(TypeckErrorKind::CannotInferMapType, span);
                return Err(());
            };
            // An annotated empty literal runs both seals; the first failure
            // aborts (the array-empty seal posture).
            self.check_map_key(&key_ty, span)?;
            self.check_map_value_storable(&value_ty, span)?;
            return Ok(TypedExprHir::MapLit {
                pairs: Vec::new(),
                ty: Type::Map(Box::new(key_ty), Box::new(value_ty)),
                span,
            });
        }

        let mut key_ty = hint_key;
        let mut value_ty = hint_value;
        let mut typed_pairs = Vec::with_capacity(pairs.len());
        for (k, v) in pairs {
            let typed_k = self.typeck_expr(k, key_ty.as_ref())?;
            let typed_v = self.typeck_expr(v, value_ty.as_ref())?;
            match &key_ty {
                Some(exp) => {
                    if *exp != typed_k.ty() {
                        self.add_error(
                            TypeckErrorKind::MapKeyTypeMismatch {
                                expected: exp.clone(),
                                found: typed_k.ty(),
                            },
                            typed_k.span(),
                        );
                        return Err(());
                    }
                }
                None => {
                    // First key: whitelist it (D5); a rejected key aborts the
                    // literal so one bad key yields one error, not a cascade
                    // of follow-on key/value mismatches against a type that
                    // was never accepted.
                    let kt = typed_k.ty().clone();
                    self.check_map_key(&kt, span)?;
                    key_ty = Some(kt);
                }
            }
            match &value_ty {
                Some(exp) => {
                    if *exp != typed_v.ty() {
                        self.add_error(
                            TypeckErrorKind::MapValueTypeMismatch {
                                expected: exp.clone(),
                                found: typed_v.ty(),
                            },
                            typed_v.span(),
                        );
                        return Err(());
                    }
                }
                None => {
                    // First value: apply the storable discipline (D6); a
                    // rejected value aborts the literal (the key/value seals
                    // stay symmetric with the array literal's element check).
                    let vt = typed_v.ty().clone();
                    self.check_map_value_storable(&vt, span)?;
                    value_ty = Some(vt);
                }
            }
            typed_pairs.push((typed_k, typed_v));
        }

        let ty = Type::Map(
            Box::new(key_ty.expect("non-empty literal has a key type")),
            Box::new(value_ty.expect("non-empty literal has a value type")),
        );
        Ok(TypedExprHir::MapLit {
            pairs: typed_pairs,
            ty,
            span,
        })
    }

    /// Type check an index assignment `a[i] = expr` (0.0.3 V03, D3).
    ///
    /// The target must be an array binding (local, global, or by-value
    /// parameter — the resolver rejects `ref` parameters and non-bare
    /// receivers). Writing an element does not rebind `a`, so immutability
    /// of `a` is not required (same rule as `p.f = e`); bounds are checked
    /// at runtime. The RHS is a consuming position.
    #[allow(clippy::too_many_arguments)]
    fn typeck_assign_index(
        &mut self,
        name: String,
        binding_id: BindingId,
        index: ExprHir,
        rhs: ExprHir,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let obj_ty = self.lookup_type(&name, span)?;

        // 0.1.0 board B (B-T03): the map case (D13). The map write has no
        // opcode until B-T05/B-T06, so the node stops here (its own marker
        // variant); typeck fully types it — key against `K` (the read
        // path's key-check posture, D4/D5), value against `V`, ownership
        // transfer as usual — so B-T05's lowering job is only the `MapSet`
        // emission. The array path below is unchanged.
        if let Type::Map(key_ty, val_ty) = &obj_ty {
            let key_ty = (**key_ty).clone();
            let val_ty = (**val_ty).clone();
            let typed_idx = self.typeck_expr(index, None)?;
            if self.in_async_context() && self.global_ids.contains(&binding_id) {
                self.add_error(
                    TypeckErrorKind::AsyncGlobalWrite { name: name.clone() },
                    span,
                );
                return Err(());
            }
            // Key against `K` (D4/D5): the index must have exactly the
            // declared key type — not a hardcoded `int` guard.
            if !unify_assign(&key_ty, &typed_idx.ty(), typed_idx.span()).is_ok() {
                self.add_error(
                    TypeckErrorKind::TypeMismatch {
                        expected: key_ty.clone(),
                        found: typed_idx.ty().clone(),
                    },
                    typed_idx.span(),
                );
                return Err(());
            }
            let typed_rhs = self.typeck_expr(rhs, Some(&val_ty))?;
            if let Err(e) = unify_assign(&val_ty, &typed_rhs.ty(), typed_rhs.span()) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;
            // The node is produced unconditionally; whether the write's
            // `unit` value may be consumed is decided by position, in
            // `typeck_expr`'s guard (0.1.0 B-T03, D15 rule 1). Deciding it
            // here from `expected` would only see the *annotation* of a
            // value position, never an argument, a literal element or a
            // tail — the leaks this guard closes.
            return Ok(TypedExprHir::MapIndexAssign {
                name,
                binding_id,
                index: Box::new(typed_idx),
                rhs: Box::new(typed_rhs),
                ty: Type::Unit,
                hir_id,
                span,
            });
        }

        let elem_ty = match &obj_ty {
            Type::Array(el) => (**el).clone(),
            Type::Box(_) => {
                self.add_error(TypeckErrorKind::IndexOnBox, span);
                return Err(());
            }
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "index assignment".to_string(),
                        ty: other.clone(),
                    },
                    span,
                );
                return Err(());
            }
        };
        let typed_idx = self.typeck_expr(index, None)?;
        if !matches!(typed_idx.ty(), Type::Int) {
            self.add_error(
                TypeckErrorKind::IndexNotInt {
                    found: typed_idx.ty(),
                },
                typed_idx.span(),
            );
            return Err(());
        }

        // 0.0.4 T03 (D5): same rule for element writes on a global array.
        if self.in_async_context() && self.global_ids.contains(&binding_id) {
            self.add_error(
                TypeckErrorKind::AsyncGlobalWrite { name: name.clone() },
                span,
            );
            return Err(());
        }

        let typed_rhs = self.typeck_expr(rhs, Some(&elem_ty))?;
        if let Err(e) = unify_assign(&elem_ty, &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;

        Ok(TypedExprHir::AssignIndex {
            name,
            binding_id,
            index: Box::new(typed_idx),
            rhs: Box::new(typed_rhs),
            ty: Type::Unit,
            hir_id,
            span,
        })
    }

    /// 0.1.0 B-T04 (D14): the map-vs-array verdict for a non-bare index
    /// receiver. The resolver's shape rule lets only a bare binding through
    /// as `AssignIndex`; every other receiver (`foo()[k]`, `p.m[k]`,
    /// `m[k][k2]`, `p.q.r[k]`, `deref_ptr p[k]`, `deref b[k]`) reaches here
    /// with its receiver resolved, because naming the map rule needs the
    /// receiver's type. A map receiver — including the chained map read
    /// `m[k]`, whose `Result[map, string]` the read path indexes through
    /// (`typeck_index`'s chain base) — is `MapIndexAssignNonPlace`;
    /// everything else keeps the resolver's generic
    /// `InvalidAssignmentTarget`. The target is invalid either way, so the
    /// index and RHS are not typed (the resolver's old shape bail did not
    /// reach them either).
    fn typeck_assign_index_non_place(&mut self, receiver: ExprHir) -> Result<TypedExprHir, ()> {
        let recv_span = receiver.span();
        let is_map = match self.typeck_expr(receiver, None) {
            Ok(typed) => match typed.ty() {
                Type::Map(..) => true,
                Type::Result(ok, err) => {
                    matches!(*ok, Type::Map(_, _)) && matches!(*err, Type::String)
                }
                _ => false,
            },
            Err(()) => false,
        };
        self.add_error(
            if is_map {
                TypeckErrorKind::MapIndexAssignNonPlace
            } else {
                TypeckErrorKind::InvalidAssignmentTarget
            },
            recv_span,
        );
        Err(())
    }

    /// Type check a field access `obj.field` (0.0.3 V02).
    ///
    /// The object must be a struct value (a `ref` parameter forwards to its
    /// pointee struct: a read through a borrow is a copy, D2). A `box` must
    /// be read with `deref` first. The result is a copy of the field — deep
    /// for owned fields — which is why reads never disturb the object.
    fn typeck_field(&mut self, obj: ExprHir, field: String) -> Result<TypedExprHir, ()> {
        let typed_obj = self.typeck_expr(obj, None)?;
        let obj_ty = typed_obj.ty();

        // Resolve the struct whose field is being read: the object's own
        // type, or (through a borrow) the pointee type. Normalizing `ref T`
        // to `T` up front keeps the box/other rejections in one place.
        let target: &Type = match &obj_ty {
            Type::Ref(inner) => inner,
            ty => ty,
        };
        // 0.0.4 T07a: `c.send` / `c.recv` used as a *value* (not called) on a
        // channel — the members exist only in call position.
        if let Type::Channel(_) = target
            && (field == "send" || field == "recv")
        {
            self.add_error(
                TypeckErrorKind::ChannelMemberNotCalled { member: field },
                typed_obj.span(),
            );
            return Err(());
        }
        let (info, app_args) = match target {
            // 0.1.0 board A (A-T07, D4): a tuple's fields are *positional*
            // — `t.0`, `t.1`, … index the elements, and the field string is
            // the index's decimal spelling. A numeric segment (`all digits`)
            // is interpreted positionally: out of range →
            // `TupleIndexOutOfRange`; a non-numeric segment (`t.x`) →
            // `TupleFieldNotFound` (tuples have no named members). A Copy
            // tuple reads as a copy, an owned tuple as a deep copy (D6 —
            // the struct rule), so the read never disturbs the tuple; the
            // tuple itself is never partially moved.
            Type::Tuple(elems) => {
                let idx: Option<u16> =
                    if !field.is_empty() && field.bytes().all(|b| b.is_ascii_digit()) {
                        field.parse::<u16>().ok()
                    } else {
                        None
                    };
                let idx = match idx {
                    Some(i) => i,
                    None => {
                        let tuple_name = tuple_type_name(elems);
                        let span = typed_obj.span();
                        self.add_error(
                            TypeckErrorKind::TupleFieldNotFound { tuple_name, field },
                            span,
                        );
                        return Err(());
                    }
                };
                if idx as usize >= elems.len() {
                    // A tuple is always ≥ 2 elements (D1: the parser rejects
                    // smaller literals and `()` in pattern position; `()` is
                    // `unit` per D3).
                    debug_assert!(!elems.is_empty(), "tuple arity is always ≥ 2 (D1)");
                    self.add_error(
                        TypeckErrorKind::TupleIndexOutOfRange {
                            tuple_name: tuple_type_name(elems),
                            index: idx as u32,
                            len: elems.len() as u32,
                        },
                        typed_obj.span(),
                    );
                    return Err(());
                }
                let elem_ty = elems[idx as usize].clone();
                let obj_span = typed_obj.span();
                return Ok(TypedExprHir::Field {
                    obj: Box::new(typed_obj),
                    field_idx: idx,
                    ty: elem_ty,
                    span: obj_span,
                });
            }
            Type::Struct(info) => ((**info).clone(), None),
            // 0.1.1 G-T09 (D4): a `StructApp` field read substitutes the
            // use-site arguments into the field skeleton, so `p.first` on
            // `Pair<int, string>` is `int`, not `?P0`.
            Type::StructApp(info, args) => ((**info).clone(), Some(args.clone())),
            Type::Box(_) => {
                // A box must be read with `deref` first (also covers
                // `ref box<T>` parameters, which the resolver rejects).
                self.add_error(TypeckErrorKind::FieldOnBox, typed_obj.span());
                return Err(());
            }
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "field access".to_string(),
                        ty: other.clone(),
                    },
                    typed_obj.span(),
                );
                return Err(());
            }
        };
        let entry = &self.structs[info.id.0 as usize];
        let Some(idx) = entry.field_index(&field) else {
            let struct_name = info.name.to_string();
            let obj_span = typed_obj.span();
            self.add_error(
                TypeckErrorKind::UnknownField { struct_name, field },
                obj_span,
            );
            return Err(());
        };
        let field_ty = match app_args {
            Some(args) => substitute_params(&entry.fields[idx].1, &args),
            None => entry.fields[idx].1.clone(),
        };
        let obj_span = typed_obj.span();
        Ok(TypedExprHir::Field {
            obj: Box::new(typed_obj),
            field_idx: idx as u16,
            ty: field_ty,
            span: obj_span,
        })
    }

    /// Type check a struct literal `Name { field: expr, ... }` (0.0.3 V02)
    /// or `Name[Type, ...] { field: expr, ... }` (0.1.1 G-T09/D4).
    ///
    /// The field set must match the declaration exactly (missing →
    /// `MissingField`, unknown → `UnknownField`; duplicates are already
    /// rejected by the parser). For a parameterized struct the explicit
    /// type-argument list is checked against `type_params` (same arity rule
    /// as `build_struct_app`), then substituted into the declared field
    /// types and re-sealed with the D6 storable discipline. Field types
    /// unify exactly (0.0.1 rule) and each initializer is a consuming
    /// position (bare owned values need `move` / `clone`). Initializers keep
    /// source order, paired with their declaration-order index for lowering's
    /// reorder.
    fn typeck_struct_lit(
        &mut self,
        name: String,
        type_args: Vec<ast::Type>,
        inits: Vec<(String, ExprHir)>,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let Some(&sid) = self.struct_by_name.get(&name) else {
            self.add_error(TypeckErrorKind::UnknownStruct { name }, span);
            return Err(());
        };
        let entry = self.structs[sid.0 as usize].clone();
        let field_skeleton: Vec<Type> = entry.fields.iter().map(|(_, ty, _)| ty.clone()).collect();
        let struct_ty = if type_args.is_empty() {
            // Monomorphic form (also rejects a bare parameterized struct:
            // its declared field skeletons carry `Param(i)` and cannot be
            // matched by a concrete initializer).
            if !entry.type_params.is_empty() {
                self.add_error(
                    TypeckErrorKind::TypeConstructorNeedsArgs {
                        name: name.clone(),
                        expected: entry.type_params.len(),
                        found: 0,
                    },
                    span,
                );
                return Err(());
            }
            Type::Struct(Box::new(StructInfo {
                id: sid,
                name: name.clone().into_boxed_str(),
                copy: entry.copy,
                type_param_count: 0,
                field_skeleton,
                back_edge: false,
            }))
        } else {
            // One construction path for every `StructApp` use: arity check,
            // argument conversion, D6 storable seal on substituted fields and
            // `StructInfo` assembly are shared with `convert_type`'s
            // `Pair[int, string]` type annotation.
            let ty = self.build_struct_app(sid, &name, &type_args, span);
            if matches!(ty, Type::Unsupported(_)) {
                return Err(());
            }
            ty
        };
        let declared: Vec<(String, Type)> = match &struct_ty {
            Type::StructApp(_, args) => entry
                .fields
                .iter()
                .map(|(n, ty, _)| (n.clone(), substitute_params(ty, args)))
                .collect(),
            _ => entry
                .fields
                .iter()
                .map(|(n, ty, _)| (n.clone(), ty.clone()))
                .collect(),
        };

        // No unknown fields.
        for (fname, _) in &inits {
            if !declared.iter().any(|(n, _)| n == fname) {
                self.add_error(
                    TypeckErrorKind::UnknownField {
                        struct_name: name.clone(),
                        field: fname.clone(),
                    },
                    span,
                );
                return Err(());
            }
        }
        // Every declared field present exactly once (the parser rejects
        // duplicates; a >1 count here would be an invariant break).
        for (dn, _) in &declared {
            let count = inits.iter().filter(|(n, _)| n == dn).count();
            if count == 0 {
                self.add_error(
                    TypeckErrorKind::MissingField {
                        struct_name: name.clone(),
                        field: dn.clone(),
                    },
                    span,
                );
                return Err(());
            }
            debug_assert_eq!(count, 1, "parser rejects duplicate fields in literals");
        }

        // Type each initializer against its declared field type.
        let mut typed_inits = Vec::with_capacity(inits.len());
        for (fname, fexpr) in inits {
            let idx = declared.iter().position(|(n, _)| *n == fname);
            let Some(idx) = idx else {
                // Unreachable: unknown fields were rejected above.
                unreachable!("field `{fname}` was validated against the declaration")
            };
            let fty = declared[idx].1.clone();
            let typed = self.typeck_expr(fexpr, Some(&fty))?;
            if let Err(e) = unify(&fty, &typed.ty(), typed.span()) {
                self.add_error(e.kind, e.span);
                return Err(());
            }
            self.reject_bare_owned_arg(&typed, typed.span())?;
            typed_inits.push((idx as u16, typed));
        }

        Ok(TypedExprHir::StructLit {
            struct_id: sid,
            inits: typed_inits,
            ty: struct_ty,
            hir_id,
            span,
        })
    }

    /// Type check `channel<T>(capacity)` constructor (0.0.4 T07).
    ///
    /// The capacity expression must be an `int`. The element type `T` is
    /// taken from the type annotation in the constructor and must be a valid
    /// type (not a type variable, not a `ref` type). The result is a
    /// non-Copy, move-only `channel<T>` value.
    fn typeck_channel_new(
        &mut self,
        ty: Type,
        capacity: ExprHir,
        _hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        // Validate the payload type: must be a concrete type, no type vars.
        // Reject `ref T` inside channel payloads (would violate D4).
        if let Type::Ref(_) = &ty {
            self.add_error(
                TypeckErrorKind::InvalidOperand {
                    op: "channel payload".to_string(),
                    ty: ty.clone(),
                },
                span,
            );
            return Err(());
        }
        if matches!(&ty, Type::Var(_)) {
            self.add_error(
                TypeckErrorKind::UnsupportedFeature {
                    feature: "type variable in channel payload".to_string(),
                },
                span,
            );
            return Err(());
        }

        // Type-check capacity expression (must be int).
        let typed_cap = self.typeck_expr(capacity, Some(&Type::Int))?;
        if !matches!(typed_cap.ty(), Type::Int) {
            self.add_error(
                TypeckErrorKind::TypeMismatch {
                    expected: Type::Int,
                    found: typed_cap.ty(),
                },
                typed_cap.span(),
            );
            return Err(());
        }

        Ok(TypedExprHir::ChannelNew {
            capacity: Box::new(typed_cap),
            payload_ty: ty,
            span,
        })
    }

    /// Type check a field assignment `p.f = expr` (0.0.3 V02, D2).
    ///
    /// The target must be a struct binding (local, global, or by-value
    /// parameter — the resolver rejects `ref` parameters). Writing a field
    /// does not rebind `p`, so immutability of `p` is not required (same
    /// rule as `deref b = v`). The RHS is a consuming position.
    fn typeck_assign_field(
        &mut self,
        place: FieldPlace,
        rhs: ExprHir,
        hir_id: HirId,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let FieldPlace {
            obj_name,
            binding_id: obj_binding_id,
            field,
        } = place;
        let obj_ty = self.lookup_type(&obj_name, span)?;
        // 0.1.1 G-T09 (D4): a parameterized struct binding (`Pair<int,
        // string>`) is a legal field-write target too — mirror `typeck_field`'s
        // use-site substitution so reads and writes agree on the field type.
        let (info, app_args) = match obj_ty {
            Type::Struct(info) => (info, None),
            Type::StructApp(info, args) => (info, Some(args)),
            other => {
                self.add_error(
                    TypeckErrorKind::InvalidOperand {
                        op: "field assignment".to_string(),
                        ty: other,
                    },
                    span,
                );
                return Err(());
            }
        };

        let entry = &self.structs[info.id.0 as usize];
        let Some(idx) = entry.field_index(&field) else {
            let struct_name = info.name.to_string();
            self.add_error(TypeckErrorKind::UnknownField { struct_name, field }, span);
            return Err(());
        };
        let field_ty = match app_args {
            Some(args) => substitute_params(&entry.fields[idx].1, &args),
            None => entry.fields[idx].1.clone(),
        };

        // 0.0.4 T03 (D5): a field write mutates the global's storage in
        // place. `global_ids` is exact — a local shadow has its own id.
        if self.in_async_context() && self.global_ids.contains(&obj_binding_id) {
            self.add_error(
                TypeckErrorKind::AsyncGlobalWrite {
                    name: obj_name.clone(),
                },
                span,
            );
            return Err(());
        }

        let typed_rhs = self.typeck_expr(rhs, Some(&field_ty))?;
        if let Err(e) = unify_assign(&field_ty, &typed_rhs.ty(), typed_rhs.span()) {
            self.add_error(e.kind, e.span);
            return Err(());
        }
        self.reject_bare_owned_arg(&typed_rhs, typed_rhs.span())?;

        Ok(TypedExprHir::AssignField {
            obj_name,
            obj_binding_id,
            field_idx: idx as u16,
            rhs: Box::new(typed_rhs),
            ty: Type::Unit,
            hir_id,
            span,
        })
    }

    /// Type check an `as` cast expression (0.0.2 U13).
    ///
    /// 0.0.2 whitelist: only scalar (int/float/bool) → string is allowed.
    /// All other casts are rejected with `UnsupportedCast`.
    fn typeck_cast(
        &mut self,
        inner: ExprHir,
        target: ast::Type,
        span: Span,
    ) -> Result<TypedExprHir, ()> {
        let typed_inner = self.typeck_expr(inner, None)?;
        let target_ty = self.convert_type(&target, span);

        // 0.1.0 board A (D8): a tuple cannot be stringified — the
        // dedicated `ToStrUnsupported` kind (the 0.0.6 enum posture)
        // names the tuple specifically, rather than the generic
        // `UnsupportedCast` whitelist below.
        if matches!(typed_inner.ty(), Type::Tuple(_)) && matches!(target_ty, Type::String) {
            self.add_error(
                TypeckErrorKind::ToStrUnsupported {
                    ty: typed_inner.ty(),
                },
                span,
            );
            return Err(());
        }

        // 0.0.2 whitelist: only int/float/bool → string.
        let valid = matches!(typed_inner.ty(), Type::Int | Type::Float | Type::Bool)
            && matches!(target_ty, Type::String);
        if !valid {
            self.add_error(
                TypeckErrorKind::UnsupportedCast {
                    from: typed_inner.ty(),
                    to: target_ty,
                },
                span,
            );
            return Err(());
        }

        Ok(TypedExprHir::Cast(Box::new(typed_inner), span))
    }

    /// Look up the type of a variable.
    ///
    /// Order matters: the **innermost scope wins**, then function signatures
    /// (a bare function/builtin identifier used as a value), then imported
    /// globals. The resolver resolved this ident against its own scopes — a
    /// parameter or local shadowing a function name must keep the local's
    /// type here too. Checking `func_signatures` first instead made any
    /// local/param that shares a name with a *user function* resolve to the
    /// function's type — including across modules, where the program-wide
    /// signature map sees the root crate's bare names while the std module's
    /// `min(a, b)`-style parameters are perfectly legal locals
    /// (`std.num.min`'s `a < b` broke under a user `async func b`).
    fn lookup_type(&mut self, name: &str, span: Span) -> Result<Type, ()> {
        // First check the scope chain (innermost binding shadows everything).
        if let Some(binding) = self.scopes.get(name) {
            // Look up the type from our binding_types map
            if let Some(ty) = self.binding_types.get(&binding.id) {
                return Ok(ty.clone());
            }
            // The resolver should have registered every binding with
            // a type; reaching this means the resolver and typeck
            // disagree — treat as a compiler bug, never silently
            // invent a type.
            self.add_error(
                TypeckErrorKind::InternalError {
                    message: format!("no recorded type for binding `{name}`"),
                },
                span,
            );
            return Err(());
        }

        // Then check function signatures
        if let Some((params, ret)) = self.func_signatures.get(name) {
            return Ok(Type::Func(params.clone(), Box::new(ret.clone())));
        }

        // Fall back to globals collected in a first pass so that
        // imported globals (e.g. `net.answer`) resolve by their
        // mangled name. 0.0.3 V05.
        if let Some(ty) = self.global_types.get(name) {
            return Ok(ty.clone());
        }
        self.add_error(
            TypeckErrorKind::UndefinedVariable {
                name: name.to_string(),
            },
            span,
        );
        Err(())
    }
}

/// Render a field/index-access chain as a source-shaped path (`o.name`,
/// `w.payload`, `a[i]`) for error messages; other shapes degrade to
/// `<expr>`.
fn hir_field_path(expr: &ExprHir) -> String {
    match expr {
        ExprHir::Field(obj, field) => format!("{}.{}", hir_field_path(obj), field),
        ExprHir::Index(arr, idx, _) => format!("{}[{}]", hir_field_path(arr), hir_field_path(idx)),
        ExprHir::Ident { name, .. } => name.clone(),
        // Literal subscripts render as themselves so `move s[0]` reads as
        // `s[0]`, not `s[<expr>]`.
        ExprHir::Int(n, _) => n.to_string(),
        ExprHir::Float(f, _) => f.to_string(),
        ExprHir::Bool(b, _) => b.to_string(),
        ExprHir::Str(s, _) => format!("\"{s}\""),
        _ => "<expr>".to_string(),
    }
}

/// Render a tuple's element types as a source-shaped name (`(int, string)`)
/// for tuple error messages (0.1.0 board A, A-T07). Only element types are
/// shown — the elements always carry full detail.
fn tuple_type_name(elems: &[Type]) -> String {
    let inner: Vec<String> = elems.iter().map(|t| t.name_with(true)).collect();
    format!("({})", inner.join(", "))
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}
