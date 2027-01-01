# Fleen Language Draft v0.0.4

> **Fast, Simple, Safe, Intuitive**
> Fast to compile and run · Concise and clear · Memory safe · Intuitive and friendly
>
> **0.0.2 additions**: ownership (`move` / `clone` / `box<T>` / `ref`), `?` and `Ok`/`Err`,
> and ASI (optional semicolons) are finalized — see `docs/0.0.2/ASI.md` for decisions
> and details (authoritative), `docs/0.0.2/PLAN.md` §3.5 for a summary.
>
> **0.0.3 additions**: aggregation — `struct` (§9.4), `[T]` arrays (§9.5), `for` + `Range`
> (§6) — are implemented (V01–V04); the module system (`import` / `pub`), qualified
> cross-module paths and private-access checks are implemented (V05); the `std` library
> (intrinsics, schematic `[T]`, the prelude) is implemented (V06); `std.collection.iter`
> iterator helpers (V07) and the `flint` package manager (V08) are implemented. Design
> decisions D1–D10 are recorded as settled (§11 summary table). Bytecode in `docs/BYTECODE.md` §5.12–5.14.
> The corresponding sections below have been annotated accordingly
> (content marked "0.0.2"/"0.0.3" reflects current toolchain behavior from the ticket it landed in).
>
> **0.0.4 additions**: cooperative concurrency — `async func` + postfix `await` over
> `Future<T>` coroutine frames (§6), the `channel<T>` message-passing type (§9.7), and the
> ownership boundary that keeps the async world borrow-free (§10.6). Decisions D1–D6 are
> recorded in `docs/0.0.4/PLAN.md`; bytecode v4 (async / channel opcodes 0xC0–0xC7) is in
> `docs/BYTECODE.md` §5.15. `async` / `await` / `channel` are new reserved words (§2).

---

## 1. Positioning

Fleen is a statically typed language that compiles to bytecode. Its syntax follows Python, its ownership model follows Rust, and its design philosophy is **explicit, concise, no magic**.

> **Note**: 0.0.1 requires explicit semicolons `;`; starting with 0.0.2, ASI (automatic
> semicolon insertion) is in place and semicolons are optional (explicit semicolons
> remain legal). See §3.9 for the decision rules.

- **File extension**: `.fln`
- **Compilation target**: bytecode + VM
- **Programming style**: DOP + FP, no OOP
- **Memory model**: no GC, ownership + borrowing

---

## 2. Lexical Structure

### Comments

```fleen
// single-line comment
/* multi-line comment */
```

### Identifiers

| Category | Style | Example |
|----------|-------|---------|
| Variables/functions | `snake_case` | `some_var` |
| Types/structs | `PascalCase` | `SomeType` |
| Modules | `foo.bar` | `std.io` |

### Literals

```fleen
42           // int
3.14         // float
true / false // bool
"hello"      // string
"n=${n}\n"   // string interpolation (0.0.10): `${expr}` embeds a value; `\$` is a literal `$` (D4/D5)
```

> **String interpolation (0.0.10)**: a string literal containing `${` is lexed into a
> `StringInterp` token — a sequence of literal chunks and embedded expressions — and
> lowered to a `std.str.concat` chain over the chunks (D6). A literal **without** `${`
> compiles byte-identically to 0.0.9 (it stays a plain `StringLit`). `\$` is the only new
> escape (a literal `$`; without it `$` is special only immediately before `{`, so
> `"cost: $5"` is unchanged). Inside `${}` every full expression is allowed (nested string
> literals included, D4); `int` / `float` / `bool` stringify via exactly the `as string`
> path and `string` embeds verbatim (D5). See §9 "string / interpolation" and
> `docs/0.0.10/PLAN.md` D4–D6.

### Keywords

```
func  const  struct  enum  if  elif  else  while  for  in  choose
when  otherwise  import  pub  unsafe  trusted
box  ref  deref  move  clone  as  true  false
int  float  bool  string  unit  Result
async  await  channel  ptr  addr  deref_ptr
break  continue  or  and  not  map  select
```

