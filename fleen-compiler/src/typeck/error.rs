//! Typeck error types.

use crate::lexer::Span;
use crate::typeck::typed_hir::Type;
use std::fmt;

/// A single type error with span and kind.
///
/// 0.0.8 T05: `curry` is the checked file's `#feature` flag, recorded at
/// construction so `Display` renders function types in the file's spelling
/// (T03's `name_with`) — flag-off files reproduce the pre-0.0.8 text
/// byte-for-byte.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeckError {
    pub kind: TypeckErrorKind,
    pub span: Span,
    pub curry: bool,
}

impl TypeckError {
    pub fn new(kind: TypeckErrorKind, span: Span) -> Self {
        Self {
            kind,
            span,
            curry: false,
        }
    }

    /// An error rendered in the spelling `file`'s `#feature` flag selects.
    pub fn with_curry(kind: TypeckErrorKind, span: Span, curry: bool) -> Self {
        Self { kind, span, curry }
    }
}

/// Which D8 instance cap fired in [`TypeckErrorKind::MonomorphizationLimit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonomorphizationLimitScope {
    /// Per generic scheme (256 instances).
    PerScheme,
    /// Per compiled module (1024 instances).
    PerModule,
}

impl fmt::Display for MonomorphizationLimitScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PerScheme => f.write_str("per-scheme"),
            Self::PerModule => f.write_str("per-module"),
        }
    }
}

