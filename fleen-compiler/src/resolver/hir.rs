//! HIR (High-level Intermediate Representation) for Fleen.
//!
//! The HIR is the output of the Resolver: AST with all names resolved to binding IDs.
//! Every identifier/reference is linked to its declaration via `BindingId`.

use crate::lexer::Span;
use crate::parser::ast::*;
use std::fmt;

/// Unique ID for a HIR node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HirId(pub u32);

impl fmt::Display for HirId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "hir#{}", self.0)
    }
}

/// Unique ID for a binding (variable, const, function, parameter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindingId(pub u32);

impl fmt::Display for BindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bind#{}", self.0)
    }
}

/// Top-level HIR program.
#[derive(Debug, Clone, PartialEq)]
pub struct Hir {
    pub items: Vec<HirItem>,
    /// Top-level struct declarations, in declaration order (0.0.3 V02).
    /// Kept out of `items`: structs are a type-table input for typeck, not
    /// executable code.
    pub structs: Vec<StructDeclHir>,
    /// Top-level enum declarations, in declaration order (0.0.6 T03).
    /// Kept out of `items`: enums are a type-table input for typeck (T04),
    /// not executable code. Variant payload types stay in AST form.
    pub enums: Vec<EnumDeclHir>,
    /// 0.1.2 S-T02 (PLAN D1): top-level `shape` declarations, in declaration
    /// order. Kept out of `items`: a shape is a type-level interface, not
    /// executable code — typeck (S-T03) consumes it for bounds and
    /// method-call resolution.
    pub shapes: Vec<ShapeDeclHir>,
    /// 0.1.2 S-T02 (PLAN D2): top-level `conform` declarations, in
    /// declaration order, with their target type and shape reference
    /// resolved. Each carries the resolved implementation functions.
    pub conforms: Vec<ConformDeclHir>,
    pub span: Span,
}

/// A resolved `shape` declaration (0.1.2 S-T02). Method signatures stay in
/// AST form: they are a type-level input, not executable code.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeDeclHir {
    pub name: String,
    /// Declaration-local type-parameter names in declaration order
    /// (empty for a monomorphic shape).
    pub type_params: Vec<String>,
    pub methods: Vec<ShapeMethod>,
    pub span: Span,
}

/// A resolved `conform` declaration (0.1.2 S-T02): `target` and `shape`
/// are resolved (`shape_args` carries the resolved type arguments), and
/// `methods` are the ordinary resolved functions.
#[derive(Debug, Clone, PartialEq)]
pub struct ConformDeclHir {
    pub target: Type,
    pub shape: String,
    pub shape_args: Vec<Type>,
    pub methods: Vec<FuncDeclHir>,
    pub span: Span,
}

/// One resolved shape bound on a type parameter (0.1.2 S-T03, PLAN D3):
/// `T: Show` or `T: Eq[int]`. The shape name is mangled; the type
/// arguments are resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeParamBoundHir {
    pub shape: String,
    pub args: Vec<Type>,
    pub span: Span,
}

/// Top-level item in HIR.
#[derive(Debug, Clone, PartialEq)]
pub enum HirItem {
    Import(ImportDeclHir),
    Decl(DeclHir),
    Expr(ExprHir),
    /// Top-level `break` statement (0.0.9 T03, D4). No names to resolve —
    /// the span rides through for typeck's `BreakOutsideLoop` (no loop can
    /// enclose a top-level item).
    Break(Span),
    /// Top-level `continue` statement (0.0.9 T03, D4). Same shape as
    /// [`HirItem::Break`].
    Continue(Span),
}

/// Import declaration in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDeclHir {
    pub path: Vec<String>,
    pub span: Span,
}

/// Declaration in HIR. Struct declarations never appear here: they are
/// collected into `Hir::structs` by the resolver (a type-table input for
/// typeck, not executable code).
#[derive(Debug, Clone, PartialEq)]
pub enum DeclHir {
    Func(FuncDeclHir),
    Var(VarBindingHir),
    Const(ConstDeclHir),
}

