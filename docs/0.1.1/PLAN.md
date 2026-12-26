# 0.1.1 — The Generics Release

> **Codename**: TBD (settled at the release gate).
>
> **Goal**: user-written generics — a single declaration-local type-parameter
> layer shared by `func`, `struct` and `enum`, function-level generics
> (`func id<T>(x: T): T`), parameterized structs (`struct Pair<A, B>`), and
> call-site type-argument inference. Compiled by **compile-time
> monomorphization**: zero new opcodes, zero `FieldTypeTag` changes, zero
> table changes, zero `fleen-verify` / `fleen-vm` changes.
>
> **Theme**: open the abstraction-machinery era on a foundation that does not
> disturb the released bytecode format. 0.0.7 already shipped parameterized
> enums (`Type::Param`, `Type::App`, `substitute_params`, argument-dependent
> `is_copy`) and 0.0.3 shipped schematic builtins (`Type::Var`,
> `collect_bindings`); this release generalizes those two mechanisms to
> user-declared functions and structs.

---

## 0. Relationship to adjacent versions

| Version | Scope |
|---------|-------|
| 0.1.0 | complete — tuples, map mutable write + `entries`, string escapes + intrinsics, channel `close` + `select`; bytecode v10 (content-driven) |
| **0.1.1** | **generics** — unified `type_params` layer, function-level generics, parameterized structs, monomorphization, explicit `[...]` type arguments and inference; no bytecode change |
| later 0.1.x boards | the remaining abstraction machinery (traits / `impl` / bounds, operator overloading, closures, recursive types, deep `==`, iterator protocol, file I/O, …) — one board and one `PLAN.md` revision each, when scheduled |

### 0.1 Scope of this cut

`SPEC.md §13` and `docs/0.1.0/PLAN.md §0.1` use "0.1.1" as the label for the
whole abstraction-machinery backlog. This PLAN deliberately cuts **only the
generics board** out of that label and settles it end to end; every other
item on the 0.1.1 backlog keeps its destination but gets its own board and
`PLAN.md` revision when scheduled. Concretely, `website/scripts/roadmap.js`
`POST_011` removes **Generics** from the post-0.1.1 trio and leaves
**Operator overloading** and **FFI** there.

The split rule for this cut:

| Needs | Destination |
|-------|-------------|
| Unconstrained type parameters on `func` / `struct` / `enum`, monomorphization, call-site type-argument inference | **0.1.1 (this PLAN)** |
| Type-parameter bounds (`T: Ord`), `impl` blocks, traits, operator overloading | **later 0.1.x board** (traits) |
| Higher-order functions / free-variable capture, `async {}` blocks, lazy iterators | **later 0.1.x board** (closures) |
| Recursive generic types (`enum List<T> { Cons(T, List[T]) }`) | **later 0.1.x board** (recursive types) |
| Migrating schematic std builtins to Fleen source | **follow-up board** (G-T11 keeps them intact) |
| Higher-kinded types (`enum Functor<F, T>`) | **not planned** (`docs/0.1.0/PLAN.md §0.1`) |

### 0.1.1 Backlog coverage (G-T01 audit)

`docs/0.1.0/PLAN.md §0.1` lists 21 historical items destined "0.1.1".
Two of them land on **this** board (function-level generics and
`struct Pair<A, B>` parameterization); the other 19 stay on later 0.1.x
boards, each with its own future `PLAN.md` revision when scheduled. Seven
of those 19 are not named individually in the split table above or §8; the
full 21-row inventory is the `docs/0.1.0/PLAN.md §0.1` table itself, which
this PLAN does not duplicate (audit record: `docs/0.1.1/TICKETS.md`
"Backlog coverage (G-T01 bullet 3)"). HKT stays "not planned" (§8) and FFI
stays "post-0.1.x"; `website/scripts/roadmap.js` `POST_011` keeps
**Operator overloading** and **FFI** (R-T02 removes **Generics** once this
board lands).

### 0.2 Version-semantics note

0.1.x is not a semver stability promise; 1.0.0 is (PLAN 0.1.0 §0.2). The
syntax settled in §1 is intended to survive into 1.0.0; see each decision's
**Locks** line for what becomes a breaking change to reverse.

### 0.3 Breaking set