/// Kinds of type errors.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeckErrorKind {
    /// Type mismatch between expected and found types.
    TypeMismatch { expected: Type, found: Type },
    /// Choose expression is not exhaustive.
    ChooseNotExhaustive {
        scrutinee_type: Type,
        missing_patterns: Vec<String>,
    },
    /// Invalid operand type for operator.
    InvalidOperand { op: String, ty: Type },
    /// Function call argument count mismatch.
    ArityMismatch { expected: usize, found: usize },
    /// Function call argument type mismatch.
    ArgTypeMismatch {
        index: usize,
        expected: Type,
        found: Type,
    },
    /// Condition must be Bool.
    ConditionNotBool { found: Type },
    /// `for x in expr` where `expr`'s type is not in the closed iterable set
    /// (0.0.3 V04: arrays `[T]` and `Range` only; user iterables wait for
    /// traits in 0.1.0).
    NotIterable { got: Type },
    /// Assignment type mismatch.
    AssignTypeMismatch { expected: Type, found: Type },
    /// Variable not found (should not happen after resolver).
    UndefinedVariable { name: String },
    /// Expression is not callable as a function.
    NotCallable { ty: Type },
    /// Feature parsed but not supported in 0.0.2.
    UnsupportedFeature { feature: String },
    /// Invariant violated (resolver guarantee broken); indicates a compiler bug.
    InternalError { message: String },
    /// Unsupported `as` cast: 0.0.2 only allows scalar → string.
    UnsupportedCast { from: Type, to: Type },
    /// A `${...}` embedded expression in a string interpolation has a type
    /// with no implicit string conversion (0.0.10 T05, D5): only `int`, `float`,
    /// `bool`, and `string` may be embedded. No format specifiers either.
    InterpUnsupportedType { found: Type },
    /// `?` used in a function that does not return `Result<T, E>` (D6).
    QuestionOutsideResultFn,
    /// `?` applied to a non-Result operand.
    QuestionOnNonResult { found: Type },
    /// `?` operand's error type differs from the function's error type (D6:
    /// exact equality; no error-type conversion in 0.0.2).
    QuestionTypeMismatch { expected: Type, found: Type },
    /// `e await` where `e` is not a `Future<T>` (0.0.4 F3).
    AwaitNonFuture { found: Type },
    /// `ref` inside an `async` fn (0.0.4 T03, D2): async code must own its
    /// values; borrows may not be declared or captured across the boundary.
    RefInAsync,
    /// An `async` fn writes a global (0.0.4 T03, D5). Async code may read
    /// globals (as deep copies) but must send values through channels
    /// instead of mutating shared state.
    AsyncGlobalWrite { name: String },
    /// `Ok(...)` / `Err(...)` with no context type to infer from (D6).
    CannotInferResultType { ctor: &'static str },
    /// A statement discards a `Result` value (Result may not be silently
    /// dropped — bind it, handle it with `choose`, or propagate with `?`).
    UnhandledResult { ty: Type },
    /// `Ok`/`Err` pattern used on a non-Result scrutinee.
    PatternTypeMismatch { pattern: &'static str, found: Type },
    /// 0.1.0 board A (A-T08, D11): a destructuring statement
    /// `(p₁, …, pₙ) = expr;` uses a pattern that can fail at runtime — a
    /// literal, an enum pattern with a payload, or an or-pattern without an
    /// irrefutable alternative. Destructuring only accepts irrefutable
    /// patterns; use `choose` for the refutable case.
    NonExhaustiveDestructure { ty: Type },
    /// 0.0.6 T05: an enum-variant pattern `Variant(..)` that does not match
    /// the scrutinee — either the scrutinee is not an enum, or it names a
    /// variant the scrutinee's enum does not declare.
    EnumPatternMismatch { variant: String, found: Type },
    /// 0.0.7 T05 (D4): a variant pattern names a different number of
    /// sub-patterns than the variant declares payloads. Distinct from the
    /// constructor-site `ArityMismatch`. (The span is the diagnostic-level
    /// `TypeckError::span`, like the other pattern diagnostics.)
    ArityMismatchInPattern {
        variant: String,
        expected: usize,
        found: usize,
    },
    /// 0.0.7 T05 (D6): the alternatives of an or-pattern do not bind the
    /// same set of names with the same types. A binding that one alternative
    /// lacks is reported with `unit` as its type on that side. The types are
    /// boxed to keep `TypeckError` small (clippy `result_large_err`).
    OrPatternBindingMismatch {
        name: String,
        first_type: Box<Type>,
        second_type: Box<Type>,
        span: Span,
    },
    // ---- 0.0.2 U05: ownership error family ----
    /// Use of a binding whose owned value was definitely moved earlier.
    UseAfterMove {
        name: String,
        use_span: Span,
        moved_span: Span,
    },
    /// Use of a binding that may be moved on some control-flow paths
    /// (branch join, loop back edge / exit).
    MaybeMovedAfterBranch {
        name: String,
        use_span: Span,
        moved_spans: Vec<Span>,
    },
    /// Assignment to a binding whose owned value was moved.
    /// Deliberately distinct from "undefined": the binding exists, but
    /// its slot was emptied by a move (DESIGN §10.2 rule 5/6).
    AssignToMoved { name: String },
    /// `move x` where `x` is a Copy type: moving is meaningless.
    MoveOfCopyType { name: String, ty: Type },
    /// `move deref b`: the box's unique ownership must not be broken by
    /// reading out its pointee.
    MoveOutOfBox,
    /// `move g` where `g` is an owned global: globals are read (cloned),
    /// never moved.
    MoveOutOfGlobal { name: String },
    /// `move s` where `s` is a `ref` parameter: borrowed values cannot be
    /// moved out.
    MoveOfBorrowed { name: String },
    /// The operand of `move` / `clone` is not a valid place: only a
    /// variable (or `deref <box>` for `clone`) may be moved/cloned.
    InvalidClonePlace,
    /// A bare owned value in a consuming position (binding/assignment RHS,
    /// argument, `choose` scrutinee, `box` inner, `Ok`/`Err` payload):
    /// ownership transfer must be explicit.
    OwnedArgRequiresMove { name: String, ty: Type },
    /// `move x` passed where a `ref T` parameter borrows: a borrow must not
    /// consume the value.
    BorrowArgWithMove { name: String },
    /// `deref b` passed where a `ref T` parameter borrows: 0.0.2 cannot
    /// borrow a box's pointee (DESIGN §10.4).
    BorrowOfBoxInterior,
    /// A temporary (not a variable) passed where a `ref T` parameter
    /// borrows: a borrow handle needs a slot to point at.
    RefArgNotAVariable,
    /// `deref g = v` where `g` is an owned global box: globals are read as
    /// deep copies, so the write could only reach a copy (0.0.2 limit;
    /// see DESIGN §10.3 / U12).
    DerefAssignOfGlobalBox,
    // ---- 0.0.3 V02: struct error family ----
    /// A struct refers to itself, directly or indirectly (including via
    /// `box`); the cycle path is reported (`A → B → A`).
    RecursiveStruct { path: String },
    /// An enum payload type graph reaches the enum being declared —
    /// directly, via `box`, or via `[T]` (0.0.6 T04, D2): the
    /// `RecursiveStruct` cycle check generalized to the enum table. The
    /// cycle path is reported (`A → B → A`).
    RecursiveEnum { path: String },
    /// Two enum declarations share one name (0.0.6 T04).
    DuplicateEnumName { name: String },
    /// A struct literal does not initialize a declared field.
    MissingField { struct_name: String, field: String },
    /// A struct literal or field access names a field the struct does not
    /// declare.
    UnknownField { struct_name: String, field: String },
    /// `t.i` where `i` is past the end of a tuple (0.1.0 board A, A-T07/D4):
    /// carries the tuple's element count and the out-of-range index.
    TupleIndexOutOfRange {
        tuple_name: String,
        index: u32,
        len: u32,
    },
    /// `t.x` (a named segment) on a tuple: tuples have no named members —
    /// positional only (`t.0`, `t.1`, …). Distinguishing this from
    /// `TupleIndexOutOfRange` keeps the fix actionable ("use a numeric
    /// index" vs "the index is out of range").
    TupleFieldNotFound { tuple_name: String, field: String },
    /// `==` / `!=` on a tuple (0.1.0 board A, D7): element comparison needs
    /// the 0.1.1 deep-equality / traits work — the same posture as struct /
    /// array / enum / map. Hint: deep equality arrives with 0.1.1.
    EqNotComparable { ty: Type },
    /// `as string` on a tuple (0.1.0 board A, D8): a tuple does not
    /// stringify — the same posture as the 0.0.6 enums.
    ToStrUnsupported { ty: Type },
    /// `move p.f`: structs own their fields exclusively; copy instead.
    /// Carries the field path (`o.name`) for the help text.
    MoveOutOfStruct { path: String },
    /// `b.field` where `b: box<S>`: a box must be read with `deref` first.
    FieldOnBox,
    /// `Name { ... }` where `Name` is not a declared struct.
    UnknownStruct { name: String },
    /// A type annotation names a type that is not declared (unknown struct
    /// name in a `p: Point` position).
    UnknownType { name: String },
    /// A parameterized enum is applied to too few type arguments (0.0.7
    /// D1: every use site must be fully applied).
    TypeConstructorNeedsArgs {
        name: String,
        expected: usize,
        found: usize,
    },
    /// A type parameter could not be determined at an enum-constructor site
    /// (0.0.7 D1: neither the surrounding annotation nor the constructor
    /// arguments fix it). `names` holds every parameter still undetermined,
    /// in declaration order — a zero-payload variant of a multi-parameter
    /// enum (`enum W<A, B> { W(A), N }` used as bare `W.N`) leaves all of
    /// them open, and naming only the first would send the reader to the
    /// wrong annotation.
    TypeParameterAmbiguous { names: Vec<String> },
    /// A declaration-local type parameter applied to type arguments
    /// (0.0.7 D1: a parameter is a placeholder, not a type constructor, so
    /// `T<int>` is not a type). Reported instead of the generic
    /// `ArityMismatch` so the message can say what a parameter actually is.
    TypeParameterTakesNoArgs { name: String, found: usize },
    /// 0.1.1 G-T07 (D3): a generic call or value spelled explicit
    /// type arguments that the scheme does not declare — `id[int, string]`
    /// over `func id<T>(…)`, or `Pair<int>` over `struct Pair<A, B>`. Carries
    /// the scheme name so the fix is actionable ("the scheme declares N
    /// parameters"); distinct from the call-argument `ArityMismatch` which
    /// counts *value* arguments.
    GenericArgArityMismatch {
        name: String,
        expected: usize,
        found: usize,
    },
    /// 0.1.1 G-T08 (D3): an inferred generic call left one or more of the
    /// scheme's type parameters unbound by its arguments (no return-type
    /// inference). Carries the unresolved parameter names for an actionable
    /// message pointing at the explicit `[...]` spelling.
    GenericArgInferenceFailed { name: String, params: Vec<String> },
    /// 0.1.2 S-T03 (PLAN D3): a concrete type argument supplied to a generic
    /// does not satisfy a shape bound declared on the corresponding type
    /// parameter.
    ShapeBoundNotSatisfied {
        type_param: String,
        shape: String,
        actual: Type,
    },
    /// 0.1.2 S-T03 (PLAN D4): a dot-call names a method that no in-scope
    /// conform provides for the receiver type.
    ShapeMethodNotFound { method: String, ty: Type },
    /// 0.1.1 G-T11 (D8): monomorphization exceeded the per-scheme (256) or
    /// per-module (1024) instance cap because a recursive generic call grew
    /// its type arguments without bound (e.g. `func f<T>(x: T) { f([x]) }`).
    MonomorphizationLimit {
        name: String,
        cap: usize,
        scope: MonomorphizationLimitScope,
    },
    /// Two struct declarations share one name.
    DuplicateStructName { name: String },
    // ---- 0.0.3 V03: array error family ----
    /// An empty array literal `[]` with no annotation (and no annotation on
    /// the enclosing binding) has no element type to infer from.
    CannotInferArrayType,
    /// Later elements of an array literal do not match the element type
    /// established by the first element (or by the annotation).
    ArrayTypeMismatch { expected: Type, found: Type },
    /// An index expression's subscript is not an `int`.
    IndexNotInt { found: Type },
    /// `move a[i]`: arrays own their elements exclusively; copy instead.
    /// Carries the index path (`a[i]`) for the help text.
    MoveOutOfArray { path: String },
    /// `b[0]` where `b: box<[T]>`: a box must be read with `deref` first.
    IndexOnBox,
    // ---- 0.0.4 T07: channel error family ----
    /// `clone ch` where `ch` is a channel: channels are move-only handles;
    /// cloning would silently alias the shared buffer.
    ChannelNotClonable,
    /// A struct field or array element has type `channel<T>`: 0.0.3 reads
    /// owned values by deep copy, which would fork the buffer silently.
    ChannelNotStorable,
    /// An owned value passed to `channel.send(...)` without `move`: D6
    /// requires explicit ownership transfer at argument position.
    OwnedChannelArgRequiresMove { name: String },
    /// `c.send(v)` or `c.recv()` where `c` is not a channel.
    ChannelMemberNotFound { member: String, found: Type },
    /// `c.send` or `c.recv` used without call parentheses.
    ChannelMemberNotCalled { member: String },
    /// A `ref channel<T>` parameter (0.0.4 T07): a channel handle may not sit
    /// behind a borrow — its `send`/`recv` park and resume across the
    /// scheduler, which would carry the borrowed handle across a suspension
    /// (D4's boundary rule at its strongest).
    ChannelNotBorrowable,
    /// A `ref T` value sent through a channel (0.0.4 review fix): the
    /// payload travels into another task's frame, and a `Value::Ref` stores
    /// an absolute operand-stack index that cannot survive a suspension
    /// snapshot (D4's boundary rule — borrow handles never cross a channel).
    ChannelPayloadBorrowed,
    // ---- 0.0.5 T02: pointer family (D1/D2) ----
    /// `clone p` where `p` is (or contains) a `ptr<T>`: any Value-level
    /// copy of a pointer hands out aliasing access in safe code, breaking
    /// D2's "the entire pointer-exists state sits behind `unsafe`". A
    /// pointer moves (`move p`) — never copies.
    CloneOfPointer,
    /// A struct field, array element, box cell, or global has type
    /// `ptr<T>` (or a container of one): reading any of these positions is
    /// a safe-code deep copy that would hand out a pointer without
    /// `unsafe`. A pointer lives in a local, a parameter, or a return
    /// value — created by `addr`, moved by `move`.
    PtrNotStorable,
    // ---- 0.0.5 T03: unsafe/trusted context family ----
    /// An unsafe operation (`addr`, `deref_ptr` read/write) used outside an `unsafe` or `trusted` function; unsafe ops require an unsafe context to prevent dangling pointers in safe code.
    UnsafeOpOutsideUnsafe,
    /// An `unsafe` function call from a plain (non-unsafe) function; unsafe functions must be called from within `unsafe` or `trusted` contexts.
    UnsafeCallOutsideUnsafe { func_name: String },
    // ---- 0.0.5 T04: pointer boundary family (D4) ----
    /// A `ptr<T>` value captured across an `await`, moved into a task, or sent
    /// through a channel. A pointer's referent lives in (or is promoted from) a
    /// coroutine frame that the scheduler may relocate, so a pointer must never
    /// enter the async world (D4 — the borrow-free boundary's pointer sibling).
    PtrAcrossBoundary,
    // ---- 0.0.4 T08: Future boundary family (D4 wiring) ----
    /// `clone f` where `f` is a `Future<T>`: any Value-level copy of a
    /// Future deep-copies the whole suspended coroutine frame, forking the
    /// task. A Future moves (`await`, `std.async.run`, `move`) — never copies.
    FutureNotClonable,
    /// A struct field, box cell, or global has type `Future<T>`: reading any
    /// of these positions deep-copies, which would fork the suspended frame.
    /// (Arrays are the one storage exception — `std.async.run` consumes them
    /// by moving the frames out; element reads are `FutureIndexRead`.)
    FutureNotStorable,
    /// `ts[i]` where the element type is `Future<T>`: an element read is a
    /// deep copy, which would fork the suspended frame. An array of futures
    /// exists to be moved into `std.async.run` as a whole.
    FutureIndexRead,
    // ---- 0.0.8 T05: partial-application family (D5/D10) ----
    /// An expression statement discarded a partial application: the call
    /// applied fewer arguments than the callee declares and produced a
    /// function value. A partial is pure — discarding it is always
    /// meaningless (the classic currying typo `add(a)` for `add(a, b)`).
    /// A genuine function value as a statement stays legal (the marker is
    /// absent there); full calls as statements are untouched.
    PartialApplicationDiscarded { ty: Box<Type> },
    // ---- 0.0.9 T03 (D4): loop-jump keywords ----
    /// `break` outside a loop body of the lexically enclosing function
    /// (top level, a plain function body, a `choose` arm, or a nested
    /// function inside the loop — the arm / function boundary blocks the
    /// enclosing loop).
    BreakOutsideLoop,
    /// `continue` outside a loop body of the lexically enclosing function.
    /// Same rule shape as [`TypeckErrorKind::BreakOutsideLoop`].
    ContinueOutsideLoop,
    // ---- 0.0.11 T03: map family (D5/D6) ----
    /// A `map[K, V]` type use (or a `map { … }` literal's inferred key) names
    /// a key type outside the D5 whitelist `{int, bool, string}` — the
    /// `==`-comparable set minus `float` / `unit` / `Range`. A key's value
    /// must be `==`-comparable (the lookup story) and hash-stable (`float`'s
    /// `NaN != NaN` would silently store an unfindable key), so the whitelist
    /// is closed and widening it needs a new PLAN decision.
    MapKeyNotComparable { found: Type },
    /// An empty map literal `map { }` with no annotation has no key or value
    /// type to infer from — the map-literal mirror of `CannotInferArrayType`
    /// (0.0.11 T03).
    CannotInferMapType,
    /// A later map-literal key does not match the key type established by
    /// the first key (or by the annotation) — 0.0.11 T03.
    MapKeyTypeMismatch { expected: Type, found: Type },
    /// A later map-literal value does not match the value type established
    /// by the first value (or by the annotation) — 0.0.11 T03.
    MapValueTypeMismatch { expected: Type, found: Type },
    /// A map value slot contains a tuple with a non-Copy element
    /// (0.1.0 board A, A-T09/D9): a tuple in the `V` slot must have every
    /// element Copy (the D5 conjunction rule), so `(int, string)`,
    /// `(int, [int])`, `(int, box<int>)`, and the like are rejected. The
    /// requirement is deliberately conservative — it is the card's rule, not
    /// a copy-safety causation (a bare `string` value is legal in `V` and
    /// deep-copies fine on a read). The fix is to make every element Copy.
    MapValueNotOwned { found: Type },
    /// A consumed map write (`x = m[k] = v;`, a call argument, a tail
    /// expression — 0.1.0 B-T03, D15 rule 1). A map write is
    /// statement-only: its value cannot be consumed. The array form is an
    /// ordinary expression and stays consumable; the divergence is
    /// deliberate (PLAN.md D15).
    MapWriteConsumed,
    /// An unobserved map write — `m[k] = v;` as a non-tail statement
    /// (0.1.0 B-T04, D15 rule 2). Together with `MapWriteConsumed` this
    /// leaves the block-tail statement position (`{ m[k] = v }`, no `;`)
    /// as the one legal source form.
    MapWriteDiscarded,
    /// A map index write whose receiver is not a place (0.1.0 B-T04,
    /// D14): `foo()[k] = v`, `p.m[k] = v`, `m[k][k2] = v`, `p.q.r[k] = v`,
    /// `deref_ptr p[k] = v`, `deref b[k] = v`. The same shapes on an array
    /// receiver keep `InvalidAssignmentTarget`.
    MapIndexAssignNonPlace,
    /// Assignment target is not a place and not a map — the resolver's
    /// generic verdict for a non-bare index receiver (0.1.0 B-T04 moves
    /// its emission to typeck, where the receiver's type is known).
    InvalidAssignmentTarget,
    // ---- 0.1.0 board D: select family (D29/D31/D36 §3) ----
    /// A `select` arm condition is not a channel place: it must be a bare
    /// identifier (local or parameter) whose type is `channel<T>`; any other
    /// expression or a non-channel binding is rejected (D36 §3). `found` is
    /// the condition's type for the diagnostic.
    SelectNonChannelPlace { found: Type },
    /// A `select` arm body (including `otherwise`) is not `unit`-typed. Arm
    /// bodies are statement blocks whose own value is discarded; the select
    /// itself yields the `int` tag (D36 §3).
    SelectArmTypeMismatch { found: Type },
    // ---- 0.1.3 C-T03: closure family (D2) ----
    /// A closure parameter carries no type annotation and no expected
    /// function type flows into the closure, so its type is unknown. The
    /// fix is an annotation (`|x: int| …`) or a context that names the
    /// function type (binding annotation, function parameter, return type).
    ClosureParamTypeUnknown { param: String },
    /// Mutation of a binding after a closure captured it (the D2
    /// frozen-capture rule): captured values are a snapshot, so the
    /// enclosing scope may not mutate the binding afterwards. `captured_span`
    /// is the closure expression that froze it.
    MutationOfCaptured { name: String, captured_span: Span },
    /// 0.1.3 C-T04: a closure captured a value whose type contains a channel,
    /// Future, or pointer. Closures are `Func` values (`Copy`), and their
    /// runtime carrier (`Value::Func` capture list) is deep-copied on closure
    /// copies; capturing a fork handle would either alias/fork it on copy or
    /// be refused at runtime by the capture-list backstop (`PartialApply`'s
    /// unconditional `reject_deep_fork_unconditional`).
    ForkHandleCapturedByClosure { name: String, ty: Type },
}

impl TypeckErrorKind {
    /// Render this kind with the spelling the checked file's `#feature`
    /// flag selects (0.0.8 T05, consulting T03's renderer): `curry = true`
    /// draws function types as arrow chains; `curry = false` reproduces the
    /// pre-0.0.8 text byte-for-byte (`name_with(false)` ≡ `name()`).
    fn render(&self, f: &mut fmt::Formatter<'_>, curry: bool) -> fmt::Result {
        match self {
            TypeckErrorKind::TypeMismatch { expected, found } => {
                write!(
                    f,
                    "type mismatch: expected `{}`, found `{}`",
                    expected.name_with(curry),
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::ChooseNotExhaustive {
                scrutinee_type,
                missing_patterns,
            } => {
                write!(
                    f,
                    "choose is not exhaustive for type `{}`: missing {}",
                    scrutinee_type.name_with(curry),
                    missing_patterns.join(", ")
                )
            }
            TypeckErrorKind::InvalidOperand { op, ty } => {
                write!(
                    f,
                    "invalid operand type `{}` for operator `{}`",
                    ty.name_with(curry),
                    op
                )
            }
            TypeckErrorKind::BorrowOfBoxInterior => {
                write!(
                    f,
                    "cannot borrow a box's pointee (`deref b` passed to a \
                     `ref` parameter) — 0.0.2 borrows only variables; help: \
                     copy the pointee out first (`t = clone deref b;`) or \
                     pass the box's owner"
                )
            }
            TypeckErrorKind::RefArgNotAVariable => {
                write!(
                    f,
                    "a `ref` parameter needs a variable to borrow (a local, \
                     a global, or another `ref` parameter) — a temporary \
                     value has no slot to point at; help: bind it to a \
                     variable first"
                )
            }
            TypeckErrorKind::ArityMismatch { expected, found } => {
                write!(f, "expected {} arguments, found {}", expected, found)
            }
            TypeckErrorKind::ArgTypeMismatch {
                index,
                expected,
                found,
            } => {
                write!(
                    f,
                    "argument {} type mismatch: expected `{}`, found `{}`",
                    index + 1,
                    expected.name_with(curry),
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::ConditionNotBool { found } => {
                write!(
                    f,
                    "condition must be `bool`, found `{}`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::NotIterable { got } => {
                write!(
                    f,
                    "cannot iterate type `{}` with `for`: the iterable set is \
                     `[T]` and `Range` (0.0.3); user-defined iterables arrive \
                     with traits (0.1.0)",
                    got.name_with(curry)
                )
            }
            TypeckErrorKind::AssignTypeMismatch { expected, found } => {
                write!(
                    f,
                    "cannot assign `{}` to variable of type `{}`",
                    found.name_with(curry),
                    expected.name_with(curry)
                )
            }
            TypeckErrorKind::UndefinedVariable { name } => {
                write!(f, "undefined variable `{}`", name)
            }
            TypeckErrorKind::NotCallable { ty } => {
                write!(f, "cannot call value of type `{}`", ty.name_with(curry))
            }
            TypeckErrorKind::UnsupportedFeature { feature } => {
                write!(f, "{} is not supported yet", feature)
            }
            TypeckErrorKind::MapKeyNotComparable { found } => {
                write!(
                    f,
                    "type `{}` cannot be a map key — a map key must be one of \
                     `int`, `bool`, `string`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::InternalError { message } => {
                write!(f, "internal compiler error: {}", message)
            }
            TypeckErrorKind::UnsupportedCast { from, to } => {
                write!(
                    f,
                    "unsupported cast: cannot cast `{}` to `{}`; \
                     0.0.2 only supports scalar → string casts, \
                     full conversions arrive with generics (0.1.0)",
                    from.name_with(curry),
                    to.name_with(curry)
                )
            }
            TypeckErrorKind::InterpUnsupportedType { found } => {
                write!(
                    f,
                    "cannot embed a value of type `{}` in a string interpolation — \
                     only `int`, `float`, `bool`, and `string` may be embedded \
                     (converted with the same `as string` rule), and there are \
                     no format specifiers",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::QuestionOutsideResultFn => {
                write!(
                    f,
                    "`?` can only be used in a function that returns `Result<T, E>`; \
                     help: change the function's return type to `Result<_, E>`, \
                     or handle the Result explicitly with `choose`"
                )
            }
            TypeckErrorKind::QuestionOnNonResult { found } => {
                write!(
                    f,
                    "`?` applies to a `Result<T, E>` value, found `{}`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::AwaitNonFuture { found } => {
                write!(
                    f,
                    "`await` applies to a `Future<T>` value, found `{}`; \
                     help: an async function call returns a `Future<T>` — \
                     check the operand is a future you can drive",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::RefInAsync => {
                write!(
                    f,
                    "`ref` is not allowed inside an `async` function — async \
                     code must own its values; help: use an owned value \
                     instead (or clone the borrowed value before entering async)"
                )
            }
            TypeckErrorKind::AsyncGlobalWrite { name } => {
                write!(
                    f,
                    "async function cannot write global `{name}` — help: send \
                     the value through a channel instead of mutating shared state"
                )
            }
            TypeckErrorKind::QuestionTypeMismatch { expected, found } => {
                write!(
                    f,
                    "`?` propagates error type `{}` but the function returns \
                     `Result<_, {}>`; help: error types must match exactly \
                     in 0.0.2 (no error-type conversion)",
                    found.name_with(curry),
                    expected.name_with(curry)
                )
            }
            TypeckErrorKind::CannotInferResultType { ctor } => {
                write!(
                    f,
                    "cannot infer the type of `{ctor}(...)`: Result constructors \
                     take their type from context; help: add a type annotation, \
                     e.g. `res: Result<int, string> = {ctor}(…);`"
                )
            }
            TypeckErrorKind::UnhandledResult { ty } => {
                write!(
                    f,
                    "Result value `{}` is discarded; help: bind it, handle it \
                     with `choose`, or propagate it with `?`",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::PatternTypeMismatch { pattern, found } => {
                write!(
                    f,
                    "`{pattern}` pattern requires a matching scrutinee, \
                     found `{}`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::NonExhaustiveDestructure { ty } => {
                write!(
                    f,
                    "destructuring statement's pattern can fail against `{}`; \
                     help: destructuring accepts only irrefutable patterns — \
                     use `choose` for the refutable case",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::EnumPatternMismatch { variant, found } => {
                write!(
                    f,
                    "`{variant}` pattern requires a matching enum scrutinee, \
                     found `{}`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::ArityMismatchInPattern {
                variant,
                expected,
                found,
            } => {
                write!(
                    f,
                    "variant `{variant}` declares {expected} payload(s), \
                     but the pattern names {found} sub-pattern(s); help: \
                     match every payload positionally — zero-payload \
                     variants match bare (no parentheses)"
                )
            }
            TypeckErrorKind::OrPatternBindingMismatch {
                name,
                first_type,
                second_type,
                ..
            } => {
                write!(
                    f,
                    "or-pattern alternatives bind `{name}` with different \
                     types: `{}` in one alternative but `{}` in another \
                     (a missing binding shows as `unit`); help: all `|` \
                     alternatives must bind the same names with the same \
                     types",
                    first_type.name_with(curry),
                    second_type.name_with(curry)
                )
            }
            TypeckErrorKind::UseAfterMove { name, .. } => {
                write!(
                    f,
                    "use of moved value `{name}`; help: clone the value if \
                     you still need it: `t = clone {name};`"
                )
            }
            TypeckErrorKind::MaybeMovedAfterBranch { name, .. } => {
                write!(
                    f,
                    "`{name}` may be moved in one of the branches; help: \
                     write `clone {name}` in the branch that moves it, or \
                     at the use site"
                )
            }
            TypeckErrorKind::AssignToMoved { name } => {
                write!(
                    f,
                    "cannot assign to moved value `{name}`; the binding \
                     still exists but its value was transferred — \
                     help: rebind with a fresh value or remove the earlier `move`"
                )
            }
            TypeckErrorKind::MoveOfCopyType { name, ty } => {
                write!(
                    f,
                    "`{name}` is `{}` (a Copy type): `move` is meaningless \
                     — help: drop the `move` keyword",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::MoveOutOfBox => {
                write!(
                    f,
                    "cannot move out of a box's pointee — help: \
                     use `clone deref b` to copy the pointee"
                )
            }
            TypeckErrorKind::MoveOutOfGlobal { name } => {
                write!(
                    f,
                    "cannot move out of global `{name}` — globals are \
                     read by value — help: use `clone {name}`"
                )
            }
            TypeckErrorKind::MoveOfBorrowed { name } => {
                write!(
                    f,
                    "cannot move out of borrowed value `{name}` (`ref` \
                     parameter) — help: the caller must pass an owned \
                     value with `move`"
                )
            }
            TypeckErrorKind::InvalidClonePlace => {
                write!(
                    f,
                    "`move` / `clone` operand must be a variable \
                     (`move x`) or a box pointee (`clone deref b`)"
                )
            }
            TypeckErrorKind::OwnedArgRequiresMove { name, ty } => {
                if matches!(ty, Type::Future(_)) {
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — a Future has no copy: any \
                         read would fork the suspended task — help: `move \
                         {name}`, drive it: `{name} await`, or pass it to \
                         `std.async.run`",
                        ty.name_with(curry)
                    )
                } else if matches!(ty, Type::Array(_)) && ty.contains_future() {
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — copying the array would \
                         duplicate the suspended tasks inside it — help: \
                         `move {name}`, or pass it to `std.async.run`",
                        ty.name_with(curry)
                    )
                } else if ty.contains_future() {
                    // A Future inside a `Result` payload (or another
                    // container): the same fork, one level down.
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — copying the value would \
                         duplicate the suspended task inside it — help: \
                         `move {name}`, drive it: `{name} await` after a \
                         `choose ... when Ok(v)` extraction, or pass it to \
                         `std.async.run`",
                        ty.name_with(curry)
                    )
                } else if matches!(ty, Type::Channel(_)) {
                    // Arrays of channels cannot exist (T07d rejects the
                    // element type at the array literal), so the top-level
                    // match is exhaustive for reachable shapes. `clone` is
                    // never the answer for a channel — it is rejected by
                    // `ChannelNotClonable` — so the help names the one legal
                    // fork point instead.
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — a channel handle must not \
                         be duplicated: two handles would alias the same \
                         buffer — help: `move {name}`, or fork it \
                         explicitly: `std.concurrent.split({name})`",
                        ty.name_with(curry)
                    )
                } else if ty.contains_channel() {
                    // A channel inside a `Result` payload: the same aliasing,
                    // one level down.
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — copying the value would \
                         alias the channel inside it — help: `move {name}`, \
                         or fork the channel explicitly: \
                         `std.concurrent.split`",
                        ty.name_with(curry)
                    )
                } else {
                    write!(
                        f,
                        "cannot use owned value `{name}` (`{}`) without \
                         transferring ownership — help: transfer it: `move {name}`, \
                         or copy it: `clone {name}`",
                        ty.name_with(curry)
                    )
                }
            }
            TypeckErrorKind::BorrowArgWithMove { name } => {
                write!(
                    f,
                    "`ref` parameter borrows `{name}` but the argument \
                     transfers it — help: pass `{name}` without `move`"
                )
            }
            TypeckErrorKind::DerefAssignOfGlobalBox => {
                write!(
                    f,
                    "cannot assign through a global box: the global is read \
                     as a deep copy, so the write would only reach the copy \
                     (0.0.2 limit — see DESIGN §10.3)"
                )
            }
            TypeckErrorKind::RecursiveStruct { path } => {
                write!(
                    f,
                    "recursive struct is not allowed: {path} — a struct's \
                     size must be statically known; help: break the cycle \
                     with `box` indirection syntax once it exists"
                )
            }
            TypeckErrorKind::RecursiveEnum { path } => {
                write!(
                    f,
                    "recursive enum is not allowed: {path} — an enum's size \
                     must be statically known; help: break the cycle with \
                     `box` indirection syntax once it exists"
                )
            }
            TypeckErrorKind::DuplicateEnumName { name } => {
                write!(
                    f,
                    "duplicate enum name `{name}` — enums and structs share \
                     one type namespace"
                )
            }
            TypeckErrorKind::MissingField { struct_name, field } => {
                write!(
                    f,
                    "missing field `{field}` in `{struct_name}` literal — \
                     all fields must be initialized"
                )
            }
            TypeckErrorKind::UnknownField { struct_name, field } => {
                write!(
                    f,
                    "`{struct_name}` has no field `{field}` — help: check \
                     the declaration of `{struct_name}`"
                )
            }
            TypeckErrorKind::TupleIndexOutOfRange {
                tuple_name,
                index,
                len,
            } => {
                write!(
                    f,
                    "tuple index `{index}` is out of range for `{tuple_name}` \
                     (a {len}-element tuple) — help: valid indices are \
                     `0`..`{len}`, end-exclusive"
                )
            }
            TypeckErrorKind::TupleFieldNotFound { tuple_name, field } => {
                write!(
                    f,
                    "tuple `{tuple_name}` has no field `{field}` — tuples are \
                     accessed positionally: use `t.0`, `t.1`, …"
                )
            }
            TypeckErrorKind::EqNotComparable { ty } => {
                write!(
                    f,
                    "`==` is not defined for `{}` — deep equality arrives \
                     with 0.1.1",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::ToStrUnsupported { ty } => {
                write!(
                    f,
                    "`{}` cannot be converted to a string with `as string` — \
                     tuples do not stringify",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::MoveOutOfStruct { path } => {
                write!(
                    f,
                    "cannot move out of struct field `{path}` — structs own \
                     their fields exclusively — help: copy the field \
                     instead: `clone {path}`"
                )
            }
            TypeckErrorKind::FieldOnBox => {
                write!(
                    f,
                    "cannot access a field of a box directly — help: read \
                     the pointee first: `(deref b).field`"
                )
            }
            TypeckErrorKind::UnknownStruct { name } => {
                write!(
                    f,
                    "unknown struct `{name}` — help: declare it with `struct {name} {{ ... }}`"
                )
            }
            TypeckErrorKind::UnknownType { name } => {
                write!(
                    f,
                    "unknown type `{name}` — help: declare the struct with `struct {name} {{ ... }}`"
                )
            }
            TypeckErrorKind::TypeConstructorNeedsArgs {
                name,
                expected,
                found,
            } => {
                write!(
                    f,
                    "type constructor `{name}` needs {expected} type argument(s), found {found} \
                     — help: every use of a parameterized enum must be fully applied, \
                     e.g. `{name}<int>` (0.0.7 D1)"
                )
            }
            TypeckErrorKind::TypeParameterAmbiguous { names } => {
                // `names` is never empty: it is built from the parameters a
                // constructor site left open. Fall back to a plural-neutral
                // phrasing rather than `unreachable!` (SPEC §11).
                let listed = if names.is_empty() {
                    "the type parameter".to_string()
                } else {
                    names
                        .iter()
                        .map(|n| format!("`{n}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                write!(
                    f,
                    "cannot infer type parameter {listed} — help: annotate the binding with the \
                     full type, e.g. `x: Option<int> = Option.None;`"
                )
            }
            TypeckErrorKind::TypeParameterTakesNoArgs { name, found } => {
                write!(
                    f,
                    "type parameter `{name}` takes no type arguments, found {found} — \
                     help: `{name}` is a placeholder declared by the enum, not a type \
                     constructor; name the parameter itself"
                )
            }
            TypeckErrorKind::GenericArgInferenceFailed { name, params } => {
                let listed = params
                    .iter()
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(
                    f,
                    "cannot infer type parameter(s) {listed} in call to `{name}` — \n                     help: supply the full explicit type argument list, e.g. `{name}[…]`"
                )
            }
            TypeckErrorKind::ShapeBoundNotSatisfied {
                type_param,
                shape,
                actual,
            } => {
                write!(
                    f,
                    "ShapeBoundNotSatisfied: type `{}` does not satisfy bound `{}` of type parameter `{}`",
                    actual.name(),
                    shape,
                    type_param
                )
            }
            TypeckErrorKind::ShapeMethodNotFound { method, ty } => {
                write!(
                    f,
                    "ShapeMethodNotFound: no method `{}` for type `{}`",
                    method,
                    ty.name()
                )
            }
            TypeckErrorKind::GenericArgArityMismatch {
                name,
                expected,
                found,
            } => {
                write!(
                    f,
                    "generic `{name}` declares {expected} type parameter(s), found {found} — \n                     help: supply the full explicit type argument list, e.g. `{name}[…]`"
                )
            }
            TypeckErrorKind::MonomorphizationLimit { name, cap, scope } => {
                write!(
                    f,
                    "MonomorphizationLimit: {scope} cap of {cap} \
                     instance(s) reached while instantiating `{name}` — \
                     help: recursive generic calls must reuse a finite set of \
                     concrete type arguments"
                )
            }
            TypeckErrorKind::DuplicateStructName { name } => {
                write!(f, "duplicate declaration of struct `{name}`")
            }
            TypeckErrorKind::CannotInferArrayType => {
                write!(
                    f,
                    "cannot infer the element type of an empty array literal — \
                     help: add a type annotation, e.g. `empty: [int] = [];`"
                )
            }
            TypeckErrorKind::CannotInferMapType => {
                write!(
                    f,
                    "cannot infer the key and value types of an empty map literal — \
                     help: add a type annotation, e.g. `empty: map[int, string] = map {{ }};`"
                )
            }
            TypeckErrorKind::MapKeyTypeMismatch { expected, found } => {
                write!(
                    f,
                    "map keys must have one uniform type: expected `{}`, found `{}`",
                    expected.name_with(curry),
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::MapValueTypeMismatch { expected, found } => {
                write!(
                    f,
                    "map values must have one uniform type: expected `{}`, found `{}`",
                    expected.name_with(curry),
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::MapValueNotOwned { found } => {
                // D9 (0.1.0 board A): the message names the element that
                // breaks the rule, so the fix is readable from it (SPEC §4)
                // instead of requiring the reader to work out which element
                // is not Copy. The rule is the D5 conjunction applied to a
                // tuple in the `V` slot — a deliberately conservative Copy
                // requirement, not a copy-safety causation (a bare `string`
                // / `[T]` value is legal in `V` and deep-copies fine on a
                // read). The second arm is the repo's defensive total match:
                // the kind's one emission site is the tuple-`V` check today.
                let offender = match found {
                    Type::Tuple(elems) => elems.iter().find(|e| !e.is_copy()),
                    _ => None,
                };
                match offender {
                    Some(offender) => write!(
                        f,
                        "map value type `{}` is not owned — a tuple in the `V` slot \
                         must have every element Copy (the D5 conjunction rule), but \
                         `{}` is not Copy; use a tuple of Copy elements",
                        found.name_with(curry),
                        offender.name_with(curry)
                    ),
                    None => write!(
                        f,
                        "map value type `{}` is not owned — a tuple in the `V` slot \
                         must have every element Copy (the D5 conjunction rule); use a \
                         tuple of Copy elements",
                        found.name_with(curry)
                    ),
                }
            }
            TypeckErrorKind::MapWriteConsumed => {
                write!(
                    f,
                    "a map write is statement-only — its value cannot be \
                     consumed; use the write as its own statement"
                )
            }
            TypeckErrorKind::MapWriteDiscarded => {
                write!(
                    f,
                    "a map write is statement-only — an unobserved write is an \
                     error; make the write the last statement of its block \
                     (drop the trailing `;`)"
                )
            }
            TypeckErrorKind::MapIndexAssignNonPlace => {
                write!(
                    f,
                    "map index assignment requires a place receiver — target \
                     a bare local or global binding"
                )
            }
            TypeckErrorKind::InvalidAssignmentTarget => {
                write!(f, "invalid assignment target")
            }
            TypeckErrorKind::ArrayTypeMismatch { expected, found } => {
                write!(
                    f,
                    "array elements must have one uniform type: expected `{}`, \
                     found `{}`",
                    expected.name_with(curry),
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::IndexNotInt { found } => {
                write!(
                    f,
                    "array index must be `int`, found `{}`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::MoveOutOfArray { path } => {
                write!(
                    f,
                    "cannot move out of array element `{path}` — arrays own \
                     their elements exclusively — help: copy the element \
                     instead: `clone {path}`"
                )
            }
            TypeckErrorKind::IndexOnBox => {
                write!(
                    f,
                    "cannot index a box directly — help: read the pointee \
                     first: `(deref b)[0]`"
                )
            }
            TypeckErrorKind::ChannelNotClonable => {
                write!(
                    f,
                    "channels cannot be cloned — they are move-only handles; \
                     use `std.concurrent.split(ch)` to get a second handle"
                )
            }
            TypeckErrorKind::ChannelNotStorable => {
                write!(
                    f,
                    "channels cannot be stored in structs, arrays, boxes, globals, \
                     or map values — reads would copy or alias the shared buffer; \
                     use `split` to share"
                )
            }
            TypeckErrorKind::OwnedChannelArgRequiresMove { name } => {
                write!(
                    f,
                    "owned value `{name}` passed to channel send must be \
                     transferred explicitly — help: write `move {name}` or `clone {name}`"
                )
            }
            TypeckErrorKind::ChannelMemberNotFound { member, found } => {
                write!(
                    f,
                    "no member `{member}` on type `{}` — only `channel<T>` has `send`/`recv`",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::ChannelMemberNotCalled { member } => {
                write!(
                    f,
                    "`{member}` on a channel must be called — use `{member}(...)`"
                )
            }
            TypeckErrorKind::CloneOfPointer => {
                write!(
                    f,
                    "pointers cannot be cloned — they are move-only handles \
                     (copying one would alias without `unsafe`); help: write \
                     `move p` to transfer the pointer"
                )
            }
            TypeckErrorKind::PtrNotStorable => {
                write!(
                    f,
                    "pointers cannot be stored in structs, arrays, boxes, \
                     globals, or map values — reading such a position would \
                     copy the pointer in safe code; help: keep the pointer in \
                     a local, a parameter, or a return value"
                )
            }
            TypeckErrorKind::UnsafeOpOutsideUnsafe => {
                write!(
                    f,
                    "unsafe operation used outside an `unsafe` or `trusted` function — \
                     help: wrap this code in `unsafe func` / `trusted func` or move \
                     the operation into a safe (non-unsafe) context"
                )
            }
            TypeckErrorKind::UnsafeCallOutsideUnsafe { func_name } => {
                write!(
                    f,
                    "call to `unsafe` function `{func_name}` from a safe function — \
                     help: wrap the call in `unsafe func` / `trusted func` or change \
                     the function to `unsafe` / `trusted`"
                )
            }
            TypeckErrorKind::PtrAcrossBoundary => {
                write!(
                    f,
                    "a pointer may not cross an async / task / channel boundary — \
                     a `ptr<T>` referent lives in (or is promoted from) a coroutine \
                     frame that the scheduler may relocate; help: keep the pointer in \
                     the synchronous world and send the value it points to, not the \
                     pointer itself"
                )
            }
            TypeckErrorKind::ChannelNotBorrowable => {
                write!(
                    f,
                    "a `channel<T>` cannot be borrowed — a `ref` handle must not \
                     cross a channel boundary (D4); help: take the channel by \
                     ownership and `move` it into the task"
                )
            }
            TypeckErrorKind::ChannelPayloadBorrowed => {
                write!(
                    f,
                    "a borrowed value cannot be sent through a channel — a `ref` \
                     handle must not cross a task boundary (D4); help: send an \
                     owned value (`clone s` for a copy, `move` for a transfer)"
                )
            }
            TypeckErrorKind::FutureNotClonable => {
                write!(
                    f,
                    "a Future cannot be cloned — a copy would fork the suspended \
                     task (the same holds for `clone` on an array of futures) — \
                     help: move it (`move f`, `f await`, or pass it to \
                     `std.async.run`)"
                )
            }
            TypeckErrorKind::FutureNotStorable => {
                write!(
                    f,
                    "a Future cannot be stored in a struct field, array element, \
                     box, global, or map value — reads deep-copy and would fork \
                     the suspended task (copying the container copies the frames) \
                     — help: keep it in a binding and move it into `await` or \
                     `std.async.run`"
                )
            }
            TypeckErrorKind::FutureIndexRead => {
                write!(
                    f,
                    "a Future cannot be copied out of an array — an element read \
                     is a deep copy; help: move the whole array into \
                     `std.async.run`"
                )
            }
            TypeckErrorKind::PartialApplicationDiscarded { ty } => {
                write!(
                    f,
                    "discarded partial application: this statement produces the \
                     function value `{}` (the call supplied fewer arguments than \
                     the callee declares); assign it, pass it on, or supply the \
                     remaining arguments",
                    ty.name_with(curry)
                )
            }
            TypeckErrorKind::BreakOutsideLoop => {
                write!(
                    f,
                    "`break` outside of a loop; help: `break` exits the innermost \
                     enclosing `while` or `for` body of the current function — \
                     a `choose`/`select` arm or a nested function boundary does \
                     not count"
                )
            }
            TypeckErrorKind::ContinueOutsideLoop => {
                write!(
                    f,
                    "`continue` outside of a loop; help: `continue` jumps to the \
                     next iteration of the innermost enclosing `while` or `for` \
                     body of the current function — a `choose`/`select` arm or a \
                     nested function boundary does not count"
                )
            }
            TypeckErrorKind::SelectNonChannelPlace { found } => {
                if matches!(found, Type::Channel(_)) {
                    // Non-bare channel expression (e.g. `when get_ch() { … }`):
                    // naming only the type would hide the real reason.
                    write!(
                        f,
                        "select arm condition must be a bare identifier naming a \
                         channel (a local or parameter, not a channel-typed \
                         expression such as a call), found a channel expression \
                         of type `{}`",
                        found.name_with(curry)
                    )
                } else {
                    write!(
                        f,
                        "select arm condition must be a channel place — a bare \
                         identifier of type `channel<T>`, found `{}`",
                        found.name_with(curry)
                    )
                }
            }
            TypeckErrorKind::SelectArmTypeMismatch { found } => {
                write!(
                    f,
                    "select arm body must have type `unit`, found `{}` — arm \
                     bodies are statement blocks whose value is discarded",
                    found.name_with(curry)
                )
            }
            TypeckErrorKind::ClosureParamTypeUnknown { param } => {
                write!(
                    f,
                    "closure parameter `{param}` has no type — annotate it \
                     (`|{param}: T| …`) or give the closure an expected \
                     function type"
                )
            }
            TypeckErrorKind::MutationOfCaptured {
                name,
                captured_span,
            } => {
                write!(
                    f,
                    "cannot mutate `{name}` after it is captured by a closure \
                     — captured values are frozen for the closure's lifetime; \
                     help: mutate it before creating the closure, or pass the \
                     new value some other way\n\
                     note: captured by the closure at the span {}",
                    captured_span.start
                )
            }
            TypeckErrorKind::ForkHandleCapturedByClosure { name, ty } => {
                write!(
                    f,
                    "cannot capture `{name}` (`{}`) in a closure — a closure is a \
                     `Func` value and can be copied, which would copy or alias a \
                     channel, Future, or pointer inside the capture; help: pass \
                     `{name}` to a function as an ordinary argument (moving it, or \
                     sharing a channel with `std.concurrent.split`) instead of \
                     capturing it in a closure",
                    ty.name_with(curry)
                )
            }
        }
    }
}

impl fmt::Display for TypeckErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.render(f, false)
    }
}

impl fmt::Display for TypeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("error: ")?;
        self.kind.render(f, self.curry)
    }
}