/// Struct declaration in HIR (0.0.3 V02). Field types stay in their AST
/// form; typeck converts them once its struct table is built.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDeclHir {
    pub name: String,
    pub fields: Vec<StructFieldHir>,
    pub span: Span,
    /// Declaration-local type-parameter names in declaration order
    /// (0.1.1 G-T04/D1; empty for a monomorphic struct). G-T06
    /// registers them declaration-locally; typeck resolves a field
    /// type's bare `T` to `Type::Param(i)` by this order.
    pub type_params: Vec<String>,
    /// Per-type-parameter shape bounds, parallel to `type_params` (0.1.2
    /// S-T03, PLAN D3).
    pub type_param_bounds: Vec<Vec<TypeParamBoundHir>>,
}
/// One struct field in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct StructFieldHir {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

/// A generic call or value suffix in HIR (0.1.1 G-T04/D2, resolved by
/// G-T06). The type arguments are already resolved to `Type`; the base is
/// an `ExprHir` (typically `Ident`). G-T07's monomorphization pass
/// consumes this node; before G-T07 the node stays opaque.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprGenericArgsHir {
    pub base: Box<ExprHir>,
    pub type_args: Vec<Type>,
    pub span: Span,
}

/// Function declaration in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct FuncDeclHir {
    pub name: String,
    pub params: Vec<ParamHir>,
    pub ret_type: Option<Type>,
    pub body: FuncBodyHir,
    pub hir_id: HirId,
    pub span: Span,
    /// `async func` (0.0.4 F1): caller sees `Future<T>`, body returns `T`.
    pub is_async: bool,
    /// `unsafe func` (0.0.5 T02, D3): the body may contain unsafe ops
    /// (`addr`, ptr read/write). Consumed by typeck's context tracking (T03).
    pub is_unsafe: bool,
    /// `trusted func` (0.0.5 T02, D3): the author attests the body is safe
    /// despite containing unsafe ops. Consumed by typeck (T03).
    pub is_trusted: bool,
    /// Declaration-local type-parameter names in declaration order
    /// (0.1.1 G-T04/D1; empty for a monomorphic func). G-T06 registers
    /// them in the declaration-local scope; G-T07 consumes them for
    /// monomorphization.
    pub type_params: Vec<String>,
    /// Per-type-parameter shape bounds, parallel to `type_params` (0.1.2
    /// S-T03, PLAN D3). `type_param_bounds[i]` holds the bounds on
    /// `type_params[i]`.
    pub type_param_bounds: Vec<Vec<TypeParamBoundHir>>,
}

/// Function parameter in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamHir {
    pub name: String,
    pub ty: Type,
    pub binding_id: BindingId,
    pub hir_id: HirId,
    pub span: Span,
}

/// Function body in HIR.
#[derive(Debug, Clone, PartialEq)]
pub enum FuncBodyHir {
    SingleExpr(Box<ExprHir>),
    Block(BlockHir),
}

/// Variable binding in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct VarBindingHir {
    pub name: String,
    pub ty: Option<Type>,
    pub init: Box<ExprHir>,
    pub binding_id: BindingId,
    pub hir_id: HirId,
    pub span: Span,
}

/// Const declaration in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDeclHir {
    pub name: String,
    pub ty: Option<Type>,
    pub init: Box<ExprHir>,
    pub binding_id: BindingId,
    pub hir_id: HirId,
    pub span: Span,
}

/// Enum declaration in HIR (0.0.6 T03, extended 0.0.7 T01/T03 prep).
/// `type_params` are the declaration-local type-parameter names in
/// declaration order (empty for a monomorphic enum); `type_param_count` is
/// their count. Typeck (T04) needs the ordered names to resolve a bare
/// payload reference like the `T` of `Some(T)` to `Type::Param(i)`.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumDeclHir {
    pub name: String,
    pub type_params: Vec<String>,
    /// Per-type-parameter shape bounds, parallel to `type_params` (0.1.2
    /// S-T03, PLAN D3).
    pub type_param_bounds: Vec<Vec<TypeParamBoundHir>>,
    pub variants: Vec<EnumVariantHir>,
    pub span: Span,
    pub is_pub: bool,
}

/// One enum variant in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariantHir {
    pub name: String,
    pub payload_types: Vec<Type>,
    pub span: Span,
}