**None.** No new reserved word, no existing valid program changes meaning.
`func f<T>(` and `struct S<A>(` are new declaration shapes that were parse
errors; `f[int](...)` and `f[int]` are new expression shapes. A `[...]`
postfix after an identifier is disambiguated in the resolver: if the base
resolves to a generic function and the bracket contents are types, it is
`GenericArgs`; otherwise it stays `Index` (so `x[0]` and `a[b]` are
unchanged). The regression-first rule (SPEC §7) pins `a < b`, `x[0]`, and
`f(1) < g(2)` in the G-T05 commit (the parser change — D12): the G-T01
recap commit is docs-only, so the pins cannot land at the merge-base.

### 0.4 Settled by the maintainer (2026-12-26)

The following were approved in conversation before this PLAN was written and
are recorded here as decisions, not open questions:

- Explicit call-site type arguments use **square brackets**: `id[int](42)`.
- Declaration heads use **angle brackets**: `func id<T>`, `struct Pair<A, B>`,
  `enum Option<T>`.
- Everything else in the proposed syntax package (fully-applied type
  constructors, `curried_sig` `id<T> : T -> T`, no bare generic function
  value, ownership decided per monomorphized instance, bounds/HKT/recursive
  types out of scope).

---

## 1. Decisions

### D1 — Declaration head: shared `type_params`

A `func` or `struct` declaration may carry a declaration-local type-parameter
list in angle brackets, reusing the exact grammar and scope rules of
0.0.7 `enum` (`docs/SYNTAX.ebnf:170`):

```fleen
func id<T>(x: T): T = x
func first<A, B>(p: (A, B)): A = p.0
struct Pair<A, B> { first: A, second: B }
enum Option<T> { Some(T), None }
```

- At least one parameter; trailing comma allowed; identifiers only (no
  defaults, no bounds, no base-type names).
- Parameters live in a **declaration-local type scope**: they are not values
  and are invisible outside the declaration. They shadow outer type names
  only inside the declaration body.