> The list is the lexer's keyword table (`fleen-compiler/src/lexer/lexer_impl.rs`)
> as of 0.1.0, and is kept in step with it whenever a keyword lands. Fleen has
> **no `return` keyword** (a function's value is its
> last expression). `deref` is a new keyword in 0.0.2 (reads/writes the value inside a box, see §10.3);
> `as` is a new reserved word in 0.0.2 (type conversion, see §9 "Type Conversion `as`").
> `struct` (V02) / `for` / `in` (V04) / `pub` (V05) are new reserved words in 0.0.3 —
> programs using them as identifiers are the **only** source breaking change of 0.0.3
> (the CHANGELOG ⚠️ Breaking list; see `docs/0.0.3/PLAN.md` D4/D6).
> `async` / `await` / `channel` are new reserved words in 0.0.4 (see §6, §9.6, §9.7) —
> 0.0.3 programs using them as identifiers must rename (the CHANGELOG ⚠️ Breaking list;
> see `docs/0.0.4/PLAN.md` §11). Note `Future` is **not** reserved: only the `Future<T>`
> type form is recognized in type position, and a bare `Future` identifier still names a
> user struct. `ptr` / `addr` / `deref_ptr` / `unsafe` / `trusted` joined in 0.0.5 and
> `enum` in 0.0.6 (each that milestone's source breaking set). `break` / `continue` are
> the new reserved words of 0.0.9 (the source breaking set of that milestone, D4 —
> see §6 "break / continue"). `map` is the new reserved word of **0.0.11** (the
> source breaking set of that milestone, D1 — see §9.10). `select` is the new
> reserved word of **0.1.0** (that milestone's declared breaking set, D29);
> `close` deliberately stays `std.concurrent.close`, not a keyword (D28).
> `Result` is listed above but is not a lexer keyword: it is the 0.0.10
> non-shadowable builtin type name (D2), which is why the lexer table ends at
> `select`.

---

## 3. Variables and Bindings

### 3.1 Core Principle

**Binding and assignment are the same kind of operation.**

`=` means "make the left side be the right side." The compiler distinguishes a first occurrence (binding) from a subsequent occurrence (assignment), but **users do not need to know the difference**.

```fleen
x = 42;        // make x be 42
x = 43;        // make x be 43
```

### 3.2 Mutable Bindings

```fleen
x = 42;
```

- Mutable by default
- Can be reassigned
- May carry a type annotation: `x: int = 42;`

### 3.3 Immutable Bindings

```fleen
const y = 42;
```

- `const` decorates the name
- Cannot be reassigned
- May carry a type annotation: `const y: int = 42;`

### 3.4 Assignment

```fleen
x = 43;       // x already exists and is mutable
```

- Assigning to an immutable variable → compile error
- Assignment cannot carry a type annotation

### 3.5 Rule Summary

| Operation | Syntax | Condition |
|-----------|--------|-----------|
| Mutable binding | `x = 42;` | `x` is not bound at the current position |
| Immutable binding | `const x = 42;` | `x` is not bound at the current position |
| Assignment | `x = 43;` | `x` is already bound at the current position and is mutable |
| Assignment inside a loop body | `while c { x = x + 1; }` | A mutable outer `x` already visible inside the loop body → **assignment**, not shadowing (§4.5) |
| Type annotation | `x: int = 42;` | First binding only |
| Assigning to a `const` | `y = 43` | ❌ compile error |
| Assignment with a type annotation | `x: int = 43` | ❌ compile error (already an assignment) |
| Rebinding a `const` | `const x = 43` | ❌ compile error (`x` already exists in the same scope) |
| Duplicate declaration of the same name | `func f` × 2, `func f(a, a)` | ❌ compile error (one name, one binding) |

### 3.6 Disambiguating the Three Meanings of `=`

`=` has three meanings. The compiler decides them in the following order — **there is exactly one decision path**:

```fleen
x = 42;    // (1) binding: no x at the current position (current scope, or a visible outer one inside a loop body)
x = 43;    // (2) assignment: x already exists at the current position
x = 44;    // (2) assignment: same as above, the same binding
```

| Position | Same-name binding present? | Meaning |
|----------|---------------------------|---------|
| Statement position | Not in current scope | (1) binding (if a same-name binding is visible in an outer scope → shadowing, see §4.3) |
| Statement position | In current scope | (2) assignment (must be mutable, no type annotation) |
| Statement position (inside a loop body) | A mutable binding exists in an outer scope (up to the function boundary) | (2) **assignment** (not shadowing, see §4.5) |
| Expression position | In current scope | (2) assignment |
| Expression position | Not present | ❌ error (`=` in expression position **never binds**) |

**In expression position, `=` has only one meaning: assignment**, and the target lookup **does not cross function boundaries**:

```fleen
x = 1;
func f() {
    y = (x = 2);   // ❌ error: x is not in f's scope chain; function boundaries are impenetrable
}
```

Chained assignment works the same way — the target on the right must already exist:

```fleen
b = 5;
a = b = 3;        // ✅ b is bound → assignment
a = b = 5;        // ❌ error: b is not bound
```

> **About `x = x + 1`**: an error on first occurrence (use before binding, §3.1); once bound, it is a normal assignment (2). Inside a loop body, `x = x + 1` is an assignment to the **outer** `x`; see §4.5.

> **Semicolon note**: 0.0.1 requires an explicit semicolon `;` at the end of statements.
> Starting with 0.0.2, ASI (automatic semicolon insertion) is in place and semicolons
> may be omitted (explicit semicolons remain legal). See §3.9 for the decision rules.
>
> **Semicolon rules for expression statements**:
> - When control-flow expressions such as if, while, or choose are used as statements, 0.0.1 requires a trailing semicolon (optional from 0.0.2 on)
> - In a choose-when construct, `when` clauses and the `otherwise` clause themselves take no semicolon
> - Only when the `choose` expression as a whole is used as an expression statement does it take a trailing semicolon
> - A trailing expression in a function body (the return value) takes no semicolon

### 3.7 Error Messages

#### Assigning to a `const`

```
error: cannot assign to immutable variable
  --> fib.fln:3:5
   |
 2 | const y = 42
   | ^^^^^ `y` is immutable
 3 | y = 43
   | ^ cannot assign
   |
help: use `y = 43` without `const` if you need mutability
```

#### Assignment with a type annotation

```
error: type annotation not allowed on assignment
  --> fib.fln:3:5
   |
 2 | x = 42
 3 | x: int = 43
   | ^ type annotation is only allowed on first binding
   |
help: remove the type annotation: `x = 43`
```

### 3.8 Ownership and Bindings (0.0.2)

Values fall into three categories (see §10.1 for the full model):

| Category | Types | Binding/assignment/parameter-passing semantics |
|----------|-------|------------------------------------------------|
| Copy | `int` `float` `bool` `unit`, function values | Implicit bitwise copy; everything as before (0.0.1 rules unchanged) |
| Owned | `string` `box<T>`, `Result<T, E>` containing an owned component | Single owner; moving requires `move`, copying requires `clone` |
| Borrow | `ref T` (function parameter position only, §10.4) | Read-only borrow, no transfer |

**Core rules from the binding perspective:**

```fleen
s = "hello";       // binds an owned value (the RHS is a fresh value, no keyword needed)
t = move s;        // move: s is no longer usable afterwards
t = clone t;       // deep copy: the original value remains usable
y = fib(n);        // legal: a function's return value is a fresh value, naturally transferred
```

1. Copy types **never** require `move` / `clone`;
2. An owned local variable entering a **consumption position** (top level of a binding/assignment RHS, an actual argument, a `choose` scrutinee)
   must be explicitly `move`-ed / `clone`-ed; writing it bare is a compile error (the help message suggests the missing keyword);
3. **Production positions transfer implicitly**: values at the end of a function, a block, or an if/choose branch flow out through the "exit";
   a transfer at the end of a branch is conditional, and later use reports "possibly moved";
4. Comparison operators and `print` arguments are **read-only uses**: copied automatically, never transferred;
5. Forbidden: `move deref b` (moving out of a box), `move g` (moving out of a global — reading an owned global is a deep copy and writing it replaces it),
   `move s` (where s is a `ref` parameter).

Ownership checking is a flow-sensitive analysis inside typeck (`typeck/ownership.rs`, new in 0.0.2),
per function, never crossing function boundaries.

### 3.9 Semicolons and ASI (0.0.2)

Starting with 0.0.2, semicolons are optional and the semantics are **newline-sensitive**: statement boundaries are decided at newlines, and joining statements on one line is illegal.
Architecturally, a separate **ASI pass** (a pure function in `parser/asi.rs`) is inserted between Lex and Parse:
it consumes all `Newline` tokens, inserts explicit `;` at statement boundaries, and reports `ExpectedSemiOrNewStmt`
for tokens that can neither continue nor start a statement. The token stream the pass emits is isomorphic
to 0.0.1's (all semicolons present), so the Parse phase keeps its existing logic.

> Once a statement is complete (at a newline or EOF) —
> 1. If the next token is in the **implicit terminator set** → insert `;` (terminate the statement);
> 2. If the next token is in the **continuation set** or a constructor continuation set (`else` `elif` `when` `otherwise`) → do not terminate; continuation takes precedence;
> 3. If the previous token cannot end a statement (after an operator, `=`, `,`, or a prefix keyword) → do not terminate; continue across lines;
> 4. Otherwise → error `ExpectedSemiOrNewStmt` (with a Span and a hint about what was expected).

| Set | Members |
|-----|---------|
| New-statement start set | `func` `const` `if` `while` `choose` `import`, identifiers, literals, `box` `deref` `move` `clone` `not` `!` `-` `(` `{` |
| Continuation set | `+` `-` `*` `/` `%` `==` `!=` `<` `>` `<=` `>=` `and` `or` `?` `.` `[` `(` |
| Terminator set | `}` EOF |

> Implicit terminator set = start set ∖ {`(`, `-`, `{`} ∪ {`}`, EOF}: `(` and `-` favor continuation,
> and the exemption of `{` keeps Allman style from terminating a statement (the cost: block expression
> statements need a leading semicolon).

**Trap cases** (must go into the spec and tests):

| Code | Parse result | Explanation |
|------|--------------|-------------|
| `x = 1` ⏎ `y = 2` | Two statements | Identifiers are in the start set |
| `x = 1 y = 2` (same line) | Syntax error | Newline-sensitive: joining on one line is illegal, so typos are not silently swallowed |
| `x = 1` ⏎ `- 2` | `x = (1 - 2)` | `-` is in the continuation set; binary continuation takes precedence |
| `f()` ⏎ `(g())` | `f()(g())` call chain | `(` is in the continuation set (call); write `;` to separate them |
| `f()` ⏎ `[0]` | `f()[0]` index | `[` is in the continuation set |
| `x = 1` ⏎ `!flag` | Two statements | `!` is not a binary continuation; `!flag` is in the start set |
| `if c { 1 }` ⏎ `else { 2 }` | One if-else expression | `else` attaches to that if (cross-line joining is legal) |
| `if c { 1 };` ⏎ `else { 2 }` | Syntax error | `else` does not continue an if statement that is **already terminated** (by a semicolon) |
| `{ x = 1 }` | Legal (a binding statement) | No semicolon before `}`; the parser distinguishes a trailing expression from a binding structurally |
| `x = 1` ⏎ `{ print(1) }` | Syntax error | A block expression statement starting with `{` needs a leading semicolon (`{` is not in the implicit terminator set — this is also the cost of keeping Allman style safe) |

Invariants: the rules that a `func` declaration takes no trailing semicolon, a block's trailing
expression takes no semicolon, and `when`/`otherwise` take no semicolon are unchanged;
the presence or absence of semicolons is invisible after the AST (it does not affect MIR or bytecode).
For the architecture, the precise definitions of the sets, and the full trap table, see
**`docs/0.0.2/ASI.md`** (the authoritative design).

### 3.10 Destructuring binding `(a, b) = expr;` (0.1.0 board A, D11/D12/D33)

A statement whose left side is a **parenthesized tuple pattern** is a
destructuring binding — the declaration-with-pattern form Fleen's keyword-less
`=` forces (D11/D12). The `=` after the closing `)` is the lookahead that
separates it from a grouping expression statement (`SYNTAX.ebnf`
`destructure_stmt`).

```fleen
(n, m) = (2, "x");          // binds n = 2, m = "x" — mutable (D33)
n = n + 1;                  // ordinary assignment to the new binding
(a, b) = (1, 2);            // binds both
(a, b) = (b, a);            // assignment form: both already bound → swap
((x, y), z) = ((1, 2), 3);  // nested tuple pattern
```

**Rules:**
- **One statement, one decision (D33)**: every name already a writable target →
  the assignment form; every name new → the binding form; a mix is
  `DestructureMixedNewExisting` (split it into two statements, D12).
- **Shape**: the left side is a parenthesized **tuple pattern** at the top
  level; each element is any 0.0.7 recursive pattern (a nested tuple, a
  binding, `_`). A one-element `(a)` is grouping and never reaches this form:
  the parser requires a top-level tuple pattern, so `(a) = 1` is the ordinary
  assignment `a = 1` (the parentheses just group the target).
- **Irrefutable only (D11)**: a pattern that can fail — an enum pattern with a
  non-wildcard payload — is `NonExhaustiveDestructure`; use `choose` for the
  refutable case.
- **Names must be distinct** within one statement (`DuplicateBinding`, D11).
- **Element values follow the field-read rule (D6)**: a Copy element is
  copied, an owned element is **deep-copied**, so the source tuple stays
  usable — `(s, n) = p;` deep-copies `p.0`. Destructuring never partially
  moves a tuple: to transfer an element, `move` the whole tuple (or
  `choose move` it).
- **Lowering reuses the pattern matcher, not a special case**: a destructuring
  statement compiles to the tuple's field reads (`TupleGet`, §9.11) followed by
  the shared sub-pattern match recursion. That recursion does have a failure
  edge, but typeck's irrefutability requirement (`NonExhaustiveDestructure`)
  makes it unreachable — an element or-pattern (D34) still lowers through the
  same recursion, including its alternative blocks.

---

## 4. Scopes and Shadowing

### 4.1 Block Scopes

Every `{}` is a **new scope**.

```fleen
if cond {
    x = 42;      // binding inside the block
};
print(x);        // error: x is not in scope
```

### 4.2 Function Scopes

A function body is an **independent scope**.

```fleen
x = 42;
func foo() {
    x = 43;      // a new binding, unrelated to the outer x
}
```

### 4.3 Shadowing

#### Shadowing is allowed

An inner scope may rebind a variable with the same name.

```fleen
x = 42;
if cond {
    x = 43;      // a new binding, shadowing the outer x
};
print(x);        // 42 (the outer x was not modified)
```

#### Mutability must match

**When shadowing, the inner and outer bindings must have the same mutability.**

| Outer | Inner | Allowed? |
|-------|-------|----------|
| Mutable | Mutable | ✅ |
| `const` | `const` | ✅ |
| Mutable | `const` | ❌ |
| `const` | Mutable | ❌ |

```fleen
// allowed
x = 42;
if cond {
    x = 43;          // mutable shadowing mutable
};

const x = 42;
if cond {
    const x = 43;    // immutable shadowing immutable
};

// not allowed
x = 42;
if cond {
    const x = 43;    // error: mutability mismatch
};

const x = 42;
if cond {
    x = 43;          // error: mutability mismatch
};
```

#### Semantics of shadowing

**Shadowing is "replacement of the same kind", not "define new variables however you like".**

- The inner `x = 43` is a **new binding** and does not affect the outer one
- The outer `x` still exists but is not visible in the inner scope
- After leaving the inner scope, the outer `x` becomes visible again

#### Functions do not participate

A function body is an independent scope and is **not subject to the outer shadowing rules for user variables**. Function boundaries are **impenetrable**: bindings inside a function are never compared for shadowing against same-named user variables outside it.

```fleen
x = 42;
func foo() {
    const x = 43;    // legal: inside a function is a new scope, not shadowing
}
```

#### Parameters may be shadowed (an in-function exception)

Function parameters are bindings within the function body and are **not protected by the "functions do not participate" rule**. A function parameter may be shadowed inside the body by a new binding of the same name, with **no mutability-consistency check** (a parameter is not an outer user declaration):

```fleen
func f(x: int): int {
    x = 2;      // legal: inside the function body this shadows the parameter, not an assignment
    x
}
```

#### Exception to shadowing: builtin function names

A user binding with the same name as a builtin function (such as `print`) does not count as a conflict and simply overrides it: the user may declare their own `print` with `print = 42;`, after which the name refers to the user binding.

---

### 4.5 Assignment Rules Inside Loop Bodies

The body of a `while` (and of a `for`, 0.0.3) is a **loop scope**. When `x = expr` appears inside a loop body (including its nested blocks):

- If `x` already exists in the current scope (the loop body itself) → (2) assignment (as usual)
- Otherwise, if an `x` that is **already visible within the current function scope before the current position** exists and is a **mutable user variable** → (2) **assignment**, not shadowing
- Otherwise → (1) binding (a new shadow or a first binding)

This makes the counter idiom work as expected:

```fleen
x = 0;
while x < 10 {
    x = x + 1;    // an assignment to the outer x, not shadowing
};
```

Conversely, if the outer `x` is immutable (`const` or a parameter), `x = expr` inside the loop body is a **compile error** (assignment to an immutable binding):

```fleen
const x = 0;
while x < 10 {
    x = 1;      // ❌ compile error: cannot assign to a const
};
```

Lookup in a loop scope does not cross function boundaries: a loop inside a function body cannot assign to a global or to a same-named outer binding. If the function has no corresponding local binding, `x = 1` is a **new binding within the loop scope** (shadowing semantics), not an assignment to the outer variable:

```fleen
x = 0;          // global x
func f() {
    while true {
        x = 1;  // a new binding (inside the loop body); does not write the global x
    };
}
```

In expression position, `=` inside a function **cannot** bind a global: in `y = (x = 1);`, if `x` is not declared inside the function, it is a compile error (§3.6).

> Shadowing inside a loop body is still available, but can only occur **in nested blocks of the loop body**. When the outer binding is `const`, `while c { const x = ... }` is a shadowing error due to a mutability mismatch (§4.3).

### 4.4 Shadowing Error Messages

#### Shadowing with a mutability mismatch

```
error: shadowing must preserve mutability
  --> fib.fln:3:5
   |
 2 | x = 42
   | ^ outer `x` is mutable
 3 |     const x = 43
   |     ^^^^^ inner `const` does not match outer mutability
   |
help: use `x = 43` for a mutable shadow, or rename the variable
```

---

## 5. Functions

```fleen
// single-line function
func add(a: int, b: int): int = a + b

// multi-line function
func fib(n: int): int {
    if n < 2 { n }
    elif n == 2 { 1 }
    else { fib(n - 1) + fib(n - 2) }
}

// no return value
func greet(name: string) {
    print("Hello, ", name);
}

// functions are first-class values
func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)
result = apply(add, 1, 2);
```

**Rules:**
- The `func` keyword defines a function
- Single-line: `= expr`
- Multi-line: `{ block }`, where the last expression is returned automatically
- Functions are first-class values: they can be assigned, passed, and returned
- No `return` keyword (0.0.1 does not implement early returns for now)

### Curried declarations (0.0.8)

A file opts in with one header directive, written before its first declaration:

```fleen
#feature curry
```

In such a file a function is declared in **two parts** — a one-line *signature* holding an
arrow function type (§9), then a *body* naming the parameters:

```fleen
add: int -> int -> int
add(a, b) = a + b

greet: string -> string
greet(name) { name }
```

- The signature is the **body's type**. For an `async` function it names the type the body
  returns (`async half: int -> int -> Result[int, string]`); callers still see `Future<T>`,
  and the flag never changes a call site's type.
- `func` is forbidden in a flag-on file (`FuncFormForbiddenInCurryFile`), and the two-part
  form requires the flag — each file has exactly one declaration form (D2/D3).
- `pub` and the `async` / `unsafe` / `trusted` modifiers belong on the signature line only
  (`PubOnCurriedBody`, `ModifierOnCurriedBody`); duplicate parameter names are
  `DuplicateParam`.
- The resolver pairs the parts **by name**, in declaration order, and requires matching
  arity (`BodyWithoutSignature`, `SignatureWithoutBody`, `SignatureArityMismatch`). All
  signatures are registered before any body is checked, so recursion and forward references
  behave as in a flag-off file. The matched pair is then an ordinary function (D3).
- The flag is **per file, never per project** (D6): a flag-off module may import and call a
  flag-on module's functions at full arity, and a flag-on file may call a flag-off `func` at
  full arity — only the declaration form is per file. Partial application is decided at the
  call site, not by the imported file's flag (§10.8, D5).
- The legacy tuple spelling `(int, int) -> int` remains legal and denotes the same type as
  `int -> int -> int` (§9).
- The header directive is newline-terminated and may appear only before the first item
  (comments and blank lines do not end the header region); a duplicated directive is
  `DuplicateFeature`, an unknown feature name is `UnknownFeature`, and any `#` after the
  first declaration is `FeatureDirectiveMisplaced` (D1).

### Closures (0.1.3, D1/D2)

An expression-position **closure literal** — `|params| body` — is an ordinary function
value (§9 *Function Types*, §10.1): no new reserved word, no new type, no new opcode.

```fleen
inc = |x: int| x + 1;             // single expression body
n = 5;
add = |x: int| x + n;             // captures the local `n` (Copy → snapshot)
pair = |a: int, b: int| { a + b }; // `{ block }` body; trailing comma before `|` is legal
k = || 42;                        // zero parameters
h: (int) -> int = |x| x * 2;      // unannotated param — inferred from the expected Func type
```

- **Grammar** (D1, SYNTAX.ebnf `closure_expr`): `|` then a comma-separated parameter list,
  then `|`, then a body. A parameter is `name` or `name: type`; the list may be empty
  (`||`); a trailing comma before the closing `|` is tolerated; a missing body or a
  malformed parameter annotation is a parse error. `|` is a `TokenKind::Pipe` — the
  expression parser accepts it in primary position only, so it never conflicts with the
  `p₁ | p₂` or-pattern of `choose` (§7).
- **Type**: every closure is `Type::Func` — a **Copy** type like every function value
  (§10.1), passed, returned, stored in a struct field, and called through the ordinary
  indirect `CallValue` path. `std.arr.map` / `filter` / `foldl` / `foldr` and the
  `std.collection.iter.*` helpers consume closure values through the same function-typed
  parameter slots as named functions (D7, §11).
- **Parameter typing** (C-T03): an unannotated parameter takes its type from an expected
  `Func` type — a binding/const annotation, a function return type, a branch/literal tail,
  a struct field, or a call argument whose parameter is a concrete function type (or a
  placeholder-free `Func` scheme parameter). A generic callee whose function parameter
  still mentions declaration type parameters is **not** a hint source; an unannotated
  parameter with no expected type is `ClosureParamTypeUnknown`. An expected function type
  with a different arity reports `ArityMismatch`.
- **Captures** (D2): free variables of the body that resolve to a local or a global
  binding are captured, in first-use order:
  - a **Copy** capture (`int` / `float` / `bool` / `unit`, a Copy struct, a function value)
    is a snapshot of the value at closure-creation time;
  - an **owned** (non-Copy) capture is **moved** into the closure — the binding is
    unusable in the enclosing scope afterwards (`UseAfterMove`);
  - a **global** capture is snapshotted at creation (Copy: the value; owned: a deep copy),
    so later global writes are not observed by an existing closure;
  - **function / builtin / generic-function names** inside the body are not captures —
    they are resolved by name (a generic call such as `id[int](x)` works inside a
    closure); a local capture whose type mentions a type parameter is substituted per
    monomorphized instance (a closure inside a generic function);
  - an undeclared identifier is the ordinary resolver error (`UndeclaredVariable`), and a
    closure naming itself in its own initializer is `UndeclaredVariable` too.
- **Frozen captures** (D2): after a closure captures a binding, the enclosing scope may
  not mutate it — `MutationOfCaptured` (the diagnostic's note points at the capturing
  closure). The rule applies to **Copy** captures as well (a closure is a snapshot, so a
  later write would silently be ignored). The frozen set is unioned at `if` / `choose` /
  `select` joins (sibling branches do not leak into each other) and across the back edge
  of `while` / `for` (a closure created in a loop body freezes its captures from the next
  iteration onward). Inside the closure body a capture is the closure's own local value,
  so re-binding it there is legal; nested closures re-freeze at their own level.
- **Boundaries**:
  - `ref` captures are rejected — `RefCapturedByClosure` (a borrow cannot outlive the
    call it belongs to);
  - fork-handle captures are rejected — `ForkHandleCapturedByClosure`: a `channel<T>`,
    `Future<T>` or `ptr<T>` binding (bare or inside a container) cannot be captured,
    because a function value is Copy and copying a closure deep-copies its capture list
    (channels have `std.concurrent.split` as the one fork point; `Future` / `ptr` are
    move-only);
  - recursive / mutually recursive **local** closures are not supported — recursive
    callables are named `func` declarations (PLAN D1 C-T04 addendum: fallback (a) retired
    for 0.1.3, so the bytecode ceiling stays v10).
- **Body context** (C-T04): the body is its own frame. `break` / `continue` cannot cross a
  closure boundary (loop depth 0 inside the body → `BreakOutsideLoop` /
  `ContinueOutsideLoop`); `?` propagates from the closure's own expected `Result` return
  type and is `QuestionOutsideResultFn` otherwise; a closure does **not** inherit the
  enclosing function's `unsafe` / `trusted` status (pointer operations are rejected inside
  a closure body).
- **Lowering** (D1, C-T04): lowering synthesizes one top-level function per closure —
  variable captures become its leading parameters, closure parameters follow, and the
  body's locals start after them — and emits `LoadFunc` + the capture values +
  `PartialApply(k)` (the existing v8 opcode, `k` = number of variable captures; a
  closure with no variable captures emits a bare `LoadFunc` with no `PartialApply`).
  Codegen, `MirInstrKind`, `fleen-verify` and `fleen-vm` are untouched: **zero new
  opcodes, no v11**; the content-driven bytecode rules are unchanged, so a closure-free
  module stays byte-identical and a capture-bearing closure module with no v9/v10 trigger
  is v8.

---

## 6. Control Flow

### if / elif / else

```fleen
if x > 0 {
    "positive"
} elif x < 0 {
    "negative"
} else {
    "zero"
};
```

`if` is an expression and has a return value. **Note: 0.0.1 requires a semicolon at the end of expression statements (from 0.0.2 on, ASI makes it optional, §3.9).**

### while

```fleen
while x < 10 {
    x = x + 1;
};
```

**Note: 0.0.1 requires a semicolon at the end of expression statements (from 0.0.2 on, ASI makes it optional, §3.9).**

**0.0.1 only implements `while`; `for` did not exist until 0.0.3 (V04, §6 below).**

### for (0.0.3)

```fleen
// Sum an array
total = 0;
for x in [1, 2, 3, 4] {
    total = total + x;
};

// Iterate a range (constructed via std.collection.range; there is no `..`
// operator syntax in 0.0.3 — D5, PLAN §2): `range(n)` is 0..n,
// `range_from(a, b)` is a..b (both end-exclusive)
for i in range_from(0, 10) {
    print(i as string);
};

// 0.1.0 board A (A-T16, D17): the loop-variable slot accepts an
// IRREFUTABLE pattern, so a tuple element is destructured in the head.
for (k, v) in std.map.entries(m) {
    print("${k} -> ${v}");
};
for (i, _) in [(1, 10), (2, 20)] { print(i as string); };   // `_` drops a position
for _ in range_from(0, 3) { print("tick"); };               // no element wanted
```

**Rules:**
- The iterable must be an **array** `[T]` or a **`Range`**; a `Range` iterates `start, start+1, …, end-1` (end-exclusive, so the range is empty when `start == end`)
- The loop variable is a **fresh immutable binding** per iteration — the body cannot assign to it
- **The slot is an irrefutable pattern** (0.1.0 A-T16, D17): an ident, `_`, or a tuple pattern over the element type (`for (k, v) in [(1, 2)]`, nested: `for ((a, b), c) in …`). A refutable pattern (a literal, a payload-bearing enum pattern) is `NonExhaustiveDestructure` — the loop head has no attempt chain to fail inside, so the destructuring statement's rule (§3.10, D11) applies unchanged
- Every name the pattern binds is **immutable** — the 0.0.3 D4 loop-variable posture, deliberately not §3.10's mutable statement binding; each is a fresh per-iteration binding
- `_` is a wildcard, not a name: it declares nothing (§3.10's rule, applied in the loop head), so `(_, _)` in one pattern is no duplicate binding and the 0.0.3 "repeat without an element" idiom `for _ in xs { … }` stays legal
- The iterable expression is **evaluated once**, before the loop begins
- The loop variable is **out of scope** after the loop (it is a fresh binding, not an outer binding)
- `for` yields `unit` (it is a statement, not an expression with a return value)
- Assignment to an outer mutable variable inside the loop body works like a `while` body (§4.5)
- `for` and `in` are now **reserved keywords** (breaking change from 0.0.2)

### break / continue (0.0.9, D4)

```fleen
x = 0;
while true {
    x = x + 1;
    if x > 3 { break; }        // exit the innermost enclosing loop
};

for i in range_from(0, 10) {
    if i % 2 == 0 { continue; }  // jump to the next-iteration edge
    print(i as string);
};
```

**Rules:**
- **Statements, not expressions** (D4): `break` / `continue` are unit-valued
  statements — the grammar has no `break <value>` form (`x = break` is a parse
  error), and there is no labeled break (`break outer` rejected; nested loops
  use a flag or a helper function). `break` exits the innermost enclosing loop
  (`while` or `for`); `continue` jumps to the innermost loop's next-iteration
  edge (for `for` that is the index advance — skipping the body's remainder
  but never the increment)
- **Loop context only**: legal inside `while` bodies and `for` bodies (over
  arrays and `Range` alike); a typeck check rejects them at top level, in a
  function body without a lexically enclosing loop, and inside `choose` arm
  bodies (`BreakOutsideLoop` / `ContinueOutsideLoop` with the containment
  rule spelled out in the help text)
- **No boundary crossing** (D4's lexical containment): a `break`/`continue`
  may not escape the function that lexically contains the loop — nested
  `func` / `async func` declarations clear the loop context for their extent,
  so the keywords inside them are rejected the same way
- **Lowering**: both lower to `Jump` — no new opcode (D6). The loop's exit /
  continue edges are resolved after the body is lowered (the deferred-terminator
  patching `lower_if` uses); at both edges the stack depth equals the loop-head
  depth (the BUG-1 spill rule applies at every conditional terminator in the body)
- **ASI**: the keywords are statements like any other — they start and end a
  statement, so `break` ⏎ `x = 1` inserts the semicolon at the line break and
  `{ break }` needs none before `}` (rule 2 never inserts before a closing brace)
- `break` and `continue` are **reserved words** — the source breaking set of
  0.0.9 (programs using them as identifiers must rename; the 0.0.5/0.0.6 precedent)

### async / await (0.0.4)

```fleen
// async function: the caller sees Future<T>; the body still returns T
async func producer(c: channel<string>) {
    c.send("hi");              // a fresh value transfers naturally (§9.7, D6)
}

async func fib(n: int): int {
    if n < 2 { n }
    else { fib(n - 1) await + fib(n - 2) await }   // await binds like a postfix suffix
}

// driving a future
f = fib(10);
n = f await;                   // postfix: Future<int> → int (drives to completion)
fib(10) await;                 // statement form: drive and discard the payload

// `e await?` composes with ? — inside a Result-returning function:
func halve(n: int): Result<int, string> {
    v = half(n) await?;        // (half(n) await)? — the §8 propagation rules
    Ok(v)
}
```

**Rules:**
- `async func f(...): T` — calling `f` does **not** run the body: it packages the arguments
  into a coroutine frame and returns a `Future<T>`; the body runs when something drives the
  future (`e await`, or the executor via `std.async.run`). `Future<T>` is non-Copy — it moves
  like any owned value, and it can be driven only once
- `await` is a **postfix operator** (reserved word), binding with the tightest suffixes
  (`() [i] .f await ?` — chain left-to-right, same layer as `?`), so `Future<T>` stays a
  first-class, passable value and `fib(n - 1) await + fib(n - 2) await` needs no parentheses
- **Cooperative executor** (single-threaded, in the VM): a task runs until a suspension
  source — `std.io.sleep(n)`, `std.async.yield_now()`, or a channel `send`/`recv` that cannot
  proceed — yields; ready tasks always run before timer-parked ones. `std.async.run(tasks:
  [Future<unit>])` spawns all the roots, runs them to completion round-robin, and joins
  (usable inside an async body too — a nested, re-entrant join)
- A **top-level** `e await` (or `std.async.run(...)`) in `main` boots a blocking drive that
  runs the scheduler until the root completes — a normal program "just works", preserving
  the single-command simplicity
- Inside an async body a suspension source needs **no explicit await**: the compiler lowers
  `std.io.sleep(n)` to the call followed by a `Suspend` (the task parks until its timer
  fires); a synchronous caller gets a no-op
- A panicked/failed future surfaces its error at the awaiting site as a runtime error, like
  any other
- **Out of scope in 0.0.4** (deferred to 0.1.0 with traits/generics): `async {}` blocks,
  `select`/`join!` fan-out, language-level composing/generic async (`dyn Future`-style
  polymorphism) — see `docs/0.0.4/PLAN.md` §9
- The ownership boundary of async code (no `ref`, no global writes) is §10.6; the bytecode
  (coroutine frames, opcodes 0xC0–0xC7) is `docs/BYTECODE.md` §5.15; decisions D1–D6 are in
  `docs/0.0.4/PLAN.md`

---

## 7. Pattern Matching: choose

> **0.0.7 (implemented)**: the pattern grammar is **recursive** — full multi-payload
> destructuring `when Pair(a, b)` (0.0.6's "first payload only" limit is lifted),
> nested patterns `when Ok(Some(x))`, or-patterns `when 1 | 2` (alternatives must
> bind the same names with the same types), and type guards `when v: int`
> (compile-time ascription, NOT a runtime type test). Exhaustiveness treats an
> or-pattern as the union of its alternatives' coverage. See
> `docs/0.0.7/PLAN.md` D4–D7. The notes below describe the 0.0.7 state, with
> the **0.1.0 board A** additions marked inline (tuple patterns, D10;
> pattern grouping, D34).

```fleen
choose value {
    when 0 { "zero" }
    when 1 { "one" }
    when x if x > 10 { "big" }
    otherwise { "other" }
};
```

**Rules:**
- No `fallthrough`
- `otherwise` must be present (or the compiler can prove exhaustiveness)
- Guard conditions with `if` are supported
- `when` patterns support literals (including negative numbers), identifier bindings, and — from 0.0.7 — constructor patterns (multi-payload enum variants, nested `Ok(Some(x))` shapes, or-patterns, type guards)
- No `match` / `switch`
- **Semicolon rules**: `when` clauses and the `otherwise` clause themselves take no semicolon; only when the `choose` expression as a whole is used as a statement does it take a trailing semicolon

**Pattern syntax (P5 addition + 0.0.7 recursive grammar, T02; 0.1.0 tuples
D10/D34):**
```text
pattern            = or_pattern
or_pattern         = typed_pattern , { "|" , typed_pattern }
typed_pattern      = constructor_pattern , [ ":" , type ]
constructor_pattern
                   = neg_pattern | literal | ident
                   | result_pattern | enum_pattern
                   | grouped_pattern | tuple_pattern
neg_pattern        = "-" , (int_lit | float_lit)
result_pattern     = ( "Ok" | "Err" ) , "(" , pattern , ")"
enum_pattern       = ident , [ "(" , pattern , { "," , pattern } , ")" ]
grouped_pattern    = "(" , pattern , ")"                    (* (p) is p, D34 *)
tuple_pattern      = "(" , pattern , "," , pattern , { "," , pattern } , [ "," ] , ")"   (* n >= 2, D10 *)
```

- **Or-patterns (D6)**: `p₁ | p₂` matches when any alternative matches. All
  alternatives must bind the **same names with the same types**
  (`OrPatternBindingMismatch` otherwise). Exhaustiveness counts the **union**
  of the alternatives' variant coverage. `:` binds tighter than `|` —
  `a: int | b: string` parses as `(a: int) | (b: string)`.
- **Type guards (D7)**: `pattern : Type` ascribes the scrutinee to `Type`
  (compile-time only; the type must equal the scrutinee type — there are no
  supertypes, so a mismatch is `PatternTypeMismatch`). No runtime work is
  emitted; on a scalar scrutinee a bare-ident guard does not contribute
  coverage (an `otherwise` arm is then still needed).
- **Multi-payload + nested patterns (D4/D5)**: every payload of a variant
  pattern is a full recursive pattern, so `when Rect(w, h)` binds both
  payloads and `when Ok(Some(x))` lowers as an unwrap → re-park → inner-test
  chain (BYTECODE §5.17 lowering). A payload count mismatch is
  `ArityMismatchInPattern` (strict — including `when Point(x)` on a
  zero-payload variant); exhaustiveness is **payload-aware**: a literal
  payload pattern never covers its whole payload type (`when P(1, x)` alone
  does not cover `P`).
- **Tuple patterns (0.1.0 board A, D10)**: `(p₁, …, pₙ)` matches a tuple
  scrutinee position by position; every element is a full recursive pattern,
  so nested enum patterns (`when (Ok(v), n)`) and nested tuples
  (`when ((a, b), c)`) work. An owned tuple scrutinee needs `choose move t`
  like any other owned scrutinee. A tuple has no variants, so exhaustiveness
  reduces to element totality: the guard-free **single arm** whose tuple
  pattern is total at every position is accepted without `otherwise` —
  `when ((A | B | C), n)` covers `(E, int)`, `when (A, n)` does not, and
  element totality follows the payload-aware rule above (`(x, y)` and
  `(_, n)` are total, a literal element is not). Cross-**arm** composition is
  not computed for a tuple scrutinee: `when (A, n) { … } when (B, n) { … }
  when (C, n) { … }` still needs `otherwise` (the 0.0.9 cross-arm rule
  applies inside one enum variant's payload positions, not across tuple
  arms — `docs/0.1.0/PLAN.md` D10 as built).
  **The `for` loop head is a third pattern site** (0.1.0 A-T16, D17): an
  irrefutable pattern over the iterable's element type, so
  `for (k, v) in std.map.entries(m)` destructures in the head — see the
  `for` rules above (immutable per-iteration bindings, `NonExhaustiveDestructure`
  for a refutable shape, `_` declares nothing).
  **Tuple patterns *inside* a payload position do compose** (0.1.0 A-T15):
  a tuple is a product, so `when V((Some(x), None))` splits its tuple
  position exactly like the two-payload spelling, and the four
  complementary arms cover `V((Option<int>, Option<int>))` with no
  `otherwise`. The split stays correlated (a `(Some, None)` + `(None, Some)`
  pair still leaves `(Some, Some)` uncovered), and a tuple scrutinee is
  unaffected — the composition is inside a variant's payload product, not
  across tuple arms.
- **Grouping in pattern position (D34)**: `(p)` is the pattern `p`. The comma
  after the first sub-pattern is the sole tuple disambiguator, exactly as in
  value position, so `when (1)` is the literal pattern `1`, and an or-pattern
  may be parenthesized inside a tuple element: `when ((A | B), n)` is
  `Tuple([Or([A, B]), Ident(n)])`. A trailing comma after a two-or-more
  element tuple is allowed (`when (a, b,)`), mirroring the value-position
  literal. `(p,)` (one element plus a comma) and `()` (no elements) are not
  tuple spellings — both are `TupleNeedsAtLeastTwoElements` at parse, the same
  error value position raises (D3 makes `()` the `unit` alias in *type*
  position only, so there is no empty tuple pattern).
- **Destructuring binding is a statement, not an arm**: `(a, b) = expr;` is
  §3.10; it takes only irrefutable patterns (`NonExhaustiveDestructure` —
  use `choose` for the refutable case).
- **Result shortcuts stay**: `Ok(...)` / `Err(...)` win over `Enum` for those
  two names at the parser level (as in 0.0.6 T02), with the payload now a
  full pattern.

---

## 8. Error Handling

```fleen
func div(a: int, b: int): Result<int, string> {
    if b == 0 { Err("division by zero") }
    else { Ok(a / b) }
}

func ratio(a: int, b: int): Result<int, string> {
    q = div(a, b)?;      // on Err, the whole function returns that Err immediately
    r = div(q, 2)?;
    Ok(r)
}

res = choose ratio(10, 2) {
    when Ok(v) { v }
    when Err(e) {
        print("error: ", e);
        0 - 1
    }
};
```

> **Version note**: 0.0.1 has no `Ok`/`Err` constructor syntax or patterns (`Result<T, E>` is
> type-only and requires a nil binding + explicit handling via otherwise); the syntax in the
> example above and `?` were officially adopted in **0.0.2**
> (see `docs/0.0.2/PLAN.md` §3.4 for the decision).
>
> **Lexical classification** (0.0.2): `move` / `clone` / `deref` are **keywords**
> (`is_keyword()` returns true; they change from legal identifiers to reserved words, and
> "using a reserved word as a binding name" is reported by the parser where an identifier is
> expected); `?` is a **punctuation token** (`TokenKind::Question`,
> `is_keyword()` returns false) and does not participate in reserved-word checks.

**0.0.2 semantics** (amended by 0.0.10):

- `Ok(expr)` / `Err(expr)` are constructor expressions for `Result`. **As of 0.0.10 they are
  not compiler builtins**: `std/result.fln` declares `pub enum Result<T, E> { Ok(T), Err(E) }`
  as the language-level source of truth (D1), and the compiler maps `std.result.Result` onto
  the internal `Result` type. `Ok` / `Err` / `Result` are available in every file **without an
  import** and are **not shadowable** — naming a local/parameter/func/struct/enum `Ok`, `Err`,
  or `Result` is a `ReservedBuiltinName` error (D2; a behavior change from ≤0.0.9, where they
  could be overwritten Python-style — see `docs/0.0.10/PLAN.md` D2 and T02). The backend
  (opcodes, VM `Value::Ok`/`Err`, `FieldTypeTag::Result`) is untouched (D7)
- Their types are determined by **context** (a function's return type annotation, a binding's
  type annotation, the containing function's return type for `?`, or the choose scrutinee);
  with no context → compile error, with a hint to add a type annotation
- `choose` supports the `when Ok(v)` / `when Err(e)` patterns, with bindings following **move** semantics;
  an `Ok` + `Err` pair is exhaustive on its own, no `otherwise` needed; guarded arms do not count toward exhaustiveness
- The `?` postfix operator: the operand type must be `Result<T, E>`, and the containing function's return type must be
  `Result<T2, E>` (`E` must be exactly equal; 0.0.2 has no error type conversion); on `Err`, the whole function returns that `Err` immediately
- If an expression statement's value type is `Result<T, E>` → compile error (`UnhandledResult`):
  Results may not be silently discarded; the hint is to bind it or add `?`
- `main` may return `Result<T, E>`: when the VM receives an `Err`, it prints to stderr and exits with code 1
- No `return` keyword (§5): `?` is the only early-return mechanism
- `Result<T, E>` is a lightweight algebraic type (angle brackets, consistent with the EBNF); errors must be handled explicitly;
  `panic` is only for unrecoverable errors and cannot be caught

---

## 9. Types

### Primitive Types

```fleen
int
float
bool
string
unit
```

> **`string` literals may interpolate (0.0.10)**: `"n=${n}!"` embeds expressions via `${…}`
> and `\$` is a literal `$` (D4). See §2 "String interpolation (0.0.10)" for the syntax and
> §9.9 below for the type/lowering rules.

### Composite Types

```fleen
[T]              // array (0.0.3): owned for every T; literals `[e1, e2, …]`, `a[i]` read/write, bounds-checked
struct S { … }   // user-defined aggregate (0.0.3); a struct name is a type; is_copy = all fields Copy
enum E { … }     // user-defined tagged union (0.0.6): ordered variants with typed payloads;
                 // an enum name is a type; is_copy = all payloads Copy
Range            // builtin Copy type (0.0.3 V04): an int interval, end-exclusive; constructed
                 // via std.collection.range (no `..` syntax in source); `for x in r` iterates it
box<T>           // heap pointer, single ownership; box expr allocates, deref reads/writes (0.0.2, §10.3)
ref T            // read-only borrow, function parameters only (0.0.2, §10.4)
Result<T, E>     // error handling (Ok/Err/? officially adopted in 0.0.2, §8)
Future<T>        // a suspended async coroutine (0.0.4, §9.6): non-Copy, driven once by `e await`
channel<T>       // message-passing channel (0.0.4, §9.7): non-Copy, move-only, owns its buffer
map[K, V]        // map (0.0.11, §9.10): always owned, insertion-ordered; K is int/bool/string
(T₁, …, Tₙ)      // tuple (0.1.0 board A, §9.11): `n >= 2`; is_copy = all elements Copy
```

> For struct / array / enum / map / tuple syntax and rules see the §9.4, §9.5, §9.8,
> §9.10 and §9.11 subsections below; their bytecode is in `docs/BYTECODE.md`
> §5.12–5.13, §5.17 and §5.19–5.23, and the design decisions are in
> `docs/0.0.3/PLAN.md` D1–D5, `docs/0.0.6/PLAN.md` D1–D6, `docs/0.0.11/PLAN.md`
> D1–D8 and `docs/0.1.0/PLAN.md` D1–D12.

### 9.4 struct (0.0.3)

```fleen
struct Point {
    x: int,
    y: int,
}

p = Point { x: 1, y: 2 };    // literal — all fields must be initialized
q = p.x;                     // field read (a copy; deep for owned fields)
p.y = 3;                     // field write (one level, on a local/global struct only)
```

**Rules:**
- `is_copy(S)` = **all fields are Copy**; a struct with any owned field (`string`, `box`, array,
  owned struct) is an owned type: consuming positions need `move S` / `clone S`
- **Field read `p.f` is a copy** of the field (deep for owned fields) — `move p.f` is forbidden
  (`MoveOutOfStruct`); a read uses `clone`-free deep-copy semantics
- **Field write `p.f = e`** is a legal assignment target when `p` is a local/global struct binding
  and `f` is a direct field; owned `e` needs `move` / `clone` as usual
- **Recursive structs** are allowed only behind finite indirection (0.1.3, D3 —
  see §9.8 *Recursive generic types*): a direct or concrete-argument cycle is
  `RecursiveType` (the diagnostic replaces the 0.0.3 `RecursiveStruct`)
- No `==` / no `choose` patterns on structs in 0.0.3 (§1.4, PLAN)

### 9.5 arrays `[T]` (0.0.3)

```fleen
a = [1, 2, 3];            // a: [int]; empty literals need a type annotation (`empty: [int] = [];`)
x = a[0];                 // read: bounds-checked copy (deep for owned elements)
a[1] = 10;                // write: bounds-checked
t = clone a;              // deep copy (new array + new elements)
u = move a;               // transfer; a is unusable afterwards
```

**Rules:**
- `[T]` is an **owned type for every `T`** (even `[int]`): the whole array moves / deep-copies
  (PLAN D3) — there is no Copy array
- Element type is **uniform**: `ArrayTypeMismatch` if later elements differ; empty literals need a
  type annotation (`CannotInferArrayType`)
- All index operations are **bounds-checked at runtime**: out of bounds → runtime
  `IndexOutOfRange` (with source span); `a[-1]` is out of range, never a huge index
- **`move a[i]` is forbidden** (`MoveOutOfArray`); element reads are copies, writes are in place
- Arrays are legal as struct fields, `box<[T]>` pointees, `Result` components, parameters
  (owned → `move`/`clone`; `ref [T]` allowed, parameters only), and globals

### 9.6 `Future<T>` (0.0.4)

```fleen
async func half(n: int): Result<int, string> {
    if n == 0 { Err("cannot halve 0") } else { Ok(n / 2) }
}

func halve(n: int): Result<int, string> {
    v = half(n) await?;          // drive, then propagate (§8 rules)
    Ok(v)
}
```

**Rules:**
- `Future<T>` is the type of a **suspended async coroutine** (a heap frame holding the
  function, its locals, the saved operand stack, and the resume PC — D1,
  `docs/0.0.4/PLAN.md`): `e await` with `e: Future<T>` yields `T`
- **Non-Copy, moves like an owned value, driven once**: a future can be passed to another
  function or stored, but not cloned and not driven twice
- `Future` itself is **not** a reserved word — a bare `Future` identifier remains a named
  type (a user struct); only the `Future<T>` parameterized form is recognized in type
  position
- `Future<T>` composes with `Result`: `e await?` on a `Future<Result<T, E>>` drives the
  future and propagates the `Err` (the `?` machinery of §8, applied after the await)
- Copy types (`int` / `float` / `bool` / `unit` / function values) remain Copy inside async
  functions; the async body works exclusively on owned + Copy values (§10.6)

### 9.7 `channel<T>` (0.0.4)

```fleen
ch = channel<int>(16);            // bounded buffer of 16 (reserved-word constructor)
ch = channel<string>(0);          // rendezvous: a send parks until a receiver takes the value
peer = std.concurrent.split(ch);  // the one explicit fork point: a second handle, same buffer

async func producer(c: channel<string>) {
    c.send("hi");                 // fresh value transfers naturally
}
async func consumer(c: channel<string>) {
    s = c.recv();                 // s owns the received string
    std.io.println(s);
}

std.async.run([producer(move ch), consumer(move peer)]);   // move a handle into each task;
                                                           // run's tasks are Future<unit>
```

| Operation | Kind | Blocks when |
|-----------|------|-------------|
| `channel<T>(capacity)` | constructor (reserved word) | — |
| `c.send(v)` | awaitable | buffer full (or, at cap 0, until a receiver takes the value) |
| `c.recv()` | awaitable | buffer empty |
| `std.concurrent.split(ch)` | plain call | — (returns a second handle) |

**Rules:**
- `channel` **is a reserved word**: it has both a type form (`channel<T>`) and a constructor
  form (`channel<T>(cap)`), so it can never be a plain identifier
- Channels are **non-Copy and move-only**: `clone ch` is a compile error
  (`ChannelNotClonable`); `split` is the **only** way a buffer gains a second handle — two
  tasks share one buffer only through handles the program explicitly forked (T07d)
- Payloads travel by **ownership move** (D3/D6): owned payloads transfer real ownership to
  the receiver; Copy payloads (`int` / `float` / `bool` / `unit` / function values) copy.
  A `ref` payload is rejected outright (`ChannelNotBorrowable`) — a borrow never crosses a
  channel (§10.6)
- An **owned variable** handed to `send` needs an explicit `move x` (or `clone x`); a fresh
  value produced on the spot (`c.send(expr)`) transfers naturally — the same rule as any
  owned function argument (D6; the `OwnedArgRequiresMove` diagnostic names `move` and
  `std.concurrent.split`)
- **No `close`, no `for` over a channel, no `select`** in 0.0.4 (deferred to 0.1.0); no
  shared-memory containers (`Mutex`/`Atomic`) — channels are the only cross-task
  communication (D3). A run ends when no task is runnable; a program whose tasks are all
  blocked on channels is a `ChannelDeadlock` runtime error

### 9.8 `enum` (0.0.6)

#### Parameterized enums (0.0.7, D1–D3)

> **0.0.7 (implemented)** — an `enum` may declare type parameters in the head
> (`enum Option<T> { Some(T), None }`, `enum Pair<A, B> { Pair(A, B) }`); parameters
> live in a **declaration-local scope** (they are not bindings and not visible outside
> the enum body). Every use site must be **fully applied** (`Option<int>`, both `<>`
> and `[]` spellings — the `Result[T, E]` style, D9; a bare `Option` in type position
> is a compile error `TypeConstructorNeedsArgs`, too many arguments is
> `ArityMismatch`).
> - **Constructor typing**: the argument's type fixes the parameter —
>   `Option.Some(1)` is `Option<int>`; when the chosen variant's payloads do not
>   mention the parameter (`enum Weird<T> { Empty(T), Nothing }` and the arm is
>   `Weird.Nothing`), the surrounding annotation must fix it, otherwise
>   `TypeParameterAmbiguous`.
> - **Argument-dependent `is_copy` (D2)**: `is_copy(App(T1..Tn))` substitutes the
>   arguments into the payload types and re-evaluates the struct-mirror rule —
>   `Option<int>` is Copy, `Option<string>` is owned (needs `move` / `clone`).
>   A monomorphic enum behaves exactly as 0.0.6.
> - **Recursive generic types (0.1.3, D3)**: the 0.0.6 `RecursiveEnum` ban is replaced
>   by the D3 indirection rule — `enum List<T> { Cons(T, List<T>), Nil }` is legal,
>   while a cycle without permitted indirection is `RecursiveType`; see *Recursive
>   generic types* below.
> - **Storage rules inherit via substitution**: a `ptr<T>` payload stays rejected;
>   `Future` / `channel` boundary rules apply to substituted payload types unchanged.
> - Cross-module: importing a parameterized enum carries the arity; type
>   arguments still need the module-qualified name (`Result<containers.Option<int>,
>   string>` — a bare `Option` at an import site is an unknown type).
>
> Bytecode v7: `enum_defs` gains one descriptive `type_param_count: u32` per enum
> (`docs/BYTECODE.md` §2/§9); no new opcodes; no `FieldTypeTag` change (D8).
>
> **0.0.10 (D1 / T01–T03)**: `Result` migrated from a compiler builtin to a
> **declared parameterized enum** in std

> parameterized enum in std** — `std/result.fln` declares
> `pub enum Result<T, E> { Ok(T), Err(E) }` as the language-level source of truth, and the
> compiler maps `std.result.Result` onto the internal `Result` type. The migration is
> **language-level only**: the backend is untouched — the `Result` opcodes
> (`PackOk` / `PackErr` / `IsErr` / `UnwrapOk` / `UnwrapErr`, 0xA0–0xA4),
> `FieldTypeTag::Result = 6`, and the VM's `Value::Ok` / `Value::Err` all stay, and no
> `enum_defs` entry is emitted (the module is declaration-only). `Ok` / `Err` / `Result`
> are available in every file without an import and are **not shadowable**
> (`ReservedBuiltinName`, D2). `?` and choose-on-Result keep their exact 0.0.2 / 0.0.9
> semantics and lowering (D3). No bytecode change (D7). See `docs/0.0.10/PLAN.md` D1–D3
> and `docs/0.0.10/TICKETS.md` T01–T03.

```fleen
enum Color {
    Red,
    Green,
    Blue,
}

enum Shape {
    Point,
    Circle(float),
    Rect(float, float),
}

pub enum Status {          // `pub` makes the enum importable across modules
    Open,
    Closed,
}

c = Color.Red;              // a variant name is a constructor
s = Shape.Circle(2.0);      // dotted form: enum name . variant name
t = Shape.Rect(3.0, 4.0);   // a variant may carry several payloads

func area(s: Shape): float {
    choose s {                                  // an owned enum needs `move`
        when Point { 0.0 }
        when Circle(r) { 3.14159 * r * r }
        when Rect(w, h) { w * h }               // multi-payload destructuring (0.0.7)
    }
}
```

**Rules:**
- `enum` **is a reserved word** (the 0.0.6 breaking change, D6): it has a declaration form,
  so it can never be a plain identifier
- A declaration is `enum Name { Variant, Variant(T), … }`; the body needs **at least one**
  variant (an empty `enum E {}` is a parse error — unlike `struct E {}`), the variants are
  **ordered** (the declaration order is the variant index used by the bytecode, §5.17), and
  a trailing comma is allowed
- A variant's payload list is `(T1, T2, …)`; a variant **without** parentheses has no payload
  (`Foo()` with empty parens is a grammar error)
- A **variant name is a constructor**: `Color.Red` constructs a `Color`; the dotted form
  `EnumName.Variant` is the explicit spelling, and a bare `Red` also works where the enum
  type is known (the resolver resolves it against the expected type). The payload count and
  the payload types are checked by typeck (`EnumCtorArity` / payload type mismatch)
- `is_copy(E)` = **all payloads of all variants are Copy** (D1) — the same rule as a struct's
  `is_copy`. An enum with a `string` payload is therefore an **owned** type: consuming
  positions need `move` / `clone`, and `choose` over it consumes the scrutinee
  (`choose move s { … }`)
- A pattern is `when Variant { … }` for a zero-payload variant and `when Variant(p₁, …, pₙ) { … }`
  for a payload variant — every payload position is a full **recursive pattern** from 0.0.7
  (multi-payload destructuring, nested patterns, or-patterns, type guards; §7). A payload count
  mismatch is `ArityMismatchInPattern` (strict — `when Point(x)` on a zero-payload variant and
  `when Rect(a)` on a 2-payload variant are both rejected)
- A `choose` over an enum is **exhaustive** when it has one arm per variant (the same rule as
  `Result`, D3); a missing variant is `ChooseNotExhaustive` and names the missing variant
  (`choose is not exhaustive for type \`Color\`: missing Blue`). An `otherwise` arm is allowed
  and makes the `choose` exhaustive regardless
- Enums are **not comparable**: `==` on an enum is a typeck error
  (`invalid operand type \`Color\` for operator \`==\``), and an enum cannot be cast with
  `as string` (the 0.0.2 cast whitelist is scalars only)
- **Recursive enums** are allowed only behind finite indirection (0.1.3, D3 — see
  *Recursive generic types* below): an unindirected cycle (a bare monomorphic enum, an
  array cycle, or a concrete-argument cycle) is `RecursiveType`; the 0.0.6
  `RecursiveEnum` diagnostic is gone
- An enum is **not** a `struct`: it has no field access (`e.f`), no `==`, and no
  `as`-conversion; it is matched with `choose`, not with `is` / `as`

> **Design note**: the enum is the language's first *tagged union*. It deliberately stays
> small in 0.0.6 — no generics on payloads, no `box` indirection, no first-class payload
> destructuring beyond the first payload — so that the Copy / ownership rules of §10 can be
> inherited unchanged from structs (D1) and the exhaustiveness rule from `Result` (D3).
> The bytecode cost is three instructions and one appended table (`docs/BYTECODE.md` §5.17, §9).
> 0.0.7 lifts the destructuring limit (recursive patterns, §7) and adds parameterization
> (the subsection above) without changing the instruction set — the only bytecode cost is
> the descriptive `type_param_count` field of bytecode v7.

#### Recursive generic types (0.1.3, D3)

`RecursiveEnum` (0.0.6) and `RecursiveStruct` (0.0.3) are replaced by one rule and one
diagnostic — `RecursiveType { path }` (`recursive type is not allowed: <path>`, with a
help pointing at `box` indirection or a fully applied type-parameter reference).

- **Permitted indirection** is `box<T>` and a bare type-parameter application
  (`N<T>`, where the application's arguments are type parameters themselves —
  `CycleEdgeKind::ParamIndirection`). `ptr<T>` contributes no cycle edge (it is still
  sealed by `PtrNotStorable` in struct fields / enum payloads).
- **Rejected**: a cycle that contains at least one **inline** edge — a bare monomorphic
  named type (`Bad → Bad`, `A ↔ B`) or a reference with concrete / composite arguments
  (`B<int>`, `Foo<List<T>>`, `CycleEdgeKind::Inline`). Containers (`[...]`, `Result`,
  tuples, `map`, `ref`, `Func`) recurse into their element types and inherit the inner
  edge kind — `[E]` is rejected, `[E<T>]` and `[Forest<T>]` are legal, `[E<int>]` is
  rejected.
- **Result**: `enum List<T> { Cons(T, List<T>), Nil }` and `struct Tree<T> { value: T,
  children: [Tree<T>] }` compile; `enum Bad { A(Bad) }` and mixed cycles (`B → A → B`
  across `B<T>` / `A<int>`) are `RecursiveType`.
- **Ownership**: a recursive declaration and its applications are conservatively
  **owned** (non-Copy); `is_copy` stops at a `back_edge` placeholder. Non-recursive
  `Option<int>` stays Copy. No VM, verifier, opcode or bytecode-version change.
- **Representation & monomorphization**: a recursive `Type` is a finite tree with
  `back_edge` placeholders on the genuine conversion-stack back edges; monomorphization
  keeps its D8 caps (256 instances per scheme, 1024 per module → `MonomorphizationLimit`)
  and terminates (`len<T>` / `count<T>` over `List<T>` instantiate once per concrete
  argument). Back-edge applications queue substituted storage-seal checks
  (`check_deferred_app_storable`), so `box<E<ptr<int>>>` cannot slip through.
- **Fixtures**: valid `tests/e2e/valid/recursive_generic_list.fln`,
  `tests/e2e/valid/recursive_struct.fln`; invalid
  `tests/e2e/invalid/recursive_type_direct.fln` (`recursive type is not allowed: Bad → Bad`)
  and `tests/e2e/invalid/recursive_type_mixed_args.fln`; typeck fixtures in
  `tests/typeck/valid/` (`enum_param_recursive`, `enum_recursive_via_box`,
  `struct_recursive_via_box`, `struct_recursive_container_param_app`) and invalid ones
  carrying `// expect-typeck: RecursiveType`.

#### Monomorphization and the `Param` / `Var` invariant (0.1.1, D5/D8)

> **Status: released in 0.1.1.** 0.1.1 is the
> generics board (`docs/0.1.1/PLAN.md`, D1–D13); G-T01–G-T16 and the G-T16
> regression net are green, so the compiler accepts generic declarations on master.
> The released language is 0.1.1.

0.0.7 introduced the two representation types a parameterized declaration needs, and
0.1.1 does not add a third one:

| Type | Meaning | Who creates it |
|------|---------|----------------|
| `Type::Param(usize)` | a **declaration-local** parameter: `T` in `enum Option<T>`, and in 0.1.1 `func id<T>` / `struct Pair<A, B>`. Its index is the parameter's position in the declaration head; it means nothing outside that declaration | the parser + resolver, from the head `<...>` |
| `Type::Var(u32)` | a **schematic** variable of a builtin signature (`[T] -> T`): one variable per builtin scheme, not tied to a user declaration | `collect_bindings` over the builtin signature table |

Both are *compile-time only*, and 0.1.1 turns that from an implementation detail into a
checked invariant:

- **Generics are compiled by monomorphization (D5).** Each `(declaration, concrete type
  argument tuple)` pair used in a program becomes one ordinary concrete `Func` (or `struct`)
  with a deterministic mangled name. The pass runs on the merged `TypedHir` after typeck and
  before lowering, so a monomorphized instance is indistinguishable from a hand-written
  monomorphic declaration at every later stage.
- **The invariant (D5):** `Type::Param` and `Type::Var` **never** reach `lower`, `codegen`,
  `fleen-verify` or `fleen-vm`. The monomorphization pass asserts it, and `FieldTypeTag::of`
  keeps its `debug_assert!`. That is why 0.1.1 costs **zero new opcodes, zero
  `FieldTypeTag` changes, zero table changes** and leaves `fleen-verify` / `fleen-vm`
  untouched.
- **Termination (D8):** the worklist is keyed by `(declaration, canonical type-argument
  tuple)`, so re-instantiating a known key reuses the instance and recursive generic
  functions terminate; growth beyond the per-declaration / per-module instance caps is
  `MonomorphizationLimit`.
- **Ownership is decided per instance (D6):** the generic body is checked structurally (a
  bare `T` is opaque, neither Copy nor owned), and every rule that needs a concrete verdict
  (`is_copy`, `contains_future` / `contains_channel` / `contains_ptr`, `move` requirements)
  is re-evaluated on each instantiated body — `id(42)` needs no `move`, `id(move s)` does
  when `T = string`.

```fleen
// 0.1.1 spelling — declaration head `<...>`, call-site arguments `[...]`
func id<T>(x: T): T = x
struct Pair<A, B> { first: A, second: B }

n = id(42);                      // inferred: one instance `id<int>`
s = id[string]("hi");            // explicit, all-or-nothing (D3)
f = id[int];                     // a concrete instance as a value (D7)
q: Pair[int, string] = Pair[int, string] { first: 42, second: "age" };

// rejected: `[...]` is the expression-position spelling (D2); `<...>` is for
// declarations and types only — the diagnostic points at the `[...]` form
// r = id<int>(42);              // GenericCallAngleRejected
```

**Locks:** this is a compile-time-only representation choice. Type-erased runtime tags
would change `Value`, `FieldTypeTag`, `struct_defs` / `enum_defs`, the bytecode version and
`fleen-verify` — a format break, not a later increment. See `docs/0.1.1/PLAN.md` D5–D8.

### Function Types

Closures (§5 *Closures*) are values of a function type and are typed exactly like named
functions; the examples below use the same arrow spellings.

```fleen
(int, int) -> int        // the legacy tuple spelling — still legal everywhere
int -> int -> int        // 0.0.8: the curried arrow spelling
(int -> int) -> int      // a function that takes a function
() -> unit               // zero parameters
unit -> int              // one parameter whose type is `unit`
```

- `->` is **right-associative**: `int -> int -> int` is the type of one function of two
  parameters — the same type as `(int, int) -> int` (flag-on files canonicalize both to one
  internal `Func(params, ret)`; flag-off files keep the pre-0.0.8 nesting byte-for-byte,
  D4/D16).
- Left-side parentheses preserve grouping: `(int -> int) -> int` takes a function and
  returns an `int`. A tuple-spelled parameter list keeps its grouping as well
  (`((int, int) -> int) -> int` takes a two-parameter function).
- `() -> T` is the **zero-parameter** function type. `unit -> T` is a *one-parameter*
  function of type `unit` — the two are different types.
- A parenthesized arrow on the left is always a function parameter, never a parameter
  list; only the tuple form `(int, int)` is a list.
- Diagnostics render a function type in the spelling of the enclosing file's flag, so a
  flag-on file reports `int -> int -> int` where a flag-off file reports `(int, int) -> int`.
- A function type is a Copy type (§10.1). There is **no subtyping** of function types:
  `(int, int) -> int` is not a subtype of `int -> int -> int` (they are the same type) and a
  one-parameter function is never accepted where a two-parameter one is expected (D6).

### Type Conversion `as` (temporary in 0.0.2, to be revisited after generics)

```fleen
x = 42 as string;    // "42"
f = 1.5 as string;   // "1.5"
b = true as string;  // "true"
```

- **Precedence**: `as` sits between unary prefix and binary operators (same as Rust):
  `deref b as string` = `(deref b) as string`; `1 + 2 as string` = `1 + (2 as string)`;
  `box 1 as string` = `box (1 as string)`
- **Whitelist (only these three)**: `int as string` (decimal, including the minus sign),
  `float as string` (matching print's float output), `bool as string` (`"true"` / `"false"`).
  Everything else (`string as string`, `int as float`, `box<T> as …`, `ref T` operands, identity conversions)
  → `UnsupportedCast { from, to }`
- **The result is a fresh owned string**: no `move` / `clone` is needed in a consumption position (consistent with "the RHS is a fresh value")
- **Temporary nature**: the 0.0.2 whitelist is only the minimal support needed to fix print; the full
  conversion matrix and a From-like mechanism will be revisited with generics (0.1.0), and 0.0.2 introduces no implicit numeric conversions
- **print accepting only strings is also temporary**: in 0.0.2, print reports `ArgTypeMismatch` for non-string
  arguments with a hint to use `as string`; print's formatting and `as string` share the same helper
  (`fleen-vm/src/fmt.rs`), so the two paths cannot drift apart

### 9.9 string interpolation (0.0.10, D4–D6)

### 9.10 the `map` type (0.0.11, implemented D1–D8)

> **As-built status**: implemented in 0.0.11 (T01–T08 green; the review
> follow-up pinned the D7 content-driven rule in the codegen and the D2
> consuming posture in the ownership pass). The design below is the
> settled `docs/0.0.11/PLAN.md` D1–D8 as built.

- **Literal**: `map { k -> v, k2 -> v2 }` — the reserved-word-prefix form
  (D1). `map {` is always a map literal, never a block expression. Trailing
  comma allowed (the array-literal rule).
- **Type use**: `map[K, V]` (the `Result[T, E]` two-argument shape).
- **Access**: `m[k]` rides the existing `index_suffix` (`expr [ expr ]`) —
  zero parser change (D4). A hit returns the value; a miss returns the
  missing-key error; the result is `Result[V, string]` so `m[k]?` composes
  with `?` (D3). The chain composes too: a first read producing
  `Result[map[K2, V2], string]` can be indexed again — `m[k][k2]` peeks the
  `Ok` payload and yields `Result[V2, string]` (typeck's `chain_base` + the
  VM `ArrGet` `Ok` arm; an inner miss propagates the `Err` unchanged).
- **Ownership**: `map[K, V]` is always owned for every `K` / `V` (D2 — the
  0.0.3 array posture). Functional `std.map.insert` / `std.map.remove`
  (the input is consumed, a fresh map returned): the PLAN D2 canonical
  spelling passes the map bare — `std.map.insert(m, k, v)` consumes `m`, so
  a later use is the ordinary `UseAfterMove`; keep the original alive with
  `std.map.insert(clone m, …)` or hand over with `move`. The upgrade from a
  bare read to a move happens in the ownership pass (`typeck/ownership.rs`,
  the consumer set = `std.map.insert` / `std.map.remove` only — arrays keep
  the V06 read-copies posture); owned globals are never moved out of (D5).
  The read-only helpers (`get` / `contains` / `keys` / `values` / `len` /
  `clone`) accept a bare argument too — the read copies.
- **Key whitelist (D5)**: keys must be one of `int` / `bool` / `string` —
  the `==`-comparable set minus `float` / `unit` / `Range` (a float-keyed
  map is a footgun; unit / Range keys are useless). Non-whitelisted key
  types are `MapKeyNotComparable`.
- **No `Future` / `channel` / `ptr` in `V`** (D6): the same `contains_*`
  walk that bans them in struct fields, array elements and enum payloads
  recurses into the map's `V` slot.
- **`std.map` eight intrinsics (D3)**: `get` / `insert` / `remove` /
  `contains` / `keys` / `values` / `len` / `clone`. Zero new opcodes; the
  0.0.9 `std.str` batch template.
- **Ordering (D8)**: `HashMap` (lookup) + insertion-order `Vec` (order) +
  a `KeyHash` wrapper (the `KeyHash::Int` / `Bool` / `Str` enum). `keys`
  / `values` return in declaration order.
- **Bytecode (D7)**: one new opcode `NewMap` (0xAF) and `FieldTypeTag::Map
  = 13`. Version **v9 content-driven** — a module is v9 only when a
  `NewMap` was encoded (a MIR scan over every function body and the global
  initializers); every map-free module (including every `std` module)
  stays v8. A duplicate literal key overwrites in place (D8, the same
  posture as `std.map.insert`), so the map keeps one entry.


A **string literal containing `${`** is lexed into a `StringInterp` token — a sequence of
literal chunks and embedded expressions — rather than a plain `StringLit`; a literal **without**
`${` stays a plain `StringLit` and compiles **byte-identically** to 0.0.9 (D6).

- **Syntax (D4)**: `${expr}` embeds a full expression (recursive — a nested string literal,
  including an interpolating one, is allowed). `\$` is the only **new** escape and produces a
  literal `$`; without it, `$` is special **only immediately before `{`**, so `"cost: $5"` is
  unchanged. Errors: EOF inside `${…}` → `UnclosedInterpolation`; a stray `\` → `InvalidEscape`.
- **Embedded-value typing (D5)**: `int` / `float` / `bool` stringify via exactly the `as string`
  path (`ToStr`, 0xA5); `string` embeds **verbatim** (deep-copied at runtime, never moved); any
  other type → `InterpUnsupportedType` with a hint. There are **no format specifiers**.
- **Lowering (D6)**: the token desugars to a `std.str.concat` chain over the merged literal
  chunks and the stringified expressions — zero new opcodes. Missing `std.str.concat` on the
  body path → `InterpConcatMissing`.
- **Global-initializer limit (recorded decision)**: the flat global-initializer path has no
  `Interp` arm, so `const s = "x${i}";` is rejected `ComplexGlobalInit` — interpolate in a
  function body instead.
- **Breaking set**: a source string literal containing the exact sequence `${` (previously a
  literal `$` followed by `{`) is the milestone's only breaking change.

### 9.11 the tuple type `(T₁, …, Tₙ)` (0.1.0 board A, D1–D12)

> **As-built status**: implemented through 0.1.0 board A (A-T01–A-T15 green,
> including the A-T14 and A-T15 review rounds). A-T16 is the remaining card
> (the `for` loop-variable pattern slot). The
> design below is the settled `docs/0.1.0/PLAN.md` D1–D12 as built, plus D34
> (pattern grouping, §7).

- **Type spelling**: `(T₁, …, Tₙ)`, `n ≥ 2` (D2). `()` in **type** position is
  the `unit` alias, not a distinct type (D3); `(T)` is `T` — a type never
  becomes a one-tuple (D1).
- **The 0.0.8 legacy function-type ambiguity (D2)**: the `->` is the sole
  disambiguator. `(int, int) -> int` is a **two-parameter function type**
  (§5's curried declarations; §9 Function Types); in every other type
  position a parenthesized list of two or more types is a **tuple type** — a
  parameter annotation, a binding annotation, a struct field, an enum
  payload, a `map[K, V]` slot, a tuple element.
- **Literal**: `(e₁, e₂, …, eₙ)`, elements evaluated left to right. A
  parenthesized single expression is grouping (`(1)` is the expression `1`),
  and there is no one-tuple (D1): `()` where an expression is expected is
  `TupleNeedsAtLeastTwoElements`, and `(1,)` is a parse error (§7, D34).
- **Field access is positional (D4)**: `t.0`, `t.1`, … `t.(n-1)`. A `.`
  followed by an integer literal is the tuple form of the postfix field suffix
  (`SYNTAX.ebnf` `field_suffix`); an index past the end is
  `TupleIndexOutOfRange`, while a **named** segment on a tuple (`t.x`) is
  `TupleFieldNotFound` — a distinct diagnostic so the fix is actionable ("use
  a numeric index"). Tuples have no named members, and a positional suffix on
  a non-tuple is a typeck error.
  **Known limit (A-T14, unowned)**: chained positional suffixes do not lex.
  After the first `.` the lexer reads `0.1` as one `FloatLit`, so `t.0.1` is
  a parse error (`expected module path member, found 0.1`) rather than a
  second field access. Group the inner read — `(t.0).1` — or bind it first
  (`inner = t.0; inner.1`). Closing the gap needs a lexer decision (a
  context-sensitive `field_suffix` integer, or a documented restriction), not
  a test-only change.
- **Reading an element (D6)**: `t.i` is a **copy** for a Copy tuple and a
  **deep copy** for an owned tuple (the 0.0.3 struct field rule). The tuple
  is never partially moved — `(string, int)`'s `.0` cannot be moved out; use
  `clone` / `move` on the whole tuple.
- **Ownership (D5/D6)**: `is_copy((T₁, …, Tₙ)) = is_copy(T₁) ∧ … ∧ is_copy(Tₙ)`
  — the struct rule, so the argument-dependent rule of 0.0.7 D2 decides a
  parameterized-enum element at the use site. A tuple with an owned element
  is **owned**: `move` / `clone` apply to the whole value, and a bare use in a
  consuming position (§10.2) is the ordinary error.
- **Rejected**: `==` / `!=` (`EqNotComparable`, D7 — element-wise comparison
  needs the 0.1.1 deep-equality / traits work, the struct / array / enum /
  `Result` / `map` posture) and `as string` (`ToStrUnsupported`, D8).
- **Map slots (D9)**: a tuple **key** is `MapKeyNotComparable` (the 0.0.11
  whitelist stays `{int, bool, string}`). A tuple **value** is accepted only
  when every element is Copy — `std.map.insert(m, k, (1, true))` is fine, an
  owned tuple in the `V` slot is `MapValueNotOwned`.
- **Bytecode**: `TupleNew` (0xA7) builds, `TupleGet` (0xA8) reads, and a tuple
  pattern lowers to `TupleIs` (0xA9) / `TuplePayload` (0xAA) in the enum
  attempt-chain discipline (`BYTECODE.md` §5.21–§5.23); `[(int, int)]`
  carries `FieldTypeTag::Tuple = 14` (§2). A module reaches bytecode **v10**
  only by the content-driven rule (one of `MapSet` / `TupleNew` / `ChanClose`
  / `Select` encoded), so a tuple-free module is byte-identical to 0.0.11.

```fleen
p = (1, "two", true);               // p: (int, string, bool) — owned (the string)
n = p.0;                            // 1 — a copy (int element)
s = p.1;                            // deep copy — p stays usable
q = clone p;                        // deep copy of the whole tuple
h = move q;                         // transfer; q is unusable afterwards

func split(t: (int, int)): (int, int) = (t.1, t.0)   // tuples pass and return whole
x = split((7, 9)).0;                // 9
```

> **Related, not in this section**: `for (k, v) in m.entries`-style iteration
> (D17) needs the loop-variable pattern slot — the A-T16 card, not yet
> landed — so a tuple element is read by indexing or destructuring today.
>
> **Not a source-breaking change**: tuples are additive. The 0.1.0 source
> breaks are on the other boards (`select` reserved; the four escapes
> `\0` / `\b` / `\f` / `\uXXXX`), and the 0.0.8 `(int, int) -> int` spelling
> keeps its meaning (D2).

---

## 10. Pointers and Ownership


> **Version note**: not in 0.0.1; `box<T>` / `deref` / `ref` / `move` / `clone` were officially
> adopted in **0.0.2** (see `docs/0.0.2/PLAN.md` §3.1–3.3 for decisions and details).
> `ptr` / `addr` / `deref_ptr` and the `unsafe` / `trusted` func modifiers landed in
> **0.0.5** (§10.7 and §12).

```fleen
box<T>    // heap pointer, safe, single ownership (0.0.2)
ref T     // read-only borrow, function parameters only (0.0.2)
ptr<T>    // raw pointer: non-Copy, move-only, never storable (0.0.5, §10.7)
addr x    // take the address of a place — an unsafe op (0.0.5, §10.7)
deref_ptr p  // read / write through a ptr — an unsafe op (0.0.5, §10.7)
```

### 10.1 Ownership Model

Values fall into three categories (`is_copy(T)` is determined by typeck):

| Category | Types | Assignment/parameter-passing semantics |
|----------|-------|----------------------------------------|
| Copy | `int` `float` `bool` `unit`, function values, `(T₁, …, Tₙ)` whose elements are all Copy (§9.11) | Implicit bitwise copy; everything as before |
| Owned | `string` `box<T>`, `Result<T, E>` containing an owned component, `[T]` (always owned, even `[int]`), a tuple with an owned element (§9.11) | Single owner; moving requires `move`, copying requires `clone` |
| Borrow | `ref T` (parameter position only) | Read-only borrow, no transfer |

### 10.2 move / clone

| Expression | Effect |
|------------|--------|
| `move x` | Transfers ownership of `x`; afterwards `x` is no longer usable (`UseAfterMove`) |
| `clone x` | Deep copy; `x` remains usable |
| `clone deref b` | Deep copy of the value inside the box; the box is untouched |
| `clone g` (g is a global) | Deep copy (reading an owned global is by definition a deep copy; see rule 5) |

**Core rules:**

1. Copy types never need `move` / `clone`
2. An owned local variable entering a **consumption position** (top level of a binding/assignment RHS, an actual argument, a `choose` scrutinee)
   must be explicitly `move`-ed / `clone`-ed; writing it bare is a compile error (the help message suggests the missing keyword)
3. **Production positions transfer implicitly**: values at the end of a function, a block, or an if/choose branch flow out through the "exit",
   no keyword needed; a transfer at the end of a branch is conditional, and later use reports "possibly moved"
   > **Block/branch tails in statement position** (e.g. `{ … t };` or `if c { … t } else { … u };`
   > standing alone as a statement) also produce a value, which is then immediately discarded. This is conservative
   > semantics (consistent with Rust's expression statements): the value is produced as usual and the transfer
   > rules are unchanged — nobody receives it, but the non-Copy consumption is not waived merely
   > because of "statement position"
4. Comparison operators and `print` arguments are **read-only uses**: copied automatically, never transferred
5. Forbidden: `move deref b` (cannot move out of a box), `move g` (cannot move out of a global — reading an owned
   global is a deep copy and writing it replaces it), `move s` (where s is a `ref` parameter)
6. Applying `move` / `clone` to a Copy type → compile error, with a hint to remove the keyword

```fleen
s = "hello";
t = move s;        // move; s is no longer usable afterwards
t = clone t;       // deep copy; t remains usable
```

```
error: use of moved value `s`
  --> demo.fln:4:11
   |
 3 | t = move s;
   |          - `s` moved here
 4 | print(s);
   |       ^ `s` was moved
   |
help: clone the value if you still need it: `t = clone s;`
```

### 10.3 box<T>

```fleen
b = box 42;            // b: box<int>, heap-allocated
n = deref b;           // read: a copy (an owned inner value is deep-copied)
deref b = n + 1;       // write: replaces the inner value, the old value is released
c = clone b;           // a new box + a new inner value
s = box "heap";
t = clone deref s;     // deep copy of the inner value; the box itself is untouched
```

- The `box expr` prefix keyword allocates (the type-position `box<T>` and the expression position are distinguished by syntactic position);
  the `deref` prefix keyword reads and writes; the assignment target may be `deref b` (no type annotation allowed)
- Reading `deref b` produces a **copy** of the inner value (`T: Copy` is copied bitwise, owned values are deep-copied) —
  the box owns the inner value, so reading is not the same as taking ownership; the "explicit clone" rule only constrains variable positions
- Allowed inner types (0.0.2): `int` `float` `bool` `string` `box<U>` `Result<T, E>`
- **Cannot move out of a box**: `move deref b` is a compile error; if you need the value, use `clone deref b`
- **`deref` as an assignment target**: in `deref b = v`, `b` must be a **local box variable**;
  writing the inner value of an owned global box is a compile error (0.0.2 has no safe path for mutable aliasing of
  globals, `DerefAssignOfGlobalBox`); you may first `clone` the box into a local and then write it
- **Deterministic release (no GC)**: released immediately when the holder leaves scope, is reassigned, or the value is discarded;
  no reference cycles are possible (a box has a single owner and `ref` cannot be stored) → no GC needed, consistent with §14

### 10.4 ref: Read-Only Borrow (Function Parameters Only)

```fleen
func shout(s: ref string): int {
    print(s);          // read-only use
    42
}

func main(): int {
    name = "fleen";
    shout(name);       // pass a borrow; name remains usable
    shout(name);       // borrow again; legal
    0
}
```

- `ref T` may only appear in the **function parameter type** position; a `ref` local variable, a `ref` global,
  returning a `ref`, or nested `ref ref T` are all compile errors (`RefNotAllowedHere`)
- ref parameters are read-only: assignment (`AssignToRefParam`) and `move` (`MoveOfBorrowed`) are both errors;
  `clone s` yields an owned `T`; a ref parameter can be forwarded as a `ref T` argument (the handle flows along, zero copy)
- Arguments are **not transferred**: locals, globals, and other ref parameters can all be passed without `move`/`clone`;
  borrowing into a box is not supported (`deref b` as a ref argument)
  > The argument must be a **variable** (a local, a global, or another ref parameter). Literals, `clone s`,
  > call results, and other temporaries report `RefArgNotAVariable`: a borrow has no slot to reference,
  > and a borrowed value has nowhere to be found after the call returns
- `ref T` is a distinct type (`ref string ≠ string`): assigning a `ref string` to a `string`
  binding is a type error, with a hint to use `clone s`; passing `move x` to a `ref` parameter is an error (a borrow does not accept a move)
- **No borrow checker needed**: a handle lives only for a single call — the borrowed slot is not overwritten during
  the call (the caller is suspended), and the handle cannot escape (it cannot be assigned/stored/returned) → no dangling is possible

### 10.5 0.0.2 U06 Implementation Notes (lower-side restrictions)

- **Guards on a result `choose`**: arms with `if <guard>` **do not count toward exhaustiveness** — the same rule as
  for a Bool scrutinee: a guard may evaluate false at runtime, so it cannot cover its pattern. Therefore
  `when Ok(v) if g {…}` + `when Err(e) {…}` is rejected by typeck as missing an Ok arm
  (`ChooseNotExhaustive { missing_patterns: ["Ok"] }`). To write a guard, you must pair it with
  another **unguarded duplicate** `Ok` / `Err` arm, or an `otherwise`. Guard arms themselves
  **lower and run**: the 0.0.7 attempt-chain lowering accepts them (`when Ok(x) if x > 3 {…}`
  compiles and runs today — the 0.0.2-era "lowering deferred to U09" note was stale, corrected
  by 0.0.9 T06; only the exhaustiveness rule above was ever the gate). **`otherwise` is legal
  from 0.0.9** (T02, `docs/0.0.9/PLAN.md` D2): `lower_choose_result` routes non-`Ok`/`Err`
  arms into the attempt-chain structure — `otherwise` occupies the defensive-tail slot (its
  body runs after the parked payload is popped), or-pattern arms expand into one attempt per
  alternative, and the old `ChooseResultNeedsOkErrArms` defensive error is retired
  (exhaustiveness for Result scrutinees is typeck's `ChooseNotExhaustive`, as for every other type).
- **When a ref argument is a global**: the borrow must point to a local slot. When U06 lowers a call **inside a
  function body** that passes a global ref argument, it uses a temporary slot `CloneGlobal; StoreLocal tmp; MakeRefLocal tmp` to receive it;
  a **global initializer** (`lower_global_init`) has no frame that could borrow its slot, so a global-initializer
  call containing ref arguments reports `RefArgInGlobalInit` directly (typeck passes, lower rejects).

### 10.6 The async world is borrow-free (0.0.4, D2/D4/D5)

§10.4's "no borrow checker needed" argument relies on the borrowed slot being untouched for
the duration of a **single synchronous call** — the caller is suspended while the handle is
alive. A concurrent task breaks that premise (nothing suspends the rest of the program while
a task holds a handle), so 0.0.4 keeps the invariant the simple way: **borrows never reach
concurrent code**.

- An `async func` **may not take a `ref` parameter** at all (`RefInAsync`); a `ref` handle
  cannot be captured, stored, or passed across any `await`, task, or channel boundary — the
  entire static `Send` rule of 0.0.4 is this one line (D4)
- An async task **may read** globals (auto deep copy, the §10.2 rules) but **may not write**
  them (`AsyncGlobalWrite`) — a write would be a cross-task shared mutation, which the
  message-passing model excludes (D5); route the value through a channel instead
- Channels follow the same rule: a `ref` payload is rejected (`ChannelNotBorrowable`,
  §9.7) — only owned and Copy values ever cross a task boundary
- Watchword: **async works exclusively on owned and Copy values**. The async world and the
  borrowing world are cleanly separated; `Mutex`/`Atomic`-style shared-memory containers are
  not introduced in 0.0.4 (D3)

### 10.7 Pointers: `ptr<T>` / `addr` / `deref_ptr` (0.0.5, D1–D5)

0.0.5 adds the raw-pointer layer sketched in §10's version note.  Because Fleen has **no
borrow checker**, the rule is deliberately coarser than Rust's: **every pointer use is an
unsafe operation** — creating one (`addr`) as well as reading and writing through one (D2).

```fleen
unsafe func raw_op(x: int): int {
    p = addr x;           // p: ptr<int> — the address of a place (an unsafe op)
    n = deref_ptr p;      // read through p: a copy out of the referent
    deref_ptr p = n + 1;  // write through p; read and write share the spelling
    n
}

trusted func safe_wrapper(x: int): int = raw_op(x)   // attested wrapper, callable anywhere
```

- **`ptr<T>`** (D1): recognized in type position like `Future<T>` / `channel<T>` (a bare
  `ptr` is not a type); **non-Copy, move-only** — `move p` works, `clone p` is
  `CloneOfPointer`.  Pointers are **non-storable** (`PtrNotStorable`): no struct fields,
  array elements, box cells, or globals — a pointer lives in a local, a parameter, or a
  return value, because every one of those storage sites would hand out a pointer from
  safe code, breaking D2's "the pointer-exists state sits behind `unsafe`".
- **`addr x`** (D2): takes the address of a place (local, global, struct field, array
  element, or box interior — one level deep).  It **rejects immutable bases**
  (`AddrOfImmutable` — a `const`, or a parameter: parameters are immutable bindings) and
  **`ref`-parameter bases** (`AddrOfRefParam` — a pointer would outlive the borrow's
  write protection).  Unlike Rust's safe `&`, `addr` is itself unsafe: without a borrow
  checker, safe code could move the referent out from under the pointer (`y = move x`),
  and no diagnostic can catch that half — so the entire "pointer exists at all" state
  sits behind `unsafe` (D2's cost-accepted note).
- **`deref_ptr p`**: the settled read/write spelling through a pointer (the T02 decision
  on PLAN §3.2's one open syntax question).  `deref` itself stays **box-only**: overloading
  it for `ptr` in 0.0.5 would silently re-type existing safe call sites.  `deref_ptr` and
  `addr` are reserved words, extending T01's four-word set to five.
- **VM representation** (T06): `AddrOf` promotes the referent slot to a stable heap cell
  (promote-on-addr; `Value::Ptr` holds the cell handle and is **not serialized**); `LoadPtr`
  / `StorePtr` execute through the cell, and a malformed handle is a defensive
  `RuntimeError` backstop — the last line, see §12's known limit.
- **Boundary rule** (D4): a `ptr<T>` may not be captured across an `await`, moved into a
  task, or sent through a channel — `PtrAcrossBoundary`, the sibling of `RefInAsync`;
  `async unsafe func` / `unsafe async func` are accepted and gated the same way (§12, D4).

### 10.8 Partial application captures (0.0.8, D11)

Implicit partial application (§5) turns a too-short call into a function value carrying the
arguments supplied so far:

```fleen
add: int -> int -> int
add(a, b) = a + b

inc = add(1);      // a function value that captured 1
five = inc(4);     // 5
copy_me = inc;     // copy of the function value, captures included
```

- A partial is an ordinary **function value**, hence a **Copy type** like every function
  value (§10.1): it needs no `clone` and passing or assigning it cannot move it away.
- The **captures** are the arguments already supplied, in call order; later calls fill the
  remaining parameters. A call with **zero** arguments yields the function itself — that is
  not a partial.
- **Copying a partial deep-copies its captures** (D11): if a captured argument is an owned
  value (`string`, `[T]`, an owned struct or enum), the copy clones it, so two copies never
  alias. Fleen has no shared ownership, and partials must not introduce it. Captures are
  stored in the function value, never in the bytecode (§5.18 of `docs/BYTECODE.md`): a
  `.flnc` module carries no capture table.
- Supplied arguments follow the ordinary full-call ownership rules: a `move`d argument is
  moved into the partial, a `ref` argument is borrowed — which is also why functions with
  `ref` parameters do not participate (D9).
- A partial discarded as an expression statement is `PartialApplicationDiscarded` (D10):
  `add(1);` almost always means the remaining arguments were forgotten.
- **Participation** (D9): only fixed-arity user functions take part. Variadic builtins
  (`print`, `println`), functions with `ref` / `ptr<T>` parameters, and `unsafe` /
  `trusted` functions keep their full-arity signature. Excluding unsafe/trusted functions
  is deliberate: it keeps the §12 static unsafe-call check total — an unsafe function can
  never be converted into a callable value by a short call.
- **Version coupling** (D14): a module is bytecode v8 only if a `PartialApply` instruction
  was actually encoded in it. A flag-on file with no partial calls stays v7, every flag-off
  module is byte-identical to 0.0.7, and a v8 module can never be produced from a flag-off
  file.

### 10.9 Closure captures (0.1.3, D2)

A closure captures the free variables of its body; the capture rules are in §5
*Closures* and summarized here for the ownership model:

| Capture | Enclosing scope after closure creation |
|---------|----------------------------------------|
| Copy local (`int`, `bool`, Copy struct, function value) | value snapshot; binding still readable, but **cannot be mutated** (`MutationOfCaptured`) |
| Owned local (`string`, `[T]`, owned struct/enum, `map`) | moved into the closure — binding unusable (`UseAfterMove`) |
| Global (Copy or owned) | snapshot at creation (deep copy for owned); later global writes are not observed |
| `ref` parameter | rejected (`RefCapturedByClosure`) |
| `channel` / `Future` / `ptr` (bare or in a container) | rejected (`ForkHandleCapturedByClosure`) |

- A closure value is Copy (§10.1); copying it deep-copies its capture list, exactly like
  a partial application's captures (§10.8). That is why fork handles are rejected at the
  capture site instead of failing at runtime.
- The frozen set is the enclosing scope's rule only: inside the closure body a capture
  is the closure's own local value, and nested closures re-freeze at their own level.
  Freezes union at `if` / `choose` / `select` joins and across `while` / `for` back edges;
  sibling branches do not leak freezes into each other.
- Capture lowering reuses the partial-application carrier: the synthesized function takes
  the variable captures as leading parameters and the value is built with `LoadFunc` +
  the capture values + `PartialApply(k)` (no `PartialApply` when `k = 0`). No new opcode,
  no new `MirInstrKind`, no `Value` change.

---

## 11. Modules and Imports (0.0.3 V05)

```fleen
import net.tcp;          // resolves to src/net/tcp.fln (or src/net/tcp/mod.fln)
import std.io;           // the std library ships in std/, embedded in the compiler
import shylib;           // a `file://` / git dependency crate (flint, V08)

pub func make(): int = net.tcp.n()

func main() {
    std.io.print("hello");   // qualified access: <module>.<item>
    print(net.tcp.n() as string);
}
```

**Rules (as built):**
- `import` performs no repeated header-file parsing; module paths are dot-separated and
  resolve **left to right** through the module table (an `import net.tcp;` also makes `net`
  available so `net.tcp.f()` and, where declared, items on `net` itself are reachable).
- Each non-final path segment must be a module; each final segment is a function / global /
  const / struct. A path reaching a private item in another module → `PrivateAccess`
  (mark the declaration `pub` to expose it).
- A module path with no matching file → `ModuleNotFound` (the message lists the tried
  candidates `<dir>/<path>.fln` and `<dir>/<path>/mod.fln`); two files resolving to one path
  → `DuplicateModule`; a cycle in the import graph → `CircularImport` (the cycle path is
  reported).
- **Cross-crate rules** (V08): a crate may not import a crate that already depends on it —
  either direction across the dependency graph → `CrossCrateImport`; a dependency's source
  tree is read-only to a build and may not reach back into the depending project. Whether
  `<crate>.<module>` is addressable at all is manifest data (`flint.toml`) — flint's job, not
  the compiler's.
- `pub` is a **top-level-only** visibility modifier (on `func` / `const` / `struct` / global
  `var`); `pub` inside a block, or preceding `import`, is a parse error. Struct fields have no
  per-field visibility — a struct is public or it is not.
- Module names are dot-separated lowercase; there are no C FFI imports.
- **std and the prelude (D7, amended 0.0.10)**: the prelude is `print` plus the `Result`
  trio `Ok` / `Err` / `Result` (D2). `print` is an implicit import (the same builtin as
  `std.io.print`); the `Result` trio are **non-shadowable** builtins available in every file
  without an import — naming a binding/parameter/func/struct/enum `Ok`, `Err`, or `Result` is
  a `ReservedBuiltinName` error (the ≤0.0.9 Python-style overwrite is no longer allowed; the
  one behavior change of the `Result`→std migration). Everything else in the std library is
  pulled in by its **leaf** module (`std/` has no re-export mechanism in 0.0.3 — there is no `pub use`):
  `std.io` (`print` / `println` / `read_line`), `std.str`, `std.num`,
  `std.arr` (schematic `[T]` signatures), `std.collection.range` (`range` / `range_from`,
  the two `Range` constructors, also reachable bare), `std.collection.iter`
  (`map` / `filter` / `fold` / `take`, V07), `std.os`, `std.time`. `std/` is written in Fleen
  and embedded into the compiler binary; only VM-irreducible primitives are intrinsics.
  std is always compiled and exercised by `cargo test`, so it cannot rot.
- **std.str batch (0.0.9 T05, D3)**: eight VM intrinsics documented in `std/str.fln` —
  `parse_int` / `parse_float` (`Result`-valued parsers: non-numeric input, i64 overflow,
  the empty string, and surrounding whitespace are `Err` values, never panics or wraps),
  `trim` / `contains` / `starts_with` / `ends_with` (total, `bool`-valued), `index_of`
  (`Result<int, string>`; not-found is `Err`, never a `-1` sentinel — the same rule that
  rejected out-of-band sentinels in `std.arr.get`), and `replace`. Every position index
  counts **Unicode scalar values** (the `std.str.len` unit, never a byte offset), and
  `replace` with an empty pattern is a no-op (deliberately not Rust's
  insert-at-every-boundary behavior). Zero opcodes: they ride the builtin table (the
  0.0.6 T07 mechanism), and every module's leading builtin table grows by the eight
  names (T05 as-built; the content-driven version rule is unchanged).

### Design decisions settled in 0.0.3 (D1–D10)

The decision points in `docs/0.0.3/PLAN.md` §2 are **settled** (each was finalized in the ticket
that built it and folded back here / into `docs/BYTECODE.md`):

| D | Decision settled | Where |
|---|------------------|-------|
| D1 | struct declaration syntax; `pub` on the whole struct, no per-field visibility | §9.4 (this doc) |
| D2 | field read is a copy (no `move p.f`, `MoveOutOfStruct`); field write one level, local/global receiver | §9.4 + BYTECODE `GetField` (pop form) |
| D3 | `[T]` is owned for every `T`; element reads copy; `a[-1]` out of range | §9.5 + BYTECODE §5.13 |
| D4 | `for` iterates `{ [T], Range }` only; loop var fresh & immutable; iterable evaluated once | §6 + PLAN §5.4 |
| D5 | `Range` is a builtin Copy type via `start..end`, constructed through std (`range`) | §9 (composite types) + BYTECODE §5.14 |
| D6 | module paths → files, pub visibility, module table sub-pass, cycle detection | §11 + PLAN §4.3 |
| D7 | prelude = `print` only; std modules imported by name | §11 |
| D8 | std ships as Fleen sources embedded in the compiler; intrinsics only where the VM must do it | §11 + PLAN §6 |
| D9 | flint: git-only dependencies, `$FLINT_HOME` cache, in-tree CLI | PLAN §3.6 |
| D10 | bytecode v3 keeps a single appended `struct_defs` table; **no bytecode module table** (modules are compile-time) | BYTECODE §9 |

Known Hacks stays empty (§18): no 0.0.3 feature required a special case in `infer.rs` (the
schematic `[T]` std signatures live in the builtins table, and `grep` for std names in `infer.rs`
is empty).

---

## 12. unsafe / trusted

> **Superseded draft**: the original sketch (below) spelled these as **lambdas** —
> `unsafe raw_op = () => { … }`.  Fleen has no closures until 0.1.0, so 0.0.5 settled
> the **func-modifier form** instead (D3, `docs/0.0.5/PLAN.md`); the lambda sketch is
> retained only as history.

~~~text
unsafe raw_op = () => {        // 0.0.1 draft — superseded by the D3 modifier form
    // unsafe operation
}

trusted safe_wrapper = () => {
    // the author has verified this is safe
}
~~~

**Implemented in 0.0.5 (T03/T04, D3/D4)** — as function modifiers, exactly mirroring
`async func` (0.0.4):

```fleen
unsafe func raw_op(x: int): int {
    p = addr x;          // an unsafe op, legal only here or in a trusted body
    n = deref_ptr p;     // pointer ops need the same context (§10.7, D2)
    n
}

trusted func safe_wrapper(x: int): int = raw_op(x)   // attested; callable anywhere

func normal(x: int) {
    safe_wrapper(x)     // calling trusted is allowed
    // raw_op(x)        // error: UnsafeCallOutsideUnsafe
}
```

Rules (0.0.5, D3 — lexical, no call-graph analysis):

| Construct | Body may contain unsafe ops | Callable from |
|-----------|------------------------------|----------------|
| `unsafe func` | yes | `unsafe` / `trusted` bodies only |
| `trusted func` | yes | anywhere (the author attests its safety) |
| plain `func` | no | anywhere |

- `unsafe` / `trusted` compose with `async` in either order (`async unsafe func` /
  `unsafe async func` → one AST state, T02/D4); calling or awaiting an unsafe async
  function needs an unsafe/trusted context, same as the sync form.
- **Known limit (T03)**: an `unsafe func` called **through a function value** escapes the
  static call check (first-class functions, the same known limit as 0.0.4's channel
  boundary); the VM's `LoadPtr` / `StorePtr` backstop (T06) is the last line of defense.
- **Partial application does not widen that limit** (0.0.8, D9): `unsafe` / `trusted`
  functions do not participate in implicit partial application, so a short call is never
  accepted as a way to obtain a callable unsafe function value — the static check stays
  total over call expressions. The function-value limit above still applies to values
  obtained by naming the function directly.
- **Rejected** (D3): the lambda form (needs closures — 0.1.0) and an `unsafe { }` block
  form (function-level gating keeps 0.0.5 to one context-tracking rule).

---

## 13. Naming Style

| Category | Style | Example |
|----------|-------|---------|
| Variables/functions | `snake_case` | `some_var` |
| Types/structs | `PascalCase` | `SomeType` |
| Modules | `foo.bar` | `std.io` |

**Function overloading is not supported; operator overloading will be supported (in a later version).**

**Semicolon rules**: 0.0.1 requires explicit semicolons `;`; from 0.0.2 on, ASI is in place and semicolons are optional (explicit semicolons remain legal, see §3.9).

---

## 14. Explicit Rejections

| Feature | Reason |
|---------|--------|
| Garbage collection | Unpredictable latency |
| `panic` catching | Should not be used as control flow |
| `match` / `switch` | Symbol-heavy / fallthrough is counterintuitive |
| `try` / `catch` / `finally` | Exception jumps break linear flow |
| `goto` | Breaks structured programming |
| Global mutable variables | Concurrent data races |
| OOP | Rejects `class` and inheritance |
| `let` / `var` / `:=` | Bindings uniformly use `=` |
| One-tuple `(T)` / `(e)` | A parenthesized single item is grouping — a tuple needs `n ≥ 2` (0.1.0 D1/D3) |
| Named tuple members (`t.x`) | Tuples are positional (`t.0`, `t.1`, …); a name-carrying aggregate is a `struct` (0.1.0 D4) |
| `==` / `as string` on a tuple | Element-wise comparison / formatting needs the 0.1.1 deep-equality / traits work (0.1.0 D7/D8) |
| **C FFI imports** | Keeps the language pure; no external unsafety is introduced |

---

## 15. Complete Example

```fleen
func fib(n: int): int {
    if n < 2 { n }
    elif n == 2 { 1 }
    else { fib(n - 1) + fib(n - 2) }
}

func main(): int {
    x = 0;
    const limit = 10;

    while x < limit {
        print(fib(x));
        x = x + 1;
    };

    0
}
```

---

## 16. Design Rationale

### 16.1 Why binding and assignment are the same operation

**A person's intent is simply "make x be 42" and "make x be 43".**

Users do not need to distinguish "definition" from "assignment". The compiler knows the difference, but users never perceive it.

This follows the **intuitive and friendly** principle.

### 16.2 Why mutable by default

Python style: a variable is "a reference from a name to a value"; the name itself has no "immutable" property.

Mutable is the default; `const` is the explicit marker.

This follows the **concise and clear** principle.

### 16.3 Why shadowing must preserve mutability

**To avoid ambiguity.**

```fleen
x = 42;
if cond {
    const x = 43;    // the inner one is immutable, the outer one is mutable
};
x = 44;              // which one does this change?
```

If this were allowed, the reader would have to ask: is the inner `const x` a "new variable", or does it "turn the outer `x` immutable"?

**There is no clear answer. So it is not allowed.**

This follows the **memory safe** and **intuitive and friendly** principles.

### 16.4 Why functions do not participate

**A function body is an independent scope, not an "inner scope".**

Variables inside a function are unrelated to outer variables. A function should not be affected by the mutability of outer variables.

This follows the **concise and clear** principle.

---

## 17. Feature Matrix

| Feature | 0.0.1 | 0.0.2 | 0.0.3 | 0.0.4 | 0.0.5 | 0.0.6 | 0.0.7 | 0.0.8 | 0.0.9 | 0.0.10 | 0.0.11 | 0.1.0 | 0.1.1 | 0.1.2 | 0.1.3 |
|---------|-------|-------|-------|-------|-------|-------|-------|-------|-------|--------|--------|-------|-------|-------|-------|
| `=` binding/assignment | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `const` immutable | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `int` / `bool` / `string` / `float` | ✅ | ✅ (string switches to owned semantics) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `func` single-line / multi-line | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `if` / `elif` / `else` | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `while` | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `choose` | ✅ | ✅ (+ `Ok`/`Err` patterns) | ✅ | ✅ | ✅ | ✅ | ✅ (+ recursive patterns) | ✅ | ✅ (+ zero-payload variant patterns, D1/D7) | ✅ | ✅ | ✅ (+ tuple patterns) | ✅ | ✅ | ✅ |
| `Result` | ✅ (type only) | ✅ (+ `Ok`/`Err` constructors, `?`) | ✅ | ✅ | ✅ | ✅ | ✅ (stays builtin, D9) | ✅ | ✅ (+ `otherwise` on a Result scrutinee, D2) | ✅ (declared in std, non-shadowable; D1/D2) | ✅ | ✅ | ✅ | ✅ | ✅ |
| Function types | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ (curried arrow notation behind the flag, §9) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Semicolon `;` | ✅ required | ✅ optional (ASI) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `?` | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `move` / `clone` | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `box<T>` | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `ref` | ❌ | ✅ (parameters only) | ✅ | ✅ (async is borrow-free, §10.6) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `struct` | ❌ | ❌ | ✅ (V02) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `[T]` arrays | ❌ | ❌ | ✅ (V03) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `Range` / `for` | ❌ | ❌ | ✅ (V04) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Modules (`import` / `pub`) | ❌ | ❌ | ✅ (V05) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `std` library (modules + intrinsics) | ❌ | ❌ | ✅ (V06) | ✅ (+ `async` / `concurrent` modules, §6/§9.7) | ✅ | ✅ (+ `concat` / `flatten` / `foldl` / `foldr`) | ✅ | ✅ | ✅ (+ std.str batch: 8 intrinsics, §11) | ✅ | ✅ (+ `std.map` batch: 8 intrinsics, §9.10) | ✅ (+ std.map.entries / substring / slice / chars) | ✅ | ✅ | ✅ (+ `std.arr.map` / `filter` / `foldl` / `foldr` higher-order helpers, C-T07; D7) |
| std iterator helpers (`std.collection.iter`) | ❌ | ❌ | ✅ (V07, eager) | ✅ | ✅ | ✅ (`fold`→`foldl`, `foldr`) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ (unchanged) | ✅ | ✅ (unchanged) | ✅ (unchanged) |
| String interpolation `"${expr}"` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T04–T06, §2/§9.9; D4–D6) | ✅ | ✅ | ✅ | ✅ | ✅ |
| `map` type + `std.map` intrinsics | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T01–T08: literal, `m[k]` → `Result[V, string]`, chained `m[k][k2]`, always-owned + consuming `insert`/`remove`, key whitelist, 8 intrinsics, §9.10) | ✅ (+ mutable `m[k] = v`, D1/D2) | ✅ | ✅ | ✅ |
| `flint` package manager | ❌ | ❌ | ✅ (V08) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| `async` / `await` / `Future<T>` | ❌ | ❌ | ❌ | ✅ (T02/T05, §6/§9.6) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Cooperative executor (`std.async.run` / `yield_now` / `std.io.sleep`) | ❌ | ❌ | ❌ | ✅ (T06) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Channels (`channel<T>` + `std.concurrent.split`) | ❌ | ❌ | ❌ | ✅ (T07, §9.7) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ (+ `close`, `select`; D26–D32) | ✅ | ✅ | ✅ |
| Pointers `ptr` / `addr` / `deref_ptr` | ❌ | ❌ | ❌ | ❌ | ✅ (T01–T06, §10.7) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| `unsafe` / `trusted` | ❌ | ❌ | ❌ | ❌ | ✅ (T03, §12) | ✅ | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| `enum` | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T01–T06, §9.8) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Parameterized enums (`enum Option<T>`, D1–D3) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (§9.8) | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Nested / or / type-guard patterns (D4–D7) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (§7) | ✅ | ✅ | ✅ | — | ✅ (+ tuple patterns) | ✅ | ✅ | ✅ |
| Per-file feature flags (`#feature curry`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T01, §5; D1/D6) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Curried declarations + arrow types | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T02/T03, §5/§9; D2–D4) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| Implicit partial application (captures, §10.8) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T05/T06; D5/D9–D11) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| `break` / `continue` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (T03/T04, §6; D4) | ✅ | — | ✅ | ✅ | ✅ | ✅ |
| FFI | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | — | ❌ (post-0.1.1) | ❌ (post-0.1.x) | ❌ (post-0.1.x) | ❌ (post-0.1.x) |
| Generics (function-level) | ❌ | ❌ | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | — | ❌ (0.1.1) | ✅ (**unconstrained** function-level generics + parameterized structs, released in 0.1.1; bounds / traits / closures stay ❌) | ✅ | ✅ (+ recursive generic types, D3) |
| Operator overloading | ❌ | ❌ | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | ❌ (0.1.0) | — | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) |
| Tuples `(T₁, …, Tₙ)` + destructuring (D1–D12) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (D1–D12) | ✅ | ✅ | ✅ |
| Mutable map write `m[k] = v` (D13–D16) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D13–D16) | ✅ | ✅ | ✅ |
| `for (k, v)` over a map via `std.map.entries` (D17) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D17) | ✅ | ✅ | ✅ |
| Extended escapes `\0` `\b` `\f` `\uXXXX` (D18–D20) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D18; `\xHH` dropped, D20) | ✅ | ✅ | ✅ |
| `std.str.substring` / `slice` / `chars` (D21–D25) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D21–D25) | ✅ | ✅ | ✅ |
| Channel `close` (D26–D28) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D26–D28) | ✅ | ✅ | ✅ |
| Channel `select` (D29–D32) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (D29–D32) | ✅ | ✅ | ✅ |
| Bytecode v10 (content-driven: `MapSet`/`TupleNew`/`ChanClose`/`Select`) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ (§2) | ✅ | ✅ (ceiling unchanged) | ✅ (ceiling unchanged; zero new opcodes) |
| `FieldTypeTag::Tuple = 14` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.0) | ✅ | ✅ | ✅ | ✅ |
| `shape` / `conform` (bounds + dot method calls) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (D1–D4) | ✅ |
| `fleen-run` standalone executable | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ (S-T05–S-T08) | ✅ |
| Closures / free-variable capture | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ✅ (C-T01–C-T04, C-T08; §5/§10.9; zero new opcodes) |
| Recursive types revisit (recursive enum / recursive struct) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ✅ (C-T06; D3 — `box` / bare type-param indirection; §9.8 `RecursiveType`) |
| Full `as` conversion matrix / user conversions | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) |
| `==` on tuple / struct / array / enum / `Result` / `map` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board — L-T01 not landed) |
| File I/O | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board — L-T04 not landed) |
| `for` over `string` | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1; `chars` is the escape hatch, D23) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board — L-T03 not landed) |
| `for` over user types / iterator protocol / lazy iterators | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) |
| `for x in m` (map directly as iterable) | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board — L-T03 not landed) |
| `async {}` blocks / `select!` / `join!` fan-out | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ (0.1.1) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) | ❌ (later 0.1.x board) |