/// Statement in HIR.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum StmtHir {
    Decl(DeclHir),
    Expr(Box<ExprHir>, bool), // bool = has_semicolon
    /// `break` statement (0.0.9 T03, D4): no names to resolve; the span
    /// rides through for typeck's loop-context check.
    Break(Span),
    /// `continue` statement (0.0.9 T03, D4). Same shape as [`StmtHir::Break`].
    Continue(Span),
    /// `(a, b) = expr;` — destructuring binding or assignment (0.1.0 board A,
    /// A-T05 shaping, `mode` classified in A-T06). The resolved pattern holds
    /// either the fresh bindings (`DestructureMode::Bind`, D11) or the
    /// pre-bound targets (`DestructureMode::Assign`, D12); the pattern typeck
    /// and the per-element lowering are A-T08 / A-T12 respectively (the
    /// construction opcodes are A-T10).
    Destructure {
        pattern: Box<PatternHir>,
        value: Box<ExprHir>,
        /// Whether the pattern's names are new bindings or existing targets
        /// (D11/D12). Lowering reads this to decide between allocating fresh
        /// slots and writing the pre-bound ones (A-T12).
        mode: DestructureMode,
        span: Span,
    },
    /// Error placeholder: the statement failed to resolve (error already recorded).
    /// Keeps positions of later statements stable during error recovery.
    Error,
}

/// How a destructuring statement (`(a, b) = expr;`) uses its pattern names
/// (0.1.0 board A, D11/D12).
///
/// `Fleen` has no binding keyword (DESIGN §3), so the destructuring form is
/// classified by its names: every name new is a binding, every name already
/// bound at this position is an assignment, and a mix is
/// `DestructureMixedNewExisting`. The classification is whole-pattern, never
/// per name — one statement never both binds and assigns (D12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestructureMode {
    /// Every name is new: the statement introduces fresh bindings (D11).
    Bind,
    /// Every name is already bound here: the statement assigns to those
    /// bindings' existing slots (D12).
    Assign,
}

/// Which pattern *site* is being resolved (0.1.0 board A, A-T16 / D17).
///
/// The sites differ in what a bound name is, not in how the pattern is
/// matched: a `choose` arm and a destructuring statement bind mutable locals
/// (the statement form is D11/D33), while the `for` loop-variable slot binds
/// the immutable loop variable (0.0.3 D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternSite {
    /// A `choose` arm, or a destructuring statement: bindings are mutable.
    ChooseArm,
    /// The `for` loop-variable pattern: bindings are immutable.
    LoopBinding,
}

impl PatternSite {
    /// The mutability a binding declared at this site has.
    pub fn mutable(self) -> bool {
        match self {
            PatternSite::ChooseArm => true,
            PatternSite::LoopBinding => false,
        }
    }
}

/// Block in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockHir {
    pub stmts: Vec<StmtHir>,
    pub tail_expr: Option<Box<ExprHir>>,
    pub hir_id: HirId,
    pub span: Span,
}