- Duplicate parameter names are a resolver error (`DuplicateTypeParam`,
  mirroring 0.0.7 T03's enum parameter check).
- **Locks**: declaration head `<...>` is the canonical spelling. Reversing
  it is a source-breaking change for every generic declaration.

### D2 — Explicit type arguments: `[...]` at call sites only

At an expression-position call or instantiated function value, explicit type
arguments use **square brackets**:

```fleen
b = id[string]("hi");            // call with explicit type args
f = id[int];                     // monomorphized function value
c = f(42);
```

- Angle brackets are **not** accepted for expression-position type arguments:
  `id<int>(42)` stays a parse error (or a comparison chain) so `<` never
  becomes ambiguous with the comparison operator.
- Type-position use sites keep **both** `<...>` and `[...]` spellings
  (0.0.7 D9): `Option[int]` and `Option<int>` are the same type.
- `channel<T>(capacity)` is unchanged: `channel` is a reserved word and
  `<...>` there is part of the constructor spelling, not a generic call.

**Locks**: expression-position `[...]` is the single explicit spelling. Adding
`<...>` later would require disambiguating `<` against comparison in the
expression parser; changing `[...]` to `<...>` would break every generic call
site.

### D3 — Call-site type-argument inference

A call to a generic function infers its type parameters from the argument
types by extending the existing `collect_bindings`
(`fleen-compiler/src/typeck/builtins.rs:739`) and
`resolve_schematic_call` (`builtins.rs:628`) machinery,
generalized to every `Type` variant, including `Tuple`, `App`, `Param`,
`Map`, `Result`, `Func` and nested composites.

- **Inferred form** (`id(42)`): every type parameter must be bound by the
  arguments; an unbound parameter is `GenericArgInferenceFailed` (the
  unbound-variable rejection of `resolve_schematic_partial` generalized to
  full calls). Conflicting bindings for the same parameter are a
  `TypeMismatch` naming both types (the `VarConflict` behavior).
- **Explicit form** (`id[string]("hi")`): **all-or-nothing** — supplying `[...]`
  requires exactly the declaration's type-parameter count
  (`GenericArgArityMismatch`); partial explicit lists with the rest inferred
  are rejected.
- No higher-order unification, no bidirectional inference from return-type
  annotations, no Hindley–Milner generalization to local bindings.

**Locks**: all-or-nothing explicit lists and argument-only inference. Adding
partial explicit lists later is additive; adding return-type-directed
inference would change which programs are accepted and which diagnostics fire.

### D4 — Fully-applied type constructors and struct literals

0.0.7 D1's fully-applied rule carries forward to `struct`:

```fleen
q: Pair[int, string] = Pair[int, string] { first: 42, second: "age" };
```

- A bare `Pair` in type position is `TypeConstructorNeedsArgs`; too many
  arguments is `ArityMismatch`.
- A struct literal for a parameterized struct must spell its type arguments;
  field values do **not** infer them.
- A parameterized enum's constructor site still infers its arguments from
  payloads (0.0.7 D1), and bare zero-payload variants (`Option.None`) still
  take their type from the surrounding annotation / expected type.

**Locks**: explicit struct-literal type arguments. Inferring them from field
values later is additive; forbidding explicit arguments would be breaking.

### D5 — Compile-time monomorphization

Each `(generic function scheme, concrete type argument tuple)` pair used in
a program produces a **distinct concrete `Func`** in the final bytecode
module, with a deterministic mangled name (e.g. `id<int>` rendered into a
safe constant-pool identifier). Monomorphization runs after typeck on the
merged `TypedHir` (before `lower`), so:

- `Type::Param(usize)` and `Type::Var(u32)` **never** reach `lower`,
  `codegen`, `fleen-verify` or `fleen-vm` on any value/call/field type. This
  is a hard invariant asserted by `assert_no_placeholders` in the
  monomorphization pass and before ownership; `FieldTypeTag::of` has a
  `debug_assert!` for `Type::Var`, while declaration-site `Param` skeletons
  intentionally map to `FieldTypeTag::Unit` as in 0.0.7 parameterized enums
  (`fleen-compiler/src/codegen/bytecode.rs:206-234`, pinned by
  `gt13_no_placeholders_reach_field_type_tag_of_on_monomorphized_module`).
- `LowerCtx::func_ids` and `TypeChecker::func_signatures` keep their
  one-name-to-one-entity shape: they see only concrete instantiated names.
- Every instance is emitted into the single compiled `Module`; imported
  `pub func` schemes are instantiated in the importing module's compilation
  with no new cross-module symbol table (mangled names already exist in
  `resolver/modules.rs:141`).

**Locks (compat/rewrite cost)**: this is a compile-time-only representation
choice. Switching later to type-erased runtime tags would require changing
`Value` (`fleen-vm/src/value.rs`), `FieldTypeTag`, `struct_defs` /
`enum_defs`, bytecode version and `fleen-verify` — a full format break
gated on 1.0.0. Monomorphization is the only option compatible with the
0.0.7 D7 "no runtime type tags on non-enum values" posture.

### D6 — Ownership, `Copy` and storable discipline under `T`

- The generic **definition body** is checked structurally: a bare `T` is
  treated as an opaque parameter type, with no assumption that it is `Copy`
  or owned. Rules that need a concrete verdict (`is_copy`,
  `contains_future` / `contains_channel` / `contains_ptr`, `reject_bare_owned_arg`,
  storable-slot checks) are evaluated on **each monomorphized instance**
  using the existing 0.1.0 rules, by re-running the ownership check over the
  instantiated body.
- Consequently `id(42)` needs no `move`, while `id(move s)` needs `move` when
  `T = string`. This is the same rule a monomorphic `func id_str(s: string):
  string` follows; no generic-specific ownership syntax is introduced.
- Argument-dependent `is_copy` for `App` (0.0.7 D2) and `Tuple` (0.1.0 D5)
  extends to `StructApp`: `Pair[int, bool]` is Copy, `Pair[string, int]` is
  owned.
- `ptr[T]`, `Future[T]` and `channel[T]` remain non-storable inside generic
  struct fields / enum payloads (0.0.5 / 0.0.6 / 0.0.11 rules) for every
  instantiation.

**Locks**: per-instance ownership verdicts. Making `T` uniformly owned or
uniformly Copy at definition time would change the `move` requirements at
every call site and would be a source-breaking change.

### D7 — Bare generic function values are forbidden

A bare generic function name (`id`) cannot be used as a value (`LoadFunc`),
passed as an argument, partially applied, or assigned to a binding — there
is no instance type to monomorphize against. The **instantiated** form
`id[int]` is an ordinary function value and may be used as a value or as a
`PartialApply` base (under `#feature curry`).

```fleen
f = id;       // rejected: GenericFunctionValueNeedsArgs
g = id[int];  // ok: concrete instance
```

**Locks**: bare generic values are a compile error. Allowing them later
would require either first-class type abstractions or contextual inference
at value positions.

### D8 — Monomorphization termination

The monomorphizer uses a deterministic worklist keyed by `(scheme id,
canonical concrete type-argument tuple)`. Re-instantiating an existing key
reuses that instance (recursive generic functions therefore terminate).
Generating a new instance whose type arguments grow without bound (e.g.
`func f<T>(x: T) { f([x]) }`) is rejected with `MonomorphizationLimit` once
a per-scheme instance cap (planning value: 256) or per-module cap (planning
value: 1024) is exceeded. The caps are diagnostics policy, not bytecode
constants, and may be tuned without a format change.

### D9 — Curried declarations (`#feature curry`)

The type parameters sit on the signature line, mirroring `func`:

```fleen
#feature curry

id<T> : T -> T
id(x) = x
```

- `curried_sig` gains optional `type_params` between `ident` and `:`.
- The body line `id(x) = x` is unchanged; the resolver pairs signature and
  body by name, parameter arity **and** type-parameter count
  (`SignatureTypeParamMismatch`).
- `#feature curry` files keep their existing arrow-type and partial
  application rules; `id[int]` as a partial base behaves exactly like any
  concrete function value.

### D10 — Cross-module export and import

`pub func name<T>` and `pub struct Name<A>` export the declaration with its
type-parameter arity, mirroring `pub enum` (0.0.6 T03 / 0.0.7 T01). The
importing module spells the type arguments explicitly at use sites;
monomorphization emits the instantiated `Func` into the final module under
its mangled name. No change to `build_module_table`, `validate_imports`, or
import cycles.

### D11 — Schematic std builtins are unchanged on this board

The 0.0.3 schematic builtins (`std.arr.*`, `std.map.*`,
`std.collection.iter.*`, `std.concurrent.*`) keep their `Type::Var` table
signatures and inline/intrinsic lowering. Migrating them to Fleen-source
generic functions is a follow-up board: it changes `std` API, builtin
lowering, and the website `std.js` inline-export facts, and must not be
conflated with landing the language feature.

### D12 — Source-visible breaks and regression pins

No reserved words, no removed syntax. Regression-first pins (SPEC §7):
the G-T01 recap commit is docs-only, so the pins cannot land at the
merge-base and are committed as fixtures with the parser change (G-T03
plans them, G-T05 flips them — `docs/0.1.1/TICKETS.md` G-T03 bullet 3):

1. `identifier < identifier` (comparison) and `identifier[index]` (indexing)
   still parse and execute as before.
2. `func_name<T>(...)` and `struct_name<A> { ... }` are currently parse
   errors and become valid.
3. `id[int](42)` is currently a parse/runtime error and becomes valid.

### D13 — Curried generic declarations deferred (G-T12–G-T16 review fold)

D9's two-part `#feature curry` example (`id<T> : T -> T` followed by
`id(x) = x`, §2.3) and the `e2e/valid/generic_curried.fln` fixture in §6
are **not** part of 0.1.1. G-T06 settled the body-vs-signature type-parameter
count check as `SignatureTypeParamMismatch` (a curried body line cannot write
type parameters), and G-T12 verified that qualified generic args (`m.id[int]`)
are not parsed; therefore no source syntax reaches `PartialApply` on a
mangled instance in 0.1.1. Lower's shared `func_ids` table covers that path
when curried generics land on a later board. This decision supersedes the
D9 example and the §6 `generic_curried.fln` valid-fixture row without editing
them: `tests/resolver/invalid/generic_curried_mismatch.fln` pins the
diagnostic (`curried signature `id` declares 1 type parameter — curried body
lines cannot write type parameters (0.1.1 limitation)`), and
`tests/parser/valid/generic_curried.fln` pins the signature-line parse only.