**0.1.2 status: released (the `v0.1.2` tag, Kiln Kestrel).** The `0.1.2` column is the
**shape & standalone release** (`docs/0.1.2/PLAN.md` D1–D4): `shape` declarations,
`conform <Target> <Shape>[<Args>]` implementations, type-parameter bounds `[T: Show]`,
dot method calls `x.show()`, and the `fleen-run` standalone executable (S-T05–S-T08).
Bytecode stayed at the content-driven **v10** baseline — zero new opcodes, no
`FieldTypeTag` / table change, no `fleen-verify` / `fleen-vm` change.

**0.1.3 status: in progress — Board A (closures) and C-T07 (`std.arr` higher-order
helpers) landed, Board B not started.** The `0.1.3` column is the **closures &
standard-library completion** board (`docs/0.1.3/PLAN.md` D1–D7, tickets
`docs/0.1.3/TICKETS.md`): closures with free-variable capture (C-T01–C-T04, C-T08;
§5 *Closures*, §10.9), recursive generic types under D3 (C-T06; §9.8 *Recursive generic
types* — `box` / bare type-parameter indirection permitted, `RecursiveType` otherwise),
and `std.arr.map` / `filter` / `foldl` / `foldr` (C-T07). The closure machinery is
lowering desugaring — **zero new opcodes, bytecode ceiling still v10**; the closure
fixtures are `tests/e2e/valid/closure_*.fln` (8 valid) and `tests/e2e/invalid/closure_*.fln`
(7 invalid), and the recursive-type fixtures are `tests/e2e/valid/recursive_generic_list.fln`,
`tests/e2e/valid/recursive_struct.fln`, `tests/e2e/invalid/recursive_type_direct.fln`,
`tests/e2e/invalid/recursive_type_mixed_args.fln`. Board B (deep `==`, expanded map keys,
`for` over map / `string`, file I/O — L-T01–L-T05) is **not landed**: the `==` / File I/O /
`for` rows stay ❌. C-T02's resolver unit-test boxes remain open; C-T05 is closed as N/A
(D1 = desugar). Deep `==`, expanded map keys, `for` over `map` / `string` and file I/O
stay on the later 0.1.x backlog; no 0.1.3 `lang_docs/` exists yet (D-T02).