/// Expression in HIR.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprHir {
    /// Assignment: `name = expr` (resolved to binding)
    Assign {
        name: String,
        binding_id: BindingId,
        rhs: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// Assignment through a box pointee: `deref b = expr` (0.0.2).
    /// `binding_id` refers to the box variable `b`; writing the pointee does
    /// not rebind `b` itself. Semantics are enforced by typeck (U04/U05).
    AssignDeref {
        name: String,
        binding_id: BindingId,
        rhs: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// Write through a pointer: `deref_ptr p = expr` (0.0.5 T02).
    /// `binding_id` refers to the pointer variable `p`; writing through the
    /// pointer does not rebind `p` itself (mirror of `AssignDeref`). The
    /// pointer type is enforced by typeck.
    AssignDerefPtr {
        name: String,
        binding_id: BindingId,
        rhs: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// Field assignment: `p.f = expr` (0.0.3 V02, one level). `binding_id`
    /// refers to the struct variable `p`; writing a field does not rebind
    /// `p` itself (mirror of `AssignDeref`). Place rules are re-asserted
    /// by typeck.
    AssignField {
        obj_name: String,
        obj_binding_id: BindingId,
        field: String,
        rhs: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// Index assignment: `a[i] = expr` (0.0.3 V03, one level — `a` must be
    /// a bare binding; any other receiver is [`ExprHir::AssignIndexNonPlace`],
    /// 0.1.0 B-T04). Writing an element does not rebind `a` itself. Bounds
    /// are a runtime concern.
    AssignIndex {
        name: String,
        binding_id: BindingId,
        index: Box<ExprHir>,
        rhs: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// A non-bare index assignment `recv[i] = expr` (0.1.0 B-T04, D14):
    /// `foo()[k]`, `p.m[k]`, `m[k][k2]`, `p.q.r[k]`, `deref_ptr p[k]`,
    /// `deref b[k]`. The resolver resolves the receiver, index and RHS but
    /// has no types, so it cannot tell a map receiver from an array one;
    /// the verdict — `MapIndexAssignNonPlace` for a map, the generic
    /// `InvalidAssignmentTarget` otherwise — is typeck's. Typeck rejects
    /// every instance, so no typed node or lowering arm exists.
    AssignIndexNonPlace {
        receiver: Box<ExprHir>,
        index: Box<ExprHir>,
        rhs: Box<ExprHir>,
        span: Span,
    },
    /// Array literal: `[e1, e2, ...]` (0.0.3 V03). Elements keep source
    /// order; empty literals need an annotation (typeck).
    ArrayLit(Vec<ExprHir>, Span),
    /// `(e1, e2, ...)` — tuple literal (0.1.0 board A, A-T05). Elements in
    /// source order. Tuple typing is A-T07; construction lowering is
    /// A-T10.
    TupleLit(Vec<ExprHir>, Span),
    /// Map literal: `map { k -> v, ... }` (0.0.11 T02, D1). Pairs keep
    /// source order; key/value expressions are resolved in the enclosing
    /// scope (no new rule). The key whitelist, `is_copy`, and lowering are
    /// typeck / lower's business (T03 / T05).
    MapLit(Vec<(ExprHir, ExprHir)>, Span),
    /// `select { when ch { … } … }` (0.1.0 board D, D-T04/T05). Each arm's
    /// channel expression resolves in the enclosing scope (the place check
    /// is typeck's, D-T05); every arm body and the optional `otherwise` block
    /// resolve in its own block scope. The select itself types as the `int`
    /// tag (D29/D36 §3).
    Select(ExprSelectHir),
    /// Struct literal: `Name { field: expr, ... }` (0.0.3 V02) or
    /// `Name[Type, ...] { field: expr, ... }` (0.1.1 G-T09/D4). Type arguments
    /// are `ast::Type` resolved by typeck under the active type-parameter
    /// scope (the enclosing declaration's parameters at the use site);
    /// initializers keep source order and the field-set rules are typeck's.
    StructLit {
        name: String,
        type_args: Vec<Type>,
        inits: Vec<(String, ExprHir)>,
        hir_id: HirId,
        span: Span,
    },
    /// If expression
    If(ExprIfHir),
    /// While expression
    While(ExprWhileHir),
    /// For expression (0.0.3 V04)
    For(ExprForHir),
    /// Choose expression
    Choose(ExprChooseHir),
    /// Binary operators
    Or(Box<ExprHir>, Box<ExprHir>),
    And(Box<ExprHir>, Box<ExprHir>),
    Eq(Box<ExprHir>, Box<ExprHir>),
    Ne(Box<ExprHir>, Box<ExprHir>),
    Lt(Box<ExprHir>, Box<ExprHir>),
    Gt(Box<ExprHir>, Box<ExprHir>),
    Le(Box<ExprHir>, Box<ExprHir>),
    Ge(Box<ExprHir>, Box<ExprHir>),
    Add(Box<ExprHir>, Box<ExprHir>),
    Sub(Box<ExprHir>, Box<ExprHir>),
    Mul(Box<ExprHir>, Box<ExprHir>),
    Div(Box<ExprHir>, Box<ExprHir>),
    Mod(Box<ExprHir>, Box<ExprHir>),
    /// Unary operators
    Not(Box<ExprHir>),
    Neg(Box<ExprHir>),
    /// `move <place>` (0.0.2; span covers the whole expression)
    Move(Box<ExprHir>, Span),
    /// `clone <place>` (0.0.2)
    Clone(Box<ExprHir>, Span),
    /// `box <expr>` (0.0.2)
    Box(Box<ExprHir>, Span),
    /// `deref <unary>` (0.0.2)
    Deref(Box<ExprHir>, Span),
    /// `addr <place>` (0.0.5 T02, D2): take the address of a place. The
    /// place shapes (one-level binding/field/element/box interior) and the
    /// referent's mutability were validated by the resolver; typeck types
    /// the place and wraps it in `ptr<T>`.
    Addr {
        place: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// `deref_ptr <unary>` (0.0.5 T02): read through a `ptr<T>`; the same
    /// spelling in assignment-target position is `AssignDerefPtr`.
    DerefPtr(Box<ExprHir>, Span),
    /// `<expr> as <type>` (0.0.2 U13: type cast; 0.0.2 whitelist: scalar → string only)
    Cast(Box<ExprHir>, Type, Span),
    /// `<expr>?` (0.0.2 Result propagation; span covers operand and `?`)
    Question(Box<ExprHir>, Span),
    /// `<expr> await` (0.0.4 F2: postfix future drive).
    Await(Box<ExprHir>, Span),
    /// `channel<T>(capacity)` (0.0.4 T07: channel constructor).
    ChannelNew {
        ty: Type,
        capacity: Box<ExprHir>,
        hir_id: HirId,
        span: Span,
    },
    /// Function call
    Call(Box<ExprHir>, Vec<ExprHir>),
    /// Index access — span covers the whole `arr[idx]` (0.0.3 V03).
    Index(Box<ExprHir>, Box<ExprHir>, Span),
    /// `base[type_args]` — a generic call suffix or instantiated value
    /// (0.1.1 G-T04/D2; resolved by G-T06, consumed by G-T07).
    GenericArgs(ExprGenericArgsHir),
    /// Field access
    Field(Box<ExprHir>, String),
    /// Literals (with their source span)
    Int(i64, Span),
    Float(f64, Span),
    Bool(bool, Span),
    Str(String, Span),
    /// Interpolated string `"a${e}b"` (0.0.10 T05, D4): each embedded
    /// expression is resolved in the enclosing scope (no new rule); the
    /// stringly-typed conversion rule is typeck's (F2, D5).
    Interp(Vec<InterpPartHir>, Span),
    /// Identifier (resolved to binding)
    Ident {
        name: String,
        binding_id: BindingId,
        hir_id: HirId,
        span: Span,
    },
    /// Enum variant constructor (0.0.6 T03): a dotted `Color.Red` or bare
    /// `Red` that resolved to a registered enum variant. `enum_name` is the
    /// declaring enum; `variant_name` the variant. Both carry the enum's
    /// module path (already joined) so typeck can look up the enum id from
    /// its own table without re-resolving the module.
    EnumCtor {
        enum_name: String,
        variant_name: String,
        /// The variant payload types as registered (AST types, joined to the
        /// declaring module). Typeck (T04) converts these to its own type
        /// representation.
        payload_types: Vec<Type>,
        /// Number of payload fields the variant takes (for call arity).
        /// Equal to `payload_types.len()`; kept separate for clarity.
        arity: usize,
        hir_id: HirId,
        span: Span,
    },
    /// Block expression
    Block(BlockHir),
    /// Closure expression `|params| body` (0.1.3 C-T02, D2/D3). `params` are
    /// the closure parameters, each carrying the resolver's binding ID so
    /// typeck (C-T03) can bind the body's `Ident`s to their parameter types
    /// and lowering (C-T04) can allocate their slots; `captures` are the free
    /// variables the body references, collected and classified by the
    /// resolver (0.1.3 C-T02: copy vs move, with `ref_param` captures
    /// rejected). The body is a fully resolved expression. Typeck (C-T03)
    /// types it and lowering (C-T04) desugars it to a synthesized function.
    Closure {
        params: Vec<ClosureParamHir>,
        captures: Vec<Capture>,
        body: Box<ExprHir>,
        span: Span,
    },
}

/// One closure parameter as resolved (0.1.3 C-T03): the name, optional type
/// annotation, and the resolver's binding / HIR IDs. The IDs must survive
/// into typeck so the body's identifier uses (already resolved to these
/// IDs) and lowering's slot table agree with the parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureParamHir {
    pub name: String,
    pub ty: Option<Type>,
    pub binding_id: BindingId,
    pub hir_id: HirId,
    pub span: Span,
}

/// One part of an interpolated string after resolution (0.0.10 T05, D4):
/// a literal chunk, or an embedded expression resolved in the enclosing
/// scope. Literal chunks are already escape-resolved (`\$` folded to `$`).
#[derive(Debug, Clone, PartialEq)]
pub enum InterpPartHir {
    Lit(String),
    /// The embedded expression and the span of its `${...}` (diagnostic
    /// target for typeck's `InterpUnsupportedType`, D4).
    Expr(Box<ExprHir>, Span),
}

impl ExprHir {
    /// Get the span of this expression.
    pub fn span(&self) -> Span {
        match self {
            ExprHir::Assign { span, .. } => *span,
            ExprHir::AssignDeref { span, .. } => *span,
            ExprHir::AssignDerefPtr { span, .. } => *span,
            ExprHir::AssignField { span, .. } => *span,
            ExprHir::AssignIndex { span, .. } => *span,
            ExprHir::AssignIndexNonPlace { span, .. } => *span,
            ExprHir::ArrayLit(_, s) => *s,
            ExprHir::TupleLit(_, s) => *s,
            ExprHir::MapLit(_, s) => *s,
            ExprHir::StructLit { span, .. } => *span,
            ExprHir::If(e) => e.span,
            ExprHir::While(e) => e.span,
            ExprHir::For(e) => e.span,
            ExprHir::Choose(e) => e.span,
            ExprHir::Select(e) => e.span,
            ExprHir::Or(l, _) => l.span(),
            ExprHir::And(l, _) => l.span(),
            ExprHir::Eq(l, _) => l.span(),
            ExprHir::Ne(l, _) => l.span(),
            ExprHir::Lt(l, _) => l.span(),
            ExprHir::Gt(l, _) => l.span(),
            ExprHir::Le(l, _) => l.span(),
            ExprHir::Ge(l, _) => l.span(),
            ExprHir::Add(l, _) => l.span(),
            ExprHir::Sub(l, _) => l.span(),
            ExprHir::Mul(l, _) => l.span(),
            ExprHir::Div(l, _) => l.span(),
            ExprHir::Mod(l, _) => l.span(),
            ExprHir::Not(e) => e.span(),
            ExprHir::Neg(e) => e.span(),
            ExprHir::Move(_, span)
            | ExprHir::Clone(_, span)
            | ExprHir::Box(_, span)
            | ExprHir::Deref(_, span)
            | ExprHir::DerefPtr(_, span)
            | ExprHir::Cast(_, _, span)
            | ExprHir::Question(_, span)
            | ExprHir::Await(_, span)
            | ExprHir::ChannelNew { span, .. } => *span,
            ExprHir::Addr { span, .. } => *span,
            ExprHir::Call(f, _) => f.span(),
            ExprHir::Index(_, _, s) => *s,
            ExprHir::GenericArgs(g) => g.span,
            ExprHir::Field(o, _) => o.span(),
            ExprHir::Interp(_, s) => *s,
            ExprHir::Int(_, s)
            | ExprHir::Float(_, s)
            | ExprHir::Bool(_, s)
            | ExprHir::Str(_, s) => *s,
            ExprHir::Ident { span, .. } => *span,
            ExprHir::EnumCtor { span, .. } => *span,
            ExprHir::Block(b) => b.span,
            ExprHir::Closure { span, .. } => *span,
        }
    }
}

/// A free variable captured by a closure, as recorded by the resolver
/// (0.1.3 C-T02, D2/D3). `binding_id` is the capture of the binding; `copy`
/// is true when the closure captures a snapshot (Copy type) and false when
/// it moves the owned value out of the enclosing scope. The resolver knows
/// only declared annotations, so its `copy` is a tentative verdict; typeck
/// (C-T03) recomputes it from the concrete binding type and the typed node
/// carries the authoritative flag. A `ref_param` binding can never appear
/// here (resolution rejects it with `RefCapturedByClosure`).
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub name: String,
    pub binding_id: BindingId,
    pub copy: bool,
}

/// If expression in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprIfHir {
    pub condition: Box<ExprHir>,
    pub then_branch: BlockHir,
    pub elif_branches: Vec<(Box<ExprHir>, BlockHir)>,
    pub else_branch: Option<BlockHir>,
    pub hir_id: HirId,
    pub span: Span,
}

/// While expression in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprWhileHir {
    pub condition: Box<ExprHir>,
    pub body: BlockHir,
    pub hir_id: HirId,
    pub span: Span,
}

/// For expression in HIR (0.0.3 V04).
///
/// 0.1.0 board A (A-T16, D17): the loop variable is an irrefutable pattern
/// (the ident form is its one-position case); every name it binds is a fresh
/// immutable binding in the loop scope.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprForHir {
    /// The loop-variable pattern, with resolver-assigned bindings.
    pub binding: PatternHir,
    /// The iterable expression (resolved in the enclosing scope).
    pub iterable: Box<ExprHir>,
    pub body: BlockHir,
    pub hir_id: HirId,
    pub span: Span,
}