---

## 2. Language design

### 2.1 EBNF additions (`docs/SYNTAX.ebnf`)

```ebnf
func_decl       = [ func_modifiers ] , "func" , ident , [ type_params ] , "(" ,
                  [ param_list ] , ")" , [ type_annot ] ,
                  ( "=" , expr , [ ";" ] | block ) ;

struct_decl     = "struct" , ident , [ type_params ] , "{" ,
                  [ field_decl , { "," , field_decl } ] , [ "," ] , "}" ;

curried_sig     = [ func_modifiers ] , ident , [ type_params ] , ":" ,
                  type , [ ";" ] ;

(* type_params already defined in 0.0.7: "<" ident { "," ident } [ "," ] ">" *)

(* expression-position explicit type args — square brackets only (D2) *)
generic_args    = "[" , type , { "," , type } , [ "," ] , "]" ;

postfix         = primary , { generic_args | call_suffix | index_suffix
                             | field_suffix | await_suffix | question_suffix } ;
```

The parser accepts `[...]` as a `generic_args` candidate only when its
contents parse as a type list (a base type such as `int`, a `[T]` / `map[K, V]`
/ `Result[T, E]` / named type, or a comma-separated list of those). The
resolver then decides between `GenericArgs` and `Index` by whether the base
resolves to a generic function (D2/D7); `x[0]` and `a[b]` never parse as a
type list and stay index suffixes. In type position, `named_type` already
has `type_args` with both `<...>` and `[...]` and needs no grammar change.

