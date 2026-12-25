# 0.1.0 — The Feature-Completion Release

> **Codename**: Capstone Crane 🏗️ (settled at the release gate, 2026-12-26; lineage 0.0.1 Swift Fox 🦊,
> 0.0.2 Hermit Crab 🐚, 0.0.3 Busy Beaver 🦫, 0.0.4 Patient Ants 🐜, 0.0.5
> Careful Hedgehog 🦔, 0.0.6 Busy Beaver 🦫, 0.0.7 Mantis Shrimp 🦐, 0.0.8
> Cheeky Hamster 🐹, 0.0.9 Mending Weaverbird 🪡, 0.0.10 Loom Spider 🕸️,
> 0.0.11 Cartographer Ant 🗺️).
>
> **Goal**: the last feature release before the abstraction machinery. Four
> boards — **tuples**, **map mutable write + iteration**, **string escape +
> intrinsic completion**, and **channel `close` + `select`** — close every
> item the historical 0.0.x roadmaps parked under the label "0.1.0" **that
> does not depend on generics / traits / closures**. Bytecode moves to **v10**
> via the content-driven rule: a module is v10 iff it encodes at least one of
> the eight v10 opcodes (`MapSet` / `MapSetGlobal` / `TupleNew` / `TupleGet` /
> `TupleIs` / `TuplePayload` / `ChanClose` / `Select`); every module
> that touches none of them stays at its 0.0.11 version (v8/v9 or lower) and
> is byte-identical to 0.0.11.
>
> **Theme**: fill the remaining structural gaps the language feels in daily
> use — composite destructuring (`(a, b) = expr`), an in-place map write, a
> way to walk a map with `for`, the four missing scalar escapes, the three
> missing string intrinsics, and the two missing channel operations — without
> opening the generics / traits / closures box.

---

## 0. Relationship to adjacent versions

| Version | Scope |
|---------|-------|
| 0.0.11 | complete (release publication pending at planning time) |
| **0.1.0** | **four boards**: (A) tuples — literal, type, pattern, destructuring `let`; (B) map mutable write `m[k] = v` + `std.map.entries` for `for (k, v)`; (C) string — `\0`/`\b`/`\f`/`\uXXXX` escapes + `substring`/`slice`/`chars`; (D) concurrency — channel `close` + `select`. Bytecode v10 by the content-driven rule over four trigger opcodes |
| 0.1.1 | **the abstraction machinery** — function-level generics / traits / `impl` blocks / operator overloading / closures / recursive types revisit / full `as` conversion matrix / file I/O / `for` over user types / lazy iterators / tuples of arbitrary arity revisit (arity is fixed here) |

### 0.1 Relationship to the historical 0.1.0 label

Every 0.0.x PLAN from 0.0.2 onward carries a line of the shape
"**0.1.0** = function-level generics / traits / operator overloading / closures
/ …". Those plans were correct at the time — "0.1.0" was a *label* for "the
abstraction-machinery release", not a scope.

This release **re-labels** that work: the label "0.1.0" now refers to **this**
feature-completion release; the abstraction machinery moves to **0.1.1**. The
historical PLAN files (`docs/0.0.2/PLAN.md` … `docs/0.0.11/PLAN.md`) are
**immutable decision records** and are not edited; the split is recorded here
and in `docs/DESIGN.md §18`.

The split rule is mechanical and applies to every historical "deferred to
0.1.0" item:

| Rule | Destination |
|------|-------------|
| Needs **generics, traits, closures, or the deep-`==` recursion rule** | **0.1.1** |
| Needs **no abstraction machinery** (a new opcode, a new intrinsic, a new escape, a new keyword, a new lowering rule) | **0.1.0** (this release) |

Applied to the historical cards:

| Historical "0.1.0" item | Source | Dest |
|--------------------------|--------|------|
| function-level generics `func id<T>(x: T): T` | 0.0.7 D1 | **0.1.1** |
| traits / `impl` / type-param bounds | 0.0.7 D1/D2 | **0.1.1** |
| operator overloading | 0.0.7 §8 | **0.1.1** |
| closures `(x) => …` / free-variable capture | 0.0.8 §8 | **0.1.1** |
| recursive types revisit (`RecursiveEnum`, recursive struct) | 0.0.6 §8 | **0.1.1** |
| full `as` conversion matrix (`int as float`, From-like, user conversions) | 0.0.2 §8 | **0.1.1** |
| user-defined `Drop`; `ref` at local/global/return position | 0.0.2 §8 | **0.1.1** |
| `for` over user types / iterator protocol | 0.0.3 §8 | **0.1.1** |
| lazy iterators (`std.collection.iter` generalization) | 0.0.3 §8 | **0.1.1** |
| file I/O | 0.0.4 §9 | **0.1.1** |
| `async {}` blocks / `select!` / `join!` fan-out | 0.0.4 §9 | **0.1.1** (needs closures) |
| multi-thread executor / `Send` | 0.0.4 §9 | **0.1.1** (needs generics) |
| ptr across channels/await, even in `unsafe` | 0.0.5 §8 | **0.1.1** (needs 0.1.1 cross-task heap) |
| generic unsafe (`UnsafeCell<T>`) | 0.0.5 §8 | **0.1.1** |
| `==` on struct / array / enum / `Result` | 0.0.3 §8, 0.0.6 §8 | **0.1.1** (traits) |
| `map == map`, non-whitelist map keys | 0.0.11 §8 | **0.1.1** (traits) |
| `for x in m` (map directly as iterable) | 0.0.11 §8 | **0.1.1** (needs `for`-over-user-type protocol) |
| method-call syntax / method sugar `m.get(k)` | 0.0.3 §8, 0.0.11 §8 | **0.1.1** (traits) |
| higher-order map helpers `std.map.map`/`filter`/`fold` | 0.0.11 §8 | **0.1.1** (needs closures) |
| struct parameterization (`struct Pair<A, B>`) | 0.0.7 §8 | **0.1.1** (same type-constructor machinery as the parameterized enums 0.0.7 shipped; needs the generic-declaration layer) |
| higher-kinded types (`enum Functor<F, T>`) | 0.0.7 §8 | **not planned** ("likely never" at source — a rejection, recorded here for completeness; the split rule would send it to 0.1.1 if ever revived) |
| `Result` → std migration | 0.0.7 D9 | **done in 0.0.10** (D1) — no longer a 0.1.x item |
| **tuples** `(T1, …, Tn)` + destructuring | 0.0.3 §8, 0.0.11 D3 | **0.1.0** (this release, board A) |
| **mutable map `m[k] = v`** | 0.0.11 D2 | **0.1.0** (board B) |
| **`for (k, v)` over a map (via `std.map.entries`)** | 0.0.11 D3 | **0.1.0** (board B — via std, no `for`-over-user-type needed) |
| **extended escapes `\0` `\b` `\f` `\uXXXX`** | 0.0.9 D3, 0.0.10 §8 | **0.1.0** (board C; `\xHH` is **dropped**, see D20) |
| **`substring` / `slice` / `chars`** | 0.0.9 D3 | **0.1.0** (board C) |
| **channel `close`** | 0.0.4 §9 ("deferred", not "0.1.0 with traits") | **0.1.0** (board D) |
| **channel `select`** | 0.0.4 §9 ("deferred") | **0.1.0** (board D) |
| `for` over `string` | 0.0.9 D5 | **0.1.1** (scalar-vs-string-of-length-1 type decision; `chars` is the 0.1.0 escape hatch) |
| `\xHH` byte escape | (never actually promised; DESIGN §18 said "extended escapes") | **not planned** (see D20) |
| FFI | 0.0.2 §8, website roadmap | **post-0.1.1** (unchanged, the website "post-0.1.x" trio) |