**0.1.1 status: released (the `v0.1.1` tag, 2026-12-26).** The `0.1.1` column is the **generics board** (`docs/0.1.1/PLAN.md`), and its one ✅ is deliberately narrow: **unconstrained** function-level generics plus parameterized structs, compiled by monomorphization (§9.8 *Monomorphization and the `Param` / `Var` invariant*). Bounds, traits / `impl` blocks and closures stay ❌ there. Sixteen rows of this table previously carried only eleven version cells (the `0.1.0` slot was missing); they now read `—` there — the row shipped in that release but the table had not been updated for it.

**0.0.1 goal: Fibonacci runs.**

**0.0.2 goal: ownership foundations — see `docs/0.0.2/PLAN.md` for the plan.**

**0.0.3 goal: aggregation and organization — `struct`, `[T]`, `for` + `Range` (implemented, V01–V04),
the module system (implemented, V05), the `std` library (implemented, V06), its iterator helpers
(implemented, V07), and the `flint` package manager (implemented, V08), integrated and gated by
V09, with docs and version synced in V10
— see `docs/0.0.3/PLAN.md` and `docs/0.0.3/TICKETS.md`.**

**0.0.4 goal: cooperative concurrency — `async` / `await` over `Future<T>` coroutine frames,
the single-threaded cooperative executor, and message-passing `channel<T>` with the
borrow-free boundary (T01–T09 implemented; see `docs/0.0.4/PLAN.md` decisions D1–D6 and
`docs/0.0.4/TICKETS.md`).**