### 2.2 Examples

```fleen
func id<T>(x: T): T = x
func swap<A, B>(p: (A, B)): (B, A) = (p.1, p.0)
struct Pair<A, B> { first: A, second: B }

a = id(42);                       // T = int, inferred
b = id[string]("hi");             // explicit T = string
p = swap((1, "x"));               // A = int, B = string
q = Pair[int, string] { first: 42, second: "age" };

enum Option<T> { Some(T), None }
func unwrap_or<T>(o: Option[T], default: T): T {
    // D6: `Option[T]` is owned for `T = string`, so the definition body
    // spells the owned form — `choose move o`; Copy instances
    // (`Option[int]`) accept the same body, per `option_demo.fln`.
    choose move o {
        when Some(v) { v }
        when None { default }
    }
}

f = id[int];                     // concrete function value (D7)
```

### 2.3 `#feature curry` form

```fleen
#feature curry

id<T> : T -> T
id(x) = x
```

### 2.4 Explicitly rejected forms

```fleen
func max<T: Ord>(a: T, b: T): T { ... }   // bounds → traits board
func lift<F, T>(f: F[T]): T { ... }       // HKT → not planned
enum List<T> { Nil, Cons(T, List[T]) }    // recursive types → later board
g = id;                                // bare generic value → D7
id<int>(42);                              // angle args in expr position → D2
```

---

## 3. Compiler-stage changes

| Stage | Change |
|-------|--------|
| Lex | No new keywords, no new tokens. Regression pins for `<` and `[`. |
| Parse | `type_params` on `func_decl` / `struct_decl` / `curried_sig`; `generic_args` postfix on expression-position generic calls / values (D1, D2, D9). |
| Resolve | Declaration-local type-parameter scope for `func` / `struct` (shared with `enum`); `DuplicateTypeParam`; export/import of generic arity (D10); bare generic value rejection (D7). |
| Typeck | Scheme signatures (`func_signatures` gains `type_params` + `Var`/`Param` template); `convert_type` resolves `Param` against the declaration-local scope; call-site inference (D3); explicit `[...]` arity/conflict checks; `StructApp` type + `is_copy`; deferred ownership verdicts (D6). |
| Monomorphization *(new pass, between typeck and lower)* | Worklist over instantiated schemes; `Param` → concrete substitution; body cloning with rewritten `TypedHir`; mangled names; instance dedup and termination caps (D5, D8); no `Param`/`Var` escaping. |
| Lower | Resolve mangled names through `func_ids`; `LoadFunc` / `PartialApply` on instantiated values (D7); no new MIR instructions. |
| Codegen | No new opcode, no `FieldTypeTag`, no table, no version bump; content-driven v10 rule unchanged. `assert_no_placeholders` guards value/call/field types; `FieldTypeTag::of` asserts `Var` and maps declaration-site `Param` skeletons to `Unit` (D5). |
| verify / VM | **No change.** |

---

## 4. Bytecode / verify / VM impact

**Zero.** The emitted module remains v10 iff its MIR contains at least one
v10 opcode (`docs/BYTECODE.md §10`), otherwise at its content-driven
0.0.11 version. Every generic instance is an ordinary `Func` entry in the
function table with concrete `FieldTypeTag` values in `struct_defs` /
`enum_defs`; `fleen-verify` and `fleen-vm` decode and execute it with no
reader changes. The ONE hard invariant is that no `Type::Param` or
`Type::Var` survives into `TypedHir` / `lower` / `codegen`: `FieldTypeTag::of`
maps `Param` to `Unit` as a placeholder for declaration-site enum skeletons
(`codegen/bytecode.rs:205`), so a leaked generic parameter would silently
emit a wrong shape tag.