### 0.2 Version-semantics note

The 0.0.x → 0.1.x bump is **not** a semver stability promise. `0.1.0` is the
last feature-completion release of the pre-abstraction era; `0.1.1` carries
the abstraction machinery; `0.1.2+` continue the incremental cadence. Stable
API is **1.0.0**, unchanged. The CHANGELOG `[0.1.0]` entry opens with the
same note so external observers do not read "0.1.0" as "1.0 is near".

### 0.3 Breaking set

Two source-visible breaks, both following the 0.0.9/0.0.10/0.0.11
reserved-word precedent:

1. **`select` becomes a reserved word** (board D). A program that names a
   binding / type / function `select` must rename.
2. **`\0` `\b` `\f` `\uXXXX` become valid escapes** (board C). A string that
   previously lexed as `InvalidEscape` for one of these sequences now lexes
   cleanly — the only source-visible change; programs that *relied* on the
   error (none in the test suite, none in `examples/`) must drop the
   backslash.

Everything else is additive: tuple literals `(a, b)` could not previously
parse as an expression (a parenthesized single expression is grouping, D1),
`m[k] = v` could not previously appear on an assignment LHS, and channel
`close` / `select` did not exist.

---

## 1. Decisions

### Board A — Tuples (D1–D12)

> **STATUS: board A complete (A-T01–A-T16)** — tuple literal, type, pattern,
> destructuring binding / assignment (D33), and the `for` loop-variable
> pattern slot (A-T16) all landed, together with `TupleNew` / `TupleGet` /
> `TupleIs` / `TuplePayload`, `FieldTypeTag::Tuple = 14`, verify and VM
> execution. `docs/0.1.0/TICKETS.md` A-T04 records the parser as-built
> corrections (no `Expr::Group` node; `(e,)` and `()` in expression position
> are `TupleNeedsAtLeastTwoElements`; the destructure statement's `;` is
> optional), and the post-plan D33/D34 entries below are authoritative where
> they revise D11/D12 and D1/D10. Two encoding corrections settled during the
> board: `TupleGet` is **operand-less** (the index is a runtime stack value,
> A-T10) and the v10 trigger set is **all eight opcodes** (A-T15, §2).

### D1 — Literal form

`(e₁, e₂, …, eₙ)`, `n ≥ 2`. A parenthesized single
expression `(e)` is grouping, **not** a one-tuple. There is **no** one-tuple.

### D2 — Type form and the 0.0.8 legacy ambiguity

`(T₁, …, Tₙ)`, `n ≥ 2`.
The 0.0.8 D4 legacy tuple function type `(int, int) -> int` keeps its
meaning **when it appears as the LHS of a `->`** in a function-type position.
In every other type position (parameter annotation, binding annotation,
struct field, enum payload, `map[K, V]` K/V slot, tuple element) `(int, int)`
is a **tuple type**. The ambiguity is resolved syntactically by the presence
of `->`: with `->` it is a function parameter list, without `->` it is a
tuple.

### D3 — `()` = `unit`

The empty tuple spelling `()` is accepted as an
alias for `unit`; it does **not** introduce a distinct type.

### D4 — Field access

Positional only: `t.0`, `t.1`, …, `t.(n-1)`.
Out-of-range is a typeck error (`TupleIndexOutOfRange`). No named access.

### D5 — `is_copy`

`is_copy((T₁, …, Tₙ)) = is_copy(T₁) ∧ … ∧ is_copy(Tₙ)`
(struct rule, 0.0.3 V02). The argument-dependent rule of 0.0.7 D2 carries
over: `is_copy` of a tuple with type-parameter elements is decided at the
use site once the parameters are known.

### D6 — Field read

Copy tuple: reading `t.i` is a **copy**. Owned tuple:
reading `t.i` is a **deep copy** (struct rule, 0.0.3 D4). The tuple itself is
never partially moved — `(String, int)`'s `.0` cannot be moved out; use
`clone` or `move` on the whole tuple.

### D7 — `==` rejected

`EqNotComparable` (same posture as struct / array /
enum, 0.0.3 §8 / 0.0.6 §8 / 0.0.11 D5). Deep equality waits for the 0.1.1
traits work.

### D8 — `as string` rejected

`ToStrUnsupported` (same posture as enum,
0.0.6). Tuple does not stringify.

### D9 — Tuple as map key / value

Rejected in both slots. `K`: the
whitelist `{int, bool, string}` is unchanged (0.0.11 D5) and a tuple key
would need deep `==` (0.1.1). `V`: a tuple containing a non-Copy element is
rejected by `MapValueNotOwned` (board D16 extension); a tuple of all-Copy
elements is accepted in the `V` slot.

### D10 — Tuple in choose patterns

`(p₁, …, pₙ)` joins the 0.0.7 recursive
pattern grammar. A tuple pattern is **always exhaustive** for its own arity
(a tuple has no variants), so exhaustiveness reduces to whether each element
position's pattern covers its type. Nested enum patterns inside a tuple
element reuse the 0.0.7 attempt chain; the lowering walks the tuple in order
with `TupleIs` / `TuplePayload` in the same slot discipline as `EnumIs` /
`EnumPayload`.

### D11 — Destructuring binding

Fleen's binding is `x = expr;` with no
keyword (DESIGN §3), so destructuring takes the **declaration-with-pattern**
form `(a, b) = expr;` — a new binding per pattern position, each immutable
(the mutability of the declaration site, as today). Each element's value follows D6
(Copy → copy; owned → deep copy). Binding names must be distinct
(`DuplicateBinding` on repeat). The form is
**`(pattern) = expr;`** as a statement, where `pattern` is any 0.0.7
pattern (tuple, nested enum, or-pattern). A pattern that cannot fail (a
pure binding pattern) compiles to field reads; a pattern that can fail (an
enum pattern with a non-wildcard payload) is rejected at the statement
position with `NonExhaustiveDestructure` — destructuring-binding only
accepts irrefutable patterns. Use `choose` for the refutable case.

> **Landed form (D33)**: pattern bindings take the declaration site's
> mutability, so they are **mutable** — exactly as `x = expr;` binds today,
> which is what this decision's own parenthetical says. The "each
> immutable" phrase above is the drafting slip; D33 records the correction.
> A pattern whose names are all already bound is the assignment form (D33),
> and the `NonExhaustiveDestructure` check is A-T08's typeck bullet, not the
> resolver's.

### D12 — No `let` keyword, no mixed new/existing destructuring