**0.0.5 goal: the pointer/unsafe layer — `unsafe` / `trusted` func modifiers, `ptr<T>` /
`addr` / `deref_ptr` gated behind unsafe contexts, pointers never crossing the async world
— plus toolchain maturity: the clap CLI standard, the six-target release pipeline, and std
distribution (T01–T10 implemented; see `docs/0.0.5/PLAN.md` decisions D1–D8 and
`docs/0.0.5/TICKETS.md`).**

**0.0.6 goal: tagged unions — `enum` declarations with ordered variants and typed payloads,
generalized `choose` exhaustiveness (the `Result` rule applied to enums, D3), bytecode v6
(`EnumNew`/`EnumIs`/`EnumPayload` + the `enum_defs` table), and an array library completion
(`concat`/`flatten`, `fold` → `foldl` plus `foldr`). Recursive enums are a compile error
(D2); enums are not comparable and patterns bind the first payload only (0.0.6 limits).
T01–T08 implemented; see `docs/0.0.6/PLAN.md` decisions D1–D6 and `docs/0.0.6/TICKETS.md`.**

**0.0.7 goal: parameterized types + pattern matching completion — user-defined type
constructors (`enum Option<T>` …, fully applied at every use site; argument-dependent
`is_copy`; the `RecursiveEnum` ban carries forward), full multi-payload destructuring,
nested patterns, or-patterns, and type guards; bytecode v7 (`enum_defs` gains one
`type_param_count: u32` per enum, no new opcodes). `Result[T, E]` retained as a builtin;
non-breaking additive. T01–T10 implemented (T11 is this docs sync); see
`docs/0.0.7/PLAN.md` decisions D1–D10 and `docs/0.0.7/TICKETS.md`.**