---

## 5. Ownership and type-system invariants

1. Every `Type::Param` is bound either by a declaration-local scope
   (definition body) or by a monomorphized instance (TypedHir consumed by
   lower). There is no third state.
2. `is_copy` of a monomorphized type is computed by the existing 0.0.7 D2 /
   0.1.0 D5 rules after substitution; `is_copy` of a type still containing
   `Param` is **never** queried for ownership decisions.
3. `contains_future` / `contains_channel` / `contains_ptr` are evaluated on
   instantiated bodies only; storable-slot rejections apply to every
   instance.
4. `move` / `clone` / `reject_bare_owned_arg` follow the instantiated
   function's parameter types exactly (D6).

---

## 6. Test matrix (planned)

```
tests/
├── lexer/     (no new tokens; regression pins only)
├── parser/
│   ├── valid/     generic_func.fln  generic_struct.fln  generic_call.fln
│   │              generic_curried.fln
│   └── invalid/   generic_call_angle.fln  generic_func_empty_params.fln
│                  generic_call_empty.fln
├── resolver/
│   ├── valid/     generic_params.fln  generic_pub_import.fln
│   └── invalid/   generic_dup_param.fln  generic_bare_value.fln
│                  generic_curried_mismatch.fln
├── typeck/
│   ├── valid/     generic_infer.fln  generic_explicit.fln
│   │              generic_struct_copy.fln  generic_nested.fln
│   └── invalid/   generic_arg_arity.fln  generic_infer_failed.fln
│                  generic_arg_conflict.fln  generic_bare_struct.fln
│                  generic_partial_explicit.fln
└── e2e/
    ├── valid/     generic_demo.fln  generic_option.fln  generic_pair.fln
    │              generic_recursive_call.fln  generic_move_split.fln
    │              generic_curried.fln  generic_content_version.fln
    └── invalid/   generic_monomorphization_limit.fln
```

Regression-first pins (D12) are committed as fixtures in the G-T05 commit
(the parser change): the G-T01 recap commit is docs-only, so the pins land
with G-T03/G-T05 as planned there. Comparison / indexing / `f(1) < g(2)`
behavior must stay
byte-identical, and the entire 0.1.0 e2e suite must pass with unchanged
`.expected` output. The monomorphization invariant is additionally pinned by
a unit test asserting no `Param` / `Var` reaches `FieldTypeTag::of` and a
codegen test asserting the emitted module version is unchanged for a
generics-free module.

---

## 7. Tickets

See `docs/0.1.1/TICKETS.md` — 24 cards (16 implementation across board G,
6 documentation in board E, 2 release/CI in board R). Decisions D1–D12 are
settled here; a card may reopen one only by adding a new decision entry to
this PLAN, not by editing it silently.

---

## 8. Explicitly out of scope (0.1.1 generics board)

| Item | Reason |
|------|--------|
| Type-parameter bounds (`T: Ord`), traits / `impl` | **later 0.1.x board** (traits) |
| Operator overloading | **later 0.1.x board** (traits) |
| Closures / free-variable capture, `async {}` blocks, lazy iterators | **later 0.1.x board** (closures) |
| Recursive generic types (`enum List<T> { Cons(T, List[T]) }`) | **later 0.1.x board** (recursive types) |
| Deep `==` on aggregates, non-whitelist map keys, `for x in m` | **later 0.1.x board** |
| Method-call syntax / method sugar | **later 0.1.x board** (traits) |
| Migrating schematic std builtins to Fleen source | **follow-up board** (D11) |
| Partial explicit type-argument lists (`f<int, _>(...)`) | **not planned** (D3 all-or-nothing) |
| Return-type-directed inference | **not planned** (D3) |
| Explicit `<...>` type arguments at expression position | **not planned** (D2) |
| Higher-kinded types (`enum Functor<F, T>`) | **not planned** (0.1.0 PLAN §0.1) |
| Default type parameters (`func f<T = int>`) | **not planned** |
| FFI | **post-0.1.x** (unchanged) |