Fleen has
no binding keyword (DESIGN §3), so `(a, b) = expr;` is the destructuring
form and D11 governs it. Assignment destructuring — `(a, b) = expr;`
assigning into existing `a`/`b` — is **not** supported in 0.1.0; rebind
instead. A pattern that mixes new and already-bound names is
`DestructureMixedNewExisting` (split into two statements).

> **Reopened by D33** (recorded after A-T06 landed): the assignment form
> *did* land — D33 defines it. D12's mixed-name rejection is unchanged and
> remains the rule.

### Board B — Map mutable write + iteration (D13–D17)

### D13 — `m[k] = v` is upsert

Key present → overwrite the value in place.
Key absent → append a new entry at the tail (insertion order preserved,
0.0.11 D8). There is no "key must exist" mode.

> **Confirmed by B-T01** against the code, not by reading the decision:
> the rule already exists twice and the write re-applies it. `NewMap`'s
> literal path (`fleen-vm/src/vm.rs`, the `if !data.contains_key(&key) {
> order.push(k) }` guard) and `builtin_map_insert` (`std.map.insert`) both
> give exactly present→overwrite / absent→append with one `order` entry per
> key. `map { "a" -> 1, "a" -> 2 }` runs and prints `done` (the duplicate
> key overwrites; no second `order` entry). B-T06's VM arm is a
> re-application of this rule to a map popped off the stack, not a new
> semantic.

### D14 — LHS place requirement

`m` must be a **place expression** — a bare binding at the head of the
LHS: a local (by-value parameter included) or a global. A **non-bare
receiver** is rejected: `foo()[k] = v` (call base), `p.m[k] = v` (field
base), `m[k][k2] = v` (chained index), `p.q.r[k] = v` (chained field) and
`deref_ptr p[k] = v` (pointer base). A `ref` parameter base is rejected
separately by the read-only-borrow rule. The diagnostic is
`MapIndexAssignNonPlace`, and it is **typeck's**: see the stage note below.

