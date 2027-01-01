//! Builtin function signatures for the type checker (0.0.3 V06).
//!
//! Each builtin carries its real signature here; calls are checked against
//! this table by `typeck/infer.rs`. Builtins fall into three classes:
//!
//! - **Fixed** (`std.os.exit`, ...): a fixed parameter sequence.
//! - **Variadic** (`print`, `std.io.println`): any number of arguments,
//!   each in a fixed set.
//! - **Schematic** (`std.arr.len`, ...): type variables (`Var(n)`) are
//!   created per call site, unified against the argument types, then
//!   substituted into the return type. Most helpers use one variable
//!   (`T0`); the `std.collection.iter` functions (V07) need two (`T0`,
//!   `T1`) for `map` / `fold`. Type variables appear ONLY in this table —
//!   never in user-visible syntax (PLAN §10 risk rule), and never in
//!   TypedHir: every substitution happens at the call site.
//!
//! Names of std-provided builtins are the fully-qualified module paths
//! (`std.io.println`), so a user reaches them through `import std.io;` +
//! `std.io.println(...)` (V05 mangling). The prelude (`print`) and the two
//! `Range` constructors (`range`/`range_from`, D5) keep their bare global
//! names. Functions that Fleen itself can express (`std.num.abs`,
//! `std.str.from_int`, ...) are *not* here — they live in the `std/` Fleen
//! sources and typecheck as ordinary user functions (D8).

use crate::typeck::typed_hir::{Type, rewrite_type};

/// Parameter shape of a builtin.
#[derive(Clone)]
pub enum BuiltinParam {
    /// Fixed parameter sequence.
    Fixed(Vec<Type>),
    /// Variadic: any number of parameters, each in the given set.
    Variadic(Vec<Type>),
    /// Schematic: a single type variable `T0` appears in the param/return
    /// types. On each call, `T0` is unified with the argument type and
    /// substituted in the return type (0.0.3 V06).
    Schematic { params: Vec<Type>, ret: Type },
}

/// How a builtin call reaches the runtime.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BuiltinLowering {
    /// The VM implements it by name (`exec_builtin`).
    Intrinsic,
    /// A recognized `Range` constructor (D5): the call lowers directly to
    /// `MakeRange` — no runtime call at all (the `Ok`/`Err` mechanism
    /// extended from constructors to a table entry).
    MakeRange,
    /// A schematic `std.collection.iter` helper (0.0.3 V07): the call is
    /// expanded inline in the compiler (no runtime call — `lower` emits the
    /// loop every eager std function would compile to). This is F4's
    /// "eager library functions, no iterator objects" shape (PLAN §3.5.2);
    /// the polymorphism the Fleen source cannot express lives here.
    InlineIter,
}

/// Signature of a builtin function.
#[derive(Clone)]
pub struct BuiltinSig {
    pub name: &'static str,
    pub param: BuiltinParam,
    pub ret: Type,
    pub lowering: BuiltinLowering,
}