/// Choose expression in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ExprChooseHir {
    pub scrutinee: Box<ExprHir>,
    pub arms: Vec<ChooseArmHir>,
    pub hir_id: HirId,
    pub span: Span,
}

/// Choose arm in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct ChooseArmHir {
    pub pattern: PatternHir,
    pub guard: Option<Box<ExprHir>>,
    pub body: BlockHir,
}

/// `select` expression in HIR (0.1.0 board D, D-T05).
#[derive(Debug, Clone, PartialEq)]
pub struct ExprSelectHir {
    /// The `when` arms in declaration order (at least one — parser-enforced,
    /// D36 §3). Declaration order is the tag order.
    pub arms: Vec<SelectArmHir>,
    /// The optional `otherwise` statement block (D36 §3).
    pub otherwise: Option<BlockHir>,
    pub hir_id: HirId,
    pub span: Span,
}

/// A `when` arm in a `select` expression in HIR.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectArmHir {
    /// The arm condition — resolved like any expression; typeck enforces the
    /// bare-identifier channel-place rule (D36 §3).
    pub channel: ExprHir,
    /// The arm body: a statement block whose own value is discarded
    /// (typeck requires `unit`, D36 §3).
    pub body: BlockHir,
}

/// Pattern in HIR (0.0.7 T02: recursive).
#[derive(Debug, Clone, PartialEq)]
pub enum PatternHir {
    Literal(Box<ExprHir>),
    Ident {
        name: String,
        binding_id: BindingId,
        hir_id: HirId,
        span: Span,
    },
    /// `Ok(p)` / `Err(p)` (0.0.2; 0.0.7: payload recursive).
    ResultCtor {
        ctor: ResultCtor,
        payload: Box<PatternHir>,
        hir_id: HirId,
        span: Span,
    },
    /// `Variant(p₁, …, pₙ)` (0.0.6; 0.0.7: payloads recursive).
    Enum {
        name: String,
        payloads: Vec<PatternHir>,
        hir_id: HirId,
        span: Span,
    },
    /// `p₁ | p₂` (0.0.7 D6).
    Or(Vec<PatternHir>, Span),
    /// `(p₁, …, pₙ)` — tuple pattern (0.1.0 board A, A-T05). Full recursive
    /// payload patterns; destructuring semantics are A-T08 (binding names /
    /// refutability; the per-element destructure lowering is A-T12, the
    /// construction opcodes A-T10).
    Tuple(Vec<PatternHir>, Span),
    /// `pattern : T` (0.0.7 D7).
    TypeGuard {
        pattern: Box<PatternHir>,
        ty: Type,
        span: Span,
    },
    /// Placeholder for a pattern that failed to resolve.
    Error,
}

impl PatternHir {
    /// The source span of this pattern.
    pub fn span(&self) -> Span {
        match self {
            PatternHir::Literal(e) => e.span(),
            PatternHir::Ident { span, .. } => *span,
            PatternHir::ResultCtor { span, .. } => *span,
            PatternHir::Enum { span, .. } => *span,
            PatternHir::Or(_, span) => *span,
            PatternHir::TypeGuard { span, .. } => *span,
            PatternHir::Tuple(_, span) => *span,
            PatternHir::Error => Span::SYNTHETIC,
        }
    }
}