> **Corrected by B-T01** (the recap card). The original text said "a
> **mutable** local or a mutable global" and cited the struct field-write
> rule as its precedent. That precedent says the opposite of what it was
> quoted for: field and element writes deliberately ignore `const` —
> `BYTECODE.md` §5.12 states it outright ("writes in place, so the
> `StoreGlobal` `mutable` gate does not apply") and the code agrees. Ran
> against the committed tree: `const a = [1, 2]; a[0] = 9`, `const p =
> P { x: 1 }; p.x = 9`, a **global** `const` array write and a **global**
> `const` struct field write all compile and print the written value
> (`fleen-vm` run of a four-case probe). A write does not rebind its
> target, so immutability of the target is irrelevant; only **place-ness**
> is. D14 as worded would have made `const m = map { … }; m[k] = v` an
> error while the identical array and struct forms stay legal — an
> inconsistency with no principled basis. The `mutable` qualifier is
> dropped.
>
> **Where the check runs (settled here, was undefined).** The place check
> is split by stage, so the card must say so or it will be implemented twice:
> - **resolver** owns the *shape* verdict. Every non-bare receiver
>   (`foo()[k]`, `p.m[k]`, `m[k][k2]`, `p.q.r[k]`, `deref_ptr p[k]`,
>   `deref b[k]`) is resolved into `ExprHir::AssignIndexNonPlace` (receiver
>   / index / rhs resolved; box and pointer bases included, since
>   `deref b[k] = v` parses as `deref (b[k])` and arrives as
>   `Deref(Index(..))`); it never type-checks Ok. A bare binding receiver
>   stays `AssignIndex` and is a place by construction (`const m` and a
>   by-value map parameter write normally — immutability is irrelevant,
>   only place-ness matters). The `ref` parameter base still reports
>   `AssignToRefParam` here.
> - **typeck** owns the *map-vs-array verdict* for the receivers the
>   resolver hands over as `AssignIndexNonPlace`. It types the receiver and
>   reports `MapIndexAssignNonPlace` when it is a map (or the chained map
>   read's `Result[map, string]` base), `InvalidAssignmentTarget` otherwise
>   — all five D14 shapes plus the box base give the map message for a map
>   receiver and `invalid assignment target` for an array one. Naming the
>   map rule needs the receiver's type, so this verdict cannot live in the
>   resolver: a shape test there cannot tell a non-bare **array** base from
>   a map one (B-T03's attempt mislabelled `a[0][0] = 9` on `[[int]]`,
>   `deref b[0] = 9`, `deref_ptr p[0] = 9` with the map message while still
>   missing `p.m[k]` and `mk()[k]`).
>
> **Corrected by B-T04.** The original text said "rejected at typeck", but
> the five non-bare-receiver shapes never reach typeck as `AssignIndex`;
> they arrive as `AssignIndexNonPlace` and are decided by typeck where the
> receiver's type is known. This extends the existing array index-assign
> stage (`AssignIndex` → `typeck_assign_index` → `ArrSetLocal`/`ArrSetGlobal`)
> rather than adding a new pipeline.

### D15 — No `Result` on write

`m[k] = v` is a **statement**; it produces no value. Missing-key
detection goes through `std.map.contains` / `std.map.get` (0.0.11
intrinsics).

> **Corrected by B-T01** (the recap card). The original text justified
> this by "matching `ArrSet`'s posture", which is not accurate: `ArrSet`
> is an *expression* that yields `unit`. Ran against the committed tree:
> `x: unit = a[0] = 7;` compiles and runs (prints `7`), while
> `x: int = a[0] = 7;` is `type mismatch: expected `int`, found `unit``.
> The map write is instead specified as **statement-only**. That is a
> deliberate **divergence** from the array form, chosen because a
> `unit`-valued map write would have no use and would widen D15's surface
> for nothing. Stated as a divergence, not as a precedent match.
>
> **Both halves of the enforcement must be owed by a card (settled here).**
> "Statement-only" is two rules, and the earlier text named only one:
> 1. **A consumed write is an error** — `x = m[k] = v;` (and any other
>    value position). Owed by **B-T03** (its "Added by B-T01" note).
> 2. **An unobserved write is also an error** — `m[k] = v;` as a bare
>    expression statement. Owed by **B-T04**. This half has no mechanism to
>    inherit: the array form's `unit` is discarded by `typeck_stmt` without
>    a look, so "statement-only" is not the same as "discardable". The
>    `PartialApplicationDiscarded` guard (0.0.8 D10, `check_discarded_partial`)
>    is the precedent for a discarded-value rejection, not the default
>    statement rule. Concretely, B-T04 must reject the map index-assign
>    **shape at every non-tail statement position**, not only where its
>    value is consumed — otherwise the only way to write `m[k] = v` would
>    be `x = m[k] = v`, which rule 1 forbids, leaving the feature with no
>    legal source form.
>
> The narrow alternative — keep the write `unit`-valued, exactly like
> `ArrSet`, and delete the divergence — was considered and **rejected**
> here: it would make the write silently discardable, which is the very
> shape the earlier text was trying to avoid.

### D16 — Value-slot ownership rule extends to the write

The `V` slot
rejects `Future` / `channel` / `ptr` (0.0.11 D6). The write form
`m[k] = v` re-checks the same rule at typeck. The new value transfers by
the ordinary ownership rules — an owned argument needs `move`/`clone`, a
fresh value transfers naturally.

> **Corrected by B-T01** (the recap card). The original text said the
> re-check happens "via `MapValueNotOwned`", which names the wrong
> diagnostic for the non-tuple case. `MapValueNotOwned` belongs to the
> **tuple** rule (board A D9): a tuple in `V` must have every element
> Copy. A bare `Future` / `channel` / `ptr` value reports the existing
> storable set instead — `ChannelNotStorable` / `FutureNotStorable` /
> `PtrNotStorable` — because a map value is a full value position and
> inherits the same seal a struct field, array element and box cell apply.
> `check_map_value_storable` already implements exactly this split, and
> deliberately judges D9 **before** the seal so a tuple reports
> `MapValueNotOwned` in every case (the `Future` / `channel` / `ptr`
> element included; probed — `m: map<string, (channel<int>, int)> = map {}`
> reports `MapValueNotOwned` and **not** `ChannelNotStorable`). B-T04
> therefore adds no new `V`-slot check — it only has to reach the existing
> one.
>
> **Correction (this review, before B-T03 lands): "the write cannot
> introduce a `V` the literal form would have rejected" is not true of
> today's literal form.** Probed: an **annotated empty** literal passes its
> own site — the literal reports nothing at all — and the seal comes only
> from the **annotation** (`convert_type`):
> `const g: map<string, channel<int>> = map {};` and the local
> `m: map<string, channel<int>> = map {};` each report `ChannelNotStorable`
> **twice** and no literal-site error, while a bare `m = map {};` is
> `CannotInferMapType`; the tuple spelling behaves the same way. So the
> annotation is the only `V` guard on that path, and "by construction"
> rests on the annotation, not on the literal. It still holds for the
> write — a write's target has a type by definition, so the write site has
> a `V` to seal — but the invariant must be stated as *"the annotation
> seals every map type position"*, not *"the literal rejects the V"*.
>
> **Also recorded here (new behavior this board inherits).** A `map[K, V]`
> type position now reports the seal **more than once**, and every caller
> repeats it: `func mk(): map<string, channel<int>>` reports the error 3×,
> a `map<string, channel<int>>` parameter 2×, a struct field 2×, a global
> 2×, and a **local with an annotation 2×** — while the existing
> `tests/e2e/invalid/map_value_channel.fln` (a non-empty literal in `main`)
> reports it once. The write form adds a third site, so B-T04 must state
> the expected count for its fixtures; it must not assume one diagnostic
> per bad `V`.

### D17 — `for (k, v) in std.map.entries(m)`

`std.map.entries(m) ->
[(K, V)]` is the **ninth** `std.map` intrinsic; it returns an array of
`n` tuples in insertion order (board A). `for` over `[T]` is unchanged
(0.0.3 V04); the item type is a tuple and board A's destructuring `let`
(board D11) applies to the loop variable — the parser accepts
`for (k, v) in expr { … }` by allowing the loop-variable position to be
any **irrefutable** pattern. `for x in m` (the map itself as iterable) is
**not** added — that needs the 0.1.1 `for`-over-user-type protocol
(0.0.11 §8 carries it there).

### Board C — String escapes + intrinsics (D18–D25)

### D18 — Four new escapes

`\0` → `U+0000`; `\b` → `U+0008`;
`\f` → `U+000C`; `\uXXXX` → the scalar `U+XXXX`, **exactly** four hex
digits. A string containing any of these lexes cleanly (today they are
`InvalidEscape`).

### D19 — `\u` strictness

Exactly four hex digits — `\u{1F600}` and
`\uXXXX\uYYYY` (a surrogate-pair spelling) are both `InvalidEscape`. A code
point in the surrogate range `D800`–`DFFF` is `InvalidEscape` (it is not a
scalar value). Non-ASCII scalars are spelled directly in the source file
(as today) or via `\uXXXX`.

### D20 — `\xHH` is dropped

The historical "extended escapes" card
(DESIGN §18) listed `\xHH` alongside `\uXXXX`. **`\xHH` is not added.**
Rationale: `\xHH` is a *byte* escape while `\uXXXX` is a *scalar* escape,
and the two cannot coexist without a byte-vs-scalar split running through
the whole string type. `std.str.len` already counts **Unicode scalars**
(0.0.3 V06, reaffirmed in `std/str.fln` and `std.str.index_of`), and the
0.1.0 escape set keeps that invariant uniform. `\xHH` is marked
**not planned**; if a future release needs byte literals it will add a
distinct byte-string type rather than overload `string`.

### D21 — `substring(s, start, end) -> Result[string, string]`
End-exclusive `[start, end)` (matches `range_from(a, b)`, 0.0.3 V04).
Indices are **Unicode scalar** indices (the same unit `std.str.len`
counts). `end < start` → `Err("invalid range: <start>..<end>")`. Either
bound out of `[0, len(s)]` → `Err("index out of range: <n>")`. `start ==
end` is `Ok("")`.

> **Clarified by D35** (recorded after the C-T01 recap): the listed checks
> have a precedence — `end < start` first, then the bounds (`start` before
> `end`), so `substring("abc", 5, 3)` reports the invalid range. D35 states
> the order and the probe; this text is unchanged.

### D22 — `slice(s, start, len) -> Result[string, string]`

`len < 0` →
`Err("negative length: <len>")`. `start + len > std.str.len(s)` →
`Err("index out of range: <n>")`. `slice(s, start, std.str.len(s) -
start)` is the "to the end" spelling.

> **Corrected by D35** (recorded after the C-T01 recap): D22 as written
> missed the negative-`start` bound (`start < 0` → `Err("index out of
> range: <start>")`, the `[0, len(s)]` bound D21 states) and left the
> check order unstated. D35 adds that bound, states the order (`len < 0`,
> then `start < 0`, then `start + len > len(s)`, with `<n>` in the last
> check being `start + len`), and records the probe; this text is unchanged.

### D23 — `chars(s) -> [string]`

Splits `s` into a `[string]` of
single-scalar strings in order. `chars("") == []`. A grapheme cluster
spanning several scalars (e.g. an emoji ZWJ sequence) is **not** kept
together — each scalar is its own element. This is the documented escape
hatch for the 0.1.1 `for`-over-`string` decision (0.0.9 D5), not a
grapheme-correct iterator.

### D24 — Failure mode

Both `substring` and `slice` return `Result` —
never panic, never truncate silently (matches `std.str.parse_int`,
`std.str.index_of`, `std.map.get`). `chars` cannot fail.

### D25 — Zero opcodes

All three are VM intrinsics (0.0.9 D6 / 0.0.11 D3
precedent). No bytecode change from board C alone.

### Board D — Channel `close` + `select` (D26–D32)

### D26 — `std.concurrent.close(ch) -> unit`

Closes the channel. Idempotent
(a second `close` is a no-op). After `close`:

- `send` on the closed channel → runtime error `SendOnClosedChannel`.
- `recv` still drains the **buffered residuals** (buffered channel) or
  completes the in-flight handoff (rendezvous). Once drained, `recv`
  returns **`unit`** as an EOF sentinel — not a `Result`.

> **Clarified by D36** (recorded after the D-T01 recap): close sets a
> shared `closed` flag (idempotent across `split` handles), does not consume
> the handle, and rejects only sends attempted *after* close — sends already
> parked before close (the rendezvous handoff and a full buffer's parked
> senders) stay deliverable by `recv`. Close must also wake parked receivers
> (deliver the EOF sentinel) and select waiters on that channel; otherwise
> they strand in the channel queues and turn into `ChannelDeadlock`.

### D27 — `recv` keeps its `T` return type

Returning `unit` as EOF is the
deliberate alternative to changing `recv` to `Result<T, string>` — the
latter would break every existing `recv` call site in the test suite,
examples, and std. The breaking surface of the `unit` sentinel is **zero**:
`for` over a channel never existed (0.0.4 §9), and a `recv` on a never-closed
channel behaves exactly as in 0.0.4. The type rule for `recv` becomes
"returns `T`, or `unit` if the channel is closed and drained"; typeck does
**not** require callers to handle the `unit` case — a `recv` whose result
flows into a `T`-typed slot compiles, and a closed-drained value that flows
into a `T`-typed slot is a **runtime** error `RecvOnClosedChannelTypeMismatch`
(a backstop, not a primary check).

> **Clarified by D36** (recorded after the D-T01 recap): the runtime check
> needs static `T` knowledge that existing bytecode does not carry, so the
> new v10 `ChanClose` opcode carries a `u8 payload_is_unit` operand (0/1).
> Closed-drained `recv` on a unit channel pushes `Value::Unit`; on a
> non-unit channel it raises `RecvOnClosedChannelTypeMismatch`. The unit EOF
> is therefore type-correctly observable only on `channel<unit>`; a
> non-unit channel's closed-drained `recv` is the invalid
> `recv_type_mismatch` path.

### D28 — `close` is `std.concurrent.close`, not a keyword

Following
`std.concurrent.split` (0.0.4 T07e): `close` is a module-path builtin, not a
reserved word. The breaking set is therefore limited to `select` (§0.3).

> **Clarified by D36** (recorded after the D-T01 recap): the not-a-keyword rule
> is unchanged; D36 §2 assigns the `std.concurrent.close` wiring (builtin-table
> row, typeck rewrite, ownership walk, lowering, encoding) to D-T05/D-T06.

### D29 — `select` syntax
```fleen
select {
    when ch1 { x = ch1.recv(); … }
    when ch2 { … }
    otherwise { … }
};
```

`select` becomes a **reserved word** (§0.3). Each `when` arm's condition is
a **channel place expression** (a mutable local, a mutable global, or a
function parameter of channel type). Each arm's body is a block. The
`otherwise` arm is optional. The whole `select` is an expression returning
**`int`** — the 0-based index of the first ready arm, or `-1` if `otherwise`
was taken. A `select` used as a statement discards the tag.

> **Clarified by D36** (recorded after the D-T01 recap): the arm condition
> is a bare `Ident` binding of channel type (a local or parameter; channel
> globals are impossible — `ChannelNotStorable` — and mutability is
> irrelevant since channel ops read the handle). Any other expression or
> non-channel binding is `SelectNonChannelPlace`. A select requires at least
> one `when` arm (`select {}` and otherwise-only are parse errors). Arm
> bodies (including `otherwise`) are statement blocks whose own value is
> discarded; typeck requires each to be `unit`-typed and reports
> `SelectArmTypeMismatch` otherwise.

### D30 — `select` readiness and suspension

`select` polls each arm's
channel for readiness (buffered: non-empty buffer or a waiting receiver for
`send`-arms; closed-and-drained: ready with `unit`; rendezvous: a waiting
peer). The first ready arm in declaration order wins. If **no** arm is ready:

- With `otherwise`: take `otherwise` immediately (the tag is `-1`).
- Without `otherwise`: the task **suspends** until at least one arm becomes
  ready (the same suspension machinery as `recv` on an empty channel,
  0.0.4 T07a).

> **Corrected by D36** (recorded after the D-T01 recap): the arm syntax has
> no send/recv marker, so "send-arms" and "waiting peer" are undefined;
> readiness is **recv-readiness**: buffer non-empty, or a parked sender
> (rendezvous or full buffer), or closed (a closed channel is always ready:
> residual buffer / parked senders drain first, then EOF). A parked receiver
> is not a readiness condition. A select waiter spans multiple channels, so
> it needs a multi-channel waiter registry, not the single-channel
> `senders`/`receivers` queues.

### D31 — `select` arm body

The arm body is responsible for actually
calling `recv` (or `send`) on the ready channel; the tag tells the program
*which* arm, not *what value*. This keeps `select` symmetric with `choose`
(an arm is a block, not a binding form) and avoids embedding a recv-binding
inside the `when` header.

> **Clarified by D36** (recorded after the D-T01 recap): readiness is
> recv-readiness only, so an arm body that calls `send` may still park; the
> body is not required to call `recv`. The select expression — not the arm
> body — yields the `int` tag; D-T05's "arm bodies evaluate to the tag" is
> withdrawn.

### D32 — `ChannelDeadlock` extends

A run in which every task is blocked
in a `select` with no `otherwise` and no other runnable task is a
`ChannelDeadlock` runtime error (0.0.4 T07b extension).

> **Clarified by D36** (recorded after the D-T01 recap): the existing
> deadlock scan only counts channel `senders`/`receivers` queues, so select
> waiters must be rooted, pruned, and counted by the same deadlock check; a
> sync-frame select with no `otherwise` and no ready arm is the immediate
> `ChannelDeadlock` (the `park_on_channel` sync guard).

---

### Post-plan revisions

> Decisions recorded after planning, in the form the TICKETS header requires
> ("a card may reopen one only by adding a new decision entry"). They are
> numbered after the last planning decision so no existing number moves.

### D33 — Destructuring assignment is supported (reopens D12)

> **Recorded after A-T06 landed** (2026-03-14). D12's "assignment
> destructuring is not supported in 0.1.0" was written before the resolver
> arm existed. The form then fell out of the unified `=` rule (DESIGN §3.4)
> with no extra machinery — the same `find_assign_target` predicate the plain
> `x = expr;` statement uses decides it — so it landed instead of being
> rejected. D12's text is left intact above, with the pointer this entry
> satisfies.

`(pattern) = expr;` classifies the **whole** pattern before anything is
declared, one statement one decision:

- **every name already a writable target here** → the assignment form: the
  pattern resolves to those existing `BindingId`s, nothing is declared, and
  `binding.hir_id` is refreshed exactly as `x = expr;` does it. A `const` /
  parameter / `ref`-parameter target is `AssignToImmutable`; a function name
  is `DuplicateBinding`.
- **every name new** → the binding form (D11).
- **a mix** → `DestructureMixedNewExisting` (D12, unchanged).

"Already bound here" is the same predicate as the plain statement
(`ScopeStack::find_assign_target`: the current scope, or the enclosing
binding a loop body updates up to the function boundary, DESIGN §4.5), so
the two statement forms can never disagree. The value resolves first, so
`(a, b) = (b, a);` reads the outer names.

Pattern bindings are **mutable** — the `x = expr;` declaration-site
mutability, which is the reading D11's own parenthetical gives
(`declare_pattern_binding` keeps `new_mutable = true`).

### D34 — Pattern grouping: `(p)` is the pattern `p` (extends D1/D10)

> **Recorded after A-T13 landed** (2026-12-13). D10 specified the tuple
> pattern `(p₁, …, pₙ)`, `n ≥ 2`, and said nothing about a parenthesized
> single pattern; A-T12's related finding read `(p)` as a *one-element tuple
> pattern*. The parser has collapsed it since A-T04
> (`parse_constructor_pattern`'s `LParen` arm: a one-element element list
> returns the sub-pattern), so the finding was a misreading. This entry settles the
> question A-T13 owned: grouping exists in pattern position too.

D1's "no one-tuple" rule applies in **pattern** position exactly as in value
position. Parentheses only group; they never introduce a shape, and there is
no `Pattern::Group` node:

- `when (1) { … }` is the literal pattern `1`;
- `when ((1 | 2), b) { … }` is `Tuple([Or([1, 2]), Ident(b)])` — an
  or-pattern may be parenthesized inside a tuple element;
- a one-element *tuple pattern* does not exist (there is no one-element
  tuple), so `(p,)` is not a spelling to define.

The comma after the first sub-pattern remains the sole tuple-pattern
disambiguator, mirroring value position. Pinned by the parser unit tests
`parse_paren_single_pattern_is_grouping`,
`parse_or_pattern_inside_a_tuple_element` and
`parse_one_element_tuple_pattern_is_error`, and by
`tests/parser/valid/tuple_single.fln`.

> **This entry is the authoritative statement of the rule.** `DESIGN.md` §7
> (the grammar and the grouping / trailing-comma / `()` notes) and §3.10
> (the destructuring left side) restate it for the language reference; when
> they disagree, this entry wins and the other two are corrected.

### D35 — String-intrinsic check precedence and the negative-start bound (extends D21/D22)

> **Recorded after the C-T01 recap** (2026-12-20). D21 listed its checks
> without saying which wins when both apply; D22 listed `len < 0` and
> `start + len > std.str.len(s)` without bounding `start >= 0`, so
> `slice("abc", -1, 1)` passed both. This post-plan entry is the new
> decision entry the TICKETS header requires; the D21/D22 text is unchanged
> and carries a pointer here.

**D21 precedence.** The checks run in this order: (1) `end < start` →
`Err("invalid range: <start>..<end>")`; (2) `start` outside
`[0, len(s)]` → `Err("index out of range: <start>")`; (3) `end` outside
`[0, len(s)]` → `Err("index out of range: <end>")`; then `start == end`
is `Ok("")`. So `substring("abc", 5, 3)` reports `Err("invalid range:
5..3")` (both the range check and the `start` bound fail; the range check
is first).

**D22 additional check and order.** A negative `start` is
`Err("index out of range: <start>")` — the same `[0, len(s)]` bound D21
states. The checks run in this order: (1) `len < 0` →
`Err("negative length: <len>")`; (2) `start < 0` →
`Err("index out of range: <start>")`; (3) `start + len >
std.str.len(s)` → `Err("index out of range: <start + len>")` (the `<n>`
of D22). So `slice("abc", -1, 1)` reports
`Err("index out of range: -1")`, and `slice("abc", -1, 5)` also reports
`-1` (the negative-`start` check precedes the upper-bound check) rather
than the upper bound.

**Probes** — the intrinsics are not implemented yet: calling
`std.str.substring("abc", 0, 1)` or `std.str.slice("abc", 0, 1)` prints
`Compile error: resolve: 1 error(s)` followed by
`error: undeclared variable` `std`. Against the existing language:
- D22 gap: `s = "abc"; start = -1; len = 1;` prints `(len < 0)` →
  `false`, `(start + len > std.str.len(s))` → `false`, `start + len` →
  `0` — both checks as written pass, so the negative `start` was
  unguarded.
- precedence (`/tmp/ct01/d35_order.fln`): for `s = "abc"`, `(5, 3)`
  prints `(end < start)` → `true` and `(start > std.str.len(s))` →
  `true` (both apply; D21 orders range first); `(-1, 5)` prints
  `(len < 0)` → `false`, `(start < 0)` → `true`,
  `(start + len > std.str.len(s))` → `true` (both D22 bounds apply; D35
  orders `start < 0` first, matching D21's `start`-before-`end` symmetry).

### D36 — Board D recap clarifications (extends D26/D27/D28/D29/D30/D31/D32)

> **Recorded after the D-T01 recap** (2026-12-20). The seven board-D
> decisions are complete in intent; the recap found four places where the
> text did not match the machinery or each other. This post-plan entry is
> the new decision entry the TICKETS header requires; the D26–D32 text is
> unchanged and carries pointer notes here.

**1. `ChanClose` carries a `u8 payload_is_unit` operand** (a boolean
discriminant encoded as a byte: `1` = unit payload, `0` = non-unit; `verify`
rejects any other value). D27's
`RecvOnClosedChannelTypeMismatch` backstop cannot be computed from existing
runtime state: `ChannelRecv` has no operand (MIR's `payload_ty` is discarded
at encode, and the opcode cannot change — v1–v9 modules must stay
byte-identical), and `ChannelInner.payload_kind` is set only by the first
accepted payload (a channel closed with no send has no recorded kind). The
new v10 `ChanClose` opcode therefore carries one byte stating whether its
static payload type is `unit`. `verify` validates the operand (`0` or `1`).
On closed-drained `recv`: `payload_is_unit == 1` pushes `Value::Unit`;
`payload_is_unit == 0` raises `RecvOnClosedChannelTypeMismatch` (at the recv;
for a receiver already parked when close runs, at close). Valid EOF
observation is therefore type-correct only on `channel<unit>`; a non-unit
channel's closed-drained `recv` is the invalid `recv_type_mismatch` path.
`close_drain.fln` (D-T10) uses `channel<unit>` (or observes only residuals,
not the EOF value).

**2. Close edge rules (D26).** `close` marks the shared `ChannelInner`
closed (idempotent; all split handles see it), does not consume the handle
(channel ops walk the handle read-only, like send/recv/split; a `const`
channel local works), and rejects only sends attempted after the flag is set
(`SendOnClosedChannel`). Sends already parked before close (the rendezvous
handoff and a full buffer's parked senders) are in-flight and remain
deliverable by `recv`; `recv` drains buffer then parked senders, then yields
EOF. Close wakes parked receivers (deliver EOF; non-unit → mismatch per §1)
and wakes select waiters on that channel (closed is recv-ready); without
waking them they would strand in the channel queues and turn into
`ChannelDeadlock`. `std.concurrent.close` is a builtin-table row
(`Schematic` `(channel<T>) -> unit`, Intrinsic) plus typeck rewrite,
lowering and encoding — D-T05/D-T06 own that wiring (the original cards
named only `select`).

**3. Select place, tag and arm body (D29/D31).** The condition is a channel
**place**: a bare `Ident` binding of `Type::Channel` (local or parameter;
channel globals are impossible — `ChannelNotStorable` — and mutability is
irrelevant: `const c = channel<int>(1)` compiles and send/recv work). Any
non-place expression or non-channel ident is `SelectNonChannelPlace`. The
arm condition is read-only (the handle is not moved). The select expression
yields the `int` tag (0-based declaration index of the first ready arm,
`-1` otherwise); a statement position discards it by the ordinary
statement-discard rule. Arm bodies (including `otherwise`) are **statement
blocks** whose own value is discarded; typeck requires each to be
`unit`-typed and reports `SelectArmTypeMismatch` for a non-unit arm body
(D-T05's "arm bodies evaluate to the int tag" is withdrawn — the select, not
the body, produces the tag). Parser requires at least one `when` arm
(`select {}` and otherwise-only are parse errors; D-T07's `n ≥ 1`).

**4. Select readiness and suspension (D30/D32).** D29's arm syntax has no
send/recv marker, so "send-arms" in D30 is undefined; readiness is what
makes a `recv` on that channel able to complete: buffer non-empty, or a
parked sender (rendezvous or full buffer), or closed (closed is always
ready — residual buffer/parked senders drain first, then EOF). A parked
receiver is not a readiness condition. No-ready + `otherwise` → `-1`
immediately; no-ready without → suspend until any arm channel becomes
recv-ready. A select waiter spans multiple channels, so D-T08 cannot reuse
the single-channel `senders`/`receivers` queues: it needs a multi-channel
waiter registry rooted like `channel_waiters`, woken by any arm's readiness
(send/close), pruned, and included in `has_blocked_channel_tasks` so the
no-runnable-task case raises `ChannelDeadlock` (D32; a sync-frame select with
no otherwise is the immediate deadlock, the `park_on_channel` sync guard).

---

## 2. Bytecode v10

Eight new opcodes, one new `FieldTypeTag` value, **no new table**. The
content-driven rule of 0.0.8 D13/0.0.11 D7 generalizes from one trigger to
the whole v10 opcode set.

| Opcode | Hex | Stack | Introduced by | § |
|--------|-----|-------|---------------|---|
| `MapSet` | **`0xA6`** | `m k v → m` | Board B | §5.20 |
| `MapSetGlobal` | **`0xAB`** | `k v →` (`u16 gid`) | Board B | §5.20 |
| `TupleNew` | **`0xA7`** | `−n+1` (`u16 n`) | Board A | §5.21 |
| `TupleGet` | **`0xA8`** | `t i → v` | Board A | §5.22 |
| `TupleIs` | **`0xA9`** | `t → t` | Board A | §5.23 |
| `TuplePayload` | **`0xAA`** | `t → v` | Board A | §5.23 |
| `ChanClose` | **`0xCF`** | `ch → unit` | Board D | §5.24 |
| `Select` | **`0xD0`** | `−n+1` (`u16 n, u8 has_otherwise`, then `n` channels) | Board D | §5.25 |

All eight slots were **reserved and unused** before 0.1.0 (verified against
BYTECODE.md §4.2: `0xA6–0xAE` sit inside the v2-block gap between `0xA5 ToStr`
and `0xAF NewMap`; `0xCF` is the first slot of the reserved `0xCF–0xDF` group
below `0xE0–0xFF`). No previously-assigned opcode is reassigned.

`FieldTypeTag` gains one variant:

| Tag | Value | Meaning |
|-----|-------|---------|
| `Tuple` | **`14`** | a payload / field / element whose type is a tuple |

`Map = 13` is unchanged. The `.flnc` reader accepts `field_types` /
`payload_types` bytes `{0..=14}` from v10 modules; v1–v9 modules are
unchanged and never carry `14`.

**Content-driven v10 (generalized)**. A module is v10 iff its MIR contains
at least one v10 opcode — `MapSet`, `MapSetGlobal`, `TupleNew`, `TupleGet`,
`TupleIs`, `TuplePayload`, `ChanClose`, `Select`. The decision is
**structural over the MIR** (not a byte scan — operand bytes can alias
opcode bytes, 0.0.8 D16 / 0.0.11 D7). The trigger set must equal verify's
gate set exactly (the A-T15 rule: an opcode the verifier rejects below v10
that the writer does not trigger on is unverifiable bytecode). A module that
encodes none of the eight
stays v8 (if it encodes a `PartialApply`) or v9 (if it encodes a `NewMap`)
or lower, and is **byte-identical** to its 0.0.11 output. In particular:

- every map-free, tuple-free, close-free, select-free module (including
  every current `std` module except the new `std.map.entries` caller sites)
  stays at its 0.0.11 version;
- `std.map.entries` itself is an intrinsic call and does **not** require
  v10 — only a v10 opcode in the same module does (e.g. a `MapSet`, or a
  `TupleGet` from destructuring the `entries` tuples);
- `for (k, v) in std.map.entries(m)` iterates an array of already-built
  `(K, V)` tuples: the loop body's destructuring reads each element with
  `TupleGet` and emits no `TupleNew` of its own.

**Verify** (§8 extension). v10 opcodes are rejected in v1–v9 modules with
the existing range-comparison pattern (0.0.11 §8 precedent):

- `MapSet` / `MapSetGlobal` / `TupleNew` / `TupleGet` / `TupleIs` /
  `TuplePayload` in a v1–v9 module → `V10OpcodeInV1V2V3V4V5V6V7V8V9Module`
  (the `0xA6–0xAB` block sits inside the v2 range, so a range gate cannot
  express it — the membership set is explicit).
- `ChanClose` / `Select` (`0xCF` / `0xD0`, above `V8_OPCODE_BASE`) also join
  the v10 membership set: v8–v9 reject them with
  `V10OpcodeInV1V2V3V4V5V6V7V8V9Module`, while v1–v7 trip the ascending
  v2–v8 range gates first (`V2OpcodeInV1Module` …
  `V8OpcodeInV1V2V3V4V5V6V7Module`, BYTECODE §8 as-built order).

`Select` verify additionally checks the arm count operand `n ≥ 1`,
`has_otherwise ∈ {0, 1}` and the stack shape (`pops n channels, pushes 1 int`);
`ChanClose` verify checks `payload_is_unit ∈ {0, 1}` (D36 §1) and the stack
shape (`ch → unit`). `TupleNew` verify checks `n ≥ 2` (D1). `TupleGet` has
**no** operand (the index is a runtime stack value, A-T10): verify checks
only the stack shape (`t i → v`), and the VM raises `TupleIndexOutOfRange`
when `i` is outside the tuple.

---

## 3. Type system summary

| Type | `is_copy` | `==` | `as string` | map K | map V |
|------|-----------|------|-------------|-------|-------|
| `(T₁, …, Tₙ)` | conjunction of elements (D5) | ❌ `EqNotComparable` (D7) | ❌ `ToStrUnsupported` (D8) | ❌ (D9) | ✅ if all elements Copy (D9) |

The existing rows (scalars, `string`, `[T]`, structs, enums, `map[K, V]`,
`Future<T>`, `channel<T>`, `ptr<T>`) are unchanged.

---

## 4. Std changes

| Module | Change |
|--------|--------|
| `std/map.fln` | gains `std.map.entries(m) -> [(K, V)]` (ninth intrinsic, D17). Documentation-only for the existing eight |
| `std/concurrent.fln` | gains `std.concurrent.close(ch) -> unit` documentation (the builtin lives in the compiler table, D28) — landed in D-T08 |
| `std/str.fln` | gains `substring` / `slice` / `chars` documentation (intrinsics live in the VM, D25) |
| `std/collection/iter.fln` | unchanged (lazy iterators are 0.1.1) |
| `std/result.fln` | unchanged |
| every other `std/*.fln` | unchanged; each stays at its 0.0.11 bytecode version |

---

## 5. Test matrix (planned)

```
tests/
├── lexer/
│   ├── valid/     escape_{nul,bel,ff,u}.fln       (board C)
│   └── invalid/   escape_bad_u.fln (surrogate)     escape_x.fln (still rejected)
│                  escape_short_u.fln  (\u + < 4 hex)
├── parser/
│   ├── valid/     tuple_literal.fln   tuple_type.fln   tuple_pattern.fln
│   │              destructure_let.fln select_basic.fln select_otherwise.fln
│   │              tuple_single.fln    ((1) is grouping — A-T13 as built:
│   │                                   the file must *parse*, so it lives
│   │                                   here and not under `invalid/`)
│   └── invalid/   select_no_arm.fln (zero when-arms; select has no patterns)
├── resolver/
│   ├── valid/     tuple_names.fln     destructure_distinct.fln
│   └── invalid/   destructure_dup.fln (DuplicateBinding)
├── typeck/
│   ├── valid/     tuple_copy.fln      tuple_owned.fln  map_entries_for.fln
│   │              map_set_basic.fln   close_drain.fln
│   └── invalid/   tuple_eq.fln        tuple_tostring.fln  tuple_as_map_key.fln
│                  tuple_index_oob.fln tuple_bad_field.fln map_set_non_place.fln
│                  map_set_owned_violation.fln  select_non_channel.fln
│                  select_arm_type_mismatch.fln
└── e2e/
    ├── valid/     tuple_demo.fln      map_mutable.fln   map_entries_for.fln
    │              tuple_pattern.fln   tuple_destructure.fln
    │              tuple_copy_vs_owned.fln  tuple_or_pattern.fln
    │              tuple_places.fln    (A-T14 as built: the nested-enum arm,
    │                                   the destructure forms, the
    │                                   is_copy split, the A-T13 S2 runtime
    │                                   arm, and A-T16's [(int, int)] walk)
    │              string_escapes.fln  str_substring.fln str_chars.fln
    │              select_demo.fln     close_drain.fln   v10_content_driven.fln
    │              v9_still_v9.fln     (a map-only module — stays v9)
    │              v8_still_v8.fln     (a partial-only module — stays v8)
    └── invalid/   send_on_closed.fln  (+exit, +stderr)
                   select_deadlock.fln recv_type_mismatch.fln
                   tuple_index_runtime.fln
```

The **regression-first** rule (SPEC §7) applies to the two source-visible
changes:

1. **`select` reserved word** — pin today's behavior (a program that names a
   binding `select` compiles) at the merge-base before the lexer change,
   then flip to the expected rejection in the same commit (the 0.0.11 T01
   precedent).
   *As built (D-T03):* the pin is an **e2e** pair, not the
   `tests/resolver/invalid/select_reserved.fln` this matrix originally
   listed — a reserved word is rejected by the **parser**, and the resolver
   harness `expect`s the parser to succeed, so that path would panic instead
   of pinning. `tests/e2e/valid/select_as_identifier.*` is the merge-base
   pin (binding + `const` + struct type, output byte-pinned); it flips to
   `tests/e2e/invalid/select_as_identifier.{fln,.exit,.stderr}` with the
   lexer change, the 0.0.9/0.0.11 `*_as_identifier` shape, and the type /
   function positions get their own invalid fixtures
   (`select_as_struct_name.fln`, `select_as_function_name.fln`). The D-T09
   card's resolver line is amended the same way.
2. **`\0` etc. become valid** — pin today's `InvalidEscape` for the four
   sequences, then flip to the expected acceptance in the same commit.

The **v10 content-driven** rule is pinned three ways: a v10-only module (a
trigger of the v10 set), a v9-only module (map literal, no v10 opcode), and a
v8-only module (partial, none of the v10 set).

> **As-built note (E-T01)**: §5 is the *planned* matrix; final fixture names
> and homes were settled card by card in `docs/0.1.0/TICKETS.md` (e.g. the
> four escapes are pinned in `tests/e2e/valid/string_escapes.fln` plus
> `tests/lexer/invalid/escape_*.fln`, `select` reserved-word pins are the
> `tests/e2e/{valid,invalid}/select_as_identifier.*` pairs per D-T03, and
> `select_otherwise.fln` was added to the e2e valid set). The three-way
> content-driven pin lives in `fleen-compiler/src/codegen/tests.rs`
> (module-version assertions for v10 / v9 / v8 and the operand-byte aliasing
> guard), not as `.flnc` e2e fixtures; the committed `.flnc` snapshots under
> `tests/fixtures/` pin v1–v3 streams and the inline v7 hex pin stays in the
> codegen tests.

---

## 6. Tickets

See `docs/0.1.0/TICKETS.md` — 59 cards (42 implementation across A/B/C/D,
11 documentation refactor, 3 release/CI, 3 optional historical-PLAN
annotations). Decisions referenced in the cards are settled at planning
level here; a card may reopen one only by adding a new decision entry, not
by editing it silently.

---

## 7. Explicitly out of scope (0.1.0)

| Item | Reason |
|------|--------|
| function-level generics / traits / `impl` / operator overloading / closures | **0.1.1** |
| recursive types revisit (`RecursiveEnum`, recursive struct) | **0.1.1** |
| full `as` conversion matrix / user-defined conversions | **0.1.1** |
| `==` on tuple / struct / array / enum / `Result` / `map` | **0.1.1** (traits) |
| non-whitelist map keys (tuple / enum / struct / array / `Result`) | **0.1.1** (deep `==`) |
| `for x in m` (map directly as iterable) | **0.1.1** (`for`-over-user-type protocol) |
| `for` over `string` | **0.1.1** (scalar-vs-string-of-length-1 type decision; `chars` is the escape hatch, D23) |
| `\xHH` byte escape | **not planned** (D20) |
| one-tuple `(e)` as a one-element tuple | **not planned** (D1) |
| assignment destructuring into a `const` / parameter (`AssignToImmutable`) | rejected — the writable form moved in scope with D33 |
| `async {}` blocks / `select!` / `join!` fan-out | **0.1.1** (needs closures) |
| multi-thread executor / `Send` | **0.1.1** (needs generics) |
| ptr across channels/await, even in `unsafe` | **0.1.1** |
| `recv` returning `Result<T, string>` | **not planned** (D27 — would break every call site) |
| `for` over a channel | **0.1.1** |
| file I/O | **0.1.1** |
| lazy iterators (`std.collection.iter` generalization) | **0.1.1** |
| higher-order map helpers `std.map.map`/`filter`/`fold` | **0.1.1** (needs closures) |
| method-call syntax / method sugar | **0.1.1** (traits) |
| FFI | **post-0.1.1** (unchanged) |