//! Resolver error types.

use crate::lexer::Span;
use std::fmt;

/// A single resolution error with span and kind.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveError {
    pub kind: ResolveErrorKind,
    pub span: Span,
}

impl ResolveError {
    pub fn new(kind: ResolveErrorKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Kinds of resolution errors.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolveErrorKind {
    /// Variable used before declaration (or not visible from this scope).
    UndeclaredVariable {
        name: String,
    },
    /// Assignment to an immutable variable or const.
    AssignToImmutable {
        name: String,
    },
    /// Assignment target is not a simple identifier (e.g., `f() = 1`).
    InvalidAssignmentTarget,
    /// 0.0.3 V05: a qualified path reached a private item in another module.
    PrivateAccess {
        item: String,
        module: String,
    },
    /// 0.0.3 V05: an `import` path named a module with no matching file.
    ModuleNotFound {
        path: String,
        tried: Vec<String>,
    },
    /// 0.0.3: two files resolved to the same absolute module path. With a
    /// dependency graph this means two crates contributed a module of the
    /// same name, or a crate was registered twice.
    DuplicateModule {
        path: String,
        /// The file that lost the collision.
        file: String,
        /// The file that claimed the path first.
        first: String,
    },
    /// 0.0.3: a module imported a path that resolves inside another crate —
    /// a dependency reaching into the depending project, or the reverse.
    CrossCrateImport {
        path: String,
        /// Name of the crate doing the importing (empty = the root crate).
        crate_name: String,
        /// Name of the crate that actually owns the module.
        owner: String,
    },
    /// 0.0.3 V05: the import graph contains a cycle.
    CircularImport {
        cycle: Vec<String>,
    },
    /// Shadowing with mismatched mutability (DESIGN.md §4.3).
    ShadowingMutabilityMismatch {
        outer_mutable: bool,
        inner_mutable: bool,
    },
    /// Type annotation on an assignment (only first bindings may annotate,
    /// DESIGN.md §3.5).
    TypeAnnotationOnAssignment,
    /// A name is already bound in the same scope (DESIGN.md §3.5: `const`
    /// re-binding, duplicate `func`, duplicate parameters, ...).
    /// Carries the first declaration's span for diagnostics.
    DuplicateBinding {
        name: String,
        first_span: Span,
    },
    /// A destructuring statement mixes names that are already bound with new
    /// names (0.1.0 board A, D12): `(a, b) = expr;` is either a binding (all
    /// names new) or an assignment (all names pre-bound), never both. Carries
    /// one name of each kind so the message can say which is which; the
    /// error's span covers the whole statement.
    DestructureMixedNewExisting {
        existing: String,
        fresh: String,
    },
    /// `ref T` used in a type position other than a function parameter
    /// (0.0.2 U05, DESIGN §10.4): locals, globals, return types, nested
    /// `ref ref T`, or inside composite types. `context` names the offending
    /// position; the error's span points at the type annotation.
    RefNotAllowedHere {
        context: &'static str,
    },
    /// A new binding re-declares the name of a `ref` parameter in scope
    /// (0.0.2 U05, DESIGN §10.4): borrows are read-only, so `s = …` at a
    /// ref parameter would silently shadow the borrow instead of writing
    /// through it — flagged rather than shadowed.
    AssignToRefParam {
        name: String,
    },
    /// 0.0.5 T02 (D2): the operand of `addr` is not a place with a storage
    /// slot (a call result, a literal, a deeper-than-one-level path, ...).
    /// Only locals/globals, one-level fields/elements of those, and box
    /// interiors (`deref b`) are addressable.
    AddrOfInvalidPlace,
    /// 0.0.5 T02: `addr` of an immutable binding (const, or an immutable
    /// base for a field/element). A write through the resulting pointer
    /// would bypass the immutability check, so the address itself is
    /// rejected — the static check ptr writes cannot see.
    AddrOfImmutable {
        name: String,
    },
    /// 0.0.5 T02: `addr` of (part of) a `ref` parameter. The borrow is
    /// read-only (DESIGN §10.4); a pointer would extend the write path
    /// past the borrow's lifetime and read-only guarantee.
    AddrOfRefParam {
        name: String,
    },
    /// 0.0.8 T04 (D3): a two-part curried *body* line whose signature line
    /// has not been seen at its position. The signature must precede the
    /// body (order is enforced, D3) and must be in the same module.
    BodyWithoutSignature {
        name: String,
    },
    /// 0.0.8 T04 (D3): a two-part curried *signature* line never matched by
    /// a body line in the same module.
    SignatureWithoutBody {
        name: String,
    },
    /// 0.0.8 T04 (D3): the signature's parameter chain length (the number
    /// of arrows) disagrees with the body's parameter count.
    SignatureArityMismatch {
        name: String,
        /// Parameter count declared by the signature's arrow chain.
        sig_params: usize,
        /// Parameter count written on the body line.
        body_params: usize,
    },
    /// 0.0.10 T01/T02 (D2): a declaration uses a builtin name the language
    /// reserves. `Result` is declared in `std.result` and cannot be
    /// shadowed or re-declared (`enum Result` outside `std.result`, T01);
    /// `Ok` / `Err` are the prelude constructor names and cannot be
    /// shadowed either (T02, `check_reserved_binding_name`). For `Result`
    /// the verdict is unchanged from 0.0.10's predecessor, where the
    /// `Result` keyword made an `enum Result` a parse error — the parity
    /// rationale lives canonically at `collect_enums` in
    /// `resolver/mod.rs`. For `Ok` / `Err` the rejection is a recorded
    /// behavior change; the canonical rationale lives at
    /// `check_reserved_binding_name` (the flip is recorded in the T02
    /// as-built notes).
    /// 0.1.1 G-T06 (D1): a duplicate declaration-local type parameter
    /// (`func f<T, T>(…)`). Same rule as every other name collision:
    /// the first occurrence wins, the error points at the duplicate.
    DuplicateTypeParam {
        name: String,
        /// The span of the first (winning) occurrence.
        first_span: Span,
    },
    /// 0.1.1 G-T06 (D7): a bare generic *function* name used where a value
    /// is required (`func id<T>(x: T) → T; let g = id;` — `id` is not a
    /// value, it is a family). Instantiated values (`id[int]`) are allowed;
    /// the check is on the bare identifier reaching a value position.
    GenericFunctionValueNeedsArgs {
        name: String,
    },
    /// 0.1.1 G-T06 (D9): a two-part curried signature/body pair disagrees
    /// on the *type-parameter count* (`id<T, U> : …` vs `func id(x, y) {
    /// … }`). The value-parameter count is already checked by
    /// `SignatureArityMismatch`; this is the type-parameter half of D9.
    SignatureTypeParamMismatch {
        name: String,
        /// Type-parameter count declared on the signature half.
        sig_type_params: usize,
        /// Type-parameter count on the body half (always 0 today — the
        /// parser puts `type_params` on the signature, not the body).
        body_type_params: usize,
    },
    ReservedBuiltinName {
        name: String,
    },
    /// 0.1.2 S-T02 (PLAN D1): two `shape` declarations in one module share
    /// a name. Shape names live in one module-level declaration scope, so
    /// the collision rule mirrors `DuplicateTypeParam` (0.1.1 G-T06): the
    /// first declaration wins, the error points at the repeat.
    DuplicateShape {
        name: String,
        /// The span of the first (winning) declaration.
        first_span: Span,
    },
    /// 0.1.2 S-T02 (PLAN D1): two signature lines in one `shape` body share
    /// a method name (`shape Show { func show(self): string; func show(self):
    /// int; }`). One name per method, the same flat-namespace rule.
    DuplicateShapeMethod {
        shape: String,
        method: String,
        /// The span of the first (winning) signature line.
        first_span: Span,
    },
    /// 0.1.2 S-T02 (PLAN D2): a `conform` names a shape that no `shape`
    /// declaration in the current module provides.
    UnknownShape {
        name: String,
    },
    /// 0.1.2 S-T02 (PLAN D2): the same shape is implemented twice for the
    /// same target type (`conform int Show` twice). Two implementations
    /// would make a method call ambiguous.
    DuplicateConform {
        shape: String,
        target: String,
        /// The span of the first (winning) declaration.
        first_span: Span,
    },
    /// 0.1.2 S-T02 (PLAN D2): a `conform` applies a shape that takes no type
    /// parameters (`conform int Show[string]`) or applies it with the wrong
    /// argument count.
    ShapeTypeArgMismatch {
        shape: String,
        /// Type parameters the shape declares.
        declared: usize,
        /// Type arguments written at the `conform` site.
        written: usize,
    },
    /// 0.1.3 C-T01: closure syntax parses (AST shape only); semantic
    /// 0.1.3 C-T02: a closure captures a `ref` binding across its
    /// boundary. Borrow capture is forbidden (0.0.4 ownership boundary).
    RefCapturedByClosure {
        name: String,
    },
    /// 0.1.3 C-T02: a closure captures a binding whose name does not
    /// resolve to any declaration in enclosing scope.
    UnknownCapture {
        name: String,
    },
}

impl fmt::Display for ResolveErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveErrorKind::UndeclaredVariable { name } => {
                write!(f, "undeclared variable `{}`", name)
            }
            ResolveErrorKind::AssignToImmutable { name } => {
                write!(f, "cannot assign to immutable variable `{}`", name)
            }
            ResolveErrorKind::InvalidAssignmentTarget => {
                write!(f, "invalid assignment target")
            }
            ResolveErrorKind::PrivateAccess { item, module } => {
                write!(
                    f,
                    "`{item}` is private to module `{module}` (mark it `pub` to expose it)"
                )
            }
            ResolveErrorKind::ModuleNotFound { path, tried } => {
                write!(f, "module not found: {path}")?;
                if !tried.is_empty() {
                    write!(f, " (tried {})", tried.join(", "))?;
                }
                Ok(())
            }
            ResolveErrorKind::DuplicateModule { path, file, first } => {
                write!(
                    f,
                    "duplicate module `{path}`: `{file}` collides with `{first}`"
                )
            }
            ResolveErrorKind::CrossCrateImport {
                path,
                crate_name,
                owner,
            } => {
                let importer = if crate_name.is_empty() {
                    "this crate".to_string()
                } else {
                    format!("crate `{crate_name}`")
                };
                let owning = if owner.is_empty() {
                    "this crate".to_string()
                } else {
                    format!("crate `{owner}`")
                };
                write!(
                    f,
                    "{importer} cannot import `{path}`: {owning} already depends on \
                     {importer}, so the dependency would be circular"
                )
            }
            ResolveErrorKind::CircularImport { cycle } => {
                write!(f, "circular import: {}", cycle.join(" → "))
            }
            ResolveErrorKind::ShadowingMutabilityMismatch {
                outer_mutable,
                inner_mutable,
            } => {
                write!(
                    f,
                    "shadowing must preserve mutability: outer is {}, inner is {}",
                    if *outer_mutable {
                        "mutable"
                    } else {
                        "immutable"
                    },
                    if *inner_mutable {
                        "mutable"
                    } else {
                        "immutable"
                    }
                )
            }
            ResolveErrorKind::TypeAnnotationOnAssignment => {
                write!(f, "type annotation not allowed on assignment")
            }
            ResolveErrorKind::DuplicateBinding { name, .. } => {
                write!(f, "duplicate declaration of `{}` in same scope", name)
            }
            ResolveErrorKind::DestructureMixedNewExisting { existing, fresh } => {
                write!(
                    f,
                    "destructuring mixes the already-bound `{existing}` with the new \
                     `{fresh}`: a destructuring statement either binds every name or \
                     assigns every name; split it into two statements"
                )
            }
            ResolveErrorKind::RefNotAllowedHere { context } => {
                write!(
                    f,
                    "`ref` type is not allowed in {context}: borrows are \
                     only accepted as function parameters (`func f(x: ref T)`, \
                     0.0.2); locals, globals and return types must own their \
                     values"
                )
            }
            ResolveErrorKind::AssignToRefParam { name } => {
                write!(
                    f,
                    "cannot assign to `ref` parameter `{name}` — a borrow is \
                     read-only; help: the `ref` parameter shadows the caller's \
                     value, rebind a fresh local with a different name instead"
                )
            }
            ResolveErrorKind::AddrOfInvalidPlace => {
                write!(
                    f,
                    "`addr` needs a place with a storage slot — a local or \
                     global, a one-level field/element of one, or a box \
                     interior (`deref b`)"
                )
            }
            ResolveErrorKind::AddrOfImmutable { name } => {
                write!(
                    f,
                    "cannot take the address of immutable binding `{name}` — \
                     writing through the pointer would bypass the \
                     immutability check; help: bind a mutable copy and take \
                     its address"
                )
            }
            ResolveErrorKind::AddrOfRefParam { name } => {
                write!(
                    f,
                    "cannot take the address of `ref` parameter `{name}` — \
                     a borrow is read-only and a pointer would outlive the \
                     write protection it provides"
                )
            }
            ResolveErrorKind::BodyWithoutSignature { name } => {
                write!(
                    f,
                    "body line for `{name}` has no preceding signature line — \
                     a two-part declaration starts with `{name}: <arrow type>` \
                     above its body"
                )
            }
            ResolveErrorKind::SignatureWithoutBody { name } => {
                write!(
                    f,
                    "signature `{name}` has no matching body line — add \
                     `{name}(params) {{ ... }}` below it"
                )
            }
            ResolveErrorKind::SignatureArityMismatch {
                name,
                sig_params,
                body_params,
            } => {
                write!(
                    f,
                    "signature `{name}` declares {sig_params} parameter{} but \
                     its body takes {body_params} — the arrow count in the \
                     signature must equal the body's parameter count",
                    if *sig_params == 1 { "" } else { "s" }
                )
            }
            ResolveErrorKind::DuplicateTypeParam {
                name,
                first_span: _,
            } => {
                write!(
                    f,
                    "duplicate type parameter `{name}` — each type parameter \
                     must have a distinct name within one declaration"
                )
            }
            ResolveErrorKind::GenericFunctionValueNeedsArgs { name } => {
                write!(
                    f,
                    "`{name}` is a generic function — pass its type arguments \
                     to use it as a value (e.g. `{name}[int]`); a bare generic \
                     function name is not a value"
                )
            }
            ResolveErrorKind::SignatureTypeParamMismatch {
                name,
                sig_type_params,
                ..
            } => {
                write!(
                    f,
                    "curried signature `{name}` declares {sig_type_params} type \
                     parameter{plural} — curried body lines cannot write type \
                     parameters (0.1.1 limitation); drop the `<...>` list or \
                     write the function as a single-line `func` instead",
                    plural = if *sig_type_params == 1 { "" } else { "s" }
                )
            }
            ResolveErrorKind::ReservedBuiltinName { name } => {
                write!(
                    f,
                    "`{name}` is a builtin name (declared in `std.result`) and \
                     cannot be shadowed — choose a different name"
                )
            }
            ResolveErrorKind::DuplicateShape { name, .. } => {
                // The kind name leads, the same way `MonomorphizationLimit`
                // does (typeck/error.rs): the e2e invalid fixtures pin the
                // error kind by name, and a resolver error is the only place
                // it can appear.
                write!(
                    f,
                    "DuplicateShape: shape `{name}` is declared more than once \
                     in this module — one declaration per shape name"
                )
            }
            ResolveErrorKind::DuplicateShapeMethod { shape, method, .. } => {
                write!(
                    f,
                    "shape `{shape}` declares method `{method}` more than once — \
                     one signature per method name"
                )
            }
            ResolveErrorKind::UnknownShape { name } => {
                write!(
                    f,
                    "`conform` names shape `{name}`, which is not declared in \
                     this module — declare it with `shape {name} {{ … }}`"
                )
            }
            ResolveErrorKind::DuplicateConform { shape, target, .. } => {
                write!(
                    f,
                    "shape `{shape}` is already implemented for `{target}` — \
                     one `conform` per shape and target type"
                )
            }
            ResolveErrorKind::ShapeTypeArgMismatch {
                shape,
                declared,
                written,
            } => {
                write!(
                    f,
                    "shape `{shape}` takes {declared} type parameter{plural} but \
                     `conform` applies {written}",
                    plural = if *declared == 1 { "" } else { "s" }
                )
            }
            ResolveErrorKind::RefCapturedByClosure { name } => {
                write!(
                    f,
                    "closure captures `ref` binding `{name}` — borrows may \
                     not cross a closure boundary"
                )
            }
            ResolveErrorKind::UnknownCapture { name } => {
                write!(
                    f,
                    "closure captures unknown binding `{name}` — declare it in the enclosing scope before the closure"
                )
            }
        }
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error: {}", self.kind)
    }
}