**0.0.8 goal: per-file feature flags + function currying — an opt-in `#feature curry`
directive (§5) switches one file's function declaration form to the two-part curried
declaration and makes curried arrow function types (§9) the canonical notation; implicit
partial application (a short-arity call yields a function over the remaining parameters)
then carries its supplied arguments as function-value captures (§10.8, D11). The flag is
per file, never per project, and bytecode v8 (`PartialApply` 0xCE) is **content-driven**:
a module is v8 only when a partial call was actually encoded, so every flag-off module is
byte-identical to 0.0.7 (D14/D16). Non-breaking additive. T01–T10 implemented (T11 is this
docs sync); see `docs/0.0.8/PLAN.md` decisions D1–D16 and `docs/0.0.8/TICKETS.md`.**

**0.0.9 goal: small repairs — zero-payload variant patterns resolve as variant references
(the BUG-2 fix, D1; the additive joint-coverage exhaustiveness disjunct recorded as D7),
Result-`choose` completion (`otherwise` and general arms, D2 — `ChooseResultNeedsOkErrArms`
retired), the `break` / `continue` keywords with loop-bound lowering (D4, the source
breaking set), and a std.str intrinsic batch (eight, D3). No bytecode change (D6): the
version stays v8, no new opcodes, no table changes. T01–T06 implemented and green (T07 is
the release gate); see `docs/0.0.9/PLAN.md` decisions D1–D7 and `docs/0.0.9/TICKETS.md`.**