/// The builtin function table.
///
/// 0.0.2: `print` was the only entry — `(string...) -> unit`.
/// 0.0.3 V06 adds VM intrinsics and schematic std helpers.
///
/// Intrinsics (VM-implemented, not Fleen source), by qualified module path:
/// - `std.io.println`: `(string...) -> unit` — print + trailing newline
/// - `std.io.read_line`: `() -> string` — read one line from stdin
/// - `std.str.len`: `(string) -> int`
/// - `std.str.concat`: `(string, string) -> string`
/// - `std.str.split`: `(string, string) -> [string]` — split on a separator
/// - `std.str.parse_int`: `(string) -> Result<int, string>` — decimal i64
///   parse (0.0.9 T05, D3)
/// - `std.str.parse_float`: `(string) -> Result<float, string>` (0.0.9 T05)
/// - `std.str.trim`: `(string) -> string` — Unicode whitespace
/// - `std.str.contains` / `starts_with` / `ends_with`:
///   `(string, string) -> bool` (0.0.9 T05)
/// - `std.str.index_of`: `(string, string) -> Result<int, string>` — first
///   occurrence by Unicode scalar value (0.0.9 T05, D3)
/// - `std.str.replace`: `(string, string, string) -> string` — all
///   occurrences (0.0.9 T05)
/// - `std.str.substring`: `(string, int, int) -> Result[string, string]`
///   — scalar-indexed half-open range (0.1.0 C-T03, D21/D35)
/// - `std.str.slice`: `(string, int, int) -> Result[string, string]` —
///   scalar-indexed start + length (0.1.0 C-T03, D22/D35)
/// - `std.str.chars`: `(string) -> [string]` — one string per Unicode
///   scalar (0.1.0 C-T03, D23)
/// - `std.num.sqrt`: `(float) -> float` — square root
/// - `std.num.floor`: `(float) -> int` — floor to integer
/// - `std.os.args`: `() -> [string]` — command-line arguments (without `argv[0]`)
/// - `std.os.exit`: `(int) -> unit` — terminate with the given code
/// - `std.time.now_millis`: `() -> int` — wall-clock milliseconds
///
/// Schematic (type-variable) std helpers — resolved at call site:
/// - `std.arr.len`: `[T] -> int`
/// - `std.arr.get`: `[T], int -> Result<T, string>`
/// - `std.arr.set`: `[T], int, T -> [T]`  (returns a new array)
/// - `std.arr.push`: `[T], T -> [T]`  (returns a new array)
/// - `std.arr.concat`: `[T], [T] -> [T]`  (0.0.6 T07, D5)
/// - `std.arr.flatten`: `[[T]] -> [T]`  (one level; 0.0.6 T07, D5)
/// - `std.arr.map` / `filter` / `foldl` / `foldr` (0.1.3 C-T07, D7):
///   higher-order helpers taking a function value; same signatures and
///   inline lowering as `std.collection.iter.*`.
/// - `std.collection.iter.*` (0.0.3 V07): `map` / `filter` / `foldl` /
///   `foldr` (0.0.6 T07, D5 — `fold` renamed) / `take` — two type
///   variables where needed; each call is expanded inline by `lower`
///   (see `InlineIter`), so there is no runtime call.
/// - `std.map.*` (0.0.11 T05, D3): `get` (`map[K,V], K -> Result<V,
///   string>`) / `insert` / `remove` (`map[K,V], K[, V] -> map[K,V]`) /
///   `contains` (`map[K,V], K -> bool`) / `keys` (`map[K,V] -> [K]`) /
///   `values` (`map[K,V] -> [V]`) / `len` (`map[K,V] -> int`) /
///   `clone` (`map[K,V] -> map[K,V]`) — two type variables (K, V);
///   `entries` (0.1.0 B-T07, D17) returns `map[K,V] -> [(K, V)]` in
///   insertion order.
///
/// `print`: `(string...) -> unit` — 0.0.2 strict string check (PLAN §6).
/// Non-string arguments report `ArgTypeMismatch` with help `x as string`
/// (F8, U13). Arity is unrestricted (`print()` prints an empty line).
///
/// `range`/`range_from` (D5): `Range` values are constructed only through
/// these recognized names (also reachable qualified as
/// `std.collection.range.range`/`..._from`); both lower to `MakeRange`.
pub fn builtins() -> Vec<BuiltinSig> {
    let string = || Type::String;
    let int = || Type::Int;
    let float = || Type::Float;
    let unit = || Type::Unit;
    let range = || Type::Range;
    let strings = || Type::Array(Box::new(string()));
    let t0 = || Type::Var(0);
    let arr_t0 = || Type::Array(Box::new(t0()));
    let t1 = || Type::Var(1);
    let arr_t1 = || Type::Array(Box::new(t1()));
    let bool = || Type::Bool;
    let future_unit = || Type::Future(Box::new(Type::Unit));
    vec![
        // The prelude (`print`): bare name, visible without any import.
        BuiltinSig {
            name: "print",
            param: BuiltinParam::Variadic(vec![string()]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.io — VM I/O intrinsics.
        BuiltinSig {
            name: "std.io.println",
            param: BuiltinParam::Variadic(vec![string()]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.io.read_line",
            param: BuiltinParam::Fixed(vec![]),
            ret: string(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.io.sleep — awaitable timer (0.0.4 F6/T06): inside an async body
        // the compiler lowers the call to `Call sleep; Suspend` so the task
        // parks until the deadline; in a sync body it is a no-op.
        BuiltinSig {
            name: "std.io.sleep",
            param: BuiltinParam::Fixed(vec![int()]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.async — 0.0.4 T06 cooperative executor (F6).
        // `run(tasks: [Future<unit>])` spawns and joins several roots.
        BuiltinSig {
            name: "std.async.run",
            param: BuiltinParam::Fixed(vec![Type::Array(Box::new(future_unit()))]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // `yield_now()` — explicit cooperative yield; a `Suspend` after the call
        // re-parks the task in the scheduler so others run.
        BuiltinSig {
            name: "std.async.yield_now",
            param: BuiltinParam::Fixed(vec![]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.concurrent — 0.0.4 T07 channels (F9).
        // The constructor is the reserved-word expression `channel<T>(cap)`
        // (T07e — no builtin entry: the payload type would be unknowable at
        // an untyped constructor call). `split` is the one explicit fork
        // point (T07d).
        // `split(ch: channel<T>): channel<T>` — second handle to the same buffer.
        BuiltinSig {
            name: "std.concurrent.split",
            param: BuiltinParam::Schematic {
                params: vec![Type::Channel(Box::new(Type::Var(0)))],
                ret: Type::Channel(Box::new(Type::Var(0))),
            },
            ret: Type::Channel(Box::new(Type::Var(0))),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.1.0 board D (D-T05, D26/D28/D36 §2): `close(ch: channel<T>): unit`
        // — marks the shared buffer closed (idempotent, does not consume the
        // handle). Typeck rewrites the call to `TypedExprHir::ChannelClose`
        // carrying the static `payload_is_unit` flag (D36 §1); lowering lands
        // in D-T06 and the encoding + VM arm in D-T07/D-T08.
        BuiltinSig {
            name: "std.concurrent.close",
            param: BuiltinParam::Schematic {
                params: vec![Type::Channel(Box::new(Type::Var(0)))],
                ret: unit(),
            },
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.str — no Fleen syntax for these (PLAN §3.5.2: intrinsic).
        BuiltinSig {
            name: "std.str.len",
            param: BuiltinParam::Fixed(vec![string()]),
            ret: int(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.concat",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: string(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.split",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: strings(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.0.9 T05 (D3): the std.str batch — Result-valued where failure is
        // possible (overflow / non-numeric input / not-found are Err values,
        // never panics or out-of-band sentinels); the index unit is Unicode
        // scalar values, matching `std.str.len`. Empty-needle semantics are
        // pinned in `std/str.fln`'s doc comments and the VM arms.
        BuiltinSig {
            name: "std.str.parse_int",
            param: BuiltinParam::Fixed(vec![string()]),
            ret: Type::Result(Box::new(int()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.parse_float",
            param: BuiltinParam::Fixed(vec![string()]),
            ret: Type::Result(Box::new(float()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.trim",
            param: BuiltinParam::Fixed(vec![string()]),
            ret: string(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.contains",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: bool(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.starts_with",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: bool(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.ends_with",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: bool(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.index_of",
            param: BuiltinParam::Fixed(vec![string(), string()]),
            ret: Type::Result(Box::new(int()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.replace",
            param: BuiltinParam::Fixed(vec![string(), string(), string()]),
            ret: string(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.1.0 C-T03 (D21–D25): scalar-indexed slicing and char splitting.
        // Failure is an `Err` value (D24); no new opcode (D25).
        BuiltinSig {
            name: "std.str.substring",
            param: BuiltinParam::Fixed(vec![string(), int(), int()]),
            ret: Type::Result(Box::new(string()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.slice",
            param: BuiltinParam::Fixed(vec![string(), int(), int()]),
            ret: Type::Result(Box::new(string()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.str.chars",
            param: BuiltinParam::Fixed(vec![string()]),
            ret: strings(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.num — math intrinsics (`abs`/`min`/`max` are Fleen source).
        BuiltinSig {
            name: "std.num.sqrt",
            param: BuiltinParam::Fixed(vec![float()]),
            ret: float(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.num.floor",
            param: BuiltinParam::Fixed(vec![float()]),
            ret: int(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.os / std.time.
        BuiltinSig {
            name: "std.os.args",
            param: BuiltinParam::Fixed(vec![]),
            ret: strings(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.os.exit",
            param: BuiltinParam::Fixed(vec![int()]),
            ret: unit(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.time.now_millis",
            param: BuiltinParam::Fixed(vec![]),
            ret: int(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // std.arr — schematic `[T]` helpers (the bounded polymorphism of
        // 0.0.3; see the module doc comment).
        BuiltinSig {
            name: "std.arr.len",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0()],
                ret: int(),
            },
            ret: int(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.arr.get",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), int()],
                ret: Type::Result(Box::new(t0()), Box::new(string())),
            },
            ret: Type::Result(Box::new(t0()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.arr.set",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), int(), t0()],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.arr.push",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), t0()],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.0.6 T07 (D5): `concat` joins two arrays into a fresh one —
        // arrays are owned (D3), so neither argument is mutated.
        BuiltinSig {
            name: "std.arr.concat",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), arr_t0()],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.0.6 T07 (D5): `flatten` removes **one** level of nesting —
        // `[[T]] -> [T]`. Chaining `flatten` reaches deeper layers
        // explicitly (PLAN §1 D5); the schematic unification binds
        // `T0` to the inner element type through the nested
        // `Array(Array(Var))` walk in `collect_bindings`.
        BuiltinSig {
            name: "std.arr.flatten",
            param: BuiltinParam::Schematic {
                params: vec![Type::Array(Box::new(arr_t0()))],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.1.3 C-T07 (D7): higher-order array helpers taking a function
        // value (named `func`, partial application, or closure once C-T03/
        // C-T04 land). Their signatures mirror `std.collection.iter.*` and
        // they expand inline through the same `InlineIter` lowering — no new
        // opcode, bytecode stays v10 (D1). `std.collection.iter.foldl/foldr`
        // keep their existing behavior unchanged.
        BuiltinSig {
            name: "std.arr.map",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), Type::Func(vec![t0()], Box::new(t1()))],
                ret: arr_t1(),
            },
            ret: arr_t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.arr.filter",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), Type::Func(vec![t0()], Box::new(bool()))],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.arr.foldl",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), t1(), Type::Func(vec![t1(), t0()], Box::new(t1()))],
                ret: t1(),
            },
            ret: t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.arr.foldr",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), t1(), Type::Func(vec![t0(), t1()], Box::new(t1()))],
                ret: t1(),
            },
            ret: t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        // std.collection.iter — schematic iterator helpers (0.0.3 V07,
        // F4). Each call is expanded inline by `lower` (`InlineIter`) into
        // the loop it compiles to; there are no iterator objects here. The
        // signatures need two type variables (`map`/`fold` relate the
        // element type to the mapped/folded type), which the one-call
        // unification of `collect_bindings` already supports. `zip` is out
        // of 0.0.3 (no tuples: an eager pair has no representation) and is
        // documented as such in `std/collection/iter.fln`.
        BuiltinSig {
            name: "std.collection.iter.map",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), Type::Func(vec![t0()], Box::new(t1()))],
                ret: arr_t1(),
            },
            ret: arr_t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.collection.iter.filter",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), Type::Func(vec![t0()], Box::new(bool()))],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.collection.iter.foldl",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), t1(), Type::Func(vec![t1(), t0()], Box::new(t1()))],
                ret: t1(),
            },
            ret: t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        // 0.0.6 T07 (D5): `foldr` — the right fold. The accumulator
        // function takes `(elem, acc)` (the T/A argument order is
        // reversed relative to `foldl`), and the lowering walks the
        // array **backward** by index (no reverse copy). Renaming the
        // direction-ambiguous `fold` to `foldl` and adding `foldr`
        // together is the D6 breaking set — no alias.
        BuiltinSig {
            name: "std.collection.iter.foldr",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), t1(), Type::Func(vec![t0(), t1()], Box::new(t1()))],
                ret: t1(),
            },
            ret: t1(),
            lowering: BuiltinLowering::InlineIter,
        },
        BuiltinSig {
            name: "std.collection.iter.take",
            param: BuiltinParam::Schematic {
                params: vec![arr_t0(), int()],
                ret: arr_t0(),
            },
            ret: arr_t0(),
            lowering: BuiltinLowering::InlineIter,
        },
        // Range constructors (D5) — bare global names, plus the qualified
        // module spellings; both lower to `MakeRange`.
        BuiltinSig {
            name: "range",
            param: BuiltinParam::Fixed(vec![int()]),
            ret: range(),
            lowering: BuiltinLowering::MakeRange,
        },
        BuiltinSig {
            name: "range_from",
            param: BuiltinParam::Fixed(vec![int(), int()]),
            ret: range(),
            lowering: BuiltinLowering::MakeRange,
        },
        BuiltinSig {
            name: "std.collection.range.range",
            param: BuiltinParam::Fixed(vec![int()]),
            ret: range(),
            lowering: BuiltinLowering::MakeRange,
        },
        BuiltinSig {
            name: "std.collection.range.range_from",
            param: BuiltinParam::Fixed(vec![int(), int()]),
            ret: range(),
            lowering: BuiltinLowering::MakeRange,
        },
        // 0.0.11 T05: std.map batch — schematic over K (Var 0) and V (Var 1).
        BuiltinSig {
            name: "std.map.get",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1())), t0()],
                ret: Type::Result(Box::new(t1()), Box::new(string())),
            },
            ret: Type::Result(Box::new(t1()), Box::new(string())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.insert",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1())), t0(), t1()],
                ret: Type::Map(Box::new(t0()), Box::new(t1())),
            },
            ret: Type::Map(Box::new(t0()), Box::new(t1())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.remove",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1())), t0()],
                ret: Type::Map(Box::new(t0()), Box::new(t1())),
            },
            ret: Type::Map(Box::new(t0()), Box::new(t1())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.contains",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1())), t0()],
                ret: bool(),
            },
            ret: bool(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.keys",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1()))],
                ret: Type::Array(Box::new(t0())),
            },
            ret: Type::Array(Box::new(t0())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.values",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1()))],
                ret: Type::Array(Box::new(t1())),
            },
            ret: Type::Array(Box::new(t1())),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.len",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1()))],
                ret: int(),
            },
            ret: int(),
            lowering: BuiltinLowering::Intrinsic,
        },
        BuiltinSig {
            name: "std.map.clone",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1()))],
                ret: Type::Map(Box::new(t0()), Box::new(t1())),
            },
            ret: Type::Map(Box::new(t0()), Box::new(t1())),
            lowering: BuiltinLowering::Intrinsic,
        },
        // 0.1.0 B-T07 (D17): entries in insertion order as [(K, V)].
        BuiltinSig {
            name: "std.map.entries",
            param: BuiltinParam::Schematic {
                params: vec![Type::Map(Box::new(t0()), Box::new(t1()))],
                ret: Type::Array(Box::new(Type::Tuple(vec![t0(), t1()]))),
            },
            ret: Type::Array(Box::new(Type::Tuple(vec![t0(), t1()]))),
            lowering: BuiltinLowering::Intrinsic,
        },
    ]
}

/// Look up a builtin by name.
pub fn find_builtin(name: &str) -> Option<BuiltinSig> {
    builtins().into_iter().find(|sig| sig.name == name)
}

/// A resolved schematic call: the type variable `T0` has been unified
/// against concrete argument types and substituted into the return type.
pub struct ResolvedCall {
    pub param_types: Vec<Type>,
    pub ret_type: Type,
    pub is_schematic: bool,
    /// The first conflicting binding of a type variable, if any: a
    /// schematic variable was bound to two different concrete types by two
    /// arguments (e.g. `std.arr.push(["a"], 1)` binds `T0` to `string`
    /// through the array and to `int` through the value). Carried out of
    /// the table so typeck can report it against the offending argument.
    pub conflict: Option<VarConflict>,
}

/// A type variable bound to two different types at one call site.
#[derive(Debug, Clone, PartialEq)]
pub struct VarConflict {
    /// The expected type — the binding recorded first.
    pub expected: Type,
    /// The conflicting type — the later binding.
    pub found: Type,
    /// Index of the argument that carried the conflicting type.
    pub arg_index: usize,
}

/// A resolved partial application of a schematic builtin (0.0.8 T05, D5):
/// the table's type variables were bound from the `k` applied arguments;
/// every variable the remaining parameters and the return type mention
/// turned out to be bound, so the partial's type is determinate.
pub struct ResolvedPartial {
    /// The substituted parameter types for the `k` applied arguments.
    pub applied_params: Vec<Type>,
    /// The substituted remaining-parameter types — the partial function's
    /// own parameters.
    pub remaining: Vec<Type>,
    /// The substituted return type.
    pub ret_type: Type,
    /// A conflicting type-variable binding among the applied arguments,
    /// reported by typeck against the offending argument (as in the
    /// full-call path).
    pub conflict: Option<VarConflict>,
}

/// Resolve a builtin call at a given name and argument types.
///
/// For schematic builtins, type variables (`Var(n)`) in the signature are
/// replaced with the concrete types inferred from this call site's
/// arguments. The substitution is one-level: `Var(0) -> T` where `T` is
/// the concrete type of the array element (or of the matching argument).
/// Beyond one-call unification of table variables is 0.1.0 generics scope.
///
/// Returns the concrete parameter types and return type, with all
/// `Var`s substituted. `None` only on an arity mismatch (Fixed).
pub fn resolve_schematic_call(sig: &BuiltinSig, arg_types: &[Type]) -> Option<ResolvedCall> {
    match &sig.param {
        BuiltinParam::Schematic { params, ret } => {
            if params.len() != arg_types.len() {
                return None;
            }
            // Collect type variable bindings from argument types; the first
            // binding of a variable wins, later conflicts are recorded.
            let mut subst: Vec<(u32, Type)> = Vec::new();
            let mut conflict: Option<VarConflict> = None;
            for (i, (param, found)) in params.iter().zip(arg_types.iter()).enumerate() {
                collect_bindings(param, found, i, &mut subst, &mut conflict);
            }
            let param_types: Vec<Type> = params.iter().map(|t| substitute(t, &subst)).collect();
            let ret_type = substitute(ret, &subst);
            Some(ResolvedCall {
                param_types,
                ret_type,
                is_schematic: true,
                conflict,
            })
        }
        BuiltinParam::Fixed(params) => {
            if params.len() == arg_types.len() {
                Some(ResolvedCall {
                    param_types: params.clone(),
                    ret_type: sig.ret.clone(),
                    is_schematic: false,
                    conflict: None,
                })
            } else {
                None
            }
        }
        BuiltinParam::Variadic(_) => Some(ResolvedCall {
            param_types: Vec::new(),
            ret_type: sig.ret.clone(),
            is_schematic: false,
            conflict: None,
        }),
    }
}

/// Resolve a *partial* application of a schematic builtin (0.0.8 T05, D5):
/// the first `k` arguments bind the table's type variables; the result is
/// the remaining-parameter function when every variable the remaining
/// parameters and the return type mention was bound by the applied
/// arguments (`std.arr.get(arr)` works; `map` with only the array leaves
/// `T1` ambiguous and returns `None`, so typeck keeps today's
/// `ArityMismatch`). `None` for non-schematic signatures and for `k >= n`.
pub fn resolve_schematic_partial(sig: &BuiltinSig, arg_types: &[Type]) -> Option<ResolvedPartial> {
    let BuiltinParam::Schematic { params, ret } = &sig.param else {
        return None;
    };
    if arg_types.len() >= params.len() {
        return None;
    }
    let mut subst: Vec<(u32, Type)> = Vec::new();
    let mut conflict: Option<VarConflict> = None;
    for (i, (param, found)) in params.iter().zip(arg_types.iter()).enumerate() {
        collect_bindings(param, found, i, &mut subst, &mut conflict);
    }
    let applied_params: Vec<Type> = params[..arg_types.len()]
        .iter()
        .map(|t| substitute(t, &subst))
        .collect();
    let remaining: Vec<Type> = params[arg_types.len()..]
        .iter()
        .map(|t| substitute(t, &subst))
        .collect();
    let ret_type = substitute(ret, &subst);
    // An unbound variable anywhere in the partial's type makes it
    // ambiguous — the partial cannot be typed, not even with the whole
    // polymorphic machinery 0.1.0 might bring (PLAN §10).
    if applied_params.iter().any(contains_unbound_placeholder)
        || remaining.iter().any(contains_unbound_placeholder)
        || contains_unbound_placeholder(&ret_type)
    {
        return None;
    }
    Some(ResolvedPartial {
        applied_params,
        remaining,
        ret_type,
        conflict,
    })
}

/// Whether a type still mentions a `Var` or `Param` placeholder after
/// substitution (0.1.1 G-T08/D3). Shared by schematic builtin partials and
/// generic call inference; walks every composite variant so a placeholder
/// buried in a `Tuple` or `Map` value is never mistaken for a bound type.
pub(crate) fn contains_unbound_placeholder(ty: &Type) -> bool {
    match ty {
        Type::Var(_) | Type::Param(_) => true,
        Type::Array(inner)
        | Type::Box(inner)
        | Type::Ref(inner)
        | Type::Future(inner)
        | Type::Channel(inner)
        | Type::Ptr(inner) => contains_unbound_placeholder(inner),
        Type::Result(ok, err) => {
            contains_unbound_placeholder(ok) || contains_unbound_placeholder(err)
        }
        Type::Map(k, v) => contains_unbound_placeholder(k) || contains_unbound_placeholder(v),
        Type::Func(params, ret) => {
            params.iter().any(contains_unbound_placeholder) || contains_unbound_placeholder(ret)
        }
        Type::Tuple(elems) => elems.iter().any(contains_unbound_placeholder),
        Type::App(_, args) | Type::StructApp(_, args) => {
            args.iter().any(contains_unbound_placeholder)
        }
        _ => false,
    }
}

/// Whether a schematic `Type::Var` or declaration-local `Type::Param` survives in `ty`. Distinct from
/// [`contains_unbound_placeholder`]: 0.1.1 generic scheme bodies legitimately
/// carry the *enclosing* declaration's `Param(i)` into nested generic calls
/// (substituted by G-T11's monomorphization), whereas an unresolved `Var`
/// means a builtin scheme was not fully instantiated at typeck time.
pub(crate) fn contains_unbound_var(ty: &Type) -> bool {
    use std::cell::Cell;
    let found = Cell::new(false);
    let _ = rewrite_type(ty, &|i| Type::Param(i), &|v| {
        found.set(true);
        Type::Var(v)
    });
    found.get()
}

/// Declaration index shared by `Var(n)` and `Param(i)` binding tables.
fn placeholder_id(ty: &Type) -> Option<u32> {
    match ty {
        Type::Var(n) => Some(*n),
        Type::Param(i) => Some(*i as u32),
        _ => None,
    }
}

/// Walk `schema` (a type containing `Var(n)` or `Param(n)` placeholders) and
/// `concrete` (the actual argument type), recording bindings for each
/// placeholder encountered. A `Var(n)` / `Param(n)` in an
/// `Array(Var(n))` param binds `n` to the element type of the concrete
/// `Array(concrete_elem)`.
///
/// 0.1.1 G-T08: generalized to every composite `Type` variant so schematic
/// builtins and generic user-function calls share one structural unification.
pub(crate) fn collect_bindings(
    schema: &Type,
    concrete: &Type,
    arg_index: usize,
    subst: &mut Vec<(u32, Type)>,
    conflict: &mut Option<VarConflict>,
) {
    match (schema, concrete) {
        // `Var(n)` (schematic builtins) and `Param(i)` (generic schemes)
        // share one binding table; both are keyed by declaration index.
        (schema, _) if let Some(n) = placeholder_id(schema) => {
            match subst.iter().find(|(id, _)| *id == n) {
                // Already bound: a different second binding is a conflict
                // (`push(["a"], 1)`); the same type again is fine.
                Some((_, existing)) if existing != concrete => {
                    if conflict.is_none() {
                        *conflict = Some(VarConflict {
                            expected: existing.clone(),
                            found: concrete.clone(),
                            arg_index,
                        });
                    }
                }
                Some(_) => {}
                None => subst.push((n, concrete.clone())),
            }
        }
        // Composite arms bind placeholders structurally without checking
        // constructor identity or arity: a shape mismatch (e.g. `Option<T>`
        // against `Other<int>`, or a 2-tuple against a 3-tuple) still binds
        // what it can, leaving `typeck_call`'s `unify_arg_ref_aware` to
        // report `ArgTypeMismatch` instead of a misleading
        // `GenericArgInferenceFailed`.
        (Type::Array(se), Type::Array(ce))
        | (Type::Box(se), Type::Box(ce))
        | (Type::Ref(se), Type::Ref(ce))
        | (Type::Future(se), Type::Future(ce))
        | (Type::Channel(se), Type::Channel(ce))
        | (Type::Ptr(se), Type::Ptr(ce)) => {
            collect_bindings(se, ce, arg_index, subst, conflict);
        }
        (Type::Map(sk, sv), Type::Map(ck, cv)) => {
            collect_bindings(sk, ck, arg_index, subst, conflict);
            collect_bindings(sv, cv, arg_index, subst, conflict);
        }
        (Type::Result(so, se), Type::Result(co, ce)) => {
            collect_bindings(so, co, arg_index, subst, conflict);
            collect_bindings(se, ce, arg_index, subst, conflict);
        }
        (Type::Func(sp, sr), Type::Func(cp, cr)) => {
            for (s, c) in sp.iter().zip(cp.iter()) {
                collect_bindings(s, c, arg_index, subst, conflict);
            }
            collect_bindings(sr, cr, arg_index, subst, conflict);
        }
        (Type::Tuple(se), Type::Tuple(ce)) => {
            for (s, c) in se.iter().zip(ce.iter()) {
                collect_bindings(s, c, arg_index, subst, conflict);
            }
        }
        (Type::App(_, sa), Type::App(_, ca)) | (Type::StructApp(_, sa), Type::StructApp(_, ca)) => {
            for (s, c) in sa.iter().zip(ca.iter()) {
                collect_bindings(s, c, arg_index, subst, conflict);
            }
        }
        _ => {}
    }
}

/// Substitute all `Var(n)` occurrences in `ty` using `subst`.
fn substitute(ty: &Type, subst: &[(u32, Type)]) -> Type {
    // One walk for the schematic rules: `Var` is the only leaf that binds
    // (0.0.7 T04 routes the enum rules through the same shape) and the
    // composite rebuild is shared with `typed_hir::rewrite_type`.
    rewrite_type(ty, &|i| Type::Param(i), &|n| {
        subst
            .iter()
            .find(|(id, _)| *id == n)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| Type::Var(n))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typeck::typed_hir::{EnumId, StructId};

    fn info() -> (
        crate::typeck::typed_hir::EnumInfo,
        crate::typeck::typed_hir::StructInfo,
    ) {
        (
            crate::typeck::typed_hir::EnumInfo {
                id: EnumId(0),
                name: "Opt".into(),
                copy: true,
                type_param_count: 1,
                payloads: vec![vec![Type::Param(0)]],
            },
            crate::typeck::typed_hir::StructInfo {
                id: StructId(0),
                name: "Pair".into(),
                copy: true,
                type_param_count: 2,
                field_skeleton: vec![Type::Param(0), Type::Param(1)],
            },
        )
    }

    #[test]
    fn collect_bindings_walks_every_composite_variant() {
        let (enum_info, struct_info) = info();
        let schema = Type::Tuple(vec![
            Type::App(Box::new(enum_info.clone()), vec![Type::Param(0)]),
            Type::StructApp(
                Box::new(struct_info.clone()),
                vec![Type::Param(1), Type::Var(2)],
            ),
            Type::Map(
                Box::new(Type::Param(3)),
                Box::new(Type::Result(
                    Box::new(Type::Box(Box::new(Type::Ref(Box::new(Type::Param(0)))))),
                    Box::new(Type::Future(Box::new(Type::Channel(Box::new(Type::Ptr(
                        Box::new(Type::Param(4)),
                    )))))),
                )),
            ),
            Type::Func(
                vec![Type::Param(4)],
                Box::new(Type::Array(Box::new(Type::Param(5)))),
            ),
        ]);
        let concrete = Type::Tuple(vec![
            Type::App(Box::new(enum_info), vec![Type::Int]),
            Type::StructApp(Box::new(struct_info), vec![Type::Bool, Type::String]),
            Type::Map(
                Box::new(Type::String),
                Box::new(Type::Result(
                    Box::new(Type::Box(Box::new(Type::Ref(Box::new(Type::Int))))),
                    Box::new(Type::Future(Box::new(Type::Channel(Box::new(Type::Ptr(
                        Box::new(Type::Float),
                    )))))),
                )),
            ),
            Type::Func(
                vec![Type::Float],
                Box::new(Type::Array(Box::new(Type::Bool))),
            ),
        ]);
        let mut subst = Vec::new();
        let mut conflict = None;
        collect_bindings(&schema, &concrete, 0, &mut subst, &mut conflict);
        assert!(conflict.is_none(), "unexpected conflict: {conflict:?}");
        let expected = vec![
            (0, Type::Int),
            (1, Type::Bool),
            (2, Type::String),
            (3, Type::String),
            (4, Type::Float),
            (5, Type::Bool),
        ];
        assert_eq!(subst, expected);
    }

    #[test]
    fn collect_bindings_records_conflict_on_second_binding() {
        let mut subst = Vec::new();
        let mut conflict = None;
        collect_bindings(&Type::Param(0), &Type::Int, 0, &mut subst, &mut conflict);
        collect_bindings(&Type::Param(0), &Type::String, 1, &mut subst, &mut conflict);
        assert_eq!(subst, vec![(0, Type::Int)]);
        assert_eq!(
            conflict,
            Some(VarConflict {
                expected: Type::Int,
                found: Type::String,
                arg_index: 1,
            })
        );
    }

    #[test]
    fn collect_bindings_zips_mismatched_constructors_without_bogus_conflict() {
        // A shape mismatch binds what it can so `typeck_call`'s
        // `unify_arg_ref_aware` reports `ArgTypeMismatch` on the whole
        // argument rather than a misleading inference failure.
        let (enum_info, _) = info();
        let other = crate::typeck::typed_hir::EnumInfo {
            id: EnumId(1),
            name: "Other".into(),
            ..enum_info.clone()
        };
        let mut subst = Vec::new();
        let mut conflict = None;
        collect_bindings(
            &Type::App(Box::new(enum_info), vec![Type::Param(0)]),
            &Type::App(Box::new(other), vec![Type::Int]),
            0,
            &mut subst,
            &mut conflict,
        );
        assert_eq!(subst, vec![(0, Type::Int)]);
        assert!(conflict.is_none());
    }

    #[test]
    fn contains_unbound_placeholder_descends_into_tuple_and_map() {
        assert!(contains_unbound_placeholder(&Type::Tuple(vec![
            Type::Int,
            Type::Param(0),
        ])));
        assert!(contains_unbound_placeholder(&Type::Map(
            Box::new(Type::String),
            Box::new(Type::Var(1)),
        )));
        assert!(!contains_unbound_placeholder(&Type::Tuple(vec![
            Type::Int,
            Type::String,
        ])));
    }
}