**0.0.10 goal: `Result` declared in std + string interpolation. (1) `Result` migrates from a
compiler builtin to a **declared parameterized enum** — `std/result.fln` is the language-level
source of truth (D1), `Ok`/`Err`/`Result` are available without an import and are
**non-shadowable** (`ReservedBuiltinName`, D2 — the one behavior change), `?`/choose-on-Result
keep their exact 0.0.2/0.0.9 lowering (D3), and the backend is untouched (D7). (2) String
interpolation `"${expr}"` — `${expr}` embeds a full expression, `\$` is a literal `$`, and
`$` is special only immediately before `{` (D4); embedded values stringify via the `as string`
path (`int`/`float`/`bool`) or embed verbatim (`string`), no format specifiers (D5); lowering
desugars to a `std.str.concat` chain, so a literal without `${` compiles byte-identically (D6).
No bytecode change (D7): the version stays v8, no new opcodes, no table changes — BYTECODE.md
is untouched. The only source breaking set is a string literal containing the exact sequence
`${` (previously a literal `$` + `{`). T01–T06 implemented and green (T07 is this docs sync); see `docs/0.0.10/PLAN.md`
decisions D1–D7 and `docs/0.0.10/TICKETS.md`.**

---

## 18. Roadmap

| Version | Contents |
|---------|----------|
| 0.0.2 | `move` / `clone` / `box<T>` / `ref` / `?` / ASI / `as` — **implemented; see `docs/0.0.2/PLAN.md` for planning and implementation records** |
| 0.0.3 | `struct` / `[T]` / `for` + `Range` — **implemented (V01–V04)**; modules / `pub` — **implemented (V05)**; std library — **implemented (V06)**; iterator helpers — **implemented (V07)**; flint — **implemented (V08)**; integrated & gated (V09); docs & version synced (V10). 0.0.3 is **complete** |
| 0.0.4 | `async` / `await` + `Future<T>` coroutine frames — **implemented (T01–T05)**; cooperative executor (`std.async.run` / `yield_now` / `std.io.sleep`) — **implemented (T06)**; channels (`channel<T>` / `std.concurrent.split`, message passing D3) — **implemented (T07)**; compatibility & test matrix (T08–T09) and docs & version sync (T10). See `docs/0.0.4/PLAN.md` |
| 0.0.5 | `unsafe` / `trusted` / `ptr` / `addr` / `deref_ptr` (T01–T06) + toolchain maturity: clap CLI (T07), six-target tag-triggered release pipeline (T09), std distribution with strict version pinning (T08) — **implemented (T01–T10)**; see `docs/0.0.5/PLAN.md` (D1–D8) and `docs/0.0.5/TICKETS.md` |
| 0.0.6 | `enum` declarations with typed payloads (T01–T04) + generalized `choose` exhaustiveness and lowering (T05) + bytecode v6 `EnumNew`/`EnumIs`/`EnumPayload` and the `enum_defs` table (T06) + array library completion `concat`/`flatten`, `fold`→`foldl` + `foldr` (T07) — **implemented (T01–T08)**; see `docs/0.0.6/PLAN.md` (D1–D6) and `docs/0.0.6/TICKETS.md` |
| 0.0.7 | parameterized enums — user-defined type constructors (`enum Option<T>`, fully applied at every use, no bare `Option`), argument-dependent `is_copy` — plus pattern matching completion: full multi-payload destructuring, nested patterns, or-patterns `p₁ \| p₂`, type guards `when v: T`; bytecode v7 (`enum_defs` gains one `type_param_count: u32` per enum, no new opcodes). `Result[T, E]` stays builtin — **implemented (T01–T10; T11 docs sync)**; see `docs/0.0.7/PLAN.md` (D1–D10) and `docs/0.0.7/TICKETS.md` |
| 0.0.8 | per-file feature flags (`#feature curry`, D1/D6) + two-part curried declarations behind the flag (§5, D2/D3) + curried arrow function types (§9, D4) + implicit partial application with Copy, deep-copied captures (§10.8, D5/D9–D11) + bytecode v8 `PartialApply` 0xCE, content-driven (only modules that encode a partial reach v8, D13/D14) — **implemented (T01–T10; T11 docs sync)**; non-breaking additive (D16). See `docs/0.0.8/PLAN.md` (D1–D16) and `docs/0.0.8/TICKETS.md` |
| 0.0.9 | small repairs: zero-payload variant patterns resolve as variant references (BUG-2, D1; joint-coverage exhaustiveness D7) + Result-`choose` accepts `otherwise` / general arms (D2) + `break` / `continue` reserved words with loop-bound lowering (§6, D4) + std.str intrinsic batch — eight VM intrinsics, zero opcodes (§11, D3); no bytecode change (D6, version stays v8) — **implemented (T01–T05; T06 docs sync)**; the only source breaking set is the two new reserved words. See `docs/0.0.9/PLAN.md` (D1–D7) and `docs/0.0.9/TICKETS.md` |
| 0.0.10 | `Result` declared in std — `std/result.fln` is the language-level source of truth (§8/§9.8, D1), the trio `Ok`/`Err`/`Result` is non-shadowable (D2, the one behavior change), `?`/choose-on-Result keep their exact lowering (D3), backend untouched (D7) + string interpolation `"${expr}"` with `\$` (§2/§9.9, D4–D6), lowering to a `std.str.concat` chain, literals without `${` byte-identical; no bytecode change (D7, version stays v8), BYTECODE.md untouched — **implemented (T01–T06; T07 docs sync)**; the only source breaking set is a string literal containing the exact sequence `${`. See `docs/0.0.10/PLAN.md` (D1–D7) and `docs/0.0.10/TICKETS.md` |
| 0.0.11 | the `map` type — `map { k -> v }` literals (`map` a reserved word, D1), `m[k]` access riding the existing `index_suffix` (D4), a `std/map.fln` module with eight intrinsics (D3), always-owned `map[K, V]` (D2), key whitelist `{int, bool, string}` (D5), no `Future`/`channel`/`ptr` in the `V` slot (D6), insertion order preserved (D8); bytecode v9 by the content-driven rule (a module is v9 only when a `NewMap` 0xAF was encoded; every map-free module stays v8, D7) — **implemented (T01–T08 green)**; `docs/0.0.11/PLAN.md` (D1–D8) and `docs/0.0.11/TICKETS.md` (T01–T08); version bumped to 0.0.11, release publication pending |
| 0.1.0 | the feature-completion release — **four boards**: (A) tuples `(T₁, …, Tₙ)` — literal, type (the 0.0.8 legacy function-type ambiguity resolved syntactically by the presence of `->`, D2), pattern, destructuring binding `(a, b) = expr;` (D1–D12); (B) mutable map write `m[k] = v` (upsert, place-required, D13–D16) + `std.map.entries(m) -> [(K, V)]` for `for (k, v)` (D17); (C) string — the four scalar escapes `\0`/`\b`/`\f`/`\uXXXX` (D18–D20, `docs/0.1.0/PLAN.md` board C) + `std.str.substring`/`slice`/`chars` (D21–D25); (D) concurrency — channel `close` (`recv` EOF returns `unit`, D26–D28) + `select` (`select` a reserved word, tag semantics, D29–D32); bytecode **v10** by the **generalized** content-driven rule — a module is v10 iff its MIR contains at least one of `MapSet` 0xA6 / `MapSetGlobal` 0xAB / `TupleNew` 0xA7 / `TupleGet` 0xA8 / `TupleIs` 0xA9 / `TuplePayload` 0xAA / `ChanClose` 0xCF / `Select` 0xD0; eight new opcodes, `FieldTypeTag::Tuple = 14`, no new table. Two source breaks: `select` reserved; the four escapes now valid. See `docs/0.1.0/PLAN.md` (A/B/C/D D-cards) and `docs/0.1.0/TICKETS.md` (59 cards). **Implemented (boards A–D complete; E-T01/E-T03/E-T10 landed); version bumped to 0.1.0, release publication pending (tag + six-target archives)** |
| 0.1.1 | **the generics board** (the abstraction machinery cut down to one board — see `docs/0.1.1/PLAN.md` D1–D12): a declaration-local type-parameter layer shared by `func`, `struct` and `enum` (head `<...>`), function-level generics `func id<T>(x: T): T`, parameterized structs `struct Pair<A, B>`, call-site type arguments `[...]` with argument-only inference `id[int](42)` / bare instance value `id[int]` (D3/D7), and `[...]` as the single expression-position spelling — `id<int>(42)` stays rejected with `GenericCallAngleRejected` pointing at `[...]` (D1/D2/D4). Compiled by compile-time **monomorphization** (§9.8 *Monomorphization and the `Param` / `Var` invariant*, D5/D8): **zero new opcodes, zero `FieldTypeTag` / table changes, no `fleen-verify` / `fleen-vm` change** — the bytecode stays v10. Bounds / traits / `impl` blocks, operator overloading, closures `(x) => …` with capture, recursive generic types, deep `==`, the `as` conversion matrix, `for` over user types / `string` / `map`, `async {}` blocks and fan-out, file I/O, method-call syntax, higher-kinded types: **not in 0.1.1** — each keeps its destination on a **later 0.1.x board** with its own `PLAN.md` revision when scheduled (the 21-item historical "0.1.1" backlog in `docs/0.1.0/PLAN.md §0.1`; 2 items land here, 19 move on — audit in `docs/0.1.1/TICKETS.md`). **Released in 0.1.1 (the `v0.1.1` tag, 2026-12-26)** — D13 defers curried generics past 0.1.1. See `docs/0.1.1/PLAN.md` and `docs/0.1.1/TICKETS.md` |
| 0.1.2 | **the shape & standalone release** (`docs/0.1.2/PLAN.md` D1–D4, S-T05–S-T08): `shape` declarations, `conform <Target> <Shape>[<Args>]` implementations, type-parameter bounds `[T: Show]`, dot method calls `x.show()` (board A, 8 cards), plus the `fleen-run` standalone executable (embedded `.flnc` unpack + one-step `.fln` runner). Bytecode stays the content-driven **v10** baseline — zero new opcodes, no table change — **released (Kiln Kestrel, the `v0.1.2` tag)** |
| 0.1.3 | **the closures & standard-library completion release** (`docs/0.1.3/PLAN.md` D1–D7): (A) closures with free-variable capture by move for owned values / by copy for Copy values, frozen-capture rule, `ForkHandleCapturedByClosure`, and recursive generic types under D3 (`box` / bare type-parameter indirection) — lowered by desugaring into the existing `Value::Func` carrier, **zero new opcodes, bytecode ceiling v10**; `std.arr.map` / `filter` / `foldl` / `foldr` (C-T07); (B) deep `==`, expanded map keys, `for` over map / `string`, file I/O (L-T01–L-T05) **not landed** |

### Known Hacks

None. (The 0.0.1 `print` special case was removed in 0.0.2 U04/U13: `print` now has a real signature
`(string...) -> unit`; the builtin signature table is in `fleen-compiler/src/typeck/builtins.rs`,
and non-string arguments report `ArgTypeMismatch` with a hint to use `as string`.)

---

## 19. Creed

> Trust the programmer,
> but do not test the programmer's memory.
> One fewer furrowed-brow symbol,
> one more measure of intuitive simplicity.
> Do not strive for omnipotence,
> but strive for:
> expressing the safest semantics
> with the most concise syntax,
> generating the most efficient code.
> Fleen is not a simplified version of any language;
> Fleen is Fleen,
> a language born for the future.
